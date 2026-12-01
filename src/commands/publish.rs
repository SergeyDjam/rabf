//! `rabf publish ID...` — публикация завершённых сборок (эталон: GET publish.json).

use crate::api::ApiClient;
use crate::config::AbfConfig;
use crate::error::Error;
use serde_json::Value;

pub fn run(config: &AbfConfig, ids: Vec<String>) -> Result<(), Error> {
    if ids.is_empty() {
        return Err(Error::Config("specify at least one build ID".to_string()));
    }
    let client = ApiClient::new(config.clone())?;
    for id in ids {
        if !id.chars().all(|c| c.is_ascii_digit()) {
            eprintln!("\"{}\" is not a number", id);
            continue;
        }
        let json = client.get_json(&format!("/api/v1/build_lists/{}.json", id), &[])?;
        let status = json
            .get("build_list")
            .and_then(|b| b.get("status"))
            .and_then(Value::as_i64)
            .unwrap_or(-1);
        if status != 0 {
            println!(
                "Build #{} is not complete (status {}), skipping",
                id, status
            );
            continue;
        }
        let result = client.get_json(&format!("/api/v1/build_lists/{}/publish.json", id), &[])?;
        let published = result
            .get("is_published")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let message = result.get("message").and_then(Value::as_str).unwrap_or("");
        if published {
            println!("{}", message);
        } else {
            eprintln!("{}", message);
        }
    }
    Ok(())
}
