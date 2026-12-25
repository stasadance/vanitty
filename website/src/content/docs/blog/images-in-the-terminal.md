---
title: Show images in the terminal
description: "View pictures and plots right in your terminal, also over SSH. What Sixel, iTerm2 and kitty images are, which tools to use and what to check in tmux."
head:
    - tag: title
      content: "Show images in the terminal: Sixel, iTerm2 and kitty explained"
---

Install [chafa](https://hpjansson.org/chafa/) from your package manager and run:

```sh
chafa photo.jpg
```

It asks the terminal which image formats it supports and falls back to colored blocks if there are none. If you get blocks in a terminal that should do better, name the format yourself:

```sh
chafa --format sixels photo.jpg
chafa --format iterm photo.jpg
```

`--size 60x30` limits it to 60 columns and 30 rows.

## Which terminal supports what

There are three formats in use, and the program and the terminal need to have one in common.

| Terminal         | Sixel | iTerm2 | kitty |
| ---------------- | :---: | :----: | :---: |
| Vanitty          |  Yes  |  Yes   |  No   |
| iTerm2           |  Yes  |  Yes   |  Yes  |
| WezTerm          |  Yes  |  Yes   |  Yes  |
| Windows Terminal |  Yes  |   No   |  No   |
| kitty            |  No   |   No   |  Yes  |
| Ghostty          |  No   |   No   |  Yes  |
| Alacritty        |  No   |   No   |  No   |

Sixel is from the 1980s, when DEC used it for printers and terminals. It sends the image as strips six pixels high. iTerm2's format sends the image file itself, encoded as text. kitty's is the most capable, with animation and layering.

## Without installing anything

The iTerm2 format is simple enough for a shell function, which is useful on a server:

```sh
show() { printf '\033]1337;File=inline=1:%s\a\n' "$(base64 < "$1" | tr -d '\n')"; }
show plot.png
```

For a fixed width, change `inline=1` to `width=40;inline=1` (40 columns) or `width=50%;inline=1`. The other options are in [iTerm2's documentation](https://iterm2.com/documentation-images.html).

## Limits in Vanitty

Images over 4096 × 4096 pixels, about 16.8 million, aren't drawn. Each pane holds 128 MB of decoded images and then drops the oldest. The iTerm2 format takes PNG, JPEG, GIF and WebP, and only the first frame of a GIF is shown.

**Inline images** on the Terminal page of the settings turns all of it off.

## Nothing shows up

On Windows, terminal output passes through a system component called ConPTY, and the version built into Windows has been known to [drop Sixel](https://github.com/wezterm/wezterm/issues/1236). Windows Terminal ships a newer copy. Vanitty uses the built-in one, so images may never reach it. We haven't tested this yet.

In tmux, try the same command outside tmux first. tmux doesn't forward images by default.

Some tools only speak kitty's format. Check whether yours has an option like chafa's `--format`.
