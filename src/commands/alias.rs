//! `rabf alias list|add|remove` — псевдонимы команд из ~/.abfcfg.

use crate::config::{read_ini, write_ini, AbfConfig};
use crate::error::Error;
use std::collections::HashMap;
use std::path::Path;

pub fn run(action: &str, options: &[String]) -> Result<(), Error> {
    run_with_path(action, options, &AbfConfig::legacy_path()?)
}

pub fn run_with_path(action: &str, options: &[String], path: &Path) -> Result<(), Error> {
    let mut sections = if path.exists() {
        read_ini(path)?
    } else {
        HashMap::new()
    };
    let aliases = sections.entry("alias".to_string()).or_default();

    match action {
        "list" => {
            let mut keys: Vec<&String> = aliases.keys().collect();
            keys.sort();
            for key in keys {
                println!("{} = {}", key, aliases[key]);
            }
        }
        "add" => {
            if options.len() < 2 {
                return Err(Error::Config(
                    "alias add requires NAME and command".to_string(),
                ));
            }
            let name = &options[0];
            if name.contains(' ') || name.contains('=') {
                return Err(Error::Config("invalid alias name".to_string()));
            }
            let value = options[1..]
                .iter()
                .map(|token| {
                    if token.contains(' ') {
                        format!("\"{}\"", token)
                    } else {
                        token.clone()
                    }
                })
                .collect::<Vec<_>>()
                .join(" ");
            if aliases.contains_key(name) {
                println!("Warning: overwriting alias {}", name);
            }
            aliases.insert(name.clone(), value);
            write_ini(path, &sections)?;
            println!("Alias {} added", name);
        }
        "remove" => {
            let name = options
                .first()
                .ok_or_else(|| Error::Config("alias remove requires NAME".to_string()))?;
            if aliases.remove(name).is_some() {
                write_ini(path, &sections)?;
                println!("Alias {} removed", name);
            } else {
                println!("Alias {} not found", name);
            }
        }
        other => return Err(Error::Config(format!("unknown alias action: {}", other))),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_list_and_remove_alias() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(".abfcfg");
        run_with_path("add", &["st".into(), "status".into()], &path).unwrap();
        run_with_path(
            "add",
            &["su".into(), "search".into(), "users".into()],
            &path,
        )
        .unwrap();
        let sections = read_ini(&path).unwrap();
        assert_eq!(sections["alias"]["st"], "status");
        assert_eq!(sections["alias"]["su"], "search users");

        run_with_path("remove", &["st".into()], &path).unwrap();
        let sections = read_ini(&path).unwrap();
        assert!(!sections["alias"].contains_key("st"));
    }
}
