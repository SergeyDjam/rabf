//! Упрощённый парсер RPM spec-файла: макросы, Name, Version, Source*, Patch*.
//!
//! Эталонный клиент получает значения Source/Patch через rpm-биндинги,
//! которые раскрывают все макросы spec-файла (`%define`/`%global`, name,
//! version, release). Здесь делается такой же раскрыватель.

use crate::error::Error;
use regex::Regex;
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::Command;

#[derive(Debug, Default, Clone)]
pub struct SpecData {
    pub name: String,
    pub version: String,
    pub sources: Vec<String>,
    pub patches: Vec<String>,
}

pub fn parse_spec(spec_path: &Path) -> Result<SpecData, Error> {
    let file = std::fs::File::open(spec_path)?;
    let lines: Vec<String> = BufReader::new(file).lines().collect::<Result<_, _>>()?;

    let name_re = Regex::new(r"(?i)^Name\s*:\s*(.+)$")?;
    let version_re = Regex::new(r"(?i)^Version\s*:\s*(.+)$")?;
    let release_re = Regex::new(r"(?i)^Release\s*:\s*(.+)$")?;
    // Многие spec'ы используют `%{url}` в Source0, определяя его тегом URL:.
    let url_re = Regex::new(r"(?i)^URL\s*:\s*(.+)$")?;
    let source_re = Regex::new(r"(?i)^Source\d*\s*:\s*(.+)$")?;
    let patch_re = Regex::new(r"(?i)^Patch\d*\s*:\s*(.+)$")?;
    // Не анкорим: макрос может быть внутри условия `%{!?url:%global url ...}`.
    let define_re = Regex::new(r"(?i)%(?:define|global)\s+(\w+)\s+(.+)$")?;

    let mut macros: HashMap<String, String> = HashMap::new();
    // Встроенные макросы rpm (%{_arch} и т.п.) доступны через rpm --eval.
    // Определения из spec перезапишут их в первом проходе.
    for builtin in [
        "_arch",
        "_target_cpu",
        "_build_arch",
        "_host_cpu",
        "_sourcedir",
        "_topdir",
    ] {
        if let Some(value) = rpm_eval(builtin) {
            macros.insert(builtin.to_string(), value);
        }
    }
    let mut name = String::new();
    let mut version = String::new();

    // Первый проход: Name/Version/Release и определения макросов.
    for line in &lines {
        if line.trim_start().starts_with('#') {
            continue;
        }
        if let Some(caps) = define_re.captures(line) {
            let mut value = caps[2].trim().to_string();
            // Закрывающая скобка условия `%{!?url:%global url ...}`.
            if line.trim_start().starts_with("%{") && value.ends_with('}') {
                value.pop();
                value = value.trim_end().to_string();
            }
            macros.insert(caps[1].to_lowercase(), value);
        } else if let Some(caps) = name_re.captures(line) {
            name = caps[1].trim().to_string();
        } else if let Some(caps) = version_re.captures(line) {
            version = caps[1].trim().to_string();
        } else if let Some(caps) = release_re.captures(line) {
            macros.insert("release".to_string(), caps[1].trim().to_string());
        } else if let Some(caps) = url_re.captures(line) {
            macros.insert("url".to_string(), caps[1].trim().to_string());
        }
    }
    if name.is_empty() || version.is_empty() {
        return Err(Error::Spec(format!(
            "cannot find Name/Version in {}",
            spec_path.display()
        )));
    }
    macros.insert("name".to_string(), name.clone());
    macros.insert("version".to_string(), version.clone());
    macros
        .entry("upstream_name".to_string())
        .or_insert_with(|| name.clone());
    macros
        .entry("upstream_version".to_string())
        .or_insert_with(|| version.clone());

    // Раскрываем значения макросов рекурсивно (с защитой от циклов).
    let keys: Vec<String> = macros.keys().cloned().collect();
    for key in keys {
        let expanded = expand_all(&macros[&key], &macros, 0);
        macros.insert(key, expanded);
    }

    let mut data = SpecData {
        name: expand_all(&name, &macros, 0),
        version: expand_all(&version, &macros, 0),
        sources: Vec::new(),
        patches: Vec::new(),
    };
    for line in &lines {
        if let Some(caps) = source_re.captures(line) {
            let value = expand_all(caps[1].trim(), &macros, 0);
            if is_url(&value) {
                data.sources.push(value);
            } else if let Some(file_name) = Path::new(&value).file_name() {
                data.sources.push(file_name.to_string_lossy().to_string());
            }
        } else if let Some(caps) = patch_re.captures(line) {
            let value = expand_all(caps[1].trim(), &macros, 0);
            if let Some(file_name) = Path::new(&value).file_name() {
                data.patches.push(file_name.to_string_lossy().to_string());
            }
        }
    }
    Ok(data)
}

