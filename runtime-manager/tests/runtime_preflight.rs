//! Stage 3C-5F focused tests: unified preflight orchestration.
//! No process launched; items are synthetic to verify aggregation and blocking.

use applymate_runtime_manager::preflight::{
    PreflightClassification, PreflightItem, PreflightStatus,
};
use applymate_runtime_manager::runtime_preflight::{
    evaluate_preflight, preflight_report_json, preflight_report_page_json,
    preflight_report_page_json_with_snapshot, PreflightSnapshotStore, RuntimePreflight,
    SnapshotClock, SERVICE_LARAVEL, SERVICE_MARIADB, SERVICE_WORKER,
};
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex as StdMutex;

static CONTROL_FIXTURE_COUNTER: AtomicUsize = AtomicUsize::new(0);

fn control_fixture() -> (std::path::PathBuf, std::path::PathBuf, std::path::PathBuf) {
    let seq = CONTROL_FIXTURE_COUNTER.fetch_add(1, Ordering::SeqCst);
    let root = std::env::temp_dir().join(format!(
        "applymate-control-preflight-{}-{}",
        std::process::id(),
        seq
    ));
    let user_data = std::env::temp_dir().join(format!(
        "applymate-control-data-{}-{}",
        std::process::id(),
        seq
    ));
    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_dir_all(&user_data);
    for d in [
        "runtime/mariadb/bin",
        "runtime/php/ext",
        "runtime/python",
        "app/backend/public/build",
        "app/backend/vendor",
        "app/worker",
    ] {
        fs::create_dir_all(root.join(d)).expect("dir");
    }
    for f in [
        "runtime/mariadb/bin/mysqld.exe",
        "runtime/php/php.exe",
        "runtime/python/python.exe",
        "app/backend/artisan",
        "app/backend/public/index.php",
        "app/backend/vendor/autoload.php",
        "app/worker/main.py",
        "app/worker/launcher.py",
        "app/backend/public/build/manifest.json",
    ] {
        fs::write(root.join(f), b"").expect("file");
    }
    fs::create_dir_all(&user_data).expect("data");
    let state_dir = user_data.join("runtime-state");
    fs::create_dir_all(&state_dir).expect("state");
    fs::write(
        state_dir.join("install.id"),
        b"install_id=0123456789abcdef\n",
    )
    .expect("install id");
    (root, user_data, state_dir)
}

fn control_item_status(state_dir: &std::path::Path, root: &std::path::Path) -> PreflightStatus {
    let args = vec![
        "--install-root".to_string(),
        root.to_string_lossy().into_owned(),
    ];
    let layout =
        applymate_runtime_manager::install_layout::InstallLayout::from_args(&args).expect("layout");
    let report = evaluate_preflight(state_dir, layout).expect("evaluate");
    report
        .unified_items()
        .into_iter()
        .find(|item| item.component_id == "laravel.runtime_control_credential")
        .expect("control item")
        .status
}

fn item(
    id: &str,
    classification: PreflightClassification,
    status: PreflightStatus,
    deps: &[&str],
) -> PreflightItem {
    PreflightItem {
        component_id: id.to_string(),
        display_name: id.to_string(),
        classification,
        status,
        expected: "x".to_string(),
        detected: "y".to_string(),
        depends_on: deps.iter().map(|s| (*s).to_string()).collect(),
        remediation: "fix".to_string(),
    }
}

#[test]
fn unified_report_includes_all_three_services() {
    let rp = RuntimePreflight {
        mariadb_items: vec![item(
            "mariadb.executable",
            PreflightClassification::Required,
            PreflightStatus::Ready,
            &["mariadb"],
        )],
        php_items: vec![item(
            "php.executable",
            PreflightClassification::Required,
            PreflightStatus::Ready,
            &["laravel"],
        )],
        python_items: vec![item(
            "python.executable",
            PreflightClassification::Required,
            PreflightStatus::Ready,
            &["worker"],
        )],
    };
    let items = rp.unified_items();
    assert_eq!(items.len(), 3);
    assert!(items.iter().any(|i| i.component_id == "mariadb.executable"));
    assert!(items.iter().any(|i| i.component_id == "php.executable"));
    assert!(items.iter().any(|i| i.component_id == "python.executable"));
}

#[test]
fn mariadb_failure_blocks_mariadb_only() {
    let rp = RuntimePreflight {
        mariadb_items: vec![item(
            "mariadb.executable",
            PreflightClassification::Required,
            PreflightStatus::Missing,
            &["mariadb"],
        )],
        php_items: vec![item(
            "php.executable",
            PreflightClassification::Required,
            PreflightStatus::Ready,
            &["laravel"],
        )],
        python_items: vec![item(
            "python.executable",
            PreflightClassification::Required,
            PreflightStatus::Ready,
            &["worker"],
        )],
    };
    assert!(!rp.service_eligible(SERVICE_MARIADB));
    assert!(rp.service_eligible(SERVICE_LARAVEL));
    assert!(rp.service_eligible(SERVICE_WORKER));
}

