//! Чтение секретов HashiCorp Vault (KV v1 / KV v2).
//! Реализовано на blocking reqwest, чтобы не смешивать синхронную
//! архитектуру rabf с async-клиентом.

use crate::error::Error;
use reqwest::blocking::Client;
use serde_json::Value;

pub fn get_secret(
    addr: &str,
    token: &str,
    kv_version: u8,
    path: &str,
    field: &str,
) -> Result<String, Error> {
    let url = format!(
        "{}/v1/{}",
        addr.trim_end_matches('/'),
        path.trim_start_matches('/')
    );
    let client = Client::builder().build()?;
    let response = client.get(&url).header("X-Vault-Token", token).send()?;

    if !response.status().is_success() {
        return Err(Error::Credential(format!(
            "Vault request failed: HTTP {}",
            response.status()
        )));
    }

    let body: Value = response.json()?;
    let data = body
        .get("data")
        .ok_or_else(|| Error::Credential("Vault response has no 'data' section".into()))?;
    // KV v2 хранит полезную нагрузку во вложенном `data`.
    let secret = if kv_version >= 2 {
        data.get("data").unwrap_or(data)
    } else {
        data
    };

    let mut current = secret;
    for part in field.split('.') {
        if part == "data" && kv_version >= 2 {
            continue; // разрешаем путь вида "data.password"
        }
        current = current.get(part).ok_or_else(|| {
            Error::Credential(format!("field '{}' not found in Vault secret", field))
        })?;
    }

    current.as_str().map(str::to_string).ok_or_else(|| {
        Error::Credential(format!("field '{}' in Vault secret is not a string", field))
    })
}
