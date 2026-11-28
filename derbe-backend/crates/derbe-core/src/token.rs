use rand::RngExt;
use sha2::{Digest, Sha256};

/// A new random token for a link: 32 bytes as 64 hex characters.
pub fn new_token() -> String {
    hex::encode(rand::rng().random::<[u8; 32]>())
}

/// What we store and look up instead of the token itself.
pub fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_token_returns_different_tokens() {
        let token1 = new_token();
        let token2 = new_token();

        assert_ne!(token1, token2);
    }

    #[test]
    fn hash_token_is_stable_and_differs_from_the_token() {
        let token = new_token();
        assert_eq!(hash_token(&token), hash_token(&token));
        assert_ne!(hash_token(&token), token);
        assert_eq!(hash_token(&token).len(), 64);
    }
}
