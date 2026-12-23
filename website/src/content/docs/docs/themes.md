---
title: Themes
description: "Terminal themes for Vanitty: pick a built-in theme or write your own in JSON."
---

Open the settings window to pick a theme from the gallery, or choose **Change Theme…** in the menu. A theme applies right away.

## Your own themes

A Vanitty theme is a JSON file in the `themes/` folder of your config directory. Its file name, without `.json`, is what goes in `colorTheme`:

```jsonc
// themes/midnight.json
{
    "name": "Midnight",
    "type": "dark",
    "backgroundColor": "#0b0e14",
    "foregroundColor": "#c7c7c7",
    "cursorColor": "#f81ce5",
    "selectionColor": "rgba(248, 28, 229, 0.3)",
    "borderColor": "#1c2028",
    "colors": { "red": "#ff5f56", "green": "#27c93f" },
}
```

```jsonc
"colorTheme": "midnight"
```

`type` (`"light"` or `"dark"`) tags it in the picker; without it, Vanitty works it out from `backgroundColor`. A theme can set colors, fonts, `padding` and the cursor shape. Anything else in the file is ignored.

## Hyper themes

Vanitty doesn't run Hyper's theme packages. Instead it has its own versions of popular ones built in, such as Snazzy, Dracula, Nord, One Dark, Solarized and Tokyo Night. If your Hyper config or an earlier Vanitty used one of them, its name still works:

```jsonc
"themes": ["hyper-snazzy"]
```

Vanitty ignores a theme it doesn't know. To bring one over, copy its colors into a theme file.

## Tweaks

For one-off tweaks, set colors in the settings window. In `settings.json` they look like this:

```jsonc
"backgroundColor": "rgba(9, 8, 11, 0.9)",
"colors": { "magenta": "#f81ce5" }
```

The `css` and `termCSS` options no longer do anything, since Vanitty isn't a web page anymore.
