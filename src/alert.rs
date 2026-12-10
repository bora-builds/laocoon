// The alarm: a loud message in the terminal, and Discord if you set it up.

use std::io::Write;
use std::process::{Command, Stdio};

pub fn is_discord_webhook(link: &str) -> bool {
    link.starts_with("https://discord.com/api/webhooks/")
        && link
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ":/._-".contains(c))
}

pub fn sound_alarm(message: &str, webhook: &str) {
    // \x07 beeps, \x1b[...m changes colour.
    println!("\x07\x1b[1;41;97m  ALARM  \x1b[0m {message}");
    if !webhook.is_empty() {
        send_to_discord(webhook, message);
    }
}

/// Uses curl, which almost every Linux already has. The link is passed in
/// through curl's input so other users can't see it in the process list.
fn send_to_discord(webhook: &str, message: &str) {
    let body = format!(
        "{{\"content\":\"{}\"}}",
        escape_for_json(&format!("LAOCOON ALARM: {message}"))
    );
    let curl = Command::new("curl")
        .args(["--silent", "--show-error", "--max-time", "5"])
        .args(["--header", "Content-Type: application/json"])
        .args(["--data", &body])
        .args(["--config", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn();

    match curl {
        Ok(mut child) => {
            if let Some(mut input) = child.stdin.take() {
                writeln!(input, "url = \"{webhook}\"").ok();
            }
            child.wait().ok();
        }
        Err(e) => println!("  (couldn't send to Discord: {e})"),
    }
}

/// A program can have quotes in its name, which would break the message.
fn escape_for_json(text: &str) -> String {
    let mut safe = String::new();
    for c in text.chars() {
        match c {
            '"' => safe.push_str("\\\""),
            '\\' => safe.push_str("\\\\"),
            c if c.is_control() => safe.push(' '),
            c => safe.push(c),
        }
    }
    safe
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_are_escaped() {
        assert_eq!(escape_for_json("a \"b\" \\ c\n"), "a \\\"b\\\" \\\\ c ");
    }

    #[test]
    fn only_discord_links_are_accepted() {
        assert!(is_discord_webhook(
            "https://discord.com/api/webhooks/123/abc_-"
        ));
        assert!(!is_discord_webhook("https://example.com/"));
        assert!(!is_discord_webhook("https://discord.com/api/webhooks/\"x"));
    }
}
