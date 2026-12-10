// The settings file. It's plain text, one "name=value" per line, and only
// root can read it.

use crate::baits::Bait;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

pub const PATH: &str = "/etc/laocoon.conf";

pub struct Config {
    pub password_hash: String,
    pub seconds: u64,
    pub kill: bool,
    /// Also kill the script that ran the caught program.
    pub kill_scripts: bool,
    /// If it came in from another computer, kill that whole connection.
    pub cut_off: bool,
    pub webhook: String,
    /// How the baits were chosen: "usual", "hidden" or "custom".
    pub style: String,
    pub baits: Vec<Bait>,
}

impl Config {
    pub fn to_text(&self) -> String {
        let mut text = format!(
            "password={}\nseconds={}\nkill={}\nkillscripts={}\ncutoff={}\nwebhook={}\nstyle={}\n",
            self.password_hash,
            self.seconds,
            self.kill,
            self.kill_scripts,
            self.cut_off,
            self.webhook,
            self.style
        );
        for bait in &self.baits {
            text.push_str(&format!("bait={}|{}\n", bait.kind, bait.path));
        }
        text
    }

    pub fn from_text(text: &str) -> Option<Config> {
        let mut config = Config {
            password_hash: String::new(),
            seconds: 10,
            kill: false,
            kill_scripts: false,
            cut_off: false,
            webhook: String::new(),
            style: "usual".to_string(),
            baits: Vec::new(),
        };
        for line in text.lines() {
            let Some((name, value)) = line.split_once('=') else {
                continue;
            };
            match name {
                "password" => config.password_hash = value.to_string(),
                "seconds" => config.seconds = value.parse().ok()?,
                "kill" => config.kill = value == "true",
                "killscripts" => config.kill_scripts = value == "true",
                "cutoff" => config.cut_off = value == "true",
                "webhook" => config.webhook = value.to_string(),
                "style" => config.style = value.to_string(),
                "bait" => {
                    // "kind|path". The first version only saved the path.
                    let (kind, path) = value.split_once('|').unwrap_or(("", value));
                    config.baits.push(Bait {
                        kind: kind.to_string(),
                        path: path.to_string(),
                    });
                }
                _ => {}
            }
        }
        if config.password_hash.is_empty() {
            return None;
        }
        Some(config)
    }

    pub fn load() -> Option<Config> {
        Config::from_text(&fs::read_to_string(PATH).ok()?)
    }

    pub fn save(&self) -> std::io::Result<()> {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(PATH)?;
        file.set_permissions(fs::Permissions::from_mode(0o600))?;
        file.write_all(self.to_text().as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_being_saved_and_loaded() {
        let config = Config {
            password_hash: "$argon2id$v=19$abc".to_string(),
            seconds: 15,
            kill: true,
            kill_scripts: true,
            cut_off: true,
            webhook: String::new(),
            style: "hidden".to_string(),
            baits: vec![Bait {
                kind: "passwords".to_string(),
                path: "/home/me/passwords.txt".to_string(),
            }],
        };
        let loaded = Config::from_text(&config.to_text()).unwrap();
        assert_eq!(loaded.password_hash, config.password_hash);
        assert_eq!(loaded.seconds, 15);
        assert!(loaded.kill);
        assert!(loaded.kill_scripts);
        assert!(loaded.cut_off);
        assert_eq!(loaded.style, "hidden");
        assert_eq!(loaded.baits, config.baits);
    }

    #[test]
    fn a_file_without_a_password_is_rejected() {
        assert!(Config::from_text("seconds=10\n").is_none());
    }
}
