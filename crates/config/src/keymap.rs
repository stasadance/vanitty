//! Commands, default keybindings per platform, and keybindings.json.

use std::borrow::Cow;
use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Platform {
    Macos,
    Linux,
    Windows,
}

impl Platform {
    pub const fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::Macos
        } else if cfg!(windows) {
            Self::Windows
        } else {
            Self::Linux
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Macos => "macOS",
            Self::Windows => "Windows",
            Self::Linux => "Linux",
        }
    }
}

macro_rules! actions {
    ($( $variant:ident = $id:literal, $label:literal; )*) => {
        /// A built-in command.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Action {
            $( $variant, )*
        }

        impl Action {
            pub const ALL: &'static [Self] = &[$( Self::$variant, )*];

            /// The id keybindings.json uses, e.g. `"tab:new"`.
            pub const fn id(self) -> &'static str {
                match self {
                    $( Self::$variant => $id, )*
                }
            }

            /// A menu and settings label, e.g. `"New Tab"`.
            pub const fn label(self) -> &'static str {
                match self {
                    $( Self::$variant => $label, )*
                }
            }

            pub fn from_id(id: &str) -> Option<Self> {
                match id {
                    $( $id => Some(Self::$variant), )*
                    _ => None,
                }
            }
        }
    };
}

actions! {
    WindowNew = "window:new", "New Window";
    WindowClose = "window:close", "Close Window";
    WindowMinimize = "window:minimize", "Minimize";
    WindowZoom = "window:zoom", "Zoom Window";
    WindowToggleFullScreen = "window:toggleFullScreen", "Toggle Full Screen";
    WindowToggleKeepOnTop = "window:toggleKeepOnTop", "Toggle Always on Top";
    WindowReload = "window:reload", "Reload Config";
    WindowPreferences = "window:preferences", "Settings";
    WindowKeybindings = "window:keybindings", "Keybindings";
    WindowThemes = "window:themes", "Change Theme";
    WindowHamburgerMenu = "window:hamburgerMenu", "Open Menu";
    WindowReopenSession = "window:reopenSession", "Reopen Last Session";
    WindowSaveLayout = "window:saveLayout", "Save Layout";
    WindowOpenLayout = "window:openLayout", "Open Layout";
    AppQuit = "app:quit", "Quit";
    AppAbout = "app:about", "About Vanitty";
    AppCheckForUpdates = "app:checkForUpdates", "Check for Updates";
    AppInstallCommand = "app:installCommand", "Install vanitty Command";
    AppImportHyper = "app:importHyper", "Import Hyper Config";
    ZoomReset = "zoom:reset", "Reset Zoom";
    ZoomIn = "zoom:in", "Zoom In";
    ZoomOut = "zoom:out", "Zoom Out";
    TabNew = "tab:new", "New Tab";
    TabNext = "tab:next", "Next Tab";
    TabPrev = "tab:prev", "Previous Tab";
    TabJump1 = "tab:jump:1", "Go to Tab 1";
    TabJump2 = "tab:jump:2", "Go to Tab 2";
    TabJump3 = "tab:jump:3", "Go to Tab 3";
    TabJump4 = "tab:jump:4", "Go to Tab 4";
    TabJump5 = "tab:jump:5", "Go to Tab 5";
    TabJump6 = "tab:jump:6", "Go to Tab 6";
    TabJump7 = "tab:jump:7", "Go to Tab 7";
    TabJump8 = "tab:jump:8", "Go to Tab 8";
    TabJumpLast = "tab:jump:last", "Go to Last Tab";
    PaneFocusLeft = "pane:focusLeft", "Focus Pane Left";
    PaneFocusRight = "pane:focusRight", "Focus Pane Right";
    PaneFocusUp = "pane:focusUp", "Focus Pane Above";
    PaneFocusDown = "pane:focusDown", "Focus Pane Below";
    PaneNext = "pane:next", "Next Pane";
    PanePrev = "pane:prev", "Previous Pane";
    PaneSplitRight = "pane:splitRight", "Split Right";
    PaneSplitDown = "pane:splitDown", "Split Down";
    PaneClose = "pane:close", "Close Pane";
    EditorUndo = "editor:undo", "Undo";
    EditorRedo = "editor:redo", "Redo";
    EditorCut = "editor:cut", "Cut";
    EditorCopy = "editor:copy", "Copy";
    EditorPaste = "editor:paste", "Paste";
    EditorSelectAll = "editor:selectAll", "Select All";
    EditorClearBuffer = "editor:clearBuffer", "Clear";
    EditorSearch = "editor:search", "Find";
    EditorSearchClose = "editor:search-close", "Close Find";
    EditorMovePreviousWord = "editor:movePreviousWord", "Move to Previous Word";
    EditorMoveNextWord = "editor:moveNextWord", "Move to Next Word";
    EditorMoveBeginningLine = "editor:moveBeginningLine", "Move to Line Start";
    EditorMoveEndLine = "editor:moveEndLine", "Move to Line End";
    EditorDeletePreviousWord = "editor:deletePreviousWord", "Delete Previous Word";
    EditorDeleteNextWord = "editor:deleteNextWord", "Delete Next Word";
    EditorDeleteBeginningLine = "editor:deleteBeginningLine", "Delete to Line Start";
    EditorDeleteEndLine = "editor:deleteEndLine", "Delete to Line End";
    EditorBreak = "editor:break", "Send Ctrl+C";
    EditorStop = "editor:stop", "Send Ctrl+Z";
    EditorQuit = "editor:quit", "Send Ctrl+\\";
    EditorTmux = "editor:tmux", "Send Ctrl+B";
}

