// The heart of it: watching the fake files with "fanotify".
//
// fanotify is part of the Linux kernel. We ask it to tell us whenever someone
// opens one of our files, and - the clever bit - to make that program WAIT
// until we say yes or no.

use crate::config::Config;
use crate::{alert, freeze, password, popup, terminal};
use std::ffi::CString;
use std::fs;
use std::io::{self, Write};
use std::mem::size_of;
use std::os::unix::net::UnixListener;
use std::process::Command;

/// In the background there's no window to type into, so passwords come in
/// through a pop-up instead.
pub fn run(config: &Config, background: bool) -> Result<(), String> {
    freeze::prepare().map_err(|e| format!("couldn't set up freezing (cgroup v2): {e}"))?;
    let door = if background {
        Some(popup::open_door().map_err(|e| format!("couldn't set up the pop-up: {e}"))?)
    } else {
        None
    };

    let fanotify = unsafe {
        libc::fanotify_init(
            libc::FAN_CLASS_CONTENT | libc::FAN_CLOEXEC,
            (libc::O_RDONLY | libc::O_LARGEFILE) as u32,
        )
    };
    if fanotify < 0 {
        return Err(format!(
            "couldn't start fanotify: {}",
            io::Error::last_os_error()
        ));
    }

    let mut guarded = 0;
    for bait in config.baits.iter().map(|b| &b.path) {
        let Ok(path) = CString::new(bait.as_str()) else {
            continue;
        };
        let result = unsafe {
            libc::fanotify_mark(
                fanotify,
                libc::FAN_MARK_ADD,
                libc::FAN_OPEN_PERM,
                libc::AT_FDCWD,
                path.as_ptr(),
            )
        };
        if result == 0 {
            println!("  guarding {bait}");
            guarded += 1;
        } else {
            println!("  can't guard {bait}: {}", io::Error::last_os_error());
        }
    }
    if guarded == 0 {
        return Err("nothing to guard. Run 'sudo laocoon setup' again.".to_string());
    }
    println!("\nLaocoon is watching. Press Ctrl+C to stop.\n");

    let me = std::process::id() as i32;
    let event_size = size_of::<libc::fanotify_event_metadata>();
    let mut buffer = [0u8; 4096];

    loop {
        // This sleeps until somebody opens a bait.
        let length = unsafe { libc::read(fanotify, buffer.as_mut_ptr().cast(), buffer.len()) };
        if length < 0 {
            let error = io::Error::last_os_error();
            if error.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(format!("stopped watching: {error}"));
        }

        // One read can give us several events, one after another.
        let mut position = 0;
        while position + event_size <= length as usize {
            let event: libc::fanotify_event_metadata =
                unsafe { std::ptr::read_unaligned(buffer.as_ptr().add(position).cast()) };
            if (event.event_len as usize) < event_size {
                break;
            }
            position += event.event_len as usize;
            if event.fd < 0 {
                continue;
            }

            let allow = event.pid == me || caught(config, door.as_ref(), event.fd, event.pid);

            let answer = libc::fanotify_response {
                fd: event.fd,
                response: if allow {
                    libc::FAN_ALLOW
                } else {
                    libc::FAN_DENY
                },
            };
            unsafe {
                libc::write(
                    fanotify,
                    (&answer as *const libc::fanotify_response).cast(),
                    size_of::<libc::fanotify_response>(),
                );
                libc::close(event.fd);
            }
        }
    }
}

