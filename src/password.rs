// The password is never saved. We save a "hash" of it: a scrambled version
// that can check a guess but can't be turned back into the password.

use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use std::io::Read;

pub fn hash(password: &str) -> Result<String, String> {
    // A "salt" is some random bytes, so two people with the same password
    // still get different hashes.
    let mut random = [0u8; 16];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut random))
        .map_err(|e| format!("couldn't get random bytes: {e}"))?;
    let salt = SaltString::encode_b64(&random).map_err(|e| e.to_string())?;

    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| e.to_string())
}

pub fn check(guess: &str, saved: &str) -> bool {
    match PasswordHash::new(saved) {
        Ok(parsed) => Argon2::default()
            .verify_password(guess.as_bytes(), &parsed)
            .is_ok(),
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_right_password_works() {
        let saved = hash("correct horse").unwrap();
        assert!(check("correct horse", &saved));
        assert!(!check("trojan horse", &saved));
        assert!(!saved.contains("correct horse"));
    }
}
