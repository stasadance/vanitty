---
title: Fix missing icons and boxes in your terminal
description: "Seeing empty boxes or question marks instead of icons in your prompt? What Nerd Fonts are, which version to install and how to check that it works."
head:
    - tag: title
      content: "Terminal icons show as boxes? How to fix Nerd Font glyphs"
---

You install Starship, Powerlevel10k or a Neovim setup, and instead of icons you get empty boxes or question marks.

The program is fine. Your font just doesn't have those characters.

## Check it

Run this:

```bash
printf '\ue0b0 \uf09b \uf07c \U000f0a0a\n'
```

You should see a triangle, the GitHub logo, an open folder and the PowerShell logo. Each box means that your font lacks that character. The command works in bash and zsh, but not in the old bash 3.2 that comes with macOS.

## What a Nerd Font is

[Nerd Fonts](https://www.nerdfonts.com) are normal programming fonts, such as Fira Code or JetBrains Mono, with thousands of icons added. The icons use character numbers that have no official meaning, so a normal font has nothing there.

To fix it, install one and pick it in your terminal's settings. If you connect to a server, only your own computer needs the font, because that's where the text is drawn.

## Which version to download

The names on the download page differ at the end:

| Name ends in    | Icons                                | Use it for                          |
| --------------- | ------------------------------------ | ----------------------------------- |
| Nerd Font Mono  | As wide as one letter                | Terminals, if the others look wrong |
| Nerd Font       | Larger, about one and a half letters | Terminals that have room for them   |
| Nerd Font Propo | Different widths                     | Menus, slides and other normal text |

If icons are cut off or overlap the next letter, switch to the **Mono** one.

## Only some icons are missing

If the first icons above work and the last doesn't, your font is probably from before version 3. Nerd Fonts 3.0 moved the Material Design icons to new numbers and removed the old ones. That goes both ways:

- **An old font with a new program:** download the font again.
- **A new font with an old config:** the config uses numbers that are gone. [nerdfix](https://github.com/loichyan/nerdfix) finds them and suggests new ones.

## Gaps in lines and Powerline arrows

Sometimes the characters are there, but boxes drawn with lines have gaps, or the arrows in your prompt are a bit too short. That's often the line height: the font draws them for one height, and your terminal uses another.

Some terminals draw these characters themselves to avoid it. [Vanitty](/) does, so they join up at any line height.

## Or use a terminal that has one built in

Vanitty comes with FiraCode Nerd Font Mono, so icons work the first time you open it, on Windows, macOS and Linux. It has ligatures too, which draw pairs like `=>` and `!=` as one sign. If you don't like those, turn off **Font ligatures** on the Text page of the [settings](/docs/settings/).

You can still pick your own font there. If it lacks a character, Vanitty takes it from the built-in one, so you can keep a font without icons and still see them.

See [Install](/docs/install/) to try it.
