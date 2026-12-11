fn main() {
    // Declare the compiled-in application commands so tauri-build generates a
    // permission manifest for them. Remote (loopback HTTP) origins require an
    // explicit ACL, so the capability must reference these generated
    // `allow-<command>` permissions. Keep this list limited to the Runtime
    // Manager commands plus the sanitized client-log command.
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(
            tauri_build::AppManifest::new().commands(&[
                "runtime_status",
                "runtime_preflight",
                "runtime_health",
                "runtime_logs",
                "runtime_start",
                "runtime_stop",
                "runtime_first_run_complete",
                "log_client_event",
            ]),
        ),
    )
    .expect("failed to run tauri-build");
}
