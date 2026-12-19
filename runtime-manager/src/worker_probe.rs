//! Authenticated Python Worker readiness probe.
//!
//! This module adds one production HTTP client (`ureq`, HTTP-only features) and
//! keeps all I/O behind [`WorkerHttpTransport`] so tests use synthetic evidence.
//! The probe is used only through the existing `HealthProbe` seam: the registry
//! verifies the process identity first, and this probe runs afterwards. No
//! process control, secret provisioning or real network call happens here.

use std::sync::Arc;
use std::time::Duration;

use crate::db_probe::{DbHealthProbe, DbTransport, MysqlDbTransport};
use crate::db_secret_provider::{DbSecretProvider, ProtectedDbPolicy, ProtectedDbSecrets};
use crate::laravel_probe::{
    FileManifestProvider, LaravelHealthProbe, LaravelHttpTransport, ManifestProvider,
    UreqLaravelTransport,
};
use crate::port_alloc::ServiceRole;
use crate::readiness::{HealthEvidence, HealthProbe};
use crate::runtime_secrets::RuntimeSecrets;
use crate::worker_secret_provider::ProtectedWorkerSecrets;

/// Loopback-only target host. No hostname, DNS name or external address is used.
const LOOPBACK_HOST: &str = "127.0.0.1";
const READY_PATH: &str = "/health/ready";
const TOKEN_HEADER: &str = "X-WORKER-TOKEN";
/// Hard bound on the response body. Larger responses are rejected before parsing.
pub const MAX_RESPONSE_BYTES: usize = 2048;

/// Configurable, non-secret version policy for the Worker readiness response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerProbeConfig {
    pub expected_worker: String,
    pub expected_version: String,
}

impl Default for WorkerProbeConfig {
    fn default() -> Self {
        Self {
            expected_worker: "applymate-browser".to_string(),
            expected_version: "1.1.0".to_string(),
        }
    }
}

impl WorkerProbeConfig {
    /// Builds a policy with the pinned worker name and an explicit expected
    /// version. An empty version is rejected by the probe at validation time.
    pub fn with_version(expected_version: impl Into<String>) -> Self {
        Self {
            expected_worker: "applymate-browser".to_string(),
            expected_version: expected_version.into(),
        }
    }
}

/// Typed secret boundary. The real provider is deliberately not implemented in
/// this stage; production code with no provider fails closed.
pub trait SecretProvider {
    fn worker_token(&self) -> Option<String>;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct NoSecretProvider;

impl SecretProvider for NoSecretProvider {
    fn worker_token(&self) -> Option<String> {
        None
    }
}

/// Synthetic HTTP outcome returned by transport implementations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkerHttpObservation {
    Response { status: u16, body: Vec<u8> },
    ConnectTimeout,
    ResponseTimeout,
}

/// Mockable HTTP transport seam. The token is passed separately so it can never
/// be embedded in the URL by a probe implementation.
pub trait WorkerHttpTransport {
    fn get_ready(&self, url: &str, token: &str) -> WorkerHttpObservation;
}

/// Production HTTP transport using the pinned ureq release, HTTP-only features.
#[derive(Debug, Clone)]
pub struct UreqWorkerTransport {
    agent: ureq::Agent,
}

impl Default for UreqWorkerTransport {
    fn default() -> Self {
        Self::new()
    }
}

impl UreqWorkerTransport {
    pub fn new() -> Self {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(5)))
            .timeout_connect(Some(Duration::from_secs(2)))
            .timeout_recv_response(Some(Duration::from_secs(3)))
            .timeout_recv_body(Some(Duration::from_secs(3)))
            // No redirects are followed; a 3xx response is rejected explicitly.
            .max_redirects(0)
            .build();
        Self {
            agent: config.new_agent(),
        }
    }
}

impl<T: WorkerHttpTransport + ?Sized> WorkerHttpTransport for std::sync::Arc<T> {
    fn get_ready(&self, url: &str, token: &str) -> WorkerHttpObservation {
        (**self).get_ready(url, token)
    }
}

