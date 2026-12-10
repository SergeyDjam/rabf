//! Действия над заданием сборки: cancel, publish_testing, rerun_tests,
//! reject_publish, create_container (см. abf/api/v1/build_lists.md).

use crate::api::ApiClient;
use crate::config::AbfConfig;
use crate::error::Error;
use serde_json::{json, Value};

pub const ACTIONS: &[&str] = &[
    "cancel",
    "publish_testing",
    "rerun_tests",
    "reject_publish",
    "create_container",
];

pub fn run(config: &AbfConfig, action: &str, ids: Vec<String>) -> Result<(), Error> {
    let endpoint = match action {
        "cancel" => "cancel",
        "publish_testing" => "publish_into_testing",
        "rerun_tests" => "rerun_tests",
        "reject_publish" => "reject_publish",
        "create_container" => "create_container",
        other => {
            return Err(Error::Config(format!(
                "unknown build action '{}'; expected one of: {}",
                other,
                ACTIONS.join(", ")
            )))
        }
    };
    if ids.is_empty() {
        return Err(Error::Config("specify at least one build ID".to_string()));
    }
    let client = ApiClient::new(config.clone())?;
    for id in ids {
        if !id.chars().all(|c| c.is_ascii_digit()) {
            eprintln!("\"{}\" is not a number", id);
            continue;
        }
        let result = client.put_json(
            &format!("/api/v1/build_lists/{}/{}.json", id, endpoint),
            &json!({ "nothing": 1 }),
        )?;
        let message = result
            .get("build_list")
            .and_then(|b| b.get("message"))
            .and_then(Value::as_str)
            .unwrap_or("");
        if message.is_empty() {
            println!("Build #{}: {} requested", id, action);
        } else {
            println!("Build #{}: {}", id, message);
        }
    }
    Ok(())
}
