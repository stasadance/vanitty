use std::path::Path;
use std::process::ExitCode;

use anyhow::{Result, bail};
use xtask::{conpty, manifest, package, settings_docs, sign, version};

const USAGE: &str = "\
Usage: cargo xtask <task>

  package [<profile>]           Build this system's installers into target/packages, from a
                                Cargo profile other than release if given
  conpty <folder>               Put the console host that Vanitty ships on Windows into a folder
  settings-docs [--check]       Write the settings table of the website, or check it's current
  set-version <version>         Stamp a version into the workspace
  sign <folder> <version>       Sign the installers in a folder for the updater
  manifest <folder> <version> <base-url> <date>
                                Write the updater's latest.json for signed installers
";

fn run(args: &[&str]) -> Result<()> {
    match *args {
        ["package"] => package::run("release"),
        ["package", profile] => package::run(profile),
        ["conpty", folder] => conpty::install(Path::new(folder)),
        ["settings-docs"] => settings_docs::write(),
        ["settings-docs", "--check"] => settings_docs::check(),
        ["set-version", version] => version::set(version),
        ["sign", folder, version] => {
            sign::sign_folder(Path::new(folder), version, &sign::key_from_env()?)
        }
        ["manifest", folder, version, base_url, date] => {
            manifest::write(Path::new(folder), version, base_url, date)
        }
        _ => bail!("{USAGE}"),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::FAILURE
        }
    }
}
