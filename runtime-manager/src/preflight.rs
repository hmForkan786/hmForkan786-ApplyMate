//! Stage 3C-5D: canonical preflight diagnostics contract.
//!
//! This module is the single Rust implementation of the documented
//! `PreflightItem` / `PreflightReport` schema. Feature-specific preflight
//! helpers (PHP, MariaDB, ...) produce `Vec<PreflightItem>`; they never define
//! their own schema. No process is launched by this module.

use std::fmt;

/// Classification of a preflight component.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreflightClassification {
    Required,
    Optional,
}

/// Status reported for one preflight component.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreflightStatus {
    Ready,
    Missing,
    VersionMismatch,
    NotApplicable,
    Unknown,
}

impl PreflightStatus {
    pub fn is_blocking(self) -> bool {
        matches!(self, Self::Missing | Self::VersionMismatch | Self::Unknown)
    }
}

/// One diagnostic row. Fields are non-secret by construction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreflightItem {
    pub component_id: String,
    pub display_name: String,
    pub classification: PreflightClassification,
    pub status: PreflightStatus,
    pub expected: String,
    pub detected: String,
    pub depends_on: Vec<String>,
    pub remediation: String,
}

/// Aggregated report. `blocked_services` lists services that cannot start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreflightReport {
    pub items: Vec<PreflightItem>,
    pub blocked_services: Vec<String>,
    pub overall: PreflightStatus,
}

impl PreflightReport {
    pub fn from_items(items: Vec<PreflightItem>, blocked_services: Vec<String>) -> Self {
        let overall = if blocked_services.is_empty()
            && items.iter().all(|i| {
                !i.classification.eq(&PreflightClassification::Required)
                    || i.status == PreflightStatus::Ready
            }) {
            PreflightStatus::Ready
        } else {
            PreflightStatus::Missing
        };
        Self {
            items,
            blocked_services,
            overall,
        }
    }
}

impl fmt::Display for PreflightStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Ready => "ready",
            Self::Missing => "missing",
            Self::VersionMismatch => "version_mismatch",
            Self::NotApplicable => "not_applicable",
            Self::Unknown => "unknown",
        };
        write!(f, "{}", text)
    }
}
