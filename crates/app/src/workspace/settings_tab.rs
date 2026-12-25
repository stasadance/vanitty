//! The settings, open in a tab like a terminal.

use gpui::{AppContext as _, Context, Entity, Focusable as _, Subscription, Window};
use vanitty_config::Category;

use super::Workspace;
use super::snapshot::uid;
use super::tabs::Tabs;
use super::tree::{Node, PaneId};
use crate::settings::{Close, Page, SettingsView};

/// The theme gallery is at the top of this page.
pub const THEMES: Page = Page::Settings(Category::Appearance);

/// The settings, and their place among the panes.
pub struct SettingsPane {
    pub id: PaneId,
    pub view: Entity<SettingsView>,
    _subscriptions: [Subscription; 2],
}

impl Workspace {
    /// The settings, when `id` is their place.
    pub(super) fn settings_at(&self, id: &PaneId) -> Option<&SettingsPane> {
        self.settings.as_ref().filter(|settings| settings.id == *id)
    }

    /// Opens the settings in a new tab, or shows the ones that are open.
    /// Without a page, those stay on the one they show.
    pub(super) fn open_settings(
        &mut self,
        page: Option<Page>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.settings.is_none() {
            let settings = Self::new_settings(window, cx);
            self.tabs.push(Node::Pane(settings.id.clone()), None);
            self.settings = Some(settings);
        }
        let Some(settings) = &self.settings else {
            return;
        };
        if let Some(page) = page {
            let view = settings.view.clone();
            view.update(cx, |view, cx| view.go(page, window, cx));
        }
        self.tabs.focus_pane(&settings.id);
        self.shown(window, cx);
        self.focus_active(window, cx);
    }

    fn new_settings(window: &mut Window, cx: &mut Context<Self>) -> SettingsPane {
        let id = PaneId::new(&uid("s"));
        let view = cx.new(|cx| SettingsView::new(window, cx));
        let closed = {
            let id = id.clone();
            cx.subscribe_in(&view, window, move |this, _, _: &Close, window, cx| {
                this.remove_pane(&id, window, cx);
            })
        };
        let focused = {
            let id = id.clone();
            cx.on_focus_in(&view.focus_handle(cx), window, move |this, window, cx| {
                if this.tabs.focus_pane(&id) {
                    this.shown(window, cx);
                }
            })
        };
        SettingsPane {
            id,
            view,
            _subscriptions: [closed, focused],
        }
    }

    /// Whether the next key press is for a shortcut in the settings.
    pub(super) fn is_recording_key(&self, cx: &Context<Self>) -> bool {
        self.settings
            .as_ref()
            .is_some_and(|settings| settings.view.read(cx).is_recording(cx))
    }

    /// Keys go to what has focus again once that isn't the settings.
    pub(super) fn stop_recording_elsewhere(&self, cx: &mut Context<Self>) {
        if let Some(settings) = &self.settings
            && self.tabs.active_pane() != Some(&settings.id)
        {
            settings.view.update(cx, |view, cx| view.stop_recording(cx));
        }
    }

    /// The tabs without the settings and the About text, which aren't saved
    /// with a window.
    pub(super) fn terminal_tabs(&self) -> Tabs {
        let mut tabs = self.tabs.clone();
        if let Some(settings) = &self.settings {
            tabs.close_pane(&settings.id);
        }
        for (id, _) in self.panes.iter().filter(|(_, pane)| pane.is_about()) {
            tabs.close_pane(id);
        }
        tabs
    }
}
