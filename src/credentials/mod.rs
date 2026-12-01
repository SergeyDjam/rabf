//! Получение учётных данных из разных источников: plain, env, keyring,
//! keepassxc-cli и HashiCorp Vault.

mod keepassxc_cli;
mod vault;

use crate::error::Error;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SecretBackend {
    /// Значение хранится прямо в конфиге.
    Plain,
    /// Значение — имя переменной окружения.
    Env,
    /// Значение — `service:username` (или просто `username`, тогда service = "rabf").
    Keyring,
    /// Значение — заголовок записи в KeePassXC.
    Keepassxc,
    /// KeePassXC Browser API (kpx). Пока использует тот же keepassxc-cli
    /// бэкенд; подключение по UNIX-сокету браузерного расширения не реализовано.
    Kpx,
    /// Значение — путь к секрету Vault (`secret/data/abf`).
    Vault,
}

/// Описание источника секрета. Поля, специфичные для бэкенда,
/// можно задать как в самой секции, так и в глобальных секциях
/// `[keepassxc]` / `[vault]`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SecretSpec {
    pub source: SecretBackend,
    pub value: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub db_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<Box<SecretSpec>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub addr: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<Box<SecretSpec>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kv_version: Option<u8>,
}

impl SecretSpec {
    pub fn plain(value: impl Into<String>) -> Self {
        Self {
            source: SecretBackend::Plain,
            value: value.into(),
            db_path: None,
            password: None,
            field: None,
            addr: None,
            token: None,
            kv_version: None,
        }
    }

    pub fn get_value(&self, ctx: &CredentialContext) -> Result<String, Error> {
        match self.source {
            SecretBackend::Plain => Ok(self.value.clone()),
            SecretBackend::Env => std::env::var(&self.value).map_err(|_| {
                Error::Credential(format!("environment variable '{}' is not set", self.value))
            }),
            SecretBackend::Keyring => {
                let (service, username) = match self.value.split_once(':') {
                    Some((service, username)) => (service.to_string(), username.to_string()),
                    None => ("rabf".to_string(), self.value.clone()),
                };
                let entry = keyring::Entry::new(&service, &username)
                    .map_err(|e| Error::Credential(format!("keyring entry error: {}", e)))?;
                entry
                    .get_password()
                    .map_err(|e| Error::Credential(format!("keyring read error: {}", e)))
            }
            SecretBackend::Keepassxc | SecretBackend::Kpx => {
                let defaults = ctx.keepassxc.as_ref();
                let db_path = self
                    .db_path
                    .clone()
                    .or_else(|| defaults.map(|d| d.db_path.clone()))
                    .ok_or_else(|| {
                        Error::Credential("keepassxc: db_path is not configured".into())
                    })?;
                let password = match &self.password {
                    Some(spec) => spec.get_value(ctx)?,
                    None => match defaults {
                        Some(defaults) => defaults.password_source.get_value(ctx)?,
                        None => {
                            return Err(Error::Credential(
                                "keepassxc: password source is not configured".into(),
                            ))
                        }
                    },
                };
                let field = self.field.clone().unwrap_or_else(|| "Password".to_string());
                keepassxc_cli::get_password(&db_path, &password, &self.value, &field)
            }
            SecretBackend::Vault => {
                let defaults = ctx.vault.as_ref();
                let addr = self
                    .addr
                    .clone()
                    .or_else(|| defaults.map(|d| d.addr.clone()))
                    .ok_or_else(|| Error::Credential("vault: addr is not configured".into()))?;
                let token = match &self.token {
                    Some(spec) => spec.get_value(ctx)?,
                    None => match defaults {
                        Some(defaults) => defaults.token_source.get_value(ctx)?,
                        None => {
                            return Err(Error::Credential(
                                "vault: token source is not configured".into(),
                            ))
                        }
                    },
                };
                let kv_version = self
                    .kv_version
                    .or_else(|| defaults.and_then(|d| d.kv_version))
                    .unwrap_or(2);
                let field = self.field.clone().unwrap_or_else(|| "password".to_string());
                vault::get_secret(&addr, &token, kv_version, &self.value, &field)
            }
        }
    }
}

/// Глобальные настройки KeePassXC (используются, если в секции секрета
/// не заданы own db_path / password).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct KeepassxcDefaults {
    pub db_path: String,
    pub password_source: SecretSpec,
}

/// Глобальные настройки HashiCorp Vault.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct VaultDefaults {
    pub addr: String,
    pub token_source: SecretSpec,
    #[serde(default = "default_kv_version")]
    pub kv_version: Option<u8>,
}

fn default_kv_version() -> Option<u8> {
    Some(2)
}

/// Контекст, который передаётся во все источники секретов.
#[derive(Debug, Clone, Default)]
pub struct CredentialContext {
    pub keepassxc: Option<KeepassxcDefaults>,
    pub vault: Option<VaultDefaults>,
}
