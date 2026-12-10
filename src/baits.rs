// The fake files. Everything in them is made up.

use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::{fchown, lchown, DirBuilderExt, OpenOptionsExt};
use std::path::{Component, Path, PathBuf};

/// One sort of fake file we know how to make.
pub struct Kind {
    pub id: &'static str,
    pub about: &'static str,
    pub usual: &'static str, // where it normally goes, inside your home folder
    pub contents: &'static str,
}

pub const KINDS: [Kind; 10] = [
    Kind {
        id: "passwords",
        about: "a password list",
        usual: "passwords.txt",
        contents: "email: john.smith@example.com / Summer2024!\nbank: jsmith / Tr0ub4dor&3\n",
    },
    Kind {
        id: "ssh",
        about: "an SSH key (logs into servers)",
        usual: ".ssh/id_rsa_backup",
        contents: "-----BEGIN OPENSSH PRIVATE KEY-----\nthisIsNotARealKeyItIsATrap\n-----END OPENSSH PRIVATE KEY-----\n",
    },
    Kind {
        id: "aws",
        about: "Amazon cloud keys",
        usual: ".aws/credentials.bak",
        contents: "[default]\naws_access_key_id = AKIAIOSFODNN7EXAMPLE\naws_secret_access_key = wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY\n",
    },
    Kind {
        id: "bank",
        about: "bank details",
        usual: "Documents/bank_details.txt",
        contents: "Sort code: 00-00-00\nAccount: 00000000\nOnline banking PIN: 4921\n",
    },
    Kind {
        id: "wallet",
        about: "a crypto wallet recovery phrase",
        usual: "Documents/wallet_recovery_phrase.txt",
        contents: "apple river candle orbit velvet tiger lemon harbor window pencil meadow rocket\n",
    },
    Kind {
        id: "codes",
        about: "two-step login backup codes",
        usual: "Documents/2fa_backup_codes.txt",
        contents: "1. 4821-9930\n2. 1174-6025\n3. 9053-2281\n",
    },
    Kind {
        id: "env",
        about: "a developer's secrets file",
        usual: ".env.backup",
        contents: "DATABASE_PASSWORD=not-a-real-password\nSECRET_KEY=this-is-a-trap\n",
    },
    Kind {
        id: "git",
        about: "a saved Git password",
        usual: ".git-credentials.bak",
        contents: "https://jsmith:not-a-real-password@git.example.com\n",
    },
    Kind {
        id: "kube",
        about: "a server cluster login",
        usual: ".kube/config.bak",
        contents: "apiVersion: v1\nusers:\n- name: admin\n  user:\n    password: not-a-real-password\n",
    },
    Kind {
        id: "vpn",
        about: "a VPN login",
        usual: "Documents/vpn_login.txt",
        contents: "server: vpn.example.com\nuser: jsmith\npassword: Winter2025!\n",
    },
];

/// A fake file that has been (or is about to be) made.
#[derive(Clone, Debug, PartialEq)]
pub struct Bait {
    pub kind: String,
    pub path: String,
}

// For "hidden" mode: folders a bait might end up in, and bits added to names.
const HIDING_PLACES: [&str; 7] = [
    "",
    "Documents",
    "Downloads",
    "Desktop",
    "Pictures",
    ".config",
    ".local/share",
];
const NAME_ENDINGS: [&str; 6] = ["_old", "_backup", "_copy", "_2024", "_2025", "_new"];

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

/// A random number from 0 up to (but not including) `limit`.
pub fn random_below(limit: usize) -> usize {
    let mut bytes = [0u8; 8];
    fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut bytes))
        .expect("couldn't read /dev/urandom");
    (u64::from_ne_bytes(bytes) % limit as u64) as usize
}

/// Is there anything at this path? (Doesn't open it, so it can't set off the
/// trap.)
pub fn is_taken(path: &Path) -> bool {
    path.symlink_metadata().is_ok()
}

fn is_one_of(path: &str, baits: &[Bait]) -> bool {
    baits.iter().any(|b| b.path == path)
}

/// A random folder and a slightly changed name.
fn hiding_path(home: &Path, kind: &Kind) -> PathBuf {
    let usual_name = kind.usual.rsplit('/').next().unwrap_or(kind.usual);
    let ending = NAME_ENDINGS[random_below(NAME_ENDINGS.len())];
    // "bank_details.txt" becomes something like "bank_details_old.txt"
    let name = match usual_name.rfind('.') {
        Some(dot) if dot > 0 => {
            format!("{}{ending}{}", &usual_name[..dot], &usual_name[dot..])
        }
        _ => format!("{usual_name}{ending}"),
    };
    let folder = HIDING_PLACES[random_below(HIDING_PLACES.len())];
    home.join(folder).join(name)
}

