//! The admin write token: the CSRF secret for the doors that move the wallet.
//!
//! One token per process: 32 bytes from the OS random source, hex-encoded,
//! made when `serve` starts. It lives only in this process's memory. It is
//! never logged, never written to disk and never put in a URL, so a restart
//! makes a new one.
//!
//! The dashboard reads it from `GET /admin/api/csrf` (same-origin only, see
//! `serve::csrf`) and sends it back as the `X-Pistachio-CSRF` header. The plan
//! loop sends it on its own HTTP calls to the admin API.

use std::sync::OnceLock;

/// The request header that carries the token. HTTP header names are
/// case-insensitive; docs write it `X-Pistachio-CSRF`.
pub const HEADER: &str = "x-pistachio-csrf";

static TOKEN: OnceLock<String> = OnceLock::new();

/// This process's token. The first call makes it.
pub fn token() -> &'static str {
    TOKEN.get_or_init(|| {
        use rand::RngCore;
        let mut bytes = [0u8; 32];
        rand::rngs::OsRng.fill_bytes(&mut bytes);
        hex::encode(bytes)
    })
}

/// Whether `candidate` is this process's token. Constant time over the bytes.
pub fn matches(candidate: &str) -> bool {
    use subtle::ConstantTimeEq;
    let expected = token().as_bytes();
    let given = candidate.as_bytes();
    given.len() == expected.len() && bool::from(given.ct_eq(expected))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_is_64_hex_chars_and_stable_in_one_process() {
        let t = token();
        assert_eq!(t.len(), 64);
        assert!(t.bytes().all(|b| b.is_ascii_hexdigit()));
        assert_eq!(t, token());
    }

    #[test]
    fn only_the_exact_token_matches() {
        let t = token().to_string();
        assert!(matches(&t));
        assert!(!matches(""));
        assert!(!matches(&t[..63]));
        assert!(!matches(&format!("{t}0")));
        let mut wrong = t.clone().into_bytes();
        wrong[0] = if wrong[0] == b'0' { b'1' } else { b'0' };
        assert!(!matches(std::str::from_utf8(&wrong).unwrap()));
    }
}
