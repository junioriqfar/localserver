use std::fmt;
use std::fs;
use std::io;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use command_group::{CommandGroup, GroupChild};

use super::{CommandSpec, ProcessExit, ProcessState, ProcessStatus, ServiceProcessSpec};

#[derive(Debug)]
pub enum ProcessError {
    Io(io::Error),
    Spawn(String),
    StopCommand(String),
    InvalidState(ProcessStatus),
    LockPoisoned,
}

impl fmt::Display for ProcessError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "process io error: {error}"),
            Self::Spawn(message) => write!(formatter, "failed to spawn process: {message}"),
            Self::StopCommand(message) => write!(formatter, "graceful stop failed: {message}"),
            Self::InvalidState(status) => {
                write!(formatter, "invalid process state: {status:?}")
            }
            Self::LockPoisoned => write!(formatter, "process supervisor lock is poisoned"),
        }
    }
}

impl std::error::Error for ProcessError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<io::Error> for ProcessError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

pub trait ManagedChild: Send {
    fn id(&self) -> u32;
    fn try_wait(&mut self) -> Result<Option<ProcessExit>, ProcessError>;
    fn kill(&mut self) -> Result<(), ProcessError>;
}

pub trait CommandRunner: Send + Sync {
    fn spawn_service(
        &self,
        spec: &ServiceProcessSpec,
    ) -> Result<Box<dyn ManagedChild>, ProcessError>;

    fn run_command(
        &self,
        command: &CommandSpec,
        working_dir: Option<&Path>,
    ) -> Result<ProcessExit, ProcessError>;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct SystemCommandRunner;

struct SystemChild {
    child: GroupChild,
}

impl ManagedChild for SystemChild {
    fn id(&self) -> u32 {
        self.child.id()
    }

    fn try_wait(&mut self) -> Result<Option<ProcessExit>, ProcessError> {
        self.child
            .try_wait()
            .map(|status| status.map(exit_from_status))
            .map_err(ProcessError::Io)
    }

    fn kill(&mut self) -> Result<(), ProcessError> {
        self.child.kill().map_err(ProcessError::Io)
    }
}

impl CommandRunner for SystemCommandRunner {
    fn spawn_service(
        &self,
        spec: &ServiceProcessSpec,
    ) -> Result<Box<dyn ManagedChild>, ProcessError> {
        if spec.executable.trim().is_empty() {
            return Err(ProcessError::Spawn("executable is empty".to_string()));
        }

        let mut command = Command::new(&spec.executable);
        command.args(&spec.args);
        if let Some(working_dir) = &spec.working_dir {
            command.current_dir(working_dir);
        }

        match &spec.log_path {
            Some(log_path) => {
                if let Some(parent) = log_path.parent() {
                    fs::create_dir_all(parent).map_err(ProcessError::Io)?;
                }
                let stdout = fs::File::create(log_path).map_err(ProcessError::Io)?;
                let stderr = stdout.try_clone().map_err(ProcessError::Io)?;
                command
                    .stdin(Stdio::null())
                    .stdout(Stdio::from(stdout))
                    .stderr(Stdio::from(stderr));
            }
            None => {
                command
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null());
            }
        }

        let child = command.group_spawn().map_err(ProcessError::Io)?;
        Ok(Box::new(SystemChild { child }))
    }

    fn run_command(
        &self,
        command: &CommandSpec,
        working_dir: Option<&Path>,
    ) -> Result<ProcessExit, ProcessError> {
        let mut process = Command::new(&command.executable);
        process.args(&command.args);
        process.envs(command.env.iter().map(|(key, value)| (key, value)));
        if let Some(working_dir) = working_dir {
            process.current_dir(working_dir);
        }
        process
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        process
            .status()
            .map(exit_from_status)
            .map_err(ProcessError::Io)
    }
}

fn exit_from_status(status: std::process::ExitStatus) -> ProcessExit {
    ProcessExit {
        success: status.success(),
        code: status.code(),
    }
}

