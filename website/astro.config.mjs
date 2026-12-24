// @ts-check
import { defineConfig } from "astro/config";
import starlight from "@astrojs/starlight";

// Served from GitHub Pages at https://vanitty.dev
export default defineConfig({
    site: "https://vanitty.dev",
    // Plugins went away with the web view.
    redirects: { "/docs/plugins": "/docs/" },
    integrations: [
        starlight({
            title: "Vanitty",
            description:
                "Free, open-source terminal emulator for Windows, macOS and Linux. Fast and native, built with Rust and GPUI.",
            logo: {
                dark: "./src/assets/logo-dark.svg",
                light: "./src/assets/logo-light.svg",
                replacesTitle: true,
            },
            favicon: "/favicon.svg",
            head: [
                {
                    tag: "meta",
                    attrs: { property: "og:image", content: "https://vanitty.dev/og.png" },
                },
                { tag: "meta", attrs: { property: "og:image:width", content: "1200" } },
                { tag: "meta", attrs: { property: "og:image:height", content: "630" } },
            ],
            social: [
                { icon: "github", label: "GitHub", href: "https://github.com/stasadance/vanitty" },
                { icon: "heart", label: "Sponsor", href: "https://github.com/sponsors/stasadance" },
            ],
            customCss: ["./src/styles/theme.css"],
            sidebar: [
                {
                    label: "Getting started",
                    items: ["docs", "docs/install", "docs/basics", "docs/command-line"],
                },
                {
                    label: "Configuration",
                    items: ["docs/settings", "docs/themes", "docs/profiles", "docs/keybindings"],
                },
                { label: "Contributing", items: ["docs/develop"] },
                {
                    label: "Blog",
                    items: [
                        "blog/cross-platform-terminal",
                        "blog/restore-terminal-tabs",
                        "blog/lightweight-terminal",
                        "blog/hyper-terminal-alternative",
                        "blog/is-hyper-terminal-still-maintained",
                        "blog/migrate-from-hyper",
                        "blog/hyper-vs-vanitty",
                    ],
                },
            ],
        }),
    ],
});