impl WorkerHttpTransport for UreqWorkerTransport {
    fn get_ready(&self, url: &str, token: &str) -> WorkerHttpObservation {
        let response = match self.agent.get(url).header(TOKEN_HEADER, token).call() {
            Ok(response) => response,
            Err(error) => {
                return if matches!(error, ureq::Error::Timeout(_)) {
                    WorkerHttpObservation::ResponseTimeout
                } else {
                    WorkerHttpObservation::ConnectTimeout
                }
            }
        };
        let status = response.status().as_u16();
        let body = match response
            .into_body()
            .with_config()
            .limit(MAX_RESPONSE_BYTES as u64)
            .read_to_vec()
        {
            Ok(body) => body,
            Err(_) => return WorkerHttpObservation::ResponseTimeout,
        };
        WorkerHttpObservation::Response { status, body }
    }
}

/// Readiness probe for the Python Worker role only.
pub struct WorkerHealthProbe<T: WorkerHttpTransport, S: SecretProvider> {
    transport: T,
    secrets: S,
    config: WorkerProbeConfig,
}

impl<T: WorkerHttpTransport, S: SecretProvider> WorkerHealthProbe<T, S> {
    pub fn new(transport: T, secrets: S, config: WorkerProbeConfig) -> Self {
        Self {
            transport,
            secrets,
            config,
        }
    }

    fn probe_worker(&self, port: u16) -> HealthEvidence {
        let token = match self.secrets.worker_token() {
            Some(token) if !token.is_empty() => token,
            _ => return HealthEvidence::Unhealthy("worker_secret_unavailable".to_string()),
        };
        if self.config.expected_version.trim().is_empty() {
            return HealthEvidence::Unhealthy("worker_version_policy_invalid".to_string());
        }
        let url = format!("{}://{}:{}{}", "http", LOOPBACK_HOST, port, READY_PATH);
        match self.transport.get_ready(&url, &token) {
            WorkerHttpObservation::ConnectTimeout => {
                HealthEvidence::Unhealthy("worker_connect_timeout".to_string())
            }
            WorkerHttpObservation::ResponseTimeout => {
                HealthEvidence::Unhealthy("worker_response_timeout".to_string())
            }
            WorkerHttpObservation::Response { status, body } => {
                self.evaluate_response(status, &body)
            }
        }
    }

    fn evaluate_response(&self, status: u16, body: &[u8]) -> HealthEvidence {
        if status != 200 {
            let token = match status {
                401 => "worker_http_401",
                500..=599 => "worker_http_server_error",
                300..=399 => "worker_redirect_rejected",
                _ => "worker_http_status",
            };
            return HealthEvidence::Unhealthy(token.to_string());
        }
        if body.len() > MAX_RESPONSE_BYTES {
            return HealthEvidence::Unhealthy("worker_response_oversized".to_string());
        }
        let fields = match parse_ready_fields(body) {
            Some(fields) => fields,
            None => return HealthEvidence::Unhealthy("worker_response_malformed".to_string()),
        };
        if fields.status != "ok" {
            return HealthEvidence::Unhealthy("worker_status_invalid".to_string());
        }
        if fields.worker != self.config.expected_worker {
            return HealthEvidence::Unhealthy("worker_name_mismatch".to_string());
        }
        if fields.version != self.config.expected_version {
            return HealthEvidence::Unhealthy("worker_version_mismatch".to_string());
        }
        if fields.uptime_seconds < 0 {
            return HealthEvidence::Unhealthy("worker_uptime_invalid".to_string());
        }
        if fields.readiness != "ready" {
            return HealthEvidence::Unhealthy("worker_not_ready".to_string());
        }
        HealthEvidence::Healthy
    }
}

impl<T: WorkerHttpTransport, S: SecretProvider> HealthProbe for WorkerHealthProbe<T, S> {
    fn probe(&self, role: ServiceRole, port: u16) -> HealthEvidence {
        if role != ServiceRole::PythonWorker {
            return HealthEvidence::Unhealthy("worker_probe_wrong_role".to_string());
        }
        self.probe_worker(port)
    }
}

/// Composite probe for the helper. All three runtime services have active
/// probes; every one still requires fresh registry verification first.
pub struct HelperHealthProbe<T, S, D, DS, L, M>
where
    T: WorkerHttpTransport,
    S: SecretProvider,
    D: DbTransport,
    DS: DbSecretProvider,
    L: LaravelHttpTransport,
    M: ManifestProvider,
{
    worker: WorkerHealthProbe<T, S>,
    database: DbHealthProbe<D, DS>,
    laravel: LaravelHealthProbe<L, M>,
}

