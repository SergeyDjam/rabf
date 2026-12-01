//! `rabf status` — состояние заданий сборки (эталон: abf.py::status).

use crate::api::ApiClient;
use crate::config::{read_ini, AbfConfig};
use crate::error::Error;
use serde_json::Value;

pub struct StatusOptions {
    pub ids: Vec<String>,
    pub project: Option<String>,
    pub short: bool,
}

pub fn run(config: &AbfConfig, options: StatusOptions) -> Result<(), Error> {
    let ids = if options.ids.is_empty() {
        last_build_ids(options.project.as_deref())?
    } else {
        options.ids
    };
    if ids.is_empty() {
        return Err(Error::Config(
            "Can not find last build IDs. Specify a project name or ID".to_string(),
        ));
    }

    let client = ApiClient::new(config.clone())?;
    for id in ids {
        if !id.chars().all(|c| c.is_ascii_digit()) {
            eprintln!("\"{}\" is not a number", id);
            continue;
        }
        let path = format!("/api/v1/build_lists/{}.json", id);
        let json = client.get_json(&path, &[])?;
        let bl = json
            .get("build_list")
            .ok_or_else(|| Error::Api("response has no 'build_list'".to_string()))?;
        if options.short {
            println!("{}", short_line(bl));
        } else {
            print_long(bl);
        }
    }
    Ok(())
}

fn last_build_ids(project: Option<&str>) -> Result<Vec<String>, Error> {
    let path = AbfConfig::projects_path()?;
    if !path.exists() {
        return Ok(Vec::new());
    }
    let sections = read_ini(&path)?;
    let section = project
        .map(str::to_string)
        .unwrap_or_else(|| "main".to_string());
    let value = sections
        .get(&section)
        .and_then(|s| s.get("last_build_ids"))
        .cloned()
        .unwrap_or_default();
    Ok(value
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect())
}

fn field<'a>(bl: &'a Value, name: &str) -> &'a str {
    bl.get(name).and_then(Value::as_str).unwrap_or("")
}

fn nested_name(bl: &Value, name: &str) -> String {
    bl.get(name)
        .and_then(|v| {
            v.get("fullname")
                .and_then(Value::as_str)
                .or_else(|| v.get("name").and_then(Value::as_str))
        })
        .unwrap_or("")
        .to_string()
}

fn status_string(status: i64) -> &'static str {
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
        2500 => "rerun tests",
        2550 => "rerunning tests",
        3000 => "build started",
        4000 => "waiting for response",
        5000 => "build canceled",
        6000 => "build has been published",
        7000 => "build is being published",
        8000 => "publishing error",
        9000 => "publishing rejected",
        10000 => "build is canceling",
        11000 => "tests failed",
        12000 => "[testing] Build has been published",
        13000 => "[testing] Build is being published",
        14000 => "[testing] Publishing error",
        15000 => "unpermitted architecture",
        _ => "unknown status",
    }
}

fn container_status_string(status: i64) -> &'static str {
    match status {
        4000 => "waiting for request for publishing container",
        6000 => "container has been published",
        7000 => "container is being published",
        8000 => "publishing error",
        _ => "",
    }
}

pub fn short_line(bl: &Value) -> String {
    let id = bl.get("id").map(Value::to_string).unwrap_or_default();
    let status = bl.get("status").and_then(Value::as_i64).unwrap_or(-1);
    format!(
        "{} ({}:{} - {})",
        id,
        nested_name(bl, "project"),
        nested_name(bl, "arch"),
        status_string(status)
    )
}

fn log_url(bl: &Value, file_name: Option<&str>) -> String {
    let logs = match bl.get("logs").and_then(Value::as_array) {
        Some(logs) => logs,
        None => return String::new(),
    };
    for log in logs {
        let matches = match file_name {
            Some(name) => log.get("file_name").and_then(Value::as_str) == Some(name),
            None => true,
        };
        if matches {
            if let Some(url) = log.get("url").and_then(Value::as_str) {
                return format!("{}.log?show=True", url);
            }
        }
    }
    String::new()
}

fn print_long(bl: &Value) {
    let status = bl.get("status").and_then(Value::as_i64).unwrap_or(-1);
    let container = bl
        .get("container_status")
        .and_then(Value::as_i64)
        .unwrap_or(-1);
    let rows = [
        (
            "Buildlist ID:",
            bl.get("id").map(Value::to_string).unwrap_or_default(),
        ),
        ("Project:", nested_name(bl, "project")),
        ("Status:", status_string(status).to_string()),
        ("Container path:", field(bl, "container_path").to_string()),
        (
            "Container status:",
            container_status_string(container).to_string(),
        ),
        ("Build for platform:", nested_name(bl, "build_for_platform")),
        ("Save to repository:", nested_name(bl, "save_to_repository")),
        ("Architecture:", nested_name(bl, "arch")),
        ("Created at:", field(bl, "created_at").to_string()),
        ("Updated at:", field(bl, "updated_at").to_string()),
        ("LOG Url:", log_url(bl, None)),
        ("Chroot Tree:", log_url(bl, Some("chroot-tree.log"))),
    ];
    for (label, value) in rows {
        println!("{:<20}{}", label, value);
    }
    println!();
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn status_codes_are_mapped() {
        assert_eq!(status_string(0), "build complete");
        assert_eq!(status_string(5000), "build canceled");
        assert_eq!(status_string(999), "unknown status");
        assert_eq!(
            container_status_string(6000),
            "container has been published"
        );
    }

    #[test]
    fn short_line_contains_project_arch_and_status() {
        let bl = json!({
            "id": 123,
            "project": {"fullname": "djam/hello"},
            "arch": {"name": "x86_64"},
            "status": 0
        });
        assert_eq!(short_line(&bl), "123 (djam/hello:x86_64 - build complete)");
    }
}
