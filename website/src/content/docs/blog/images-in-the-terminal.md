---
title: Show images in the terminal
description: "View pictures and plots right in your terminal, also over SSH. What Sixel, iTerm2 and kitty images are, which tools to use and what to check in tmux."
head:
    - tag: title
      content: "Show images in the terminal: Sixel, iTerm2 and kitty explained"
---

A terminal can show real pictures, not only blocky ones made of characters. That's handy for a quick look at a plot or a screenshot, above all on a server where you can't open a window.

## Try it

[chafa](https://hpjansson.org/chafa/) is a good first tool. Most package managers have it.

```sh
chafa photo.jpg
```

It asks your terminal what it can do and picks the best way. If you get colored blocks instead of a picture, tell it which format to use:

```sh
chafa --format sixels photo.jpg
chafa --format iterm photo.jpg
```

Add `--size 60x30` to make it fit in 60 columns and 30 rows.

## Three ways to send a picture

There's no single standard, so programs and terminals have to agree on one of these:

- **Sixel** comes from DEC's printers and terminals of the 1980s, and many terminals support it. A picture is sent in strips six pixels high.
- **iTerm2's inline images** send the whole file, such as a PNG or JPEG, as text. It's [simple to write yourself](https://iterm2.com/documentation-images.html).
- **kitty's graphics protocol** is the newest and can do the most, such as animation and placing text over pictures.

| Terminal         | Sixel | iTerm2 | kitty |
| ---------------- | :---: | :----: | :---: |
| Vanitty          |  Yes  |  Yes   |  No   |
| iTerm2           |  Yes  |  Yes   |  Yes  |
| WezTerm          |  Yes  |  Yes   |  Yes  |
| Windows Terminal |  Yes  |   No   |  No   |
| kitty            |  No   |   No   |  Yes  |
| Ghostty          |  No   |   No   |  Yes  |
| Alacritty        |  No   |   No   |  No   |

## Without any tools

The iTerm2 way needs only a shell, which helps on a server where you can't install anything:

```sh
show() { printf '\033]1337;File=inline=1:%s\a\n' "$(base64 < "$1" | tr -d '\n')"; }
show plot.png
```

To set the size, put `width=40;` before `inline=1`. That's 40 columns. `width=50%` works too.

## In Vanitty

On macOS and Linux, pictures work with nothing to set up, also over SSH, and scroll away with the text around them. To turn them off, switch off **Inline images** on the Terminal page of the [settings](/docs/settings/).

There are some limits, so that a stray file can't fill up your memory:

- A picture can have up to about 16.8 million pixels, which is 4096 × 4096. Larger ones aren't shown.
- Each pane keeps up to 128 MB of pictures. After that, the oldest go first.
- iTerm2 pictures can be PNG, JPEG, GIF or WebP. A GIF doesn't move.

## If nothing shows up

- **You're on Windows.** Terminals there get their text through a part of Windows that has [dropped Sixel pictures](https://github.com/wezterm/wezterm/issues/1236). Windows Terminal ships its own newer copy of that part. Vanitty uses the one in Windows, so pictures may not arrive.
- **You're in tmux.** It doesn't pass pictures on by itself. Try it outside tmux first, to know where the problem is.
- **The tool only knows kitty's way.** Look for an option like chafa's `--format`.
- **You printed it with `cat`.** That prints the file's bytes. Use one of the commands above.
