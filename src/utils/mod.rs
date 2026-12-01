pub mod files;
pub mod hash;

pub use files::{human2bytes, is_text_file};
pub use hash::{compute_sha1, hash_str};
