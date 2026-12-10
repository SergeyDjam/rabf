//! `rabf publish ID...` — публикация завершённых сборок.
//! В обновлённом эталоне (3.0.3.16) publish — PUT с телом `{"nothing": 1}`.

use crate::api::ApiClient;
use crate::config::AbfConfig;
use crate::error::Error;
use serde_json::{json, Value};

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
        // Обновлённый эталон разрешает публикацию и для уже опубликованных
        // и тестовых статусов.
        if !matches!(status, 0 | 6000 | 8000 | 11000 | 12000 | 14000) {
            println!("Build #{} has status {}, can not be published", id, status);
            continue;
        }
        let result = client.put_json(
            &format!("/api/v1/build_lists/{}/publish.json", id),
            &json!({ "nothing": 1 }),
        )?;
        let message = result
            .get("build_list")
            .and_then(|b| b.get("message"))
            .and_then(Value::as_str)
            .unwrap_or("");
        if message == "Build is queued for publishing" {
            println!("{}", message);
        } else {
            eprintln!("{}", message);
        }
    }
    Ok(())
}
