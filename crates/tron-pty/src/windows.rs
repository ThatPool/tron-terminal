//! Windows pseudo terminal backend using ConPTY through portable-pty.

use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::time::Duration;

use portable_pty::{CommandBuilder, MasterPty, PtySize};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub struct WindowSize {
    pub cols: u16,
    pub rows: u16,
    pub cell_width: u16,
    pub cell_height: u16,
}

#[derive(Clone, Debug, Default)]
pub struct SpawnOptions {
    pub program: Option<String>,
    pub args: Vec<String>,
    pub cwd: Option<PathBuf>,
    pub term: String,
    pub env: Vec<(OsString, OsString)>,
    pub remove_env: Vec<OsString>,
}

#[derive(Debug, thiserror::Error)]
pub enum PtyError {
    #[error("failed to open pseudo terminal: {0}")]
    Open(#[source] io::Error),
    #[error("failed to spawn `{program}`: {source}")]
    Spawn {
        program: String,
        #[source]
        source: io::Error,
    },
}

pub struct Pty {
    master: Box<dyn MasterPty + Send>,
    child: Box<dyn portable_pty::Child + Send + Sync>,
}

impl Pty {
    pub fn spawn(options: &SpawnOptions, size: WindowSize) -> Result<Self, PtyError> {
        let program = options.program.clone().unwrap_or_else(default_shell);
        let system = portable_pty::native_pty_system();
        let pair = system
            .openpty(PtySize {
                rows: size.rows,
                cols: size.cols,
                pixel_width: size.cols.saturating_mul(size.cell_width),
                pixel_height: size.rows.saturating_mul(size.cell_height),
            })
            .map_err(|error| PtyError::Open(io::Error::other(error)))?;

        let mut command = CommandBuilder::new(&program);
        command.args(&options.args);
        if let Some(cwd) = &options.cwd {
            command.cwd(cwd);
        }
        for key in inherited_terminal_env() {
            command.env_remove(key);
        }
        command.env("TERM", if options.term.is_empty() { "xterm-256color" } else { &options.term });
        command.env("COLORTERM", "truecolor");
        command.env("TERM_PROGRAM", "tron");
        command.env("TERM_PROGRAM_VERSION", env!("CARGO_PKG_VERSION"));
        command.env("KITTY_WINDOW_ID", "1");
        for key in &options.remove_env {
            command.env_remove(key);
        }
        for (key, value) in &options.env {
            command.env(key, value);
        }
        let child = pair
            .slave
            .spawn_command(command)
            .map_err(|source| PtyError::Spawn { program: program.clone(), source: io::Error::other(source) })?;
        Ok(Self { master: pair.master, child })
    }

    pub fn reader(&self) -> io::Result<Box<dyn Read + Send>> {
        self.master.try_clone_reader().map_err(io::Error::other)
    }

    pub fn writer(&self) -> io::Result<Box<dyn Write + Send>> {
        self.master.take_writer().map_err(io::Error::other)
    }

    pub fn resize(&self, size: WindowSize) -> io::Result<()> {
        self.master
            .resize(PtySize {
                rows: size.rows,
                cols: size.cols,
                pixel_width: size.cols.saturating_mul(size.cell_width),
                pixel_height: size.rows.saturating_mul(size.cell_height),
            })
            .map_err(io::Error::other)
    }

    pub fn child_id(&self) -> u32 {
        self.child.process_id().unwrap_or_default()
    }

    pub fn cwd(&self) -> Option<PathBuf> {
        None
    }

    pub fn tty_path(&self) -> Option<PathBuf> {
        None
    }

    pub fn try_wait(&mut self) -> io::Result<Option<portable_pty::ExitStatus>> {
        self.child.try_wait()
    }

