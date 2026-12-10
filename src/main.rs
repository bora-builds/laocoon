// Laocoon: a trap for password stealers on Linux.
//
// It makes some fake secret files. If any program opens one, the program is
// frozen and you get a few seconds to type your password. If you don't, the
// alarm goes off.

mod alert;
mod baits;
mod config;
mod freeze;
mod password;
mod terminal;
mod watch;

use config::Config;
use std::io::Write;
use std::process::ExitCode;

const HELP: &str = "
Laocoon - a trap for password stealers

  sudo laocoon setup       choose your password and settings
  sudo laocoon watch       start guarding (leave this window open)
  sudo laocoon release     unfreeze everything that got caught
  sudo laocoon uninstall   remove the fake files and settings
";

fn main() -> ExitCode {
    let command = std::env::args().nth(1).unwrap_or_default();

    if !["setup", "watch", "release", "uninstall"].contains(&command.as_str()) {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }

    // Freezing programs and watching files both need admin rights.
    if unsafe { libc::geteuid() } != 0 {
        eprintln!("Please run it with sudo:  sudo laocoon {command}");
        return ExitCode::FAILURE;
    }

    let result = match command.as_str() {
        "setup" => setup(),
        "watch" => match Config::load() {
            Some(config) => watch::run(&config),
            None => Err("Run 'sudo laocoon setup' first.".to_string()),
        },
        "release" => {
            println!("Unfroze {} program(s).", freeze::release_all());
            Ok(())
        }
        _ => uninstall(),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("Error: {problem}");
            ExitCode::FAILURE
        }
    }
}

/// Prints a question and waits for the answer.
fn ask(question: &str) -> Result<String, String> {
    print!("{question}");
    std::io::stdout().flush().ok();
    terminal::read_line()
        .map(|answer| answer.trim().to_string())
        .ok_or_else(|| "no answer given".to_string())
}

fn ask_secret(question: &str) -> Result<String, String> {
    print!("{question}");
    std::io::stdout().flush().ok();
    terminal::read_secret().ok_or_else(|| "no answer given".to_string())
}

fn setup() -> Result<(), String> {
    println!("\nWelcome to Laocoon! Four quick questions.\n");
    let old = Config::load();

    // 1. Password
    let password = loop {
        let first = ask_secret("1. Choose a Laocoon password (6 or more characters): ")?;
        if first.len() < 6 {
            println!("   Too short, try again.");
            continue;
        }
        if ask_secret("   Type it again: ")? == first {
            break first;
        }
        println!("   They didn't match, try again.");
    };

    // 2. Countdown
    let seconds = loop {
        let answer = ask("2. How many seconds to type it? [10]: ")?;
        if answer.is_empty() {
            break 10;
        }
        match answer.parse::<u64>() {
            Ok(n) if (3..=120).contains(&n) => break n,
            _ => println!("   Pick a number from 3 to 120."),
        }
    };

    // 3. What to do when time runs out
    let kill = ask("3. If time runs out: 1 = keep it frozen, 2 = kill it [1]: ")? == "2";

    // 4. Discord
    let webhook = loop {
        let answer = ask("4. Discord webhook link for alerts (press Enter to skip): ")?;
        if answer.is_empty() || alert::is_discord_webhook(&answer) {
            break answer;
        }
        println!("   That isn't a Discord webhook link.");
    };

    println!("\nMaking the fake files...");
    let old_baits = old.map(|c| c.baits).unwrap_or_default();
    let baits = baits::plant(&baits::real_user(), &old_baits)
        .map_err(|e| format!("couldn't make the fake files: {e}"))?;

    let config = Config {
        password_hash: password::hash(&password)?,
        seconds,
        kill,
        webhook,
        baits,
    };
    config
        .save()
        .map_err(|e| format!("couldn't save the settings: {e}"))?;

    println!("\nAll set! Now start guarding with:  sudo laocoon watch\n");
    Ok(())
}

fn uninstall() -> Result<(), String> {
    // Ask for the password, so a program can't just switch the trap off.
    if let Some(config) = Config::load() {
        let typed = ask_secret("Laocoon password: ")?;
        if !password::check(&typed, &config.password_hash) {
            return Err("wrong password".to_string());
        }
        baits::remove(&config.baits);
    }
    freeze::release_all();
    freeze::remove();
    std::fs::remove_file(config::PATH).ok();
    println!("Removed. To delete the program too:  sudo rm /usr/local/bin/laocoon");
    Ok(())
}
