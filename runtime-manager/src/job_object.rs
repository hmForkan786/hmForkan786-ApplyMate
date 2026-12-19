//! D-04: one helper-owned Windows Job Object for runtime child processes.
//!
//! The Job Object is **unnamed**, created once per helper, and used only for
//! ownership grouping and liveness observation. It is deliberately configured
//! with no automatic child termination: `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`
//! is never set, so helper exit or crash does not kill runtime services.
//!
//! Job membership is never treated as identity evidence. Every process must
//! still pass the existing PID + executable path + start FILETIME + command
//! hash + loopback listener verification in `ProcessRegistry`.
//!
//! All Win32 calls sit behind [`JobObjectApi`] so tests can inject failures and
//! record calls without creating kernel objects or touching real processes.

use std::ffi::c_void;
use std::sync::Arc;

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
    SetInformationJobObject, JOBOBJECT_BASIC_LIMIT_INFORMATION,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};

/// Exact `windows-sys` feature required by this module.
pub const REQUIRED_CARGO_FEATURE: &str = "Win32_System_JobObjects";

/// A process handle. Only handles returned by the helper's own `Child::spawn`
/// should ever be passed here; no PID is accepted as a substitute.
pub type RawProcessHandle = usize;

/// Owned handle to the helper's Job Object (non-zero by construction).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JobHandle(usize);

impl JobHandle {
    pub fn from_raw(value: usize) -> Option<Self> {
        if value == 0 {
            None
        } else {
            Some(Self(value))
        }
    }

    pub fn raw(self) -> usize {
        self.0
    }
}

/// Configuration applied to the Job Object at initialization.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JobConfiguration {
    pub limit_flags: u32,
}

impl JobConfiguration {
    /// Approved D-04 policy: no limits, and in particular no kill-on-close.
    pub fn helper_owned() -> Self {
        Self { limit_flags: 0 }
    }

    pub fn permits_kill_on_close(&self) -> bool {
        self.limit_flags & JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE != 0
    }
}

/// Safe, structured failure categories. No secret or path is ever included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobObjectError {
    CreationFailed(i32),
    ConfigurationFailed(i32),
    AssignmentFailed(i32),
    CloseFailed(i32),
    NotInitialized,
    InvalidProcessHandle,
}

impl JobObjectError {
    pub fn code(self) -> &'static str {
        match self {
            Self::CreationFailed(_) => "job_object_creation_failed",
            Self::ConfigurationFailed(_) => "job_object_configuration_failed",
            Self::AssignmentFailed(_) => "job_object_assignment_failed",
            Self::CloseFailed(_) => "job_object_close_failed",
            Self::NotInitialized => "job_object_unavailable",
            Self::InvalidProcessHandle => "invalid_process_handle",
        }
    }
}

/// Injectable Win32 seam for Job Object operations.
pub trait JobObjectApi: Send + Sync {
    fn create(&self) -> Result<JobHandle, JobObjectError>;
    fn configure(&self, job: JobHandle, config: JobConfiguration) -> Result<(), JobObjectError>;
    fn assign(&self, job: JobHandle, process: RawProcessHandle) -> Result<(), JobObjectError>;
    fn close(&self, job: JobHandle) -> Result<(), JobObjectError>;
}

/// Production implementation using the already-cached `windows-sys` crate.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemJobObjectApi;

impl JobObjectApi for SystemJobObjectApi {
    fn create(&self) -> Result<JobHandle, JobObjectError> {
        // SAFETY: an unnamed Job Object needs no security attributes or name.
        let raw =
            unsafe { CreateJobObjectW(std::ptr::null::<SECURITY_ATTRIBUTES>(), std::ptr::null()) };
        if raw.is_null() || raw == INVALID_HANDLE_VALUE {
            return Err(JobObjectError::CreationFailed(
                unsafe { GetLastError() } as i32
            ));
        }
        JobHandle::from_raw(raw as usize).ok_or(JobObjectError::CreationFailed(0))
    }

