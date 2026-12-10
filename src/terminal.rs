// Reading what you type, including the countdown.

use std::io::Write;
use std::time::{Duration, Instant};

/// Reads one line. We read one byte at a time so nothing gets stuck in a
/// buffer where the countdown can't see it.
pub fn read_line() -> Option<String> {
    let mut line = Vec::new();
    loop {
        let mut byte = 0u8;
        let got = unsafe { libc::read(0, (&mut byte as *mut u8).cast(), 1) };
        if got <= 0 {
            if line.is_empty() {
                return None;
            }
            break;
        }
        if byte == b'\n' {
            break;
        }
        line.push(byte);
    }
    Some(String::from_utf8_lossy(&line).into_owned())
}

/// While one of these exists, typing doesn't show on screen.
struct HideTyping(Option<libc::termios>);

impl HideTyping {
    fn new() -> HideTyping {
        unsafe {
            let mut before: libc::termios = std::mem::zeroed();
            if libc::tcgetattr(0, &mut before) != 0 {
                return HideTyping(None); // not a real terminal
            }
            let mut hidden = before;
            hidden.c_lflag &= !libc::ECHO;
            libc::tcsetattr(0, libc::TCSANOW, &hidden);
            HideTyping(Some(before))
        }
    }
}

impl Drop for HideTyping {
    fn drop(&mut self) {
        if let Some(before) = self.0 {
            unsafe { libc::tcsetattr(0, libc::TCSANOW, &before) };
        }
    }
}

pub fn read_secret() -> Option<String> {
    let _hidden = HideTyping::new();
    let answer = read_line();
    println!();
    answer
}

/// The time bomb: returns what was typed, or None if time ran out.
pub fn read_secret_before_time_runs_out(seconds: u64) -> Option<String> {
    let _hidden = HideTyping::new();
    // Throw away anything typed before the question appeared.
    unsafe { libc::tcflush(0, libc::TCIFLUSH) };
    let deadline = Instant::now() + Duration::from_secs(seconds);

    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            println!();
            return None;
        }
        print!(
            "\r  {:>3} seconds left. Type your password: ",
            left.as_secs_f64().ceil() as u64
        );
        std::io::stdout().flush().ok();

        // Wait a fifth of a second for typing, then update the clock.
        let mut keyboard = libc::pollfd {
            fd: 0,
            events: libc::POLLIN,
            revents: 0,
        };
        if unsafe { libc::poll(&mut keyboard, 1, 200) } > 0 {
            let answer = read_line();
            println!();
            return answer;
        }
    }
}
