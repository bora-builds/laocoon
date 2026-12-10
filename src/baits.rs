// The fake files. Everything in them is made up.

use std::fs;
use std::io::Write;
use std::os::unix::fs::{fchown, lchown, DirBuilderExt, OpenOptionsExt};
use std::path::PathBuf;

const BAITS: [(&str, &str); 3] = [
    (
        "passwords.txt",
        "email: john.smith@example.com / Summer2024!\nbank: jsmith / Tr0ub4dor&3\n",
    ),
    (
        ".ssh/id_rsa_backup",
        "-----BEGIN OPENSSH PRIVATE KEY-----\nthisIsNotARealKeyItIsATrap\n-----END OPENSSH PRIVATE KEY-----\n",
    ),
    (
        ".aws/credentials.bak",
        "[default]\naws_access_key_id = AKIAIOSFODNN7EXAMPLE\naws_secret_access_key = wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY\n",
    ),
];

pub struct User {
    pub home: PathBuf,
    pub uid: u32,
    pub gid: u32,
}

/// We run with sudo, but the fake files belong in *your* home folder, not
/// root's. sudo tells us who you are in SUDO_USER.
pub fn real_user() -> User {
    let name = std::env::var("SUDO_USER").unwrap_or_else(|_| "root".to_string());
    let list = fs::read_to_string("/etc/passwd").unwrap_or_default();
    for line in list.lines() {
        // name:x:uid:gid:description:home:shell
        let part: Vec<&str> = line.split(':').collect();
        if part.len() >= 6 && part[0] == name {
            return User {
                home: PathBuf::from(part[5]),
                uid: part[2].parse().unwrap_or(0),
                gid: part[3].parse().unwrap_or(0),
            };
        }
    }
    User {
        home: PathBuf::from("/root"),
        uid: 0,
        gid: 0,
    }
}

/// Makes the fake files and returns where they are. It never touches a file
/// that was already there, unless we made it last time.
pub fn plant(user: &User, ours: &[String]) -> std::io::Result<Vec<String>> {
    let mut planted = Vec::new();
    for (name, contents) in BAITS {
        let path = user.home.join(name);
        let shown = path.display().to_string();

        if path.exists() {
            if ours.contains(&shown) {
                println!("  already there: {shown}");
                planted.push(shown);
            } else {
                println!("  skipped (you have a real file there): {shown}");
            }
            continue;
        }

        if let Some(folder) = path.parent() {
            if !folder.exists() {
                fs::DirBuilder::new().mode(0o700).create(folder)?;
                lchown(folder, Some(user.uid), Some(user.gid))?;
            }
        }

        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)?;
        file.write_all(contents.as_bytes())?;
        // Give it to you. We change the file we just opened, not whatever is
        // at that path now, so nobody can swap in a link to a system file.
        fchown(&file, Some(user.uid), Some(user.gid))?;
        println!("  made: {shown}");
        planted.push(shown);
    }
    Ok(planted)
}

pub fn remove(baits: &[String]) {
    for bait in baits {
        fs::remove_file(bait).ok();
    }
}
