//! Stage 3C-5F: unified runtime preflight orchestration.
//!
//! Collects the existing per-service preflight item vectors without reimplementing
//! their configuration or validation logic. Reports per-service eligibility only;
//! it never claims a service is running or healthy.

use std::collections::BTreeSet;
use std::sync::Mutex;

use crate::db_secret_provider::{ProtectedDbPolicy, ProtectedDbSecrets};
use crate::install_layout::InstallLayout;
use crate::mariadb_config;
use crate::php_config;
use crate::preflight::{PreflightClassification, PreflightItem, PreflightReport, PreflightStatus};
use crate::python_config;
use crate::runtime_secrets::RuntimeSecrets;
use crate::state;
use crate::worker_secret_provider::ProtectedWorkerSecrets;

/// Service identifiers used consistently across all preflight items.
pub const SERVICE_MARIADB: &str = "mariadb";
pub const SERVICE_LARAVEL: &str = "laravel";
pub const SERVICE_WORKER: &str = "worker";
pub const SERVICE_QUEUE_WORKER: &str = "queue-worker";
pub const SERVICE_SCHEDULER: &str = "scheduler";

/// The only service names for which eligibility may be evaluated.
///
/// Unknown names are ineligible; they never default to "not blocked".
const KNOWN_SERVICES: [&str; 5] = [
    SERVICE_MARIADB,
    SERVICE_LARAVEL,
    SERVICE_WORKER,
    SERVICE_QUEUE_WORKER,
    SERVICE_SCHEDULER,
];

/// Components that must be Ready before a database queue worker is eligible.
/// These are the actual launch dependencies of `artisan queue:work database`.
const QUEUE_WORKER_DEPENDENCIES: [&str; 9] = [
    "php.executable",
    "php.version",
    "php.config",
    "php.extensions",
    "laravel.backend",
    "laravel.vendor",
    "laravel.app_key",
    "laravel.config_cache_absent",
    "mariadb.protected_credential",
];

/// Components that must be Ready before `artisan schedule:work` is eligible.
/// Scheduler callbacks dispatch queue jobs, so it has the same runtime and
/// database dependencies as the queue worker.
const SCHEDULER_DEPENDENCIES: [&str; 9] = QUEUE_WORKER_DEPENDENCIES;

/// Unified coordinator holding the per-service preflight results.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuntimePreflight {
    pub mariadb_items: Vec<PreflightItem>,
    pub php_items: Vec<PreflightItem>,
    pub python_items: Vec<PreflightItem>,
}

impl RuntimePreflight {
    /// Returns items in stable order: MariaDB, then PHP/Laravel, then Python/Worker.
    ///
    /// Duplicate component IDs are consolidated **conservatively**: a Ready
    /// result never hides a conflicting non-ready result, classifications can
    /// only be promoted to Required, and `depends_on` sets are unioned. Identical
    /// duplicates collapse to a single item. Output is deterministic regardless
    /// of input order.
    pub fn unified_items(&self) -> Vec<PreflightItem> {
        // Collect all items in stable service order first.
        let all: Vec<PreflightItem> = self
            .mariadb_items
            .iter()
            .chain(self.php_items.iter())
            .chain(self.python_items.iter())
            .cloned()
            .collect();

        // Group by component_id while preserving first-seen order.
        let mut order: Vec<String> = Vec::new();
        let mut groups: std::collections::BTreeMap<String, Vec<PreflightItem>> =
            std::collections::BTreeMap::new();
        for item in all {
            if !groups.contains_key(&item.component_id) {
                order.push(item.component_id.clone());
            }
            groups
                .entry(item.component_id.clone())
                .or_default()
                .push(item);
        }

        let mut out = Vec::new();
        for id in order {
            let group = groups.remove(&id).expect("group present");
            out.push(consolidate_duplicates(id, group));
        }
        out
    }

