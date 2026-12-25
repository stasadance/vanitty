//! Saving a window for the next launch, and opening saved windows and layouts.

use std::time::Duration;

use gpui::{Context, Window};
use vanitty_host::layouts::Layout;
use vanitty_host::session::WindowSnapshot;

use super::panes::PaneRequest;
use super::tree::PaneId;
use super::window_state::WindowState;
use super::windows::{self, Contents, Windows};
use super::{Workspace, snapshot, toasts};
use crate::store::Store;

/// How long changes gather before they are saved.
const SAVE_DELAY: Duration = Duration::from_secs(3);

impl Workspace {
    /// One tab, one pane, never typed in: like a blank browser tab, not
    /// worth reopening.
    pub(super) fn is_fresh(&self) -> bool {
        let mut panes = self.panes.values().filter(|pane| !pane.is_about());
        match (panes.next(), panes.next()) {
            (None, _) => true,
            (Some(pane), None) => !pane.is_used,
            _ => false,
        }
    }

    /// This window's tabs and panes as saved sessions keep them.
    pub(super) fn snapshot(&self, cx: &Context<Self>) -> WindowSnapshot {
        snapshot::save(&self.terminal_tabs(), |id| {
            let pane = &self.panes[id];
            let mut saved = pane.view.read(cx).snapshot();
            saved.profile.clone_from(&pane.profile);
            saved
        })
    }

    /// Saves soon, after more changes had a chance to happen.
    pub(super) fn mark_dirty(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.save_soon.is_some() || self.is_closing {
            return;
        }
        self.save_soon = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(SAVE_DELAY).await;
            let _ = this.update_in(cx, |this, window, cx| this.save_now(window, cx));
        }));
    }

    pub(super) fn save_now(&mut self, window: &Window, cx: &Context<Self>) {
        self.save_soon = None;
        if self.is_closing {
            return;
        }
        let id = self.id;
        let saved = (!self.is_fresh()).then(|| self.snapshot(cx));
        let windows = cx.global::<Windows>();
        windows.save(move |sessions| sessions.save(id, saved));
        if !window.is_fullscreen() {
            windows.save_state(WindowState::of(window), Store::global(cx).dir.clone());
        }
    }

    /// Adds a saved window's tabs to this one.
    pub(super) fn open_snapshot(
        &mut self,
        saved: &WindowSnapshot,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut shown = None;
        for tab in &saved.tabs {
            let root = snapshot::node(saved, tab, &mut |id, pane| {
                let request = PaneRequest {
                    id: Some(PaneId::new(id)),
                    profile: Some(pane.profile.clone()),
                    cwd: pane.cwd.as_ref().map(Into::into),
                    restore: Some(pane.clone()),
                    ..PaneRequest::default()
                };
                self.open_pane(request, window, cx)
            });
            let active = saved.active_sessions.get(tab).map(|id| PaneId::new(id));
            let opened = root.and_then(|root| self.tabs.push(root, active));
            if shown.is_none() || saved.active_root.as_ref() == Some(tab) {
                shown = opened.or(shown);
            }
        }
        if let Some(tab) = shown {
            self.tabs.select(tab);
        }
        self.focus_active(window, cx);
        self.changed(window, cx);
    }

    /// Opens a saved window here when this one is still blank, else in a
    /// new window.
    fn open_here_or_new(
        &mut self,
        saved: WindowSnapshot,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.is_fresh() {
            cx.defer(|cx| windows::open(Contents::Saved(saved), cx).detach());
            return;
        }
        let blank = self.terminal_tabs().panes();
        self.open_snapshot(&saved, window, cx);
        for pane in blank {
            self.remove_pane(&pane, window, cx);
        }
    }

    /// Brings back the newest past session not reopened yet.
    pub(super) fn reopen_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(saved) = cx.global::<Windows>().sessions.reopen() else {
            toasts::info("No saved session to reopen.", window, cx);
            return;
        };
        for saved in saved {
            self.open_here_or_new(saved, window, cx);
        }
    }

    pub(super) fn open_layout(
        &mut self,
        layout: &Layout,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let default = &Store::global(cx).resolved.default_profile;
        let saved = layout.to_snapshot(default, snapshot::uid);
        self.open_here_or_new(saved, window, cx);
    }
}
