//! Every menu, from one definition: the macOS menu bar, the hamburger menu,
//! and the right-click menus of terminals and the title bar.

use gpui::{App, Menu, MenuItem, Pixels, Point, Window};
use gpui_kit::component::native_menu::NativeMenu;
use vanitty_config::{Action, Command};

use super::actions::RunCommand;
use crate::store::Store;

enum Entry {
    Item(Action),
    /// An item whose menu wording differs from the action's label.
    Named(&'static str, Action),
    Separator,
    /// "New Tab with Profile", when there's more than one.
    Profiles,
}
use Entry::{Item, Named, Profiles, Separator};

type Section = (&'static str, &'static [Entry]);

const SETTINGS: Entry = Named("Settings…", Action::WindowPreferences);

const SHELL: Section = (
    "Shell",
    &[
        Item(Action::TabNew),
        Profiles,
        Item(Action::WindowNew),
        Separator,
        Item(Action::WindowReopenSession),
        Named("Save Layout…", Action::WindowSaveLayout),
        Named("Open Layout…", Action::WindowOpenLayout),
        Separator,
        Item(Action::PaneSplitRight),
        Item(Action::PaneSplitDown),
        Separator,
        Item(Action::PaneClose),
        Item(Action::WindowClose),
    ],
);

const EDIT: Section = (
    "Edit",
    &[
        Item(Action::EditorCopy),
        Item(Action::EditorPaste),
        Item(Action::EditorSelectAll),
        Separator,
        Item(Action::EditorSearch),
        Item(Action::EditorClearBuffer),
    ],
);

const VIEW: Section = (
    "View",
    &[
        Item(Action::ZoomReset),
        Item(Action::ZoomIn),
        Item(Action::ZoomOut),
        Separator,
        Item(Action::WindowToggleFullScreen),
        Item(Action::WindowToggleKeepOnTop),
    ],
);

const WINDOW: Section = (
    "Window",
    &[
        Item(Action::WindowMinimize),
        Item(Action::WindowZoom),
        Separator,
        Item(Action::TabNext),
        Item(Action::TabPrev),
        Item(Action::PaneNext),
        Item(Action::PanePrev),
    ],
);

/// What the macOS app menu holds, and the end of the hamburger menu.
const APP: &[Entry] = &[
    SETTINGS,
    Named("Change Theme…", Action::WindowThemes),
    Item(Action::WindowKeybindings),
    Item(Action::AppImportHyper),
];

const TERMINAL: &[Entry] = &[
    Item(Action::EditorCopy),
    Item(Action::EditorPaste),
    Item(Action::EditorSelectAll),
    Separator,
    Item(Action::EditorSearch),
    Item(Action::EditorClearBuffer),
    Separator,
    Item(Action::TabNew),
    Profiles,
    Item(Action::PaneSplitRight),
    Item(Action::PaneSplitDown),
    Item(Action::PaneClose),
    Separator,
    SETTINGS,
];

const TITLE_BAR: &[Entry] = &[
    Item(Action::TabNew),
    Item(Action::WindowNew),
    Separator,
    Item(Action::WindowToggleKeepOnTop),
    Separator,
    SETTINGS,
    Named("Change Theme…", Action::WindowThemes),
    Item(Action::WindowKeybindings),
];

fn item(name: impl Into<gpui::SharedString>, command: impl Into<Command>) -> MenuItem {
    MenuItem::action(name, RunCommand(command.into()))
}

fn profiles_menu(cx: &App) -> Option<MenuItem> {
    let profiles = &Store::global(cx).resolved.profiles;
    (profiles.len() > 1).then(|| {
        MenuItem::submenu(
            Menu::new("New Tab with Profile").items(profiles.iter().map(|profile| {
                item(
                    profile.name.clone(),
                    Command::WithProfile(Action::TabNew, profile.name.clone()),
                )
            })),
        )
    })
}

fn items(entries: &[Entry], cx: &App) -> Vec<MenuItem> {
    entries
        .iter()
        .filter_map(|entry| match entry {
            Item(action) => Some(item(action.label(), *action)),
            Named(name, action) => Some(item(*name, *action)),
            Separator => Some(MenuItem::separator()),
            Profiles => profiles_menu(cx),
        })
        .collect()
}

fn section((name, entries): Section, cx: &App) -> Menu {
    Menu::new(name).items(items(entries, cx))
}

fn popup(items: Vec<MenuItem>, position: Point<Pixels>, window: &mut Window, cx: &mut App) {
    NativeMenu::from(Menu::new("").items(items)).show(position, window, cx);
}

pub fn show_hamburger(position: Point<Pixels>, window: &mut Window, cx: &mut App) {
    let mut all: Vec<MenuItem> = [SHELL, EDIT, VIEW, WINDOW]
        .map(|s| MenuItem::submenu(section(s, cx)))
        .into();
    all.push(MenuItem::separator());
    all.extend(items(APP, cx));
    all.push(MenuItem::separator());
    all.push(item(Action::AppQuit.label(), Action::AppQuit));
    popup(all, position, window, cx);
}

pub fn show_terminal(position: Point<Pixels>, window: &mut Window, cx: &mut App) {
    popup(items(TERMINAL, cx), position, window, cx);
}

pub fn show_title_bar(position: Point<Pixels>, window: &mut Window, cx: &mut App) {
    popup(items(TITLE_BAR, cx), position, window, cx);
}

/// Sets the macOS menu bar. Other platforms have none.
#[cfg(target_os = "macos")]
pub fn install(cx: &mut App) {
    use super::actions::{About, HideApp, HideOthers, ShowAll};

    let mut app = vec![
        MenuItem::action("About Vanitty", About),
        MenuItem::separator(),
    ];
    app.extend(items(APP, cx));
    app.extend([
        item("Install vanitty Command…", Action::AppInstallCommand),
        MenuItem::separator(),
        MenuItem::action("Hide Vanitty", HideApp),
        MenuItem::action("Hide Others", HideOthers),
        MenuItem::action("Show All", ShowAll),
        MenuItem::separator(),
        item("Quit Vanitty", Action::AppQuit),
    ]);
    let mut menus = vec![Menu::new("Vanitty").items(app)];
    menus.extend([SHELL, EDIT, VIEW, WINDOW].map(|s| section(s, cx)));
    cx.set_menus(menus);
}

/// Sets the macOS menu bar. Other platforms have none.
#[cfg(not(target_os = "macos"))]
pub fn install(_cx: &mut App) {}
