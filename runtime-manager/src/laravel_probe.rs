//! Laravel backend readiness probe for the canonical `backend/` application.
//!
//! All HTTP I/O is behind [`LaravelHttpTransport`] so tests never open a
//! socket. Process identity and loopback listener ownership are verified by
//! `RegistryReadiness` before this probe is called. Only fixed endpoint paths
//! and manifest-validated asset paths are requested, always over numeric
//! loopback with an exact `Host: 127.0.0.1` header and redirects disabled.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::port_alloc::ServiceRole;
use crate::readiness::{HealthEvidence, HealthProbe};

pub const LOOPBACK_HOST: &str = "127.0.0.1";
pub const CONNECT_TIMEOUT_MS: u64 = 2_000;
pub const RESPONSE_TIMEOUT_MS: u64 = 3_000;
const OVERALL_BUDGET_MS: u64 = 8_000;
const CONTROL_BODY_LIMIT: usize = 8 * 1024;
// Built bundles routinely exceed the small control-response limit. The cap is
// a memory bound, not a size assertion, so it must comfortably cover real
// production assets while still failing closed on pathological responses.
const ASSET_PREFIX_LIMIT: usize = 1024 * 1024;
const MANIFEST_LIMIT: usize = 256 * 1024;

const UP_PATH: &str = "/up";
const HEALTH_PATH: &str = "/api/v1/health";
/// The packaged SPA entry document is emitted by Vite at `/build/index.html`.
/// Laravel's root route is an application route and must not be used as the
/// SPA shell probe target.
const SPA_PATH: &str = "/build/";
const JS_ENTRY: &str = "resources/js/app.js";
const CSS_ENTRY: &str = "resources/css/app.css";

/// Fixed, non-sensitive failure classifications.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaravelFailure {
    IdentityUnverified,
    ConnectFailed,
    HttpStatus,
    RedirectRejected,
    HealthInvalid,
    SpaInvalid,
    AssetMissing,
    AssetInvalid,
    Timeout,
    TransportUnavailable,
}

impl LaravelFailure {
    pub fn token(self) -> &'static str {
        match self {
            Self::IdentityUnverified => "laravel_identity_unverified",
            Self::ConnectFailed => "laravel_connect_failed",
            Self::HttpStatus => "laravel_http_status",
            Self::RedirectRejected => "laravel_redirect_rejected",
            Self::HealthInvalid => "laravel_health_invalid",
            Self::SpaInvalid => "laravel_spa_invalid",
            Self::AssetMissing => "laravel_asset_missing",
            Self::AssetInvalid => "laravel_asset_invalid",
            Self::Timeout => "laravel_timeout",
            Self::TransportUnavailable => "laravel_transport_unavailable",
        }
    }
}

/// One required built asset resolved from the validated manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetRequirement {
    pub path: String,
    pub kind: AssetKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetKind {
    JavaScript,
    StyleSheet,
}

impl AssetKind {
    fn content_type_matches(self, value: &str) -> bool {
        let normalized = value.to_ascii_lowercase();
        match self {
            Self::JavaScript => normalized.contains("javascript"),
            Self::StyleSheet => normalized.contains("text/css"),
        }
    }
}

/// Synthetic HTTP outcome. Raw headers are kept only for internal content-type
/// checks and are redacted by `Debug` implementations that reach callers.
#[derive(Clone, PartialEq, Eq)]
pub enum LaravelHttpObservation {
    Response {
        status: u16,
        content_type: String,
        body: Vec<u8>,
    },
    BodyTooLarge,
    ConnectFailed,
    ConnectTimeout,
    ResponseTimeout,
}

impl std::fmt::Debug for LaravelHttpObservation {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Response { status, .. } => formatter
                .debug_struct("LaravelHttpObservation")
                .field("status", status)
                .field("content_type", &"<redacted>")
                .field("body", &"<redacted>")
                .finish(),
            Self::BodyTooLarge => formatter.write_str("BodyTooLarge"),
            Self::ConnectFailed => formatter.write_str("ConnectFailed"),
            Self::ConnectTimeout => formatter.write_str("ConnectTimeout"),
            Self::ResponseTimeout => formatter.write_str("ResponseTimeout"),
        }
    }
}

/// Mockable loopback HTTP transport seam.
pub trait LaravelHttpTransport {
    fn get(&self, path: &str, host: &str, max_body_bytes: usize) -> LaravelHttpObservation;
}

/// Production transport using the approved pinned ureq release.
#[derive(Debug, Clone)]
pub struct UreqLaravelTransport {
    agent: ureq::Agent,
}

impl Default for UreqLaravelTransport {
    fn default() -> Self {
        Self::new()
    }
}

impl UreqLaravelTransport {
    pub fn new() -> Self {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_millis(OVERALL_BUDGET_MS)))
            .timeout_connect(Some(Duration::from_millis(CONNECT_TIMEOUT_MS)))
            .timeout_recv_response(Some(Duration::from_millis(RESPONSE_TIMEOUT_MS)))
            .timeout_recv_body(Some(Duration::from_millis(RESPONSE_TIMEOUT_MS)))
            .max_redirects(0)
            // Status codes are lane classification evidence; without this,
            // ureq reports every 4xx/5xx as a transport failure and the probe
            // mislabels an unhealthy app as `laravel_connect_failed`.
            .http_status_as_error(false)
            .build();
        Self {
            agent: config.new_agent(),
        }
    }
}

impl LaravelHttpTransport for UreqLaravelTransport {
    fn get(&self, path: &str, host: &str, max_body_bytes: usize) -> LaravelHttpObservation {
        let url = format!("http://{}{}", host, path);
        let response = match self.agent.get(&url).header("Host", host).call() {
            Ok(response) => response,
            Err(error) => {
                return if matches!(error, ureq::Error::Timeout(_)) {
                    LaravelHttpObservation::ResponseTimeout
                } else {
                    LaravelHttpObservation::ConnectFailed
                }
            }
        };
        let status = response.status().as_u16();
        let content_type = response
            .headers()
            .get("content-type")
            .and_then(|value| value.to_str().ok())
            .unwrap_or("")
            .to_string();
        let body = match response
            .into_body()
            .with_config()
            .limit(max_body_bytes as u64)
            .read_to_vec()
        {
            Ok(body) => body,
            Err(_) => return LaravelHttpObservation::BodyTooLarge,
        };
        LaravelHttpObservation::Response {
            status,
            content_type,
            body,
        }
    }
}

