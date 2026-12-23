//! Ties a control to one setting in one scope, and keeps what's shown about
//! edits: resolved views and error messages.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{App, BorrowAppContext as _, Global, SharedString};
use serde_json::Value;
use vanitty_config::{Color, Scope, ScopeView, SetError};

use crate::store::Store;

/// Error messages, and one cached view per scope until settings change.
#[derive(Default)]
pub struct Edits {
    errors: HashMap<Binding, SharedString>,
    views: RefCell<HashMap<Scope, (u64, Rc<ScopeView>)>>,
}

impl Global for Edits {}

impl Edits {
    /// Forgets errors, as when the window closes or shows another page.
    pub fn clear(cx: &mut App) {
        cx.set_global(Self::default());
    }
}

/// Every setting as `scope` sees it now.
pub fn view(scope: Scope, cx: &App) -> Rc<ScopeView> {
    let store = Store::global(cx);
    let mut views = cx.global::<Edits>().views.borrow_mut();
    match views.get(&scope) {
        Some((revision, view)) if *revision == store.revision => view.clone(),
        _ => {
            let view = Rc::new(ScopeView::new(&store.settings, &store.themes, scope));
            views.insert(scope, (store.revision, view.clone()));
            view
        }
    }
}

/// A setting's key, such as `fontSize` or `colors.red`, in a scope.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Binding {
    pub scope: Scope,
    pub key: SharedString,
}

impl Binding {
    pub fn new(scope: Scope, key: impl Into<SharedString>) -> Self {
        Self {
            scope,
            key: key.into(),
        }
    }

    /// One entry of an object setting, such as a color of the palette.
    pub fn entry(&self, name: &str) -> Self {
        Self::new(self.scope, format!("{}.{name}", self.key))
    }

    /// A stable element id for the control named `part`.
    pub fn id(&self, part: &str) -> SharedString {
        format!("{part}:{:?}:{}", self.scope, self.key).into()
    }

    pub fn value(&self, cx: &App) -> Value {
        view(self.scope, cx).value(&self.key).clone()
    }

    /// The value as text, empty unless it's a string.
    pub fn text(&self, cx: &App) -> SharedString {
        match self.value(cx) {
            Value::String(s) => s.into(),
            _ => SharedString::default(),
        }
    }

    pub fn color(&self, cx: &App) -> Color {
        self.text(cx).parse().unwrap_or(Color::rgb(0, 0, 0))
    }

    pub fn is_set(&self, cx: &App) -> bool {
        view(self.scope, cx).is_set(&self.key)
    }

    /// Stores a value, or keeps the old one and shows why it doesn't fit.
    /// Returns whether it was stored.
    pub fn set(&self, value: impl Into<Value>, cx: &mut App) -> bool {
        let value = value.into();
        let result = Store::try_update(cx, |settings, themes| {
            settings.set_in(themes, self.scope, &self.key, value)
        });
        let stored = result.is_ok();
        self.finish(result, cx);
        stored
    }

    /// Goes back to what the scope inherits.
    pub fn reset(&self, cx: &mut App) {
        let result = Store::try_update(cx, |settings, _| settings.reset_in(self.scope, &self.key));
        self.finish(result, cx);
        // Fields that show rejected text take the stored value again.
        cx.update_global::<Store, _>(|_, _| {});
    }

    pub fn error(&self, cx: &App) -> Option<SharedString> {
        cx.global::<Edits>().errors.get(self).cloned()
    }

    /// Shows a problem with what was typed, before it gets to the settings.
    pub fn fail(&self, message: impl Into<SharedString>, cx: &mut App) {
        let message = message.into();
        cx.update_global::<Edits, _>(|edits, _| {
            edits.errors.insert(self.clone(), message);
        });
    }

    /// Shows or clears the message of a change made without [`Self::set`].
    /// Returns whether it worked.
    pub fn settle(&self, result: Result<(), &'static str>, cx: &mut App) -> bool {
        let stored = result.is_ok();
        let result = result.map_err(|message| SetError {
            key: self.key.to_string(),
            message: message.to_owned(),
        });
        self.finish(result, cx);
        stored
    }

    fn finish(&self, result: Result<(), SetError>, cx: &mut App) {
        match result {
            Ok(()) if self.error(cx).is_some() => cx.update_global::<Edits, _>(|edits, _| {
                edits.errors.remove(self);
            }),
            Ok(()) => {}
            Err(error) => self.fail(error.message, cx),
        }
    }
}