impl<T, S, D, DS, L, M> HelperHealthProbe<T, S, D, DS, L, M>
where
    T: WorkerHttpTransport,
    S: SecretProvider,
    D: DbTransport,
    DS: DbSecretProvider,
    L: LaravelHttpTransport,
    M: ManifestProvider,
{
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        transport: T,
        secrets: S,
        config: WorkerProbeConfig,
        db: D,
        db_secrets: DS,
        laravel_transport: L,
        manifest: M,
        laravel_config: crate::laravel_probe::LaravelProbeConfig,
    ) -> Self {
        Self {
            worker: WorkerHealthProbe::new(transport, secrets, config),
            database: DbHealthProbe::new(db, db_secrets),
            laravel: LaravelHealthProbe::new(laravel_transport, manifest, laravel_config),
        }
    }
}

type ProductionHealthProbe = HelperHealthProbe<
    UreqWorkerTransport,
    ProtectedWorkerSecrets,
    MysqlDbTransport,
    ProtectedDbSecrets,
    UreqLaravelTransport,
    FileManifestProvider,
>;

impl
    HelperHealthProbe<
        UreqWorkerTransport,
        ProtectedWorkerSecrets,
        MysqlDbTransport,
        ProtectedDbSecrets,
        UreqLaravelTransport,
        FileManifestProvider,
    >
{
    /// Production wiring using the protected DPAPI secret store.
    ///
    /// No secret is generated here. Missing or corrupt records keep Worker and
    /// MariaDB readiness fail-closed until an explicitly approved provisioning
    /// stage supplies them.
    pub fn production(
        install_id: String,
        state_dir: std::path::PathBuf,
        install_root: std::path::PathBuf,
    ) -> Self {
        // Derive secrets from the explicitly configured state directory. Using
        // the default state dir here would let install id and secrets diverge.
        let secrets = Arc::new(RuntimeSecrets::for_state_dir(&state_dir));
        Self::new(
            UreqWorkerTransport::new(),
            ProtectedWorkerSecrets::new(Arc::clone(&secrets), install_id.clone()),
            WorkerProbeConfig::default(),
            MysqlDbTransport,
            ProtectedDbSecrets::new(secrets, install_id.clone(), {
                let expected_identity = crate::mariadb_identity::load(&state_dir)
                    .ok()
                    .flatten()
                    .map(|id| id.expected_server_identity)
                    .unwrap_or_else(|| "10.11".to_string());
                ProtectedDbPolicy {
                    username: "applymate_probe".to_string(),
                    database: "applymate".to_string(),
                    expected_server_identity: expected_identity,
                }
            }),
            UreqLaravelTransport::new(),
            FileManifestProvider::new(
                install_root
                    .join("app")
                    .join("backend")
                    .join("public")
                    .join("build")
                    .join("manifest.json"),
            ),
            crate::laravel_probe::LaravelProbeConfig::default(),
        )
    }
}

