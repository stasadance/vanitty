#!/usr/bin/env node
// Stamps a version into every file that carries one. The Release workflow runs
// this before building, so the version committed in the repo is a placeholder.
// Usage: node scripts/set-version.mjs 26.12.4

import { readFileSync, writeFileSync } from "node:fs";

const version = process.argv[2];
if (!/^\d+\.\d+\.\d+$/.test(version ?? "")) {
    console.error("Usage: node scripts/set-version.mjs <YY.MM.PATCH>");
    process.exit(1);
}

const read = (p) => readFileSync(p, "utf8");

const manifest = JSON.parse(read("package.json"));
manifest.version = version;
writeFileSync("package.json", JSON.stringify(manifest, null, 4) + "\n");

const config = JSON.parse(read("src-tauri/tauri.conf.json"));
config.version = version;
writeFileSync("src-tauri/tauri.conf.json", JSON.stringify(config, null, 4) + "\n");

writeFileSync(
    "src-tauri/Cargo.toml",
    read("src-tauri/Cargo.toml").replace(/^version = ".*"$/m, () => `version = "${version}"`),
);
writeFileSync(
    "src-tauri/Cargo.lock",
    read("src-tauri/Cargo.lock").replace(
        /(name = "vanitty"\nversion = )".*"/,
        (_, prefix) => `${prefix}"${version}"`,
    ),
);
