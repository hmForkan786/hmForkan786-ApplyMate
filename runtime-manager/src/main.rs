//! Windows helper executable entry point.
//!
//! Stage 1 commands:
//!   provision --state-dir <dir>   Generate a per-install token (no secret printed).
//!   serve --state-dir <dir>       Run the authenticated named-pipe listener.
//!
//! Explicit first-run route:
//!   first-run --install-root <absolute-path> [non-secret path options] [--execute]
//!   Preflight is the default; `--execute` is the only mutation opt-in.
//!
//! There are deliberately no `start`, `stop`, `retry` or `adopt` commands.

use std::path::PathBuf;

use applymate_runtime_manager::first_run_cli;
use applymate_runtime_manager::first_run_complete;
use applymate_runtime_manager::protocol::{
    DEFAULT_REQUEST_TIMEOUT_MS, DEFAULT_RESPONSE_TIMEOUT_MS,
};
use applymate_runtime_manager::provisioning::{
    self, ConsoleSecretInput, ProvisionCommand, ProvisionError,
};
use applymate_runtime_manager::server::{self, ServerConfig};
use applymate_runtime_manager::state;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CommandKind {
    Provision,
    ControlProvision,
    FirstRun,
    FirstRunComplete,
    Serve,
    Unknown,
}

fn command_kind(first: Option<&str>) -> CommandKind {
    match first {
        Some("serve") => CommandKind::Serve,
        Some("provision") => CommandKind::ControlProvision,
        Some("first-run") => CommandKind::FirstRun,
        Some("first-run-complete") => CommandKind::FirstRunComplete,
        Some(command) if provisioning::is_provision_command(command) => CommandKind::Provision,
        _ => CommandKind::Unknown,
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match command_kind(args.first().map(String::as_str)) {
        CommandKind::Provision => cmd_provision(args.first().expect("checked"), &args[1..]),
        CommandKind::ControlProvision => cmd_provision_control_token(&args[1..]),
        CommandKind::FirstRun => {
            let outcome = first_run_cli::run_packaged(&args[1..]);
            println!("{}", outcome.output);
            std::process::exit(outcome.exit_code);
        }
        CommandKind::FirstRunComplete => {
            let outcome = cmd_first_run_complete(&args[1..]);
            std::process::exit(outcome.exit_code);
        }
        CommandKind::Serve => cmd_serve(&args[1..]),
        CommandKind::Unknown => {
            print_usage();
            std::process::exit(2);
        }
    };

    if let Err(err) = result {
        // Error text never includes token material. Provisioning and auth
        // failures use fixed messages that do not echo request contents.
        eprintln!("runtime-manager error: {}", err);
        std::process::exit(1);
    }
}

fn print_usage() {
    println!("ApplyMate.RuntimeManager 0.1.0 (Stage 1)");
    println!("usage:");
    println!("  ApplyMate.RuntimeManager.exe first-run --install-root <absolute-path> [--user-data-root <path>] [--state-dir <path>] [--mariadb-config <file>] [--mariadb-data <dir>] [--execute]");
    println!("      Read-only preflight by default; --execute is required for mutation.");
    println!("  ApplyMate.RuntimeManager.exe first-run-complete --install-root <absolute-path> [--user-data-root <path>] [--state-dir <path>] [--mariadb-config <file>] [--mariadb-data <dir>] --execute");
    println!("      Complete non-interactive provisioning; safe to repeat after success.");
    println!("  ApplyMate.RuntimeManager.exe provision --state-dir <dir>");
    println!("  ApplyMate.RuntimeManager.exe provision-worker-token --state-dir <dir>");
    println!("  ApplyMate.RuntimeManager.exe provision-db-probe --state-dir <dir> --username <user> --database <db> --server-identity <id>");
    println!("      (password is read from echo-suppressed stdin; never from argv or env)");
    println!("  ApplyMate.RuntimeManager.exe provision-runtime-control --state-dir <dir>");
    println!("  ApplyMate.RuntimeManager.exe provision-db-shutdown --state-dir <dir> --username <user> --server-identity <id>");
    println!("      (password is read from echo-suppressed stdin; never from argv or env)");
    println!("  ApplyMate.RuntimeManager.exe bootstrap-mariadb-root --state-dir <fresh-dir> --host 127.0.0.1 --port 3308   [root password via hidden local prompt/stdin]");
    println!("  ApplyMate.RuntimeManager.exe resume-mariadb-root-bootstrap --state-dir <dir> --host 127.0.0.1 --port 3308   [reuses protected candidate]");
    println!("  ApplyMate.RuntimeManager.exe provision-db-admin --state-dir <dir>   [admin password via hidden local prompt/stdin]");
    println!("  ApplyMate.RuntimeManager.exe replace-db-admin --state-dir <dir>      [new admin password via hidden local prompt/stdin]");
    println!("  ApplyMate.RuntimeManager.exe provision-db-shutdown-generated --state-dir <dir>");
    println!("  ApplyMate.RuntimeManager.exe provision-app-db --state-dir <dir> --username <user> --database <db>   [password via stdin]");
    println!("  ApplyMate.RuntimeManager.exe provision-mariadb-identity --state-dir <dir> --host 127.0.0.1 --port 3308 --install-root <path> --user-data-root <path> --isolated-root <path> --config-path <path> --data-dir <path> --server-identity <id>");
    println!("  ApplyMate.RuntimeManager.exe provision-db-accounts --state-dir <dir> --admin-username <admin> --username <app-user> --database <db>   [protected DbAdmin credential]");
    println!("  ApplyMate.RuntimeManager.exe verify-db-grants --state-dir <dir> --admin-username <admin>   [protected DbAdmin credential]");
    println!("  ApplyMate.RuntimeManager.exe shutdown-mariadb --state-dir <dir>");
    println!("  ApplyMate.RuntimeManager.exe provision-app-key --state-dir <dir>");
    println!("  ApplyMate.RuntimeManager.exe rotate-app-key --state-dir <dir>");
    println!("  ApplyMate.RuntimeManager.exe clear-app-key-previous --state-dir <dir>");
    println!("  ApplyMate.RuntimeManager.exe recover-app-key-rotation --state-dir <dir>");
    println!("  ApplyMate.RuntimeManager.exe provision-status --state-dir <dir>");
    println!("  ApplyMate.RuntimeManager.exe serve --state-dir <dir> [options]");
    println!("options for serve:");
    println!("  --pipe-name <name>              override pipe endpoint (tests only)");
    println!("  --request-timeout-ms <ms>       request read timeout");
    println!("  --response-timeout-ms <ms>      response write timeout");
    println!("  --instances <n>                 concurrent pipe instances");
    println!("  --install-root <path>           override install root (tests only)");
    println!("  --user-data-root <path>         override user-data root (tests only)");
    println!("  --mariadb-runtime <path>        override MariaDB runtime root (tests only)");
    println!("  --mariadb-config <path>         override MariaDB config file (tests only)");
    println!("  --mariadb-data <path>           override MariaDB data directory (tests only)");
}

fn cmd_provision_control_token(args: &[String]) -> Result<(), String> {
    let state_dir = state_dir_from(args)?.unwrap_or_else(state::default_state_dir);
    let path = state::provision(&state_dir)?;
    println!(
        "provisioned runtime state at {} (token generated, not displayed)",
        path.parent().unwrap_or(&path).display()
    );
    Ok(())
}

struct CompleteExit {
    exit_code: i32,
}

fn cmd_first_run_complete(args: &[String]) -> CompleteExit {
    let command = match first_run_cli::parse_args(args) {
        Ok(command) => command,
        Err(code) => {
            println!(
                "first-run-complete result=invalid_arguments code={}",
                code.as_str()
            );
            return CompleteExit { exit_code: 2 };
        }
    };
    if !command.execute {
        println!("first-run-complete result=invalid_arguments code=execute_required");
        return CompleteExit { exit_code: 2 };
    }
    let request = first_run_complete::CompleteRequest::from_cli(&command, args.to_vec());
    let mut deps = first_run_complete::SystemDeps::new();
    match first_run_complete::run(&request, &mut deps) {
        Ok(report) => {
            println!("{}", report.output());
            CompleteExit { exit_code: 0 }
        }
        Err(error) => {
            println!("first-run-complete result=failed code={}", error.as_str());
            CompleteExit { exit_code: 7 }
        }
    }
}

fn provision_error(error: ProvisionError) -> String {
    error.as_str().to_string()
}

fn cmd_provision(command: &str, args: &[String]) -> Result<(), String> {
    match command {
        "provision-worker-token" => {
            let parsed =
                provisioning::parse_provision_args(command, args).map_err(provision_error)?;
            let ProvisionCommand::WorkerToken { state_dir } = parsed else {
                return Err(provision_error(ProvisionError::InvalidArguments));
            };
            let status =
                provisioning::provision_worker_token(&state_dir).map_err(provision_error)?;
            println!(
                "provision-worker-token {}",
                provisioning::format_status(&status)
            );
            Ok(())
        }
        "provision-db-probe" => {
            let parsed =
                provisioning::parse_provision_args(command, args).map_err(provision_error)?;
            let ProvisionCommand::DbProbe {
                state_dir,
                username,
                database,
                server_identity,
            } = parsed
            else {
                return Err(provision_error(ProvisionError::InvalidArguments));
            };
            // Password is read from echo-suppressed stdin, never argv/env.
            let mut input = ConsoleSecretInput;
            let status = provisioning::provision_db_probe(
                &state_dir,
                &username,
                &database,
                &server_identity,
                &mut input,
            )
            .map_err(provision_error)?;
            println!(
                "provision-db-probe {}",
                provisioning::format_status(&status)
            );
            Ok(())
        }
        "provision-app-key"
        | "rotate-app-key"
        | "clear-app-key-previous"
        | "recover-app-key-rotation" => {
            let parsed =
                provisioning::parse_provision_args(command, args).map_err(provision_error)?;
            let state_dir = match parsed {
                provisioning::ProvisionCommand::AppKey { state_dir }
                | provisioning::ProvisionCommand::RotateAppKey { state_dir }
                | provisioning::ProvisionCommand::ClearPreviousAppKey { state_dir }
                | provisioning::ProvisionCommand::RecoverAppKeyRotation { state_dir } => state_dir,
                _ => return Err(provision_error(ProvisionError::InvalidArguments)),
            };
            let status = match command {
                "provision-app-key" => provisioning::provision_app_key(&state_dir),
                "rotate-app-key" => provisioning::rotate_app_key(&state_dir),
                "clear-app-key-previous" => provisioning::clear_previous_app_key(&state_dir),
                _ => provisioning::recover_interrupted_rotation(&state_dir),
            }
            .map_err(provision_error)?;
            println!("{} {}", command, provisioning::format_status(&status));
            Ok(())
        }
        "provision-mariadb-identity" => {
            let parsed =
                provisioning::parse_provision_args(command, args).map_err(provision_error)?;
            let provisioning::ProvisionCommand::ProvisionMariaDbIdentity {
                state_dir,
                host,
                port,
                install_root,
                user_data_root,
                isolated_root,
                config_path,
                data_dir,
                server_identity,
            } = parsed
            else {
                return Err(provision_error(ProvisionError::InvalidArguments));
            };
            provisioning::provision_mariadb_identity(
                &state_dir,
                &host,
                port,
                &install_root,
                &user_data_root,
                &isolated_root,
                &config_path,
                &data_dir,
                &server_identity,
            )
            .map_err(provision_error)?;
            println!("provision-mariadb-identity ok");
            Ok(())
        }
        "provision-db-accounts" => {
            let parsed =
                provisioning::parse_provision_args(command, args).map_err(provision_error)?;
            let ProvisionCommand::DbAccounts {
                state_dir,
                admin_username,
                app_username,
                database,
            } = parsed
            else {
                return Err(provision_error(ProvisionError::InvalidArguments));
            };
            // Admin password is loaded internally from the protected DbAdmin
            // record; no interactive prompt or argv/env secret is accepted.
            let status = provisioning::provision_db_accounts(
                &state_dir,
                &admin_username,
                &app_username,
                &database,
            )
            .map_err(provision_error)?;
            println!(
                "provision-db-accounts {}",
                provisioning::format_status(&status)
            );
            Ok(())
        }
        "verify-db-grants" => {
            let parsed =
                provisioning::parse_provision_args(command, args).map_err(provision_error)?;
            let ProvisionCommand::VerifyDbGrants {
                state_dir,
                admin_username,
            } = parsed
            else {
                return Err(provision_error(ProvisionError::InvalidArguments));
            };
            provisioning::verify_db_grants(&state_dir, &admin_username).map_err(provision_error)?;
            println!("verify-db-grants ok");
            Ok(())
        }
        "shutdown-mariadb" => {
            let parsed =
                provisioning::parse_provision_args(command, args).map_err(provision_error)?;
            let ProvisionCommand::ShutdownMariaDb { state_dir } = parsed else {
                return Err(provision_error(ProvisionError::InvalidArguments));
            };
            provisioning::shutdown_mariadb(&state_dir).map_err(provision_error)?;
            println!("shutdown-mariadb ok");
            Ok(())
        }
        "provision-db-admin" => {
            let parsed =
                provisioning::parse_provision_args(command, args).map_err(provision_error)?;
            let provisioning::ProvisionCommand::DbAdmin { state_dir } = parsed else {
                return Err(provision_error(ProvisionError::InvalidArguments));
            };
            // The owner enters the password at a local hidden prompt; stdin is
            // echo-suppressed by ConsoleSecretInput. No argv/env secret exists.
            let mut input = ConsoleSecretInput;
            let status = provisioning::provision_db_admin(&state_dir, &mut input)
                .map_err(provision_error)?;
            println!(
                "provision-db-admin {}",
                provisioning::format_status(&status)
            );
            Ok(())
        }
        "bootstrap-mariadb-root" | "resume-mariadb-root-bootstrap" => {
            let parsed =
                provisioning::parse_provision_args(command, args).map_err(provision_error)?;
            let (state_dir, host, port) = match parsed {
                provisioning::ProvisionCommand::BootstrapMariaDbRoot {
                    state_dir,
                    host,
                    port,
                }
                | provisioning::ProvisionCommand::ResumeMariaDbRootBootstrap {
                    state_dir,
                    host,
                    port,
                } => (state_dir, host, port),
                _ => return Err(provision_error(ProvisionError::InvalidArguments)),
            };
            let result = if command == "bootstrap-mariadb-root" {
                let mut input = ConsoleSecretInput;
                provisioning::bootstrap_mariadb_root(&state_dir, &host, port, &mut input)
            } else {
                provisioning::resume_mariadb_root_bootstrap(&state_dir, &host, port)
            };
            match result {
                Ok(status) => {
                    println!("{} {}", command, provisioning::format_status(&status));
                    Ok(())
                }
                Err(ProvisionError::BootstrapSyncFailed) => {
                    println!("{} dpapi_record=present database_sync=failed", command);
                    Err(provision_error(ProvisionError::BootstrapSyncFailed))
                }
                Err(error) => Err(provision_error(error)),
            }
        }
        "replace-db-admin" => {
            let parsed =
                provisioning::parse_provision_args(command, args).map_err(provision_error)?;
            let provisioning::ProvisionCommand::ReplaceDbAdmin { state_dir } = parsed else {
                return Err(provision_error(ProvisionError::InvalidArguments));
            };
            // New password is accepted only through the echo-suppressed local
            // console seam; never from argv, environment, files or chat.
            let mut input = ConsoleSecretInput;
            let status =
                provisioning::replace_db_admin(&state_dir, &mut input).map_err(provision_error)?;
            println!("replace-db-admin {}", provisioning::format_status(&status));
            Ok(())
        }
        "provision-db-shutdown-generated" => {
            let parsed =
                provisioning::parse_provision_args(command, args).map_err(provision_error)?;
            let provisioning::ProvisionCommand::DbShutdownGenerated { state_dir } = parsed else {
                return Err(provision_error(ProvisionError::InvalidArguments));
            };
            let status = provisioning::provision_db_shutdown_generated(&state_dir)
                .map_err(provision_error)?;
            println!(
                "provision-db-shutdown-generated {}",
                provisioning::format_status(&status)
            );
            Ok(())
        }
        "provision-app-db" => {
            let parsed =
                provisioning::parse_provision_args(command, args).map_err(provision_error)?;
            let ProvisionCommand::AppDb {
                state_dir,
                username,
                database,
            } = parsed
            else {
                return Err(provision_error(ProvisionError::InvalidArguments));
            };
            let mut input = ConsoleSecretInput;
            let status =
                provisioning::provision_app_db(&state_dir, &username, &database, &mut input)
                    .map_err(provision_error)?;
            println!("provision-app-db {}", provisioning::format_status(&status));
            Ok(())
        }
        "provision-status" => {
            let parsed =
                provisioning::parse_provision_args(command, args).map_err(provision_error)?;
            let ProvisionCommand::Status { state_dir } = parsed else {
                return Err(provision_error(ProvisionError::InvalidArguments));
            };
            let status = provisioning::status(&state_dir).map_err(provision_error)?;
            println!("provision-status {}", provisioning::format_status(&status));
            Ok(())
        }
        "provision-runtime-control" => {
            let parsed =
                provisioning::parse_provision_args(command, args).map_err(provision_error)?;
            let ProvisionCommand::RuntimeControl { state_dir } = parsed else {
                return Err(provision_error(ProvisionError::InvalidArguments));
            };
            let status =
                provisioning::provision_runtime_control(&state_dir).map_err(provision_error)?;
            println!(
                "provision-runtime-control {}",
                provisioning::format_status(&status)
            );
            Ok(())
        }
        "provision-db-shutdown" => {
            let parsed =
                provisioning::parse_provision_args(command, args).map_err(provision_error)?;
            let ProvisionCommand::DbShutdown {
                state_dir,
                username,
                server_identity,
                install_root,
            } = parsed
            else {
                return Err(provision_error(ProvisionError::InvalidArguments));
            };
            let mut input = ConsoleSecretInput;
            let status = provisioning::provision_db_shutdown(
                &state_dir,
                &username,
                &server_identity,
                install_root,
                &mut input,
            )
            .map_err(provision_error)?;
            println!(
                "provision-db-shutdown {}",
                provisioning::format_status(&status)
            );
            Ok(())
        }
        "provision-db-shutdown-account" => {
            let parsed =
                provisioning::parse_provision_args(command, args).map_err(provision_error)?;
            let ProvisionCommand::DbShutdownAccount {
                state_dir,
                admin_username,
                install_root: _,
            } = parsed
            else {
                return Err(provision_error(ProvisionError::InvalidArguments));
            };
            let _ = admin_username;
            let identity = applymate_runtime_manager::mariadb_identity::load(&state_dir)
                .ok()
                .flatten()
                .ok_or_else(|| provision_error(ProvisionError::StateUnavailable))?;
            let executor =
                applymate_runtime_manager::db_shutdown::PinnedPortMysqlShutdownSqlExecutor {
                    port: identity.port,
                };
            let status = provisioning::provision_db_shutdown_account_from_admin_record(
                &state_dir, &executor,
            )
            .map_err(provision_error)?;
            println!(
                "provision-db-shutdown-account {}",
                provisioning::format_status(&status)
            );
            Ok(())
        }
        _ => Err(provision_error(ProvisionError::InvalidArguments)),
    }
}

fn cmd_serve(args: &[String]) -> Result<(), String> {
    let state_dir = state_dir_from(args)?.unwrap_or_else(state::default_state_dir);
    let install_root = applymate_runtime_manager::install_layout::install_root_from_args(args)
        .map_err(|err| err.to_string())?;
    let user_data_root = applymate_runtime_manager::install_layout::user_data_root_from_args(args)
        .map_err(|err| err.to_string())?;
    let mariadb_runtime =
        applymate_runtime_manager::install_layout::mariadb_runtime_from_args(args)
            .map_err(|err| err.to_string())?;
    let mariadb_config = applymate_runtime_manager::install_layout::mariadb_config_from_args(args)
        .map_err(|err| err.to_string())?;
    let mariadb_data = applymate_runtime_manager::install_layout::mariadb_data_from_args(args)
        .map_err(|err| err.to_string())?;
    let pipe_name = match option_value(args, "--pipe-name")? {
        Some(name) => name,
        None => state::pipe_name(&state_dir)?,
    };
    let request_timeout_ms =
        parse_option_u32(args, "--request-timeout-ms")?.unwrap_or(DEFAULT_REQUEST_TIMEOUT_MS);
    let response_timeout_ms =
        parse_option_u32(args, "--response-timeout-ms")?.unwrap_or(DEFAULT_RESPONSE_TIMEOUT_MS);
    let instances = parse_option_usize(args, "--instances")?.unwrap_or(8);

    let config = ServerConfig {
        state_dir,
        install_root,
        user_data_root,
        mariadb_runtime,
        mariadb_config,
        mariadb_data,
        pipe_name,
        request_timeout_ms,
        response_timeout_ms,
        instances,
    };
    server::run(&config)
}

fn state_dir_from(args: &[String]) -> Result<Option<PathBuf>, String> {
    Ok(option_value(args, "--state-dir")?.map(PathBuf::from))
}

fn option_value(args: &[String], key: &str) -> Result<Option<String>, String> {
    let prefix = format!("{}=", key);
    let mut index = 0;
    while index < args.len() {
        if let Some(value) = args[index].strip_prefix(&prefix) {
            if value.is_empty() {
                return Err(format!("{} requires a value", key));
            }
            return Ok(Some(value.to_string()));
        }
        if args[index] == key {
            let value = args
                .get(index + 1)
                .ok_or_else(|| format!("{} requires a value", key))?;
            if value.starts_with("--") {
                return Err(format!("{} requires a value", key));
            }
            return Ok(Some(value.clone()));
        }
        index += 1;
    }
    Ok(None)
}

fn parse_option_u32(args: &[String], key: &str) -> Result<Option<u32>, String> {
    match option_value(args, key)? {
        Some(value) => value
            .parse::<u32>()
            .map(Some)
            .map_err(|_| format!("{} must be a positive integer", key)),
        None => Ok(None),
    }
}

fn parse_option_usize(args: &[String], key: &str) -> Result<Option<usize>, String> {
    match option_value(args, key)? {
        Some(value) => value
            .parse::<usize>()
            .map(Some)
            .map_err(|_| format!("{} must be a positive integer", key)),
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_serve_never_selects_provisioning() {
        assert_eq!(command_kind(Some("serve")), CommandKind::Serve);
        assert_eq!(command_kind(Some("first-run")), CommandKind::FirstRun);
        assert_eq!(
            command_kind(Some("provision")),
            CommandKind::ControlProvision
        );
        assert_eq!(
            command_kind(Some("provision-status")),
            CommandKind::Provision
        );
        assert_eq!(command_kind(Some("start")), CommandKind::Unknown);
        assert_eq!(command_kind(None), CommandKind::Unknown);
    }
}
