//! Generic helpers over `serde_json::Value`: dotted key paths, diffs
//! against defaults, and forgiving deserialization.

use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

/// A step in a key path.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Seg {
    Key(String),
    Index(usize),
}

/// Splits `"profiles.0.config.fontSize"`. Numbers index arrays.
fn segments(path: &str) -> Vec<Seg> {
    path.split('.')
        .filter(|s| !s.is_empty())
        .map(|s| match s.parse::<usize>() {
            Ok(i) => Seg::Index(i),
            Err(_) => Seg::Key(s.to_owned()),
        })
        .collect()
}

fn child<'a>(value: &'a Value, seg: &Seg) -> Option<&'a Value> {
    match (value, seg) {
        (Value::Object(map), Seg::Key(k)) => map.get(k),
        (Value::Object(map), Seg::Index(i)) => map.get(&i.to_string()),
        (Value::Array(items), Seg::Index(i)) => items.get(*i),
        _ => None,
    }
}

/// The value at a dotted path.
pub fn get_path<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
    segments(path)
        .iter()
        .try_fold(value, |value, seg| child(value, seg))
}

/// Sets the value at a dotted path, creating objects on the way. An array
/// index may be one past the end to append.
pub fn set_path(root: &mut Value, path: &str, new: Value) -> Result<(), String> {
    set_segments(root, &segments(path), new).map_err(|e| format!("{path}: {e}"))
}

fn set_segments(root: &mut Value, segs: &[Seg], new: Value) -> Result<(), String> {
    let Some((last, parents)) = segs.split_last() else {
        *root = new;
        return Ok(());
    };
    let mut target = root;
    for (i, seg) in parents.iter().enumerate() {
        let next_is_index = matches!(segs[i + 1], Seg::Index(_));
        target = slot(target, seg, || {
            if next_is_index {
                Value::Array(Vec::new())
            } else {
                Value::Object(Map::new())
            }
        })?;
    }
    *slot(target, last, || Value::Null)? = new;
    Ok(())
}

fn slot<'a>(
    value: &'a mut Value,
    seg: &Seg,
    make: impl FnOnce() -> Value,
) -> Result<&'a mut Value, String> {
    if value.is_null() {
        *value = match seg {
            Seg::Key(_) => Value::Object(Map::new()),
            Seg::Index(_) => Value::Array(Vec::new()),
        };
    }
    match (value, seg) {
        (Value::Object(map), Seg::Key(k)) => Ok(map.entry(k.clone()).or_insert_with(make)),
        (Value::Object(map), Seg::Index(i)) => Ok(map.entry(i.to_string()).or_insert_with(make)),
        (Value::Array(items), Seg::Index(i)) => {
            if *i == items.len() {
                items.push(make());
            }
            let len = items.len();
            items
                .get_mut(*i)
                .ok_or_else(|| format!("index {i} is past the end ({len} items)"))
        }
        (_, seg) => Err(format!("can't step into {seg:?}")),
    }
}

/// Removes the value at a dotted path, returning it.
pub fn remove_path(root: &mut Value, path: &str) -> Option<Value> {
    let segs = segments(path);
    let (last, parents) = segs.split_last()?;
    let mut target = root;
    for seg in parents {
        target = match (target, seg) {
            (Value::Object(map), Seg::Key(k)) => map.get_mut(k)?,
            (Value::Object(map), Seg::Index(i)) => map.get_mut(&i.to_string())?,
            (Value::Array(items), Seg::Index(i)) => items.get_mut(*i)?,
            _ => return None,
        };
    }
    match (target, last) {
        (Value::Object(map), Seg::Key(k)) => map.remove(k),
        (Value::Object(map), Seg::Index(i)) => map.remove(&i.to_string()),
        (Value::Array(items), Seg::Index(i)) if *i < items.len() => Some(items.remove(*i)),
        _ => None,
    }
}

/// What `value` has that `default` doesn't, object key by object key.
/// `None` when they're the same.
pub fn diff(value: &Value, default: &Value) -> Option<Value> {
    match (value, default) {
        (Value::Object(map), Value::Object(base)) => {
            let changed: Map<String, Value> = map
                .iter()
                .filter_map(|(k, v)| match base.get(k) {
                    Some(b) => diff(v, b).map(|d| (k.clone(), d)),
                    None => Some((k.clone(), v.clone())),
                })
                .collect();
            (!changed.is_empty()).then_some(Value::Object(changed))
        }
        _ if value == default => None,
        _ => Some(value.clone()),
    }
}

