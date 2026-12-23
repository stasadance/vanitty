//! Text fields that stay in step with a setting.

use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, Focusable as _, IntoElement as _,
    ParentElement as _, PathPromptOptions, Pixels, Render, SharedString, Styled as _, Subscription,
    Window, div, prelude::FluentBuilder as _,
};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use serde_json::Value;

use crate::settings::binding::Binding;
use crate::settings::ui::{IconName, field_frame, icon_button};
use crate::store::Store;
use crate::ui::dp;

type Read = Rc<dyn Fn(&App) -> SharedString>;
/// Stores the text. False when it was refused.
type Write = Rc<dyn Fn(&str, &mut App) -> bool>;

#[derive(Clone, Default)]
#[allow(clippy::struct_excessive_bools)] // independent switches
pub struct TextOptions {
    pub placeholder: SharedString,
    /// Store every edit; otherwise only on Enter and on leaving the field.
    pub live: bool,
    pub right: bool,
    /// Read by screen readers.
    pub label: SharedString,
    pub interface_font: bool,
    /// Empty the field once its text is stored, to add another.
    pub clear: bool,
}

/// An input that shows `read` whenever it isn't being typed in, and hands
/// edits to `write`.
pub struct TextInput {
    input: Entity<InputState>,
    options: TextOptions,
    read: Read,
    write: Write,
    /// The last text that came from or went to the setting.
    synced: SharedString,
    refused: bool,
    _subscriptions: [Subscription; 3],
}

impl TextInput {
    pub fn new(
        options: TextOptions,
        read: Read,
        write: Write,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let synced = read(cx);
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(options.placeholder.clone())
                .default_value(synced.clone())
        });
        let events = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| {
            match event {
                InputEvent::Change if this.options.live => this.store(cx),
                InputEvent::PressEnter { .. } => {
                    this.store(cx);
                    if this.options.clear && !this.refused {
                        this.set_text("", window, cx);
                    }
                }
                InputEvent::Blur => {
                    this.store(cx);
                    // Refused text stays, next to its error message.
                    if !this.refused {
                        this.sync(window, cx);
                    }
                }
                InputEvent::Focus | InputEvent::Change => {}
            }
            cx.notify();
        });
        let store = cx.observe_global_in::<Store>(window, |this, window, cx| {
            // What's being typed stays until it's stored.
            let is_pending = this.refused || this.text(cx) != this.synced;
            if !(is_pending && this.is_focused(window, cx)) {
                this.sync(window, cx);
            }
        });
        // Text that waits for Enter or Blur is stored when its page or window
        // goes away too.
        let release = cx.on_release(Self::store);
        Self {
            input,
            options,
            read,
            write,
            synced,
            refused: false,
            _subscriptions: [events, store, release],
        }
    }

    /// The state of the input itself, for controls around it.
    pub fn state(&self) -> &Entity<InputState> {
        &self.input
    }

    pub fn is_focused(&self, window: &Window, cx: &App) -> bool {
        self.input.focus_handle(cx).is_focused(window)
    }

    pub fn text(&self, cx: &App) -> SharedString {
        self.input.read(cx).value()
    }

    /// Replaces the text, as after adding what was typed to a list.
    pub fn set_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.synced = text.to_owned().into();
        self.input
            .update(cx, |input, cx| input.set_value(text.to_owned(), window, cx));
    }

    fn store(&mut self, cx: &mut App) {
        let text = self.text(cx);
        if text != self.synced {
            self.synced = text.clone();
            self.refused = !(self.write)(&text, cx);
        }
    }

    /// Takes the setting's value.
    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.refused = false;
        let value = (self.read)(cx);
        if value != self.text(cx) {
            self.set_text(&value, window, cx);
        }
        cx.notify();
    }
}

impl Render for TextInput {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl gpui::IntoElement {
        div().w_full().child(
            Input::new(&self.input)
                .appearance(false)
                .aria_label(self.options.label.clone())
                .p_0()
                .h_full()
                .text_size(dp(12.))
                .when(self.options.right, gpui::Styled::text_right)
                .when(!self.options.interface_font, |i| {
                    i.font_family(crate::fonts::BUNDLED_MONO)
                }),
        )
    }
}

/// A [`TextInput`] kept as long as it's on screen.
pub fn text_input(
    id: SharedString,
    options: TextOptions,
    read: impl Fn(&App) -> SharedString + 'static,
    write: impl Fn(&str, &mut App) -> bool + 'static,
    window: &mut Window,
    cx: &mut App,
) -> Entity<TextInput> {
    window.use_keyed_state(id, cx, |window, cx| {
        TextInput::new(options, Rc::new(read), Rc::new(write), window, cx)
    })
}

/// A frame around an input, `None` wide to fill its row.
pub fn field_box(
    input: &Entity<TextInput>,
    invalid: bool,
    width: Option<Pixels>,
    window: &Window,
    cx: &App,
) -> gpui::Div {
    field_frame(input.read(cx).is_focused(window, cx), invalid)
        .px(dp(10.))
        .gap(dp(6.))
        .map(|d| match width {
            Some(width) => d.w(width).max_w_full(),
            None => d.flex_1().min_w_0(),
        })
        .child(input.clone())
}

/// A framed text field over a string setting.
pub fn text_field(
    binding: &Binding,
    options: TextOptions,
    nullable: bool,
    width: Option<Pixels>,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Div {
    let (read, write) = (binding.clone(), binding.clone());
    let input = text_input(
        binding.id("text"),
        options,
        move |cx| read.text(cx),
        move |text, cx| write.set(string_or_null(text, nullable), cx),
        window,
        cx,
    );
    field_box(&input, binding.error(cx).is_some(), width, window, cx)
}

fn string_or_null(text: &str, nullable: bool) -> Value {
    if nullable && text.is_empty() {
        Value::Null
    } else {
        Value::from(text)
    }
}

pub fn setting(
    binding: &Binding,
    placeholder: &'static str,
    nullable: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let options = TextOptions {
        placeholder: placeholder.into(),
        live: true,
        ..TextOptions::default()
    };
    text_field(binding, options, nullable, Some(dp(230.)), window, cx).into_any_element()
}

/// A text field with a button that opens the system's file or folder picker.
pub fn path(
    binding: &Binding,
    directory: bool,
    placeholder: &'static str,
    nullable: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let options = TextOptions {
        placeholder: placeholder.into(),
        live: true,
        ..TextOptions::default()
    };
    let target = binding.clone();
    let (name, label) = if directory {
        (IconName::Folder, "Choose a folder")
    } else {
        (IconName::File, "Choose a file")
    };
    text_field(binding, options, nullable, Some(dp(260.)), window, cx)
        .pr(dp(2.))
        .child(
            icon_button(binding.id("browse"), name, label, move |_, _, cx| {
                let picked = cx.prompt_for_paths(PathPromptOptions {
                    files: !directory,
                    directories: directory,
                    multiple: false,
                    prompt: None,
                });
                let target = target.clone();
                cx.spawn(async move |cx| {
                    if let Ok(Ok(Some(paths))) = picked.await
                        && let Some(path) = paths.first()
                    {
                        let path = path.to_string_lossy().into_owned();
                        cx.update(|cx| {
                            target.set(path, cx);
                        });
                    }
                })
                .detach();
            })
            .size(dp(22.)),
        )
        .into_any_element()
}
