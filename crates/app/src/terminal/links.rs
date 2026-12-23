//! Links under the mouse: web, `ssh://`, file paths and OSC 8 hyperlinks.
//! Opening one always goes through `vanitty_host`'s checks.

use std::path::{Path, PathBuf};

use gpui::{
    Context, InteractiveElement as _, IntoElement, Modifiers, ParentElement as _, Pixels, Point,
    SharedString, Styled as _, Task, div, px,
};
use vanitty_config::LinkModifier;
use vanitty_host::{host, ssh};
use vanitty_term::alacritty_terminal::event::EventListener;
use vanitty_term::alacritty_terminal::index::Point as GridPoint;
use vanitty_term::alacritty_terminal::term::Term;
use vanitty_term::links::{Link, LinkKind, find_links, kind_of};
use vanitty_term::text::LogicalLine;

use super::frame::point_at;
use super::{TerminalEvent, TerminalView};
use crate::colors::hsla;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Target {
    Web(String),
    Ssh(String),
    /// Resolved and known to exist.
    Path(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Hovered {
    target: Target,
    start: GridPoint,
    end: GridPoint,
    /// The link's text isn't its target, so the target is shown.
    is_hidden: bool,
}

#[derive(Default)]
pub struct Hover {
    /// The cell under the mouse, as column and row on screen.
    cell: Option<(usize, usize)>,
    /// The line last looked at.
    line: LogicalLine,
    link: Option<Hovered>,
    checking: Option<Task<()>>,
}

/// A link found in the text, before its path is checked.
enum Found {
    Ready(Hovered),
    Unchecked {
        path: String,
        start: GridPoint,
        end: GridPoint,
    },
}

fn target_of(url: &str) -> Option<Target> {
    match kind_of(url)? {
        LinkKind::Web => Some(Target::Web(url.to_owned())),
        LinkKind::Ssh => Some(Target::Ssh(url.to_owned())),
        LinkKind::Path => None,
    }
}

/// The path of a `file://` URL on this machine, as `ls --hyperlink` prints.
fn file_url_path(url: &str) -> Option<String> {
    let rest = url.strip_prefix("file://")?;
    let bytes = rest[rest.find('/')?..].as_bytes();
    let mut path = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let hex = (bytes[at] == b'%')
            .then(|| std::str::from_utf8(bytes.get(at + 1..at + 3)?).ok())
            .flatten()
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        path.push(hex.unwrap_or(bytes[at]));
        at += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8(path).ok()
}

/// The OSC 8 hyperlink of the cell at `point`, over all its cells there.
fn hyperlink_at<T: EventListener>(term: &Term<T>, point: GridPoint) -> Option<Found> {
    use vanitty_term::alacritty_terminal::grid::BidirectionalIterator as _;

    let link = term.grid()[point].hyperlink()?;
    let same = |cell: &vanitty_term::alacritty_terminal::term::cell::Cell| {
        cell.hyperlink().as_ref() == Some(&link)
    };
    let (mut start, mut end) = (point, point);
    let mut cells = term.grid().iter_from(point);
    while cells.next().is_some_and(|cell| same(cell.cell)) {
        end = cells.point();
    }
    let mut cells = term.grid().iter_from(point);
    while cells.prev().is_some_and(|cell| same(cell.cell)) {
        start = cells.point();
    }
    let url = link.uri();
    if let Some(target) = target_of(url) {
        return Some(Found::Ready(Hovered {
            target,
            start,
            end,
            is_hidden: true,
        }));
    }
    let path = file_url_path(url)?;
    Some(Found::Unchecked { path, start, end })
}

fn link_at(line: &LogicalLine, point: GridPoint) -> Option<Found> {
    let offset = line.offset(point)?;
    let Link { range, target, .. } = find_links(&line.text)
        .into_iter()
        .find(|link| link.range.contains(&offset))?;
    let (start, end) = line.cells(&range)?;
    Some(match target_of(&target) {
        Some(target) => Found::Ready(Hovered {
            target,
            start,
            end,
            is_hidden: false,
        }),
        None => Found::Unchecked {
            path: target,
            start,
            end,
        },
    })
}

fn is_held(key: LinkModifier, modifiers: Modifiers) -> bool {
    match key {
        LinkModifier::None => true,
        LinkModifier::Ctrl => modifiers.control,
        LinkModifier::Alt => modifiers.alt,
        LinkModifier::Meta => modifiers.platform,
        LinkModifier::Shift => modifiers.shift,
    }
}

impl TerminalView {
    /// Whether a click with these keys held opens the link under the mouse.
    /// Paths and `ssh://` links need Ctrl, or Cmd on macOS, like VS Code.
    pub(super) fn has_open_link(&self, modifiers: Modifiers) -> bool {
        match self.hover.link.as_ref().map(|link| &link.target) {
            Some(Target::Web(_)) => {
                is_held(self.config.web_links_activation_key, modifiers) || modifiers.secondary()
            }
            Some(Target::Ssh(_) | Target::Path(_)) => modifiers.secondary(),
            None => false,
        }
    }

    /// The first and last cell of the link under the mouse.
    pub(super) fn hovered_link(&self) -> Option<(GridPoint, GridPoint)> {
        self.hover.link.as_ref().map(|link| (link.start, link.end))
    }

    pub(super) fn hover_link(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(layout) = self.layout else {
            return;
        };
        let (column, row, _) = layout.cell_at(position);
        if self.hover.cell.replace((column, row)) != Some((column, row)) {
            self.find_link(false, cx);
        }
    }

    pub(super) fn leave_link(&mut self, cx: &mut Context<Self>) {
        self.hover.cell = None;
        self.hover.checking = None;
        if self.hover.link.take().is_some() {
            cx.notify();
        }
    }

    /// Looks again at the cell under the mouse, as its text may have changed.
    pub(super) fn refresh_hover(&mut self, cx: &mut Context<Self>) {
        if self.hover.cell.is_some() {
            self.find_link(true, cx);
        }
    }

    fn find_link(&mut self, only_if_changed: bool, cx: &mut Context<Self>) {
        let Some((column, row)) = self.hover.cell else {
            return;
        };
        let found = {
            let term = self.session.term().lock();
            let point = point_at(term.grid().display_offset(), column, row);
            let inside = {
                use vanitty_term::alacritty_terminal::grid::Dimensions as _;
                point.line <= term.bottommost_line() && point.column <= term.last_column()
            };
            if !inside {
                return;
            }
            let line = LogicalLine::at(&term, point);
            if only_if_changed && line == self.hover.line {
                return;
            }
            let found = hyperlink_at(&term, point).or_else(|| link_at(&line, point));
            self.hover.line = line;
            found
        };
        self.hover.checking = None;
        match found {
            None => self.set_link(None, cx),
            Some(Found::Ready(link)) => self.set_link(Some(link), cx),
            Some(Found::Unchecked { path, start, end }) => {
                if self.hovered_link() != Some((start, end)) {
                    self.set_link(None, cx);
                }
                let cwd = self.current_dir();
                let resolve = cx.background_spawn(async move { resolve(cwd.as_deref(), &path) });
                self.hover.checking = Some(cx.spawn(async move |this, cx| {
                    let link = resolve.await.map(|path| Hovered {
                        target: Target::Path(path),
                        start,
                        end,
                        is_hidden: false,
                    });
                    let _ = this.update(cx, |this, cx| this.set_link(link, cx));
                }));
            }
        }
    }

    fn set_link(&mut self, link: Option<Hovered>, cx: &mut Context<Self>) {
        if self.hover.link != link {
            self.hover.link = link;
            cx.notify();
        }
    }

    pub(super) fn open_link(&mut self, modifiers: Modifiers, cx: &mut Context<Self>) {
        if !self.has_open_link(modifiers) {
            return;
        }
        let Some(link) = &self.hover.link else {
            return;
        };
        let target = link.target.clone();
        if let Target::Ssh(url) = &target {
            cx.emit(match ssh::ssh_link(url) {
                Ok(link) => TerminalEvent::OpenSshLink(link),
                Err(error) => TerminalEvent::Notify(error.to_string()),
            });
            return;
        }
        // Finding an app to open it can take a while.
        let opened = cx.background_spawn(async move {
            match &target {
                Target::Web(url) => host::open_url(url),
                Target::Path(path) => host::open_path(path),
                Target::Ssh(_) => Ok(()),
            }
            .map_err(|error| error.to_string())
        });
        cx.spawn(async move |this, cx| {
            if let Err(error) = opened.await {
                let _ = this.update(cx, |_, cx| cx.emit(TerminalEvent::Notify(error)));
            }
        })
        .detach();
    }

    /// Where an OSC 8 link goes, since its text can say anything.
    pub(super) fn render_link_target(&self) -> Option<impl IntoElement + use<>> {
        let link = self.hover.link.as_ref().filter(|link| link.is_hidden)?;
        let (Target::Web(url) | Target::Ssh(url)) = &link.target else {
            return None;
        };
        let colors = &self.palette;
        Some(
            div()
                .id("link-target")
                .absolute()
                .left_0()
                .bottom_0()
                .max_w_full()
                .px_2()
                .py_1()
                .text_size(px(11.))
                .truncate()
                .bg(gpui::Hsla { a: 1., ..colors.background })
                .text_color(hsla(&self.config.foreground_color))
                .border_1()
                .border_color(colors.border)
                .child(SharedString::from(url.clone())),
        )
    }
}

fn resolve(cwd: Option<&Path>, path: &str) -> Option<PathBuf> {
    host::path_links(cwd, &[path]).into_iter().next().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_schemes_become_targets() {
        assert_eq!(
            target_of("https://a.b"),
            Some(Target::Web("https://a.b".into()))
        );
        assert_eq!(
            target_of("ssh://a"),
            Some(Target::Ssh("ssh://a".into()))
        );
        for url in ["file:///etc/passwd", "javascript:alert(1)", "vanitty-image:1/0", "x"] {
            assert_eq!(target_of(url), None);
        }
    }

    #[test]
    fn file_urls_become_paths() {
        let path = |url| file_url_path(url);
        assert_eq!(path("file://host/a%20b/c").as_deref(), Some("/a b/c"));
        assert_eq!(path("file:///x%zz").as_deref(), Some("/x%zz"));
        assert_eq!(path("file://host"), None);
        assert_eq!(path("https://a/b"), None);
    }

    #[test]
    fn modifiers_for_web_links() {
        let ctrl = Modifiers {
            control: true,
            ..Modifiers::default()
        };
        assert!(is_held(LinkModifier::None, Modifiers::default()));
        assert!(is_held(LinkModifier::Ctrl, ctrl));
        assert!(!is_held(LinkModifier::Alt, ctrl));
    }
}
