//! The search box and stepping through what it finds.

use std::time::Duration;

use gpui::{
    AppContext as _, Context, Entity, Focusable as _, InteractiveElement as _, IntoElement,
    KeyDownEvent, MouseButton, ParentElement as _, SharedString, Styled as _, Subscription, Task,
    Window, div, px,
};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, IconName, Selectable as _, Sizable as _};
use vanitty_term::alacritty_terminal::grid::Dimensions as _;
use vanitty_term::alacritty_terminal::index::{Column, Point, Side};
use vanitty_term::alacritty_terminal::selection::{Selection, SelectionType};
use vanitty_term::alacritty_terminal::term::search::Match;
use vanitty_term::{MAX_MATCHES, Search, SearchFlags};

use super::TerminalView;
use super::frame::point_at;

/// How long output must settle before its matches are counted again.
const SETTLE: Duration = Duration::from_millis(200);

/// The open search box. The current match is the terminal's selection, which
/// moves along when output scrolls it.
pub struct SearchBox {
    input: Entity<InputState>,
    flags: SearchFlags,
    compiled: Option<Search>,
    is_empty: bool,
    matches: Vec<Match>,
    current: Option<usize>,
    recount: Option<Task<()>>,
    _changes: Subscription,
}

impl SearchBox {
    pub fn compiled(&mut self) -> Option<&mut Search> {
        self.compiled.as_mut()
    }

    fn results(&self) -> String {
        if self.is_empty {
            return String::new();
        }
        if self.compiled.is_none() {
            return "Invalid regex".to_owned();
        }
        results_text(self.current, self.matches.len())
    }
}

fn results_text(current: Option<usize>, count: usize) -> String {
    // The search stops counting there.
    let more = if count >= MAX_MATCHES { "+" } else { "" };
    match (current, count) {
        (_, 0) => "No results".to_owned(),
        (Some(current), _) => format!("{} of {count}{more}", current + 1),
        (None, 1) => "1 result".to_owned(),
        (None, _) => format!("{count}{more} results"),
    }
}

/// The match to go to from `from`, around the ends. Going forward it is the
/// first one at or after it, going back the last one before it.
fn step(matches: &[Match], from: Point, is_backwards: bool) -> Option<usize> {
    let after = matches.partition_point(|found| *found.start() < from);
    match (matches.len(), is_backwards) {
        (0, _) => None,
        (count, true) => Some(after.checked_sub(1).unwrap_or(count - 1)),
        (count, false) => Some(if after == count { 0 } else { after }),
    }
}

