//! Starting the shell, and what happens when it ends.

use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui::Context;
use vanitty_config::TermConfig;
use vanitty_host::about;
use vanitty_host::shell::{ShellCommand, ShellOptions, shell_command};
use vanitty_term::{Snapshot, SpawnOptions};

use super::{SpawnRequest, TerminalEvent, TerminalView};
use crate::store::Store;

/// What a shell exits with when the program isn't found.
const NOT_FOUND: i32 = 127;

/// The program in the terminal.
#[derive(Debug, Default)]
pub struct Run {
    /// `None` until the terminal is first drawn.
    started: Option<Instant>,
}

impl Run {
    pub fn is_waiting(&self) -> bool {
        self.started.is_none()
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
) -> ShellCommand {
    let mut words = request.command.iter().cloned();
    let (shell, args, pane) = if let Some(program) = words.next() {
        (Some(program), Some(words.collect()), None)
    } else {
        let shell = Some(config.shell.clone()).filter(|s| !s.is_empty());
        let args = shell.is_some().then(|| config.shell_args.clone());
        let pane = request.pane_id.clone().filter(|_| keep_history);
        (shell, args, pane)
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
        if self.request.is_about {
            self.run.started = Some(Instant::now());
            let width = usize::from(self.session.size().cols);
            let text = about::tab_text(width, self.config.image_support);
            self.session.print(text.as_bytes());
            self.program_ended(Some(0), cx);
            return;
        }
        if let Some(saved) = self.saved_screen() {
            self.session.restore(&saved, now_ms());
        }
        let store = Store::global(cx);
        let command = command(
            &self.request,
            &self.config,
            store.dir.path(),
            store.settings.restore_pane_history,
        );
        self.run.started = Some(Instant::now());
        let started = self.session.start(SpawnOptions {
            program: command.program,
            args: command.args,
            cwd: command.cwd,
            env: command.env,
        });
        if let Err(error) = started {
            let text = format!("Couldn't start the shell: {error:#}\r\n");
            self.session.feed(text.as_bytes());
            self.program_ended(Some(NOT_FOUND), cx);
        }
    }

    /// What `restore` asks to show.
    pub(super) fn saved_screen(&self) -> Option<Snapshot> {
        let pane = self.request.restore.as_ref()?;
        Some(Snapshot {
            screen: pane.screen.clone()?,
            dividers: pane.dividers.clone().unwrap_or_default(),
        })
    }

    /// Whether to close, hold or replace the terminal is up to its window.
    pub(super) fn program_ended(&mut self, code: Option<i32>, cx: &mut Context<Self>) {
        // Nothing reads what's typed anymore, so the cursor goes.
        self.session.feed(b"\x1b[?25l");
        self.session.stop();
        cx.emit(TerminalEvent::Exited {
            code,
            elapsed: self.run.started.map_or(Duration::ZERO, |at| at.elapsed()),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(request: &SpawnRequest, config: &TermConfig) -> ShellCommand {
        command(request, config, Path::new("/nonexistent"), false)
    }

    #[test]
    fn commands_and_shells() {
        let mut config = TermConfig {
            shell: "/bin/zsh".into(),
            shell_args: vec!["-i".into()],
            ..TermConfig::default()
        };
        let mut request = SpawnRequest::default();
        let shell = run(&request, &config);
        assert_eq!(
            (shell.program.as_str(), shell.args),
            ("/bin/zsh", vec!["-i".to_owned()])
        );
        // Without a shell its arguments aren't used either.
        config.shell.clear();
        let default = run(&request, &config);
        assert_eq!(default.program, vanitty_host::shell::default_shell());
        assert_eq!(default.args, vanitty_host::shell::default_args());
        request.command = vec!["ssh".into(), "--".into(), "host".into()];
        let ssh = run(&request, &config);
        assert_eq!((ssh.program.as_str(), ssh.args.len()), ("ssh", 2));
    }
}
