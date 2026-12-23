//! The Keybindings page: every command with its shortcuts.

use gpui::{
    AnyElement, App, Context, Entity, InteractiveElement as _, IntoElement, KeystrokeEvent,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, div, prelude::FluentBuilder as _, px,
};
use gpui_kit::component::input::{InputEvent, InputState};
use vanitty_config::registry::matches_words;
use vanitty_config::{Command, KeyEditor, key_caps};

use super::controls::segmented;
use super::row::error_line;
use super::search_field::{self, search_field};
use super::shortcut::{chips, key_of, shortcut_error};
use super::theme::{BG2, BORDER, BORDER3, DIM, LILAC, MUTED, TAG_AMBER, WARN};
use super::ui::{
    IconName, Tone, button, card, column, divide, dot, empty, icon, icon_button, medium, mono,
    platform_name, pressable, row, tag, tooltip,
};
use crate::store::{PLATFORM, Store};

const FILTERS: [&str; 3] = ["All", "Modified", "Conflicts"];

/// Width of the shortcut column.
const SHORTCUTS: f32 = 300.;

/// Listening for a shortcut.
enum Recording {
    /// The next key press filters the list.
    Find,
    /// The next key press becomes a shortcut of `command`, in place of `old`.
    Set {
        command: Command,
        old: Option<String>,
        /// A key that's taken, waiting for a decision.
        taken: Option<(String, Command)>,
        error: Option<&'static str>,
    },
}

impl Recording {
    /// Whether it's for this shortcut of a command.
    fn is_for(&self, c: &Command, key: Option<&str>) -> bool {
        matches!(self, Self::Set { command, old, .. } if command == c && old.as_deref() == key)
    }
}

pub struct KeybindingsPage {
    editor: KeyEditor,
    search: Entity<InputState>,
    filter: usize,
    found_key: Option<String>,
    recording: Option<Recording>,
    _subscriptions: [Subscription; 3],
}

/// The heading a command goes under.
fn group(command: &Command) -> &'static str {
    match command {
        Command::WithProfile(..) => "Profiles",
        _ => match command.id().split(':').next() {
            Some("window") => "Window",
            Some("app") => "App",
            Some("zoom") => "Zoom",
            Some("tab") => "Tabs",
            Some("pane") => "Panes",
            Some("editor") => "Editor",
            _ => "Other",
        },
    }
}

/// Whether a command, its id or one of its shortcuts has all searched words.
fn matches(editor: &KeyEditor, command: &Command, query: &str) -> bool {
    let caps: Vec<String> = editor
        .keys(command)
        .map(|key| format!("{key} {}", key_caps(PLATFORM, key).join(" ")))
        .collect();
    let (label, id) = (command.label(), command.id());
    let mut texts: Vec<&str> = vec![&label, &id, group(command)];
    texts.extend(caps.iter().map(String::as_str));
    matches_words(query, &texts)
}

/// Whether any command's keys differ from the defaults.
pub fn is_modified(cx: &App) -> bool {
    !Store::global(cx).user_bindings.is_empty()
}

