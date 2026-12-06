//! Конфигурация rabf.
//!
//! Эталонный клиент хранит настройки в INI-файле `~/.abfcfg` (схема версии 4).
//! rabf использует `~/.config/abf/config.toml`, а при отсутствии TOML
//! автоматически мигрирует классический INI (старый файл не удаляется).

use crate::credentials::{CredentialContext, KeepassxcDefaults, SecretSpec, VaultDefaults};
use crate::error::Error;
use serde::de::{self, Visitor};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub const CONFIG_VERSION: u32 = 4;
pub const DEFAULT_ABF_URL: &str = "https://abf.rosalinux.ru";
pub const DEFAULT_FILESTORE_URL: &str = "http://file-store.rosalinux.ru";

/// Секция `[rules]`. В INI/TOML ключ называется `put.autoload`
/// (допускается и `put_autoload`).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RulesConfig {
    #[serde(
        rename = "put.autoload",
        alias = "put_autoload",
        default = "default_true",
        deserialize_with = "deserialize_boolish"
    )]
    pub put_autoload: bool,
}

impl Default for RulesConfig {
    fn default() -> Self {
        Self { put_autoload: true }
    }
}

fn default_true() -> bool {
    true
}

/// Принимает `true/false`, `on/off`, `1/0`, `yes/no` (строкой или bool).
fn deserialize_boolish<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct BoolishVisitor;

    impl Visitor<'_> for BoolishVisitor {
        type Value = bool;

        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("bool or on/off/true/false/yes/no")
        }

        fn visit_bool<E>(self, value: bool) -> Result<bool, E> {
            Ok(value)
        }

        fn visit_str<E: de::Error>(self, value: &str) -> Result<bool, E> {
            parse_boolish(value)
                .ok_or_else(|| E::custom(format!("invalid boolean value '{}'", value)))
        }

        fn visit_i64<E: de::Error>(self, value: i64) -> Result<bool, E> {
            match value {
                0 => Ok(false),
                1 => Ok(true),
                _ => Err(E::custom(format!("invalid boolean value '{}'", value))),
            }
        }
    }

    deserializer.deserialize_any(BoolishVisitor)
}

fn parse_boolish(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "on" | "yes" => Some(true),
        "0" | "false" | "off" | "no" => Some(false),
        _ => None,
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AbfConfig {
    pub api_url: String,
    pub file_store_url: String,
    /// Префикс git-репозиториев, например `https://user@abf.rosalinux.ru`.
    #[serde(default)]
    pub git_uri: String,
    pub login: SecretSpec,
    pub password: SecretSpec,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<SecretSpec>,

    #[serde(default)]
    pub default_group: String,
    #[serde(default)]
    pub default_branch: String,
    #[serde(default)]
    pub default_build_platform: String,
    #[serde(default)]
    pub default_publish_status: String,
    /// `enabled` — дописывать %changelog из git log при локальной сборке.
    #[serde(default = "default_changelog")]
    pub changelog: String,
    #[serde(default = "default_config_version")]
    pub config_version: u32,
    #[serde(default)]
    pub rules: RulesConfig,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keepassxc: Option<KeepassxcDefaults>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vault: Option<VaultDefaults>,

    /// Кеш секретов на время работы процесса.
    #[serde(skip, default)]
    resolved: Arc<Mutex<ResolvedCredentials>>,
}

fn default_config_version() -> u32 {
    CONFIG_VERSION
}

fn default_changelog() -> String {
    "disabled".to_string()
}

#[derive(Debug, Clone, Default)]
struct ResolvedCredentials {
    login: Option<String>,
    password: Option<String>,
    token: Option<Option<String>>,
}

/// Простой разбор INI: `[section]`, `key = value`, комментарии `#` / `;`.
pub fn parse_ini(contents: &str) -> HashMap<String, HashMap<String, String>> {
    let mut sections: HashMap<String, HashMap<String, String>> = HashMap::new();
    let mut current = String::new();
    for raw in contents.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            current = line[1..line.len() - 1].trim().to_string();
            sections.entry(current.clone()).or_default();
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            sections
                .entry(current.clone())
                .or_default()
                .insert(key.trim().to_string(), value.trim().to_string());
        }
    }
    sections
}

