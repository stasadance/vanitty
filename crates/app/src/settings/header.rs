//! The top of each page with its scope switch.

use gpui::{
    AnyElement, Context, IntoElement, ParentElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _,
};
use serde_json::Value;
use vanitty_config::{Scope, Settings};

use super::controls::{Badge, SelectItem, SelectOptions, select_with};
use super::profile_badge::profile_badge;
use super::theme::{self, LIT_BAR, MUTED, TEXT};
use super::ui::{Tone, button, column, dp, medium, row};
use super::view::SettingsView;
use crate::store::Store;

impl SettingsView {
    /// Picks whose settings to edit.
    pub(super) fn scope_switch(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        const PREFIX: &str = "Scope";
        let settings = &Store::global(cx).settings;
        let base = SelectItem {
            badge: Some(Badge::Base),
            detail: "shared settings".into(),
            prefix: PREFIX,
            ..SelectItem::new(Value::Null, "All profiles")
        };
        let profiles = settings.profiles.iter().enumerate().map(|(i, profile)| {
            let count = Settings::overrides_of(profile).count();
            SelectItem {
                badge: Some(Badge::Profile(Box::new(profile.clone()))),
                prefix: PREFIX,
                detail: match count {
                    0 => "".into(),
                    1 => "1 override".into(),
                    n => format!("{n} overrides").into(),
                },
                ..SelectItem::new(i, profile.name.clone())
            }
        });
        let items = std::iter::once(base).chain(profiles).collect();
        let this = cx.entity().downgrade();
        let scope = self.scope;
        select_with(
            "scope".into(),
            SelectOptions {
                label: "Edit settings for",
                width: 190.,
                menu_width: Some(250.),
                lit: scope != Scope::Default,
                ..SelectOptions::default()
            },
            items,
            move |_| scope_value(scope),
            move |value, cx| {
                let scope = scope_of(&value);
                // Only fails when the window is gone.
                let _ = this.update(cx, |this, cx| this.set_scope(scope, cx));
            },
            window,
            cx,
        )
    }

    pub(super) fn header(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let query = self.query(cx);
        let info = self.page.info();
        let (title, subtitle, is_scoped) = if query.is_empty() {
            (info.title, info.subtitle.to_owned(), info.scoped)
        } else {
            let count: usize = self
                .hits(&query, cx)
                .iter()
                .map(super::search::Hits::count)
                .sum();
            let results = if count == 1 { "result" } else { "results" };
            ("Search", format!("{count} {results} for “{query}”"), true)
        };
        row()
            .flex_none()
            .gap(dp(12.))
            .pt(dp(16.))
            .pb(dp(12.))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(dp(18.))
                            .line_height(dp(22.))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .child(
                        div()
                            .mt(dp(2.))
                            .text_size(dp(12.))
                            .text_color(MUTED)
                            .truncate()
                            .child(subtitle),
                    ),
            )
            .when(is_scoped, |d| d.child(self.scope_switch(window, cx)))
            .into_any_element()
    }

    /// Says that changes only go to a profile.
    pub(super) fn scope_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Scope::Profile(index) = self.scope else {
            return None;
        };
        let profile = Store::global(cx).settings.profiles.get(index)?;
        Some(
            row()
                .flex_none()
                .mb(dp(10.))
                .gap(dp(10.))
                .py(dp(8.))
                .pl(dp(12.))
                .pr(dp(10.))
                .rounded(dp(9.))
                .border_1()
                .border_color(LIT_BAR)
                .bg(theme::brand_tint(90., 0.12, 0.08))
                .text_size(dp(12.))
                .child(profile_badge(profile, 18.))
                .child(
                    row()
                        .flex_1()
                        .min_w_0()
                        .flex_wrap()
                        .text_color(theme::SOFT)
                        .child("Changes apply only to\u{a0}")
                        .child(medium(profile.name.clone()).text_color(TEXT))
                        .child(". Untouched settings come from All profiles."),
                )
                .child(
                    button(
                        "leave-scope",
                        Tone::Ghost,
                        None,
                        "Back to All profiles",
                        cx.listener(|this, _, _, cx| this.set_scope(Scope::Default, cx)),
                    )
                    .h(dp(24.)),
                )
                .into_any_element(),
        )
    }
}

fn scope_value(scope: Scope) -> Value {
    match scope {
        Scope::Default => Value::Null,
        Scope::Profile(index) => Value::from(index),
    }
}

fn scope_of(value: &Value) -> Scope {
    value
        .as_u64()
        .and_then(|index| usize::try_from(index).ok())
        .map_or(Scope::Default, Scope::Profile)
}