/// A program opened a bait. Returns true if it's allowed to carry on.
fn caught(config: &Config, door: Option<&UnixListener>, file: i32, pid: i32) -> bool {
    let bait = fs::read_link(format!("/proc/self/fd/{file}"))
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "a bait file".to_string());
    let program = describe(pid);

    // Freeze first, ask questions later. The one exception: if this program is
    // what's running our own window (like the terminal), freezing it would stop
    // you typing the password. We still make it wait for the file.
    let runs_our_window = is_our_ancestor(pid);
    let came_from = if runs_our_window {
        Err(io::Error::other("it's running this window"))
    } else {
        freeze::freeze(pid)
    };

    let details = format!(
        "Something touched your bait!\n  file:       {bait}\n  program:    {program} (process {pid})\n  started by: {}",
        describe(parent_of(pid))
    );
    println!("\n{details}");
    match &came_from {
        Ok(_) => println!("  It's frozen. Was this you?\n"),
        Err(e) => println!("  Couldn't freeze it ({e}), but it's still waiting.\n"),
    }

    if password_given(config, door, &details) {
        println!("  Password correct. Letting it carry on.\n");
        if let Ok(group) = &came_from {
            freeze::thaw(pid, group);
        }
        return true;
    }

    let outcome = if config.kill && !runs_our_window {
        // Find the scripts first: once the program dies they carry on.
        let scripts = if config.kill_scripts {
            scripts_behind(pid)
        } else {
            Vec::new()
        };
        let names: Vec<String> = scripts.iter().map(|&s| describe(s)).collect();
        // Scripts go first, so they can't react to their program dying.
        for &script in scripts.iter().rev() {
            freeze::kill(script);
        }
        freeze::kill(pid);
        if names.is_empty() {
            "It has been killed.".to_string()
        } else {
            format!(
                "It has been killed, and so has the script behind it: {}.",
                names.join(", ")
            )
        }
    } else if came_from.is_ok() {
        "It is still frozen.".to_string()
    } else {
        "It was blocked from reading the file.".to_string()
    };
    // Did it come from someone logged in from another computer? The group it
    // was in before we froze it says which login it belongs to.
    let intruder = match &came_from {
        Ok(group) if config.cut_off => session_in(group).filter(|s| is_remote(s)),
        _ => None,
    };
    let extra = if intruder.is_some() {
        " Cutting off their connection."
    } else {
        ""
    };
    alert::sound_alarm(
        &format!("{program} tried to read {bait}. {outcome}{extra}"),
        &config.webhook,
    );
    if let Some(session) = intruder {
        cut_off(&session);
    }
    if !config.kill && came_from.is_ok() {
        println!("  To unfreeze it:  sudo laocoon release\n");
    }
    false
}

/// Runs the countdown, in this window or in a pop-up. True if the right
/// password was typed in time.
fn password_given(config: &Config, door: Option<&UnixListener>, details: &str) -> bool {
    let right = |typed: &str| password::check(typed, &config.password_hash);
    let Some(door) = door else {
        return terminal::read_secret_before_time_runs_out(config.seconds)
            .is_some_and(|typed| right(&typed));
    };
    let Some((typed, mut window)) = popup::wait_for_answer(door, config.seconds, details) else {
        return false;
    };
    let correct = right(&typed);
    let reply = if correct {
        "Password correct."
    } else {
        "Wrong password."
    };
    writeln!(window, "{reply}").ok();
    correct
}

/// The command a program was started with, like "cat passwords.txt".
fn describe(pid: i32) -> String {
    let raw = fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
    let command = String::from_utf8_lossy(&raw);
    // The words are separated by zero bytes. We also remove other control
    // characters, so a sneaky program can't mess with our screen.
    let clean: String = command
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(100)
        .collect();
    if clean.trim().is_empty() {
        "unknown program".to_string()
    } else {
        clean.trim().to_string()
    }
}

/// Picks the login number out of a group like
/// "/user.slice/user-1000.slice/session-7.scope".
fn session_in(group: &str) -> Option<String> {
    group
        .split('/')
        .find_map(|part| part.strip_prefix("session-")?.strip_suffix(".scope"))
        .map(String::from)
}

/// Is that login from another computer, such as over SSH? Sitting at the
/// keyboard doesn't count, so you never get thrown off your own desktop.
fn is_remote(session: &str) -> bool {
    Command::new("loginctl")
        .args(["show-session", session, "--property=Remote", "--value"])
        .output()
        .is_ok_and(|answer| answer.stdout.starts_with(b"yes"))
}

