use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(name = "rabf", about = "ABF console client rewritten in Rust", version)]
pub struct Cli {
    /// Force debug logging
    #[arg(short, long, global = true)]
    pub verbose: bool,
    /// Suppress INFO messages
    #[arg(short, long, global = true)]
    pub quiet: bool,
    /// Alternative configuration file
    #[arg(short = 'C', long = "config", global = true)]
    pub config: Option<PathBuf>,
    /// Clear cached API responses
    #[arg(short = 'c', long = "clear-cache")]
    pub clear_cache: bool,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Debug, Subcommand)]
#[allow(clippy::large_enum_variant)]
pub enum Commands {
    /// Clone an ABF project repository
    Get {
        project: String,
        #[arg(short, long)]
        branch: Option<String>,
    },

    /// Upload binaries to FileStore, update .abf.yml and optionally commit/push
    Put {
        #[arg(short, long)]
        message: Option<String>,
        #[arg(short = 'f', long = "add-folders")]
        add_folders: bool,
        #[arg(short = 'b', long = "add-binaries")]
        add_binaries: bool,
        #[arg(short = 's', long = "minimal-file-size", default_value = "0")]
        minimal_file_size: String,
        #[arg(short = 'n', long = "do-not-remove-files")]
        keep_files: bool,
        #[arg(short = 'a', long = "upload-all")]
        upload_all: bool,
    },

    /// Fetch files from FileStore by .abf.yml or by hashes
    Fetch {
        #[arg(value_name = "HASH")]
        hashes: Vec<String>,
        #[arg(short, long)]
        only: Vec<String>,
    },

    /// Upload a file to FileStore and print its SHA1
    Store { path: String },

    /// Show build task status
    Status {
        #[arg(value_name = "ID")]
        ids: Vec<String>,
        #[arg(short, long)]
        project: Option<String>,
        #[arg(short, long)]
        short: bool,
    },

    /// Create build tasks on ABF
    Build {
        #[arg(short, long)]
        project: Option<String>,
        #[arg(short, long)]
        branch: Option<String>,
        #[arg(short, long)]
        tag: Option<String>,
        #[arg(short, long)]
        commit: Option<String>,
        #[arg(short = 's', long = "save-to-repository")]
        save_to_repository: Option<String>,
        #[arg(short = 'a', long = "arch")]
        arches: Vec<String>,
        #[arg(short = 'r', long = "repository")]
        repositories: Vec<String>,
        #[arg(short = 'l', long = "build-list")]
        build_lists: Vec<i64>,
        #[arg(long, value_parser = ["default", "none", "testing"])]
        auto_publish_status: Option<String>,
        #[arg(long)]
        skip_personal: bool,
        #[arg(long)]
        testing: bool,
        #[arg(long)]
        no_extra_tests: bool,
        #[arg(long)]
        auto_create_container: Option<bool>,
        #[arg(long)]
        no_cached_chroot: bool,
        #[arg(long)]
        save_chroot: bool,
        #[arg(long, value_parser = ["security", "bugfix", "enhancement", "recommended", "newpackage"])]
        update_type: Option<String>,
        #[arg(long, value_parser = ["none", "everything", "owned"])]
        external_nodes: Option<String>,
    },

    /// Publish completed build tasks
    Publish {
        #[arg(value_name = "ID", required = true)]
        ids: Vec<String>,
    },

    /// Perform an action on build tasks: cancel, publish_testing, rerun_tests,
    /// reject_publish or create_container
    BuildAction {
        #[arg(value_parser = ["cancel", "publish_testing", "rerun_tests", "reject_publish", "create_container"])]
        action: String,
        #[arg(value_name = "ID", required = true)]
        ids: Vec<String>,
    },

    /// List build tasks with optional filters (name=value)
    BuildList {
        #[arg(short, long)]
        project: Option<String>,
        #[arg(long, default_value_t = 1)]
        page: u32,
        #[arg(long, default_value_t = 20)]
        per_page: u32,
        #[arg(short, long = "filter", value_name = "name=value")]
        filters: Vec<String>,
    },

    /// Search ABF: users, groups, platforms, projects
    Search {
        #[arg(value_parser = ["users", "groups", "platforms", "projects"])]
        kind: String,
        query: String,
    },

    /// List platforms, repositories or projects
    Info {
        #[arg(value_parser = ["platforms", "repositories", "projects"])]
        kind: String,
        #[arg(short, long)]
        filter: Vec<String>,
        #[arg(short, long)]
        output: Vec<String>,
    },