impl<T, S, D, DS, L, M> HealthProbe for HelperHealthProbe<T, S, D, DS, L, M>
where
    T: WorkerHttpTransport,
    S: SecretProvider,
    D: DbTransport,
    DS: DbSecretProvider,
    L: LaravelHttpTransport,
    M: ManifestProvider,
{
    fn probe(&self, role: ServiceRole, port: u16) -> HealthEvidence {
        match role {
            ServiceRole::PythonWorker => self.worker.probe(role, port),
            ServiceRole::MariaDb => self.database.probe(role, port),
            ServiceRole::Laravel => self.laravel.probe(role, port),
            // Command-based processes have no listening port and no reliable
            // application-level probe here. Failing closed prevents a fabricated
            // readiness claim if this adapter is ever called for these roles.
            ServiceRole::QueueWorker | ServiceRole::Scheduler => {
                crate::readiness::HealthEvidence::Unhealthy(
                    "command_process_has_no_port_probe".into(),
                )
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ReadyFields {
    status: String,
    worker: String,
    version: String,
    uptime_seconds: i64,
    readiness: String,
}

struct Parser<'a> {
    bytes: &'a [u8],
    index: usize,
}

impl<'a> Parser<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, index: 0 }
    }

    fn whitespace(&mut self) {
        while self
            .bytes
            .get(self.index)
            .is_some_and(|byte| matches!(byte, b' ' | b'\t' | b'\r' | b'\n'))
        {
            self.index += 1;
        }
    }

    fn eat(&mut self, expected: u8) -> bool {
        if self.bytes.get(self.index) == Some(&expected) {
            self.index += 1;
            true
        } else {
            false
        }
    }

    fn string(&mut self) -> Option<String> {
        if !self.eat(b'"') {
            return None;
        }
        let mut out = String::new();
        loop {
            let byte = *self.bytes.get(self.index)?;
            self.index += 1;
            match byte {
                b'"' => return Some(out),
                b'\\' => {
                    let escape = *self.bytes.get(self.index)?;
                    self.index += 1;
                    match escape {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000c}'),
                        _ => return None,
                    }
                }
                0..=0x1f => return None,
                0x20..=0x7f => out.push(byte as char),
                _ => return None,
            }
        }
    }

    fn integer(&mut self) -> Option<i64> {
        let start = self.index;
        if self.bytes.get(self.index) == Some(&b'-') {
            self.index += 1;
        }
        let digits = self.index;
        while self
            .bytes
            .get(self.index)
            .is_some_and(|byte| byte.is_ascii_digit())
        {
            self.index += 1;
        }
        if self.index == digits {
            return None;
        }
        if self.index - digits > 1 && self.bytes[digits] == b'0' {
            return None;
        }
        let text = std::str::from_utf8(&self.bytes[start..self.index]).ok()?;
        text.parse::<i64>().ok()
    }
}

