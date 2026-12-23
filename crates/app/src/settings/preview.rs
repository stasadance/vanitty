//! A small terminal drawn from the settings being edited.

use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, Context, Div, Font, FontFallbacks, FontFeatures, Hsla, IntoElement,
    ParentElement as _, Pixels, Render, SharedString, Styled as _, Task, Window, div, font,
    prelude::FluentBuilder as _, px,
};
use vanitty_config::{
    CursorShape, Platform, Profile, Scope, ScopeView, TermConfig, Visibility, WindowControls,
    font_families,
};

use super::binding::view;
use super::profile_badge::profile_badge;
use super::theme::{self, BORDER, OK};
use super::ui::{IconName, column, dp, icon, icon_button, row};
use crate::colors::hsla;
use crate::store::{PLATFORM, Store};

const BLINK: Duration = Duration::from_millis(530);

/// Shows the look of one scope. The cursor blinks when set to.
pub struct Preview {
    scope: Scope,
    /// Open or closed by hand, else by how much room there is.
    chosen: Option<bool>,
    has_room: bool,
    cursor_on: bool,
    _blink: Task<()>,
}

impl Preview {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let blink = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(BLINK).await;
                let alive = this.update(cx, |this, cx| {
                    let on = !this.cursor_on || !view(this.scope, cx).term().cursor_blink;
                    if on != this.cursor_on {
                        this.cursor_on = on;
                        cx.notify();
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        });
        Self {
            scope: Scope::Default,
            chosen: None,
            has_room: true,
            cursor_on: true,
            _blink: blink,
        }
    }

    pub fn fit(&mut self, scope: Scope, has_room: bool) {
        self.scope = scope;
        self.has_room = has_room;
    }

    fn is_open(&self) -> bool {
        self.chosen.unwrap_or(self.has_room)
    }
}

/// Text of one look within a line.
struct Span {
    text: &'static str,
    color: Hsla,
    bold: bool,
    fill: Option<Hsla>,
}

fn span(text: &'static str, color: Hsla) -> Span {
    Span {
        text,
        color,
        bold: false,
        fill: None,
    }
}

fn bold(text: &'static str, color: Hsla) -> Span {
    Span {
        bold: true,
        ..span(text, color)
    }
}

/// The settings a terminal is drawn with, measured.
struct Look {
    config: TermConfig,
    ansi: Vec<Hsla>,
    text: Hsla,
    font: Font,
    size: Pixels,
    cell: Pixels,
    line: Pixels,
}

impl Look {
    #[allow(clippy::cast_possible_truncation)] // pixel sizes
    fn new(config: &TermConfig, window: &Window) -> Self {
        let mut families = font_families(&config.font_family).into_iter();
        let mut face = font(SharedString::from(families.next().unwrap_or_default()));
        face.fallbacks = Some(FontFallbacks::from_fonts(families.collect()));
        face.weight = weight(config.font_weight);
        if config.disable_ligatures {
            face.features = FontFeatures::disable_ligatures();
        }
        let size = px(config.font_size as f32);
        let text = window.text_system();
        let id = text.resolve_font(&face);
        let width = text
            .advance(id, size, 'm')
            .map_or(size * 0.6, |advance| advance.width);
        let height = text.ascent(id, size) + text.descent(id, size).abs();
        Self {
            ansi: config.colors.ansi.iter().map(hsla).collect(),
            text: hsla(&config.foreground_color),
            font: face,
            size,
            cell: width + px(config.letter_spacing as f32),
            line: height * config.line_height as f32,
            config: config.clone(),
        }
    }

    fn lines(&self) -> Vec<Vec<Span>> {
        let c = |i: usize| self.ansi[i];
        let selected = Span {
            fill: Some(hsla(&self.config.selection_color)),
            ..span("vanitty v26.12", self.text)
        };
        vec![
            vec![
                bold("~/code/vanitty", c(4)),
                span(" on ", c(8)),
                bold("main", c(5)),
                span(" [!2 +1]", c(3)),
            ],
            vec![
                span("❯", c(2)),
                span(" cargo build ", self.text),
                span("--release", c(6)),
            ],
            vec![
                bold("   Compiling ", c(2)),
                selected,
                span(" (~/code/vanitty)", c(8)),
            ],
            vec![
                bold("    Finished", c(2)),
                span(" release ", self.text),
                span("[optimized]", c(3)),
                span(" in ", self.text),
                span("4.21s", c(5)),
            ],
            vec![
                span("❯", c(2)),
                span(" echo ", self.text),
                span("'fi -> => != === <= ::'", c(3)),
                bold("  error:", c(1)),
                span(" none", self.text),
            ],
        ]
    }

    /// A span as one text, so ligatures form, or cell by cell when letters
    /// are spaced.
    fn span(&self, span: &Span) -> Div {
        let mut face = self.font.clone();
        if span.bold {
            face.weight = weight(self.config.font_weight_bold);
        }
        let text = div()
            .flex_none()
            .font(face)
            .text_color(span.color)
            .whitespace_nowrap()
            .when_some(span.fill, gpui::Styled::bg);
        if self.config.letter_spacing == 0. {
            return text.child(span.text);
        }
        text.flex().children(
            span.text
                .chars()
                .map(|c| div().w(self.cell).flex_none().child(c.to_string())),
        )
    }

    fn cursor(&self, on: bool) -> Div {
        let color = hsla(&self.config.cursor_color);
        let accent = hsla(&self.config.cursor_accent_color);
        let cell = div().relative().flex_none().w(self.cell).h(self.line);
        let bar = div().absolute().bg(color);
        match self.config.cursor_shape {
            _ if !on => cell,
            CursorShape::Block => cell.bg(color).text_color(accent).child("l"),
            CursorShape::Beam => cell.child(bar.left_0().top_0().w(dp(2.)).h_full()),
            CursorShape::Underline => cell.child(bar.left_0().bottom_0().h(dp(2.)).w_full()),
        }
    }

