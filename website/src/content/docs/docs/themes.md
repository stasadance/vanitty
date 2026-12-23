---
title: Themes
description: "Terminal themes for Vanitty: pick a built-in theme or write your own in JSON."
---

Pick a theme from the gallery on the Appearance page of the settings, or choose **Themes** in the menu (**Change Theme…** on macOS). It applies right away, to the whole window: tabs, title bar, menus and settings too.

![Vanitty with the Tokyo Night theme](../../../assets/shots/theme-tokyo-night.png)

There are 29 built in. **Import…** adds a theme file, and **Folder** opens the folder they're kept in.

## A see-through window

Lower **Opacity** under **Background** on the Appearance page. The whole window lets your desktop through, settings included. On Linux this needs a desktop that supports see-through windows, which most do.

![The settings tab with a see-through background over a colorful wallpaper](../../../assets/shots/glass.png)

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

For one-off tweaks, set colors in the settings. In `settings.json` they look like this:

```jsonc
"backgroundColor": "rgba(9, 8, 11, 0.9)",
"colors": { "magenta": "#f81ce5" }
```

The `css` and `termCSS` options no longer do anything, since Vanitty isn't a web page anymore.