/// Strict parser for the five-field Worker readiness object. Unknown fields,
/// duplicates, nested values, non-integer uptime and trailing data are rejected.
fn parse_ready_fields(bytes: &[u8]) -> Option<ReadyFields> {
    let mut parser = Parser::new(bytes);
    parser.whitespace();
    if !parser.eat(b'{') {
        return None;
    }
    let mut status = None;
    let mut worker = None;
    let mut version = None;
    let mut uptime = None;
    let mut readiness = None;

    loop {
        parser.whitespace();
        if parser.eat(b'}') {
            break;
        }
        let key = parser.string()?;
        parser.whitespace();
        if !parser.eat(b':') {
            return None;
        }
        parser.whitespace();
        match key.as_str() {
            "status" if status.is_none() => status = Some(parser.string()?),
            "worker" if worker.is_none() => worker = Some(parser.string()?),
            "version" if version.is_none() => version = Some(parser.string()?),
            "uptime_seconds" if uptime.is_none() => uptime = Some(parser.integer()?),
            "readiness" if readiness.is_none() => readiness = Some(parser.string()?),
            _ => return None,
        }
        parser.whitespace();
        if parser.eat(b',') {
            parser.whitespace();
            if parser.bytes.get(parser.index) == Some(&b'}') {
                return None;
            }
            continue;
        }
        if parser.eat(b'}') {
            break;
        }
        return None;
    }
    parser.whitespace();
    if parser.index != parser.bytes.len() {
        return None;
    }
    Some(ReadyFields {
        status: status?,
        worker: worker?,
        version: version?,
        uptime_seconds: uptime?,
        readiness: readiness?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db_probe::MysqlDbTransport;
    use crate::db_secret_provider::{ProtectedDbPolicy, ProtectedDbSecrets};
    use crate::identity::{ProcessIdentity, ServiceRole as IdentityRole, IDENTITY_SCHEMA_VERSION};
    use crate::inspect::{InspectionError, LiveIdentity};
    use crate::laravel_probe::FileManifestProvider;
    use crate::orchestration::{Readiness, StartupReadiness, VerificationClass};
    use crate::port::{ListenerInfo, PortInspectionError};
    use crate::process_registry::{ListenerInspector, ProcessInspector, ProcessRegistry};
    use crate::readiness::RegistryReadiness;
    use crate::runtime_secrets::RuntimeSecrets;
    use crate::worker_secret_provider::ProtectedWorkerSecrets;
    use std::net::{IpAddr, Ipv4Addr};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    const SECRET: &str = "mock-worker-token-7c1f9a2e";
    const PATH: &str = r"C:\Program Files\ApplyMate\runtime\python\python.exe";
    const START: u64 = 134_000_000_000_000_000;
    const HASH: &str = "abababababababababababababababababababababababababababababababab";

    struct MockSecret {
        token: Option<String>,
    }

    impl SecretProvider for MockSecret {
        fn worker_token(&self) -> Option<String> {
            self.token.clone()
        }
    }

    #[derive(Clone)]
    struct Call {
        url: String,
        token: String,
    }

    struct RecordingTransport {
        observation: WorkerHttpObservation,
        calls: Mutex<Vec<Call>>,
    }

    impl RecordingTransport {
        fn new(observation: WorkerHttpObservation) -> Arc<Self> {
            Arc::new(Self {
                observation,
                calls: Mutex::new(Vec::new()),
            })
        }
    }

    impl WorkerHttpTransport for RecordingTransport {
        fn get_ready(&self, url: &str, token: &str) -> WorkerHttpObservation {
            self.calls.lock().expect("calls").push(Call {
                url: url.to_string(),
                token: token.to_string(),
            });
            self.observation.clone()
        }
    }

    fn valid_body() -> Vec<u8> {
        br#"{"status":"ok","worker":"applymate-browser","version":"1.1.0","uptime_seconds":42,"readiness":"ready"}"#.to_vec()
    }

    fn response(status: u16, body: Vec<u8>) -> WorkerHttpObservation {
        WorkerHttpObservation::Response { status, body }
    }

    fn probe(
        transport: Arc<RecordingTransport>,
        secret: Option<&str>,
    ) -> (HealthEvidence, Arc<RecordingTransport>) {
        let probe = WorkerHealthProbe::new(
            transport.clone(),
            MockSecret {
                token: secret.map(str::to_string),
            },
            WorkerProbeConfig::default(),
        );
        (probe.probe(ServiceRole::PythonWorker, 8100), transport)
    }

    enum ProcessOutcome {
        Live,
        Pid(u32),
    }

    struct MockProcessInspector {
        outcome: ProcessOutcome,
        calls: Arc<AtomicUsize>,
    }

    impl ProcessInspector for MockProcessInspector {
        fn inspect(&self, pid: u32) -> Result<LiveIdentity, InspectionError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            match &self.outcome {
                ProcessOutcome::Live => Ok(live(pid)),
                ProcessOutcome::Pid(other) => Ok(live(*other)),
            }
        }
    }

    struct MockListenerInspector {
        owners: Vec<(u16, u32)>,
    }

    impl ListenerInspector for MockListenerInspector {
        fn listeners(&self, port: u16) -> Result<Vec<ListenerInfo>, PortInspectionError> {
            Ok(self
                .owners
                .iter()
                .filter(|(observed, _)| *observed == port)
                .map(|(observed, pid)| ListenerInfo {
                    port: *observed,
                    address: IpAddr::V4(Ipv4Addr::LOCALHOST),
                    owning_pid: *pid,
                })
                .collect())
        }
    }

    fn worker_identity() -> ProcessIdentity {
        ProcessIdentity {
            schema_version: IDENTITY_SCHEMA_VERSION,
            pid: 102,
            executable_path: PATH.to_string(),
            start_filetime: START,
            command_line_hash: HASH.to_string(),
            role: IdentityRole::PythonWorker,
            expected_port: Some(8100),
            parent_pid: 12,
            observed_unix_ms: 42,
        }
    }

    fn live(pid: u32) -> LiveIdentity {
        LiveIdentity {
            pid,
            executable_path: PATH.to_string(),
            start_filetime: START,
            command_line_hash: HASH.to_string(),
            parent_pid: 12,
        }
    }

    type TestReadiness = RegistryReadiness<
        MockProcessInspector,
        MockListenerInspector,
        WorkerHealthProbe<Arc<RecordingTransport>, MockSecret>,
    >;

    fn readiness_fixture(
        registered: bool,
        outcome: ProcessOutcome,
        owners: Vec<(u16, u32)>,
        observation: WorkerHttpObservation,
    ) -> (TestReadiness, Arc<RecordingTransport>) {
        let registry = Arc::new(ProcessRegistry::new(
            MockProcessInspector {
                outcome,
                calls: Arc::new(AtomicUsize::new(0)),
            },
            MockListenerInspector { owners },
        ));
        if registered {
            registry
                .register(worker_identity())
                .expect("register worker");
        }
        let transport = RecordingTransport::new(observation);
        let adapter = RegistryReadiness::new(
            registry,
            WorkerHealthProbe::new(
                transport.clone(),
                MockSecret {
                    token: Some(SECRET.to_string()),
                },
                WorkerProbeConfig::default(),
            ),
        );
        (adapter, transport)
    }

    #[test]
    fn verified_identity_and_valid_response_yield_readiness() {
        let (adapter, transport) = readiness_fixture(
            true,
            ProcessOutcome::Live,
            vec![(8100, 102)],
            response(200, valid_body()),
        );
        assert_eq!(
            adapter.probe(ServiceRole::PythonWorker, 8100),
            Readiness::Ready
        );
        let calls = transport.calls.lock().expect("calls");
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].url, "http://127.0.0.1:8100/health/ready");
        assert_eq!(calls[0].token, SECRET);
    }

    #[test]
    fn missing_identity_prevents_http_probe_and_readiness() {
        let (adapter, transport) = readiness_fixture(
            false,
            ProcessOutcome::Live,
            vec![(8100, 102)],
            response(200, valid_body()),
        );
        assert!(matches!(
            adapter.probe(ServiceRole::PythonWorker, 8100),
            Readiness::Failed(_)
        ));
        assert!(transport.calls.lock().expect("calls").is_empty());
    }

    #[test]
    fn pid_reuse_prevents_readiness() {
        let (adapter, _) = readiness_fixture(
            true,
            ProcessOutcome::Pid(999),
            vec![(8100, 102)],
            response(200, valid_body()),
        );
        assert!(matches!(
            adapter.probe(ServiceRole::PythonWorker, 8100),
            Readiness::Failed(_)
        ));
    }

    #[test]
    fn listener_ownership_mismatch_prevents_readiness() {
        let (adapter, _) = readiness_fixture(
            true,
            ProcessOutcome::Live,
            vec![(8100, 999)],
            response(200, valid_body()),
        );
        assert!(matches!(
            adapter.probe(ServiceRole::PythonWorker, 8100),
            Readiness::Failed(_)
        ));
    }

    #[test]
    fn missing_secret_fails_closed_without_http_call() {
        let (evidence, transport) =
            probe(RecordingTransport::new(response(200, valid_body())), None);
        assert_eq!(
            evidence,
            HealthEvidence::Unhealthy("worker_secret_unavailable".into())
        );
        assert!(transport.calls.lock().expect("calls").is_empty());
    }

    #[test]
    fn wrong_secret_is_rejected() {
        let (evidence, _) = probe(
            RecordingTransport::new(response(401, b"{}".to_vec())),
            Some("wrong-token"),
        );
        assert_eq!(
            evidence,
            HealthEvidence::Unhealthy("worker_http_401".into())
        );
    }

    #[test]
    fn http_401_is_rejected() {
        let (evidence, _) = probe(RecordingTransport::new(response(401, vec![])), Some(SECRET));
        assert_eq!(
            evidence,
            HealthEvidence::Unhealthy("worker_http_401".into())
        );
    }

    #[test]
    fn http_500_is_rejected() {
        let (evidence, _) = probe(RecordingTransport::new(response(500, vec![])), Some(SECRET));
        assert_eq!(
            evidence,
            HealthEvidence::Unhealthy("worker_http_server_error".into())
        );
    }

    #[test]
    fn redirect_is_rejected() {
        let (evidence, _) = probe(RecordingTransport::new(response(302, vec![])), Some(SECRET));
        assert_eq!(
            evidence,
            HealthEvidence::Unhealthy("worker_redirect_rejected".into())
        );
    }

    #[test]
    fn connect_timeout_is_rejected() {
        let (evidence, _) = probe(
            RecordingTransport::new(WorkerHttpObservation::ConnectTimeout),
            Some(SECRET),
        );
        assert_eq!(
            evidence,
            HealthEvidence::Unhealthy("worker_connect_timeout".into())
        );
    }

    #[test]
    fn response_timeout_is_rejected() {
        let (evidence, _) = probe(
            RecordingTransport::new(WorkerHttpObservation::ResponseTimeout),
            Some(SECRET),
        );
        assert_eq!(
            evidence,
            HealthEvidence::Unhealthy("worker_response_timeout".into())
        );
    }

    #[test]
    fn malformed_json_is_rejected() {
        let (evidence, _) = probe(
            RecordingTransport::new(response(200, b"{not json".to_vec())),
            Some(SECRET),
        );
        assert_eq!(
            evidence,
            HealthEvidence::Unhealthy("worker_response_malformed".into())
        );
    }

    #[test]
    fn oversized_response_is_rejected() {
        let (evidence, _) = probe(
            RecordingTransport::new(response(200, vec![b'x'; MAX_RESPONSE_BYTES + 1])),
            Some(SECRET),
        );
        assert_eq!(
            evidence,
            HealthEvidence::Unhealthy("worker_response_oversized".into())
        );
    }

    #[test]
    fn wrong_worker_name_is_rejected() {
        let body = br#"{"status":"ok","worker":"other","version":"1.1.0","uptime_seconds":1,"readiness":"ready"}"#.to_vec();
        let (evidence, _) = probe(RecordingTransport::new(response(200, body)), Some(SECRET));
        assert_eq!(
            evidence,
            HealthEvidence::Unhealthy("worker_name_mismatch".into())
        );
    }

    #[test]
    fn wrong_worker_version_is_rejected() {
        let body = br#"{"status":"ok","worker":"applymate-browser","version":"9.9.9","uptime_seconds":1,"readiness":"ready"}"#.to_vec();
        let (evidence, _) = probe(RecordingTransport::new(response(200, body)), Some(SECRET));
        assert_eq!(
            evidence,
            HealthEvidence::Unhealthy("worker_version_mismatch".into())
        );
    }

    #[test]
    fn negative_uptime_is_rejected() {
        let body = br#"{"status":"ok","worker":"applymate-browser","version":"1.1.0","uptime_seconds":-1,"readiness":"ready"}"#.to_vec();
        let (evidence, _) = probe(RecordingTransport::new(response(200, body)), Some(SECRET));
        assert_eq!(
            evidence,
            HealthEvidence::Unhealthy("worker_uptime_invalid".into())
        );
    }

    #[test]
    fn not_ready_response_is_rejected() {
        let body = br#"{"status":"degraded","worker":"applymate-browser","version":"1.1.0","uptime_seconds":1,"readiness":"not_ready"}"#.to_vec();
        let (evidence, _) = probe(RecordingTransport::new(response(200, body)), Some(SECRET));
        assert_eq!(
            evidence,
            HealthEvidence::Unhealthy("worker_status_invalid".into())
        );
    }

    #[test]
    fn token_is_absent_from_logs_and_error_tokens() {
        let (evidence, transport) = probe(
            RecordingTransport::new(response(401, SECRET.as_bytes().to_vec())),
            Some(SECRET),
        );
        let rendered = format!("{:?}", evidence);
        assert!(!rendered.contains(SECRET));
        assert!(!transport.calls.lock().expect("calls")[0]
            .url
            .contains(SECRET));
    }

    #[test]
    fn token_is_sent_only_in_the_required_header() {
        let (_evidence, transport) = probe(
            RecordingTransport::new(response(200, valid_body())),
            Some(SECRET),
        );
        let calls = transport.calls.lock().expect("calls");
        assert_eq!(calls.len(), 1);
        assert!(!calls[0].url.contains(SECRET));
        assert!(!calls[0].url.contains("token"));
        assert_eq!(calls[0].token, SECRET);
    }

    #[test]
    fn health_evidence_alone_cannot_produce_readiness() {
        let (adapter, transport) = readiness_fixture(
            false,
            ProcessOutcome::Live,
            vec![(8100, 102)],
            response(200, valid_body()),
        );
        assert!(matches!(
            adapter.probe(ServiceRole::PythonWorker, 8100),
            Readiness::Failed(_)
        ));
        assert!(transport.calls.lock().expect("calls").is_empty());
    }

    #[test]
    fn worker_readiness_alone_cannot_produce_overall_readiness() {
        let (adapter, _) = readiness_fixture(
            true,
            ProcessOutcome::Live,
            vec![(8100, 102)],
            response(200, valid_body()),
        );
        let report = adapter.report(None);
        assert_eq!(report.services.len(), 3);
        let worker = report
            .services
            .iter()
            .find(|s| s.role == ServiceRole::PythonWorker)
            .expect("worker");
        assert!(worker.ready);
        assert!(report
            .services
            .iter()
            .any(|s| s.role == ServiceRole::MariaDb && !s.ready));
        assert!(report
            .services
            .iter()
            .any(|s| s.role == ServiceRole::Laravel && !s.ready));
        let all_ready = report.services.iter().all(|s| s.ready);
        assert!(!all_ready, "overall readiness requires all three services");
        assert_eq!(
            report
                .services
                .iter()
                .find(|s| s.role == ServiceRole::MariaDb)
                .map(|s| s.verification),
            Some(VerificationClass::NotRegistered)
        );
    }

    fn temp_state_dir() -> std::path::PathBuf {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "applymate-provider-wiring-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn assert_production_shape(
        _: &HelperHealthProbe<
            UreqWorkerTransport,
            ProtectedWorkerSecrets,
            MysqlDbTransport,
            ProtectedDbSecrets,
            UreqLaravelTransport,
            FileManifestProvider,
        >,
    ) {
    }

    #[test]
    fn production_uses_protected_providers_and_laravel_probe() {
        let dir = temp_state_dir();
        std::fs::create_dir_all(&dir).expect("state dir");
        let install = "0123456789abcdef".to_string();
        let probe = HelperHealthProbe::production(install.clone(), dir.clone(), dir.clone());
        // Compile-time proof of the exact production composition. No test hook
        // or private field access is required.
        assert_production_shape(&probe);

        let secrets = Arc::new(RuntimeSecrets::for_state_dir(&dir));
        let worker = ProtectedWorkerSecrets::new(Arc::clone(&secrets), install.clone());
        let db =
            ProtectedDbSecrets::new(Arc::clone(&secrets), install, ProtectedDbPolicy::default());
        // Missing records fail closed; there is no NoSecretProvider/NoDbSecrets
        // fallback that could silently change behavior.
        assert!(worker.worker_token().is_none());
        assert!(db.db_probe_secret().is_none());

        secrets
            .create_worker_token("0123456789abcdef", 1, SECRET)
            .expect("create worker token");
        secrets
            .create_db_probe_password("0123456789abcdef", 1, "synthetic-db-password")
            .expect("create db password");
        assert_eq!(worker.worker_token().as_deref(), Some(SECRET));
        assert!(db.db_probe_secret().is_some());
    }

    #[test]
    fn worker_token_never_appears_in_diagnostics_or_errors() {
        let token = "diagnostic-secret-6e2a9c";
        let observation = WorkerHttpObservation::Response {
            status: 401,
            body: format!("unauthorized for {}", token).into_bytes(),
        };
        let rendered_observation = format!("{:?}", observation);
        let (evidence, transport) = probe(RecordingTransport::new(observation), Some(token));
        let calls = transport.calls.lock().expect("calls");
        let rendered_evidence = format!("{:?}", evidence);
        let hash = crate::win::sha256_hex(token.as_bytes()).expect("hash");
        let prefix = &token[..8];
        let suffix = &token[token.len() - 8..];
        let length = token.len().to_string();

        assert_eq!(
            evidence,
            HealthEvidence::Unhealthy("worker_http_401".into())
        );
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].token, token); // header only
        assert!(!calls[0].url.contains(token));
        for rendered in [&rendered_observation, &rendered_evidence] {
            assert!(!rendered.contains(token));
            assert!(!rendered.contains(prefix));
            assert!(!rendered.contains(suffix));
            assert!(!rendered.contains(&hash));
            assert!(!rendered.contains(&length));
        }
        let diagnostic = format!("worker_token={}", token);
        assert!(!crate::logging::redact(&diagnostic).contains(token));
    }
}
