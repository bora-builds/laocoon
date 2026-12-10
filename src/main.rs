// Laocoon: a trap for password stealers on Linux.
//
// It makes some fake secret files. If any program opens one, the program is
// frozen and you get a few seconds to type your password. If you don't, the
// alarm goes off.

mod alert;
mod autostart;
mod baits;
mod config;
mod freeze;
mod password;
mod popup;
mod terminal;
mod watch;

use baits::{Bait, KINDS};
use config::Config;
use std::io::Write;
use std::process::ExitCode;

const HELP: &str = "
Laocoon - a trap for password stealers

  sudo laocoon setup       choose your password and settings
  sudo laocoon watch       start guarding (leave this window open)
  sudo laocoon autostart on    guard in the background from when you turn on
  sudo laocoon autostart off   stop doing that
  sudo laocoon baits       change how many fake files there are, and where
  sudo laocoon list        show where the fake files are
  sudo laocoon severity    change how severe it is when time runs out
  sudo laocoon release    unfreeze everything that got caught
  sudo laocoon uninstall   remove the fake files and settings
";

fn main() -> ExitCode {
    let command = std::env::args().nth(1).unwrap_or_default();
    let option = std::env::args().nth(2).unwrap_or_default();

    // These two run on your desktop as you, not as root.
    if command == "popup" {
        popup::helper();
    }
    if command == "answer" {
        return finish(popup::answer());
    }

    let commands = [
        "setup",
        "watch",
        "autostart",
        "baits",
        "list",
        "severity",
        "release",
        "uninstall",
    ];
    if !commands.contains(&command.as_str()) {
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
        "watch" => watch(option == "--background"),
        "autostart" => match option.as_str() {
            "on" => load_settings().and_then(|_| autostart::on()),
            "off" => {
                autostart::off();
                println!("Laocoon won't start by itself any more.");
                Ok(())
            }
            _ => Err("type: sudo laocoon autostart on   (or off)".to_string()),
        },
        "baits" => change_baits(),
        "severity" => change_severity(),
        "list" => load_settings().map(|config| {
            for bait in config.baits {
                println!("{}", bait.path);
            }
        }),
        "release" => {
            println!("Unfroze {} program(s).", freeze::release_all());
            Ok(())
        }
        _ => uninstall(),
    };
    finish(result)
}

fn finish(result: Result<(), String>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("Error: {problem}");
            ExitCode::FAILURE
        }
    }
}

