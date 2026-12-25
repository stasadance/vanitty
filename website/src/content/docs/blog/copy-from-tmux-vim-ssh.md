---
title: Copy from tmux, Vim and SSH to your own clipboard
description: "Copy text from a remote server to your local clipboard with OSC 52. Settings for tmux, Neovim and Vim, a one-line test, and what to check when it fails."
head:
    - tag: title
      content: "Copy from tmux and Vim over SSH to your clipboard (OSC 52)"
---

When you yank a line in Vim on a server, it ends up in a register on that server. To get it onto your own clipboard, the program has to print an escape sequence called OSC 52, which tells your terminal to copy some text. It's ordinary output, so it goes through SSH without any forwarding.

First check that your terminal supports it. Run this outside tmux, then paste somewhere:

```sh
printf '\033]52;c;%s\a' "$(printf hello | base64)"
```

You should get `hello`. Vanitty, Ghostty, kitty, WezTerm, Alacritty and iTerm2 can all do this. In some of them you have to allow it first.

## tmux

In `~/.tmux.conf`, on the machine where tmux runs:

```sh
set -s set-clipboard on
```

Reload it with `tmux source-file ~/.tmux.conf`.

The default value is `external`, which lets tmux's own copy mode reach your clipboard but [ignores programs running inside tmux](https://github.com/tmux/tmux/wiki/Clipboard). This is usually why copying from Vim works until you start tmux.

Some programs try to get around tmux by wrapping the sequence. They need this too, on tmux 3.3 or later:

```sh
set -g allow-passthrough on
```

## Neovim

Version 0.10 added OSC 52. Neovim turns it on by itself when it detects support and finds no other clipboard tool, but [tmux can get in the way of that](https://neovim.io/doc/user/provider/). To force it, in `init.lua`:

```lua
vim.g.clipboard = "osc52"
```

`"+y` now copies to your computer. Use your terminal's paste shortcut to go the other way. `"+p` asks the terminal for your clipboard, and many refuse.

## Vim

Newer versions include an `osc52` package. In `~/.vimrc`:

```vim
packadd osc52
set clipmethod+=osc52
```

If `packadd` says it can't find it, your Vim is too old. If it loads but nothing gets copied, put `let g:osc52_force_avail = 1` above those lines, because some terminals support OSC 52 without saying so.

## If it doesn't work

Run the `printf` test again inside tmux. If it only fails there, look at `tmux show -s set-clipboard`, which should print `on`. With tmux on your computer and another one on the server, both need the setting.

## Security

Any program on any server you're connected to can now overwrite your clipboard, so look at what you're pasting before it goes into a shell.

OSC 52 can also be used to read the clipboard, which would let a server see the password you just copied. Vanitty ignores those requests.
