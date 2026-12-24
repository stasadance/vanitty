//! The store against a real config folder.

use std::fs;

use gpui::TestAppContext;
use tempfile::TempDir;

use super::*;

fn open(files: &[(&str, &str)], cx: &mut TestAppContext) -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (name, text) in files {
        fs::write(dir.path().join(name), text).unwrap();
    }
    cx.update(|cx| cx.set_global(Store::load(ConfigDir::new(dir.path()))));
    dir
}

fn set_font_size(size: f64, cx: &mut TestAppContext) {
    cx.update(|cx| Store::update(cx, |s| s.term.font_size = size));
}

fn wait(cx: &mut TestAppContext, time: Duration) {
    cx.executor().advance_clock(time);
    cx.run_until_parked();
}

fn read(dir: &TempDir, name: &str) -> String {
    fs::read_to_string(dir.path().join(name)).unwrap()
}

#[gpui::test]
fn broken_files_are_kept_before_saving(cx: &mut TestAppContext) {
    let (settings, keys) = ("{\"fontSize\": 15 \"bell\": 1}", "[{]");
    let dir = open(
        &[("settings.json", settings), ("keybindings.json", keys)],
        cx,
    );
    // Nothing is written before the user changes something.
    cx.update(Store::flush);
    assert_eq!(read(&dir, "settings.json"), settings);
    assert_eq!(read(&dir, "keybindings.json"), keys);

    set_font_size(20., cx);
    cx.update(|cx| Store::update_keybindings(cx, vec![UserBinding::new("f5", "tab:new")]));
    wait(cx, SAVE_DELAY);
    assert!(read(&dir, "settings.json").contains("20"));
    assert!(read(&dir, "keybindings.json").contains("f5"));
    assert_eq!(read(&dir, "settings.broken.json"), settings);
    assert_eq!(read(&dir, "keybindings.broken.json"), keys);
    cx.update(|cx| {
        let notes = Store::global(cx).notes.join("\n");
        assert!(notes.contains("settings.broken.json"), "{notes}");
        assert!(notes.contains("keybindings.broken.json"), "{notes}");
    });
}

#[gpui::test]
fn starting_over_keeps_broken_files(cx: &mut TestAppContext) {
    let dir = open(
        &[("settings.json", "{oops"), ("keybindings.json", "[{]")],
        cx,
    );
    cx.update(|cx| Store::reset_all(cx).unwrap());
    assert_eq!(read(&dir, "settings.broken.json"), "{oops");
    assert_eq!(read(&dir, "keybindings.broken.json"), "[{]");
    assert_eq!(read(&dir, "settings.json"), "{}\n");
}

#[gpui::test]
fn edits_to_the_files_are_taken_in(cx: &mut TestAppContext) {
    let dir = open(&[("settings.json", "{}")], cx);
    let write = |text: &str| fs::write(dir.path().join("settings.json"), text).unwrap();
    write("{\"scrollback\": 5}");
    // This change isn't on disk yet.
    set_font_size(20., cx);
    cx.update(Store::refresh);
    let store = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let term = &Store::global(cx).settings.term;
            (term.font_size.to_string(), term.scrollback)
        })
    };
    assert_eq!(store(cx), ("20".into(), 5));
    // Nobody tells the store about this one before it saves.
    write("{\"scrollback\": 6}");
    wait(cx, SAVE_DELAY);
    let saved = read(&dir, "settings.json");
    assert!(saved.contains("20") && saved.contains('6'), "{saved}");
    assert_eq!(store(cx), ("20".into(), 6));

    // A mistake keeps the last good settings.
    write("{\"scrollback\": 7");
    cx.update(Store::refresh);
    assert_eq!(store(cx), ("20".into(), 6));
    write("{\"scrollback\": 7}");
    cx.update(Store::refresh);
    assert_eq!(store(cx), (TermConfig::default().font_size.to_string(), 7));
}

#[gpui::test]
fn own_saves_notify_nobody(cx: &mut TestAppContext) {
    let _dir = open(&[("settings.json", "{}")], cx);
    set_font_size(20., cx);
    wait(cx, SAVE_DELAY);
    let revision = |cx: &mut TestAppContext| cx.update(|cx| Store::global(cx).revision);
    let before = revision(cx);
    cx.update(Store::refresh);
    assert_eq!(revision(cx), before);
}

#[gpui::test]
fn a_failed_save_is_tried_again(cx: &mut TestAppContext) {
    let dir = open(&[("settings.json", "{}")], cx);
    let folder = dir.path().to_owned();
    // A file where the folder was makes every write fail.
    fs::remove_dir_all(&folder).unwrap();
    fs::write(&folder, "").unwrap();
    set_font_size(20., cx);
    wait(cx, SAVE_DELAY);
    cx.update(|cx| {
        let store = Store::global(cx);
        assert!(store.notes.iter().any(|n| n.contains("Couldn't save")));
        assert!((store.settings.term.font_size - 20.).abs() < f64::EPSILON);
    });
    fs::remove_file(&folder).unwrap();
    wait(cx, RETRY_DELAY);
    assert!(read(&dir, "settings.json").contains("20"));
}