    /// Services blocked because at least one required item depending on them is
    /// `Missing`, `VersionMismatch`, or `Unknown`.
    pub fn blocked_services(&self) -> Vec<String> {
        let mut blocked = BTreeSet::new();
        for item in self.unified_items() {
            if item.classification == crate::preflight::PreflightClassification::Required
                && item.status.is_blocking()
            {
                for dep in &item.depends_on {
                    blocked.insert(dep.clone());
                }
            }
        }
        blocked.into_iter().collect()
    }

    /// Per-service eligibility (preflight only, not runtime health).
    ///
    /// Unknown service names are ineligible. Queue Worker and Scheduler are
    /// additionally gated on their real component dependencies; absence of a
    /// required component is treated as failure, never as eligibility.
    pub fn service_eligible(&self, service: &str) -> bool {
        if !KNOWN_SERVICES.contains(&service) {
            return false;
        }
        if self.blocked_services().iter().any(|s| s == service) {
            return false;
        }
        match service {
            SERVICE_QUEUE_WORKER => {
                dependencies_ready(&self.unified_items(), &QUEUE_WORKER_DEPENDENCIES)
            }
            SERVICE_SCHEDULER => dependencies_ready(&self.unified_items(), &SCHEDULER_DEPENDENCIES),
            _ => true,
        }
    }

    /// Component IDs that prevent a service from being eligible.
    pub fn failed_components(&self, service: &str) -> Vec<String> {
        let items = self.unified_items();
        let mut failed: BTreeSet<String> = BTreeSet::new();
        for item in &items {
            if item.classification == PreflightClassification::Required
                && item.status.is_blocking()
                && item.depends_on.iter().any(|dep| dep == service)
            {
                failed.insert(item.component_id.clone());
            }
        }
        let dependencies: &[&str] = match service {
            SERVICE_QUEUE_WORKER => &QUEUE_WORKER_DEPENDENCIES,
            SERVICE_SCHEDULER => &SCHEDULER_DEPENDENCIES,
            _ => &[],
        };
        for id in dependencies {
            if !component_ready(&items, id) {
                failed.insert((*id).to_string());
            }
        }
        failed.into_iter().collect()
    }

    /// Unified report. Overall is `Ready` only when no service is blocked.
    pub fn report(&self) -> PreflightReport {
        let items = self.unified_items();
        let blocked = self.blocked_services();
        let overall = if blocked.is_empty() {
            PreflightStatus::Ready
        } else {
            PreflightStatus::Missing
        };
        PreflightReport {
            items,
            blocked_services: blocked,
            overall,
        }
    }
}

fn command_dependency_item(
    component_id: &'static str,
    display_name: &'static str,
    service: &'static str,
    ready: bool,
) -> PreflightItem {
    PreflightItem {
        component_id: component_id.to_string(),
        display_name: display_name.to_string(),
        classification: PreflightClassification::Required,
        status: if ready {
            PreflightStatus::Ready
        } else {
            PreflightStatus::Missing
        },
        expected: "all command runtime dependencies ready".to_string(),
        detected: if ready {
            "ready".to_string()
        } else {
            "dependency missing or unverifiable".to_string()
        },
        depends_on: vec![service.to_string()],
        remediation: "Restore the missing packaged PHP, Laravel or protected database prerequisite via the approved provisioning step.".to_string(),
    }
}

fn component_ready(items: &[PreflightItem], component_id: &str) -> bool {
    items.iter().any(|item| {
        item.component_id == component_id
            && item.classification == PreflightClassification::Required
            && item.status == PreflightStatus::Ready
    })
}

fn dependencies_ready(items: &[PreflightItem], dependencies: &[&str]) -> bool {
    dependencies
        .iter()
        .all(|component_id| component_ready(items, component_id))
}

fn severity(status: PreflightStatus) -> u8 {
    match status {
        PreflightStatus::Unknown => 4,
        PreflightStatus::VersionMismatch => 3,
        PreflightStatus::Missing => 2,
        PreflightStatus::NotApplicable => 1,
        PreflightStatus::Ready => 0,
    }
}

