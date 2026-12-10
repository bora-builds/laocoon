// Running in the background, with a window that only pops up when needed.
//
// There are two halves, because a program started at boot has no screen:
//
//   - the trap runs as root from the moment the computer starts
//   - a tiny helper runs on your desktop once you log in
//
// When a bait is touched, the trap writes a note. The helper sees it and opens
// a terminal window, and what you type there is sent back to the trap, which
// checks it. The window never gets to decide anything itself.

use crate::terminal;
use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

const FOLDER: &str = "/run/laocoon";
const NOTE: &str = "/run/laocoon/alert";
const SOCKET: &str = "/run/laocoon/answer.sock";

/// The trap's side: makes the "door" that typed passwords come in through.
pub fn open_door() -> io::Result<UnixListener> {
    fs::create_dir_all(FOLDER)?;
    fs::set_permissions(FOLDER, fs::Permissions::from_mode(0o755))?;
    fs::remove_file(NOTE).ok();
    fs::remove_file(SOCKET).ok();
    let door = UnixListener::bind(SOCKET)?;
    // You aren't root, so you need permission to connect to it.
    fs::set_permissions(SOCKET, fs::Permissions::from_mode(0o666))?;
    door.set_nonblocking(true)?;
    Ok(door)
}

/// Asks for the pop-up and waits for what gets typed in it. Returns None if
/// time runs out. The connection comes back too, so we can reply.
pub fn wait_for_answer(
    door: &UnixListener,
    seconds: u64,
    details: &str,
) -> Option<(String, UnixStream)> {
    // Anything that connected before this alert doesn't count.
    while door.accept().is_ok() {}
    let deadline = Instant::now() + Duration::from_secs(seconds);
    if let Err(e) = fs::write(NOTE, details) {
        println!("  Couldn't ask for the pop-up: {e}");
    }
    let answer = receive(door, deadline);
    fs::remove_file(NOTE).ok();
    answer
}

fn receive(door: &UnixListener, deadline: Instant) -> Option<(String, UnixStream)> {
    while Instant::now() < deadline {
        if let Ok((mut window, _)) = door.accept() {
            let left = deadline.saturating_duration_since(Instant::now());
            window.set_nonblocking(false).ok()?;
            window
                .set_read_timeout(Some(left.max(Duration::from_millis(1))))
                .ok()?;
            writeln!(window, "{}", left.as_secs().max(1)).ok()?;
            let mut typed = String::new();
            BufReader::new((&window).take(256))
                .read_line(&mut typed)
                .ok()?;
            let typed = typed.strip_suffix('\n')?.to_string();
            return Some((typed, window));
        }
        thread::sleep(Duration::from_millis(50));
    }
    None
}

/// What runs inside the pop-up window.
pub fn answer() -> Result<(), String> {
    let nothing = |_| "nothing is waiting for a password".to_string();
    let mut trap = UnixStream::connect(SOCKET).map_err(nothing)?;
    let mut replies = BufReader::new(trap.try_clone().map_err(nothing)?);
    let mut seconds = String::new();
    replies.read_line(&mut seconds).map_err(nothing)?;
    let seconds: u64 = seconds
        .trim()
        .parse()
        .map_err(|_| "too late, the time ran out".to_string())?;

    println!("{}", fs::read_to_string(NOTE).unwrap_or_default());
    println!("  Was this you?\n");
    match terminal::read_secret_before_time_runs_out(seconds) {
        Some(typed) => {
            writeln!(trap, "{typed}").ok();
            let mut reply = String::new();
            replies.read_line(&mut reply).ok();
            println!("  {}", reply.trim());
        }
        None => println!("  Too late."),
    }
    // Stay open long enough to be read.
    thread::sleep(Duration::from_secs(3));
    Ok(())
}

/// The desktop helper: waits for a note, then opens the window.
pub fn helper() -> ! {
    let mut last = None;
    loop {
        let note = fs::read_to_string(NOTE).ok();
        if note.is_some() && note != last {
            open_window();
        }
        last = note;
        thread::sleep(Duration::from_millis(200));
    }
}

/// Opens whichever terminal this desktop has.
fn open_window() {
    let me = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "/usr/local/bin/laocoon".to_string());
    let terminals: [(&str, &[&str]); 5] = [
        // --disable-server: a fresh program, even if your other terminal
        // windows are frozen.
        (
            "xfce4-terminal",
            &["--disable-server", "--title=Laocoon", "-x"],
        ),
        ("gnome-terminal", &["--title=Laocoon", "--"]),
        ("konsole", &["-e"]),
        ("x-terminal-emulator", &["-e"]),
        ("xterm", &["-e"]),
    ];
    for (terminal, options) in terminals {
        let started = Command::new(terminal)
            .args(options)
            .args([me.as_str(), "answer"])
            .spawn();
        if let Ok(mut window) = started {
            thread::spawn(move || window.wait());
            return;
        }
    }
    eprintln!("Couldn't find a terminal to open.");
}