/// Where a tab jump goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabJump {
    /// 0-based.
    Index(usize),
    Last,
}

impl Action {
    const TAB_JUMPS: [Self; 8] = [
        Self::TabJump1,
        Self::TabJump2,
        Self::TabJump3,
        Self::TabJump4,
        Self::TabJump5,
        Self::TabJump6,
        Self::TabJump7,
        Self::TabJump8,
    ];

    /// Whether `"<id>:<profile>"` runs it with a profile.
    pub const fn takes_profile(self) -> bool {
        matches!(
            self,
            Self::TabNew | Self::PaneSplitRight | Self::PaneSplitDown | Self::WindowNew
        )
    }

    pub fn tab_jump(self) -> Option<TabJump> {
        if self == Self::TabJumpLast {
            return Some(TabJump::Last);
        }
        Self::TAB_JUMPS
            .iter()
            .position(|a| *a == self)
            .map(TabJump::Index)
    }

    /// Editor commands make no sense while typing in a text field, and the
    /// keys that focus panes select text there.
    pub const fn allowed_in_input(self) -> bool {
        !matches!(
            self,
            Self::PaneFocusLeft
                | Self::PaneFocusRight
                | Self::PaneFocusUp
                | Self::PaneFocusDown
                | Self::EditorUndo
                | Self::EditorRedo
                | Self::EditorClearBuffer
                | Self::EditorSearch
                | Self::EditorMovePreviousWord
                | Self::EditorMoveNextWord
                | Self::EditorMoveBeginningLine
                | Self::EditorMoveEndLine
                | Self::EditorDeletePreviousWord
                | Self::EditorDeleteNextWord
                | Self::EditorDeleteBeginningLine
                | Self::EditorDeleteEndLine
                | Self::EditorBreak
                | Self::EditorStop
                | Self::EditorQuit
                | Self::EditorTmux
        )
    }
}

/// What a keybinding runs.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Command {
    Action(Action),
    /// `tab:new:<profile>` and the like.
    WithProfile(Action, String),
    /// An id Vanitty doesn't know; kept so keybindings.json round-trips.
    Unknown(String),
}

impl Command {
    pub fn parse(id: &str) -> Self {
        if let Some(action) = Action::from_id(id) {
            return Self::Action(action);
        }
        for action in Action::ALL.iter().filter(|a| a.takes_profile()) {
            if let Some(profile) = id
                .strip_prefix(action.id())
                .and_then(|rest| rest.strip_prefix(':'))
                .filter(|p| !p.is_empty())
            {
                return Self::WithProfile(*action, profile.to_owned());
            }
        }
        Self::Unknown(id.to_owned())
    }