/// Consolidates a group of items sharing one component ID.
///
/// Identical items collapse to a single copy. Conflicting items are merged
/// conservatively: Required wins over Optional, the most severe status wins,
/// and `depends_on` sets are unioned (sorted, de-duplicated). Scalar fields
/// are taken from the most severe item, with deterministic tie-breaking.
fn consolidate_duplicates(id: String, group: Vec<PreflightItem>) -> PreflightItem {
    if group.len() == 1 {
        return group.into_iter().next().expect("non-empty group");
    }

    let all_identical = group.windows(2).all(|w| w[0] == w[1]);
    if all_identical {
        return group.into_iter().next().expect("non-empty group");
    }

    let required = group
        .iter()
        .any(|i| i.classification == crate::preflight::PreflightClassification::Required);

    let max_severity = group.iter().map(|i| severity(i.status)).max().unwrap_or(0);
    let chosen_status = group
        .iter()
        .filter(|i| severity(i.status) == max_severity)
        .map(|i| i.status)
        .next()
        .unwrap_or(PreflightStatus::Unknown);

    let mut deps: BTreeSet<String> = BTreeSet::new();
    for item in &group {
        for dep in &item.depends_on {
            deps.insert(dep.clone());
        }
    }
    let depends_on: Vec<String> = deps.into_iter().collect();

    let mut sorted = group.clone();
    sorted.sort_by(|a, b| {
        severity(b.status)
            .cmp(&severity(a.status))
            .then_with(|| a.detected.cmp(&b.detected))
            .then_with(|| a.expected.cmp(&b.expected))
            .then_with(|| a.remediation.cmp(&b.remediation))
            .then_with(|| a.display_name.cmp(&b.display_name))
    });
    let base = &sorted[0];

    PreflightItem {
        component_id: id,
        display_name: base.display_name.clone(),
        classification: if required {
            crate::preflight::PreflightClassification::Required
        } else {
            crate::preflight::PreflightClassification::Optional
        },
        status: chosen_status,
        expected: base.expected.clone(),
        detected: base.detected.clone(),
        depends_on,
        remediation: base.remediation.clone(),
    }
}

