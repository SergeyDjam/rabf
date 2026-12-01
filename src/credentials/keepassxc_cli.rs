//! Получение секрета через официальную утилиту `keepassxc-cli`.
//! Требуется установленный KeePassXC (команда `keepassxc-cli` в PATH).

use crate::error::Error;
use std::io::Write;
use std::process::{Command, Stdio};

pub fn get_password(
    db_path: &str,
    password: &str,
    entry_title: &str,
    field: &str,
) -> Result<String, Error> {
    let mut child = Command::new("keepassxc-cli")
        .arg("show")
        .arg("-s")
        .arg("-a")
        .arg(field)
        .arg(db_path)
        .arg(entry_title)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| Error::Credential(format!("failed to run keepassxc-cli: {}", e)))?;

    if let Some(stdin) = child.stdin.as_mut() {
        writeln!(stdin, "{}", password)
            .map_err(|e| Error::Credential(format!("failed to send KeePassXC password: {}", e)))?;
    }

    let output = child
        .wait_with_output()
        .map_err(|e| Error::Credential(format!("failed to wait for keepassxc-cli: {}", e)))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(Error::Credential(format!(
            "keepassxc-cli failed: {}",
            stderr.trim()
        )));
    }

    let value = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if value.is_empty() {
        Err(Error::Credential(format!(
            "field '{}' not found in KeePassXC entry '{}'",
            field, entry_title
        )))
    } else {
        Ok(value)
    }
}