    pub fn id(&self) -> Cow<'_, str> {
        match self {
            Self::Action(a) => Cow::Borrowed(a.id()),
            Self::WithProfile(a, p) => Cow::Owned(format!("{}:{p}", a.id())),
            Self::Unknown(id) => Cow::Borrowed(id),
        }
    }

    pub fn action(&self) -> Option<Action> {
        match self {
            Self::Action(a) | Self::WithProfile(a, _) => Some(*a),
            Self::Unknown(_) => None,
        }
    }

    pub fn profile(&self) -> Option<&str> {
        match self {
            Self::WithProfile(_, p) => Some(p),
            _ => None,
        }
    }

    pub fn label(&self) -> Cow<'_, str> {
        match self {
            Self::Action(a) => Cow::Borrowed(a.label()),
            Self::WithProfile(a, p) => Cow::Owned(format!("{} ({p})", a.label())),
            Self::Unknown(id) => Cow::Borrowed(id),
        }
    }
}

impl From<Action> for Command {
    fn from(action: Action) -> Self {
        Self::Action(action)
    }
}

impl fmt::Display for Command {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.id())
    }
}

impl Serialize for Command {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.id())
    }
}

impl<'de> Deserialize<'de> for Command {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(Self::parse(&String::deserialize(deserializer)?))
    }
}

/// An entry of keybindings.json. A `command` of `"-cmd"` removes `cmd`'s
/// default bindings: all of them, or only `key` when given.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct UserBinding {
    #[serde(default)]
    pub key: String,
    pub command: String,
}

impl UserBinding {
    pub fn new(key: impl Into<String>, command: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            command: command.into(),
        }
    }
}

/// Reads keybindings.json's parsed array; entries without a string
/// `command` are skipped.
pub fn user_bindings_from_value(value: &Value) -> Result<Vec<UserBinding>, String> {
    let Value::Array(items) = value else {
        return Err("keybindings.json must be a list of { \"key\", \"command\" } entries.".into());
    };
    Ok(items
        .iter()
        .filter_map(|item| UserBinding::deserialize(item).ok())
        .collect())
}

type Defaults = &'static [(&'static str, &'static [&'static str])];

/// The tab jump prefix, then the default keymaps per platform.
const DARWIN: (&str, Defaults) = (
    "command",
    &[
        ("window:reload", &["command+shift+r"]),
        ("window:preferences", &["command+,"]),
        ("zoom:reset", &["command+0"]),
        ("zoom:in", &["command+plus", "command+="]),
        ("zoom:out", &["command+-"]),
        ("window:new", &["command+n"]),
        ("window:minimize", &["command+m"]),
        ("window:zoom", &["ctrl+alt+command+m"]),
        ("window:toggleFullScreen", &["command+ctrl+f"]),
        ("window:close", &["command+shift+w"]),
        ("tab:new", &["command+t"]),
        ("window:reopenSession", &["command+shift+t"]),
        ("window:openLayout", &["command+shift+l"]),
        (
            "tab:next",
            &[
                "command+shift+]",
                "command+shift+right",
                "command+alt+right",
                "ctrl+tab",
            ],
        ),
        (
            "tab:prev",
            &[
                "command+shift+[",
                "command+shift+left",
                "command+alt+left",
                "ctrl+shift+tab",
            ],
        ),
        ("pane:focusLeft", &["ctrl+shift+left"]),
        ("pane:focusRight", &["ctrl+shift+right"]),
        ("pane:focusUp", &["ctrl+shift+up"]),
        ("pane:focusDown", &["ctrl+shift+down"]),
        ("pane:splitRight", &["command+d"]),
        ("pane:splitDown", &["command+shift+d"]),
        ("pane:close", &["command+w"]),
        ("editor:undo", &["command+z"]),
        ("editor:redo", &["command+y"]),
        ("editor:cut", &["command+x"]),
        ("editor:copy", &["command+c"]),
        ("editor:paste", &["command+v"]),
        ("editor:selectAll", &["command+a"]),
        ("editor:search", &["command+f"]),
        ("editor:search-close", &["esc"]),
        ("editor:movePreviousWord", &["alt+left"]),
        ("editor:moveNextWord", &["alt+right"]),
        ("editor:moveBeginningLine", &["command+left"]),
        ("editor:moveEndLine", &["command+right"]),
        ("editor:deletePreviousWord", &["alt+backspace"]),
        ("editor:deleteNextWord", &["alt+delete"]),
        ("editor:deleteBeginningLine", &["command+backspace"]),
        ("editor:deleteEndLine", &["command+delete"]),
        ("editor:clearBuffer", &["command+k"]),
        ("editor:break", &["ctrl+c"]),
        ("app:quit", &["command+q"]),
    ],
);