/// Evaluates the unified preflight report for a state directory.
///
/// Uses only fail-closed probes and never launches a process or creates a
/// production file. Returns an error only when the install layout cannot be
/// resolved; per-component failures are reported as `Missing`/`Unknown` items.
pub fn evaluate_preflight(
    state_dir: &std::path::Path,
    layout: InstallLayout,
) -> Result<RuntimePreflight, String> {
    let install_id = state::install_id(state_dir).unwrap_or_default();

    // Resolve the MariaDB port from the identity record when available,
    // falling back to the approved default range start.
    let port = crate::mariadb_identity::load(state_dir)
        .ok()
        .flatten()
        .map(|id| id.port)
        .unwrap_or(3307);

    // MariaDB
    let mdb_config = mariadb_config::build_config(&layout, port)
        .map_err(|e| format!("mariadb config invalid: {}", e))?;
    let db_secrets = if install_id.is_empty() {
        None
    } else {
        let expected_identity = crate::mariadb_identity::load(state_dir)
            .ok()
            .flatten()
            .map(|id| id.expected_server_identity)
            .unwrap_or_else(|| "10.11".to_string());
        Some(ProtectedDbSecrets::new(
            std::sync::Arc::new(RuntimeSecrets::for_state_dir(state_dir)),
            install_id.clone(),
            ProtectedDbPolicy {
                username: "applymate_probe".to_string(),
                database: "applymate".to_string(),
                expected_server_identity: expected_identity,
            },
        ))
    };
    let mariadb_items = mariadb_config::mariadb_preflight(
        &layout,
        &mdb_config,
        &mariadb_config::ProcessMariaDbVersionProbe,
        "10.11",
        db_secrets.as_ref(),
    );

    // PHP / Laravel
    let php_config = php_config::paths_from_layout(&layout);
    let mut php_items =
        php_config::php_preflight(&layout, &php_config, &php_config::ProcessPhpVersionProbe);

    // The protected Laravel runtime-control credential is required for the
    // approved Stop path. Missing/invalid/unreadable records block Laravel and
    // its dependents; the plaintext value is never exposed in diagnostics.
    let control_secret = if install_id.is_empty() {
        Err(crate::protected_secret::SecretStoreError::InstallIdMismatch)
    } else {
        RuntimeSecrets::for_state_dir(state_dir).load_runtime_control_secret(&install_id)
    };
    let control_ready = control_secret
        .as_ref()
        .ok()
        .and_then(|value| value.as_ref())
        .is_some_and(|token| crate::provisioning::valid_token_format(token));
    php_items.push(PreflightItem {
        component_id: "laravel.runtime_control_credential".to_string(),
        display_name: "Protected Laravel runtime-control credential".to_string(),
        classification: PreflightClassification::Required,
        status: if control_ready {
            PreflightStatus::Ready
        } else {
            PreflightStatus::Missing
        },
        expected: "valid protected runtime-control credential present".to_string(),
        detected: if control_ready {
            "present".to_string()
        } else {
            "missing or invalid".to_string()
        },
        depends_on: vec![SERVICE_LARAVEL.to_string()],
        remediation:
            "Provision the DPAPI-protected runtime-control credential via the approved command."
                .to_string(),
    });

    // APP_KEY delivery prerequisites (Stage 3C-5V).
    let app_key_status = if install_id.is_empty() {
        PreflightStatus::Unknown
    } else {
        match RuntimeSecrets::for_state_dir(state_dir).load_app_key(&install_id) {
            Ok(Some(_)) => PreflightStatus::Ready,
            Ok(None) => PreflightStatus::Missing,
            Err(_) => PreflightStatus::Unknown,
        }
    };
    php_items.push(PreflightItem {
        component_id: "laravel.app_key".to_string(),
        display_name: "Protected Laravel APP_KEY".to_string(),
        classification: PreflightClassification::Required,
        status: app_key_status,
        expected: "valid protected APP_KEY record".to_string(),
        detected: match app_key_status {
            PreflightStatus::Ready => "valid".to_string(),
            PreflightStatus::Missing => "missing".to_string(),
            _ => "unverifiable".to_string(),
        },
        depends_on: vec![SERVICE_LARAVEL.to_string()],
        remediation: "Provision the APP_KEY via the approved DPAPI provisioning command."
            .to_string(),
    });

    let config_cache_present = layout
        .laravel_working_dir()
        .join("bootstrap")
        .join("cache")
        .join("config.php")
        .exists();
    php_items.push(PreflightItem {
        component_id: "laravel.config_cache_absent".to_string(),
        display_name: "Laravel config cache absent".to_string(),
        classification: PreflightClassification::Required,
        status: if config_cache_present {
            PreflightStatus::Unknown
        } else {
            PreflightStatus::Ready
        },
        expected: "bootstrap/cache/config.php absent".to_string(),
        detected: if config_cache_present {
            "present".to_string()
        } else {
            "absent".to_string()
        },
        depends_on: vec![SERVICE_LARAVEL.to_string()],
        remediation: "Remove the config cache by owner-approved maintenance; no automatic cache generation is permitted.".to_string(),
    });

    // Python / Worker
    let python_config = python_config::paths_from_layout(&layout);
    let worker_secrets = if install_id.is_empty() {
        None
    } else {
        Some(ProtectedWorkerSecrets::new(
            std::sync::Arc::new(RuntimeSecrets::for_state_dir(state_dir)),
            install_id,
        ))
    };
    let python_items = python_config::python_preflight(
        &layout,
        &python_config,
        &python_config::ProcessPythonVersionProbe,
        worker_secrets.as_ref(),
    );

    // Explicit dependency rows make command-role eligibility visible in the
    // report instead of relying on an unknown service name being "not blocked".
    let prerequisite_items: Vec<PreflightItem> = mariadb_items
        .iter()
        .chain(php_items.iter())
        .cloned()
        .collect();
    php_items.push(command_dependency_item(
        "queue_worker.dependencies",
        "Queue Worker runtime dependencies",
        SERVICE_QUEUE_WORKER,
        dependencies_ready(&prerequisite_items, &QUEUE_WORKER_DEPENDENCIES),
    ));
    php_items.push(command_dependency_item(
        "scheduler.dependencies",
        "Scheduler runtime dependencies",
        SERVICE_SCHEDULER,
        dependencies_ready(&prerequisite_items, &SCHEDULER_DEPENDENCIES),
    ));

    Ok(RuntimePreflight {
        mariadb_items,
        php_items,
        python_items,
    })
}

