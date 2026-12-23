//! Autentikasi admin: argon2 untuk password, HMAC-SHA256 untuk session token.

use argon2::password_hash::{phc::PasswordHash, PasswordHasher, PasswordVerifier};
use argon2::Argon2;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::time::{SystemTime, UNIX_EPOCH};

type HmacSha256 = Hmac<Sha256>;

const TOKEN_TTL_SECS: u64 = 7 * 24 * 3600; // 7 hari

pub fn hash_password(password: &str) -> anyhow::Result<String> {
    // argon2 0.6: generate salt internal (getrandom), hash_password satu argumen.
    let hash = Argon2::default().hash_password(password.as_bytes())?;
    Ok(hash.to_string())
}

/// Hash argon2 dari password acak, dipakai untuk menahan waktu respons saat
/// username tidak ada (mencegah enumerasi username lewat timing).
pub const DUMMY_HASH: &str = "$argon2id$v=19$m=19456,t=2,p=1$NTZlNjE1NjY2MTYyNjQ2NjY$xNf3t2T2T0Z9u3P1oQeFyA";

pub fn verify_password(password: &str, hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TokenClaims {
    pub sub: i64,
    pub exp: u64,
}

pub fn create_token(secret: &str, admin_id: i64) -> anyhow::Result<String> {
    let exp = SystemTime::now()
        .duration_since(UNIX_EPOCH)?
        .as_secs()
        + TOKEN_TTL_SECS;
    let claims = TokenClaims {
        sub: admin_id,
        exp,
    };
    let payload = serde_json::to_string(&claims)?;
    let encoded = URL_SAFE_NO_PAD.encode(payload.as_bytes());
    let sig = sign(secret, &encoded)?;
    Ok(format!("{encoded}.{sig}"))
}

pub fn verify_token(secret: &str, token: &str) -> Option<i64> {
    let (payload, sig) = token.rsplit_once('.')?;
    if sign(secret, payload).ok()? != sig {
        return None;
    }
    let bytes = URL_SAFE_NO_PAD.decode(payload).ok()?;
    let claims: TokenClaims = serde_json::from_slice(&bytes).ok()?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
    if claims.exp < now {
        return None;
    }
    Some(claims.sub)
}

fn sign(secret: &str, data: &str) -> anyhow::Result<String> {
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes())?;
    mac.update(data.as_bytes());
    Ok(URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_roundtrip() {
        let h = hash_password("rahasia123").unwrap();
        assert!(verify_password("rahasia123", &h));
        assert!(!verify_password("salah", &h));
    }

    #[test]
    fn token_roundtrip() {
        let secret = "test-secret";
        let t = create_token(secret, 42).unwrap();
        assert_eq!(verify_token(secret, &t), Some(42));
        assert_eq!(verify_token(secret, &format!("{}x", t)), None);
        assert_eq!(verify_token("secret-lain", &t), None);
    }
}
