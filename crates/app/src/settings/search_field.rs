//! The search fields of the sidebar and the keybindings page.

use gpui::{
    App, AppContext as _, Entity, Focusable as _, ParentElement as _, Styled as _, Window, div,
};
use gpui_kit::component::input::{Input, InputState};

use super::theme::DIM;
use super::ui::{IconName, dp, field_frame, icon};

pub fn new(placeholder: &'static str, window: &mut Window, cx: &mut App) -> Entity<InputState> {
    cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
}

/// Empties the field. False when it already was.
pub fn clear(input: &Entity<InputState>, window: &mut Window, cx: &mut App) -> bool {
    let filled = !input.read(cx).value().is_empty();
    if filled {
        input.update(cx, |input, cx| input.set_value("", window, cx));
    }
    filled
}

pub fn search_field(
    input: &Entity<InputState>,
    label: &'static str,
    window: &Window,
    cx: &App,
) -> gpui::Div {
    field_frame(input.focus_handle(cx).is_focused(window), false)
        .px(dp(10.))
        .gap(dp(8.))
        .child(icon(IconName::Search, 14.).text_color(DIM))
        .child(
            div().flex_1().min_w_0().child(
                Input::new(input)
                    .appearance(false)
                    .aria_label(label)
                    .p_0()
                    .text_size(dp(13.)),
            ),
        )
}
