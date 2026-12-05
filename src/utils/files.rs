//! Вспомогательные функции для работы с файлами.

use crate::error::Error;
use std::io::Read;
use std::path::Path;

/// Парсер размера из эталонного клиента (`human2bytes`): `10k`, `5MiB`, `1G`.
/// WITHOUT the Python bug: suffix is taken from the matched set.
pub fn human2bytes(value: &str) -> Result<u64, Error> {
    let value = value.trim();
    if value.is_empty() {
        return Err(Error::Config("empty file size".to_string()));
    }

    let split = value
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(value.len());
    let (number, suffix) = value.split_at(split);
    let number: f64 = number
        .parse()
        .map_err(|_| Error::Config(format!("incorrect file size: {}", value)))?;

    let suffix = suffix.trim().to_lowercase();
    let power = match suffix.as_str() {
        "" | "b" | "byte" | "bytes" => 0,
        "k" | "kb" | "kilo" | "ki" | "kib" | "kibi" => 1,
        "m" | "mb" | "mega" | "mi" | "mib" | "mebi" => 2,
        "g" | "gb" | "giga" | "gi" | "gib" | "gibi" => 3,
        "t" | "tb" | "tera" | "ti" | "tib" | "tebi" => 4,
        _ => {
            return Err(Error::Config(format!(
                "incorrect file size suffix: {}",
                suffix
            )))
        }
    };
    let multiplier = 1u64 << (power * 10);
    Ok((number * multiplier as f64) as u64)
}

/// Эквивалент проверки libmagic MIME `text/*` из эталонного клиента.
pub fn is_text_file(path: &Path) -> bool {
    if let Some(ext) = path.extension() {
        let ext = ext.to_string_lossy().to_lowercase();
        if matches!(
            ext.as_str(),
            "txt"
                | "c"
                | "h"
                | "cpp"
                | "cc"
                | "py"
                | "rb"
                | "sh"
                | "spec"
                | "patch"
                | "md"
                | "yml"
                | "yaml"
                | "toml"
                | "cfg"
                | "ini"
                | "po"
                | "pot"
                | "xml"
                | "json"
        ) {
            return true;
        }
    }
    match std::fs::File::open(path) {
        Ok(mut file) => {
            let mut buffer = [0u8; 1024];
            match file.read(&mut buffer) {
                Ok(n) => {
                    let bytes = &buffer[..n];
                    let is_json = matches!(
                        bytes.iter().copied().find(|b| !b.is_ascii_whitespace()),
                        Some(b'{') | Some(b'[')
                    );
                    is_json
                        || bytes.iter().all(|b| {
                            *b == b'\n' || *b == b'\r' || *b == b'\t' || b.is_ascii_graphic()
                        })
                }
                Err(_) => false,
            }
        }
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_human_sizes() {
        assert_eq!(human2bytes("0").unwrap(), 0);
        assert_eq!(human2bytes("10k").unwrap(), 10 * 1024);
        assert_eq!(human2bytes("1MiB").unwrap(), 1024 * 1024);
        assert_eq!(human2bytes("2G").unwrap(), 2 * 1024 * 1024 * 1024);
    }
}