/// Hand-rolled JSON serialization of a preflight report (no new dependency).
///
/// `preflight_report_json` serializes the complete report (offset 0, all items).
/// `preflight_report_page_json` serializes one bounded page and is used by the
/// IPC layer so every response fits in `MAX_MESSAGE_BYTES`.
pub fn preflight_report_json(report: &PreflightReport) -> String {
    preflight_report_page_json(report, 0, report.items.len())
        .unwrap_or_else(|_| String::from("{\"overall\":\"missing\",\"blocked_services\":[],\"service_eligibility\":{\"mariadb\":false,\"laravel\":false,\"worker\":false,\"queue-worker\":false,\"scheduler\":false},\"total_items\":0,\"offset\":0,\"returned_items\":0,\"next_offset\":null,\"items\":[]}"))
}

pub fn preflight_report_page_json(
    report: &PreflightReport,
    offset: usize,
    limit: usize,
) -> Result<String, &'static str> {
    build_page_json(report, offset, limit, None)
}

pub fn preflight_report_page_json_with_snapshot(
    report: &PreflightReport,
    offset: usize,
    limit: usize,
    snapshot_id: Option<&str>,
) -> Result<String, &'static str> {
    build_page_json(report, offset, limit, snapshot_id)
}

fn build_page_json(
    report: &PreflightReport,
    offset: usize,
    limit: usize,
    snapshot_id: Option<&str>,
) -> Result<String, &'static str> {
    if offset > report.items.len() {
        return Err("INVALID_OFFSET");
    }
    let limit = if limit == 0 {
        crate::protocol::DEFAULT_PREFLIGHT_PAGE_SIZE
    } else {
        limit.min(crate::protocol::MAX_PREFLIGHT_PAGE_SIZE)
    };
    let end = (offset + limit).min(report.items.len());
    let page = &report.items[offset..end];

    // Ensure no single item can blow the frame limit.
    for item in page {
        let s = serialize_preflight_item(item);
        if s.len() > crate::protocol::MAX_MESSAGE_BYTES {
            return Err("PREFLIGHT_ITEM_TOO_LARGE");
        }
    }

    let items_json: Vec<String> = page.iter().map(serialize_preflight_item).collect();
    let blocked: Vec<String> = report
        .blocked_services
        .iter()
        .map(|s| format!("\"{}\"", esc(s)))
        .collect();
    let mariadb_eligible = !blocked.iter().any(|s| s == "\"mariadb\"");
    let laravel_eligible = !blocked.iter().any(|s| s == "\"laravel\"");
    let worker_eligible = !blocked.iter().any(|s| s == "\"worker\"");
    let queue_worker_eligible = !blocked.iter().any(|s| s == "\"queue-worker\"");
    let scheduler_eligible = !blocked.iter().any(|s| s == "\"scheduler\"");
    let next_offset = if end < report.items.len() {
        Some(end)
    } else {
        None
    };
    let next_json = match next_offset {
        Some(n) => n.to_string(),
        None => "null".to_string(),
    };
    let snapshot_json = match snapshot_id {
        Some(s) => format!("\"{}\"", esc(s)),
        None => "null".to_string(),
    };
    Ok(format!(
        "{{\"overall\":\"{}\",\"snapshot_id\":{},\"blocked_services\":[{}],\"service_eligibility\":{{\"mariadb\":{},\"laravel\":{},\"worker\":{},\"queue-worker\":{},\"scheduler\":{}}},\"total_items\":{},\"offset\":{},\"returned_items\":{},\"next_offset\":{},\"items\":[{}]}}",
        esc(&report.overall.to_string()),
        snapshot_json,
        blocked.join(","),
        mariadb_eligible,
        laravel_eligible,
        worker_eligible,
        queue_worker_eligible,
        scheduler_eligible,
        report.items.len(),
        offset,
        page.len(),
        next_json,
        items_json.join(","),
    ))
}

