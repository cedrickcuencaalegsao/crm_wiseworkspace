use std::sync::OnceLock;

use argon2::password_hash::{PasswordHash, PasswordHasher, SaltString};
use argon2::{Argon2, PasswordVerifier as _};

use crate::application::ports::PasswordVerifier;

#[derive(Clone, Copy, Debug, Default)]
pub struct Argon2Verifier;

impl PasswordVerifier for Argon2Verifier {
    fn verify(
        &self,
        password: String,
        encoded_hash: String,
    ) -> impl std::future::Future<Output = bool> + Send {
        async move {
            tokio::task::spawn_blocking(move || password_matches(&password, &encoded_hash))
                .await
                .unwrap_or(false)
        }
    }

    fn dummy_encoded_hash(&self) -> String {
        dummy_hash().to_owned()
    }
}

fn password_matches(password: &str, encoded_hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(encoded_hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

fn dummy_hash() -> &'static str {
    static DUMMY: OnceLock<String> = OnceLock::new();
    DUMMY.get_or_init(|| {
        let salt = SaltString::from_b64("c2VlZHNhbHRmb3J3aXplZGV2").expect("dummy salt");
        Argon2::default()
            .hash_password(b"dummy-login-timing", &salt)
            .expect("dummy hash")
            .to_string()
    })
}
