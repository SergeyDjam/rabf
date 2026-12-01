pub mod repo;

use crate::error::Error;
use std::path::Path;
use std::process::Command;

/// Выполнить `git` и вернуть stdout.
pub fn git_output(args: &[&str], dir: &Path) -> Result<String, Error> {
    let output = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .map_err(|e| Error::Git(format!("failed to run git: {}", e)))?;
    if !output.status.success() {
        return Err(Error::Git(format!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// Выполнить `git` в указанной директории (эталонный клиент использует git CLI).
pub fn git_command(args: &[&str], dir: &Path) -> Result<(), Error> {
    let status = Command::new("git")
        .args(args)
        .current_dir(dir)
        .status()
        .map_err(|e| Error::Git(format!("failed to run git: {}", e)))?;
    if !status.success() {
        return Err(Error::Git(format!(
            "git {} failed with {}",
            args.join(" "),
            status
        )));
    }
    Ok(())
}