impl KeybindingsPage {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = search_field::new("Search commands or keys", window, cx);
        let typed = cx.subscribe(&search, |_, _, _: &InputEvent, cx| cx.notify());
        let store = cx.observe_global::<Store>(|this, cx| {
            this.editor = KeyEditor::new(PLATFORM, &Store::global(cx).user_bindings);
            cx.notify();
        });
        let own_window = window.window_handle();
        let page = cx.entity().downgrade();
        let keys = cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() == own_window {
                // The page is gone along with its window.
                let _ = page.update(cx, |page, cx| page.on_key(event, cx));
            }
        });
        Self {
            editor: KeyEditor::new(PLATFORM, &Store::global(cx).user_bindings),
            search,
            filter: 0,
            found_key: None,
            recording: None,
            _subscriptions: [typed, store, keys],
        }
    }

    /// The commands that match a search made in the sidebar.
    pub fn matching(&self, query: &str, cx: &App) -> Vec<Command> {
        let mut commands = self.commands(cx);
        commands.retain(|c| matches(&self.editor, c, query));
        commands
    }

    fn commands(&self, cx: &App) -> Vec<Command> {
        let profiles = &Store::global(cx).settings.profiles;
        self.editor
            .commands(profiles.iter().map(|p| p.name.as_str()))
    }

    /// Rows of the first commands that match, for the search results.
    pub fn result_rows(&self, query: &str, most: usize, cx: &mut Context<Self>) -> Vec<AnyElement> {
        self.matching(query, cx)
            .iter()
            .take(most)
            .map(|command| self.command_row(command, cx))
            .collect()
    }

    /// Searches this page.
    pub fn set_search(&self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.search
            .update(cx, |input, cx| input.set_value(text.to_owned(), window, cx));
        cx.notify();
    }

    /// Stops listening for keys, as when leaving the page.
    pub fn stop(&mut self, cx: &mut Context<Self>) {
        self.recording = None;
        cx.notify();
    }

    fn on_key(&mut self, event: &KeystrokeEvent, cx: &mut Context<Self>) {
        let Some(recording) = &mut self.recording else {
            return;
        };
        let key = key_of(&event.keystroke);
        match recording {
            // The buttons of the question work as usual.
            Recording::Set { taken: Some(_), .. } if key != "esc" => return,
            _ if key == "esc" => self.recording = None,
            _ if key.is_empty() => {}
            Recording::Find => {
                self.found_key = Some(key);
                self.recording = None;
            }
            Recording::Set {
                command,
                old,
                taken,
                error,
            } => {
                *error = shortcut_error(&event.keystroke);
                if error.is_none() {
                    if let Some(other) = self.editor.conflict(&key, command) {
                        *taken = Some((key, other.clone()));
                    } else {
                        let (command, old) = (command.clone(), old.clone());
                        self.assign(&command, old.as_deref(), &key, cx);
                    }
                }
            }
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn assign(&mut self, command: &Command, old: Option<&str>, key: &str, cx: &mut Context<Self>) {
        self.recording = None;
        self.edit(cx, |editor| editor.assign(command, old, key));
    }

    /// Changes the shortcuts and saves them.
    fn edit(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut KeyEditor)) {
        change(&mut self.editor);
        Store::update_keybindings(cx, self.editor.user_bindings());
        cx.notify();
    }

    fn record(&mut self, command: &Command, old: Option<String>, cx: &mut Context<Self>) {
        self.recording = Some(Recording::Set {
            command: command.clone(),
            old,
            taken: None,
            error: None,
        });
        cx.notify();
    }

    fn toolbar(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let finding = matches!(self.recording, Some(Recording::Find));
        let label = match (&self.found_key, finding) {
            (_, true) => "Press keys…".into(),
            (Some(key), false) => key_caps(PLATFORM, key).join(" + "),
            (None, false) => "Find by keys".to_owned(),
        };
        let find = cx.listener(move |this, _, _, cx| {
            this.recording = (!finding && this.found_key.is_none()).then_some(Recording::Find);
            this.found_key = None;
            cx.notify();
        });
        let icon = if self.found_key.is_some() {
            IconName::X
        } else {
            IconName::Keyboard
        };
        let segments: Vec<_> = FILTERS
            .iter()
            .enumerate()
            .map(|(i, label)| (*label, None, i == self.filter))
            .collect();
        let this = cx.entity();
        row()
            .gap(px(8.))
            .child(
                search_field(&self.search, "Search commands or keys", window, cx)
                    .flex_1()
                    .min_w_0()
                    .h(px(30.)),
            )
            .child(
                button("find-keys", Tone::Normal, Some(icon), label, find)
                    .h(px(30.))
                    .when(finding || self.found_key.is_some(), |b| {
                        b.border_color(LILAC)
                    }),
            )
            .child(segmented(&"key-filter".into(), &segments, move |i, cx| {
                this.update(cx, |this, cx| {
                    this.filter = i;
                    cx.notify();
                });
            }))
    }

    fn command_row(&self, command: &Command, cx: &mut Context<Self>) -> AnyElement {
        let id = command.id().into_owned();
        let changed = self.editor.is_modified(command);
        let keys: Vec<String> = self.editor.keys(command).map(str::to_owned).collect();
        let conflicts: Vec<_> = keys
            .iter()
            .filter_map(|key| {
                let other = self.editor.conflict(key, command)?;
                Some(self.conflict_bar(command, key, other, cx))
            })
            .collect();
        let shortcuts: Vec<_> = keys
            .iter()
            .map(|key| self.shortcut(command, key, cx))
            .collect();
        let adding = self
            .recording
            .as_ref()
            .is_some_and(|r| r.is_for(command, None));
        let add = {
            let command = command.clone();
            cx.listener(move |this, _, _, cx| this.record(&command, None, cx))
        };
        let reset = {
            let command = command.clone();
            cx.listener(move |this, _, _, cx| this.edit(cx, |editor| editor.reset(&command)))
        };
        let label = row()
            .flex_1()
            .min_w_0()
            .relative()
            .gap(px(8.))
            .text_size(px(13.))
            .when(changed, |d| d.child(dot().absolute().left(px(-12.))))
            .child(medium(command.label().into_owned()).flex_none())
            .child(
                mono()
                    .text_size(px(10.5))
                    .text_color(DIM)
                    .truncate()
                    .child(id.clone()),
            );
        column()
            .debug_selector(|| format!("command:{id}"))
            .child(
                row()
                    .min_h(px(42.))
                    .py(px(6.))
                    .pl(px(16.))
                    .pr(px(10.))
                    .gap(px(10.))
                    .child(label)
                    .child(
                        row()
                            .w(px(SHORTCUTS))
                            .flex_none()
                            .flex_wrap()
                            .gap(px(6.))
                            .when(keys.is_empty() && !adding, |d| {
                                d.child(
                                    div()
                                        .text_size(px(12.))
                                        .italic()
                                        .text_color(DIM)
                                        .child("Unbound"),
                                )
                            })
                            .children(shortcuts)
                            .when(adding, |d| d.child(listening()))
                            .when(!adding, |d| {
                                d.child(
                                    pressable(
                                        format!("add:{id}"),
                                        format!("Add a shortcut for {}", command.label()),
                                        add,
                                    )
                                    .justify_center()
                                    .size(px(26.))
                                    .rounded(px(7.))
                                    .border_1()
                                    .border_dashed()
                                    .border_color(BORDER3)
                                    .hover(|s| s.bg(BG2))
                                    .tooltip(tooltip("Add a shortcut"))
                                    .child(icon(IconName::Plus, 12.).text_color(MUTED)),
                                )
                            }),
                    )
                    .child(if changed {
                        icon_button(
                            format!("reset:{id}"),
                            IconName::RotateCcw,
                            "Reset to default",
                            reset,
                        )
                        .into_any_element()
                    } else {
                        div().size(px(26.)).flex_none().into_any_element()
                    }),
            )
            .children(self.question(command, cx))
            .children(conflicts)
            .into_any_element()
    }

    /// Key caps that record a new shortcut when pressed, and a remove button.
    fn shortcut(&self, command: &Command, key: &str, cx: &mut Context<Self>) -> AnyElement {
        if self
            .recording
            .as_ref()
            .is_some_and(|r| r.is_for(command, Some(key)))
        {
            return listening().into_any_element();
        }
        let id = format!("{}:{key}", command.id());
        let conflict = self.editor.conflict(key, command).is_some();
        let edit = {
            let (command, key) = (command.clone(), key.to_owned());
            cx.listener(move |this, _, _, cx| this.record(&command, Some(key.clone()), cx))
        };
        let remove = {
            let (command, key) = (command.clone(), key.to_owned());
            cx.listener(move |this, _, _, cx| this.edit(cx, |editor| editor.remove(&command, &key)))
        };
        let group = SharedString::from(id.clone());
        row()
            .group(group.clone())
            .relative()
            .child(
                pressable(format!("edit:{id}"), format!("Change {key}"), edit)
                    .rounded(px(7.))
                    .hover(|s| s.opacity(0.85))
                    .tooltip(tooltip("Press to change"))
                    .child(chips(key).when(conflict, |d| d.border_color(WARN))),
            )
            .child(
                pressable(format!("remove:{id}"), format!("Remove {key}"), remove)
                    .absolute()
                    .top(px(-6.))
                    .right(px(-6.))
                    .justify_center()
                    .size(px(16.))
                    .rounded(px(8.))
                    .bg(super::theme::BG3)
                    .border_1()
                    .border_color(BORDER3)
                    .opacity(0.)
                    .group_hover(group, |s| s.opacity(1.))
                    .focus_visible(|s| s.opacity(1.).shadow(super::theme::ring()))
                    .child(icon(IconName::X, 9.).text_color(MUTED)),
            )
            .into_any_element()
    }

    /// Asks what to do about a taken key while recording, or says why a key
    /// can't be used.
    fn question(&self, asked: &Command, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Some(Recording::Set {
            command,
            old,
            taken,
            error,
        }) = &self.recording
        else {
            return None;
        };
        if command != asked {
            return None;
        }
        if let Some(error) = error {
            return Some(
                error_line((*error).into())
                    .pl(px(16.))
                    .pb(px(10.))
                    .into_any_element(),
            );
        }
        let (key, other) = taken.as_ref()?;
        let take = {
            let (command, old, key) = (command.clone(), old.clone(), key.clone());
            cx.listener(move |this, _, _, cx| this.assign(&command, old.as_deref(), &key, cx))
        };
        Some(
            warning(format!(
                "{} is already used by {}.",
                key_caps(PLATFORM, key).join(" + "),
                other.label()
            ))
            .child(button("take-key", Tone::Normal, None, "Use it here", take).h(px(24.)))
            .child(
                button(
                    "leave-key",
                    Tone::Ghost,
                    None,
                    "Cancel",
                    cx.listener(|this, _, _, cx| this.stop(cx)),
                )
                .h(px(24.)),
            )
            .into_any_element(),
        )
    }

    /// Two commands in the file have the same key.
    fn conflict_bar(
        &self,
        command: &Command,
        key: &str,
        other: &Command,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let unbind = |command: &Command, label: String, cx: &mut Context<Self>| {
            let (command, key) = (command.clone(), key.to_owned());
            let id = format!("unbind:{}:{key}:{label}", command.id());
            let unbind = cx.listener(move |this, _, _, cx| {
                this.edit(cx, |editor| editor.remove(&command, &key))
            });
            button(id, Tone::Normal, None, label, unbind).h(px(24.))
        };
        warning(format!(
            "{} is also bound to {}.",
            key_caps(PLATFORM, key).join(" + "),
            other.label()
        ))
        .child(unbind(other, format!("Unbind {}", other.label()), cx))
        .child(unbind(command, "Remove here".into(), cx))
        .into_any_element()
    }
}