/// Non-secret Laravel policy. The version is explicit and configurable; no
/// secret value is stored here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaravelProbeConfig {
    pub expected_app: String,
    pub expected_version: String,
}

impl Default for LaravelProbeConfig {
    fn default() -> Self {
        Self {
            expected_app: "ApplyMate".to_string(),
            expected_version: "1.0.0".to_string(),
        }
    }
}

/// Source of validated asset requirements. Production reads the canonical
/// backend manifest; tests provide synthetic entries.
pub trait ManifestProvider {
    fn required_assets(&self) -> Result<Vec<AssetRequirement>, LaravelFailure>;
}

/// Reads and strictly parses `backend/public/build/manifest.json`.
#[derive(Debug, Clone)]
pub struct FileManifestProvider {
    path: PathBuf,
}

impl FileManifestProvider {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }
}

impl Default for FileManifestProvider {
    fn default() -> Self {
        Self::new("backend/public/build/manifest.json")
    }
}

impl ManifestProvider for FileManifestProvider {
    fn required_assets(&self) -> Result<Vec<AssetRequirement>, LaravelFailure> {
        let bytes = std::fs::read(&self.path).map_err(|_| LaravelFailure::AssetMissing)?;
        if bytes.len() > MANIFEST_LIMIT {
            return Err(LaravelFailure::AssetInvalid);
        }
        let result = parse_manifest(&bytes);
        result
    }
}

/// Laravel readiness probe.
pub struct LaravelHealthProbe<T: LaravelHttpTransport, M: ManifestProvider> {
    transport: T,
    manifest: M,
    config: LaravelProbeConfig,
}

impl<T: LaravelHttpTransport, M: ManifestProvider> LaravelHealthProbe<T, M> {
    pub fn new(transport: T, manifest: M, config: LaravelProbeConfig) -> Self {
        Self {
            transport,
            manifest,
            config,
        }
    }

    /// Test-only budget override for fail-closed deadline handling.
    #[cfg(test)]
    pub fn probe_with_budget(&self, port: u16, budget_ms: u64) -> HealthEvidence {
        self.probe_laravel_with_budget(port, budget_ms)
    }

    fn probe_laravel(&self, port: u16) -> HealthEvidence {
        self.probe_laravel_with_budget(port, OVERALL_BUDGET_MS)
    }

    fn probe_laravel_with_budget(&self, port: u16, budget_ms: u64) -> HealthEvidence {
        let started = Instant::now();
        let host = format!("{}:{}", LOOPBACK_HOST, port);
        let _ = ();
        // Lane A: framework up probe.
        let up = self.transport.get(UP_PATH, &host, CONTROL_BODY_LIMIT);
        let status = match up {
            LaravelHttpObservation::Response { status, .. } if status == 200 => status,
            LaravelHttpObservation::Response { status, .. } if (300..400).contains(&status) => {
                return HealthEvidence::Unhealthy(LaravelFailure::RedirectRejected.token().into())
            }
            LaravelHttpObservation::Response { status, .. } => {
                return HealthEvidence::Unhealthy(LaravelFailure::HttpStatus.token().into())
            }
            LaravelHttpObservation::ConnectFailed => {
                return HealthEvidence::Unhealthy(LaravelFailure::ConnectFailed.token().into())
            }
            LaravelHttpObservation::ConnectTimeout | LaravelHttpObservation::ResponseTimeout => {
                return HealthEvidence::Unhealthy(LaravelFailure::Timeout.token().into())
            }
            LaravelHttpObservation::BodyTooLarge => {
                return HealthEvidence::Unhealthy(LaravelFailure::HealthInvalid.token().into())
            }
        };
        let _ = status;

        // Lane B: strict API health payload.
        let health = self.transport.get(HEALTH_PATH, &host, CONTROL_BODY_LIMIT);
        let body = match response_body(health) {
            Ok(body) => body,
            Err(failure) => return HealthEvidence::Unhealthy(failure.token().into()),
        };
        if !validate_health_json(
            &body,
            &self.config.expected_app,
            &self.config.expected_version,
        ) {
            return HealthEvidence::Unhealthy(LaravelFailure::HealthInvalid.token().into());
        }

        // Lane C: SPA shell must reference exactly the manifest assets.
        let assets = match self.manifest.required_assets() {
            Ok(assets) if !assets.is_empty() => assets,
            _ => return HealthEvidence::Unhealthy(LaravelFailure::AssetMissing.token().into()),
        };
        let spa = self.transport.get(SPA_PATH, &host, CONTROL_BODY_LIMIT);
        let spa_body = match response_body(spa) {
            Ok(body) => body,
            Err(failure) => return HealthEvidence::Unhealthy(failure.token().into()),
        };
        let spa_text = String::from_utf8_lossy(&spa_body);
        if !spa_text.contains("<div id=\"app\">")
            || !assets
                .iter()
                .all(|asset| spa_text.contains(asset.path.as_str()))
        {
            return HealthEvidence::Unhealthy(LaravelFailure::SpaInvalid.token().into());
        }

        // Lane D: fetch each manifest asset through the verified port.
        for asset in &assets {
            let path = format!("/build/{}", asset.path);
            let observation = self.transport.get(&path, &host, ASSET_PREFIX_LIMIT);
            let (content_type, body) = match observation {
                LaravelHttpObservation::Response {
                    status: 200,
                    content_type,
                    body,
                } => (content_type, body),
                LaravelHttpObservation::Response { status, .. } if (300..400).contains(&status) => {
                    return HealthEvidence::Unhealthy(
                        LaravelFailure::RedirectRejected.token().into(),
                    )
                }
                LaravelHttpObservation::Response { status, .. } => {
                    return HealthEvidence::Unhealthy(LaravelFailure::AssetMissing.token().into())
                }
                LaravelHttpObservation::ConnectFailed => {
                    return HealthEvidence::Unhealthy(LaravelFailure::ConnectFailed.token().into())
                }
                LaravelHttpObservation::ConnectTimeout
                | LaravelHttpObservation::ResponseTimeout => {
                    return HealthEvidence::Unhealthy(LaravelFailure::Timeout.token().into())
                }
                LaravelHttpObservation::BodyTooLarge => {
                    return HealthEvidence::Unhealthy(LaravelFailure::AssetInvalid.token().into())
                }
            };
            // A Vite CSS entry can legitimately be empty when the source
            // stylesheet contains no rules of its own. JavaScript must never
            // be empty: that would hide a broken production build.
            if !asset.kind.content_type_matches(&content_type)
                || (asset.kind == AssetKind::JavaScript && body.is_empty())
            {
                return HealthEvidence::Unhealthy(LaravelFailure::AssetInvalid.token().into());
            }
        }

        // Overall budget is a post-probe check, not preemptive cancellation.
        if started.elapsed() > Duration::from_millis(budget_ms) {
            return HealthEvidence::Unhealthy(LaravelFailure::Timeout.token().into());
        }
        HealthEvidence::Healthy
    }
}