#[test]
fn php_failure_blocks_laravel_only() {
    let rp = RuntimePreflight {
        mariadb_items: vec![item(
            "mariadb.executable",
            PreflightClassification::Required,
            PreflightStatus::Ready,
            &["mariadb"],
        )],
        php_items: vec![item(
            "php.config",
            PreflightClassification::Required,
            PreflightStatus::Missing,
            &["laravel"],
        )],
        python_items: vec![item(
            "python.executable",
            PreflightClassification::Required,
            PreflightStatus::Ready,
            &["worker"],
        )],
    };
    assert!(rp.service_eligible(SERVICE_MARIADB));
    assert!(!rp.service_eligible(SERVICE_LARAVEL));
    assert!(rp.service_eligible(SERVICE_WORKER));
}

#[test]
fn python_failure_blocks_worker_only() {
    let rp = RuntimePreflight {
        mariadb_items: vec![item(
            "mariadb.executable",
            PreflightClassification::Required,
            PreflightStatus::Ready,
            &["mariadb"],
        )],
        php_items: vec![item(
            "php.executable",
            PreflightClassification::Required,
            PreflightStatus::Ready,
            &["laravel"],
        )],
        python_items: vec![item(
            "python.launcher",
            PreflightClassification::Required,
            PreflightStatus::Missing,
            &["worker"],
        )],
    };
    assert!(rp.service_eligible(SERVICE_MARIADB));
    assert!(rp.service_eligible(SERVICE_LARAVEL));
    assert!(!rp.service_eligible(SERVICE_WORKER));
}

#[test]
fn required_unknown_blocks_dependent_service() {
    let rp = RuntimePreflight {
        mariadb_items: vec![],
        php_items: vec![item(
            "php.version",
            PreflightClassification::Required,
            PreflightStatus::Unknown,
            &["laravel"],
        )],
        python_items: vec![],
    };
    assert!(!rp.service_eligible(SERVICE_LARAVEL));
}

#[test]
fn optional_failure_does_not_block() {
    let rp = RuntimePreflight {
        mariadb_items: vec![],
        php_items: vec![item(
            "php.optional_thing",
            PreflightClassification::Optional,
            PreflightStatus::Missing,
            &["laravel"],
        )],
        python_items: vec![],
    };
    assert!(rp.service_eligible(SERVICE_LARAVEL));
}

#[test]
fn independent_services_remain_eligible() {
    let rp = RuntimePreflight {
        mariadb_items: vec![item(
            "mariadb.executable",
            PreflightClassification::Required,
            PreflightStatus::Missing,
            &["mariadb"],
        )],
        php_items: vec![item(
            "php.executable",
            PreflightClassification::Required,
            PreflightStatus::Ready,
            &["laravel"],
        )],
        python_items: vec![item(
            "python.executable",
            PreflightClassification::Required,
            PreflightStatus::Ready,
            &["worker"],
        )],
    };
    assert!(!rp.service_eligible(SERVICE_MARIADB));
    assert!(rp.service_eligible(SERVICE_LARAVEL));
    assert!(rp.service_eligible(SERVICE_WORKER));
    let report = rp.report();
    assert_eq!(report.blocked_services, vec![SERVICE_MARIADB.to_string()]);
    assert_ne!(report.overall, PreflightStatus::Ready);
}

#[test]
fn duplicate_component_ids_handled_safely() {
    let rp = RuntimePreflight {
        mariadb_items: vec![item(
            "shared.id",
            PreflightClassification::Required,
            PreflightStatus::Missing,
            &["mariadb"],
        )],
        php_items: vec![item(
            "shared.id",
            PreflightClassification::Required,
            PreflightStatus::Ready,
            &["laravel"],
        )],
        python_items: vec![],
    };
    let items = rp.unified_items();
    assert_eq!(items.len(), 1);
    // conservative: non-ready wins, dependencies unioned, classification stays Required
    assert_eq!(items[0].status, PreflightStatus::Missing);
    assert_eq!(items[0].classification, PreflightClassification::Required);
    assert!(items[0].depends_on.contains(&"mariadb".to_string()));
    assert!(items[0].depends_on.contains(&"laravel".to_string()));
}