/// Deserializes as much of `user` as is valid. Entries that don't fit are
/// left out (so their defaults apply) and described in the returned errors.
/// `T` must deserialize from `{}`.
pub fn lenient<T: DeserializeOwned + Default>(user: &Value) -> (T, Vec<String>) {
    if let Ok(t) = T::deserialize(user) {
        return (t, Vec::new());
    }
    let Value::Object(map) = user else {
        return (
            T::default(),
            vec![format!("expected an object, found {user}")],
        );
    };
    let test = |v: &Value| T::deserialize(v).map(drop).map_err(|e| e.to_string());
    let mut root = Value::Object(Map::new());
    let mut errors = Vec::new();
    let mut path = Vec::new();
    for (key, value) in map {
        path.push(Seg::Key(key.clone()));
        accept(&mut root, &mut path, key, value, &test, &mut errors);
        path.pop();
    }
    let parsed = T::deserialize(&root).unwrap_or_default();
    (parsed, errors)
}

fn accept(
    root: &mut Value,
    path: &mut Vec<Seg>,
    shown: &str,
    value: &Value,
    test: &dyn Fn(&Value) -> Result<(), String>,
    errors: &mut Vec<String>,
) {
    let mut candidate = root.clone();
    if set_segments(&mut candidate, path, value.clone()).is_err() {
        return;
    }
    let error = match test(&candidate) {
        Ok(()) => {
            *root = candidate;
            return;
        }
        Err(e) => e,
    };
    // Keep the valid parts of a container that's partly wrong.
    let empty = match value {
        Value::Object(_) => Value::Object(Map::new()),
        Value::Array(_) => Value::Array(Vec::new()),
        _ => {
            errors.push(format!("`{shown}`: {error}"));
            return;
        }
    };
    let mut shell = root.clone();
    if set_segments(&mut shell, path, empty).is_err() || test(&shell).is_err() {
        errors.push(format!("`{shown}`: {error}"));
        return;
    }
    *root = shell;
    match value {
        Value::Object(map) => {
            for (key, v) in map {
                path.push(Seg::Key(key.clone()));
                accept(root, path, &format!("{shown}.{key}"), v, test, errors);
                path.pop();
            }
        }
        Value::Array(items) => {
            for (i, v) in items.iter().enumerate() {
                let len = get_segments(root, path)
                    .and_then(Value::as_array)
                    .map_or(0, Vec::len);
                path.push(Seg::Index(len));
                accept(root, path, &format!("{shown}[{i}]"), v, test, errors);
                path.pop();
            }
        }
        _ => {}
    }
}

fn get_segments<'a>(value: &'a Value, segs: &[Seg]) -> Option<&'a Value> {
    segs.iter().try_fold(value, |value, seg| child(value, seg))
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;
    use serde_json::json;

    use super::*;

    #[test]
    fn paths() {
        let mut v = json!({"a": {"b": [1, 2]}});
        assert_eq!(get_path(&v, "a.b.1"), Some(&json!(2)));
        set_path(&mut v, "a.b.2", json!(3)).unwrap();
        set_path(&mut v, "x.y", json!(true)).unwrap();
        assert_eq!(v, json!({"a": {"b": [1, 2, 3]}, "x": {"y": true}}));
        assert!(set_path(&mut v, "a.b.9", json!(0)).is_err());
        assert_eq!(remove_path(&mut v, "a.b.0"), Some(json!(1)));
        assert_eq!(remove_path(&mut v, "x"), Some(json!({"y": true})));
        assert_eq!(v, json!({"a": {"b": [2, 3]}}));
    }

    #[test]
    fn diffs() {
        let base = json!({"a": 1, "c": {"x": 1, "y": 2}, "l": [1]});
        assert_eq!(diff(&base, &base), None);
        assert_eq!(
            diff(
                &json!({"a": 2, "c": {"x": 1, "y": 3}, "l": [1], "n": 0}),
                &base
            ),
            Some(json!({"a": 2, "c": {"y": 3}, "n": 0}))
        );
    }

    #[derive(Deserialize, Default, Debug, PartialEq)]
    #[serde(default)]
    struct Inner {
        n: u32,
        list: Vec<u32>,
    }

    #[derive(Deserialize, Default, Debug, PartialEq)]
    #[serde(default)]
    struct Outer {
        name: String,
        inner: Inner,
        items: Vec<Inner>,
    }

    #[test]
    fn lenient_keeps_valid_parts() {
        let (parsed, errors) = lenient::<Outer>(&json!({
            "name": 5,
            "inner": {"n": "x", "list": [1, "two", 3]},
            "items": [{"n": 1}, "bad", {"n": 2}],
        }));
        assert_eq!(
            parsed,
            Outer {
                name: String::new(),
                inner: Inner {
                    n: 0,
                    list: vec![1, 3]
                },
                items: vec![Inner { n: 1, list: vec![] }, Inner { n: 2, list: vec![] }],
            }
        );
        assert_eq!(errors.len(), 4, "{errors:?}");
        // The order depends on a serde_json feature other crates turn on.
        let is_named = errors.iter().any(|e| e.starts_with("`inner.list[1]`"));
        assert!(is_named, "{errors:?}");
    }
}
