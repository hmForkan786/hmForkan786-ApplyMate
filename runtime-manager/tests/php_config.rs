//! Stage 3C-5D focused tests: PHP configuration and preflight integration.
//! Temporary fixtures only; no PHP process is launched.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use applymate_runtime_manager::install_layout::InstallLayout;
use applymate_runtime_manager::php_config::{
    ensure_generated, generate, paths_from_layout, php_preflight, read_existing, validate_config,
    validate_config_path_confined, validate_content, validate_extension_dir_confined,
    GeneratedPhpConfigState, NoPhpProbe, PhpConfig, PhpConfigError, PhpProbe, PhpProbeError,
    PhpVersion, REQUIRED_EXTENSIONS,
};
use applymate_runtime_manager::preflight::{PreflightClassification, PreflightStatus};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct Fixture {
    root: PathBuf,
    user_data: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let seq = COUNTER.fetch_add(1, Ordering::SeqCst);
        let root =
            std::env::temp_dir().join(format!("applymate-5d-root-{}-{}", std::process::id(), seq));
        let user_data =
            std::env::temp_dir().join(format!("applymate-5d-data-{}-{}", std::process::id(), seq));
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&user_data);
        for d in [
            "runtime/php/ext",
            "runtime/mariadb/bin",
            "runtime/python",
            "app/backend/public",
            "app/worker",
        ] {
            fs::create_dir_all(root.join(d)).expect("fixture dir");
        }
        fs::write(root.join("runtime/php/php.exe"), b"").expect("php exe");
        fs::write(root.join("runtime/mariadb/bin/mysqld.exe"), b"").expect("mariadb exe");
        fs::write(root.join("runtime/python/python.exe"), b"").expect("python exe");
        fs::write(root.join("runtime/php/ext/php (placeholder).dll"), b"").ok();
        fs::create_dir_all(root.join("app/backend/vendor")).expect("vendor dir");
        fs::write(root.join("app/backend/artisan"), b"").expect("artisan");
        fs::write(root.join("app/backend/public/index.php"), b"").expect("index");
        fs::write(root.join("app/backend/vendor/autoload.php"), b"").expect("autoload");
        fs::create_dir_all(root.join("app/backend/public/build")).expect("build dir");
        fs::write(root.join("app/backend/public/build/manifest.json"), b"{}").expect("manifest");
        fs::create_dir_all(&user_data).expect("user data");
        Self { root, user_data }
    }

    fn layout(&self) -> InstallLayout {
        InstallLayout::from_roots(self.root.clone(), self.user_data.clone()).expect("layout")
    }

    fn config(&self) -> PhpConfig {
        let mut c = paths_from_layout(&self.layout());
        c.php_executable = self.root.join("runtime/php/php.exe");
        c.extension_dir = self.root.join("runtime/php/ext");
        c
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
        let _ = fs::remove_dir_all(&self.user_data);
    }
}

struct FakeProbe {
    version: Option<PhpVersion>,
    extensions: Option<Vec<String>>,
}

impl PhpProbe for FakeProbe {
    fn version(
        &self,
        _php: &std::path::Path,
        _cfg: Option<&std::path::Path>,
    ) -> Result<PhpVersion, PhpProbeError> {
        self.version.clone().ok_or(PhpProbeError::Unavailable)
    }
    fn extensions(
        &self,
        _php: &std::path::Path,
        _cfg: Option<&std::path::Path>,
    ) -> Result<Vec<String>, PhpProbeError> {
        self.extensions.clone().ok_or(PhpProbeError::Unavailable)
    }
}

#[test]
fn config_generation_and_validation() {
    let fixture = Fixture::new();
    let config = fixture.config();
    let text = generate(&config).expect("generate");
    assert!(text.contains("extension_dir = "));
    assert!(text.contains("extension=pdo_mysql"));
    for ext in ["ctype", "dom", "mbstring", "zlib"] {
        assert!(text.contains(&format!("extension={}", ext)));
    }
    assert!(text.contains("upload_max_filesize = 10M"));
    assert!(text.contains("post_max_size = 12M"));
    assert!(text.contains("memory_limit = 256M"));
    validate_content(&text).expect("validate");
}

#[test]
fn required_extension_inventory_and_pdo_mysql_enforcement() {
    assert!(REQUIRED_EXTENSIONS.contains(&"pdo_mysql"));
    assert!(REQUIRED_EXTENSIONS.contains(&"ctype"));
    assert!(REQUIRED_EXTENSIONS.contains(&"zlib"));
    let mut cfg = Fixture::new().config();
    cfg.extensions = vec!["ctype".to_string()];
    assert!(matches!(
        validate_config(&cfg),
        Err(PhpConfigError::MissingExtension { .. })
    ));
    cfg.extensions.push("pdo_mysql".to_string());
    // validate_config only checks pdo_mysql presence in the extensions list
    assert!(validate_config(&cfg).is_ok());
}

