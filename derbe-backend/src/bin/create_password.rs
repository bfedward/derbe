use std::io::{self, BufRead};

/// Prints the bcrypt hash of a password read from standard input, for creating an
/// account by hand. Run it without the password appearing on screen or in shell history:
/// `read -rs P && printf '%s' "$P" | cargo run --bin create_password; unset P`
fn main() {
    let mut password = String::new();
    io::stdin()
        .lock()
        .read_line(&mut password)
        .expect("a password on standard input");
    let password = password.trim_end_matches(['\r', '\n']);
    // bcrypt only uses the first 72 bytes.
    assert!(
        (12..=72).contains(&password.len()),
        "use 12 to 72 characters"
    );
    println!("{}", pwhash::bcrypt::hash(password).expect("bcrypt hash"));
}
