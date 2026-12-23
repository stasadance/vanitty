//! Starting the shell, and what happens when it ends.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui::Context;
use vanitty_config::TermConfig;
use vanitty_host::shell::{ShellCommand, ShellOptions, process_cwd, shell_command};
use vanitty_term::{Snapshot, SpawnOptions};

use super::{SpawnRequest, TerminalEvent, TerminalView};
use crate::store::Store;

/// A shell gone sooner than this, with an error, is likely misconfigured.
const TOO_SOON: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Status {
    /// Not started yet.
    #[default]
    Waiting,
    Running,
    /// The program failed; its output stays up until a key is pressed.
    Held(Option<i32>),
    Exited,
}

/// The program in the terminal.
#[derive(Debug, Default)]
pub struct Run {
    status: Status,
    started: Option<Instant>,
    /// The configured shell failed, so this is the default one.
    is_fallback: bool,
}

impl Run {
    pub fn is_waiting(&self) -> bool {
        self.status == Status::Waiting
    }

    fn elapsed(&self) -> Duration {
        self.started.map_or(Duration::ZERO, |at| at.elapsed())
    }
}

fn now_ms() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// What to run for `request`. A set shell comes with its arguments; without
/// one the default shell gets the default ones.
fn command(
    request: &SpawnRequest,
    config: &TermConfig,
    config_dir: &Path,
    keep_history: bool,
    is_fallback: bool,
) -> ShellCommand {
    let mut words = request.command.iter().cloned();
    let (shell, args, pane) = match words.next() {
        Some(program) => (Some(program), Some(words.collect()), None),
        None => {
            let shell = Some(config.shell.clone()).filter(|s| !s.is_empty() && !is_fallback);
            let args = shell.is_some().then(|| config.shell_args.clone());
            (shell, args, request.pane_id.clone().filter(|_| keep_history))
        }
    };
    let cwd = request.cwd.as_ref().map_or_else(
        || config.working_directory.clone(),
        |cwd| cwd.to_string_lossy().into_owned(),
    );
    let options = ShellOptions {
        shell,
        args,
        cwd: Some(cwd),
        env: config.env.clone(),
        pane,
    };
    shell_command(config_dir, &options)
}

impl TerminalView {
    /// Shows the last run's screen, if any, and starts the program.
    pub(super) fn start(&mut self, cx: &mut Context<Self>) {
        if let Some(saved) = self.saved_screen() {
            self.session.restore(&saved, now_ms());
        }
        self.start_program(cx);
    }

    /// What `restore` asks to show.
    pub(super) fn saved_screen(&self) -> Option<Snapshot> {
        let pane = self.request.restore.as_ref()?;
        Some(Snapshot {
            screen: pane.screen.clone()?,
            dividers: pane.dividers.clone().unwrap_or_default(),
        })
    }

    fn start_program(&mut self, cx: &mut Context<Self>) {
        let store = Store::global(cx);
        let command = command(
            &self.request,
            &self.config,
            store.dir.path(),
            store.settings.restore_pane_history,
            self.run.is_fallback,
        );
        let options = SpawnOptions {
            program: command.program,
            args: command.args,
            cwd: command.cwd,
            env: command.env,
        };
        self.run.started = Some(Instant::now());
        self.run.status = Status::Running;
        if let Err(error) = self.session.start(options) {
            self.print(&format!("\nCouldn't start the shell: {error:#}\n"));
            self.run.status = Status::Held(None);
        }
    }

    /// Shows a message of ours in the terminal.
    fn print(&self, text: &str) {
        self.session.feed(text.replace('\n', "\r\n").as_bytes());
    }

    pub(super) fn program_ended(&mut self, code: Option<i32>, cx: &mut Context<Self>) {
        self.session.stop();
        let failed = code != Some(0);
        let elapsed = self.run.elapsed();
        if !self.request.command.is_empty() && failed {
            let how = code.map_or("Ended by a signal".to_owned(), |code| {
                format!("Exited with code {code}")
            });
            self.print(&format!("\n[{how}. Press any key to close.]\n"));
            self.run.status = Status::Held(code);
            return;
        }
        if let Some(code) = code.filter(|code| *code > 0)
            && self.request.command.is_empty()
            && elapsed < TOO_SOON
            && !self.config.shell.is_empty()
            && !self.run.is_fallback
        {
            self.print(&format!(
                "\nShell exited in {} ms with exit code {code}.\n\
                 Check your shell settings: {} {}\n\
                 Using the default shell instead.\n\n",
                elapsed.as_millis(),
                self.config.shell,
                self.config.shell_args.join(" "),
            ));
            self.run.is_fallback = true;
            self.start_program(cx);
            return;
        }
        self.finish(code, cx);
    }

    fn finish(&mut self, code: Option<i32>, cx: &mut Context<Self>) {
        self.run.status = Status::Exited;
        cx.emit(TerminalEvent::Exited {
            code,
            elapsed: self.run.elapsed(),
        });
    }

    /// Closes a held terminal; true when it was one.
    pub(super) fn close_if_held(&mut self, cx: &mut Context<Self>) -> bool {
        let Status::Held(code) = self.run.status else {
            return false;
        };
        self.finish(code, cx);
        true
    }

    /// The shell's folder now, else the one it started in.
    pub(super) fn current_dir(&self) -> Option<PathBuf> {
        let configured = || {
            let folder = &self.config.working_directory;
            (!folder.is_empty()).then(|| folder.into())
        };
        self.session
            .pid()
            .and_then(process_cwd)
            .or_else(|| self.request.cwd.clone())
            .or_else(configured)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(request: &SpawnRequest, config: &TermConfig, is_fallback: bool) -> ShellCommand {
        command(
            request,
            config,
            Path::new("/nonexistent"),
            false,
            is_fallback,
        )
    }

    #[test]
    fn commands_and_shells() {
        let mut config = TermConfig {
            shell: "/bin/zsh".into(),
            shell_args: vec!["-i".into()],
            ..TermConfig::default()
        };
        let mut request = SpawnRequest::default();
        let shell = run(&request, &config, false);
        assert_eq!((shell.program.as_str(), shell.args), ("/bin/zsh", vec!["-i".to_owned()]));
        // Neither the shell nor its arguments are used after it failed.
        let fallback = run(&request, &config, true);
        assert_eq!(fallback.program, vanitty_host::shell::default_shell());
        assert_eq!(fallback.args, vanitty_host::shell::default_args());
        config.shell.clear();
        assert_eq!(run(&request, &config, false), fallback);
        request.command = vec!["ssh".into(), "--".into(), "host".into()];
        let ssh = run(&request, &config, false);
        assert_eq!((ssh.program.as_str(), ssh.args.len()), ("ssh", 2));
    }
}