const LINUX: (&str, Defaults) = (
    "ctrl",
    &[
        ("window:reload", &["ctrl+shift+r"]),
        ("window:preferences", &["ctrl+,"]),
        ("window:hamburgerMenu", &["alt+f"]),
        ("zoom:reset", &["ctrl+0"]),
        ("zoom:in", &["ctrl+="]),
        ("zoom:out", &["ctrl+-"]),
        ("window:new", &["ctrl+shift+n"]),
        ("window:minimize", &["ctrl+shift+m"]),
        ("window:zoom", &["ctrl+shift+alt+m"]),
        ("window:toggleFullScreen", &["f11"]),
        ("window:close", &["ctrl+shift+q"]),
        ("tab:new", &["ctrl+shift+t"]),
        ("window:reopenSession", &["ctrl+shift+alt+t"]),
        ("window:openLayout", &["ctrl+shift+l"]),
        ("tab:next", &["ctrl+shift+]", "ctrl+alt+right", "ctrl+tab"]),
        (
            "tab:prev",
            &["ctrl+shift+[", "ctrl+alt+left", "ctrl+shift+tab"],
        ),
        ("pane:focusLeft", &["ctrl+shift+left"]),
        ("pane:focusRight", &["ctrl+shift+right"]),
        ("pane:focusUp", &["ctrl+shift+up"]),
        ("pane:focusDown", &["ctrl+shift+down"]),
        ("pane:splitRight", &["ctrl+shift+d"]),
        ("pane:splitDown", &["ctrl+shift+e"]),
        ("pane:close", &["ctrl+shift+w"]),
        ("editor:undo", &["ctrl+shift+z"]),
        ("editor:redo", &["ctrl+shift+y"]),
        ("editor:cut", &["ctrl+shift+x"]),
        ("editor:copy", &["ctrl+shift+c"]),
        ("editor:paste", &["ctrl+shift+v"]),
        ("editor:selectAll", &["ctrl+shift+a"]),
        ("editor:search", &["ctrl+shift+f"]),
        ("editor:search-close", &["esc"]),
        ("editor:movePreviousWord", &["ctrl+left"]),
        ("editor:moveNextWord", &["ctrl+right"]),
        ("editor:moveBeginningLine", &["home"]),
        ("editor:moveEndLine", &["end"]),
        ("editor:deletePreviousWord", &["ctrl+backspace"]),
        ("editor:deleteNextWord", &["ctrl+del"]),
        ("editor:deleteBeginningLine", &["ctrl+home"]),
        ("editor:deleteEndLine", &["ctrl+end"]),
        ("editor:clearBuffer", &["ctrl+shift+k"]),
        ("editor:break", &["ctrl+c"]),
    ],
);

/// Windows is Linux with these replaced in place.
const WINDOWS_OVERRIDES: Defaults = &[
    ("window:close", &["ctrl+shift+q", "alt+f4"]),
    ("tab:next", &["ctrl+tab"]),
    ("tab:prev", &["ctrl+shift+tab"]),
    ("editor:movePreviousWord", &[""]),
    ("editor:moveNextWord", &[""]),
];

/// The default keys for this platform, command by command, in order.
pub fn default_keymap(
    platform: Platform,
) -> (&'static str, Vec<(&'static str, &'static [&'static str])>) {
    let (prefix, table) = match platform {
        Platform::Macos => DARWIN,
        Platform::Linux | Platform::Windows => LINUX,
    };
    let mut entries = table.to_vec();
    if platform == Platform::Windows {
        for (command, keys) in &mut entries {
            if let Some((_, over)) = WINDOWS_OVERRIDES.iter().find(|(c, _)| c == command) {
                *keys = over;
            }
        }
    }
    (prefix, entries)
}

const MOD_ALIASES: &[(&str, &str)] = &[
    ("command", "meta"),
    ("cmd", "meta"),
    ("meta", "meta"),
    ("super", "meta"),
    ("win", "meta"),
    ("ctrl", "ctrl"),
    ("control", "ctrl"),
    ("alt", "alt"),
    ("option", "alt"),
    ("opt", "alt"),
    ("shift", "shift"),
];

