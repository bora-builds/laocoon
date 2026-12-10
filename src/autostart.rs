// Starting Laocoon automatically when the computer turns on.

use std::fs;
use std::process::Command;

// systemd starts this at boot, and restarts it if it ever crashes.
const SERVICE_FILE: &str = "/etc/systemd/system/laocoon.service";
const SERVICE: &str = "[Unit]
Description=Laocoon, a trap for password stealers

[Service]
ExecStart=/usr/local/bin/laocoon watch --background
Restart=on-failure

[Install]
WantedBy=multi-user.target
";

// The desktop starts this when you log in.
const HELPER_FILE: &str = "/etc/xdg/autostart/laocoon.desktop";
const HELPER: &str = "[Desktop Entry]
Type=Application
Name=Laocoon pop-up
Exec=/usr/local/bin/laocoon popup
NoDisplay=true
";

fn systemctl(args: &[&str]) -> bool {
    Command::new("systemctl")
        .args(args)
        .status()
        .is_ok_and(|status| status.success())
}

pub fn is_running() -> bool {
    systemctl(&["is-active", "--quiet", "laocoon"])
}

/// After changing settings, so the background trap picks them up.
pub fn restart_if_running() {
    if is_running() && systemctl(&["restart", "laocoon"]) {
        println!("Restarted the background trap with the new settings.");
    }
}

pub fn on() -> Result<(), String> {
    let problem = |e| format!("couldn't set up autostart: {e}");
    fs::write(SERVICE_FILE, SERVICE).map_err(problem)?;
    fs::create_dir_all("/etc/xdg/autostart").map_err(problem)?;
    fs::write(HELPER_FILE, HELPER).map_err(problem)?;
    let started = systemctl(&["daemon-reload"])
        && systemctl(&["enable", "--quiet", "laocoon"])
        && systemctl(&["restart", "laocoon"]);
    if !started {
        return Err("couldn't start it. See: journalctl -u laocoon".to_string());
    }
    println!("Done. Laocoon is running, and will start every time the computer does.");
    println!("Log out and back in once, so the pop-up helper starts.");
    Ok(())
}

pub fn off() {
    if fs::metadata(SERVICE_FILE).is_ok() {
        systemctl(&["disable", "--quiet", "--now", "laocoon"]);
        fs::remove_file(SERVICE_FILE).ok();
        fs::remove_file(HELPER_FILE).ok();
        systemctl(&["daemon-reload"]);
    }
}
