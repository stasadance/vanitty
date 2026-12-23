<p align="center">
  <img alt="Vanitty" src="docs/assets/logo-light.svg#gh-light-mode-only" width="360">
  <img alt="Vanitty" src="docs/assets/logo-dark.svg#gh-dark-mode-only" width="360">
</p>

<p align="center">A fast, native terminal built with Rust and GPUI.</p>

<p align="center"><img alt="Vanitty with tabs and a split running neofetch, git log and code" src="docs/assets/screenshots/hero.png"></p>

## Features

- Tabs (drag to reorder), split panes (drag dividers, double-click to even them out), pane and tab navigation
- Search in scrollback (case, whole word, regex)
- Clickable links, Cmd/Ctrl+Click to open file paths and `ssh://` links (asks first), inline images, GPU rendering
- Ships with FiraCode Nerd Font Mono, with ligatures (`disableLigatures` turns them off)
- Profiles: a shell or server with its own command, folder, colors and icon, opened from the new tab menu. On Windows, Vanitty finds PowerShell, Git Bash and your WSL systems itself
- Main menu (☰, Linux and Windows) with the things you do most and a search over every command; the same commands are in the menu bar on macOS
- New tabs and splits open in the current directory (`preserveCWD`, macOS and Linux)
- Zoom, full screen, always on top, copy on select, quick edit, bell sound
- Programs like tmux, vim and remote shells can copy to your clipboard (OSC 52)
- Drag files onto a terminal to paste their paths
- Reopen Last Session brings back your windows, tabs, splits, folders and terminal text (<kbd>⌘⇧T</kbd>, <kbd>Ctrl+Shift+Alt+T</kbd> on Linux and Windows). Press it again for the session before; the last five are kept. In bash, each pane also gets back the commands that ran in it, so the up arrow brings them back first (`restorePaneHistory` turns this off). Set `restoreSession` to reopen them on every launch. Window size is remembered too.
- Saved layouts: Save Layout names this window's tabs, splits and folders, and Open Layout (<kbd>⌘⇧L</kbd>, <kbd>Ctrl+Shift+L</kbd> on Linux and Windows) opens one again with fresh shells. They live in `layouts.json` next to your settings.
- Rounded, frameless window on Linux and Windows; native rounded window on macOS
- Settings tab for every option, with a theme gallery, a live preview and a keybinding editor
- See-through windows: lower the background opacity and the tabs, title bar and settings fade too
- 29 built-in themes that color the whole window, including versions of popular Hyper ones, and your own as JSON

## Install

**macOS and Linux**

```sh
curl -fsSL https://vanitty.dev/install.sh | sh
```

**Windows** (PowerShell)

```powershell
irm https://vanitty.dev/install.ps1 | iex
```

The script downloads the latest release, checks its SHA-256 and installs it: `Vanitty.app` in `/Applications` on macOS, the AppImage in `~/.local/share/vanitty` with a menu entry and a `vanitty` command on Linux (no root needed), and the per-user installer on Windows. Run the macOS/Linux script with `sh -s -- --uninstall` to remove Vanitty; on Windows use Settings > Apps.

Vanitty then updates itself in the background and shows a "Restart to update" notice when a new version is ready. Turn that off in Settings.

### Manual download

Every [release](https://github.com/stasadance/vanitty/releases/latest) has:

| Platform                        | Files                           |
| ------------------------------- | ------------------------------- |
| Windows                         | `.exe` (per-user setup), `.msi` |
| macOS (Apple Silicon and Intel) | `.dmg`                          |
| Debian, Ubuntu                  | `.deb`                          |
| Fedora, openSUSE                | `.rpm`                          |
| Any Linux                       | `.AppImage`                     |

The macOS build isn't notarized yet, so macOS blocks a downloaded `.dmg` on first launch (the install script avoids this). After moving Vanitty to Applications, either open it once, then click **Open Anyway** in System Settings > Privacy & Security, or run:

```sh
xattr -dr com.apple.quarantine /Applications/Vanitty.app
```

### Arch Linux

Build the package from the repo:

```sh
cd packaging/arch
makepkg -si
```

### From source

```sh
git clone https://github.com/stasadance/vanitty
cd vanitty
cargo build --release
```

The program is `target/release/vanitty`. See [CONTRIBUTING.md](CONTRIBUTING.md#setting-up) for what the build needs. Builds from source don't update themselves.

## Command line

```sh
vanitty               # new tab in the current folder
vanitty ~/code        # new tab in ~/code
vanitty -w .          # new window instead of a tab
vanitty -- htop       # run htop in a new tab
```

It opens the tab in the Vanitty window you used last, or starts Vanitty. Linux installs put `vanitty` on your PATH, and so does the Windows setup `.exe` (not the `.msi`). On macOS, choose **Vanitty > Install vanitty Command…**.

## Settings

Open them with <kbd>Ctrl+,</kbd> (<kbd>⌘,</kbd> on macOS). Changes apply right away.

<p align="center"><img alt="The settings tab, with a gallery of themes" src="website/src/assets/shots/settings.png" width="820"></p>

They're saved in `~/.config/vanitty` (`%APPDATA%\Vanitty` on Windows, or `$XDG_CONFIG_HOME/vanitty`):

- `settings.json` has the same option names as Hyper's `config`. [Every option](https://vanitty.dev/docs/settings/) is on the website.
- `keybindings.json` works like VS Code's: `{ "key": "ctrl+shift+t", "command": "tab:new" }`, and `"-tab:new"` removes a default. Command names are Hyper's.
- `themes/` has your own themes, as JSON files of colors and fonts. See [Themes](https://vanitty.dev/docs/themes/) for the format.

If you edit the files yourself, restart Vanitty to load them. Changing settings in the app rewrites them, so comments aren't kept.

On first run, Vanitty imports your Hyper config (`hyper.json` or `.hyper.js`) if it finds one. You can import it again from the settings.

### Not supported

- Plugins, Hyper's or the JavaScript ones of earlier Vanitty versions
- Hyper themes from npm, and the `css` and `termCSS` options. Popular Hyper themes are built in instead.
- The `hyper` command and the Windows Explorer context menu entry

## Develop

See [CONTRIBUTING.md](CONTRIBUTING.md#setting-up). In short, `just dev` runs the app and `just` lists the other recipes.

## Releases

Versions are `YY.MM.PATCH`, where PATCH is the number of commits on `main` since the month started. To release, run the Release workflow from the Actions tab (or `just release`). It works out the version, tags it and builds Windows (`.msi`, `.exe`) Linux (`.deb`, `.rpm`, `.AppImage`) and macOS (`.dmg`) installers, attached to a GitHub release with notes generated from the merged PRs. It fails if that version is already released, i.e. nothing landed on `main` since the last release.

## Stack

[GPUI](https://gpui.rs) and [gpui-kit](https://github.com/longbridge/gpui-kit) for the interface, [`alacritty_terminal`](https://crates.io/crates/alacritty_terminal) for the terminal.

FiraCode Nerd Font Mono is © The Fira Code Project Authors and Nerd Fonts, under the SIL Open Font License 1.1 (`crates/app/assets/fonts/LICENSE-FiraCode-NerdFont.txt`).

## Support

Vanitty is free and open source. If it's part of your day, [sponsoring on GitHub](https://github.com/sponsors/stasadance) helps fund fixes, new features and releases.

## Credits

Vanitty started as a port of [Hyper](https://github.com/vercel/hyper).