pub fn read_ini(path: &Path) -> Result<HashMap<String, HashMap<String, String>>, Error> {
    Ok(parse_ini(&std::fs::read_to_string(path)?))
}

/// Записать INI (используется для ~/.abfcfg и ~/.abf_projects).
pub fn write_ini(
    path: &Path,
    sections: &HashMap<String, HashMap<String, String>>,
) -> Result<(), Error> {
    let mut text = String::new();
    let mut names: Vec<&String> = sections.keys().collect();
    names.sort();
    for name in names {
        text.push_str(&format!("[{}]\n", name));
        let section = &sections[name];
        let mut keys: Vec<&String> = section.keys().collect();
        keys.sort();
        for key in keys {
            text.push_str(&format!("{} = {}\n", key, section[key]));
        }
        text.push('\n');
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, text)?;
    Ok(())
}

impl AbfConfig {
    /// Собрать конфиг из внешних значений без единого дефолта (используется
    /// MCP-сервером: все точки задаются в его собственном TOML).
    #[allow(clippy::too_many_arguments)]
    pub fn from_parts(
        api_url: String,
        file_store_url: String,
        git_uri: String,
        login: SecretSpec,
        password: SecretSpec,
        token: Option<SecretSpec>,
        default_group: String,
        default_branch: String,
        default_build_platform: String,
        default_publish_status: String,
    ) -> Self {
        Self {
            api_url,
            file_store_url,
            git_uri,
            login,
            password,
            token,
            default_group,
            default_branch,
            default_build_platform,
            default_publish_status,
            rules: RulesConfig::default(),
            config_version: CONFIG_VERSION,
            changelog: default_changelog(),
            keepassxc: None,
            vault: None,
            resolved: Arc::new(Mutex::new(ResolvedCredentials::default())),
        }
    }
}

impl Default for AbfConfig {
    fn default() -> Self {
        Self {
            api_url: DEFAULT_ABF_URL.to_string(),
            file_store_url: DEFAULT_FILESTORE_URL.to_string(),
            git_uri: String::new(),
            login: SecretSpec::plain(""),
            password: SecretSpec::plain(""),
            token: None,
            default_group: String::new(),
            default_branch: "master".to_string(),
            default_build_platform: "rosa2014.1".to_string(),
            default_publish_status: "default".to_string(),
            changelog: default_changelog(),
            rules: RulesConfig::default(),
            config_version: CONFIG_VERSION,
            keepassxc: None,
            vault: None,
            resolved: Arc::new(Mutex::new(ResolvedCredentials::default())),
        }
    }
}

impl AbfConfig {
    /// Приоритет: TOML > INI. При миграции INI-конфиг не удаляется.
    pub fn load() -> Result<Self, Error> {
        let toml_path = Self::toml_path()?;
        if toml_path.exists() {
            return Self::load_toml(&toml_path);
        }

        let ini_path = Self::legacy_path()?;
        if ini_path.exists() {
            let config = Self::load_legacy_ini(&ini_path)?;
            config.save_toml(&toml_path)?;
            println!(
                "Migrated configuration from {} to {} (old file kept)",
                ini_path.display(),
                toml_path.display()
            );
            return Ok(config);
        }

        use std::io::IsTerminal;
        if std::io::stdin().is_terminal() {
            println!("No configuration found. Starting interactive setup.");
            return Self::interactive_init();
        }
        Err(Error::Config(
            concat!(
                "no configuration found: create ~/.config/abf/config.toml ",
                "or ~/.abfcfg, or run rabf in a terminal for interactive setup"
            )
            .to_string(),
        ))
    }

