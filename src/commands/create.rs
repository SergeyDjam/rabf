//! `rabf create SRPM [OWNER]` — импорт SRPM в новый проект ABF.

use crate::commands::projects::{self, CreateOptions};
use crate::config::AbfConfig;
use crate::error::Error;
use std::path::PathBuf;
use std::process::Command;

pub struct CreateFromSrpmOptions {
    pub srpm: String,
    pub owner: Option<String>,
    pub branches: Vec<String>,
    pub no_def_branch: bool,
    pub visibility: String,
}

pub fn run(config: &AbfConfig, options: CreateFromSrpmOptions) -> Result<(), Error> {
    let srpm = PathBuf::from(&options.srpm);
    if !srpm.is_file() {
        return Err(Error::NotFound(format!(
            "SRPM not found: {}",
            srpm.display()
        )));
    }
    let query = |tag: &str| -> Result<String, Error> {
        let output = Command::new("rpm")
            .args(["-qp", "--qf", tag, &options.srpm])
            .output()?;
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    };
    let name = query("%{NAME}")?;
    if name.is_empty() {
        return Err(Error::Config("failed to get name from SRPM".to_string()));
    }
    let description = query("%{SUMMARY}")?;

    let owner = options
        .owner
        .clone()
        .unwrap_or_else(|| config.default_group.clone());
    projects::create_empty(
        config,
        CreateOptions {
            name: name.clone(),
            owner: Some(owner.clone()),
            description: Some(description),
            visibility: options.visibility.clone(),
        },
    )?;

    let rabf = std::env::current_exe()?;
    let temp = std::env::temp_dir().join(format!("rabf-create-{}", std::process::id()));
    std::fs::create_dir_all(&temp)?;
    std::fs::copy(&srpm, temp.join(srpm.file_name().unwrap()))?;

    let project_dir = temp.join(&name);
    Command::new(&rabf)
        .args(["get", &format!("{}/{}", owner, name)])
        .current_dir(&temp)
        .status()?;
    if !project_dir.exists() {
        return Err(Error::Config(
            "failed to clone newly created project".to_string(),
        ));
    }

    let shell = format!(
        "rpm2cpio {} | cpio -id",
        temp.join(srpm.file_name().unwrap()).display()
    );
    Command::new("sh")
        .args(["-c", &shell])
        .current_dir(&project_dir)
        .status()?;

    Command::new(&rabf)
        .args(["put", "--upload-all", "-m", "Imported from SRPM"])
        .current_dir(&project_dir)
        .status()?;
    Command::new("git")
        .args(["push", "-u", "origin", "master"])
        .current_dir(&project_dir)
        .status()?;

    if options.branches.is_empty()
        && !options.no_def_branch
        && !config.default_branch.is_empty()
        && config.default_branch != "master"
    {
        let branch = config.default_branch.clone();
        Command::new("git")
            .args(["checkout", "-b", &branch])
            .current_dir(&project_dir)
            .status()?;
        Command::new("git")
            .args(["push", "origin", &branch])
            .current_dir(&project_dir)
            .status()?;
    } else {
        for branch in &options.branches {
            Command::new("git")
                .args(["checkout", "-b", branch])
                .current_dir(&project_dir)
                .status()?;
            Command::new("git")
                .args(["push", "origin", branch])
                .current_dir(&project_dir)
                .status()?;
        }
    }

    let login = config.get_login()?;
    let _ = projects::update(
        config,
        projects::UpdateOptions {
            project: Some(format!("{}/{}", owner, name)),
            maintainer: Some(login),
            ..Default::default()
        },
    );
    std::fs::remove_dir_all(&temp)?;
    println!("Project {}/{} created from SRPM", owner, name);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_nonexistent_srpm() {
        let config = AbfConfig::default();
        let err = run(
            &config,
            CreateFromSrpmOptions {
                srpm: "/tmp/__missing__.src.rpm".to_string(),
                owner: None,
                branches: vec![],
                no_def_branch: true,
                visibility: "public".to_string(),
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("SRPM not found"));
    }
}