/// Every bait we could make right now. Places where you already have a file of
/// your own are left out.
pub fn candidates(home: &Path, hidden: bool, ours: &[Bait]) -> Vec<Bait> {
    KINDS
        .iter()
        .filter_map(|kind| {
            let path = if hidden {
                hiding_path(home, kind)
            } else {
                home.join(kind.usual)
            };
            let shown = path.display().to_string();
            if is_taken(&path) && !is_one_of(&shown, ours) {
                return None;
            }
            Some(Bait {
                kind: kind.id.to_string(),
                path: shown,
            })
        })
        .collect()
}

/// Gets to exactly `wanted` baits: if you have too many it drops random ones,
/// and if you have too few it adds random new ones.
pub fn pick(
    mut current: Vec<Bait>,
    wanted: usize,
    mut available: Vec<Bait>,
    random: &mut impl FnMut(usize) -> usize,
) -> Vec<Bait> {
    while current.len() > wanted {
        current.remove(random(current.len()));
    }
    available.retain(|new| !current.iter().any(|old| old.kind == new.kind));
    while current.len() < wanted && !available.is_empty() {
        current.push(available.remove(random(available.len())));
    }
    current
}

/// Turns what someone typed into a full path. Only places inside the home
/// folder are allowed.
pub fn custom_path(home: &Path, typed: &str) -> Option<PathBuf> {
    if typed.is_empty() || typed.ends_with('/') || typed.chars().any(char::is_control) {
        return None;
    }
    let typed = typed.strip_prefix("~/").unwrap_or(typed);
    // join() keeps a full path as it is, and adds a short one to the home folder.
    let path = home.join(typed);
    let sneaky = path.components().any(|c| c == Component::ParentDir);
    if sneaky || path == home || !path.starts_with(home) {
        return None;
    }
    Some(path)
}

/// Makes the folder (and any above it that are missing), owned by you.
fn make_folders(folder: &Path, user: &User) -> std::io::Result<()> {
    let missing: Vec<&Path> = folder.ancestors().take_while(|f| !f.exists()).collect();
    for folder in missing.into_iter().rev() {
        fs::DirBuilder::new().mode(0o700).create(folder)?;
        lchown(folder, Some(user.uid), Some(user.gid))?;
    }
    Ok(())
}

/// Deletes old baits that aren't wanted any more and makes the new ones. It
/// never touches a file of your own. Returns the baits that now exist.
pub fn apply(user: &User, old: &[Bait], wanted: Vec<Bait>) -> std::io::Result<Vec<Bait>> {
    for bait in old {
        if !is_one_of(&bait.path, &wanted) && fs::remove_file(&bait.path).is_ok() {
            println!("  removed: {}", bait.path);
        }
    }

    let mut planted = Vec::new();
    for bait in wanted {
        let path = PathBuf::from(&bait.path);
        if is_taken(&path) {
            if is_one_of(&bait.path, old) {
                println!("  kept:    {}", bait.path);
                planted.push(bait);
            } else {
                println!("  skipped (you have a real file there): {}", bait.path);
            }
            continue;
        }
        let Some(kind) = KINDS.iter().find(|k| k.id == bait.kind) else {
            continue;
        };

        if let Some(folder) = path.parent() {
            make_folders(folder, user)?;
        }
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)?;
        file.write_all(kind.contents.as_bytes())?;
        // Give it to you. We change the file we just opened, not whatever is
        // at that path now, so nobody can swap in a link to a system file.
        fchown(&file, Some(user.uid), Some(user.gid))?;
        println!("  made:    {}", bait.path);
        planted.push(bait);
    }
    Ok(planted)
}

pub fn remove(baits: &[Bait]) {
    for bait in baits {
        fs::remove_file(&bait.path).ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Vec<Bait> {
        candidates(Path::new("/nowhere"), false, &[])
    }

    #[test]
    fn picks_the_number_you_ask_for_without_repeats() {
        let chosen = pick(Vec::new(), 5, all(), &mut random_below);
        assert_eq!(chosen.len(), 5);
        for bait in &chosen {
            assert_eq!(chosen.iter().filter(|b| b.kind == bait.kind).count(), 1);
        }
    }

    #[test]
    fn going_down_only_removes_and_going_up_only_adds() {
        let five = pick(Vec::new(), 5, all(), &mut random_below);
        let four = pick(five.clone(), 4, all(), &mut random_below);
        assert_eq!(four.len(), 4);
        assert!(four.iter().all(|b| five.contains(b)));

        let seven = pick(four.clone(), 7, all(), &mut random_below);
        assert_eq!(seven.len(), 7);
        assert!(four.iter().all(|b| seven.contains(b)));
    }

    #[test]
    fn custom_places_must_be_inside_home() {
        let home = Path::new("/home/me");
        let inside = Some(PathBuf::from("/home/me/stuff/keys.txt"));
        assert_eq!(custom_path(home, "stuff/keys.txt"), inside);
        assert_eq!(custom_path(home, "~/stuff/keys.txt"), inside);
        assert_eq!(custom_path(home, "/home/me/stuff/keys.txt"), inside);
        assert_eq!(custom_path(home, "/etc/passwd"), None);
        assert_eq!(custom_path(home, "../other/keys.txt"), None);
        assert_eq!(custom_path(home, "stuff/"), None);
    }
}
