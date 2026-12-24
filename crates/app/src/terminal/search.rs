//! The search box and stepping through what it finds.

use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    AppContext as _, Context, Entity, Focusable as _, InteractiveElement as _, IntoElement,
    KeyDownEvent, MouseButton, ParentElement as _, SharedString, Styled as _, Subscription, Task,
    Window, div,
};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, IconName, Selectable as _, Sizable as _};
use vanitty_term::{Found, Goal, MAX_MATCHES, Search, SearchFlags};

use super::TerminalView;
use crate::ui::dp;

/// How long output must settle before its matches are counted again.
const SETTLE: Duration = Duration::from_millis(200);

/// The open search box.
pub struct SearchBox {
    input: Entity<InputState>,
    flags: SearchFlags,
    compiled: Option<Search>,
    is_empty: bool,
    found: Found,
    /// The search going on, which stops when its token is dropped.
    running: Option<(Arc<()>, Task<()>)>,
    /// Where to go once that is done.
    waiting: Option<Goal>,
    /// How long the last search took.
    took: Duration,
    recount: Option<Task<()>>,
    _changes: Subscription,
}

impl SearchBox {
    pub fn compiled(&self) -> Option<&Search> {
        self.compiled.as_ref()
    }

    fn results(&self) -> String {
        if self.is_empty {
            return String::new();
        }
        if self.compiled.is_none() {
            return "Invalid regex".to_owned();
        }
        if self.running.is_some() && self.found.count == 0 {
            return "Searching...".to_owned();
        }
        results_text(self.found)
    }
}

fn results_text(Found { count, current }: Found) -> String {
    // The search stops counting there.
    let more = if count >= MAX_MATCHES { "+" } else { "" };
    match (current, count) {
        (_, 0) => "No results".to_owned(),
        (Some(current), _) => format!("{} of {count}{more}", current + 1),
        (None, 1) => "1 result".to_owned(),
        (None, _) => format!("{count}{more} results"),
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
                found: Found::default(),
                running: None,
                waiting: None,
                took: Duration::ZERO,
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
        search.waiting = None;
        self.find(Goal::Nearest, cx);
    }

    /// Searches in the background, instead of any search still going on.
    fn find(&mut self, goal: Goal, cx: &mut Context<Self>) {
        let Some(search) = &mut self.search else {
            return;
        };
        let Some(compiled) = search.compiled.clone() else {
            search.running = None;
            search.found = Found::default();
            self.session.term().lock().selection = None;
            cx.notify();
            return;
        };
        let wanted = Arc::new(());
        let still_wanted = Arc::downgrade(&wanted);
        let searcher = self.session.searcher();
        let start = Instant::now();
        let result = cx.background_spawn(async move {
            searcher.run(&compiled, goal, || still_wanted.strong_count() > 0)
        });
        let task = cx.spawn(async move |this, cx| {
            let Some(found) = result.await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                let Some(search) = &mut this.search else {
                    return;
                };
                search.running = None;
                search.found = found;
                search.took = start.elapsed();
                if let Some(goal) = search.waiting.take() {
                    this.find(goal, cx);
                }
                cx.notify();
            });
        });
        search.running = Some((wanted, task));
    }

    /// Counts again once output settles, if searching.
    pub(super) fn search_soon(&mut self, cx: &mut Context<Self>) {
        let Some(search) = self.search.as_mut().filter(|s| s.recount.is_none()) else {
            return;
        };
        // Output waits for a search, so a slow one must leave it time.
        let settle = SETTLE.max(search.took * 4);
        search.recount = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(settle).await;
            let _ = this.update(cx, |this, cx| {
                let Some(search) = &mut this.search else {
                    return;
                };
                search.recount = None;
                if search.running.is_none() {
                    this.find(Goal::Count, cx);
                }
            });
        }));
    }

    fn next_match(&mut self, is_backwards: bool, cx: &mut Context<Self>) {
        let goal = if is_backwards {
            Goal::Previous
        } else {
            Goal::Next
        };
        match &mut self.search {
            Some(search) if search.running.is_some() => search.waiting = Some(goal),
            _ => self.find(goal, cx),
        }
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
                .right(dp(18.))
                .flex()
                .items_center()
                .gap_1()
                .px_1p5()
                .py_1()
                .text_size(dp(12.))
                .font_family(theme.font_family.clone())
                .bg(theme.background)
                .text_color(theme.foreground)
                .border_1()
                .border_color(theme.border)
                .rounded_md()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .capture_key_down(cx.listener(Self::search_key))
                .child(div().w(dp(160.)).child(Input::new(&search.input).small()))
                .child(flag("case", "Aa", "Match Case", |f| &mut f.case_sensitive))
                .child(flag("word", "ab", "Match Whole Word", |f| {
                    &mut f.whole_word
                }))
                .child(flag("regex", ".*", "Use Regular Expression", |f| {
                    &mut f.regex
                }))
                .child(
                    div()
                        .min_w(dp(70.))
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
    use super::*;

    #[test]
    fn counts_read_well() {
        let results_text = |current, count| results_text(Found { count, current });
        assert_eq!(results_text(None, 0), "No results");
        assert_eq!(results_text(Some(1), 5), "2 of 5");
        assert_eq!(results_text(None, 5), "5 results");
        assert_eq!(results_text(Some(0), MAX_MATCHES), "1 of 20000+");
    }
}