struct Inner {
    child: Option<Box<dyn ManagedChild>>,
    status: ProcessStatus,
    pid: Option<u32>,
    last_error: Option<String>,
}

impl Inner {
    fn new() -> Self {
        Self {
            child: None,
            status: ProcessStatus::Stopped,
            pid: None,
            last_error: None,
        }
    }
}

pub struct ProcessSupervisor {
    spec: ServiceProcessSpec,
    runner: Arc<dyn CommandRunner>,
    stop_timeout: Duration,
    poll_interval: Duration,
    inner: Mutex<Inner>,
}

impl ProcessSupervisor {
    pub fn new(spec: ServiceProcessSpec) -> Self {
        Self::with_runner(spec, Arc::new(SystemCommandRunner))
    }

    pub fn with_runner(spec: ServiceProcessSpec, runner: Arc<dyn CommandRunner>) -> Self {
        Self {
            spec,
            runner,
            stop_timeout: Duration::from_secs(5),
            poll_interval: Duration::from_millis(10),
            inner: Mutex::new(Inner::new()),
        }
    }

    pub fn with_stop_timeout(mut self, timeout: Duration) -> Self {
        self.stop_timeout = timeout;
        self
    }

    pub fn with_poll_interval(mut self, interval: Duration) -> Self {
        self.poll_interval = interval;
        self
    }

    pub fn spec(&self) -> &ServiceProcessSpec {
        &self.spec
    }

    pub fn state(&self) -> ProcessState {
        match self.inner.lock() {
            Ok(mut inner) => {
                refresh_locked(&mut inner);
                snapshot_locked(&inner)
            }
            Err(_) => ProcessState {
                status: ProcessStatus::Error,
                pid: None,
                last_error: Some("process supervisor lock is poisoned".to_string()),
            },
        }
    }

    pub fn start(&self) -> Result<ProcessState, ProcessError> {
        let mut inner = self.lock()?;
        refresh_locked(&mut inner);

        if inner.child.is_some()
            || matches!(
                inner.status,
                ProcessStatus::Starting | ProcessStatus::Running | ProcessStatus::Stopping
            )
        {
            return Err(ProcessError::InvalidState(inner.status));
        }

        inner.status = ProcessStatus::Starting;
        inner.pid = None;
        inner.last_error = None;

        match self.runner.spawn_service(&self.spec) {
            Ok(child) => {
                inner.pid = Some(child.id());
                inner.child = Some(child);
                inner.status = ProcessStatus::Running;
                Ok(snapshot_locked(&inner))
            }
            Err(error) => {
                inner.status = ProcessStatus::Error;
                inner.last_error = Some(error.to_string());
                Err(error)
            }
        }
    }

    pub fn stop(&self) -> Result<ProcessState, ProcessError> {
        let mut inner = self.lock()?;
        refresh_locked(&mut inner);

        if inner.child.is_none() {
            inner.status = ProcessStatus::Stopped;
            inner.pid = None;
            return Ok(snapshot_locked(&inner));
        }

        inner.status = ProcessStatus::Stopping;
        let mut last_error = None;

        if let Some(command) = &self.spec.graceful_stop {
            match self
                .runner
                .run_command(command, self.spec.working_dir.as_deref())
            {
                Ok(exit) if !exit.success => {
                    last_error = Some(format!("stop command exited with {:?}", exit.code));
                }
                Ok(_) => {}
                Err(error) => last_error = Some(error.to_string()),
            }
        }

        let deadline = Instant::now() + self.stop_timeout;
        loop {
            let waited = inner.child.as_mut().map(|child| child.try_wait());
            match waited {
                Some(Ok(Some(_))) => {
                    inner.child = None;
                    inner.pid = None;
                    inner.status = ProcessStatus::Stopped;
                    inner.last_error = last_error;
                    return Ok(snapshot_locked(&inner));
                }
                Some(Ok(None)) => {}
                Some(Err(error)) => {
                    last_error = Some(error.to_string());
                    break;
                }
                None => break,
            }

            if Instant::now() >= deadline {
                break;
            }
            thread::sleep(self.poll_interval);
        }

        if let Some(child) = inner.child.as_mut()
            && let Err(error) = child.kill()
        {
            last_error = Some(error.to_string());
        }

        let mut exited = false;
        for _ in 0..20 {
            let waited = inner.child.as_mut().map(|child| child.try_wait());
            match waited {
                Some(Ok(Some(_))) => {
                    exited = true;
                    break;
                }
                Some(Ok(None)) => thread::sleep(self.poll_interval),
                Some(Err(error)) => {
                    last_error = Some(error.to_string());
                    break;
                }
                None => {
                    exited = true;
                    break;
                }
            }
        }

        if !exited && last_error.is_none() {
            last_error = Some("process did not exit after force kill".to_string());
        }

        inner.child = None;
        inner.pid = None;
        inner.status = if exited {
            ProcessStatus::Stopped
        } else {
            ProcessStatus::Error
        };
        inner.last_error = last_error;

        Ok(snapshot_locked(&inner))
    }