fn listening() -> gpui::Div {
    row()
        .h(px(26.))
        .px(px(10.))
        .rounded(px(7.))
        .border_1()
        .border_color(LILAC)
        .bg(super::theme::brand_tint(90., 0.16, 0.12))
        .text_size(px(11.5))
        .text_color(LILAC)
        .child("Press keys… Esc cancels")
}

fn warning(text: impl Into<SharedString>) -> gpui::Div {
    let [color, fill, border] = TAG_AMBER;
    row()
        .mx(px(12.))
        .mb(px(8.))
        .py(px(6.))
        .px(px(10.))
        .gap(px(8.))
        .rounded(px(7.))
        .bg(fill)
        .border_1()
        .border_color(border)
        .text_size(px(12.))
        .text_color(color)
        .child(icon(IconName::TriangleAlert, 13.).text_color(color))
        .child(div().flex_1().min_w_0().child(text.into()))
}

impl Render for KeybindingsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.search.read(cx).value();
        let all = self.commands(cx);
        let changed = all.iter().filter(|c| self.editor.is_modified(c)).count();
        let total = all.len();
        let shown: Vec<Command> = all
            .into_iter()
            .filter(|c| match self.filter {
                1 => self.editor.is_modified(c),
                2 => self.editor.has_conflict(c),
                _ => true,
            })
            .filter(|c| {
                self.found_key
                    .as_ref()
                    .is_none_or(|key| self.editor.keys(c).any(|k| k == key))
            })
            .filter(|c| matches(&self.editor, c, &query))
            .collect();
        let mut rows: Vec<AnyElement> = Vec::new();
        let mut last = "";
        for command in &shown {
            let title = group(command);
            if title != last {
                last = title;
                rows.push(
                    div()
                        .py(px(7.))
                        .px(px(16.))
                        .bg(BG2)
                        .text_size(px(10.5))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(MUTED)
                        .child(title.to_uppercase())
                        .into_any_element(),
                );
            }
            rows.push(self.command_row(command, cx));
        }
        let info = row()
            .mt(px(10.))
            .mx(px(2.))
            .gap(px(6.))
            .text_size(px(12.))
            .text_color(MUTED)
            .child(tag(platform_name(PLATFORM), super::theme::TAG_GREY))
            .child(format!("{total} commands · {changed} modified"));
        let titles = row()
            .mt(px(10.))
            .mb(px(6.))
            .pl(px(16.))
            .pr(px(46.))
            .gap(px(10.))
            .child(super::ui::caption("Command").flex_1())
            .child(super::ui::caption("Shortcut").w(px(SHORTCUTS)));
        column()
            .child(self.toolbar(window, cx))
            .child(info)
            .child(titles)
            .child(
                card()
                    .border_color(BORDER)
                    .when(rows.is_empty(), |d| d.child(empty("No commands match.")))
                    .children(divide(rows)),
            )
    }
}

#[cfg(test)]
mod tests {
    use vanitty_config::Action;

    use super::*;

    #[test]
    fn every_action_has_a_heading() {
        for action in Action::ALL {
            assert_ne!(group(&(*action).into()), "Other", "{}", action.id());
        }
    }

    #[test]
    fn searches_names_ids_and_keys() {
        let editor = KeyEditor::new(PLATFORM, &[]);
        let new_tab = Command::from(Action::TabNew);
        assert!(matches(&editor, &new_tab, "new tab"));
        assert!(matches(&editor, &new_tab, "tab:new"));
        let key = editor.keys(&new_tab).next().unwrap().to_owned();
        assert!(matches(&editor, &new_tab, &key));
        assert!(!matches(&editor, &new_tab, "zoom"));
    }
}