fn watch(background: bool) -> Result<(), String> {
    if !background && autostart::is_running() {
        return Err("Laocoon is already running in the background.".to_string());
    }
    watch::run(&load_settings()?, background)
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

fn load_settings() -> Result<Config, String> {
    Config::load().ok_or_else(|| "Run 'sudo laocoon setup' first.".to_string())
}

/// Asks how the fake files should be chosen, then makes them. Returns the
/// style picked and the baits that now exist.
fn choose_baits(old: &[Bait], old_style: &str) -> Result<(String, Vec<Bait>), String> {
    let user = baits::real_user();
    println!(
        "How should the fake files be chosen? There are {} kinds.",
        KINDS.len()
    );
    println!("   1 = random ones, in their usual places");
    println!("   2 = random ones, hidden in random places with random names");
    println!("   3 = advanced: I'll choose which ones and where they go");
    let usual_answer = match old_style {
        "hidden" => "2",
        "custom" => "3",
        _ => "1",
    };
    let style = loop {
        let mut answer = ask(&format!("   Choose [{usual_answer}]: "))?;
        if answer.is_empty() {
            answer = usual_answer.to_string();
        }
        match answer.as_str() {
            "1" => break "usual",
            "2" => break "hidden",
            "3" => break "custom",
            _ => println!("   Type 1, 2 or 3."),
        }
    };

    let wanted = if style == "custom" {
        choose_by_hand(&user, old)?
    } else {
        let usual_count = if old.is_empty() { 5 } else { old.len() };
        let count = loop {
            let answer = ask(&format!(
                "   How many? (1 to {}) [{usual_count}]: ",
                KINDS.len()
            ))?;
            if answer.is_empty() {
                break usual_count;
            }
            match answer.parse::<usize>() {
                Ok(n) if (1..=KINDS.len()).contains(&n) => break n,
                _ => println!("   Pick a number from 1 to {}.", KINDS.len()),
            }
        };
        // Same style as before: keep what you have and just add or remove.
        // Different style: start again.
        let keep = if style == old_style {
            old.to_vec()
        } else {
            Vec::new()
        };
        let available = baits::candidates(&user.home, style == "hidden", old);
        baits::pick(keep, count, available, &mut baits::random_below)
    };

    println!();
    let planted =
        baits::apply(&user, old, wanted).map_err(|e| format!("couldn't make the files: {e}"))?;
    Ok((style.to_string(), planted))
}

/// Advanced mode: you pick each file and where it goes.
fn choose_by_hand(user: &baits::User, old: &[Bait]) -> Result<Vec<Bait>, String> {
    println!();
    for (number, kind) in KINDS.iter().enumerate() {
        println!("   {:>2}. {}", number + 1, kind.about);
    }
    let numbers = loop {
        let answer = ask("   Type the numbers you want, like 1 4 7: ")?;
        let parsed: Option<Vec<usize>> = answer
            .split([' ', ','])
            .filter(|word| !word.is_empty())
            .map(|word| word.parse().ok().filter(|n| (1..=KINDS.len()).contains(n)))
            .collect();
        match parsed {
            Some(mut numbers) if !numbers.is_empty() => {
                numbers.sort();
                numbers.dedup();
                break numbers;
            }
            _ => println!("   Use numbers from 1 to {}.", KINDS.len()),
        }
    };

    println!("\n   Now where they go. Press Enter to accept the place shown.");
    let mut chosen: Vec<Bait> = Vec::new();
    for number in numbers {
        let kind = &KINDS[number - 1];
        let suggested = old
            .iter()
            .find(|b| b.kind == kind.id)
            .map(|b| b.path.clone())
            .unwrap_or_else(|| user.home.join(kind.usual).display().to_string());
        loop {
            let mut answer = ask(&format!("   {} [{suggested}]: ", kind.about))?;
            if answer.is_empty() {
                answer = suggested.clone();
            }
            let Some(path) = baits::custom_path(&user.home, &answer) else {
                println!("   It has to be a file inside your home folder.");
                continue;
            };
            let shown = path.display().to_string();
            let ours = old.iter().any(|b| b.path == shown);
            if (baits::is_taken(&path) && !ours) || chosen.iter().any(|b| b.path == shown) {
                println!("   There's already a file there. Pick another name.");
                continue;
            }
            chosen.push(Bait {
                kind: kind.id.to_string(),
                path: shown,
            });
            break;
        }
    }
    Ok(chosen)
}

fn change_baits() -> Result<(), String> {
    let mut config = load_settings()?;
    let (style, baits) = choose_baits(&config.baits, &config.style)?;
    config.style = style;
    config.baits = baits;
    config
        .save()
        .map_err(|e| format!("couldn't save the settings: {e}"))?;
    println!("\nDone. If 'laocoon watch' is running, stop it (Ctrl+C) and start it again.");
    autostart::restart_if_running();
    Ok(())
}

/// Asks how strict to be when time runs out. Returns a level from 1 to 4.
/// Each level does everything the one before it does, and more.
fn choose_severity() -> Result<u8, String> {
    println!("How severe should it be if time runs out?");
    println!("   1 = low:     freeze the program");
    println!("   2 = medium:  kill the program");
    println!("   3 = high:    kill the program and the script that ran it");
    println!("   4 = maximum: all that, and if they got in over SSH, cut them off");
    loop {
        match ask("   Choose [1]: ")?.as_str() {
            "" | "1" => return Ok(1),
            "2" => return Ok(2),
            "3" => return Ok(3),
            "4" => return Ok(4),
            _ => println!("   Type 1, 2, 3 or 4."),
        }
    }
}

fn change_severity() -> Result<(), String> {
    let mut config = load_settings()?;
    let level = choose_severity()?;
    config.kill = level >= 2;
    config.kill_scripts = level >= 3;
    config.cut_off = level >= 4;
    config
        .save()
        .map_err(|e| format!("couldn't save the settings: {e}"))?;
    println!("\nDone. If 'laocoon watch' is running, stop it (Ctrl+C) and start it again.");
    autostart::restart_if_running();
    Ok(())
}

fn setup() -> Result<(), String> {
    println!("\nWelcome to Laocoon! A few quick questions.\n");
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
    print!("3. ");
    let level = choose_severity()?;

    // 4. Discord
    let webhook = loop {
        let answer = ask("4. Discord webhook link for alerts (press Enter to skip): ")?;
        if answer.is_empty() || alert::is_discord_webhook(&answer) {
            break answer;
        }
        println!("   That isn't a Discord webhook link.");
    };

    // 5. The fake files
    print!("5. ");
    let (old_baits, old_style) = old.map(|c| (c.baits, c.style)).unwrap_or_default();
    let (style, baits) = choose_baits(&old_baits, &old_style)?;

    let config = Config {
        password_hash: password::hash(&password)?,
        seconds,
        kill: level >= 2,
        kill_scripts: level >= 3,
        cut_off: level >= 4,
        webhook,
        style,
        baits,
    };
    config
        .save()
        .map_err(|e| format!("couldn't save the settings: {e}"))?;

    println!("\nAll set! Start guarding now with:      sudo laocoon watch");
    println!("Or have it start by itself with:       sudo laocoon autostart on\n");
    autostart::restart_if_running();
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
    autostart::off();
    freeze::release_all();
    freeze::remove();
    std::fs::remove_file(config::PATH).ok();
    println!("Removed. To delete the program too:  sudo rm /usr/local/bin/laocoon");
    Ok(())
}