#[test]
fn extension_dir_and_config_path_confinement() {
    let fixture = Fixture::new();
    let layout = fixture.layout();
    let config = fixture.config();
    validate_extension_dir_confined(layout.install_root(), &config.extension_dir)
        .expect("confined ext");
    validate_config_path_confined(layout.user_data_root(), &config.config_path)
        .expect("confined cfg");

    let outside_ext = std::env::temp_dir().join("outside-ext");
    assert!(matches!(
        validate_extension_dir_confined(layout.install_root(), &outside_ext),
        Err(PhpConfigError::ExtensionDirNotConfined { .. })
    ));
    let outside_cfg = std::env::temp_dir().join("outside.ini");
    assert!(matches!(
        validate_config_path_confined(layout.user_data_root(), &outside_cfg),
        Err(PhpConfigError::PathOutsideRoot { .. })
    ));
}

#[test]
fn secret_absence_in_generated_config() {
    let fixture = Fixture::new();
    let text = generate(&fixture.config()).expect("generate");
    let lower = text.to_ascii_lowercase();
    for word in ["password", "secret", "api_key", "private_key"] {
        assert!(!lower.contains(word), "secret-like '{}' in php.ini", word);
    }
}

#[test]
fn existing_config_preserved_and_validated() {
    let fixture = Fixture::new();
    let config = fixture.config();
    let path = &config.config_path;
    fs::create_dir_all(path.parent().expect("parent")).expect("dir");
    let original = generate(&config).expect("generate");
    fs::write(path, &original).expect("write");
    let read = read_existing(path).expect("read").expect("present");
    assert_eq!(read, original);
    assert_eq!(fs::read_to_string(path).expect("reread"), original);

    fs::write(path, "[PHP]\nextension_dir = \"x\"\n").expect("write invalid");
    assert!(read_existing(path).is_err());
    assert_eq!(
        fs::read_to_string(path).expect("reread"),
        "[PHP]\nextension_dir = \"x\"\n"
    );
}

#[test]
fn php_version_policy() {
    let v = PhpVersion {
        major: 8,
        minor: 4,
        patch: 24,
    };
    assert!(v.meets_minimum());
    assert!(v.matches_target());
    let v2 = PhpVersion {
        major: 8,
        minor: 1,
        patch: 0,
    };
    assert!(!v2.meets_minimum());
    assert!(!v2.matches_target());
    let v3 = PhpVersion {
        major: 8,
        minor: 2,
        patch: 0,
    };
    assert!(v3.meets_minimum());
    assert!(!v3.matches_target());
}

#[test]
fn no_php_probe_fails_closed() {
    let probe = NoPhpProbe;
    let fixture = Fixture::new();
    let config = fixture.config();
    assert!(probe.version(&config.php_executable, None).is_err());
    assert!(probe.extensions(&config.php_executable, None).is_err());
}

#[test]
fn preflight_missing_runtime_blocks_laravel_only() {
    let fixture = Fixture::new();
    let layout = fixture.layout();
    let mut config = paths_from_layout(&layout);
    config.php_executable = fixture.root.join("runtime/php/php.exe");
    // Remove php.exe to simulate missing runtime.
    fs::remove_file(&config.php_executable).expect("remove php");
    let items = php_preflight(&layout, &config, &NoPhpProbe);
    let php_exe_item = items
        .iter()
        .find(|i| i.component_id == "php.executable")
        .expect("item");
    assert_eq!(php_exe_item.status, PreflightStatus::Missing);
    assert_eq!(
        php_exe_item.classification,
        PreflightClassification::Required
    );
    assert!(php_exe_item.depends_on.contains(&"laravel".to_string()));
    // No non-laravel service is listed as a dependency of php items.
    for item in &items {
        for dep in &item.depends_on {
            assert_eq!(dep, "laravel", "php preflight must only block laravel");
        }
    }
}

