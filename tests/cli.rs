//! Проверка, что все команды эталонного abf-console-client доступны в CLI.

use clap::Parser;
use rabf::cli::{Cli, Commands};

fn parse(args: &[&str]) -> Commands {
    let mut full = vec!["rabf"];
    full.extend_from_slice(args);
    Cli::try_parse_from(full).unwrap().command
}

#[test]
fn all_reference_commands_are_registered() {
    let cases: Vec<(&[&str], &str)> = vec![
        (&["get", "djam/hello"], "get"),
        (&["put", "-m", "msg"], "put"),
        (&["store", "/tmp/file"], "store"),
        (&["update", "-p", "djam/hello"], "update"),
        (&["fetch"], "fetch"),
        (&["remote", "import"], "remote"),
        (&["show", "-p", "djam/hello"], "show"),
        (&["locate", "-p", "djam/hello"], "locate"),
        (&["build", "-p", "djam/hello", "-c", "abc"], "build"),
        (&["chain-build", "djam/hello"], "chain-build"),
        (&["mock", "-c", "cooker-x86_64"], "mock"),
        (&["mock-urpm", "-c", "cooker-x86_64"], "mock"),
        (&["rpmbuild", "-b", "a"], "rpmbuild"),
        (&["publish", "123"], "publish"),
        (&["build-action", "cancel", "123"], "build-action"),
        (
            &["build-list", "-p", "djam/hello", "-f", "status=6000"],
            "build-list",
        ),
        (&["copy", "master", "test"], "copy"),
        (
            &["pullrequest", "master", "cooker", "t", "b"],
            "pullrequest",
        ),
        (&["fork", "djam/hello"], "fork"),
        (&["proj-alias", "djam/hello"], "proj-alias"),
        (&["create-empty", "hello"], "create-empty"),
        (&["create", "/tmp/a.src.rpm"], "create"),
        (&["destroy", "djam/hello"], "destroy"),
        (&["add", "cooker/main"], "add"),
        (&["remove", "cooker/main"], "remove"),
        (&["status", "123"], "status"),
        (&["clean"], "clean"),
        (&["search", "projects", "hello"], "search"),
        (&["info", "platforms"], "info"),
        (&["test"], "test"),
    ];

    for (args, name) in cases {
        let parsed = parse(args);
        let actual = match parsed {
            Commands::Get { .. } => "get",
            Commands::Put { .. } => "put",
            Commands::Fetch { .. } => "fetch",
            Commands::Store { .. } => "store",
            Commands::Status { .. } => "status",
            Commands::Build { .. } => "build",
            Commands::Publish { .. } => "publish",
            Commands::BuildAction { .. } => "build-action",
            Commands::BuildList { .. } => "build-list",
            Commands::Search { .. } => "search",
            Commands::Info { .. } => "info",
            Commands::Show { .. } => "show",
            Commands::Alias { .. } => "alias",
            Commands::Locate { .. } => "locate",
            Commands::Remote { .. } => "remote",
            Commands::Update { .. } => "update",
            Commands::Destroy { .. } => "destroy",
            Commands::Add { .. } => "add",
            Commands::Remove { .. } => "remove",
            Commands::CreateEmpty { .. } => "create-empty",
            Commands::Fork { .. } => "fork",
            Commands::ProjAlias { .. } => "proj-alias",
            Commands::Clean { .. } => "clean",
            Commands::Pullrequest { .. } => "pullrequest",
            Commands::Copy { .. } => "copy",
            Commands::Rpmbuild { .. } => "rpmbuild",
            Commands::Mock { .. } => "mock",
            Commands::Create { .. } => "create",
            Commands::ChainBuild { .. } => "chain-build",
            Commands::Test => "test",
        };
        assert_eq!(actual, name, "command {:?} parsed as {}", args, actual);
    }

    // alias не включён в таблицу выше, потому что требует двух позиционных аргументов.
    assert!(matches!(parse(&["alias", "list"]), Commands::Alias { .. }));
}

#[test]
fn help_is_provided_by_clap() {
    let err = Cli::try_parse_from(["rabf", "help"]).unwrap_err();
    assert_eq!(err.kind(), clap::error::ErrorKind::DisplayHelp);
}

#[test]
fn global_options_are_available() {
    let full = vec!["rabf", "-v", "-q", "-C", "/tmp/cfg.toml", "status", "1"];
    let cli = Cli::try_parse_from(full).unwrap();
    assert!(cli.verbose);
    assert!(cli.quiet);
    assert_eq!(cli.config.unwrap().to_string_lossy(), "/tmp/cfg.toml");
    assert!(matches!(cli.command, Commands::Status { .. }));
}
