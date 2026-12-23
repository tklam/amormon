//! User scripts: whatever they print, the characters say.
//!
//! Every executable in the scripts directory is run. `news.30m.py` runs again 30 minutes
//! after it finishes; a name without an interval runs once, and may keep going and print
//! whenever it has something to say.

use crate::Msg;
use std::collections::HashSet;
use std::io::{BufRead, BufReader};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Longest message shown, in characters.
const MAX_LEN: usize = 240;

/// Where the user's own settings live.
pub fn config_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")))
        .map(|d| d.join("amormon"))
}

/// The interval in a name such as `news.30m.py`.
fn interval(name: &str) -> Option<Duration> {
    name.split('.').skip(1).find_map(|part| {
        let (digits, unit) = part.split_at(part.len().checked_sub(1).filter(|&i| part.is_char_boundary(i))?);
        let scale = match unit {
            "s" => 1,
            "m" => 60,
            "h" => 3600,
            "d" => 86400,
            _ => return None,
        };
        let n: u64 = digits.parse().ok()?;
        // Often enough for anybody, and gentle on whatever the script asks.
        Some(Duration::from_secs(n.checked_mul(scale)?.max(5)))
    })
}

/// Make outside text safe and short enough to show.
pub fn clean(text: &str) -> String {
    let words: String = text
        .chars()
        .map(|c| match c {
            '\u{2018}' | '\u{2019}' => '\'',
            '\u{201C}' | '\u{201D}' => '"',
            '\u{2010}'..='\u{2015}' => '-',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect::<String>()
        .replace('\u{2026}', "...");
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    if words.chars().count() <= MAX_LEN {
        return words;
    }
    words.chars().take(MAX_LEN - 3).chain("...".chars()).collect()
}

/// Split `@goblin hello` into who should speak and what to say.
pub fn address(message: &str) -> (Option<&str>, &str) {
    match message.strip_prefix('@').and_then(|m| m.split_once(' ')) {
        Some((who, text)) if !who.is_empty() => (Some(who), text),
        _ => (None, message),
    }
}

/// `None` once the pets are leaving; otherwise the running scripts' process groups.
type Running = Arc<Mutex<Option<HashSet<i32>>>>;

/// The running scripts; dropping this stops them.
pub struct Scripts {
    running: Running,
}

impl Scripts {
    pub fn start(dir: &Path, tx: &Sender<Msg>, verbose: bool) -> Scripts {
        let running: Running = Arc::new(Mutex::new(Some(HashSet::new())));
        let mut files: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
        files.sort();
        for path in files {
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let Ok(meta) = std::fs::metadata(&path) else { continue };
            if !meta.is_file() || name.starts_with('.') || name.ends_with('~') {
                continue;
            }
            if meta.permissions().mode() & 0o111 == 0 {
                eprintln!("amormon: skipping script {name}: not executable (chmod +x it to use it)");
                continue;
            }
            let every = interval(&name);
            if verbose {
                eprintln!("script {name}: {}", every.map_or("runs once".into(), |d| format!("every {}s", d.as_secs())));
            }
            let (tx, running) = (tx.clone(), running.clone());
            std::thread::spawn(move || {
                while run(&path, &name, &tx, &running) {
                    let Some(pause) = every else { return };
                    std::thread::sleep(pause);
                }
            });
        }
        Scripts { running }
    }
}

/// Run a script to its end, passing on its lines. False when it is time to stop.
fn run(path: &Path, name: &str, tx: &Sender<Msg>, running: &Running) -> bool {
    let mut child = {
        // Locked across the start, so that no script can slip past `drop`.
        let mut guard = running.lock().unwrap();
        let Some(groups) = guard.as_mut() else { return false };
        let mut command = Command::new(path);
        command.stdin(Stdio::null()).stdout(Stdio::piped()).process_group(0);
        if let Some(dir) = path.parent() {
            command.current_dir(dir);
        }
        match command.spawn() {
            Ok(child) => {
                groups.insert(child.id() as i32);
                child
            }
            Err(e) => {
                eprintln!("amormon: cannot run script {name}: {e}");
                return true;
            }
        }
    };
    let mut lines = BufReader::new(child.stdout.take().unwrap());
    let mut line = Vec::new();
    while lines.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
        let text = clean(&String::from_utf8_lossy(&line));
        if !text.is_empty() && tx.send(Msg::Say(text)).is_err() {
            break;
        }
        line.clear();
    }
    drop(lines);
    // Forget the process before reaping it: afterwards its number may be reused.
    let going = running.lock().unwrap().as_mut().map(|g| g.remove(&(child.id() as i32))).is_some();
    match child.wait() {
        Ok(status) if going && !status.success() => eprintln!("amormon: script {name} failed: {status}"),
        _ => {}
    }
    going
}

impl Drop for Scripts {
    fn drop(&mut self) {
        use nix::sys::signal::{killpg, Signal};
        for group in self.running.lock().unwrap().take().unwrap_or_default() {
            let _ = killpg(nix::unistd::Pid::from_raw(group), Signal::SIGTERM);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn intervals_come_from_the_name() {
        let secs = |n| interval(n).map(|d| d.as_secs());
        assert_eq!(secs("news.30m.py"), Some(1800));
        assert_eq!(secs("a.2h"), Some(7200));
        assert_eq!(secs("fast.1s.sh"), Some(5));
        for name in ["watch.py", "30m.py", "news.m.py", "news.-3m.py", "x.99999999999999999999d.sh", "a.é", "a..b"] {
            assert_eq!(secs(name), None, "{name}");
        }
    }

    #[test]
    fn outside_text_is_tamed() {
        assert_eq!(clean("  \u{201C}Hi\u{201D}\u{1b}[31m \t there\u{2026}\r\n"), "\"Hi\" [31m there...");
        assert_eq!(clean(&"é".repeat(999)).chars().count(), MAX_LEN);
        assert_eq!(address("@goblin hello there"), (Some("goblin"), "hello there"));
        for plain in ["hello", "@ hello", "@goblin", "me@home is here"] {
            assert_eq!(address(plain), (None, plain));
        }
    }

    #[test]
    fn scripts_speak_line_by_line_and_stop_with_us() {
        let dir = std::env::temp_dir().join(format!("amormon-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("watch.sh");
        let pid = dir.join("pid");
        std::fs::write(&script, format!("#!/bin/sh\necho one\n\necho '@elf two'\necho $$ > {}\necho ready\nsleep 60\n", pid.display())).unwrap();
        std::fs::write(dir.join("ignored.sh"), "#!/bin/sh\necho never\n").unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let (tx, rx) = channel();
        let scripts = Scripts::start(&dir, &tx, false);
        for want in ["one", "@elf two", "ready"] {
            match rx.recv_timeout(Duration::from_secs(10)) {
                Ok(Msg::Say(s)) => assert_eq!(s, want),
                _ => panic!("no '{want}'"),
            }
        }
        let pid: i32 = std::fs::read_to_string(&pid).unwrap().trim().parse().unwrap();
        drop(scripts);
        let gone = (0..100).any(|_| {
            std::thread::sleep(Duration::from_millis(50));
            nix::sys::signal::kill(nix::unistd::Pid::from_raw(pid), None).is_err()
        });
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(gone, "the script outlived us");
    }
}