#[test]
fn preflight_ready_with_mock_probe_and_full_payload() {
    let fixture = Fixture::new();
    let config = fixture.config();
    let text = generate(&config).expect("generate");
    fs::create_dir_all(config.config_path.parent().expect("parent")).expect("dir");
    fs::write(&config.config_path, text).expect("write config");
    let probe = FakeProbe {
        version: Some(PhpVersion {
            major: 8,
            minor: 4,
            patch: 24,
        }),
        extensions: Some(
            REQUIRED_EXTENSIONS
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
        ),
    };
    let items = php_preflight(&fixture.layout(), &config, &probe);
    let statuses: Vec<_> = items.iter().map(|i| i.status).collect();
    assert!(
        !statuses.contains(&PreflightStatus::Missing),
        "{:?}",
        statuses
    );
    assert!(
        !statuses.contains(&PreflightStatus::VersionMismatch),
        "{:?}",
        statuses
    );
    let ext_item = items
        .iter()
        .find(|i| i.component_id == "php.extensions")
        .unwrap();
    assert_eq!(ext_item.status, PreflightStatus::Ready);
}

#[test]
fn preflight_reports_missing_extension_when_probe_lacks_pdo_mysql() {
    let fixture = Fixture::new();
    let config = fixture.config();
    let probe = FakeProbe {
        version: Some(PhpVersion {
            major: 8,
            minor: 4,
            patch: 24,
        }),
        extensions: Some(vec!["ctype".to_string(), "dom".to_string()]),
    };
    let items = php_preflight(&fixture.layout(), &config, &probe);
    let ext_item = items
        .iter()
        .find(|i| i.component_id == "php.extensions")
        .unwrap();
    assert_eq!(ext_item.status, PreflightStatus::Missing);
}

#[test]
fn preflight_public_index_ready_when_present() {
    let fixture = Fixture::new();
    let config = fixture.config();
    let probe = FakeProbe {
        version: Some(PhpVersion {
            major: 8,
            minor: 4,
            patch: 24,
        }),
        extensions: Some(
            REQUIRED_EXTENSIONS
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
        ),
    };
    let text = generate(&config).expect("generate");
    fs::create_dir_all(config.config_path.parent().expect("parent")).expect("dir");
    fs::write(&config.config_path, text).expect("write config");
    let items = php_preflight(&fixture.layout(), &config, &probe);
    let item = items
        .iter()
        .find(|i| i.component_id == "laravel.public_index")
        .expect("item");
    assert_eq!(item.status, PreflightStatus::Ready);
    assert_eq!(item.classification, PreflightClassification::Required);
    assert!(item.depends_on.contains(&"laravel".to_string()));
}

#[test]
fn preflight_public_index_missing_blocks_laravel_only() {
    let fixture = Fixture::new();
    fs::remove_file(fixture.root.join("app/backend/public/index.php")).expect("remove index");
    let config = fixture.config();
    let items = php_preflight(&fixture.layout(), &config, &NoPhpProbe);
    let item = items
        .iter()
        .find(|i| i.component_id == "laravel.public_index")
        .expect("item");
    assert_eq!(item.status, PreflightStatus::Missing);
    assert_eq!(item.classification, PreflightClassification::Required);
    // Only Laravel is a dependency of this item.
    assert_eq!(item.depends_on, vec!["laravel".to_string()]);
    for i in &items {
        for dep in &i.depends_on {
            assert_eq!(dep, "laravel");
        }
    }
}

#[test]
fn first_run_php_config_is_generated_once_and_never_overwritten() {
    let fixture = Fixture::new();
    let layout = fixture.layout();
    assert_eq!(
        ensure_generated(&layout).expect("create"),
        GeneratedPhpConfigState::Created
    );
    let generated = read_existing(&layout.php_config_path())
        .expect("read")
        .expect("present");
    assert!(generated.contains("pdo_mysql"));
    assert_eq!(
        ensure_generated(&layout).expect("reuse"),
        GeneratedPhpConfigState::ExistingValid
    );
    fs::write(&layout.php_config_path(), "[PHP]\n").expect("conflicting config");
    assert!(ensure_generated(&layout).is_err());
    assert_eq!(
        fs::read_to_string(layout.php_config_path()).expect("read after conflict"),
        "[PHP]\n".to_string()
    );
}

#[test]
fn reparse_point_php_executable_is_rejected() {
    use std::os::windows::fs::symlink_file;

    let fixture = Fixture::new();
    let config = fixture.config();
    let path = &config.php_executable;
    fs::remove_file(path).expect("remove php");
    let target = fixture.root.join("harmless.exe");
    fs::write(&target, b"").expect("target");
    if symlink_file(&target, path).is_err() {
        eprintln!("SKIP: symlink_file requires elevated privileges on this host");
        return;
    }
    assert!(matches!(
        validate_config(&config),
        Err(PhpConfigError::ReparsePoint { .. })
    ));
}
