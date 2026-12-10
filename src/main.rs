use clap::Parser;
use rabf::cli::{Cli, Commands};
use rabf::commands::alias;
use rabf::commands::build::BuildOptions;
use rabf::commands::build_list::BuildListOptions;
use rabf::commands::chain_build::ChainOptions;
use rabf::commands::clean;
use rabf::commands::create::CreateFromSrpmOptions;
use rabf::commands::get::GetOptions;
use rabf::commands::info::InfoOptions;
use rabf::commands::locate;
use rabf::commands::projects::{self, CreateOptions, ForkOptions, UpdateOptions};
use rabf::commands::put::PutOptions;
use rabf::commands::status::StatusOptions;
use rabf::config::AbfConfig;
use rabf::error::Error;
use std::path::Path;

fn load_config(cli: &Cli) -> Result<AbfConfig, Error> {
    match &cli.config {
        Some(path) => {
            if path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("toml"))
                .unwrap_or(false)
            {
                AbfConfig::load_toml(path)
            } else {
                AbfConfig::load_legacy_ini(path)
            }
        }
        None => AbfConfig::load(),
    }
}

fn run(cli: Cli) -> Result<(), Error> {
    if cli.clear_cache {
        let cache = Path::new("/tmp/abf_cache");
        if cache.exists() {
            std::fs::remove_dir_all(cache)?;
        }
    }

    let config = load_config(&cli)?;

    match cli.command {
        Commands::Get { project, branch } => {
            rabf::commands::get::run(&config, GetOptions { project, branch })
        }
        Commands::Put {
            message,
            add_folders,
            add_binaries,
            minimal_file_size,
            keep_files,
            upload_all,
        } => rabf::commands::put::run(
            &config,
            PutOptions {
                message,
                add_folders,
                add_binaries,
                minimal_file_size,
                keep_files,
                upload_all,
            },
        ),
        Commands::Fetch { hashes, only } => rabf::commands::fetch::run(&config, hashes, only),
        Commands::Store { path } => rabf::commands::store::run(&config, &path).map(|_| ()),
        Commands::Status {
            ids,
            project,
            short,
        } => rabf::commands::status::run(
            &config,
            StatusOptions {
                ids,
                project,
                short,
            },
        ),
        Commands::Build {
            project,
            branch,
            tag,
            commit,
            save_to_repository,
            arches,
            repositories,
            build_lists,
            auto_publish_status,
            skip_personal,
            testing,
            no_extra_tests,
            auto_create_container,
            no_cached_chroot,
            save_chroot,
            update_type,
            external_nodes,
        } => rabf::commands::build::run(
            &config,
            BuildOptions {
                project,
                branch,
                tag,
                commit,
                save_to_repository,
                arches,
                repositories,
                build_lists,
                auto_publish_status,
                skip_personal,
                testing,
                no_extra_tests,
                auto_create_container,
                no_cached_chroot,
                save_chroot,
                update_type,
                external_nodes,
            },
        ),
        Commands::Publish { ids } => rabf::commands::publish::run(&config, ids),
        Commands::BuildAction { action, ids } => {
            rabf::commands::build_action::run(&config, &action, ids)
        }
        Commands::BuildList {
            project,
            page,
            per_page,
            filters,
        } => rabf::commands::build_list::run(
            &config,
            BuildListOptions {
                project,
                page,
                per_page,
                filters,
            },
        ),
        Commands::Search { kind, query } => rabf::commands::search::run(&config, &kind, &query),
        Commands::Info {
            kind,
            filter,
            output,
        } => rabf::commands::info::run(
            &config,
            InfoOptions {
                kind,
                filters: filter,
                outputs: output,
            },
        ),
        Commands::Show { kind, project } => {
            rabf::commands::show::run(&config, kind.as_deref(), project.as_deref())
        }
        Commands::Alias { command, options } => alias::run(&command, &options),
        Commands::Locate {
            action,
            project,
            directory,
        } => rabf::commands::locate::run(locate::LocateOptions {
            action,
            project,
            directory,
        }),
        Commands::Remote { group, name } => {
            rabf::commands::remote::run(&config, &group, name.as_deref())
        }
        Commands::Update {
            project,
            name,
            desc,
            visibility,
            is_pkg,
            maintainer,
            branch,
            issues,
            wiki,
            biarch,
        } => projects::update(
            &config,
            UpdateOptions {
                project,
                name,
                desc,
                visibility,
                is_pkg,
                maintainer,
                branch,
                issues,
                wiki,
                biarch,
            },
        ),
        Commands::Destroy { project } => projects::destroy(&config, &project),
        Commands::Add {
            repository,
            project,
        } => projects::add_to_repository(&config, &repository, project.as_deref()),
        Commands::Remove {
            repository,
            project,
        } => projects::remove_from_repository(&config, &repository, project.as_deref()),
        Commands::CreateEmpty {
            name,
            owner,
            description,
            visibility,
        } => projects::create_empty(
            &config,
            CreateOptions {
                name,
                owner,
                description,
                visibility,
            },
        ),
        Commands::Fork {
            source,
            target,
            alias,
        } => projects::fork(
            &config,
            ForkOptions {
                source,
                target,
                alias,
            },
        ),
        Commands::Clean { auto_remove } => clean::run(auto_remove),
        Commands::Pullrequest {
            from_ref,
            to_ref,
            title,
            body,
            project,
            dest,
        } => rabf::commands::pullrequest::run(
            &config,
            &from_ref,
            &to_ref,
            &title,
            &body,
            project.as_deref(),
            dest.as_deref(),
        ),
        Commands::Copy {
            src_branch,
            dst_branch,
            pack,
        } => rabf::commands::copy::run(&src_branch, dst_branch.as_deref(), pack),
        Commands::ProjAlias { source, target } => projects::proj_alias(&config, &source, target),
        Commands::Test => rabf::commands::selftest::run(&config),
        Commands::Rpmbuild {
            build,
            save_rpmbuild_folder,
        } => rabf::commands::rpmbuild::run(
            &config,
            rabf::commands::rpmbuild::RpmbuildOptions {
                build,
                save_folder: save_rpmbuild_folder,
            },
        ),
        Commands::Mock { mock_config } => rabf::commands::mock_urpm::run(&mock_config),
        Commands::Create {
            srpm,
            owner,
            branch,
            no_def_branch,
            visibility,
        } => rabf::commands::create::run(
            &config,
            CreateFromSrpmOptions {
                srpm,
                owner,
                branches: branch,
                no_def_branch,
                visibility,
            },
        ),
        Commands::ChainBuild {
            projects: names,
            infile,
            timeout,
            branch,
            tag,
            commit,
            save_to_repository,
            arches,
            repositories,
            build_lists,
            no_cached_chroot,
        } => {
            let mut all = names;
            if let Some(path) = infile {
                all.extend(
                    std::fs::read_to_string(path)?
                        .lines()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string),
                );
            }
            rabf::commands::chain_build::run(
                &config,
                ChainOptions {
                    projects: all,
                    options: BuildOptions {
                        branch,
                        tag,
                        commit,
                        save_to_repository,
                        arches,
                        repositories,
                        build_lists,
                        no_cached_chroot,
                        ..Default::default()
                    },
                    timeout,
                },
            )
        }
    }
}

fn main() {
    let cli = Cli::parse();
    if let Err(err) = run(cli) {
        eprintln!("error: {}", err);
        std::process::exit(1);
    }
}
