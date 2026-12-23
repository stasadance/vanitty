//! Editing settings for everyone or for one profile. A [`ScopeView`] says
//! what a setting's value is in a scope and where it comes from;
//! [`Settings::set_in`] and [`Settings::reset_in`] change it there.

use serde_json::{Map, Value};

use crate::color::Color;
use crate::registry::{self, Field};
use crate::settings::{Profile, SetError, Settings};
use crate::term::{TermConfig, TermOverlay};
use crate::theme::ThemeSet;
use crate::value;

const THEME: &str = "colorTheme";

/// Whose settings are being looked at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Scope {
    /// The settings every profile starts from.
    #[default]
    Default,
    /// An index into [`Settings::profiles`].
    Profile(usize),
}

impl Scope {
    /// Where `key` is stored. Settings profiles can't override stay global.
    fn path(self, key: &str) -> String {
        match self {
            Self::Profile(index) if is_profile_key(key) => format!("profiles.{index}.config.{key}"),
            _ => key.to_owned(),
        }
    }
}

/// Where a setting's value comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// Never changed.
    Default,
    /// Changed for every profile.
    Modified,
    /// A profile that takes the value of the default scope.
    Inherited,
    /// Set by this profile.
    Overridden,
    /// Looked at from a profile, but profiles can't override it.
    Global,
}

/// Every setting's value as one scope sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct ScopeView {
    scope: Scope,
    term: TermConfig,
    values: Value,
    /// The values with nothing set in this scope.
    baseline: Value,
    /// What the profile overrides; empty in the default scope.
    overrides: Value,
}

/// The field a key belongs to: `colors.red` is part of `colors`.
fn field_of(key: &str) -> Option<&'static Field> {
    registry::field(key).or_else(|| registry::field(key.split('.').next()?))
}

fn is_profile_key(key: &str) -> bool {
    field_of(key).is_some_and(|f| f.profile)
}

/// The terminal options and all values in effect in a scope.
fn resolve(settings: &Settings, themes: &ThemeSet, scope: Scope) -> (TermConfig, Value) {
    let (resolved, _) = settings.resolve(themes, &[]);
    let mut term = resolved.term;
    let mut theme = settings.theme_id(themes);
    if let Scope::Profile(index) = scope {
        if let Some(profile) = resolved.profiles.get(index) {
            term.apply(&profile.config);
        }
        let own = settings.profiles.get(index);
        if let Some(id) = own.and_then(|p| p.config.color_theme.as_deref()) {
            theme = id;
        }
    }
    let theme = Value::from(theme);
    let mut values = settings.to_value();
    if let (Value::Object(all), Ok(Value::Object(shown))) =
        (&mut values, serde_json::to_value(&term))
    {
        all.extend(shown);
        all.insert(THEME.to_owned(), theme);
    }
    (term, values)
}

/// Equal as settings: colors by value, numbers whether written `1` or `1.0`.
fn same(key: &str, a: &Value, b: &Value) -> bool {
    let is_color = matches!(
        field_of(key).map(|f| f.kind),
        Some(registry::FieldKind::Color { .. } | registry::FieldKind::Palette)
    );
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::String(a), Value::String(b)) if is_color => {
            match (a.parse::<Color>(), b.parse::<Color>()) {
                (Ok(a), Ok(b)) => a == b,
                _ => a == b,
            }
        }
        _ => a == b,
    }
}

impl ScopeView {
    pub fn new(settings: &Settings, themes: &ThemeSet, scope: Scope) -> Self {
        let (term, values) = resolve(settings, themes, scope);
        let mut bare = settings.clone();
        let mut overrides = Value::Object(Map::new());
        match scope {
            Scope::Default => {
                bare = Settings {
                    color_theme: settings.color_theme.clone(),
                    themes: settings.themes.clone(),
                    ..Settings::default()
                };
            }
            Scope::Profile(index) => {
                if let Some(profile) = bare.profiles.get_mut(index) {
                    overrides = serde_json::to_value(&profile.config).unwrap_or(overrides);
                    profile.config = TermOverlay {
                        color_theme: profile.config.color_theme.clone(),
                        ..TermOverlay::default()
                    };
                }
            }
        }
        let (_, mut baseline) = resolve(&bare, themes, scope);
        let theme = match scope {
            Scope::Default => "",
            Scope::Profile(_) => settings.theme_id(themes),
        };
        baseline[THEME] = Value::from(theme);
        Self {
            scope,
            term,
            values,
            baseline,
            overrides,
        }
    }

    pub fn scope(&self) -> Scope {
        self.scope
    }

    /// Terminal options as a session of this scope gets them.
    pub fn term(&self) -> &TermConfig {
        &self.term
    }