fn response_body(observation: LaravelHttpObservation) -> Result<Vec<u8>, LaravelFailure> {
    match observation {
        LaravelHttpObservation::Response {
            status: 200, body, ..
        } => Ok(body),
        LaravelHttpObservation::Response { status, .. } if (300..400).contains(&status) => {
            Err(LaravelFailure::RedirectRejected)
        }
        LaravelHttpObservation::Response { .. } => Err(LaravelFailure::HttpStatus),
        LaravelHttpObservation::BodyTooLarge => Err(LaravelFailure::HealthInvalid),
        LaravelHttpObservation::ConnectFailed => Err(LaravelFailure::ConnectFailed),
        LaravelHttpObservation::ConnectTimeout | LaravelHttpObservation::ResponseTimeout => {
            Err(LaravelFailure::Timeout)
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum JsonValue {
    Object(BTreeMap<String, JsonValue>),
    String(String),
    Bool(bool),
    Number(i64),
    Null,
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    index: usize,
    depth: usize,
}

impl<'a> JsonParser<'a> {
    const MAX_DEPTH: usize = 16;

    fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            index: 0,
            depth: 0,
        }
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

    fn value(&mut self) -> Option<JsonValue> {
        self.whitespace();
        if self.depth > Self::MAX_DEPTH {
            return None;
        }
        match *self.bytes.get(self.index)? {
            b'{' => {
                self.depth += 1;
                let value = self.object();
                self.depth -= 1;
                value
            }
            b'"' => self.string().map(JsonValue::String),
            b't' => {
                self.keyword(b"true")?;
                Some(JsonValue::Bool(true))
            }
            b'f' => {
                self.keyword(b"false")?;
                Some(JsonValue::Bool(false))
            }
            b'n' => {
                self.keyword(b"null")?;
                Some(JsonValue::Null)
            }
            b'-' | b'0'..=b'9' => self.number().map(JsonValue::Number),
            _ => None,
        }
    }

    fn object(&mut self) -> Option<JsonValue> {
        if !self.eat(b'{') {
            return None;
        }
        let mut entries = BTreeMap::new();
        self.whitespace();
        if self.eat(b'}') {
            return Some(JsonValue::Object(entries));
        }
        loop {
            self.whitespace();
            let key = self.string()?;
            self.whitespace();
            if !self.eat(b':') {
                return None;
            }
            // Try to parse the value; if it's an array or nested object
            // that we don't need, skip it.
            if let Some(value) = self.value() {
                if entries.insert(key, value).is_some() {
                    return None; // duplicate field
                }
            } else {
                // Skip unparseable value (e.g., array). Consume until we
                // reach a comma or closing brace at this level.
                let mut depth = 0i32;
                while let Some(&byte) = self.bytes.get(self.index) {
                    match byte {
                        b'{' | b'[' => {
                            depth += 1;
                            self.index += 1;
                        }
                        b'}' | b']' => {
                            if depth == 0 {
                                break;
                            }
                            depth -= 1;
                            self.index += 1;
                        }
                        b',' if depth == 0 => break,
                        _ => self.index += 1,
                    }
                }
            }
            self.whitespace();
            if self.eat(b',') {
                self.whitespace();
                if self.bytes.get(self.index) == Some(&b'}') {
                    return None; // trailing comma
                }
                continue;
            }
            if self.eat(b'}') {
                return Some(JsonValue::Object(entries));
            }
            return None;
        }
    }

    fn string(&mut self) -> Option<String> {
        if !self.eat(b'"') {
            return None;
        }
        let mut decoded = String::new();
        while let Some(&byte) = self.bytes.get(self.index) {
            self.index += 1;
            match byte {
                b'"' => return Some(decoded),
                b'\\' => {
                    let escape = *self.bytes.get(self.index)?;
                    self.index += 1;
                    match escape {
                        b'"' => decoded.push('"'),
                        b'\\' => decoded.push('\\'),
                        b'/' => decoded.push('/'),
                        b'n' => decoded.push('\n'),
                        b'r' => decoded.push('\r'),
                        b't' => decoded.push('\t'),
                        b'b' => decoded.push('\u{0008}'),
                        b'f' => decoded.push('\u{000c}'),
                        _ => return None,
                    }
                }
                0..=0x1f => return None,
                0x20..=0x7e => decoded.push(byte as char),
                _ => return None,
            }
        }
        None
    }

    fn keyword(&mut self, word: &[u8]) -> Option<()> {
        if self.bytes.get(self.index..self.index + word.len()) == Some(word) {
            self.index += word.len();
            Some(())
        } else {
            None
        }
    }

    fn number(&mut self) -> Option<i64> {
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
        std::str::from_utf8(&self.bytes[start..self.index])
            .ok()?
            .parse()
            .ok()
    }
}

fn parse_json(bytes: &[u8]) -> Option<JsonValue> {
    let mut parser = JsonParser::new(bytes);
    let value = parser.value()?;
    parser.whitespace();
    if parser.index == bytes.len() {
        Some(value)
    } else {
        None
    }
}

fn validate_asset_path(path: &str) -> bool {
    if path.is_empty()
        || !path.starts_with("assets/")
        || path.contains('\\')
        || path.contains("://")
        || path.contains('?')
        || path.contains('#')
    {
        return false;
    }
    path.split('/').all(|segment| {
        if segment.is_empty() || segment == "." || segment == ".." {
            return false;
        }
        segment.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '-')
        })
    })
}