    pub fn health_check(&self) -> Result<Option<ProcessExit>, ProcessError> {
        match &self.spec.health_check {
            Some(command) => self
                .runner
                .run_command(command, self.spec.working_dir.as_deref())
                .map(Some),
            None => Ok(None),
        }
    }

    fn lock(&self) -> Result<MutexGuard<'_, Inner>, ProcessError> {
        self.inner.lock().map_err(|_| ProcessError::LockPoisoned)
    }
}

fn refresh_locked(inner: &mut Inner) {
    let waited = match inner.child.as_mut() {
        Some(child) => child.try_wait(),
        None => return,
    };

    match waited {
        Ok(Some(exit)) => {
            let pid = inner.pid.take();
            inner.child = None;
            if exit.success {
                inner.status = ProcessStatus::Stopped;
                inner.last_error = None;
            } else {
                inner.status = ProcessStatus::Error;
                inner.last_error = Some(match (pid, exit.code) {
                    (Some(pid), Some(code)) => {
                        format!("process {pid} exited unexpectedly with code {code}")
                    }
                    (Some(pid), None) => format!("process {pid} exited unexpectedly"),
                    (None, Some(code)) => format!("process exited unexpectedly with code {code}"),
                    (None, None) => "process exited unexpectedly".to_string(),
                });
            }
        }
        Ok(None) => {}
        Err(error) => {
            inner.status = ProcessStatus::Error;
            inner.last_error = Some(error.to_string());
        }
    }
}