    #[allow(clippy::cast_possible_truncation)] // pixel sizes
    fn terminal(&self, cursor_on: bool) -> Div {
        let padding = self.config.padding;
        let block = |color: &Hsla| {
            div()
                .flex_none()
                .w(self.cell - dp(1.))
                .h(self.size * 0.9)
                .mr(dp(1.))
                .rounded(dp(2.))
                .bg(*color)
        };
        column()
            .overflow_hidden()
            .pt(px(padding.top as f32))
            .pr(px(padding.right as f32))
            .pb(px(padding.bottom as f32))
            .pl(px(padding.left as f32))
            .font(self.font.clone())
            .text_size(self.size)
            .line_height(self.line)
            .text_color(self.text)
            .children(
                self.lines()
                    .iter()
                    .map(|line| div().flex().children(line.iter().map(|s| self.span(s)))),
            )
            .child(
                row()
                    .children(self.ansi.iter().map(block))
                    .child(self.span(&span("  ❯", self.ansi[2])))
                    .child(self.span(&span(" ls ", self.text)))
                    .child(self.cursor(cursor_on)),
            )
    }
}

fn weight(weight: vanitty_config::FontWeight) -> gpui::FontWeight {
    gpui::FontWeight(f32::from(weight.0))
}

/// A window setting's typed value.
fn choice<T: vanitty_config::Choice + Default>(view: &ScopeView, key: &str) -> T {
    T::from_value(view.value(key)).unwrap_or_default()
}

/// The preview's own title bar, with the menu button and window controls
/// the way they're set.
fn title_bar(view: &ScopeView, look: &Look, profile: &Profile) -> Div {
    let faint = look.text.opacity(0.6);
    let controls = choice::<WindowControls>(view, "showWindowControls");
    let menu = choice::<Visibility>(view, "showHamburgerMenu");
    let mac = PLATFORM == Platform::Macos;
    let buttons = |shown: bool| {
        (shown && !mac).then(|| {
            row().gap(dp(10.)).children(
                [IconName::Minus, IconName::Square, IconName::X]
                    .map(|n| icon(n, 11.).text_color(faint)),
            )
        })
    };
    let tab = |active: bool| {
        row()
            .h(dp(20.))
            .px(dp(10.))
            .gap(dp(6.))
            .rounded(dp(5.))
            .text_size(dp(11.))
            .text_color(look.text.opacity(if active { 1. } else { 0.45 }))
            .when(active, |d| d.bg(look.text.opacity(0.08)))
    };
    row()
        .h(dp(28.))
        .px(dp(10.))
        .gap(dp(8.))
        .border_b_1()
        .border_color(hsla(&look.config.border_color))
        .children(buttons(controls == WindowControls::Left))
        .when(menu.is_shown(!mac) && !mac, |d| {
            d.child(icon(IconName::Menu, 13.).text_color(faint))
        })
        .child(
            tab(true)
                .child(profile_badge(profile, 14.))
                .child(format!("{} · ~/code/vanitty", profile.name)),
        )
        .child(tab(false).child("cargo watch"))
        .child(div().flex_1())
        .children(buttons(matches!(
            controls,
            WindowControls::Auto | WindowControls::Show
        )))
}

fn profile(scope: Scope, cx: &App) -> Profile {
    let store = Store::global(cx);
    let own = match scope {
        Scope::Profile(index) => store.settings.profiles.get(index),
        Scope::Default => None,
    };
    own.unwrap_or_else(|| store.resolved.profile(None)).clone()
}

impl Render for Preview {
    #[allow(clippy::cast_possible_truncation)] // pixel sizes
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view: Rc<ScopeView> = view(self.scope, cx);
        let look = Look::new(view.term(), window);
        let radius = view.value("borderRadius").as_f64().unwrap_or_default() as f32;
        let bar = title_bar(&view, &look, &profile(self.scope, cx));
        let light = div()
            .p(dp(3.))
            .ml(dp(-3.))
            .rounded_full()
            .bg(OK.alpha(0.2))
            .child(div().size(dp(6.)).rounded_full().bg(OK));
        let caption = row()
            .h(dp(26.))
            .gap(dp(6.))
            .pl(dp(2.))
            .text_size(dp(10.))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(theme::SOFT)
            .child(light)
            .child("LIVE PREVIEW")
            .child(div().flex_1())
            .child(icon_button(
                "preview-toggle",
                if self.is_open() {
                    IconName::ChevronUp
                } else {
                    IconName::ChevronDown
                },
                "Show or hide the preview",
                cx.listener(|this, _, _, cx| {
                    this.chosen = Some(!this.is_open());
                    cx.notify();
                }),
            ));
        let terminal: Option<AnyElement> = self.is_open().then(|| {
            column()
                .overflow_hidden()
                .rounded(px(radius))
                .border_1()
                .border_color(hsla(&look.config.border_color))
                .bg(hsla(&look.config.background_color))
                .child(bar)
                .child(look.terminal(self.cursor_on))
                .into_any_element()
        });
        column()
            .flex_none()
            .px(dp(14.))
            .pt(dp(2.))
            .pb(dp(if self.is_open() { 14. } else { 2. }))
            .rounded(dp(12.))
            .border_1()
            .border_color(BORDER)
            .bg(theme::blend(135., theme::GLOW[0], theme::GLOW[1]))
            .child(caption)
            .children(terminal)
    }
}