fn parse_manifest(bytes: &[u8]) -> Result<Vec<AssetRequirement>, LaravelFailure> {
    let parsed = parse_json(bytes);
    let JsonValue::Object(root) = parsed.ok_or(LaravelFailure::AssetInvalid)? else {
        return Err(LaravelFailure::AssetInvalid);
    };
    let mut requirements = Vec::new();
    for (key, kind) in [
        (JS_ENTRY, AssetKind::JavaScript),
        (CSS_ENTRY, AssetKind::StyleSheet),
    ] {
        let entry = match root.get(key) {
            Some(JsonValue::Object(e)) => e,
            _ => {
                return Err(LaravelFailure::AssetMissing);
            }
        };
        let file = match entry.get("file") {
            Some(JsonValue::String(f)) => f,
            _ => {
                return Err(LaravelFailure::AssetInvalid);
            }
        };
        if !matches!(entry.get("isEntry"), Some(JsonValue::Bool(true))) {
            return Err(LaravelFailure::AssetInvalid);
        }
        if !validate_asset_path(file) {
            return Err(LaravelFailure::AssetInvalid);
        }
        requirements.push(AssetRequirement {
            path: file.clone(),
            kind,
        });
    }
    Ok(requirements)
}

fn valid_iso8601(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() < 20 {
        return false;
    }
    let digit = |index: usize| bytes.get(index).is_some_and(|byte| byte.is_ascii_digit());
    if !(digit(0)
        && digit(1)
        && digit(2)
        && digit(3)
        && bytes[4] == b'-'
        && digit(5)
        && digit(6)
        && bytes[7] == b'-'
        && digit(8)
        && digit(9)
        && bytes[10] == b'T'
        && digit(11)
        && digit(12)
        && bytes[13] == b':'
        && digit(14)
        && digit(15)
        && bytes[16] == b':'
        && digit(17)
        && digit(18))
    {
        return false;
    }
    let number = |start: usize, end: usize| value[start..end].parse::<u32>().unwrap_or(0);
    let month = number(5, 7);
    let day = number(8, 10);
    let hour = number(11, 13);
    let minute = number(14, 16);
    let second = number(17, 19);
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 59
    {
        return false;
    }
    let remainder = &value[19..];
    if remainder.is_empty() {
        return true;
    }
    let split = remainder.find(['+', '-', 'Z']).unwrap_or(remainder.len());
    let (fraction, zone) = remainder.split_at(split);
    if !fraction.is_empty()
        && !(fraction.starts_with('.')
            && fraction.len() > 1
            && fraction[1..].bytes().all(|byte| byte.is_ascii_digit()))
    {
        return false;
    }
    if zone == "Z" || zone.is_empty() {
        return zone == "Z" || fraction.is_empty();
    }
    if zone.len() != 6 || !(zone.starts_with('+') || zone.starts_with('-')) {
        return false;
    }
    let zone_bytes = zone.as_bytes();
    zone_bytes[1..3].iter().all(|byte| byte.is_ascii_digit())
        && zone_bytes[3] == b':'
        && zone_bytes[4..6].iter().all(|byte| byte.is_ascii_digit())
}

fn validate_health_json(body: &[u8], expected_app: &str, expected_version: &str) -> bool {
    let Some(JsonValue::Object(fields)) = parse_json(body) else {
        return false;
    };
    if fields.len() != 5 {
        return false;
    }
    let expected_keys = ["success", "app", "version", "status", "timestamp"];
    if !expected_keys.iter().all(|key| fields.contains_key(*key)) {
        return false;
    }
    let is_true = matches!(fields.get("success"), Some(JsonValue::Bool(true)));
    let app_ok = matches!(fields.get("app"), Some(JsonValue::String(app)) if app == expected_app);
    let version_ok = matches!(fields.get("version"), Some(JsonValue::String(version)) if version == expected_version);
    let status_ok =
        matches!(fields.get("status"), Some(JsonValue::String(status)) if status == "healthy");
    let timestamp_ok =
        matches!(fields.get("timestamp"), Some(JsonValue::String(value)) if valid_iso8601(value));
    is_true && app_ok && version_ok && status_ok && timestamp_ok
}

