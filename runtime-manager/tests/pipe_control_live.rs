//! Isolated live check of the production control-pipe client.
//! Set APPLYMATE_TEST_STATE to a prepared isolated state directory.
//! No secret values are printed.

use std::path::Path;
use std::time::Duration;

#[test]
fn production_client_completes_authenticated_hello() {
    let Ok(dir) = std::env::var("APPLYMATE_TEST_STATE") else {
        eprintln!("APPLYMATE_TEST_STATE not set; skipping");
        return;
    };
    let response = applymate_runtime_manager::pipe_control::call(
        Path::new(&dir),
        "hello",
        Duration::from_secs(5),
    )
    .expect("production hello");
    assert_eq!(response.code, "OK");
    assert!(response.data.contains("\"session_hex\":\""));
}
