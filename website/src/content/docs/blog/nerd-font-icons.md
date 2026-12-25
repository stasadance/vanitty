---
title: Fix missing icons and boxes in your terminal
description: "Seeing empty boxes or question marks instead of icons in your prompt? What Nerd Fonts are, which version to install and how to check that it works."
head:
    - tag: title
      content: "Terminal icons show as boxes? How to fix Nerd Font glyphs"
---

Prompts like Starship and Powerlevel10k, and most Neovim setups, use icons that regular fonts don't include. Your terminal shows a box or a question mark where the font has nothing.

Run this in bash or zsh to see which ones you're missing (macOS's own bash is too old for it):

```bash
printf '\ue0b0 \uf09b \uf07c \U000f0a0a\n'
```

That should print a solid triangle, the GitHub logo, an open folder and the PowerShell logo.

If all four are boxes, download a [Nerd Font](https://www.nerdfonts.com) and select it in your terminal's settings. These are ordinary programming fonts with the icons added. For a server you connect to over SSH, the font goes on your own computer.

## Mono, Propo or neither

Each font comes in three versions. In "Nerd Font Mono" the icons are one letter wide. In plain "Nerd Font" they're about one and a half, which looks better if your terminal leaves room for them. "Nerd Font Propo" is for menus and slides, not terminals.

If icons are cut off or run into the next letter, use Mono.

## Only the last one is a box

Then your font is from before Nerd Fonts 3.0, which moved the Material Design icons to new code points. Download the font again.

It also happens the other way around, with a new font and an old config that uses the old code points. [nerdfix](https://github.com/loichyan/nerdfix) can find those in your config and suggest replacements.

## Gaps between lines or arrows

If box borders have gaps, or the arrows in your prompt are shorter than the line, try setting the line height back to 1. The font's characters are drawn for that height.

Vanitty draws box lines and Powerline arrows itself, so they connect at any line height.

## Fonts in Vanitty

FiraCode Nerd Font Mono is built in, so the test above works on a fresh install. If you choose another font, Vanitty still uses the built-in one for any character yours doesn't have. That means you can use a font without icons and leave it unpatched.

Ligatures, such as `=>` drawn as an arrow, are on by default. **Font ligatures** on the Text page of the settings turns them off.