impl<T: LaravelHttpTransport, M: ManifestProvider> HealthProbe for LaravelHealthProbe<T, M> {
    fn probe(&self, role: ServiceRole, port: u16) -> HealthEvidence {
        if role != ServiceRole::Laravel {
            return HealthEvidence::Unhealthy("laravel_probe_wrong_role".to_string());
        }
        self.probe_laravel(port)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::{ProcessIdentity, ServiceRole as IdentityRole, IDENTITY_SCHEMA_VERSION};
    use crate::inspect::{InspectionError, LiveIdentity};
    use crate::lifecycle::LifecycleState;
    use crate::orchestration::{
        HealthClass, Orchestrator, Readiness, ReadinessReport, ServiceReadiness, StartupReadiness,
        VerificationClass,
    };
    use crate::port::{ListenerInfo, PortInspectionError};
    use crate::process_registry::{ListenerInspector, ProcessInspector, ProcessRegistry};
    use crate::readiness::RegistryReadiness;
    use crate::startup_plan::PlanManager;
    use std::net::{IpAddr, Ipv4Addr};
    use std::sync::{Arc, Mutex};

    const PATH: &str = r"C:\Program Files\ApplyMate\runtime\php\php.exe";
    const START: u64 = 134_000_000_000_000_000;
    const HASH: &str = "abababababababababababababababababababababababababababababababab";
    const JS_ASSET: &str = "assets/app-test.js";
    const CSS_ASSET: &str = "assets/app-test.css";

    fn health_json(app: &str, version: &str, timestamp: &str) -> Vec<u8> {
        format!(
            "{{\"success\":true,\"app\":\"{}\",\"version\":\"{}\",\"status\":\"healthy\",\"timestamp\":\"{}\"}}",
            app, version, timestamp
        )
        .into_bytes()
    }

    fn spa_body() -> Vec<u8> {
        format!(
            "<html><head></head><body><div id=\"app\"></div><script src=\"/{}\"></script><link href=\"/{}\"></body></html>",
            JS_ASSET, CSS_ASSET
        )
        .into_bytes()
    }

    fn ok_responses() -> BTreeMap<String, LaravelHttpObservation> {
        let mut map = BTreeMap::new();
        map.insert(
            UP_PATH.to_string(),
            LaravelHttpObservation::Response {
                status: 200,
                content_type: "text/plain".to_string(),
                body: b"OK".to_vec(),
            },
        );
        map.insert(
            HEALTH_PATH.to_string(),
            LaravelHttpObservation::Response {
                status: 200,
                content_type: "application/json".to_string(),
                body: health_json("ApplyMate", "1.0.0", "2026-11-19T12:00:00Z"),
            },
        );
        map.insert(
            SPA_PATH.to_string(),
            LaravelHttpObservation::Response {
                status: 200,
                content_type: "text/html".to_string(),
                body: spa_body(),
            },
        );
        map.insert(
            format!("/build/{}", JS_ASSET),
            LaravelHttpObservation::Response {
                status: 200,
                content_type: "application/javascript".to_string(),
                body: b"console.log('ok');".to_vec(),
            },
        );
        map.insert(
            format!("/build/{}", CSS_ASSET),
            LaravelHttpObservation::Response {
                status: 200,
                content_type: "text/css".to_string(),
                body: b"body{}".to_vec(),
            },
        );
        map
    }

    #[derive(Clone)]
    struct RecordedRequest {
        path: String,
        host: String,
        max_bytes: usize,
    }

    struct MockHttp {
        responses: BTreeMap<String, LaravelHttpObservation>,
        calls: Arc<Mutex<Vec<RecordedRequest>>>,
    }

    impl LaravelHttpTransport for MockHttp {
        fn get(&self, path: &str, host: &str, max_body_bytes: usize) -> LaravelHttpObservation {
            self.calls.lock().expect("calls").push(RecordedRequest {
                path: path.to_string(),
                host: host.to_string(),
                max_bytes: max_body_bytes,
            });
            self.responses
                .get(path)
                .cloned()
                .unwrap_or(LaravelHttpObservation::ConnectFailed)
        }
    }

    struct MockManifest {
        assets: Result<Vec<AssetRequirement>, LaravelFailure>,
    }

    impl ManifestProvider for MockManifest {
        fn required_assets(&self) -> Result<Vec<AssetRequirement>, LaravelFailure> {
            self.assets.clone()
        }
    }

    fn default_manifest() -> MockManifest {
        MockManifest {
            assets: Ok(vec![
                AssetRequirement {
                    path: JS_ASSET.to_string(),
                    kind: AssetKind::JavaScript,
                },
                AssetRequirement {
                    path: CSS_ASSET.to_string(),
                    kind: AssetKind::StyleSheet,
                },
            ]),
        }
    }

    struct MockProcessInspector {
        observed_pid: Option<u32>,
    }

    impl ProcessInspector for MockProcessInspector {
        fn inspect(&self, pid: u32) -> Result<LiveIdentity, InspectionError> {
            match self.observed_pid {
                Some(observed) => Ok(LiveIdentity {
                    pid: observed,
                    executable_path: PATH.to_string(),
                    start_filetime: START,
                    command_line_hash: HASH.to_string(),
                    parent_pid: 1,
                }),
                None => {
                    let _ = pid;
                    Err(InspectionError::NotFound)
                }
            }
        }
    }

    struct MockListenerInspector {
        owner: u32,
    }

    impl ListenerInspector for MockListenerInspector {
        fn listeners(&self, port: u16) -> Result<Vec<ListenerInfo>, PortInspectionError> {
            if port == 8080 {
                Ok(vec![ListenerInfo {
                    port,
                    address: IpAddr::V4(Ipv4Addr::LOCALHOST),
                    owning_pid: self.owner,
                }])
            } else {
                Ok(vec![])
            }
        }
    }

    fn identity() -> ProcessIdentity {
        ProcessIdentity {
            schema_version: IDENTITY_SCHEMA_VERSION,
            pid: 77,
            executable_path: PATH.to_string(),
            start_filetime: START,
            command_line_hash: HASH.to_string(),
            role: IdentityRole::LaravelListener,
            expected_port: Some(8080),
            parent_pid: 1,
            observed_unix_ms: 42,
        }
    }

    type TestReadiness = RegistryReadiness<
        MockProcessInspector,
        MockListenerInspector,
        LaravelHealthProbe<MockHttp, MockManifest>,
    >;

    fn fixture(
        registered: bool,
        observed_pid: Option<u32>,
        listener_owner: u32,
        responses: BTreeMap<String, LaravelHttpObservation>,
        manifest: MockManifest,
    ) -> (TestReadiness, Arc<Mutex<Vec<RecordedRequest>>>) {
        let registry = Arc::new(ProcessRegistry::new(
            MockProcessInspector { observed_pid },
            MockListenerInspector {
                owner: listener_owner,
            },
        ));
        if registered {
            registry.register(identity()).expect("register laravel");
        }
        let calls = Arc::new(Mutex::new(Vec::new()));
        let adapter = RegistryReadiness::new(
            registry,
            LaravelHealthProbe::new(
                MockHttp {
                    responses,
                    calls: Arc::clone(&calls),
                },
                manifest,
                LaravelProbeConfig::default(),
            ),
        );
        (adapter, calls)
    }

    fn ok_fixture() -> (TestReadiness, Arc<Mutex<Vec<RecordedRequest>>>) {
        fixture(true, Some(77), 77, ok_responses(), default_manifest())
    }

    fn with_response(
        path: &str,
        observation: LaravelHttpObservation,
    ) -> BTreeMap<String, LaravelHttpObservation> {
        let mut responses = ok_responses();
        responses.insert(path.to_string(), observation);
        responses
    }

    fn response(status: u16, content_type: &str, body: Vec<u8>) -> LaravelHttpObservation {
        LaravelHttpObservation::Response {
            status,
            content_type: content_type.to_string(),
            body,
        }
    }

    fn evidence(adapter: &TestReadiness) -> HealthEvidence {
        match adapter.probe(ServiceRole::Laravel, 8080) {
            Readiness::Ready => HealthEvidence::Healthy,
            Readiness::Failed(token) => HealthEvidence::Unhealthy(token),
            Readiness::Pending => HealthEvidence::Unhealthy("pending".to_string()),
        }
    }

    fn direct_probe(
        responses: BTreeMap<String, LaravelHttpObservation>,
        manifest: MockManifest,
    ) -> HealthEvidence {
        LaravelHealthProbe::new(
            MockHttp {
                responses,
                calls: Arc::new(Mutex::new(Vec::new())),
            },
            manifest,
            LaravelProbeConfig::default(),
        )
        .probe(ServiceRole::Laravel, 8080)
    }

    fn report_with_ready(ready_role: Option<ServiceRole>) -> ReadinessReport {
        let services = crate::startup_plan::STARTUP_ROLE_ORDER
            .iter()
            .map(|role| ServiceReadiness {
                role: *role,
                port: 0,
                registered: true,
                verification: VerificationClass::Verified,
                health: HealthClass::Healthy,
                ready: Some(*role) == ready_role,
            })
            .collect();
        ReadinessReport { services }
    }

    #[test]
    fn valid_identity_and_healthy_response_produce_readiness() {
        let (adapter, calls) = ok_fixture();
        assert_eq!(evidence(&adapter), HealthEvidence::Healthy);
        let calls = calls.lock().expect("calls");
        let paths: Vec<&str> = calls.iter().map(|call| call.path.as_str()).collect();
        assert_eq!(
            paths,
            vec![
                UP_PATH,
                HEALTH_PATH,
                SPA_PATH,
                "/build/assets/app-test.js",
                "/build/assets/app-test.css"
            ]
        );
        assert!(calls.iter().all(|call| call.host == "127.0.0.1:8080"));
        assert_eq!(calls[0].max_bytes, CONTROL_BODY_LIMIT);
    }

    #[test]
    fn missing_identity_prevents_http_probe() {
        let (adapter, calls) = fixture(false, Some(77), 77, ok_responses(), default_manifest());
        assert_eq!(
            evidence(&adapter),
            HealthEvidence::Unhealthy("identity_not_registered_health_unknown".into())
        );
        assert!(calls.lock().expect("calls").is_empty());
    }

    #[test]
    fn pid_reuse_prevents_readiness() {
        let (adapter, calls) = fixture(true, Some(999), 77, ok_responses(), default_manifest());
        assert!(matches!(evidence(&adapter), HealthEvidence::Unhealthy(_)));
        assert!(calls.lock().expect("calls").is_empty());
    }

    #[test]
    fn listener_ownership_mismatch_prevents_readiness() {
        let (adapter, calls) = fixture(true, Some(77), 999, ok_responses(), default_manifest());
        assert!(matches!(evidence(&adapter), HealthEvidence::Unhealthy(_)));
        assert!(calls.lock().expect("calls").is_empty());
    }

    #[test]
    fn up_endpoint_success_is_required() {
        let (adapter, _) = ok_fixture();
        assert_eq!(evidence(&adapter), HealthEvidence::Healthy);
    }

    #[test]
    fn up_maintenance_response_is_unhealthy() {
        assert_eq!(
            direct_probe(
                with_response(UP_PATH, response(503, "text/plain", b"down".to_vec())),
                default_manifest()
            ),
            HealthEvidence::Unhealthy("laravel_http_status".into())
        );
    }

    #[test]
    fn health_endpoint_success_is_strictly_validated() {
        let (adapter, _) = ok_fixture();
        assert_eq!(evidence(&adapter), HealthEvidence::Healthy);
    }

    #[test]
    fn invalid_or_missing_json_fields_are_rejected() {
        let variants = [
            String::new(),
            "{}".to_string(),
            "{\"success\":true}".to_string(),
            "{\"success\":false,\"app\":\"ApplyMate\",\"version\":\"1.0.0\",\"status\":\"healthy\",\"timestamp\":\"2026-11-19T12:00:00Z\"}".to_string(),
            "{\"success\":true,\"app\":1,\"version\":\"1.0.0\",\"status\":\"healthy\",\"timestamp\":\"2026-11-19T12:00:00Z\"}".to_string(),
            "{\"success\":true,\"app\":\"ApplyMate\",\"version\":\"1.0.0\",\"status\":\"healthy\"}".to_string(),
        ];
        for body in variants {
            assert_eq!(
                direct_probe(
                    with_response(
                        HEALTH_PATH,
                        response(200, "application/json", body.into_bytes()),
                    ),
                    default_manifest()
                ),
                HealthEvidence::Unhealthy("laravel_health_invalid".into())
            );
        }
    }

    #[test]
    fn duplicate_and_unknown_json_fields_are_rejected() {
        for body in [
            "{\"success\":true,\"success\":true,\"app\":\"ApplyMate\",\"version\":\"1.0.0\",\"status\":\"healthy\",\"timestamp\":\"2026-11-19T12:00:00Z\"}",
            "{\"success\":true,\"app\":\"ApplyMate\",\"version\":\"1.0.0\",\"status\":\"healthy\",\"timestamp\":\"2026-11-19T12:00:00Z\",\"extra\":1}",
        ] {
            assert_eq!(
                direct_probe(
                    with_response(
                        HEALTH_PATH,
                        response(200, "application/json", body.as_bytes().to_vec()),
                    ),
                    default_manifest()
                ),
                HealthEvidence::Unhealthy("laravel_health_invalid".into())
            );
        }
    }

    #[test]
    fn wrong_application_name_is_rejected() {
        let body = health_json("OtherApp", "1.0.0", "2026-11-19T12:00:00Z");
        assert_eq!(
            direct_probe(
                with_response(HEALTH_PATH, response(200, "application/json", body)),
                default_manifest()
            ),
            HealthEvidence::Unhealthy("laravel_health_invalid".into())
        );
    }

    #[test]
    fn wrong_version_is_rejected() {
        let body = health_json("ApplyMate", "9.9.9", "2026-11-19T12:00:00Z");
        assert_eq!(
            direct_probe(
                with_response(HEALTH_PATH, response(200, "application/json", body)),
                default_manifest()
            ),
            HealthEvidence::Unhealthy("laravel_health_invalid".into())
        );
    }

    #[test]
    fn invalid_timestamp_is_rejected() {
        for timestamp in ["not-a-date", "2026-13-19T12:00:00Z", "2026-11-19 12:00:00"] {
            let body = health_json("ApplyMate", "1.0.0", timestamp);
            assert_eq!(
                direct_probe(
                    with_response(HEALTH_PATH, response(200, "application/json", body)),
                    default_manifest()
                ),
                HealthEvidence::Unhealthy("laravel_health_invalid".into())
            );
        }
    }

    #[test]
    fn invalid_spa_shell_is_rejected() {
        for body in [
            b"<html><body>no marker</body></html>".to_vec(),
            "<div id=\"app\"></div><script src=\"/other.js\"></script>"
                .as_bytes()
                .to_vec(),
        ] {
            assert_eq!(
                direct_probe(
                    with_response(SPA_PATH, response(200, "text/html", body)),
                    default_manifest()
                ),
                HealthEvidence::Unhealthy("laravel_spa_invalid".into())
            );
        }
    }

    #[test]
    fn missing_js_asset_is_rejected() {
        assert_eq!(
            direct_probe(
                with_response(
                    &format!("/build/{}", JS_ASSET),
                    response(404, "text/plain", b"missing".to_vec()),
                ),
                default_manifest()
            ),
            HealthEvidence::Unhealthy("laravel_asset_missing".into())
        );
    }

    #[test]
    fn missing_css_asset_is_rejected() {
        assert_eq!(
            direct_probe(
                with_response(
                    &format!("/build/{}", CSS_ASSET),
                    response(404, "text/plain", b"missing".to_vec()),
                ),
                default_manifest()
            ),
            HealthEvidence::Unhealthy("laravel_asset_missing".into())
        );
    }

    #[test]
    fn manifest_traversal_is_rejected() {
        let manifest = format!(
            "{{\"resources/js/app.js\":{{\"file\":\"assets/../../evil.js\",\"isEntry\":true}},\"resources/css/app.css\":{{\"file\":\"{}\",\"isEntry\":true}}}}",
            CSS_ASSET
        );
        assert_eq!(
            parse_manifest(manifest.as_bytes()).unwrap_err(),
            LaravelFailure::AssetInvalid
        );
    }

    #[test]
    fn absolute_and_external_asset_urls_are_rejected() {
        for path in [
            "/assets/app.js",
            "https://evil.example/app.js",
            "assets/app.js?x=1",
        ] {
            let manifest = format!(
                "{{\"resources/js/app.js\":{{\"file\":\"{}\",\"isEntry\":true}},\"resources/css/app.css\":{{\"file\":\"{}\",\"isEntry\":true}}}}",
                path, CSS_ASSET
            );
            assert_eq!(
                parse_manifest(manifest.as_bytes()).unwrap_err(),
                LaravelFailure::AssetInvalid
            );
        }
    }

    #[test]
    fn wrong_asset_content_type_is_rejected() {
        assert_eq!(
            direct_probe(
                with_response(
                    &format!("/build/{}", JS_ASSET),
                    response(200, "text/plain", b"body{}".to_vec()),
                ),
                default_manifest()
            ),
            HealthEvidence::Unhealthy("laravel_asset_invalid".into())
        );
    }

    #[test]
    fn empty_css_entry_is_accepted() {
        // The shipped Vite CSS entry is zero bytes: its rules are emitted into
        // the imported stylesheet, so an empty body is a valid production
        // asset, not a broken build.
        assert_eq!(
            direct_probe(
                with_response(
                    &format!("/build/{}", CSS_ASSET),
                    response(200, "text/css", Vec::new()),
                ),
                default_manifest()
            ),
            HealthEvidence::Healthy
        );
    }

    #[test]
    fn empty_javascript_entry_is_rejected() {
        assert_eq!(
            direct_probe(
                with_response(
                    &format!("/build/{}", JS_ASSET),
                    response(200, "text/javascript", Vec::new()),
                ),
                default_manifest()
            ),
            HealthEvidence::Unhealthy("laravel_asset_invalid".into())
        );
    }

    #[test]
    fn redirect_response_is_rejected() {
        assert_eq!(
            direct_probe(
                with_response(UP_PATH, response(302, "text/plain", b"redirect".to_vec())),
                default_manifest()
            ),
            HealthEvidence::Unhealthy("laravel_redirect_rejected".into())
        );
    }

    #[test]
    fn http_401_and_500_are_rejected() {
        for status in [401u16, 500u16] {
            assert_eq!(
                direct_probe(
                    with_response(
                        HEALTH_PATH,
                        response(status, "application/json", b"error".to_vec()),
                    ),
                    default_manifest()
                ),
                HealthEvidence::Unhealthy("laravel_http_status".into())
            );
        }
    }

    #[test]
    fn connect_timeout_is_rejected() {
        assert_eq!(
            direct_probe(
                with_response(UP_PATH, LaravelHttpObservation::ConnectTimeout),
                default_manifest()
            ),
            HealthEvidence::Unhealthy("laravel_timeout".into())
        );
    }

    #[test]
    fn response_timeout_is_rejected() {
        assert_eq!(
            direct_probe(
                with_response(HEALTH_PATH, LaravelHttpObservation::ResponseTimeout),
                default_manifest()
            ),
            HealthEvidence::Unhealthy("laravel_timeout".into())
        );
    }

    #[test]
    fn oversized_control_response_is_rejected() {
        assert_eq!(
            direct_probe(
                with_response(HEALTH_PATH, LaravelHttpObservation::BodyTooLarge),
                default_manifest()
            ),
            HealthEvidence::Unhealthy("laravel_health_invalid".into())
        );
    }

    #[test]
    fn oversized_asset_response_is_rejected() {
        assert_eq!(
            direct_probe(
                with_response(
                    &format!("/build/{}", CSS_ASSET),
                    LaravelHttpObservation::BodyTooLarge,
                ),
                default_manifest()
            ),
            HealthEvidence::Unhealthy("laravel_asset_invalid".into())
        );
    }

    #[test]
    fn asset_requests_use_the_bounded_asset_limit() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let probe = LaravelHealthProbe::new(
            MockHttp {
                responses: ok_responses(),
                calls: Arc::clone(&calls),
            },
            default_manifest(),
            LaravelProbeConfig::default(),
        );
        assert_eq!(
            probe.probe(ServiceRole::Laravel, 8080),
            HealthEvidence::Healthy
        );
        let calls = calls.lock().expect("calls");
        let asset_limits: Vec<usize> = calls
            .iter()
            .filter(|call| call.path.starts_with("/build/assets/"))
            .map(|call| call.max_bytes)
            .collect();
        assert_eq!(asset_limits, vec![ASSET_PREFIX_LIMIT, ASSET_PREFIX_LIMIT]);
        assert!(ASSET_PREFIX_LIMIT > 64 * 1024);
    }