    pub fn password_prompt(&self) -> bool {
        false
    }
}

pub fn default_shell() -> String {
    let path = std::env::var_os("PATH").unwrap_or_default();
    for dir in std::env::split_paths(&path) {
        let pwsh = dir.join("pwsh.exe");
        if pwsh.is_file() {
            return pwsh.to_string_lossy().into_owned();
        }
    }
    "powershell.exe".into()
}

fn inherited_terminal_env() -> [&'static str; 34] {
    [
        "TMUX",
        "TMUX_PANE",
        "STY",
        "ZELLIJ",
        "ZELLIJ_SESSION_NAME",
        "ZELLIJ_PANE_ID",
        "ZELLIJ_VERSION",
        "KITTY_PID",
        "KITTY_PUBLIC_KEY",
        "KITTY_INSTALLATION_DIR",
        "KITTY_LISTEN_ON",
        "WEZTERM_EXECUTABLE",
        "WEZTERM_EXECUTABLE_DIR",
        "WEZTERM_PANE",
        "WEZTERM_UNIX_SOCKET",
        "WEZTERM_VERSION",
        "GHOSTTY_RESOURCES_DIR",
        "GHOSTTY_BIN_DIR",
        "GHOSTTY_SHELL_FEATURES",
        "ITERM_SESSION_ID",
        "ITERM_PROFILE",
        "TERM_SESSION_ID",
        "VTE_VERSION",
        "KONSOLE_VERSION",
        "KONSOLE_DBUS_SESSION",
        "KONSOLE_DBUS_SERVICE",
        "KONSOLE_DBUS_WINDOW",
        "ALACRITTY_SOCKET",
        "ALACRITTY_LOG",
        "ALACRITTY_WINDOW_ID",
        "WT_SESSION",
        "GNOME_TERMINAL_SCREEN",
        "GNOME_TERMINAL_SERVICE",
        "WINDOWID",
    ]
}

pub fn terminal_foreground(_pid: u32) -> Option<u32> {
    None
}
pub fn process_age(_pid: u32) -> Option<Duration> {
    None
}
pub fn process_args(_pid: u32) -> Option<Vec<String>> {
    None
}
pub fn process_env_var(_pid: u32, _name: &str) -> Option<String> {
    None
}
pub fn process_group_args(_group: u32) -> Option<Vec<String>> {
    None
}
pub fn process_path(_pid: u32) -> Option<PathBuf> {
    None
}
pub fn process_group_alive(_group: u32) -> bool {
    false
}
pub fn hostname() -> Option<&'static str> {
    static HOSTNAME: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    HOSTNAME.get_or_init(|| std::env::var("COMPUTERNAME").ok()).as_deref()
}
pub fn in_flatpak() -> bool {
    false
}
pub fn host_command(options: &SpawnOptions) -> (String, Vec<String>) {
    (options.program.clone().unwrap_or_else(default_shell), options.args.clone())
}
pub fn is_closed_error(error: &io::Error) -> bool {
    matches!(error.kind(), io::ErrorKind::BrokenPipe | io::ErrorKind::UnexpectedEof)
        || error.raw_os_error() == Some(109)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conpty_runs_cmd_and_resizes() {
        let options = SpawnOptions {
            program: Some("cmd.exe".into()),
            args: vec!["/D".into(), "/C".into(), "echo TRON_CONPTY_OK".into()],
            term: "xterm-256color".into(),
            ..SpawnOptions::default()
        };
        let size = WindowSize { cols: 80, rows: 24, cell_width: 8, cell_height: 16 };
        let pty = Pty::spawn(&options, size).expect("spawn cmd through ConPTY");
        pty.resize(WindowSize { cols: 100, rows: 30, ..size }).expect("resize ConPTY");
        let mut writer = pty.writer().unwrap();
        let mut reader = pty.reader().unwrap();
        let mut terminal = tron_core::Terminal::new(80, 24, 0);
        let mut parser = tron_core::Parser::new();
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        let mut output = Vec::new();
        while !String::from_utf8_lossy(&output).contains("TRON_CONPTY_OK") {
            assert!(
                std::time::Instant::now() < deadline,
                "cmd output timed out: {:?}",
                String::from_utf8_lossy(&output)
            );
            let mut chunk = [0u8; 4096];
            let count = reader.read(&mut chunk).expect("read command output");
            parser.advance(&mut terminal, &chunk[..count]);
            if let Some(response) = terminal.take_responses() {
                writer.write_all(&response).expect("answer terminal query");
            }
            output.extend_from_slice(&chunk[..count]);
        }
    }
}
