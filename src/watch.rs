// The heart of it: watching the fake files with "fanotify".
//
// fanotify is part of the Linux kernel. We ask it to tell us whenever someone
// opens one of our files, and - the clever bit - to make that program WAIT
// until we say yes or no.

use crate::config::Config;
use crate::{alert, freeze, password, terminal};
use std::ffi::CString;
use std::fs;
use std::io;
use std::mem::size_of;

pub fn run(config: &Config) -> Result<(), String> {
    freeze::prepare().map_err(|e| format!("couldn't set up freezing (cgroup v2): {e}"))?;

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

            let allow = event.pid == me || caught(config, event.fd, event.pid);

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
fn caught(config: &Config, file: i32, pid: i32) -> bool {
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

    println!("\n\x1b[1;33mSomething touched your bait!\x1b[0m");
    println!("  file:       {bait}");
    println!("  program:    {program} (process {pid})");
    println!("  started by: {}", describe(parent_of(pid)));
    match &came_from {
        Ok(_) => println!("  It's frozen. Was this you?\n"),
        Err(e) => println!("  Couldn't freeze it ({e}), but it's still waiting.\n"),
    }

    let typed = terminal::read_secret_before_time_runs_out(config.seconds);
    if typed.is_some_and(|t| password::check(&t, &config.password_hash)) {
        println!("  Password correct. Letting it carry on.\n");
        if let Ok(group) = &came_from {
            freeze::thaw(pid, group);
        }
        return true;
    }

    let outcome = if config.kill && !runs_our_window {
        freeze::kill(pid);
        "It has been killed."
    } else if came_from.is_ok() {
        "It is still frozen."
    } else {
        "It was blocked from reading the file."
    };
    alert::sound_alarm(
        &format!("{program} tried to read {bait}. {outcome}"),
        &config.webhook,
    );
    if !config.kill && came_from.is_ok() {
        println!("  To unfreeze it:  sudo laocoon release\n");
    }
    false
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
