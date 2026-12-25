---
title: Copy from tmux, Vim and SSH to your own clipboard
description: "Copy text from a remote server to your local clipboard with OSC 52. Settings for tmux, Neovim and Vim, a one-line test, and what to check when it fails."
head:
    - tag: title
      content: "Copy from tmux and Vim over SSH to your clipboard (OSC 52)"
---

You're on a server over SSH, you copy a line in Vim, and pasting on your own computer gives you something else. Vim did copy it, but on the server.

The fix is called **OSC 52**. It's a short code that a program prints, and it asks your terminal to put some text on your clipboard. Since it's only output, it travels through SSH like everything else. There's nothing to install or forward.

## Check your terminal first

Run this, on your computer or on the server, outside of tmux:

```sh
printf '\033]52;c;%s\a' "$(printf hello | base64)"
```

Now paste somewhere. If you get `hello`, your terminal supports it.

[Vanitty](/) does, with nothing to turn on. So do Ghostty, kitty, WezTerm, Alacritty and iTerm2, though some ask first or have a setting for it.

## tmux

tmux sits between your programs and your terminal, so it has a say too. Add this to `~/.tmux.conf` on the machine where tmux runs:

```sh
set -s set-clipboard on
```

Then load it:

```sh
tmux source-file ~/.tmux.conf
```

The default is `external`. With that, copying in tmux itself reaches your clipboard, but [programs inside tmux can't](https://github.com/tmux/tmux/wiki/Clipboard). That's why Vim works outside tmux and not in it.

Some programs wrap the code to get it past tmux instead. For those, tmux 3.3 and later also need:

```sh
set -g allow-passthrough on
```

## Neovim

Neovim 0.10 and later can do this without a plugin. It often turns it on by itself, but [not inside tmux, or when it finds another clipboard tool](https://neovim.io/doc/user/provider/). To always use it, add this to `init.lua` on the server:

```lua
vim.g.clipboard = "osc52"
```

Then `"+y` copies the selection to your computer.

To paste, use your terminal's own shortcut instead of `"+p`. Many terminals don't let programs read your clipboard, as you'll see below.

## Vim

Recent versions of Vim come with a package for it. In `~/.vimrc`:

```vim
packadd osc52
set clipmethod+=osc52
```

If `packadd` can't find it, your Vim is too old for this. If Vim doesn't notice that your terminal supports it, add `let g:osc52_force_avail = 1` above those lines.

## Still not working?

- **Test again inside tmux.** If the test works outside and not inside, it's the tmux setting.
- **Check the setting in use.** `tmux show -s set-clipboard` should say `on`.
- **Look for tmux in tmux.** If you run it on your computer and on the server, both need the setting.

## Is it safe?

There are two sides to it, and they're not the same.

**Writing** lets any program you run, on any server you're on, replace what's on your clipboard. So look before you paste a command into a shell.

**Reading** would let a server ask what's on your clipboard, which may be a password. Vanitty never answers that. Programs can put text on your clipboard, but can't see what's there.