    fn configure(&self, job: JobHandle, config: JobConfiguration) -> Result<(), JobObjectError> {
        // start FILETIME and identity checks are unaffected by these limits.
        let basic = JOBOBJECT_BASIC_LIMIT_INFORMATION {
            LimitFlags: config.limit_flags,
            ..Default::default()
        };
        let info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION {
            BasicLimitInformation: basic,
            ..Default::default()
        };
        // SAFETY: `info` is a valid repr(C) structure of the documented size.
        let ok = unsafe {
            SetInformationJobObject(
                job.raw() as HANDLE,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const c_void,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
        };
        if ok == 0 {
            return Err(JobObjectError::ConfigurationFailed(
                unsafe { GetLastError() } as i32,
            ));
        }
        Ok(())
    }

    fn assign(&self, job: JobHandle, process: RawProcessHandle) -> Result<(), JobObjectError> {
        // SAFETY: both handles are owned by the helper and remain open here.
        let ok = unsafe { AssignProcessToJobObject(job.raw() as HANDLE, process as HANDLE) };
        if ok == 0 {
            return Err(JobObjectError::AssignmentFailed(
                unsafe { GetLastError() } as i32
            ));
        }
        Ok(())
    }

    fn close(&self, job: JobHandle) -> Result<(), JobObjectError> {
        // SAFETY: `job` is owned by this owner and is closed exactly once.
        let ok = unsafe { CloseHandle(job.raw() as HANDLE) };
        if ok == 0 {
            return Err(JobObjectError::CloseFailed(unsafe { GetLastError() } as i32));
        }
        Ok(())
    }
}

/// Assignment seam used by the Start coordinator. Implemented only by the
/// helper-owned [`JobObjectOwner`]; tests use an explicit mock.
pub trait JobAssigner {
    fn assign_process(&self, process: RawProcessHandle) -> Result<(), JobObjectError>;
}

/// One helper-owned Job Object. Created and configured before any service is
/// launched, and shared by every runtime child through [`JobAssigner`].
pub struct JobObjectOwner {
    backend: Arc<dyn JobObjectApi>,
    handle: Option<JobHandle>,
}

impl JobObjectOwner {
    /// Creates and configures the single Job Object. A configuration failure
    /// closes the freshly created handle before returning the error.
    pub fn initialize(backend: Arc<dyn JobObjectApi>) -> Result<Self, JobObjectError> {
        let job = backend.create()?;
        let config = JobConfiguration::helper_owned();
        if let Err(error) = backend.configure(job, config) {
            let _ = backend.close(job);
            return Err(error);
        }
        Ok(Self {
            backend,
            handle: Some(job),
        })
    }

    pub fn handle(&self) -> Option<JobHandle> {
        self.handle
    }