fn snapshot_locked(inner: &Inner) -> ProcessState {
    ProcessState {
        status: inner.status,
        pid: inner.pid,
        last_error: inner.last_error.clone(),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use super::*;

    struct FakeControl {
        alive: AtomicBool,
        exit_success: AtomicBool,
        stop_exits: AtomicBool,
        spawn_fails: AtomicBool,
    }

    impl FakeControl {
        fn new() -> Self {
            Self {
                alive: AtomicBool::new(false),
                exit_success: AtomicBool::new(true),
                stop_exits: AtomicBool::new(true),
                spawn_fails: AtomicBool::new(false),
            }
        }
    }

    struct FakeRunner {
        control: Arc<FakeControl>,
        spawns: AtomicUsize,
        commands: AtomicUsize,
    }

    impl FakeRunner {
        fn new() -> Self {
            Self {
                control: Arc::new(FakeControl::new()),
                spawns: AtomicUsize::new(0),
                commands: AtomicUsize::new(0),
            }
        }
    }

    struct FakeChild {
        control: Arc<FakeControl>,
    }

    impl ManagedChild for FakeChild {
        fn id(&self) -> u32 {
            4242
        }

        fn try_wait(&mut self) -> Result<Option<ProcessExit>, ProcessError> {
            if self.control.alive.load(Ordering::SeqCst) {
                Ok(None)
            } else {
                let success = self.control.exit_success.load(Ordering::SeqCst);
                Ok(Some(ProcessExit {
                    success,
                    code: Some(if success { 0 } else { 1 }),
                }))
            }
        }

        fn kill(&mut self) -> Result<(), ProcessError> {
            self.control.alive.store(false, Ordering::SeqCst);
            Ok(())
        }
    }

    impl CommandRunner for FakeRunner {
        fn spawn_service(
            &self,
            _spec: &ServiceProcessSpec,
        ) -> Result<Box<dyn ManagedChild>, ProcessError> {
            if self.control.spawn_fails.load(Ordering::SeqCst) {
                return Err(ProcessError::Spawn("fake spawn failure".to_string()));
            }

            self.spawns.fetch_add(1, Ordering::SeqCst);
            self.control.alive.store(true, Ordering::SeqCst);
            self.control.exit_success.store(true, Ordering::SeqCst);
            Ok(Box::new(FakeChild {
                control: self.control.clone(),
            }))
        }

        fn run_command(
            &self,
            command: &CommandSpec,
            _working_dir: Option<&Path>,
        ) -> Result<ProcessExit, ProcessError> {
            self.commands.fetch_add(1, Ordering::SeqCst);
            if command.executable == "stop" && self.control.stop_exits.load(Ordering::SeqCst) {
                self.control.alive.store(false, Ordering::SeqCst);
            }
            Ok(ProcessExit {
                success: true,
                code: Some(0),
            })
        }
    }

    fn fake_spec() -> ServiceProcessSpec {
        ServiceProcessSpec {
            executable: "fake-service".to_string(),
            args: Vec::new(),
            working_dir: None,
            log_path: None,
            graceful_stop: Some(CommandSpec::new("stop")),
            health_check: None,
        }
    }

    #[test]
    fn starts_and_stops_fake_process_tree() {
        let runner = Arc::new(FakeRunner::new());
        let supervisor = ProcessSupervisor::with_runner(fake_spec(), runner.clone())
            .with_stop_timeout(Duration::from_millis(50))
            .with_poll_interval(Duration::from_millis(1));

        assert_eq!(supervisor.state().status, ProcessStatus::Stopped);

        let running = supervisor.start().unwrap();
        assert_eq!(running.status, ProcessStatus::Running);
        assert_eq!(running.pid, Some(4242));
        assert!(runner.control.alive.load(Ordering::SeqCst));

        let stopped = supervisor.stop().unwrap();
        assert_eq!(stopped.status, ProcessStatus::Stopped);
        assert!(stopped.pid.is_none());
        assert!(!runner.control.alive.load(Ordering::SeqCst));
        assert_eq!(runner.spawns.load(Ordering::SeqCst), 1);
        assert_eq!(runner.commands.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn force_kills_when_graceful_stop_does_not_exit() {
        let runner = Arc::new(FakeRunner::new());
        runner.control.stop_exits.store(false, Ordering::SeqCst);
        let supervisor = ProcessSupervisor::with_runner(fake_spec(), runner.clone())
            .with_stop_timeout(Duration::from_millis(10))
            .with_poll_interval(Duration::from_millis(1));

        supervisor.start().unwrap();
        let stopped = supervisor.stop().unwrap();

        assert_eq!(stopped.status, ProcessStatus::Stopped);
        assert!(!runner.control.alive.load(Ordering::SeqCst));
        assert_eq!(runner.commands.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn reports_spawn_failure_and_allows_retry() {
        let runner = Arc::new(FakeRunner::new());
        runner.control.spawn_fails.store(true, Ordering::SeqCst);
        let supervisor = ProcessSupervisor::with_runner(fake_spec(), runner.clone())
            .with_stop_timeout(Duration::from_millis(10))
            .with_poll_interval(Duration::from_millis(1));

        assert!(matches!(supervisor.start(), Err(ProcessError::Spawn(_))));
        let failed = supervisor.state();
        assert_eq!(failed.status, ProcessStatus::Error);
        assert!(failed.last_error.is_some());

        runner.control.spawn_fails.store(false, Ordering::SeqCst);
        assert_eq!(supervisor.start().unwrap().status, ProcessStatus::Running);
        assert_eq!(supervisor.stop().unwrap().status, ProcessStatus::Stopped);
    }

    #[test]
    fn exposes_unexpected_exit_as_error() {
        let runner = Arc::new(FakeRunner::new());
        let supervisor = ProcessSupervisor::with_runner(fake_spec(), runner.clone());

        supervisor.start().unwrap();
        runner.control.exit_success.store(false, Ordering::SeqCst);
        runner.control.alive.store(false, Ordering::SeqCst);

        let state = supervisor.state();
        assert_eq!(state.status, ProcessStatus::Error);
        assert!(state.pid.is_none());
        assert!(state.last_error.unwrap().contains("exited unexpectedly"));
    }

    #[test]
    fn runs_health_check_command() {
        let runner = Arc::new(FakeRunner::new());
        let mut spec = fake_spec();
        spec.health_check = Some(CommandSpec::new("health"));
        let supervisor = ProcessSupervisor::with_runner(spec, runner.clone());

        let exit = supervisor.health_check().unwrap().unwrap();
        assert!(exit.success);
        assert_eq!(runner.commands.load(Ordering::SeqCst), 1);
    }

    #[cfg(windows)]
    #[test]
    fn spawn_service_redirects_stdout_and_stderr_to_log_file() {
        let root = tempfile::tempdir().unwrap();
        let log_path = root.path().join("logs").join("service.log");
        let mut spec = ServiceProcessSpec::new("cmd");
        spec.args = vec!["/C".to_string(), "echo hello & echo oops 1>&2".to_string()];
        spec.log_path = Some(log_path.clone());

        let supervisor = ProcessSupervisor::new(spec)
            .with_stop_timeout(Duration::from_millis(200))
            .with_poll_interval(Duration::from_millis(10));

        supervisor.start().unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while supervisor.state().status != ProcessStatus::Stopped {
            assert!(Instant::now() < deadline, "process did not exit in time");
            thread::sleep(Duration::from_millis(10));
        }

        let contents = fs::read_to_string(&log_path).unwrap();
        assert!(contents.contains("hello"));
        assert!(contents.contains("oops"));
    }

    #[cfg(windows)]
    #[test]
    fn run_command_applies_environment_variables() {
        let runner = SystemCommandRunner;
        let mut command = CommandSpec::new("cmd");
        command.args = vec!["/C".to_string(), "exit %LOCALSERVER_TEST_EXIT%".to_string()];
        command.env = vec![("LOCALSERVER_TEST_EXIT".to_string(), "7".to_string())];

        let exit = runner.run_command(&command, None).unwrap();
        assert!(!exit.success);
        assert_eq!(exit.code, Some(7));
    }

    #[cfg(windows)]
    #[test]
    fn starts_and_stops_real_long_running_command() {
        let mut spec = ServiceProcessSpec::new("cmd");
        spec.args = ["/C", "ping", "-n", "30", "127.0.0.1"]
            .into_iter()
            .map(str::to_string)
            .collect();
        let supervisor = ProcessSupervisor::new(spec)
            .with_stop_timeout(Duration::from_millis(200))
            .with_poll_interval(Duration::from_millis(10));

        let started = supervisor.start().unwrap();
        assert_eq!(started.status, ProcessStatus::Running);
        thread::sleep(Duration::from_millis(100));
        assert_eq!(supervisor.state().status, ProcessStatus::Running);

        let stopped = supervisor.stop().unwrap();
        assert_eq!(stopped.status, ProcessStatus::Stopped);
        assert!(stopped.pid.is_none());
    }
}