const KEY_ALIASES: &[(&str, &str)] = &[
    ("plus", "="),
    ("escape", "esc"),
    ("del", "delete"),
    ("return", "enter"),
    ("space", " "),
    ("arrowleft", "left"),
    ("arrowright", "right"),
    ("arrowup", "up"),
    ("arrowdown", "down"),
];

const MOD_ORDER: [&str; 4] = ["ctrl", "alt", "shift", "meta"];

fn lookup(table: &[(&str, &'static str)], key: &str) -> Option<&'static str> {
    table.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

/// Canonical form, e.g. `"ctrl+shift+t"`; `""` for an empty binding.
/// Modifiers come in the order ctrl, alt, shift, meta, and aliases such as
/// `command`, `option`, `escape` and `plus` are resolved.
pub fn normalize_key(key: &str) -> String {
    let lower = key.to_lowercase();
    let lower = match lower.strip_suffix("++") {
        Some(rest) => format!("{rest}+plus"),
        None => lower,
    };
    let mut mods = [false; 4];
    let mut main = String::new();
    for part in lower.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        if let Some(m) = lookup(MOD_ALIASES, part) {
            if let Some(i) = MOD_ORDER.iter().position(|o| *o == m) {
                mods[i] = true;
            }
        } else {
            lookup(KEY_ALIASES, part)
                .unwrap_or(part)
                .clone_into(&mut main);
        }
    }
    if main.is_empty() {
        return String::new();
    }
    canonical(mods, &main)
}

/// Symbols typed with Shift, and their key, on a US keyboard. Platforms
/// report `ctrl+shift+]` as `ctrl+}`, so both have the same canonical form.
const SHIFTED: &[(&str, &str)] = &[
    ("~", "`"),
    ("!", "1"),
    ("@", "2"),
    ("#", "3"),
    ("$", "4"),
    ("%", "5"),
    ("^", "6"),
    ("&", "7"),
    ("*", "8"),
    ("(", "9"),
    (")", "0"),
    ("_", "-"),
    ("+", "="),
    ("{", "["),
    ("}", "]"),
    ("|", "\\"),
    (":", ";"),
    ("\"", "'"),
    ("<", ","),
    (">", "."),
    ("?", "/"),
];

fn canonical(mut mods: [bool; 4], main: &str) -> String {
    let unshifted = lookup(SHIFTED, main);
    mods[2] |= unshifted.is_some();
    let main = unshifted.unwrap_or(main);
    let mut out: Vec<&str> = MOD_ORDER
        .iter()
        .zip(mods)
        .filter_map(|(m, on)| on.then_some(*m))
        .collect();
    out.push(main);
    out.join("+")
}

/// Pressed modifiers, for [`key_from_parts`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(clippy::struct_excessive_bools)]
pub struct Modifiers {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// Cmd on macOS, the Windows key elsewhere.
    pub meta: bool,
}

/// The canonical key for a key press, matching [`normalize_key`]. `key` is
/// the unshifted key name (`"t"`, `"="`, `"left"`, `"escape"`...). Lone
/// modifier presses give `""`.
pub fn key_from_parts(mods: Modifiers, key: &str) -> String {
    let lower = key.to_lowercase();
    let main = lookup(KEY_ALIASES, &lower).unwrap_or(&lower);
    if main.is_empty() || lookup(MOD_ALIASES, main).is_some() {
        return String::new();
    }
    canonical([mods.ctrl, mods.alt, mods.shift, mods.meta], main)
}

/// One binding, as written (not normalized).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    pub key: String,
    pub command: Command,
}

/// Platform defaults, then keybindings.json in order (`"-cmd"` unbinds).
/// Later entries win when the [`Keymap`] is built.
pub fn resolve_bindings(platform: Platform, user: &[UserBinding]) -> Vec<Binding> {
    let mut bindings: Vec<Binding> = Vec::new();
    let (prefix, defaults) = default_keymap(platform);
    for (command, keys) in defaults {
        for key in keys {
            bindings.push(Binding {
                key: (*key).to_owned(),
                command: Command::parse(command),
            });
        }
    }
    bindings.extend(tab_jumps(prefix));

    for b in user {
        if let Some(command) = b.command.strip_prefix('-') {
            let command = Command::parse(command);
            let key = normalize_key(&b.key);
            bindings.retain(|x| {
                !(x.command == command && (key.is_empty() || normalize_key(&x.key) == key))
            });
        } else {
            bindings.push(Binding {
                key: b.key.clone(),
                command: Command::parse(&b.command),
            });
        }
    }
    bindings
}

/// `prefix+1`..`prefix+8` and `prefix+9` for the last tab.
fn tab_jumps(prefix: &str) -> impl Iterator<Item = Binding> + '_ {
    Action::TAB_JUMPS
        .iter()
        .chain([&Action::TabJumpLast])
        .zip(1..)
        .map(move |(action, n)| Binding {
            key: format!("{prefix}+{n}"),
            command: Command::Action(*action),
        })
}

/// Key → command, in binding order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Keymap {
    entries: Vec<(String, Command)>,
}