    fn assign_checked(&self, process: RawProcessHandle) -> Result<(), JobObjectError> {
        let job = self.handle.ok_or(JobObjectError::NotInitialized)?;
        if process == 0 {
            return Err(JobObjectError::InvalidProcessHandle);
        }
        self.backend.assign(job, process)
    }
}

impl JobAssigner for JobObjectOwner {
    fn assign_process(&self, process: RawProcessHandle) -> Result<(), JobObjectError> {
        self.assign_checked(process)
    }
}

impl<T: JobAssigner + ?Sized> JobAssigner for Arc<T> {
    fn assign_process(&self, process: RawProcessHandle) -> Result<(), JobObjectError> {
        (**self).assign_process(process)
    }
}

impl Drop for JobObjectOwner {
    fn drop(&mut self) {
        if let Some(job) = self.handle.take() {
            let _ = self.backend.close(job);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;

    #[derive(Default)]
    struct Calls {
        create: usize,
        configure: Vec<(JobHandle, JobConfiguration)>,
        assign: Vec<(JobHandle, RawProcessHandle)>,
        close: Vec<JobHandle>,
    }

    struct MockApi {
        calls: Mutex<Calls>,
        next_job: AtomicUsize,
        create_error: Option<JobObjectError>,
        configure_error: Option<JobObjectError>,
        assign_error: Option<JobObjectError>,
    }

    impl MockApi {
        fn new() -> Self {
            Self {
                calls: Mutex::new(Calls::default()),
                next_job: AtomicUsize::new(1),
                create_error: None,
                configure_error: None,
                assign_error: None,
            }
        }

        fn snapshot(&self) -> Calls {
            self.calls.lock().expect("calls").clone()
        }
    }

    impl JobObjectApi for MockApi {
        fn create(&self) -> Result<JobHandle, JobObjectError> {
            self.calls.lock().expect("calls").create += 1;
            if let Some(error) = self.create_error {
                return Err(error);
            }
            let value = self.next_job.fetch_add(1, Ordering::SeqCst);
            JobHandle::from_raw(value).ok_or(JobObjectError::CreationFailed(0))
        }

        fn configure(
            &self,
            job: JobHandle,
            config: JobConfiguration,
        ) -> Result<(), JobObjectError> {
            self.calls
                .lock()
                .expect("calls")
                .configure
                .push((job, config));
            if let Some(error) = self.configure_error {
                return Err(error);
            }
            Ok(())
        }

        fn assign(&self, job: JobHandle, process: RawProcessHandle) -> Result<(), JobObjectError> {
            self.calls
                .lock()
                .expect("calls")
                .assign
                .push((job, process));
            if let Some(error) = self.assign_error {
                return Err(error);
            }
            Ok(())
        }

        fn close(&self, job: JobHandle) -> Result<(), JobObjectError> {
            self.calls.lock().expect("calls").close.push(job);
            Ok(())
        }
    }

    impl Clone for Calls {
        fn clone(&self) -> Self {
            Self {
                create: self.create,
                configure: self.configure.clone(),
                assign: self.assign.clone(),
                close: self.close.clone(),
            }
        }
    }

    fn backend(api: &Arc<MockApi>) -> Arc<dyn JobObjectApi> {
        let cloned: Arc<MockApi> = Arc::clone(api);
        cloned
    }

    fn owner() -> (JobObjectOwner, Arc<MockApi>) {
        let api = Arc::new(MockApi::new());
        let owner = JobObjectOwner::initialize(backend(&api)).expect("initialize");
        (owner, api)
    }

    #[test]
    fn creation_and_initialization_succeed() {
        let (owner, api) = owner();
        assert!(owner.handle().is_some());
        let calls = api.snapshot();
        assert_eq!(calls.create, 1);
        assert_eq!(calls.configure.len(), 1);
        assert!(calls.close.is_empty());
    }

    #[test]
    fn creation_failure_is_reported_without_configuration() {
        let error = JobObjectError::CreationFailed(5);
        let mut mock = MockApi::new();
        mock.create_error = Some(error);
        let failing = Arc::new(mock);
        let result = JobObjectOwner::initialize(backend(&failing));
        assert_eq!(result.err(), Some(error));
        let calls = failing.snapshot();
        assert_eq!(calls.create, 1);
        assert!(calls.configure.is_empty());
        assert!(calls.close.is_empty());
    }

    #[test]
    fn configuration_failure_closes_the_new_handle() {
        let mut mock = MockApi::new();
        mock.configure_error = Some(JobObjectError::ConfigurationFailed(87));
        let api = Arc::new(mock);
        let result = JobObjectOwner::initialize(backend(&api));
        assert_eq!(result.err(), Some(JobObjectError::ConfigurationFailed(87)));
        let calls = api.snapshot();
        assert_eq!(calls.create, 1);
        assert_eq!(calls.close.len(), 1, "fresh handle must be closed");
    }

    #[test]
    fn successful_assignment_records_the_owned_job_and_process_handle() {
        let (owner, api) = owner();
        owner.assign_process(4242).expect("assign");
        let calls = api.snapshot();
        let job = owner.handle().expect("job");
        assert_eq!(calls.assign, vec![(job, 4242)]);
    }

    #[test]
    fn assignment_failure_is_reported_and_not_suppressed() {
        let mut mock = MockApi::new();
        mock.assign_error = Some(JobObjectError::AssignmentFailed(5));
        let api = Arc::new(mock);
        let owner = JobObjectOwner::initialize(backend(&api)).expect("initialize");
        assert_eq!(
            owner.assign_process(99).unwrap_err().code(),
            "job_object_assignment_failed"
        );
    }

    #[test]
    fn zero_or_missing_process_handles_are_rejected() {
        let (owner, _) = owner();
        assert_eq!(
            owner.assign_process(0).unwrap_err(),
            JobObjectError::InvalidProcessHandle
        );
        let uninitialized = JobObjectOwner {
            backend: Arc::new(MockApi::new()) as Arc<dyn JobObjectApi>,
            handle: None,
        };
        assert_eq!(
            uninitialized.assign_process(1).unwrap_err(),
            JobObjectError::NotInitialized
        );
    }

    #[test]
    fn helper_exit_policy_never_sets_kill_on_close() {
        let config = JobConfiguration::helper_owned();
        assert_eq!(config.limit_flags, 0);
        assert!(!config.permits_kill_on_close());
        let (_owner, api) = owner();
        let recorded = api.snapshot().configure;
        assert_eq!(recorded.len(), 1);
        assert!(!recorded[0].1.permits_kill_on_close());
    }

    #[test]
    fn multiple_owners_are_independent_and_close_exactly_once() {
        let api = Arc::new(MockApi::new());
        let first = JobObjectOwner::initialize(backend(&api)).expect("first");
        let second = JobObjectOwner::initialize(backend(&api)).expect("second");
        assert_ne!(first.handle(), second.handle());
        first.assign_process(10).expect("first assign");
        second.assign_process(20).expect("second assign");
        let first_job = first.handle().expect("first job");
        let second_job = second.handle().expect("second job");
        drop(first);
        drop(second);
        let calls = api.snapshot();
        assert_eq!(calls.assign, vec![(first_job, 10), (second_job, 20)]);
        assert_eq!(calls.close, vec![first_job, second_job]);
    }

    #[test]
    fn all_runtime_children_share_one_helper_owned_job() {
        let (owner, api) = owner();
        let job = owner.handle().expect("job");
        for handle in [101, 102, 103] {
            owner.assign_process(handle).expect("assign");
        }
        let calls = api.snapshot();
        assert_eq!(calls.assign.len(), 3);
        assert!(calls
            .assign
            .iter()
            .all(|(observed_job, _)| *observed_job == job));
        assert_eq!(calls.create, 1, "exactly one Job Object per helper");
        assert_eq!(calls.configure.len(), 1);
    }

    #[test]
    fn error_codes_are_safe_and_identifier_free() {
        for error in [
            JobObjectError::CreationFailed(5),
            JobObjectError::ConfigurationFailed(87),
            JobObjectError::AssignmentFailed(5),
            JobObjectError::CloseFailed(6),
            JobObjectError::NotInitialized,
            JobObjectError::InvalidProcessHandle,
        ] {
            let code = error.code();
            assert!(!code.contains(' '));
            assert!(!format!("{:?}", error).contains("token"));
        }
    }
}