fn is_url(value: &str) -> bool {
    value.contains("://")
}

/// Значение встроенного макроса rpm через `rpm --eval %{name}`.
fn rpm_eval(name: &str) -> Option<String> {
    let output = Command::new("rpm")
        .args(["--eval", &format!("%{{{}}}", name)])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let value = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if value.is_empty() || value.starts_with('%') {
        None
    } else {
        Some(value)
    }
}

/// Раскрытие `%{macro}` с рекурсией и защитой от зацикливания.
fn expand_all(value: &str, macros: &HashMap<String, String>, depth: usize) -> String {
    if depth > 8 {
        return value.to_string();
    }
    let mut result = value.to_string();
    for (key, replacement) in macros {
        let pattern = format!("%{{{}}}", key);
        if result.contains(&pattern) {
            result = result.replace(&pattern, replacement);
        }
        let short = format!("%{}", key);
        if result.contains(&short) {
            result = result.replace(&short, replacement);
        }
    }
    if result.contains("%{") && result != value {
        expand_all(&result, macros, depth + 1)
    } else {
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic_spec() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("hello.spec");
        std::fs::write(
            &path,
            "Name: hello\nVersion: 1.0\nSource0: hello-1.0.tar.gz\nPatch0: hello-fix.patch\n",
        )
        .unwrap();
        let spec = parse_spec(&path).unwrap();
        assert_eq!(spec.name, "hello");
        assert_eq!(spec.version, "1.0");
        assert_eq!(spec.sources, vec!["hello-1.0.tar.gz"]);
        assert_eq!(spec.patches, vec!["hello-fix.patch"]);
    }

    #[test]
    fn expands_name_and_version_macros() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("gitea-runner.spec");
        std::fs::write(
            &path,
            "Name: gitea-runner\nVersion: 6.1.0\n\
             Source0: %{name}-%{version}.tar.gz\n\
             Patch0: %{name}-fix.patch\n\
             Source1: https://example.com/upstream.tar.gz\n",
        )
        .unwrap();
        let spec = parse_spec(&path).unwrap();
        assert_eq!(
            spec.sources,
            vec![
                "gitea-runner-6.1.0.tar.gz".to_string(),
                "https://example.com/upstream.tar.gz".to_string()
            ]
        );
        assert_eq!(spec.patches, vec!["gitea-runner-fix.patch"]);
    }

    #[test]
    fn expands_url_tag_macro() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("rabf.spec");
        std::fs::write(
            &path,
            "Name: rabf\nVersion: 0.6.3\n\
             URL: https://github.com/SergeyDjam/rabf\n\
             Source0: %{url}/archive/v%{version}/%{name}-%{version}.tar.gz\n",
        )
        .unwrap();
        let spec = parse_spec(&path).unwrap();
        assert_eq!(
            spec.sources,
            vec!["https://github.com/SergeyDjam/rabf/archive/v0.6.3/rabf-0.6.3.tar.gz"]
        );
    }

    #[test]
    fn expands_conditional_url_macro() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bat.spec");
        std::fs::write(
            &path,
            "%{!?url:%global url https://github.com/sharkdp/bat}\n\
             Name: bat\nVersion: 0.27.0\n\
             Source0: %{url}/archive/v%{version}/%{name}-%{version}.tar.gz\n",
        )
        .unwrap();
        let spec = parse_spec(&path).unwrap();
        assert_eq!(
            spec.sources,
            vec!["https://github.com/sharkdp/bat/archive/v0.27.0/bat-0.27.0.tar.gz"]
        );
    }

    #[test]
    fn expands_builtin_arch_macro() {
        let mut macros = HashMap::new();
        macros.insert("_arch".to_string(), "x86_64".to_string());
        assert_eq!(
            expand_all("kernel-%{_arch}.config", &macros, 0),
            "kernel-x86_64.config"
        );
    }

    #[test]
    fn expands_define_macros_in_urls_and_filenames() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("kernel.spec");
        std::fs::write(
            &path,
            "%define kernelversion 5.15\n\
             %define tar_ver 5.15.137\n\
             %define arch_suffix x86_64\n\
             Name: kernel\nVersion: %{kernelversion}\n\
             Source0: https://cdn.kernel.org/pub/linux/kernel/v%{kernelversion}.x/linux-%{tar_ver}.tar.xz\n\
             Source1: kernel-%{arch_suffix}.config\n",
        )
        .unwrap();
        let spec = parse_spec(&path).unwrap();
        assert_eq!(spec.version, "5.15");
        assert_eq!(
            spec.sources,
            vec![
                "https://cdn.kernel.org/pub/linux/kernel/v5.15.x/linux-5.15.137.tar.xz".to_string(),
                "kernel-x86_64.config".to_string()
            ]
        );
    }
}
