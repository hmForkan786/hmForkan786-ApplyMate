//! Production HTTP adapters for the approved Laravel and Worker control APIs.
//!
//! All calls are loopback-only, bounded by typed timeouts, authenticated with
//! protected credentials held only in helper memory, and never log or expose
//! credential values. Response parsing is deliberately minimal and fixed.

use std::time::Duration;

use crate::activity::{ActivityError, ActivityObservation, ActivitySource};
use crate::port_alloc::ServiceRole;
use crate::stop_lifecycle::{ControlError, ControlState, LaravelControl, WorkerControl};

const LOOPBACK: &str = "127.0.0.1";
const CONTROL_HEADER: &str = "X-Runtime-Control";
const WORKER_HEADER: &str = "X-WORKER-TOKEN";
const TIMEOUT_MS: u64 = 2_000;
const MAX_BODY: u64 = 2048;

#[derive(Debug, Clone)]
pub struct HttpControlClient {
    agent: ureq::Agent,
    laravel_port: u16,
    worker_port: u16,
    control_token: String,
    worker_token: String,
}

impl HttpControlClient {
    pub fn new(
        laravel_port: u16,
        worker_port: u16,
        control_token: &str,
        worker_token: &str,
    ) -> Self {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_millis(TIMEOUT_MS)))
            .timeout_connect(Some(Duration::from_millis(TIMEOUT_MS)))
            .timeout_recv_response(Some(Duration::from_millis(TIMEOUT_MS)))
            .timeout_recv_body(Some(Duration::from_millis(TIMEOUT_MS)))
            .max_redirects(0)
            .build();
        Self {
            agent: config.new_agent(),
            laravel_port,
            worker_port,
            control_token: control_token.to_string(),
            worker_token: worker_token.to_string(),
        }
    }

    fn request(
        &self,
        port: u16,
        path: &str,
        method: &str,
        token: &str,
        header: &str,
    ) -> Result<String, ControlError> {
        let url = format!("http://{}:{}{}", LOOPBACK, port, path);
        let response = match method {
            "GET" => self.agent.get(&url).header(header, token).call(),
            "POST" => self.agent.post(&url).header(header, token).send(""),
            _ => return Err(ControlError::InvalidState),
        }
        .map_err(|error| match error {
            ureq::Error::StatusCode(401) | ureq::Error::StatusCode(403) => {
                ControlError::Unauthorized
            }
            ureq::Error::Timeout(_) => ControlError::Unavailable,
            _ => ControlError::Unavailable,
        })?;
        if response.status().as_u16() == 401 || response.status().as_u16() == 403 {
            return Err(ControlError::Unauthorized);
        }
        response
            .into_body()
            .with_config()
            .limit(MAX_BODY)
            .read_to_string()
            .map_err(|_| ControlError::Unavailable)
    }

    fn laravel(&self, path: &str, method: &str) -> Result<String, ControlError> {
        self.request(
            self.laravel_port,
            path,
            method,
            &self.control_token,
            CONTROL_HEADER,
        )
    }

    fn worker(&self, path: &str, method: &str) -> Result<String, ControlError> {
        self.request(
            self.worker_port,
            path,
            method,
            &self.worker_token,
            WORKER_HEADER,
        )
    }
}

fn parse_state(body: &str) -> ControlState {
    for state in [
        ControlState::Accepting,
        ControlState::Draining,
        ControlState::Drained,
        ControlState::ExitRequested,
    ] {
        if body.contains(&format!("\"state\":\"{}\"", state.as_str()))
            || body.contains(&format!("\"status\":\"{}\"", state.as_str()))
        {
            return state;
        }
    }
    ControlState::Unknown
}

fn parse_count(body: &str, key: &str) -> u64 {
    parse_optional_count(body, key).unwrap_or(0)
}