impl TerminalView {
    pub(super) fn open_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.search.is_none() {
            let input = cx.new(|cx| InputState::new(window, cx).placeholder("Search"));
            let changes = cx.subscribe(&input, |this, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    this.search_changed(cx);
                }
            });
            self.search = Some(SearchBox {
                input,
                flags: SearchFlags::default(),
                compiled: None,
                is_empty: true,
                matches: Vec::new(),
                current: None,
                recount: None,
                _changes: changes,
            });
        }
        if let Some(search) = &self.search {
            search.input.update(cx, |input, cx| {
                input.set_selected_range(0..input.value().len(), cx);
            });
            search.input.focus_handle(cx).focus(window, cx);
        }
        cx.notify();
    }

    /// Closes the box; false when it wasn't open. The current match stays
    /// selected.
    pub(super) fn close_search(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.search.take().is_none() {
            return false;
        }
        self.focus.focus(window, cx);
        cx.notify();
        true
    }

    /// The text or a switch changed: looks again from the current match.
    fn search_changed(&mut self, cx: &mut Context<Self>) {
        let Some(search) = &mut self.search else {
            return;
        };
        let text = search.input.read(cx).value();
        search.is_empty = text.is_empty();
        search.compiled = Search::new(&text, search.flags);
        self.find_matches();
        let from = self.selection_start().unwrap_or_else(|| {
            let term = self.session.term().lock();
            point_at(term.grid().display_offset(), 0, 0)
        });
        self.go_to_match(from, false, cx);
    }

    fn selection_start(&self) -> Option<Point> {
        let term = self.session.term().lock();
        let range = term.selection.as_ref()?.to_range(&term)?;
        Some(range.start)
    }

    fn find_matches(&mut self) {
        let start = self.selection_start();
        let Some(search) = &mut self.search else {
            return;
        };
        let term = self.session.term().lock();
        let matches = search.compiled.as_mut().map(|s| s.all(&term));
        search.matches = matches.unwrap_or_default();
        search.current = search
            .matches
            .iter()
            .position(|found| Some(*found.start()) == start);
    }

    /// Counts again once output settles, if searching.
    pub(super) fn search_soon(&mut self, cx: &mut Context<Self>) {
        let Some(search) = self.search.as_mut().filter(|s| s.recount.is_none()) else {
            return;
        };
        search.recount = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SETTLE).await;
            let _ = this.update(cx, |this, cx| {
                this.find_matches();
                if let Some(search) = &mut this.search {
                    search.recount = None;
                }
                cx.notify();
            });
        }));
    }

    fn next_match(&mut self, is_backwards: bool, cx: &mut Context<Self>) {
        self.find_matches();
        let from = self.selection_start().unwrap_or_else(|| {
            let term = self.session.term().lock();
            let last = term.screen_lines() - 1;
            let row = if is_backwards { last } else { 0 };
            point_at(term.grid().display_offset(), 0, row)
        });
        let is_on_match = self.search.as_ref().is_some_and(|s| s.current.is_some());
        let from = if is_on_match && !is_backwards {
            Point::new(from.line, from.column + Column(1))
        } else {
            from
        };
        self.go_to_match(from, is_backwards, cx);
    }

    fn go_to_match(&mut self, from: Point, is_backwards: bool, cx: &mut Context<Self>) {
        let Some(search) = &mut self.search else {
            return;
        };
        search.current = step(&search.matches, from, is_backwards);
        let mut term = self.session.term().lock();
        term.selection = None;
        if let Some(found) = search.current.map(|index| &search.matches[index]) {
            let mut selection = Selection::new(SelectionType::Simple, *found.start(), Side::Left);
            selection.update(*found.end(), Side::Right);
            term.selection = Some(selection);
            term.scroll_to_point(*found.start());
        }
        cx.notify();
    }

    fn toggle_flag(&mut self, flag: fn(&mut SearchFlags) -> &mut bool, cx: &mut Context<Self>) {
        if let Some(search) = &mut self.search {
            let flag = flag(&mut search.flags);
            *flag = !*flag;
            self.search_changed(cx);
        }
    }

    fn search_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "escape" => {
                self.close_search(window, cx);
            }
            "enter" => self.next_match(event.keystroke.modifiers.shift, cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    pub(super) fn render_search(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let search = self.search.as_ref()?;
        let flag = |id: &'static str,
                    label: &'static str,
                    tooltip: &'static str,
                    flag: fn(&mut SearchFlags) -> &mut bool| {
            let mut flags = search.flags;
            Button::new(id)
                .ghost()
                .xsmall()
                .label(label)
                .tooltip(tooltip)
                .selected(*flag(&mut flags))
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_flag(flag, cx)))
        };
        let button = |id: &'static str, icon: IconName, tooltip: &'static str| {
            Button::new(id).ghost().xsmall().icon(icon).tooltip(tooltip)
        };
        let theme = cx.theme();
        let next = |back: bool| cx.listener(move |this, _, _, cx| this.next_match(back, cx));
        Some(
            div()
                .id("search")
                .occlude()
                .absolute()
                .top_1()
                .right(px(18.))
                .flex()
                .items_center()
                .gap_1()
                .px_1p5()
                .py_1()
                .text_size(px(12.))
                .font_family(theme.font_family.clone())
                .bg(theme.background)
                .text_color(theme.foreground)
                .border_1()
                .border_color(theme.border)
                .rounded_md()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .capture_key_down(cx.listener(Self::search_key))
                .child(div().w(px(160.)).child(Input::new(&search.input).small()))
                .child(flag("case", "Aa", "Match Case", |f| &mut f.case_sensitive))
                .child(flag("word", "ab", "Match Whole Word", |f| {
                    &mut f.whole_word
                }))
                .child(flag("regex", ".*", "Use Regular Expression", |f| {
                    &mut f.regex
                }))
                .child(
                    div()
                        .min_w(px(70.))
                        .text_center()
                        .text_color(theme.muted_foreground)
                        .child(SharedString::from(search.results())),
                )
                .child(button("previous", IconName::ArrowUp, "Previous Match").on_click(next(true)))
                .child(button("next", IconName::ArrowDown, "Next Match").on_click(next(false)))
                .child(
                    button("close", IconName::Close, "Close").on_click(cx.listener(
                        |this, _, window, cx| {
                            this.close_search(window, cx);
                        },
                    )),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use vanitty_term::alacritty_terminal::index::Line;

    use super::*;

    #[test]
    fn counts_read_well() {
        assert_eq!(results_text(None, 0), "No results");
        assert_eq!(results_text(Some(1), 5), "2 of 5");
        assert_eq!(results_text(None, 5), "5 results");
        assert_eq!(results_text(Some(0), MAX_MATCHES), "1 of 20000+");
    }

    #[test]
    fn steps_wrap_around() {
        let at = |line| Point::new(Line(line), Column(3));
        let matches: Vec<Match> = [-5, 0, 2].map(|line| at(line)..=at(line)).into();
        assert_eq!(step(&matches, at(0), false), Some(1));
        assert_eq!(step(&matches, at(1), false), Some(2));
        assert_eq!(step(&matches, at(3), false), Some(0));
        assert_eq!(step(&matches, at(0), true), Some(0));
        assert_eq!(step(&matches, at(-5), true), Some(2));
        assert_eq!(step(&[], at(0), true), None);
    }
}