    /// Show project information
    Show {
        #[arg(value_name = "TYPE", value_parser = ["buildlists", "build-repos", "build-platforms", "save-to-repos", "save-to-platforms"])]
        kind: Option<String>,
        #[arg(short, long)]
        project: Option<String>,
    },

    /// Manage command aliases in ~/.abfcfg
    Alias {
        command: String,
        options: Vec<String>,
    },

    /// Show or update cached project locations
    Locate {
        #[arg(value_name = "ACTION", value_parser = ["update", "update-recursive"])]
        action: Option<String>,
        #[arg(short, long)]
        project: Option<String>,
        #[arg(short, long)]
        directory: Option<String>,
    },

    /// Add or update a git remote for a group and fetch it
    Remote { group: String, name: Option<String> },

    /// Update project settings
    Update {
        #[arg(short, long)]
        project: Option<String>,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        desc: Option<String>,
        #[arg(long)]
        visibility: Option<String>,
        #[arg(long)]
        is_pkg: Option<String>,
        #[arg(long)]
        maintainer: Option<String>,
        #[arg(short, long)]
        branch: Option<String>,
        #[arg(long)]
        issues: Option<String>,
        #[arg(long)]
        wiki: Option<String>,
        #[arg(long)]
        biarch: Option<String>,
    },

    /// Delete a project
    Destroy { project: String },

    /// Add a project to a repository
    Add {
        repository: String,
        #[arg(short, long)]
        project: Option<String>,
    },

    /// Remove a project from a repository
    Remove {
        repository: String,
        #[arg(short, long)]
        project: Option<String>,
    },

    /// Create an empty package project
    CreateEmpty {
        name: String,
        owner: Option<String>,
        #[arg(long)]
        description: Option<String>,
        #[arg(long, value_parser = ["public", "private"], default_value = "public")]
        visibility: String,
    },

    /// Fork a project (or create an alias with --alias)
    Fork {
        source: String,
        target: Option<String>,
        #[arg(long)]
        alias: bool,
    },

    /// Create a project alias (equivalent to abf proj_alias)
    ProjAlias {
        source: String,
        target: Option<String>,
    },

    /// Check data models against ABF (equivalent to abf test)
    Test,

    /// Check spec/.abf.yml/files consistency
    Clean {
        #[arg(long)]
        auto_remove: bool,
    },

    /// Send a pull request between refs/projects
    Pullrequest {
        from_ref: String,
        to_ref: String,
        title: String,
        body: String,
        #[arg(short, long)]
        project: Option<String>,
        #[arg(short, long)]
        dest: Option<String>,
    },

    /// Copy contents of one branch into another (destructive)
    Copy {
        src_branch: String,
        dst_branch: Option<String>,
        #[arg(long)]
        pack: bool,
    },

    /// Build RPM locally with rpmbuild
    Rpmbuild {
        #[arg(short = 'b', long, value_parser = ["b", "s", "a", "p"], default_value = "a")]
        build: String,
        #[arg(short = 's', long)]
        save_rpmbuild_folder: Option<String>,
    },

    /// Build RPM with mock (formerly mock-urpm)
    #[command(name = "mock", alias = "mock-urpm")]
    Mock {
        #[arg(short = 'c', long = "mock-config")]
        mock_config: String,
    },

    /// Create a project from a source RPM
    Create {
        srpm: String,
        owner: Option<String>,
        #[arg(short = 'b', long)]
        branch: Vec<String>,
        #[arg(long)]
        no_def_branch: bool,
        #[arg(long, value_parser = ["public", "private"], default_value = "public")]
        visibility: String,
    },

    /// Build several projects sequentially, waiting for each result
    ChainBuild {
        #[arg(value_name = "PROJECTS", required = true)]
        projects: Vec<String>,
        #[arg(short = 'i', long = "infile")]
        infile: Option<String>,
        #[arg(short = 'u', long, default_value_t = 60)]
        timeout: u64,
        #[arg(short, long)]
        branch: Option<String>,
        #[arg(short, long)]
        tag: Option<String>,
        #[arg(short, long)]
        commit: Option<String>,
        #[arg(short = 's', long = "save-to-repository")]
        save_to_repository: Option<String>,
        #[arg(short = 'a', long = "arch")]
        arches: Vec<String>,
        #[arg(short = 'r', long = "repository")]
        repositories: Vec<String>,
        #[arg(short = 'l', long = "build-list")]
        build_lists: Vec<i64>,
        #[arg(long)]
        no_cached_chroot: bool,
    },
}