/// A missing count is deliberately distinct from a zero count. Command
/// shutdown may only proceed on `Some(0)`; `None` remains unknown activity.
fn parse_optional_count(body: &str, key: &str) -> Option<u64> {
    let needle = format!("\"{}\":", key);
    let offset = body.find(&needle)?;
    let digits: String = body[offset + needle.len()..]
        .trim_start()
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

impl WorkerControl for HttpControlClient {
    fn drain(&self) -> Result<ControlState, ControlError> {
        Ok(parse_state(&self.worker("/control/drain", "POST")?))
    }

    fn status(&self) -> Result<ControlState, ControlError> {
        Ok(parse_state(&self.worker("/control/status", "GET")?))
    }

    fn request_exit(&self) -> Result<(), ControlError> {
        self.worker("/control/exit", "POST").map(|_| ())
    }
}

impl LaravelControl for HttpControlClient {
    fn enter_drain(&self) -> Result<ControlState, ControlError> {
        Ok(parse_state(&self.laravel("/api/v1/runtime/drain", "POST")?))
    }

    fn status(&self) -> Result<ControlState, ControlError> {
        Ok(parse_state(&self.laravel("/api/v1/runtime/status", "GET")?))
    }

    fn request_exit(&self) -> Result<(), ControlError> {
        self.laravel("/api/v1/runtime/exit", "POST").map(|_| ())
    }
}

impl ActivitySource for HttpControlClient {
    fn observe(&self) -> Result<Vec<ActivityObservation>, ActivityError> {
        self.observe_excluding(&[])
    }

    fn observe_excluding(
        &self,
        verified_stopped: &[ServiceRole],
    ) -> Result<Vec<ActivityObservation>, ActivityError> {
        let laravel_stopped = verified_stopped.contains(&ServiceRole::Laravel);
        let worker_stopped = verified_stopped.contains(&ServiceRole::PythonWorker);
        let queue_stopped = verified_stopped.contains(&ServiceRole::QueueWorker);
        let scheduler_stopped = verified_stopped.contains(&ServiceRole::Scheduler);

        let laravel_body = if laravel_stopped {
            None
        } else {
            Some(
                self.laravel("/api/v1/runtime/activity", "GET")
                    .map_err(|_| ActivityError::LaravelUnknown)?,
            )
        };
        let worker_body = if worker_stopped {
            None
        } else {
            Some(
                self.worker("/control/status", "GET")
                    .map_err(|_| ActivityError::WorkerUnknown)?,
            )
        };
        // Command activity comes from the same authenticated Laravel snapshot.
        // A missing field is unknown, never a proven zero. An independently
        // verified command exit is the only other source of Known/zero.
        let queue_in_flight = if queue_stopped {
            Some(0)
        } else {
            laravel_body
                .as_deref()
                .and_then(|body| parse_optional_count(body, "queue_in_flight"))
        };
        let scheduler_in_flight = if scheduler_stopped {
            Some(0)
        } else {
            laravel_body
                .as_deref()
                .and_then(|body| parse_optional_count(body, "scheduler_in_flight"))
        };
        let laravel_command_fields_known = laravel_body
            .as_deref()
            .map(|body| {
                parse_optional_count(body, "queue_in_flight").is_some()
                    && parse_optional_count(body, "scheduler_in_flight").is_some()
            })
            .unwrap_or(true); // no body means Laravel was independently stopped

        Ok(vec![
            ActivityObservation {
                source: "laravel",
                state: match &laravel_body {
                    None => crate::activity::ActivityState::Known, // independently stopped
                    Some(body)
                        if body.contains("\"state\":\"unknown\"")
                            || !laravel_command_fields_known =>
                    {
                        crate::activity::ActivityState::Unknown
                    }
                    Some(_) => crate::activity::ActivityState::Known,
                },
                active_requests: laravel_body
                    .as_deref()
                    .map(|body| parse_count(body, "active_requests"))
                    .unwrap_or(0),
                dashboard_leases: laravel_body
                    .as_deref()
                    .map(|body| parse_count(body, "dashboard_leases"))
                    .unwrap_or(0),
                worker_in_flight: 0,
                queue_in_flight: 0,
                scheduler_in_flight: 0,
            },
            ActivityObservation {
                source: "queue",
                state: if queue_in_flight.is_some() {
                    crate::activity::ActivityState::Known
                } else {
                    crate::activity::ActivityState::Unknown
                },
                queue_in_flight: queue_in_flight.unwrap_or(0),
                ..ActivityObservation::known("queue")
            },
            ActivityObservation {
                source: "scheduler",
                state: if scheduler_in_flight.is_some() {
                    crate::activity::ActivityState::Known
                } else {
                    crate::activity::ActivityState::Unknown
                },
                scheduler_in_flight: scheduler_in_flight.unwrap_or(0),
                ..ActivityObservation::known("scheduler")
            },
            ActivityObservation {
                source: "worker",
                state: match &worker_body {
                    None => crate::activity::ActivityState::Known, // independently stopped
                    Some(body) if parse_state(body) == ControlState::Unknown => {
                        crate::activity::ActivityState::Unknown
                    }
                    Some(_) => crate::activity::ActivityState::Known,
                },
                active_requests: 0,
                dashboard_leases: 0,
                worker_in_flight: worker_body
                    .as_deref()
                    .map(|body| parse_count(body, "in_flight"))
                    .unwrap_or(0),
                queue_in_flight: 0,
                scheduler_in_flight: 0,
            },
        ])
    }
}