    /// The value in effect at a key such as `fontSize` or `colors.red`.
    pub fn value(&self, key: &str) -> &Value {
        value::get_path(&self.values, key).unwrap_or(&Value::Null)
    }

    /// Whether this scope sets the key itself.
    pub fn is_set(&self, key: &str) -> bool {
        match self.scope {
            Scope::Profile(_) if is_profile_key(key) => {
                value::get_path(&self.overrides, key).is_some()
            }
            _ => !self.is_baseline(key, self.value(key)),
        }
    }

    pub fn origin(&self, field: &Field) -> Origin {
        match (self.scope, field.profile, self.is_set(field.key)) {
            (Scope::Default, _, true) => Origin::Modified,
            (Scope::Default, _, false) => Origin::Default,
            (Scope::Profile(_), false, _) => Origin::Global,
            (Scope::Profile(_), true, true) => Origin::Overridden,
            (Scope::Profile(_), true, false) => Origin::Inherited,
        }
    }

    /// Whether `value` is what the key would be with nothing set here.
    fn is_baseline(&self, key: &str, value: &Value) -> bool {
        match value::get_path(&self.baseline, key) {
            Some(base) => same(key, base, value),
            None => value.is_null(),
        }
    }
}

impl Settings {
    /// Sets a key in a scope. A value the scope would have anyway clears the
    /// override instead of storing it. Nothing changes on an error, whose
    /// message is meant for the user.
    pub fn set_in(
        &mut self,
        themes: &ThemeSet,
        scope: Scope,
        key: &str,
        new: Value,
    ) -> Result<(), SetError> {
        if let Some(field) = registry::field(key) {
            field.check(&new).map_err(|message| SetError {
                key: key.to_owned(),
                message,
            })?;
        }
        if ScopeView::new(self, themes, scope).is_baseline(key, &new) {
            return self.reset_in(scope, key);
        }
        let path = scope.path(key);
        let is_look = is_look(key, &new);
        self.set(&path, new)?;
        if path == key {
            if is_look {
                self.over_theme.insert(key.to_owned());
            }
            if key == THEME {
                self.themes.clear();
            }
        }
        Ok(())
    }

    /// Puts a key back to what the scope inherits.
    pub fn reset_in(&mut self, scope: Scope, key: &str) -> Result<(), SetError> {
        let path = scope.path(key);
        if path == key {
            self.reset(key)?;
            let below = format!("{key}.");
            self.over_theme
                .retain(|k| k != key && !k.starts_with(&below));
            if key == THEME {
                self.themes.clear();
            }
            return Ok(());
        }
        self.remove(&path)?;
        // Don't leave an empty `colors: {}` behind.
        if let Some((parent, _)) = path.rsplit_once('.')
            && !parent.ends_with(".config")
            && self
                .get(parent)
                .is_some_and(|v| v == Value::Object(Map::new()))
        {
            self.remove(parent)?;
        }
        Ok(())
    }

    /// The settings a profile sets itself, for listing its overrides.
    pub fn overrides_of(profile: &Profile) -> impl Iterator<Item = &'static Field> {
        let config = serde_json::to_value(&profile.config).unwrap_or_default();
        registry::profile_fields().filter(move |f| value::get_path(&config, f.key).is_some())
    }
}