fn serialize_preflight_item(i: &PreflightItem) -> String {
    let deps: Vec<String> = i
        .depends_on
        .iter()
        .map(|d| format!("\"{}\"", esc(d)))
        .collect();
    format!(
        "{{\"component_id\":\"{}\",\"display_name\":\"{}\",\"classification\":\"{}\",\"status\":\"{}\",\"expected\":\"{}\",\"detected\":\"{}\",\"depends_on\":[{}],\"remediation\":\"{}\"}}",
        esc(&i.component_id),
        esc(&i.display_name),
        esc(&format!("{:?}", i.classification).to_lowercase()),
        esc(&i.status.to_string()),
        esc(&i.expected),
        esc(&i.detected),
        deps.join(","),
        esc(&i.remediation),
    )
}

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// An in-memory, immutable preflight report snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreflightSnapshot {
    pub id: String,
    pub session_hex: String,
    pub created_ms: u64,
    pub expires_ms: u64,
    pub report: PreflightReport,
}

/// Clock abstraction for testable expiration.
pub trait SnapshotClock: Send + Sync {
    fn now_ms(&self) -> u64;
}

/// Production clock backed by the OS.
pub struct SystemSnapshotClock;

impl SnapshotClock for SystemSnapshotClock {
    fn now_ms(&self) -> u64 {
        crate::auth::now_unix_ms()
    }
}

/// Bounded, session-bound, in-memory snapshot store.
pub struct PreflightSnapshotStore<C: SnapshotClock> {
    snapshots: Mutex<std::collections::BTreeMap<String, PreflightSnapshot>>,
    pub clock: C,
    pub max_snapshots: usize,
    pub max_bytes: usize,
    pub ttl_ms: u64,
    total_bytes: Mutex<usize>,
}

impl<C: SnapshotClock> PreflightSnapshotStore<C> {
    pub fn new(clock: C, max_snapshots: usize, max_bytes: usize, ttl_ms: u64) -> Self {
        Self {
            snapshots: Mutex::new(std::collections::BTreeMap::new()),
            clock,
            max_snapshots,
            max_bytes,
            ttl_ms,
            total_bytes: Mutex::new(0),
        }
    }

    fn evict_expired(&self) {
        let now = self.clock.now_ms();
        let mut guard = self.snapshots.lock().unwrap_or_else(|p| p.into_inner());
        let mut total = self.total_bytes.lock().unwrap_or_else(|p| p.into_inner());
        let mut to_remove = Vec::new();
        for (id, snap) in guard.iter() {
            if now > snap.expires_ms {
                to_remove.push(id.clone());
            }
        }
        for id in to_remove {
            if let Some(snap) = guard.remove(&id) {
                let est = estimate_bytes(&snap.report);
                *total = total.saturating_sub(est);
            }
        }
    }

    /// Creates a snapshot bound to `session_hex`. Returns the opaque snapshot ID.
    pub fn create(
        &self,
        session_hex: &str,
        report: PreflightReport,
    ) -> Result<String, &'static str> {
        self.evict_expired();
        let est = estimate_bytes(&report);
        {
            let guard = self.snapshots.lock().unwrap_or_else(|p| p.into_inner());
            let total = self.total_bytes.lock().unwrap_or_else(|p| p.into_inner());
            if guard.len() >= self.max_snapshots || *total + est > self.max_bytes {
                return Err("SNAPSHOT_LIMIT");
            }
        }
        let id = match crate::win::random_bytes(16) {
            Ok(bytes) => crate::auth::hex_encode(&bytes),
            Err(_) => return Err("SNAPSHOT_CREATE_FAILED"),
        };
        let now = self.clock.now_ms();
        let snap = PreflightSnapshot {
            id: id.clone(),
            session_hex: session_hex.to_string(),
            created_ms: now,
            expires_ms: now.saturating_add(self.ttl_ms),
            report,
        };
        let mut guard = self.snapshots.lock().unwrap_or_else(|p| p.into_inner());
        let mut total = self.total_bytes.lock().unwrap_or_else(|p| p.into_inner());
        guard.insert(id.clone(), snap);
        *total = total.saturating_add(est);
        Ok(id)
    }

    /// Retrieves a snapshot, enforcing session binding and expiration.
    pub fn get(&self, session_hex: &str, id: &str) -> Result<PreflightSnapshot, &'static str> {
        let guard = self.snapshots.lock().unwrap_or_else(|p| p.into_inner());
        let snap = guard.get(id).ok_or("SNAPSHOT_NOT_FOUND")?;
        if snap.session_hex != session_hex {
            return Err("SNAPSHOT_FORBIDDEN");
        }
        if self.clock.now_ms() > snap.expires_ms {
            drop(guard);
            self.evict_expired();
            return Err("SNAPSHOT_EXPIRED");
        }
        Ok(snap.clone())
    }
}