    /// Интерактивная начальная настройка (эталон: Config.first_start()).
    pub fn interactive_init() -> Result<Self, Error> {
        use std::io::{self, Write};
        let ask = |prompt: &str, default: &str| -> Result<String, Error> {
            print!("{} [{}]: ", prompt, default);
            io::stdout().flush()?;
            let mut line = String::new();
            io::stdin().read_line(&mut line)?;
            let value = line.trim();
            Ok(if value.is_empty() {
                default.to_string()
            } else {
                value.to_string()
            })
        };

        let api_url = ask("ABF URL", DEFAULT_ABF_URL)?;
        let login_default = std::env::var("USER").unwrap_or_default();
        let login = ask("Login", &login_default)?;
        let password = ask("Password", "")?;
        let file_store_url = ask("FileStore URL", DEFAULT_FILESTORE_URL)?;
        let default_group = ask("Default group", &login)?;
        let default_branch = ask("Default branch", "master")?;
        let default_build_platform = ask("Default build platform", "rosa2014.1")?;
        let git_uri = derive_git_uri(&api_url, &login);

        let config = Self {
            api_url,
            file_store_url,
            git_uri,
            login: SecretSpec::plain(login),
            password: SecretSpec::plain(password),
            token: None,
            default_group,
            default_branch,
            default_build_platform,
            default_publish_status: "default".to_string(),
            changelog: default_changelog(),
            rules: RulesConfig::default(),
            config_version: CONFIG_VERSION,
            keepassxc: None,
            vault: None,
            resolved: Arc::new(Mutex::new(ResolvedCredentials::default())),
        };
        let path = Self::toml_path()?;
        config.save_toml(&path)?;
        println!("Configuration saved to {}", path.display());
        Ok(config)
    }

    pub fn load_toml(path: &Path) -> Result<Self, Error> {
        let contents = std::fs::read_to_string(path)?;
        let config: Self = toml::from_str(&contents)?;
        config.validate()?;
        Ok(config)
    }

    /// Читает классический `~/.abfcfg` формата INI (схема версии 4).
    pub fn load_legacy_ini(path: &Path) -> Result<Self, Error> {
        let sections = read_ini(path)?;
        let main = sections.get("main").cloned().unwrap_or_default();
        let user = sections.get("user").cloned().unwrap_or_default();

        let version = main
            .get("config_version")
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(0);
        if version != CONFIG_VERSION {
            println!(
                "Warning: config schema version {} != {}, using values as-is",
                version, CONFIG_VERSION
            );
        }

        let login = user
            .get("login")
            .cloned()
            .ok_or_else(|| Error::Config("missing [user] login in config".to_string()))?;
        let password = user
            .get("password")
            .cloned()
            .ok_or_else(|| Error::Config("missing [user] password in config".to_string()))?;

        let api_url = main
            .get("abf_url")
            .cloned()
            .unwrap_or_else(|| DEFAULT_ABF_URL.to_string());
        let file_store_url = main
            .get("file_store_url")
            .cloned()
            .unwrap_or_else(|| DEFAULT_FILESTORE_URL.to_string());

        let git_uri = user
            .get("git_uri")
            .cloned()
            .unwrap_or_else(|| derive_git_uri(&api_url, &login));

        let publish = main
            .get("default_publish_status")
            .cloned()
            .unwrap_or_else(|| "default".to_string());
        let publish = if ["default", "none", "testing"].contains(&publish.as_str()) {
            publish
        } else {
            println!(
                "Warning: invalid default_publish_status '{}', using 'default'",
                publish
            );
            "default".to_string()
        };

        let rules = sections
            .get("rules")
            .and_then(|section| {
                section
                    .get("put.autoload")
                    .or_else(|| section.get("put_autoload"))
                    .and_then(|value| parse_boolish(value))
            })
            .map(|put_autoload| RulesConfig { put_autoload })
            .unwrap_or_default();

        let config = Self {
            api_url,
            file_store_url,
            git_uri,
            login: SecretSpec::plain(login.clone()),
            password: SecretSpec::plain(password),
            token: None,
            default_group: user
                .get("default_group")
                .cloned()
                .unwrap_or_else(|| login.clone()),
            default_branch: user
                .get("default_branch")
                .cloned()
                .unwrap_or_else(|| "master".to_string()),
            default_build_platform: user
                .get("default_build_platform")
                .cloned()
                .unwrap_or_else(|| "rosa2014.1".to_string()),
            default_publish_status: publish,
            changelog: user
                .get("changelog")
                .cloned()
                .unwrap_or_else(default_changelog),
            rules,
            config_version: CONFIG_VERSION,
            keepassxc: None,
            vault: None,
            resolved: Arc::new(Mutex::new(ResolvedCredentials::default())),
        };
        config.validate()?;
        Ok(config)
    }