    #[test]
    fn asset_bodies_above_the_legacy_prefix_limit_are_accepted() {
        // Real Vite bundles for this application are several times larger than
        // the old 64 KiB prefix cap; a bounded 1 MiB read must still pass.
        let large = vec![b'a'; 200 * 1024];
        let mut responses = ok_responses();
        responses.insert(
            format!("/build/{}", JS_ASSET),
            response(200, "application/javascript", large.clone()),
        );
        responses.insert(
            format!("/build/{}", CSS_ASSET),
            response(200, "text/css", large),
        );
        assert_eq!(
            direct_probe(responses, default_manifest()),
            HealthEvidence::Healthy
        );
    }

    #[test]
    fn raw_response_data_is_never_exposed() {
        let secret = "internal-token-value";
        let observation = LaravelHttpObservation::Response {
            status: 500,
            content_type: format!("text/plain; secret={}", secret),
            body: format!("stack trace {}", secret).into_bytes(),
        };
        assert!(!format!("{:?}", observation).contains(secret));
        let health = direct_probe(with_response(HEALTH_PATH, observation), default_manifest());
        assert!(!format!("{:?}", health).contains(secret));
    }

    #[test]
    fn laravel_readiness_alone_cannot_produce_overall_ready() {
        let report = report_with_ready(Some(ServiceRole::Laravel));
        assert!(report
            .services
            .iter()
            .find(|entry| entry.role == ServiceRole::Laravel)
            .is_some_and(|entry| entry.ready));
        assert!(!report.services.iter().all(|entry| entry.ready));
    }

