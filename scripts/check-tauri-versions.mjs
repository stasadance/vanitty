#!/usr/bin/env node
// `tauri build` refuses to run when the tauri crate and @tauri-apps/api are on
// different major.minor versions. CI doesn't run `tauri build`, so check here
// that dependency bumps keep them in step instead of finding out at release time.

import { readFileSync } from "node:fs";

const minor = (version) => version.split(".").slice(0, 2).join(".");

const npm = JSON.parse(readFileSync("node_modules/@tauri-apps/api/package.json", "utf8")).version;
const crate = readFileSync("src-tauri/Cargo.lock", "utf8").match(
    /name = "tauri"\nversion = "(.+)"/,
)[1];

if (minor(npm) !== minor(crate)) {
    console.error(
        `tauri crate ${crate} and @tauri-apps/api ${npm} must share a major.minor version. ` +
            "Bump the older one (cargo update in src-tauri, or pnpm up @tauri-apps/api).",
    );
    process.exit(1);
}
console.log(`tauri ${crate} matches @tauri-apps/api ${npm}`);
