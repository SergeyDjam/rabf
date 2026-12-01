//! `rabf show [TYPE] [-p PROJECT]` — информация о проекте и его сборках.

use crate::api::{project, ApiClient};
use crate::commands::status::short_line;
use crate::config::AbfConfig;
use crate::error::Error;
use serde_json::Value;

const REQUIRED_FIELDS: &[&str] = &[
    "id",
    "name",
    "fullname",
    "git_url",
    "created_at",
    "updated_at",
    "visibility",
    "ancestry",
    "default_branch",
    "is_package",
    "owner",
    "repositories",
    "owner_type",
    "maintainer",
    "project_statistics",
];

pub fn run(
    config: &AbfConfig,
    kind: Option<&str>,
    project_name: Option<&str>,
) -> Result<(), Error> {
    let client = ApiClient::new(config.clone())?;

    match kind.unwrap_or("") {
        "" => {
            let id = project::resolve_id(&client, config, project_name)?;
            let proj = project::load(&client, id)?;
            for field in REQUIRED_FIELDS {
                let value = format_field(&proj, field);
                println!("{}: {}", field, value);
            }
        }
        "buildlists" => {
            let id = project::resolve_id(&client, config, project_name)?;
            let params = [("page", "1".to_string()), ("per_page", "10".to_string())];
            let json = client.get_json(
                &format!("/api/v1/projects/{}/build_lists.json", id),
                &params,
            )?;
            if let Some(items) = json.get("build_lists").and_then(Value::as_array) {
                for item in items {
                    println!("{}", short_line(item));
                }
            }
        }
        "build-platforms" | "build-repos" => {
            let json = client.get_json("/api/v1/platforms/platforms_for_build.json", &[])?;
            let platforms = json
                .get("platforms")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let mut names = Vec::new();
            for platform in &platforms {
                let repos = platform
                    .get("repositories")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                if kind == Some("build-platforms") {
                    if !repos.is_empty() {
                        if let Some(name) = platform.get("name").and_then(Value::as_str) {
                            names.push(name.to_string());
                        }
                    }
                } else {
                    for repo in &repos {
                        names.push(repo_string(repo));
                    }
                }
            }
            println!("{}", names.join(" "));
        }
        "save-to-platforms" | "save-to-repos" => {
            let id = project::resolve_id(&client, config, project_name)?;
            let proj = project::load(&client, id)?;
            let mut names = Vec::new();
            if let Some(repos) = proj.get("repositories").and_then(Value::as_array) {
                for repo in repos {
                    if kind == Some("save-to-platforms") {
                        if let Some(name) = repo
                            .get("platform")
                            .and_then(|p| p.get("name"))
                            .and_then(Value::as_str)
                        {
                            if !names.contains(&name.to_string()) {
                                names.push(name.to_string());
                            }
                        }
                    } else {
                        names.push(repo_string(repo));
                    }
                }
            }
            println!("{}", names.join(" "));
        }
        other => return Err(Error::Config(format!("unknown show type: {}", other))),
    }
    Ok(())
}

fn format_field(proj: &Value, field: &str) -> String {
    let Some(value) = proj.get(field) else {
        return "None".to_string();
    };
    match field {
        "created_at" | "updated_at" => value
            .as_str()
            .map(format_timestamp)
            .unwrap_or_else(|| py_repr(value)),
        "repositories" => value
            .as_array()
            .map(|items| {
                format!(
                    "[{}]",
                    items.iter().map(repo_string).collect::<Vec<_>>().join(", ")
                )
            })
            .unwrap_or_else(|| py_repr(value)),
        "owner" => value
            .get("uname")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| py_repr(value)),
        _ => plain_string(value),
    }
}

fn repo_string(repo: &Value) -> String {
    let platform = repo
        .get("platform")
        .and_then(|p| p.get("name"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let name = repo.get("name").and_then(Value::as_str).unwrap_or("");
    format!("{}/{}", platform, name)
}

/// Python-подобный repr: строки с u'', `True`/`False`, `None`, списки и словари.
fn py_repr(value: &Value) -> String {
    match value {
        Value::Null => "None".to_string(),
        Value::Bool(true) => "True".to_string(),
        Value::Bool(false) => "False".to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => format!("u'{}'", s.replace('\\', "\\\\").replace('\'', "\\'")),
        Value::Array(items) => format!(
            "[{}]",
            items.iter().map(py_repr).collect::<Vec<_>>().join(", ")
        ),
        Value::Object(map) => format!(
            "{{{}}}",
            map.iter()
                .map(|(key, value)| format!("u'{}': {}", key, py_repr(value)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

fn plain_string(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Null => "None".to_string(),
        _ => py_repr(value),
    }
}

/// Секунды epoch → `YYYY-MM-DD HH:MM:SS` (без внешней зависимости datetime).
fn format_timestamp(value: &str) -> String {
    let seconds: f64 = match value.parse() {
        Ok(seconds) => seconds,
        Err(_) => return value.to_string(),
    };
    // Эталонный клиент использует datetime.fromtimestamp() — локальное время.
    if let Ok(output) = std::process::Command::new("date")
        .args(["-d", &format!("@{}", seconds as i64), "+%Y-%m-%d %H:%M:%S"])
        .output()
    {
        if output.status.success() {
            let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !text.is_empty() {
                return text;
            }
        }
    }
    let days = seconds.div_euclid(86_400.0) as i64;
    let within = seconds.rem_euclid(86_400.0) as u32;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        year,
        month,
        day,
        within / 3600,
        (within % 3600) / 60,
        within % 60
    )
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = if z >= 0 {
        z / 146_097
    } else {
        (z - 146_096) / 146_097
    };
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    (year + if month <= 2 { 1 } else { 0 }, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn collects_platforms_and_repos() {
        let proj = json!({
            "repositories": [
                {"name": "main", "platform": {"name": "cooker"}},
                {"name": "testing", "platform": {"name": "cooker"}},
                {"name": "main", "platform": {"name": "rosa2014.1"}}
            ]
        });
        assert_eq!(
            format_field(&proj, "repositories"),
            "[cooker/main, cooker/testing, rosa2014.1/main]"
        );
    }

    #[test]
    fn formats_like_python() {
        let proj = json!({
            "id": 245222,
            "name": "gitea-runner",
            "is_package": true,
            "ancestry": null,
            "owner": {"uname": "developer"},
            "maintainer": {"uname": "developer", "id": 2888},
            "created_at": "1778047207"
        });
        assert_eq!(format_field(&proj, "id"), "245222");
        assert_eq!(format_field(&proj, "name"), "gitea-runner");
        assert_eq!(format_field(&proj, "is_package"), "True");
        assert_eq!(format_field(&proj, "ancestry"), "None");
        assert_eq!(format_field(&proj, "owner"), "developer");
        assert!(format_field(&proj, "maintainer").contains("u'uname': u'developer'"));
        assert!(format_field(&proj, "created_at").starts_with("2026-"));
    }

    #[test]
    fn converts_epoch_to_datetime() {
        let zero = format_timestamp("0");
        assert!(zero.starts_with("1970-01-01 "), "got {}", zero);
        let ts = format_timestamp("1778047207");
        assert!(ts.starts_with("2026-05-06 "), "got {}", ts);
        assert_eq!(ts.len(), 19);
    }
}
