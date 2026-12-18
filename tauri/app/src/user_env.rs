//! The user's environment as their shell sets it (port of `ProcessInfo.userEnvironment` of
//! Logic/ProcessEnv.swift: the login shell run with `-ilc env`), for the tools the window runs
//! (pip, later Homebrew): an app opened from the Finder only has launchd's PATH.
//! Also: a program run with a time limit, its output read while it runs.

use std::collections::HashMap;
use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// The output of a program run to its end.
pub struct Output {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
}

/// Runs a program, reads its output while it runs (a full pipe would block it), and stops it
/// after `limit`.
pub fn run(mut command: Command, limit: Duration) -> Result<Output, String> {
    command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    let mut out = child.stdout.take().ok_or("no stdout")?;
    let mut err = child.stderr.take().ok_or("no stderr")?;
    let out_reader = std::thread::spawn(move || {
        let mut text = Vec::new();
        let _ = out.read_to_end(&mut text);
        text
    });
    let err_reader = std::thread::spawn(move || {
        let mut text = Vec::new();
        let _ = err.read_to_end(&mut text);
        text
    });
    let started = Instant::now();
    let mut timed_out = false;
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if started.elapsed() > limit {
            timed_out = true;
            let _ = child.kill();
            break child.wait().map_err(|e| e.to_string())?;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let stdout = String::from_utf8_lossy(&out_reader.join().unwrap_or_default()).into_owned();
    let stderr = String::from_utf8_lossy(&err_reader.join().unwrap_or_default()).into_owned();
    Ok(Output { success: status.success() && !timed_out, stdout, stderr, timed_out })
}

fn login_shell() -> String {
    if let Ok(shell) = std::env::var("SHELL") {
        if !shell.is_empty() {
            return shell;
        }
    }
    // SAFETY: getpwuid returns a static record or null.
    unsafe {
        let record = libc::getpwuid(libc::getuid());
        if !record.is_null() && !(*record).pw_shell.is_null() {
            let shell = std::ffi::CStr::from_ptr((*record).pw_shell).to_string_lossy().into_owned();
            if !shell.is_empty() {
                return shell;
            }
        }
    }
    "/bin/bash".into()
}

/// The records of `env -0`. What the shell's start files print before comes first, in front
/// of the first record: only what follows its last line break is kept.
fn parse_env(output: &str) -> HashMap<String, String> {
    output
        .split('\0')
        .enumerate()
        .filter_map(|(index, record)| {
            let record = if index == 0 { record.rsplit('\n').next().unwrap_or(record) } else { record };
            let (key, value) = record.split_once('=')?;
            (!key.is_empty() && !key.contains(char::is_whitespace)).then(|| (key.to_string(), value.to_string()))
        })
        .collect()
}

/// The user's environment, read once (10 s at most: a start file that waits would block).
pub fn user_environment() -> &'static HashMap<String, String> {
    static ENVIRONMENT: OnceLock<HashMap<String, String>> = OnceLock::new();
    ENVIRONMENT.get_or_init(|| {
        let own: HashMap<String, String> = std::env::vars().collect();
        let mut command = Command::new(login_shell());
        command.args(["-ilc", "/usr/bin/env -0"]).current_dir("/").env("TERM", "xterm-256color");
        let mut found = match run(command, Duration::from_secs(10)) {
            Ok(output) if output.success => parse_env(&output.stdout),
            _ => HashMap::new(),
        };
        if !found.contains_key("PATH") {
            return own;
        }
        for (key, value) in own {
            found.entry(key).or_insert(value);
        }
        found
    })
}

/// `which <name>` in the user's PATH.
pub fn which(name: &str) -> Option<String> {
    let path = user_environment().get("PATH")?;
    path.split(':').filter(|d| !d.is_empty()).map(|d| format!("{d}/{name}")).find(|candidate| {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(candidate).map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0).unwrap_or(false)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn environment_records() {
        let env = parse_env("Welcome!\nline 2\nPATH=/a:/b\0HOME=/Users/n\0MULTI=x\ny\0");
        assert_eq!(env.get("PATH").map(String::as_str), Some("/a:/b"));
        assert_eq!(env.get("HOME").map(String::as_str), Some("/Users/n"));
        assert_eq!(env.get("MULTI").map(String::as_str), Some("x\ny"));
        assert_eq!(env.len(), 3);
    }

    #[test]
    fn time_limit() {
        let mut echo = Command::new("/bin/echo");
        echo.arg("hi");
        let output = run(echo, Duration::from_secs(5)).unwrap();
        assert!(output.success);
        assert_eq!(output.stdout, "hi\n");
        let mut sleep = Command::new("/bin/sleep");
        sleep.arg("5");
        let output = run(sleep, Duration::from_millis(200)).unwrap();
        assert!(output.timed_out && !output.success);
    }
}