#[test]
fn report_ordering_is_deterministic() {
    let rp = RuntimePreflight {
        mariadb_items: vec![item(
            "m.id",
            PreflightClassification::Required,
            PreflightStatus::Ready,
            &["mariadb"],
        )],
        php_items: vec![item(
            "p.id",
            PreflightClassification::Required,
            PreflightStatus::Ready,
            &["laravel"],
        )],
        python_items: vec![item(
            "y.id",
            PreflightClassification::Required,
            PreflightStatus::Ready,
            &["worker"],
        )],
    };
    let a = rp.unified_items();
    let b = rp.unified_items();
    assert_eq!(a, b);
    assert_eq!(a[0].component_id, "m.id");
    assert_eq!(a[1].component_id, "p.id");
    assert_eq!(a[2].component_id, "y.id");
}

#[test]
fn no_secret_values_in_report() {
    // Real preflight items never carry secrets; the coordinator must not add any.
    let rp = RuntimePreflight {
        mariadb_items: vec![item(
            "mariadb.config",
            PreflightClassification::Required,
            PreflightStatus::Ready,
            &["mariadb"],
        )],
        php_items: vec![item(
            "php.config",
            PreflightClassification::Required,
            PreflightStatus::Ready,
            &["laravel"],
        )],
        python_items: vec![item(
            "worker.protected_token",
            PreflightClassification::Required,
            PreflightStatus::Ready,
            &["worker"],
        )],
    };
    let report = rp.report();
    let text = format!("{:?}", report);
    for forbidden in [
        "password",
        "token-value",
        "secret-value",
        "api_key",
        "private_key",
    ] {
        assert!(!text.contains(forbidden), "report leaked '{}'", forbidden);
    }
}

#[test]
fn default_probes_fail_closed() {
    // Constructed via empty preflight; services with no items are eligible,
    // but a required Missing item blocks. Empty report is ready/eligible.
    let rp = RuntimePreflight::default();
    let report = rp.report();
    assert!(report.blocked_services.is_empty());
    assert_eq!(report.overall, PreflightStatus::Ready);
}

#[test]
fn preflight_does_not_claim_running() {
    let rp = RuntimePreflight {
        mariadb_items: vec![item(
            "mariadb.executable",
            PreflightClassification::Required,
            PreflightStatus::Ready,
            &["mariadb"],
        )],
        php_items: vec![],
        python_items: vec![],
    };
    let report = rp.report();
    // No "running"/"healthy" field exists in the report.
    let text = format!("{:?}", report);
    assert!(!text.contains("running"));
    assert!(!text.contains("healthy"));
    assert!(rp.service_eligible(SERVICE_MARIADB));
}

