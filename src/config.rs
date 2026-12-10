// The settings file. It's plain text, one "name=value" per line, and only
// root can read it.

use std::fs;
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

pub const PATH: &str = "/etc/laocoon.conf";

pub struct Config {
    pub password_hash: String,
    pub seconds: u64,
    pub kill: bool,
    pub webhook: String,
    pub baits: Vec<String>,
}

impl Config {
    pub fn to_text(&self) -> String {
        let mut text = format!(
            "password={}\nseconds={}\nkill={}\nwebhook={}\n",
            self.password_hash, self.seconds, self.kill, self.webhook
        );
        for bait in &self.baits {
            text.push_str(&format!("bait={bait}\n"));
        }
        text
    }

    pub fn from_text(text: &str) -> Option<Config> {
        let mut config = Config {
            password_hash: String::new(),
            seconds: 10,
            kill: false,
            webhook: String::new(),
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
                "webhook" => config.webhook = value.to_string(),
                "bait" => config.baits.push(value.to_string()),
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
            webhook: String::new(),
            baits: vec!["/home/me/passwords.txt".to_string()],
        };
        let loaded = Config::from_text(&config.to_text()).unwrap();
        assert_eq!(loaded.password_hash, config.password_hash);
        assert_eq!(loaded.seconds, 15);
        assert!(loaded.kill);
        assert_eq!(loaded.baits, config.baits);
    }

    #[test]
    fn a_file_without_a_password_is_rejected() {
        assert!(Config::from_text("seconds=10\n").is_none());
    }
}