/// Whether themes can change a key.
fn is_look(key: &str, new: &Value) -> bool {
    let mut overlay = Value::Object(Map::new());
    value::set_path(&mut overlay, key, new.clone()).is_ok()
        && serde_json::from_value::<TermOverlay>(overlay)
            .is_ok_and(|overlay| !overlay.looks_only().is_empty())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::registry::field;

    fn set(s: &mut Settings, scope: Scope, key: &str, v: Value) {
        s.set_in(&ThemeSet::builtin(), scope, key, v).unwrap();
    }

    fn view(s: &Settings, scope: Scope) -> ScopeView {
        ScopeView::new(s, &ThemeSet::builtin(), scope)
    }

    #[test]
    fn default_scope_tracks_changes() {
        let mut s = Settings::default();
        let size = field("fontSize").unwrap();
        assert_eq!(view(&s, Scope::Default).origin(size), Origin::Default);
        set(&mut s, Scope::Default, "fontSize", json!(16));
        let v = view(&s, Scope::Default);
        assert_eq!(v.origin(size), Origin::Modified);
        assert_eq!(v.value("fontSize"), &json!(16.0));
        set(&mut s, Scope::Default, "fontSize", json!(13));
        assert_eq!(s, Settings::default());
    }

    #[test]
    fn colors_apply_over_the_theme() {
        let mut s = Settings::default();
        set(&mut s, Scope::Default, THEME, json!("dracula"));
        let background = field("backgroundColor").unwrap();
        let v = view(&s, Scope::Default);
        assert_eq!(v.value("backgroundColor"), &json!("#282a36"));
        assert_eq!(v.origin(background), Origin::Default);

        // Even a color that's Vanitty's own default.
        set(&mut s, Scope::Default, "backgroundColor", json!("#000000"));
        set(&mut s, Scope::Default, "colors.red", json!("#ff0000"));
        let v = view(&s, Scope::Default);
        assert_eq!(v.term().background_color, Color::rgb(0, 0, 0));
        assert_eq!(v.origin(background), Origin::Modified);
        assert!(v.is_set("colors.red") && v.is_set("colors"));
        assert!(!v.is_set("colors.green"));
        assert_eq!(v.value("colors.green"), &json!("#50fa7b"));

        let (back, errors) = Settings::from_value(&s.to_file_value());
        assert_eq!((back, errors), (s.clone(), Vec::new()));

        s.reset_in(Scope::Default, "colors").unwrap();
        set(&mut s, Scope::Default, "backgroundColor", json!("#282A36"));
        assert!(s.over_theme.is_empty());
        assert!(!view(&s, Scope::Default).is_set("backgroundColor"));
    }

    #[test]
    fn profiles_override_and_inherit() {
        let mut s = Settings::default();
        let p = Scope::Profile(0);
        let size = field("fontSize").unwrap();
        set(&mut s, Scope::Default, "fontSize", json!(16));
        assert_eq!(view(&s, p).origin(size), Origin::Inherited);
        assert_eq!(view(&s, p).value("fontSize"), &json!(16.0));

        set(&mut s, p, "fontSize", json!(9));
        assert_eq!(view(&s, p).origin(size), Origin::Overridden);
        assert_eq!(view(&s, Scope::Default).value("fontSize"), &json!(16.0));
        set(&mut s, p, "fontSize", json!(16));
        assert_eq!(view(&s, p).origin(size), Origin::Inherited);

        set(&mut s, p, "colors.red", json!("#ff0000"));
        set(&mut s, p, "modifierKeys.altIsMeta", json!(true));
        let keys = |s: &Settings| -> Vec<&str> {
            Settings::overrides_of(&s.profiles[0])
                .map(|f| f.key)
                .collect()
        };
        assert_eq!(keys(&s), ["colors", "modifierKeys.altIsMeta"]);
        s.reset_in(p, "colors.red").unwrap();
        s.reset_in(p, "modifierKeys.altIsMeta").unwrap();
        assert!(s.profiles[0].config.is_empty());

        let restore = field("restoreSession").unwrap();
        assert_eq!(view(&s, p).origin(restore), Origin::Global);
        set(&mut s, p, "restoreSession", json!(true));
        assert!(s.restore_session);
    }

    #[test]
    fn profiles_have_their_own_theme() {
        let mut s = Settings::default();
        let p = Scope::Profile(0);
        set(&mut s, Scope::Default, THEME, json!("dracula"));
        set(&mut s, Scope::Default, "backgroundColor", json!("#111111"));
        set(&mut s, p, THEME, json!("nord"));
        let v = view(&s, p);
        assert_eq!(v.value(THEME), &json!("nord"));
        assert_eq!(v.value("backgroundColor"), &json!("#2e3440"));
        assert!(!v.is_set("backgroundColor"));
        set(&mut s, p, "colors.red", json!("#ff0000"));
        let (resolved, errors) = s.resolve(&ThemeSet::builtin(), &[]);
        assert!(errors.is_empty(), "{errors:?}");
        let term = resolved.profile_config(None);
        assert_eq!(&term, view(&s, p).term());
        assert_eq!(term.colors.get("red").unwrap(), &Color::rgb(255, 0, 0));
        set(&mut s, p, THEME, json!("dracula"));
        assert_eq!(s.profiles[0].config.color_theme, None);
    }

    #[test]
    fn picking_a_theme_replaces_hyper_ones() {
        let mut s = Settings {
            themes: vec!["hyper-snazzy".into()],
            ..Settings::default()
        };
        assert_eq!(view(&s, Scope::Default).value(THEME), &json!("snazzy"));
        set(&mut s, Scope::Default, THEME, json!("nord"));
        assert!(s.themes.is_empty());
        assert_eq!(view(&s, Scope::Default).value(THEME), &json!("nord"));
    }

    #[test]
    fn errors_change_nothing() {
        let mut s = Settings::default();
        let themes = ThemeSet::builtin();
        for (key, bad) in [("fontSize", json!(900)), ("cursorColor", json!("nope"))] {
            assert!(s.set_in(&themes, Scope::Default, key, bad).is_err());
        }
        assert_eq!(s, Settings::default());
    }
}
