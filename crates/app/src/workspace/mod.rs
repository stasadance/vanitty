//! The terminal windows: tabs, split panes, menus and everything around the
//! terminals themselves.

mod actions;
mod layout_picker;
mod layouts;
mod main_menu;
mod menus;
mod panes;
mod platform;
mod session;
mod settings_tab;
mod snapshot;
mod split_view;
mod ssh_prompt;
mod tab_bar;
mod tabs;
#[cfg(test)]
mod tests;
mod title_bar;
mod toasts;
mod tree;
mod updates;
mod window_state;
mod windows;
mod writer;

use std::collections::HashMap;
use std::time::Instant;

use gpui::{
    App, Context, InteractiveElement as _, IntoElement, ParentElement as _, Render, ScrollHandle,
    SharedString, Styled as _, Subscription, Task, Window, div,
};
use gpui_kit::component::ActiveTheme as _;
use vanitty_host::cli::Launch;
use vanitty_host::session::WindowId;

use self::main_menu::OpenMenu;
use self::panes::{Pane, PaneRequest};
use self::settings_tab::SettingsPane;
use self::tabs::Tabs;
use self::tree::PaneId;
use self::windows::{Contents, Windows};
use crate::store::Store;
use crate::ui::dp;

/// Sets up menus and keys, and opens the first windows.
pub fn start(launch: Option<Launch>, cx: &mut App) {
    actions::init(cx);
    windows::start(launch, cx);
}

/// Gives the window Windows 11's corners and border colour, as the settings say.
#[cfg(windows)]
fn style_frame(window: &Window, cx: &App) {
    let store = Store::global(cx);
    let is_rounded = store.settings.border_radius > 0.;
    platform::style_frame(window, is_rounded, &store.resolved.term.border_color);
}

/// Only Windows has a native frame to style.
#[cfg(not(windows))]
fn style_frame(_: &Window, _: &App) {}

/// One terminal window.
pub struct Workspace {
    id: WindowId,
    tabs: Tabs,
    tab_scroll: ScrollHandle,
    panes: HashMap<PaneId, Pane>,
    /// Takes the place of a pane while it's open.
    settings: Option<SettingsPane>,
    main_menu: Option<OpenMenu>,
    /// Pixels added to the configured font size.
    zoom: f32,
    is_on_top: bool,
    /// Set once the window is going away, so it is saved only once more.
    is_closing: bool,
    /// When panes last changed size; their output then isn't activity.
    resized_at: Instant,
    window_title: SharedString,
    save_soon: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl Workspace {
    fn new(id: WindowId, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let subscriptions = vec![
            actions::intercept_keys(window, cx),
            cx.observe_global_in::<Store>(window, |_, window, cx| {
                Self::settings_changed(window, cx);
            }),
            cx.observe_window_activation(window, move |_, window, cx| {
                if window.is_window_active() {
                    cx.global_mut::<Windows>().used(id);
                }
            }),
            cx.observe_window_bounds(window, |this, window, cx| {
                this.resized_at = Instant::now();
                this.mark_dirty(window, cx);
            }),
        ];
        let workspace = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            let _ = workspace.update(cx, |this, cx| this.prepare_to_close(window, cx));
            true
        });
        let this = Self {
            id,
            tabs: Tabs::default(),
            tab_scroll: ScrollHandle::new(),
            panes: HashMap::new(),
            settings: None,
            main_menu: None,
            zoom: 0.,
            is_on_top: false,
            is_closing: false,
            resized_at: Instant::now(),
            window_title: SharedString::default(),
            save_soon: None,
            _subscriptions: subscriptions,
        };
        style_frame(window, cx);
        this
    }

    fn fill(&mut self, contents: Contents, window: &mut Window, cx: &mut Context<Self>) {
        match contents {
            Contents::Blank(profile) => {
                self.new_tab(PaneRequest::profile(profile.as_deref()), window, cx);
            }
            Contents::Launch(launch) => self.open_launch(launch, window, cx),
            Contents::Saved(snapshot) => self.open_snapshot(&snapshot, window, cx),
        }
    }

    /// Opens the tab a `vanitty` command asked for.
    fn open_launch(&mut self, launch: Launch, window: &mut Window, cx: &mut Context<Self>) {
        let request = PaneRequest {
            cwd: launch.cwd.map(Into::into),
            command: launch.command,
            ..PaneRequest::default()
        };
        self.new_tab(request, window, cx);
    }

    fn settings_changed(window: &mut Window, cx: &mut Context<Self>) {
        window.set_background_appearance(windows::background_appearance(Store::global(cx)));
        style_frame(window, cx);
        cx.notify();
    }

    /// Something worth saving changed.
    fn changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.mark_dirty(window, cx);
        self.update_window_title(window, cx);
        cx.notify();
    }

    /// Saves the window for next time, then lets go of it.
    fn prepare_to_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_closing {
            return;
        }
        self.save_now(window, cx);
        self.is_closing = true;
        let id = self.id;
        cx.defer(move |cx| windows::closed(id, cx));
    }

    fn close_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.prepare_to_close(window, cx);
        window.remove_window();
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("workspace")
            .key_context(actions::CONTEXT)
            .on_action(cx.listener(Self::on_run_command))
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .text_color(cx.theme().foreground)
            .text_size(dp(12.))
            .child(self.render_title_bar(window, cx))
            .children(self.render_tab_bar(cx))
            .child(self.render_panes(window, cx))
            .children(self.render_main_menu(cx))
    }
}
