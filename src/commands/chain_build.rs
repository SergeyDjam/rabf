//! `rabf chain_build PROJECTS...` — последовательные сборки с ожиданием результата.

use crate::api::{project, ApiClient};
use crate::commands::build::{self, BuildOptions};
use crate::config::{read_ini, AbfConfig};
use crate::error::Error;
use serde_json::Value;
use std::thread;
use std::time::Duration;

pub struct ChainOptions {
    pub projects: Vec<String>,
    pub options: BuildOptions,
    pub timeout: u64,
}

pub fn run(config: &AbfConfig, chain: ChainOptions) -> Result<(), Error> {
    let client = ApiClient::new(config.clone())?;
    let mut extra: Vec<i64> = chain.options.build_lists.clone();

    for project_name in chain.projects {
        let mut opts = chain.options.clone();
        opts.project = Some(project_name.clone());
        opts.build_lists = extra.clone();
        build::run(config, opts)?;

        let (owner, name) = project::split_name(config, Some(&project_name))?;
        let key = format!("{}/{}", owner, name);
        let ids = last_ids(&key)?;
        for id in ids {
            let status = wait_for(&client, id, chain.timeout)?;
            println!("Build {} finished: {}", id, status);
            if is_failure(&status) {
                return Err(Error::Api(format!("build {} failed: {}", id, status)));
            }
            extra.push(id);
        }
    }
    Ok(())
}

fn last_ids(project: &str) -> Result<Vec<i64>, Error> {
    let path = AbfConfig::projects_path()?;
    let sections = read_ini(&path)?;
    let value = sections
        .get(project)
        .and_then(|s| s.get("last_build_ids"))
        .cloned()
        .unwrap_or_default();
    Ok(value
        .split(',')
        .filter_map(|s| s.trim().parse::<i64>().ok())
        .collect())
}

fn wait_for(client: &ApiClient, id: i64, timeout: u64) -> Result<String, Error> {
    loop {
        let json = client.get_json(&format!("/api/v1/build_lists/{}.json", id), &[])?;
        let status = json
            .get("build_list")
            .and_then(|b| b.get("status"))
            .and_then(Value::as_i64)
            .unwrap_or(-1);
        let text = status_text(status).to_string();
        if is_final(status) {
            return Ok(text);
        }
        thread::sleep(Duration::from_secs(timeout.max(1)));
    }
}

fn status_text(status: i64) -> &'static str {
    match status {
        0 => "build complete",
        1 => "platform not found",
        2 => "platform pending",
        3 => "project not found",
        4 => "project version not found",
        6 => "project source error",
        555 => "dependencies error",
        666 => "build error",
        777 => "packages fail",
        2000 => "build pending",
        3000 => "build started",
        4000 => "waiting for response",
        5000 => "build canceled",
        6000 => "build has been published",
        8000 => "publishing error",
        9000 => "publishing rejected",
        _ => "unknown",
    }
}

fn is_final(status: i64) -> bool {
    matches!(
        status,
        1 | 2 | 3 | 4 | 666 | 5000 | 6000 | 8000 | 9000 | 12000 | 14000
    )
}

fn is_failure(status: &str) -> bool {
    matches!(
        status,
        "platform not found"
            | "project not found"
            | "project version not found"
            | "project source error"
            | "dependencies error"
            | "build error"
            | "packages fail"
            | "build canceled"
            | "publishing error"
            | "publishing rejected"
    )
}