    fn validate(&self) -> Result<(), Error> {
        if self.api_url.is_empty() || self.file_store_url.is_empty() {
            return Err(Error::Config(
                "api_url and file_store_url must not be empty".to_string(),
            ));
        }
        if !self.default_publish_status.is_empty()
            && !["default", "none", "testing"].contains(&self.default_publish_status.as_str())
        {
            return Err(Error::Config(format!(
                "invalid default_publish_status '{}'",
                self.default_publish_status
            )));
        }
        Ok(())
    }

    pub fn save_toml(&self, path: &Path) -> Result<(), Error> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, toml::to_string(self)?)?;
        Ok(())
    }

    pub fn toml_path() -> Result<PathBuf, Error> {
        Ok(Self::home()?
            .join(".config")
            .join("abf")
            .join("config.toml"))
    }

    pub fn legacy_path() -> Result<PathBuf, Error> {
        Ok(Self::home()?.join(".abfcfg"))
    }

    pub fn projects_path() -> Result<PathBuf, Error> {
        Ok(Self::home()?.join(".abf_projects"))
    }

    fn home() -> Result<PathBuf, Error> {
        dirs::home_dir().ok_or_else(|| Error::Config("cannot determine home directory".to_string()))
    }

    fn credential_context(&self) -> CredentialContext {
        CredentialContext {
            keepassxc: self.keepassxc.clone(),
            vault: self.vault.clone(),
        }
    }

    fn resolved(&self) -> std::sync::MutexGuard<'_, ResolvedCredentials> {
        // Отравленный мьютекс не должен ломать чтение секретов: кэш — только
        // оптимизация, значение можно получить заново из источника.
        self.resolved.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn get_login(&self) -> Result<String, Error> {
        if let Some(value) = self.resolved().login.clone() {
            return Ok(value);
        }
        let value = self.login.get_value(&self.credential_context())?;
        self.resolved().login = Some(value.clone());
        Ok(value)
    }

    pub fn get_password(&self) -> Result<String, Error> {
        if let Some(value) = self.resolved().password.clone() {
            return Ok(value);
        }
        let value = self.password.get_value(&self.credential_context())?;
        self.resolved().password = Some(value.clone());
        Ok(value)
    }

    pub fn get_token(&self) -> Result<Option<String>, Error> {
        if let Some(value) = self.resolved().token.clone() {
            return Ok(value);
        }
        let value = match &self.token {
            Some(source) => Some(source.get_value(&self.credential_context())?),
            None => None,
        };
        self.resolved().token = Some(value.clone());
        Ok(value)
    }
}

/// `https://abf.rosalinux.ru` + `alice` → `https://alice@abf.rosalinux.ru`.
fn derive_git_uri(api_url: &str, login: &str) -> String {
    match api_url.split_once("//") {
        Some((scheme, rest)) => format!("{}//{}@{}", scheme, login, rest.trim_end_matches('/')),
        None => format!("{}@{}", login, api_url.trim_end_matches('/')),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_boolish_values() {
        for value in ["on", "ON", "true", "yes", "1"] {
            assert_eq!(parse_boolish(value), Some(true), "{value}");
        }
        for value in ["off", "FALSE", "no", "0"] {
            assert_eq!(parse_boolish(value), Some(false), "{value}");
        }
        assert_eq!(parse_boolish("maybe"), None);
    }

    #[test]
    fn rules_are_parsed_from_legacy_ini() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(".abfcfg");
        std::fs::write(
            &path,
            "[main]\nabf_url=https://abf.rosalinux.ru\nfile_store_url=http://file-store.rosalinux.ru\nconfig_version=4\n\
             [user]\nlogin=u\npassword=p\n[rules]\nput.autoload = off\n",
        )
        .unwrap();
        let config = AbfConfig::load_legacy_ini(&path).unwrap();
        assert!(!config.rules.put_autoload);
    }

    #[test]
    fn rules_are_parsed_from_toml() {
        let toml = r#"
api_url = "https://abf.rosalinux.ru"
file_store_url = "http://file-store.rosalinux.ru"

[rules]
"put.autoload" = "on"

[login]
source = "plain"
value = "u"

[password]
source = "plain"
value = "p"
"#;
        let config: AbfConfig = toml::from_str(toml).unwrap();
        assert!(config.rules.put_autoload);
    }
}