impl Keymap {
    pub fn build(platform: Platform, user: &[UserBinding]) -> Self {
        Self::from_bindings(&resolve_bindings(platform, user))
    }

    pub fn defaults(platform: Platform) -> Self {
        Self::build(platform, &[])
    }

    /// Later bindings of a key replace earlier ones, keeping their place.
    pub fn from_bindings(bindings: &[Binding]) -> Self {
        let mut map = Self::default();
        for b in bindings {
            let key = normalize_key(&b.key);
            if key.is_empty() {
                continue;
            }
            match map.entries.iter_mut().find(|(k, _)| *k == key) {
                Some(entry) => entry.1 = b.command.clone(),
                None => map.entries.push((key, b.command.clone())),
            }
        }
        map
    }

    /// The command bound to a canonical key (see [`key_from_parts`]).
    pub fn get(&self, key: &str) -> Option<&Command> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, c)| c)
    }

    /// Like [`Keymap::get`], normalizing the key first.
    pub fn lookup(&self, key: &str) -> Option<&Command> {
        self.get(&normalize_key(key))
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &Command)> {
        self.entries.iter().map(|(k, c)| (k.as_str(), c))
    }

    pub fn keys_for<'a>(&'a self, command: &'a Command) -> impl Iterator<Item = &'a str> + 'a {
        self.iter()
            .filter(move |(_, c)| *c == command)
            .map(|(k, _)| k)
    }

    /// The first key bound to a command, for menus.
    pub fn key_for(&self, command: &Command) -> Option<&str> {
        self.iter().find(|(_, c)| *c == command).map(|(k, _)| k)
    }

    /// Every binding as keybindings.json entries, for the defaults reference.
    pub fn to_user_bindings(&self) -> Vec<UserBinding> {
        self.iter()
            .map(|(k, c)| UserBinding::new(k, c.id()))
            .collect()
    }
}

/// The smallest keybindings.json that turns the platform defaults into
/// `desired` (key, command) pairs: removals for dropped defaults, then
/// additions.
pub fn user_bindings_for(platform: Platform, desired: &[(String, Command)]) -> Vec<UserBinding> {
    let defaults = Keymap::defaults(platform);
    let wanted = Keymap::from_bindings(
        &desired
            .iter()
            .map(|(key, command)| Binding {
                key: key.clone(),
                command: command.clone(),
            })
            .collect::<Vec<_>>(),
    );
    let mut out: Vec<UserBinding> = defaults
        .iter()
        .filter(|(k, c)| wanted.get(k) != Some(c))
        .map(|(k, c)| UserBinding::new(k, format!("-{}", c.id())))
        .collect();
    out.extend(
        wanted
            .iter()
            .filter(|(k, c)| defaults.get(k) != Some(c))
            .map(|(k, c)| UserBinding::new(k, c.id())),
    );
    out
}

/// A key bound to more than one command; the last one wins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    pub key: String,
    pub commands: Vec<Command>,
}

impl Conflict {
    pub fn winner(&self) -> &Command {
        &self.commands[self.commands.len() - 1]
    }
}