/// Kills everything in that login, including the connection itself and
/// anything they left running.
fn cut_off(session: &str) {
    let result = Command::new("loginctl")
        .args(["kill-session", session, "--signal=KILL"])
        .status();
    if result.is_ok_and(|status| status.success()) {
        println!("  Their connection has been cut.");
    } else {
        println!("  Couldn't cut their connection.");
    }
}

/// The scripts that ran this program: its parent, the parent's parent and so
/// on, for as long as they are scripts. It stops at your own shell, the
/// terminal or the desktop, so killing these never logs you out.
fn scripts_behind(pid: i32) -> Vec<i32> {
    let mut scripts = Vec::new();
    let mut current = parent_of(pid);
    while current > 1 && !is_our_ancestor(current) && is_script(&arguments(current)) {
        scripts.push(current);
        current = parent_of(current);
    }
    scripts
}

/// The words of the command a program was started with.
fn arguments(pid: i32) -> Vec<String> {
    let raw = fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
    raw.split(|&byte| byte == 0)
        .filter(|word| !word.is_empty())
        .map(|word| String::from_utf8_lossy(word).into_owned())
        .collect()
}

/// Is this a shell or language busy running a script? A shell you type into
/// isn't, and neither are the system's own scripts.
fn is_script(command: &[String]) -> bool {
    let Some((program, rest)) = command.split_first() else {
        return false;
    };
    // "/usr/bin/bash" -> "bash". A login shell calls itself "-bash".
    let name = program
        .rsplit('/')
        .next()
        .unwrap_or("")
        .trim_start_matches('-');
    let runs_scripts = [
        "sh", "bash", "dash", "zsh", "ksh", "fish", "perl", "ruby", "node",
    ]
    .contains(&name)
        || name.starts_with("python");
    // These mean "a shell for typing into", even though a file name follows.
    let for_typing = rest
        .iter()
        .any(|word| ["-i", "--init-file", "--rcfile"].contains(&word.as_str()));
    // The first word that isn't an option is the script (or the code) it runs.
    match rest.iter().find(|word| !word.starts_with('-')) {
        Some(script) => {
            runs_scripts
                && !for_typing
                && !script.starts_with("/usr/")
                && !script.starts_with("/etc/")
        }
        None => false,
    }
}

/// Is this program our parent, or our parent's parent, and so on?
fn is_our_ancestor(pid: i32) -> bool {
    let mut current = parent_of(std::process::id() as i32);
    while current > 0 {
        if current == pid {
            return true;
        }
        current = parent_of(current);
    }
    false
}

fn parent_of(pid: i32) -> i32 {
    let status = fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default();
    status
        .lines()
        .find_map(|line| line.strip_prefix("PPid:"))
        .and_then(|number| number.trim().parse().ok())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn script(command: &str) -> bool {
        let words: Vec<String> = command.split(' ').map(String::from).collect();
        is_script(&words)
    }

    #[test]
    fn the_login_number_is_found() {
        let group = "/user.slice/user-1000.slice/session-7.scope";
        assert_eq!(session_in(group), Some("7".to_string()));
        assert_eq!(session_in("/system.slice/cron.service"), None);
    }

    #[test]
    fn scripts_are_recognised() {
        assert!(script("bash stealer.sh"));
        assert!(script("/bin/sh -c cat"));
        assert!(script("python3 /home/me/Downloads/steal.py"));
    }

    #[test]
    fn your_shell_and_the_system_are_left_alone() {
        assert!(!script("bash"));
        assert!(!script("-bash"));
        assert!(!script("bash --init-file /home/me/setup.sh"));
        assert!(!script("/bin/sh /etc/xdg/xfce4/xinitrc"));
        assert!(!script("xfce4-terminal"));
        assert!(!script("/sbin/init splash"));
    }
}
