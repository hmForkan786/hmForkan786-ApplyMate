//! ApplyMate Runtime Manager helper library (Stage 1).
//!
//! Modules are intentionally narrow: this stage provides authenticated local
//! IPC only. No process supervision, service control or Tauri integration.

pub mod activity;
pub mod adoption;
pub mod app_key;
pub mod app_key_auth;
pub mod auth;
pub mod command_supervision;
pub mod control_client;
pub mod control_pipe_auth;
pub mod db_accounts;
pub mod db_probe;
pub mod db_secret_provider;
pub mod db_shutdown;
pub mod diagnostics;
pub mod first_run;
pub mod first_run_cli;
pub mod first_run_complete;
pub mod identity;
pub mod install_layout;
pub mod lifecycle;
pub mod lifecycle_state {
    pub use crate::lifecycle::*;
}
pub mod state_machine {
    pub use crate::lifecycle::*;
}
pub mod inspect;
pub mod job_object;
pub mod laravel_probe;
pub mod logging;
pub mod mariadb_bootstrap;
pub mod mariadb_config;
pub mod mariadb_identity;
pub mod mariadb_init;
pub mod migration_caller;
pub mod operation_guard;
pub mod orchestration;
pub mod php_config;
pub mod pipe_control;
pub mod port;
pub mod port_alloc;
pub mod preflight;
pub mod process_registry;
pub mod protected_secret;
pub mod protocol;
pub mod provisioning;
pub mod python_config;
pub mod quarantine;
pub mod readiness;
pub mod recovery;
pub mod replay;
pub mod runtime_preflight;
pub mod runtime_secrets;
pub mod runtime_state;
pub mod server;
pub mod service_spec;
pub mod start_lifecycle;
pub mod startup_plan;
pub mod state;
pub mod stop_lifecycle;
pub mod win;
pub mod worker_probe;
pub mod worker_secret_provider;