/// Keys that several different commands are bound to, in binding order.
pub fn conflicts(bindings: &[Binding]) -> Vec<Conflict> {
    let mut by_key: Vec<Conflict> = Vec::new();
    for b in bindings {
        let key = normalize_key(&b.key);
        if key.is_empty() {
            continue;
        }
        match by_key.iter_mut().find(|c| c.key == key) {
            Some(entry) => {
                entry.commands.retain(|c| *c != b.command);
                entry.commands.push(b.command.clone());
            }
            None => by_key.push(Conflict {
                key,
                commands: vec![b.command.clone()],
            }),
        }
    }
    by_key.retain(|c| c.commands.len() > 1);
    by_key
}

/// Converts a Hyper `keymaps` object to keybindings.json entries. Hyper
/// replaced a command's default keys when you rebound it, so each command
/// first removes its defaults.
pub fn from_hyper_keymaps(keymaps: &serde_json::Map<String, Value>) -> Vec<UserBinding> {
    let mut out = Vec::new();
    for (command, keys) in keymaps {
        let keys: Vec<&str> = match keys {
            Value::String(s) => vec![s.as_str()],
            Value::Array(items) => items.iter().filter_map(Value::as_str).collect(),
            _ => continue,
        };
        if command == "tab:jump:prefix" {
            if let Some(prefix) = keys.first() {
                out.extend(tab_jumps(prefix).map(|b| UserBinding::new(b.key, b.command.id())));
            }
            continue;
        }
        out.push(UserBinding::new("", format!("-{command}")));
        out.extend(
            keys.into_iter()
                .filter(|k| !k.is_empty())
                .map(|k| UserBinding::new(k, command.clone())),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn cmd(id: &str) -> Command {
        Command::parse(id)
    }

    #[test]
    fn normalizes_keys() {
        assert_eq!(normalize_key("Shift+Ctrl+T"), "ctrl+shift+t");
        assert_eq!(normalize_key("command+plus"), "meta+=");
        assert_eq!(normalize_key("cmd++"), "meta+=");
        assert_eq!(normalize_key("Option+Escape"), "alt+esc");
        assert_eq!(normalize_key("ctrl+del"), "ctrl+delete");
        assert_eq!(normalize_key("ctrl + space"), "ctrl+ ");
        assert_eq!(normalize_key(""), "");
        assert_eq!(normalize_key("ctrl+shift"), "");
        assert_eq!(
            key_from_parts(
                Modifiers {
                    ctrl: true,
                    shift: true,
                    ..Modifiers::default()
                },
                "T"
            ),
            "ctrl+shift+t"
        );
        assert_eq!(key_from_parts(Modifiers::default(), "Escape"), "esc");
        assert_eq!(key_from_parts(Modifiers::default(), "shift"), "");
    }

    #[test]
    fn commands_parse() {
        assert_eq!(cmd("tab:new"), Command::Action(Action::TabNew));
        assert_eq!(
            cmd("tab:new:fish"),
            Command::WithProfile(Action::TabNew, "fish".into())
        );
        assert_eq!(cmd("tab:new:fish").id(), "tab:new:fish");
        assert_eq!(
            cmd("tab:jump:3").action().and_then(Action::tab_jump),
            Some(TabJump::Index(2))
        );
        assert_eq!(cmd("pane:close:x"), Command::Unknown("pane:close:x".into()));
        for a in Action::ALL {
            assert_eq!(Action::from_id(a.id()), Some(*a));
        }
    }

    #[test]
    fn defaults_per_platform() {
        let linux = Keymap::defaults(Platform::Linux);
        assert_eq!(linux.get("ctrl+shift+t"), Some(&cmd("tab:new")));
        assert_eq!(linux.get("ctrl+9"), Some(&cmd("tab:jump:last")));
        assert_eq!(
            linux.get("ctrl+delete"),
            Some(&cmd("editor:deleteNextWord"))
        );
        for platform in [Platform::Linux, Platform::Macos, Platform::Windows] {
            let keymap = Keymap::defaults(platform);
            for (key, command) in [
                ("ctrl+shift+left", "pane:focusLeft"),
                ("ctrl+shift+right", "pane:focusRight"),
                ("ctrl+shift+up", "pane:focusUp"),
                ("ctrl+shift+down", "pane:focusDown"),
            ] {
                assert_eq!(keymap.get(key), Some(&cmd(command)));
            }
        }
        let mac = Keymap::defaults(Platform::Macos);
        assert_eq!(mac.get("meta+="), Some(&cmd("zoom:in")));
        assert_eq!(mac.get("ctrl+alt+meta+m"), Some(&cmd("window:zoom")));
        assert_eq!(mac.get("meta+1"), Some(&cmd("tab:jump:1")));
        let win = Keymap::defaults(Platform::Windows);
        assert_eq!(win.get("alt+f4"), Some(&cmd("window:close")));
        assert_eq!(win.get("ctrl+left"), None);
        assert_eq!(win.key_for(&cmd("tab:next")), Some("ctrl+tab"));
    }

    #[test]
    fn user_overlay() {
        let user = [
            UserBinding::new("", "-tab:new"),
            UserBinding::new("ctrl+t", "tab:new"),
            UserBinding::new("ctrl+shift+tab", "-tab:prev"),
            UserBinding::new("ctrl+shift+e", "tab:new:fish"),
            UserBinding::new("ctrl+k", "plugin:thing"),
        ];
        let map = Keymap::build(Platform::Linux, &user);
        assert_eq!(map.get("ctrl+shift+t"), None);
        assert_eq!(map.get("ctrl+t"), Some(&cmd("tab:new")));
        assert_eq!(map.get("ctrl+shift+tab"), None);
        assert_eq!(map.get("ctrl+shift+["), Some(&cmd("tab:prev")));
        assert_eq!(map.lookup("Shift+Ctrl+E"), Some(&cmd("tab:new:fish")));
        assert_eq!(map.get("ctrl+k"), Some(&cmd("plugin:thing")));

        let found = conflicts(&resolve_bindings(Platform::Linux, &user));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].key, "ctrl+shift+e");
        assert_eq!(found[0].winner(), &cmd("tab:new:fish"));
        assert_eq!(conflicts(&resolve_bindings(Platform::Macos, &[])), vec![]);
    }

    #[test]
    fn minimal_overlay_rebuilds_desired() {
        let mut desired: Vec<(String, Command)> = Keymap::defaults(Platform::Linux)
            .iter()
            .filter(|(k, _)| *k != "ctrl+shift+t")
            .map(|(k, c)| (k.to_owned(), c.clone()))
            .collect();
        desired.push(("ctrl+t".into(), cmd("tab:new")));
        desired.push(("ctrl+shift+w".into(), cmd("window:close")));
        let overlay = user_bindings_for(Platform::Linux, &desired);
        assert_eq!(overlay.len(), 4, "{overlay:?}");
        let sorted = |map: &Keymap| {
            let mut v: Vec<(String, String)> = map
                .iter()
                .map(|(k, c)| (k.to_owned(), c.id().into_owned()))
                .collect();
            v.sort();
            v
        };
        let wanted: Vec<Binding> = desired
            .into_iter()
            .map(|(key, command)| Binding { key, command })
            .collect();
        assert_eq!(
            sorted(&Keymap::build(Platform::Linux, &overlay)),
            sorted(&Keymap::from_bindings(&wanted))
        );
    }

    #[test]
    fn hyper_keymaps() {
        let keymaps =
            json!({"tab:jump:prefix": "alt", "tab:new": ["ctrl+t", ""], "window:close": "ctrl+q"});
        let bindings = from_hyper_keymaps(keymaps.as_object().unwrap());
        let map = Keymap::build(Platform::Linux, &bindings);
        assert_eq!(map.get("alt+1"), Some(&cmd("tab:jump:1")));
        assert_eq!(map.get("alt+9"), Some(&cmd("tab:jump:last")));
        assert_eq!(map.get("ctrl+t"), Some(&cmd("tab:new")));
        assert_eq!(map.get("ctrl+shift+t"), None);
        assert_eq!(map.get("ctrl+q"), Some(&cmd("window:close")));
        assert_eq!(map.get("ctrl+shift+q"), None);
    }

    #[test]
    fn reads_keybindings_file() {
        let v = json!([{"key": "ctrl+t", "command": "tab:new"}, {"command": "-tab:prev"}, {"key": 1}, 5]);
        assert_eq!(user_bindings_from_value(&v).unwrap().len(), 2);
        assert!(user_bindings_from_value(&json!({})).is_err());
    }
}
