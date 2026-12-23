---
title: Keybindings
description: "Change Vanitty terminal keyboard shortcuts in the settings or with a VS Code style keybindings.json."
---

The Keybindings page of the settings lists every command, with its shortcuts to change.

Don't remember a shortcut? On Linux and Windows, open the menu (☰) and type a few letters of what you want to do. On macOS, look in the menu bar.

Your changes are saved in `keybindings.json`, next to `settings.json`, which works like VS Code's. Each entry binds a key to a command. Prefix the command with `-` to remove a default.

```jsonc
[
    { "key": "ctrl+shift+t", "command": "tab:new" },
    { "key": "ctrl+t", "command": "-tab:new" },
]
```

Command names are Hyper's. Restart Vanitty after editing the file yourself.

## Common defaults

| Command                                      | Linux and Windows                                         | macOS                                         |
| -------------------------------------------- | --------------------------------------------------------- | --------------------------------------------- |
| New tab (`tab:new`)                          | <kbd>Ctrl+Shift+T</kbd>                                   | <kbd>⌘T</kbd>                                 |
| Split right (`pane:splitRight`)              | <kbd>Ctrl+Shift+D</kbd>                                   | <kbd>⌘D</kbd>                                 |
| Split down (`pane:splitDown`)                | <kbd>Ctrl+Shift+E</kbd>                                   | <kbd>⌘⇧D</kbd>                                |
| Close pane (`pane:close`)                    | <kbd>Ctrl+Shift+W</kbd>                                   | <kbd>⌘W</kbd>                                 |
| Next tab (`tab:next`)                        | <kbd>Ctrl+Tab</kbd>                                       | <kbd>⌘⇧]</kbd>                                |
| Previous tab (`tab:prev`)                    | <kbd>Ctrl+Shift+Tab</kbd>                                 | <kbd>⌘⇧[</kbd>                                |
| Search (`editor:search`)                     | <kbd>Ctrl+Shift+F</kbd>                                   | <kbd>⌘F</kbd>                                 |
| Copy (`editor:copy`)                         | <kbd>Ctrl+Shift+C</kbd>                                   | <kbd>⌘C</kbd>                                 |
| Paste (`editor:paste`)                       | <kbd>Ctrl+Shift+V</kbd>                                   | <kbd>⌘V</kbd>                                 |
| Clear (`editor:clearBuffer`)                 | <kbd>Ctrl+Shift+K</kbd>                                   | <kbd>⌘K</kbd>                                 |
| New window (`window:new`)                    | <kbd>Ctrl+Shift+N</kbd>                                   | <kbd>⌘N</kbd>                                 |
| Reopen last session (`window:reopenSession`) | <kbd>Ctrl+Shift+Alt+T</kbd>                               | <kbd>⌘⇧T</kbd>                                |
| Open layout (`window:openLayout`)            | <kbd>Ctrl+Shift+L</kbd>                                   | <kbd>⌘⇧L</kbd>                                |
| Settings (`window:preferences`)              | <kbd>Ctrl+,</kbd>                                         | <kbd>⌘,</kbd>                                 |
| Zoom in / out / reset                        | <kbd>Ctrl+=</kbd> / <kbd>Ctrl+-</kbd> / <kbd>Ctrl+0</kbd> | <kbd>⌘=</kbd> / <kbd>⌘-</kbd> / <kbd>⌘0</kbd> |
| Full screen (`window:toggleFullScreen`)      | <kbd>F11</kbd>                                            | <kbd>⌘⌃F</kbd>                                |