fn estimate_bytes(report: &PreflightReport) -> usize {
    preflight_report_json(report).len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn component(id: &str, status: PreflightStatus) -> PreflightItem {
        PreflightItem {
            component_id: id.to_string(),
            display_name: id.to_string(),
            classification: PreflightClassification::Required,
            status,
            expected: "ready".to_string(),
            detected: status.to_string(),
            depends_on: vec![SERVICE_LARAVEL.to_string()],
            remediation: "restore via approved provisioning".to_string(),
        }
    }

    fn fixture() -> RuntimePreflight {
        RuntimePreflight {
            mariadb_items: vec![component(
                "mariadb.protected_credential",
                PreflightStatus::Ready,
            )],
            php_items: QUEUE_WORKER_DEPENDENCIES
                .iter()
                .filter(|id| **id != "mariadb.protected_credential")
                .map(|id| component(id, PreflightStatus::Ready))
                .chain([
                    command_dependency_item(
                        "queue_worker.dependencies",
                        "Queue Worker runtime dependencies",
                        SERVICE_QUEUE_WORKER,
                        true,
                    ),
                    command_dependency_item(
                        "scheduler.dependencies",
                        "Scheduler runtime dependencies",
                        SERVICE_SCHEDULER,
                        true,
                    ),
                ])
                .collect(),
            python_items: Vec::new(),
        }
    }

    #[test]
    fn startup_eligibility_rejects_unknown_service_names() {
        let preflight = fixture();
        assert!(preflight.service_eligible(SERVICE_QUEUE_WORKER));
        assert!(preflight.service_eligible(SERVICE_SCHEDULER));
        assert!(!preflight.service_eligible("queue"));
        assert!(!preflight.service_eligible(""));
        assert!(!preflight.service_eligible("scheduler.exe"));
    }

    #[test]
    fn queue_worker_and_scheduler_require_their_real_dependencies() {
        let mut preflight = fixture();
        preflight
            .php_items
            .push(component("php.config", PreflightStatus::Unknown));
        assert!(!preflight.service_eligible(SERVICE_QUEUE_WORKER));
        assert!(!preflight.service_eligible(SERVICE_SCHEDULER));
        assert!(preflight
            .failed_components(SERVICE_QUEUE_WORKER)
            .contains(&"php.config".to_string()));
        assert!(preflight
            .failed_components(SERVICE_SCHEDULER)
            .contains(&"php.config".to_string()));
    }

    #[test]
    fn command_dependency_rows_block_only_their_own_service() {
        let mut preflight = fixture();
        preflight.php_items.push(command_dependency_item(
            "scheduler.dependencies",
            "Scheduler runtime dependencies",
            SERVICE_SCHEDULER,
            false,
        ));
        assert!(preflight.service_eligible(SERVICE_QUEUE_WORKER));
        assert!(!preflight.service_eligible(SERVICE_SCHEDULER));
        assert!(preflight
            .blocked_services()
            .contains(&SERVICE_SCHEDULER.to_string()));
    }

    #[test]
    fn preflight_json_exposes_both_command_services() {
        let json = preflight_report_json(&fixture().report());
        assert!(json.contains("\"queue-worker\":true"));
        assert!(json.contains("\"scheduler\":true"));
    }
}