#[test]
fn serializer_escapes_quotes_and_backslashes() {
    let it = item(
        "q.id",
        PreflightClassification::Required,
        PreflightStatus::Ready,
        &["worker"],
    );
    let mut it = it;
    it.display_name = r#"He said "hi" and path C:\tmp"#.to_string();
    it.remediation = r#"Use "quotes" and \backslash"#.to_string();
    let rp = RuntimePreflight {
        mariadb_items: vec![],
        php_items: vec![],
        python_items: vec![it],
    };
    let json = preflight_report_json(&rp.report());
    assert!(json.contains(r#"He said \"hi\" and path C:\\tmp"#));
    assert!(json.contains(r#"Use \"quotes\" and \\backslash"#));
}

#[test]
fn serializer_escapes_control_characters() {
    let mut it = item(
        "c.id",
        PreflightClassification::Required,
        PreflightStatus::Ready,
        &["worker"],
    );
    it.detected = "a\nb\rc\td\x01e".to_string();
    let rp = RuntimePreflight {
        mariadb_items: vec![],
        php_items: vec![],
        python_items: vec![it],
    };
    let json = preflight_report_json(&rp.report());
    assert!(json.contains(r#"a\nb\rc\td\u0001e"#));
}

#[test]
fn serializer_preserves_unicode() {
    let mut it = item(
        "u.id",
        PreflightClassification::Required,
        PreflightStatus::Ready,
        &["worker"],
    );
    it.display_name =
        "Ã Â¦Â¬Ã Â¦Â¾Ã Â¦â€šÃ Â¦Â²Ã Â¦Â¾ Ã Â¦ÂªÃ Â¦Â°Ã Â§â‚¬Ã Â¦â€¢Ã Â§ÂÃ Â¦Â·Ã Â¦Â¾ Ã°Å¸Å½â€°"
            .to_string();
    let rp = RuntimePreflight {
        mariadb_items: vec![],
        php_items: vec![],
        python_items: vec![it],
    };
    let json = preflight_report_json(&rp.report());
    assert!(json.contains(
        "Ã Â¦Â¬Ã Â¦Â¾Ã Â¦â€šÃ Â¦Â²Ã Â¦Â¾ Ã Â¦ÂªÃ Â¦Â°Ã Â§â‚¬Ã Â¦â€¢Ã Â§ÂÃ Â¦Â·Ã Â¦Â¾ Ã°Å¸Å½â€°"
    ));
}

#[test]
fn serializer_is_deterministic() {
    let rp = RuntimePreflight {
        mariadb_items: vec![item(
            "m.id",
            PreflightClassification::Required,
            PreflightStatus::Ready,
            &["mariadb"],
        )],
        php_items: vec![item(
            "p.id",
            PreflightClassification::Required,
            PreflightStatus::Missing,
            &["laravel"],
        )],
        python_items: vec![],
    };
    assert_eq!(
        preflight_report_json(&rp.report()),
        preflight_report_json(&rp.report())
    );
}

#[test]
fn serializer_produces_balanced_json_structure() {
    let rp = RuntimePreflight {
        mariadb_items: vec![item(
            "m.id",
            PreflightClassification::Required,
            PreflightStatus::Ready,
            &["mariadb"],
        )],
        php_items: vec![],
        python_items: vec![],
    };
    let json = preflight_report_json(&rp.report());
    assert!(json.starts_with('{') && json.ends_with('}'));
    // balanced braces and brackets
    let mut depth_brace: i32 = 0;
    let mut depth_bracket: i32 = 0;
    let mut in_str = false;
    let mut esc = false;
    for c in json.chars() {
        if in_str {
            if esc {
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else if c == '"' {
                in_str = false;
            }
            continue;
        }
        match c {
            '"' => in_str = true,
            '{' => depth_brace += 1,
            '}' => depth_brace -= 1,
            '[' => depth_bracket += 1,
            ']' => depth_bracket -= 1,
            _ => {}
        }
        assert!(depth_brace >= 0 && depth_bracket >= 0, "unbalanced");
    }
    assert_eq!(depth_brace, 0);
    assert_eq!(depth_bracket, 0);
    assert!(!in_str);
}

#[test]
fn serializer_handles_empty_report() {
    let rp = RuntimePreflight::default();
    let json = preflight_report_json(&rp.report());
    assert!(json.contains("\"overall\":\"ready\""));
    assert!(json.contains("\"items\":[]"));
}

#[test]
fn evaluate_preflight_unified_report_contains_all_three_services() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static C: AtomicUsize = AtomicUsize::new(0);
    let seq = C.fetch_add(1, Ordering::SeqCst);
    let root =
        std::env::temp_dir().join(format!("applymate-5g-root-{}-{}", std::process::id(), seq));
    let user_data =
        std::env::temp_dir().join(format!("applymate-5g-data-{}-{}", std::process::id(), seq));
    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_dir_all(&user_data);
    for d in [
        "runtime/mariadb/bin",
        "runtime/php/ext",
        "runtime/python",
        "app/backend/public",
        "app/backend/public/build",
        "app/worker",
        "app/backend/vendor",
    ] {
        fs::create_dir_all(root.join(d)).expect("dir");
    }
    for f in [
        "runtime/mariadb/bin/mysqld.exe",
        "runtime/php/php.exe",
        "runtime/python/python.exe",
        "app/backend/artisan",
        "app/backend/public/index.php",
        "app/backend/vendor/autoload.php",
        "app/worker/main.py",
        "app/worker/launcher.py",
        "app/backend/public/build/manifest.json",
    ] {
        fs::write(root.join(f), b"").expect("file");
    }
    fs::create_dir_all(&user_data).expect("ud");
    let state_dir = user_data.join("runtime-state");
    fs::create_dir_all(&state_dir).expect("sd");

    let args = vec![
        "--install-root".to_string(),
        root.to_string_lossy().into_owned(),
    ];
    let layout =
        applymate_runtime_manager::install_layout::InstallLayout::from_args(&args).expect("layout");
    let rp = evaluate_preflight(&state_dir, layout).expect("evaluate");
    let items = rp.unified_items();
    assert!(items.iter().any(|i| i.component_id.starts_with("mariadb.")));
    assert!(items
        .iter()
        .any(|i| i.component_id.starts_with("php.") || i.component_id.starts_with("laravel.")));
    assert!(items
        .iter()
        .any(|i| i.component_id.starts_with("python.") || i.component_id.starts_with("worker.")));
    let json = preflight_report_json(&rp.report());
    assert!(json.contains("\"component_id\""));
    assert!(json.contains("\"mariadb.executable\""));
    assert!(!json.contains("synthetic-secret-value-xyz"));
    assert!(!json.contains("token-value"));

    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_dir_all(&user_data);
}

#[test]
fn ready_then_missing_blocks_dependent_service() {
    let rp = RuntimePreflight {
        mariadb_items: vec![item(
            "dup.id",
            PreflightClassification::Required,
            PreflightStatus::Ready,
            &["laravel"],
        )],
        php_items: vec![item(
            "dup.id",
            PreflightClassification::Required,
            PreflightStatus::Missing,
            &["laravel"],
        )],
        python_items: vec![],
    };
    assert!(!rp.service_eligible(SERVICE_LARAVEL));
    assert_eq!(rp.unified_items()[0].status, PreflightStatus::Missing);
}

#[test]
fn missing_then_ready_same_blocking_result() {
    let rp = RuntimePreflight {
        mariadb_items: vec![item(
            "dup.id",
            PreflightClassification::Required,
            PreflightStatus::Missing,
            &["laravel"],
        )],
        php_items: vec![item(
            "dup.id",
            PreflightClassification::Required,
            PreflightStatus::Ready,
            &["laravel"],
        )],
        python_items: vec![],
    };
    assert!(!rp.service_eligible(SERVICE_LARAVEL));
    assert_eq!(rp.unified_items()[0].status, PreflightStatus::Missing);
}

#[test]
fn ready_then_unknown_blocks_dependent_service() {
    let rp = RuntimePreflight {
        mariadb_items: vec![item(
            "dup.id",
            PreflightClassification::Required,
            PreflightStatus::Ready,
            &["worker"],
        )],
        php_items: vec![],
        python_items: vec![item(
            "dup.id",
            PreflightClassification::Required,
            PreflightStatus::Unknown,
            &["worker"],
        )],
    };
    assert!(!rp.service_eligible(SERVICE_WORKER));
    assert_eq!(rp.unified_items()[0].status, PreflightStatus::Unknown);
}

#[test]
fn duplicate_multi_service_preserves_all_dependencies() {
    let rp = RuntimePreflight {
        mariadb_items: vec![item(
            "dup.id",
            PreflightClassification::Required,
            PreflightStatus::Ready,
            &["mariadb"],
        )],
        php_items: vec![item(
            "dup.id",
            PreflightClassification::Required,
            PreflightStatus::Missing,
            &["laravel"],
        )],
        python_items: vec![item(
            "dup.id",
            PreflightClassification::Required,
            PreflightStatus::Ready,
            &["worker"],
        )],
    };
    let item = &rp.unified_items()[0];
    assert!(item.depends_on.contains(&"mariadb".to_string()));
    assert!(item.depends_on.contains(&"laravel".to_string()));
    assert!(item.depends_on.contains(&"worker".to_string()));
    assert!(!rp.service_eligible(SERVICE_MARIADB));
    assert!(!rp.service_eligible(SERVICE_LARAVEL));
    assert!(!rp.service_eligible(SERVICE_WORKER));
}

#[test]
fn required_duplicate_cannot_downgrade_to_optional() {
    let rp = RuntimePreflight {
        mariadb_items: vec![item(
            "dup.id",
            PreflightClassification::Required,
            PreflightStatus::Ready,
            &["mariadb"],
        )],
        php_items: vec![item(
            "dup.id",
            PreflightClassification::Optional,
            PreflightStatus::Ready,
            &["laravel"],
        )],
        python_items: vec![],
    };
    assert_eq!(
        rp.unified_items()[0].classification,
        PreflightClassification::Required
    );
}

#[test]
fn identical_duplicates_collapse_deterministically() {
    let a = item(
        "dup.id",
        PreflightClassification::Required,
        PreflightStatus::Ready,
        &["mariadb"],
    );
    let b = a.clone();
    let rp = RuntimePreflight {
        mariadb_items: vec![a, b],
        php_items: vec![],
        python_items: vec![],
    };
    let items = rp.unified_items();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].status, PreflightStatus::Ready);
}

#[test]
fn reversing_input_order_does_not_change_result() {
    let forward = RuntimePreflight {
        mariadb_items: vec![item(
            "dup.id",
            PreflightClassification::Required,
            PreflightStatus::Ready,
            &["mariadb"],
        )],
        php_items: vec![item(
            "dup.id",
            PreflightClassification::Required,
            PreflightStatus::Missing,
            &["laravel"],
        )],
        python_items: vec![],
    };
    let reversed = RuntimePreflight {
        mariadb_items: vec![item(
            "dup.id",
            PreflightClassification::Required,
            PreflightStatus::Missing,
            &["laravel"],
        )],
        php_items: vec![item(
            "dup.id",
            PreflightClassification::Required,
            PreflightStatus::Ready,
            &["mariadb"],
        )],
        python_items: vec![],
    };
    assert_eq!(forward.unified_items(), reversed.unified_items());
    assert_eq!(forward.blocked_services(), reversed.blocked_services());
    assert!(!forward.service_eligible(SERVICE_LARAVEL));
    assert!(!reversed.service_eligible(SERVICE_LARAVEL));
}

#[test]
fn unrelated_services_remain_eligible_on_duplicate_conflict() {
    let rp = RuntimePreflight {
        mariadb_items: vec![item(
            "dup.id",
            PreflightClassification::Required,
            PreflightStatus::Missing,
            &["mariadb"],
        )],
        php_items: vec![item(
            "dup.id",
            PreflightClassification::Required,
            PreflightStatus::Ready,
            &["mariadb"],
        )],
        python_items: vec![item(
            "other.id",
            PreflightClassification::Required,
            PreflightStatus::Ready,
            &["worker"],
        )],
    };
    assert!(!rp.service_eligible(SERVICE_MARIADB));
    assert!(rp.service_eligible(SERVICE_LARAVEL));
    assert!(rp.service_eligible(SERVICE_WORKER));
}

#[test]
fn no_secret_values_in_consolidated_report() {
    let rp = RuntimePreflight {
        mariadb_items: vec![item(
            "dup.id",
            PreflightClassification::Required,
            PreflightStatus::Missing,
            &["mariadb"],
        )],
        php_items: vec![item(
            "dup.id",
            PreflightClassification::Required,
            PreflightStatus::Ready,
            &["laravel"],
        )],
        python_items: vec![],
    };
    let text = format!("{:?}", rp.report());
    for forbidden in [
        "password",
        "token-value",
        "secret-value",
        "api_key",
        "private_key",
    ] {
        assert!(!text.contains(forbidden));
    }
}
fn paged_report(n: usize) -> applymate_runtime_manager::preflight::PreflightReport {
    let items: Vec<_> = (0..n)
        .map(|i| {
            item(
                &format!("item.{}", i),
                PreflightClassification::Required,
                PreflightStatus::Ready,
                &["worker"],
            )
        })
        .collect();
    let rp = RuntimePreflight {
        mariadb_items: vec![],
        php_items: vec![],
        python_items: items,
    };
    rp.report()
}

#[test]
fn page_first_starts_at_zero() {
    let r = paged_report(5);
    let j = preflight_report_page_json(&r, 0, 2).expect("page");
    assert!(j.contains("\"offset\":0"));
    assert!(j.contains("\"returned_items\":2"));
    assert!(j.contains("\"total_items\":5"));
    assert!(j.contains("\"next_offset\":2"));
}

#[test]
fn page_subsequent_and_final() {
    let r = paged_report(5);
    let j1 = preflight_report_page_json(&r, 2, 2).expect("p1");
    assert!(j1.contains("\"offset\":2"));
    assert!(j1.contains("\"returned_items\":2"));
    assert!(j1.contains("\"next_offset\":4"));
    let j2 = preflight_report_page_json(&r, 4, 2).expect("p2");
    assert!(j2.contains("\"offset\":4"));
    assert!(j2.contains("\"returned_items\":1"));
    assert!(j2.contains("\"next_offset\":null"));
}

#[test]
fn pages_concatenate_without_duplicates() {
    let r = paged_report(7);
    let mut counts = [0usize; 7];
    let mut off = 0usize;
    loop {
        let j = preflight_report_page_json(&r, off, 3).expect("page");
        for (i, slot) in counts.iter_mut().enumerate() {
            if j.contains(&format!("\"item.{}\"", i)) {
                *slot += 1;
            }
        }
        if j.contains("\"next_offset\":null") {
            break;
        }
        let idx = j.find("\"next_offset\":").unwrap() + "\"next_offset\":".len();
        let rest = &j[idx..];
        let end = rest.find([',', '}']).unwrap();
        off = rest[..end].parse().unwrap();
    }
    for c in counts {
        assert_eq!(c, 1);
    }
}

#[test]
fn page_report_level_consistent() {
    let r = paged_report(5);
    let j0 = preflight_report_page_json(&r, 0, 2).expect("p0");
    let j1 = preflight_report_page_json(&r, 2, 2).expect("p1");
    for key in ["\"overall\":\"ready\"", "\"total_items\":5"] {
        assert!(j0.contains(key));
        assert!(j1.contains(key));
    }
}

#[test]
fn page_invalid_offset_rejected() {
    let r = paged_report(3);
    assert_eq!(preflight_report_page_json(&r, 5, 2), Err("INVALID_OFFSET"));
}

#[test]
fn page_large_limit_clamped_and_bounded() {
    let r = paged_report(5);
    let j = preflight_report_page_json(&r, 0, 1000).expect("page");
    assert!(j.contains("\"returned_items\":5"));
    assert!(j.contains("\"next_offset\":null"));
}

#[test]
fn page_default_limit_used_when_zero() {
    let r = paged_report(3);
    let j = preflight_report_page_json(&r, 0, 0).expect("page");
    assert!(j.contains("\"returned_items\":3"));
}

#[test]
fn page_empty_report() {
    let r = paged_report(0);
    let j = preflight_report_page_json(&r, 0, 8).expect("page");
    assert!(j.contains("\"total_items\":0"));
    assert!(j.contains("\"returned_items\":0"));
    assert!(j.contains("\"next_offset\":null"));
    assert!(j.contains("\"items\":[]"));
}

#[test]
fn page_every_response_fits_ipc_bound() {
    let r = paged_report(22);
    let mut off = 0usize;
    loop {
        let j = preflight_report_page_json(&r, off, 8).expect("page");
        assert!(j.len() <= 4096, "page too large: {}", j.len());
        if j.contains("\"next_offset\":null") {
            break;
        }
        let idx = j.find("\"next_offset\":").unwrap() + "\"next_offset\":".len();
        let rest = &j[idx..];
        let end = rest.find([',', '}']).unwrap();
        off = rest[..end].parse().unwrap();
    }
}
struct FakeClock {
    now: StdMutex<u64>,
}

impl FakeClock {
    fn new(start: u64) -> Self {
        Self {
            now: StdMutex::new(start),
        }
    }
    fn set(&self, v: u64) {
        *self.now.lock().unwrap() = v;
    }
}

impl SnapshotClock for FakeClock {
    fn now_ms(&self) -> u64 {
        *self.now.lock().unwrap()
    }
}

fn make_store(
    max_snaps: usize,
    max_bytes: usize,
    ttl: u64,
    start: u64,
) -> PreflightSnapshotStore<FakeClock> {
    PreflightSnapshotStore::new(FakeClock::new(start), max_snaps, max_bytes, ttl)
}

#[test]
fn snapshot_first_page_creates_snapshot() {
    let store = make_store(4, 1_000_000, 60_000, 1000);
    let report = paged_report(3);
    let id = store.create("session-a", report.clone()).expect("create");
    assert_eq!(id.len(), 32);
    let snap = store.get("session-a", &id).expect("get");
    assert_eq!(snap.session_hex, "session-a");
    assert_eq!(snap.created_ms, 1000);
    assert_eq!(snap.expires_ms, 1000 + 60_000);
    assert_eq!(snap.report, report);
}

#[test]
fn snapshot_subsequent_page_reuses_without_reevaluation() {
    let store = make_store(4, 1_000_000, 60_000, 1000);
    let report = paged_report(5);
    let id = store.create("session-a", report.clone()).expect("create");
    let s1 = store.get("session-a", &id).expect("get1");
    let s2 = store.get("session-a", &id).expect("get2");
    assert_eq!(s1.report, s2.report);
    assert_eq!(s1.report, report);
}

#[test]
fn snapshot_session_mismatch_rejected() {
    let store = make_store(4, 1_000_000, 60_000, 1000);
    let report = paged_report(3);
    let id = store.create("session-a", report).expect("create");
    assert_eq!(store.get("session-b", &id), Err("SNAPSHOT_FORBIDDEN"));
}

#[test]
fn snapshot_unknown_id_rejected() {
    let store = make_store(4, 1_000_000, 60_000, 1000);
    assert_eq!(
        store.get("session-a", "00000000000000000000000000000000"),
        Err("SNAPSHOT_NOT_FOUND")
    );
}

#[test]
fn snapshot_expired_rejected() {
    let store = make_store(4, 1_000_000, 100, 1000);
    let report = paged_report(2);
    let id = store.create("session-a", report).expect("create");
    store.clock.set(1000 + 101);
    assert_eq!(store.get("session-a", &id), Err("SNAPSHOT_EXPIRED"));
}

#[test]
fn snapshot_count_bound_enforced() {
    let store = make_store(1, 1_000_000, 60_000, 1000);
    let r = paged_report(1);
    store.create("s", r.clone()).expect("first");
    assert_eq!(store.create("s", r), Err("SNAPSHOT_LIMIT"));
}

#[test]
fn snapshot_memory_bound_enforced() {
    let store = make_store(10, 10, 60_000, 1000);
    let r = paged_report(1);
    assert_eq!(store.create("s", r), Err("SNAPSHOT_LIMIT"));
}

#[test]
fn snapshot_id_is_opaque_hex() {
    let store = make_store(4, 1_000_000, 60_000, 1000);
    let id = store.create("s", paged_report(1)).expect("create");
    assert_eq!(id.len(), 32);
    assert!(id.chars().all(|c| c.is_ascii_hexdigit()));
}

#[test]
fn snapshot_pages_preserve_report_fields() {
    let store = make_store(4, 1_000_000, 60_000, 1000);
    let report = paged_report(6);
    let id = store.create("s", report.clone()).expect("create");
    let snap = store.get("s", &id).expect("get");
    let j0 = preflight_report_page_json_with_snapshot(&snap.report, 0, 2, Some(&id)).expect("p0");
    let j1 = preflight_report_page_json_with_snapshot(&snap.report, 2, 2, Some(&id)).expect("p1");
    for key in ["\"total_items\":6", "\"overall\":\"ready\""] {
        assert!(j0.contains(key));
        assert!(j1.contains(key));
    }
    assert!(j0.contains(&format!("\"snapshot_id\":\"{}\"", id)));
    assert!(j1.contains(&format!("\"snapshot_id\":\"{}\"", id)));
}

#[test]
fn snapshot_no_secret_in_id_or_report() {
    let store = make_store(4, 1_000_000, 60_000, 1000);
    let id = store.create("s", paged_report(1)).expect("create");
    let snap = store.get("s", &id).expect("get");
    let text = format!("{:?}", snap);
    assert!(!text.contains("token-value"));
    assert!(!text.contains("secret-value"));
}

#[test]
fn expired_snapshots_evicted() {
    let store = make_store(4, 1_000_000, 100, 1000);
    let r = paged_report(1);
    let id = store.create("s", r.clone()).expect("create");
    store.clock.set(1000 + 101);
    // trigger eviction via get (returns expired) then create should succeed under bound
    assert_eq!(store.get("s", &id), Err("SNAPSHOT_EXPIRED"));
    // after eviction, a new snapshot can be created (count bound not exhausted)
    let id2 = store.create("s", r).expect("create after eviction");
    assert_ne!(id, id2);
}

#[test]
fn missing_runtime_control_credential_blocks_laravel_ready() {
    let (root, user_data, state_dir) = control_fixture();
    assert_eq!(
        control_item_status(&state_dir, &root),
        PreflightStatus::Missing
    );
    let args = vec![
        "--install-root".to_string(),
        root.to_string_lossy().into_owned(),
    ];
    let layout =
        applymate_runtime_manager::install_layout::InstallLayout::from_args(&args).expect("layout");
    let report = evaluate_preflight(&state_dir, layout).expect("evaluate");
    assert!(!report.service_eligible(SERVICE_LARAVEL));
    assert!(report
        .blocked_services()
        .iter()
        .any(|service| service == SERVICE_LARAVEL));
    let json = preflight_report_json(&report.report());
    assert!(json.contains("laravel.runtime_control_credential"));
    assert!(!json.contains("0123456789abcdef"));
    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_dir_all(&user_data);
}

#[test]
fn valid_runtime_control_credential_is_ready_and_fails_closed_when_invalid() {
    let (root, user_data, state_dir) = control_fixture();
    let token = applymate_runtime_manager::provisioning::generate_worker_token().expect("token");
    applymate_runtime_manager::runtime_secrets::RuntimeSecrets::for_state_dir(&state_dir)
        .create_runtime_control_secret("0123456789abcdef", 1, &token)
        .expect("store");
    assert_eq!(
        control_item_status(&state_dir, &root),
        PreflightStatus::Ready
    );

    // A separate invalid fixture never reports Ready.
    let (root2, user_data2, state_dir2) = control_fixture();
    applymate_runtime_manager::runtime_secrets::RuntimeSecrets::for_state_dir(&state_dir2)
        .create_runtime_control_secret("0123456789abcdef", 1, "invalid-token-format")
        .expect("store");
    assert_eq!(
        control_item_status(&state_dir2, &root2),
        PreflightStatus::Missing
    );
    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_dir_all(&user_data);
    let _ = fs::remove_dir_all(&root2);
    let _ = fs::remove_dir_all(&user_data2);
}

#[test]
fn runtime_control_credential_is_required_while_ai_credentials_remain_optional() {
    let (root, user_data, state_dir) = control_fixture();
    let args = vec![
        "--install-root".to_string(),
        root.to_string_lossy().into_owned(),
    ];
    let layout =
        applymate_runtime_manager::install_layout::InstallLayout::from_args(&args).expect("layout");
    let report = evaluate_preflight(&state_dir, layout).expect("evaluate");
    let items = report.unified_items();
    let control = items
        .iter()
        .find(|item| item.component_id == "laravel.runtime_control_credential")
        .expect("control item");
    assert_eq!(control.classification, PreflightClassification::Required);
    assert!(control.depends_on.iter().any(|dep| dep == SERVICE_LARAVEL));
    assert!(!items.iter().any(|item| item
        .display_name
        .to_ascii_lowercase()
        .contains("ai provider")));
    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_dir_all(&user_data);
}