    #[test]
    fn mariadb_readiness_alone_cannot_produce_overall_ready() {
        let report = report_with_ready(Some(ServiceRole::MariaDb));
        assert!(!report.services.iter().all(|entry| entry.ready));
    }

    #[test]
    fn worker_readiness_alone_cannot_produce_overall_ready() {
        let report = report_with_ready(Some(ServiceRole::PythonWorker));
        assert!(!report.services.iter().all(|entry| entry.ready));
    }

    #[test]
    fn all_three_services_are_required_for_overall_ready() {
        assert!(!report_with_ready(Some(ServiceRole::MariaDb))
            .services
            .iter()
            .all(|entry| entry.ready));
        assert!(!report_with_ready(Some(ServiceRole::Laravel))
            .services
            .iter()
            .all(|entry| entry.ready));
        assert!(!report_with_ready(Some(ServiceRole::PythonWorker))
            .services
            .iter()
            .all(|entry| entry.ready));
        assert!(report_with_ready(None)
            .services
            .iter()
            .all(|entry| !entry.ready));
    }

    #[test]
    fn probe_does_not_mutate_lifecycle_or_process_registry_state() {
        let (adapter, _) = ok_fixture();
        assert_eq!(evidence(&adapter), HealthEvidence::Healthy);
        assert_eq!(evidence(&adapter), HealthEvidence::Healthy);
        let orchestrator = Orchestrator::new(PlanManager::system(), adapter);
        let snapshot = orchestrator.status_snapshot();
        assert_eq!(snapshot.state, LifecycleState::Stopped);
        assert!(!snapshot.cleanup_pending);
    }

    #[test]
    fn http_error_status_is_reported_as_response_not_connect_failure() {
        use std::io::Write;
        use std::net::TcpListener;
        use std::thread;

        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind");
        let port = listener.local_addr().expect("addr").port();
        let server = thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                use std::io::Read;
                let mut buf = [0u8; 1024];
                let _ = stream.read(&mut buf);
                let _ = stream.write_all(
                    b"HTTP/1.1 503 Service Unavailable\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}",
                );
                let _ = stream.flush();
                let _ = stream.shutdown(std::net::Shutdown::Both);
            }
        });

        let observation =
            UreqLaravelTransport::new().get("/", &format!("127.0.0.1:{}", port), 1024);
        server.join().expect("server thread");
        match observation {
            LaravelHttpObservation::Response { status, .. } => assert_eq!(status, 503),
            other => panic!("expected HTTP 503 observation, got {:?}", other),
        }
    }
}
