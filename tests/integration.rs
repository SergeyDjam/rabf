use rabf::commands::fetch::read_sources;
use rabf::config::{parse_ini, AbfConfig};
use rabf::utils::human2bytes;

#[test]
fn legacy_abfcfg_ini_is_parsed() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(".abfcfg");
    std::fs::write(
        &path,
        "[main]\nabf_url = https://abf.rosa.ru\nfile_store_url = http://file-store.rosalinux.ru\nconfig_version = 4\n\n\
         [user]\nlogin = djam\npassword = secret\ndefault_group = djam\ngit_uri = https://djam@abf.rosa.ru\n",
    )
    .unwrap();

    let config = AbfConfig::load_legacy_ini(&path).unwrap();
    assert_eq!(config.api_url, "https://abf.rosa.ru");
    assert_eq!(config.git_uri, "https://djam@abf.rosa.ru");
    assert_eq!(config.default_group, "djam");
    assert_eq!(config.get_login().unwrap(), "djam");
    assert_eq!(config.get_password().unwrap(), "secret");
}

#[test]
fn ini_parser_handles_sections() {
    let sections = parse_ini("[main]\na = 1\n; comment\n[user]\nb = two\n");
    assert_eq!(sections["main"]["a"], "1");
    assert_eq!(sections["user"]["b"], "two");
}

#[test]
fn sources_are_read_from_abf_yml() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(".abf.yml");
    std::fs::write(
        &path,
        "sources:\n  hello-1.0.tar.gz: a9993e364706816aba3e25717850c26c9cd0d89d\n",
    )
    .unwrap();
    let sources = read_sources(&path).unwrap();
    assert_eq!(
        sources.get("hello-1.0.tar.gz").map(String::as_str),
        Some("a9993e364706816aba3e25717850c26c9cd0d89d")
    );
}

#[test]
fn human_sizes_use_powers_of_1024() {
    assert_eq!(human2bytes("10k").unwrap(), 10 * 1024);
    assert_eq!(human2bytes("1MiB").unwrap(), 1024 * 1024);
}
