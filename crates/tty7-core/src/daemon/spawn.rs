use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::daemon::protocol::{ClientMsg, DaemonMsg, DaemonVersion};
use crate::daemon::{pidfile, transport};

const STARTUP_TIMEOUT: Duration = Duration::from_secs(3);
const POLL_INTERVAL: Duration = Duration::from_millis(50);
// A version echo takes microseconds on a healthy daemon; a second is already
// generous. The old two-second budget only made an unresponsive daemon's
// stall that much longer before the bounded reap below takes over.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(1);
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(6);
/// How long after the endpoint disappears the daemon process itself gets to
/// finish exiting. Under a graceful shutdown this is milliseconds; the margin
/// covers the Windows descendant reap that runs before `exit`.
const PROCESS_EXIT_TIMEOUT: Duration = Duration::from_secs(5);
#[cfg(any(target_os = "macos", target_os = "linux"))]
const REAP_TERM_TIMEOUT: Duration = Duration::from_secs(6);
#[cfg(any(target_os = "macos", target_os = "linux"))]
const REAP_KILL_TIMEOUT: Duration = Duration::from_secs(2);

static LOCAL_DAEMON: std::sync::Mutex<Option<DaemonVersion>> = std::sync::Mutex::new(None);

pub fn local_daemon_supports(feature: &str) -> bool {
    LOCAL_DAEMON
        .lock()
        .ok()
        .and_then(|guard| guard.as_ref().map(|v| v.has_feature(feature)))
        .unwrap_or(false)
}

fn note_local_daemon(version: Option<DaemonVersion>) {
    if let Ok(mut slot) = LOCAL_DAEMON.lock() {
        *slot = version;
    }
}

/// Stages what [`local_daemon_supports`] and friends report, for tests.
///
/// The GUI's pane-side gates read this record, and the app crate's replay
/// tests build their fake daemons over socket pairs — nothing in those tests
/// would ever run the probe that writes the record, so they stage it here.
pub fn note_local_daemon_for_tests(version: Option<DaemonVersion>) {
    note_local_daemon(version);
}

#[derive(Debug, PartialEq, Eq)]
enum VersionProbe {
    Speaks(DaemonVersion),
    Legacy,
    Unresponsive,
}

// New names lead; the pre-rename spellings stay reapable so an upgrade can
// clear out what the old build left running.
const DAEMON_EXE_STEMS: [&str; 5] = ["7shell", "7shell-server", "tty7-server", "tty7", "tty7-app"];

fn strip_exe_suffix(name: &str) -> &str {
    match name.len().checked_sub(4) {
        Some(i) if name.is_char_boundary(i) && name[i..].eq_ignore_ascii_case(".exe") => &name[..i],
        _ => name,
    }
}

fn exe_names_equal(a: &str, b: &str) -> bool {
    let a = strip_exe_suffix(a);
    let b = strip_exe_suffix(b);
    if cfg!(windows) {
        a.eq_ignore_ascii_case(b)
    } else {
        a == b
    }
}

fn is_reapable_daemon_name(name: &str) -> bool {
    let own = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));
    own.as_deref().is_some_and(|own| exe_names_equal(own, name))
        || DAEMON_EXE_STEMS
            .iter()
            .any(|stem| exe_names_equal(stem, name))
}

/// Whether the recorded daemon process is gone — the cheap, certain signal
/// that `daemon.port` and `control.port` are stale. One process-liveness
/// query, no TCP: a dead recorded daemon means a connect to the endpoint
/// would only pay the OS's refusal delay (seconds on some machines) for
/// information the pidfile already has.
///
/// The GUI's GuiOpen probe relies on the same signal: the probe connects to
/// the daemon's control listener, so a dead recorded daemon guarantees no GUI
/// is registered there — running the probe would only wait out the refusal
/// delay on the stale `control.port` that the server's startup clears. The
/// probe skips itself instead.
pub fn recorded_daemon_is_dead() -> bool {
    recorded_daemon_is_dead_with(pidfile::read(), daemon_process_alive)
}

/// The rule alone, so it can be tested without a pidfile on disk — pinning a
/// config directory would mean an env var, and that is process-global state
/// every other test running beside this one would inherit.
///
/// Note what a missing pidfile answers: **not dead**, because nothing here
/// knows otherwise. Callers must not read that as "alive" — a refused connect
/// is still the authority for exactly that.
fn recorded_daemon_is_dead_with(recorded: Option<u32>, alive: impl Fn(u32) -> bool) -> bool {
    let Some(pid) = recorded else {
        return false;
    };
    pid > 4 && pid != std::process::id() && !alive(pid)
}

#[cfg(windows)]
fn daemon_process_alive(pid: u32) -> bool {
    !crate::daemon::winproc::wait_for_exit(pid, Duration::ZERO)
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn daemon_process_alive(pid: u32) -> bool {
    process_alive(pid as libc::pid_t)
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
fn daemon_process_alive(_pid: u32) -> bool {
    // No cheap liveness query on this platform: assume alive, which keeps
    // the TCP probe as the authority.
    true
}

fn query_daemon_version(stream: &mut transport::Stream) -> VersionProbe {
    use std::io::Write as _;

    let started = Instant::now();
    let _ = stream.set_read_timeout(Some(HANDSHAKE_TIMEOUT));
    if let Err(e) = ClientMsg::Version
        .encode(stream)
        .and_then(|()| stream.flush())
    {
        log::warn!(
            "daemon version request failed after {:?}: {e}",
            started.elapsed()
        );
        return VersionProbe::Unresponsive;
    }
    match DaemonMsg::read(stream) {
        Ok(DaemonMsg::Version(v)) => VersionProbe::Speaks(v),
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
            ) =>
        {
            log::warn!(
                "daemon version reply timed out after {:?}: {e}",
                started.elapsed()
            );
            VersionProbe::Unresponsive
        }
        _ => VersionProbe::Legacy,
    }
}

/// Connect to the local pane endpoint once and record the version it reports.
///
/// The embedded server's startup wait polls this until the loopback endpoint
/// answers, and the record is what the pane-side feature gates
/// ([`local_daemon_supports`]) read. Returns whether a version was recorded.
pub fn probe_local_daemon_version() -> bool {
    let Ok(mut stream) = transport::connect() else {
        return false;
    };
    match query_daemon_version(&mut stream) {
        VersionProbe::Speaks(version) => {
            note_local_daemon(Some(version));
            true
        }
        _ => false,
    }
}

/// Poll the local pane endpoint until it answers, within a short budget.
///
/// The server runs on a startup thread of its own, so a client that races the
/// bind — a pane spawning while the process is still coming up — lands here.
/// Returns whether the endpoint answered in time.
pub fn wait_for_local_daemon() -> bool {
    let deadline = Instant::now() + STARTUP_TIMEOUT;
    loop {
        if probe_local_daemon_version() {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(POLL_INTERVAL);
    }
}

pub fn stop() {
    use std::io::Write as _;

    // Read the pid before asking the daemon to die: the endpoint disappearing
    // is not the same event as the process releasing its image — the gap
    // between them is exactly where an installer starts replacing files that
    // are still locked — and an old build's shutdown still deletes the pidfile
    // before the process is gone, so this is the last moment the pid is
    // guaranteed readable. When the pidfile is already gone (#667), the pid
    // recorded in the singleton lock file is the remaining name for a
    // survivor that is still holding the seat.
    let recorded = pidfile::read()
        .or_else(crate::daemon::singleton::holder_pid)
        .filter(|&pid| pid > 4 && pid != std::process::id());

    let mut asked = false;
    if let Ok(mut stream) = transport::connect()
        && ClientMsg::Shutdown.encode(&mut stream).is_ok()
    {
        let _ = stream.flush();
        asked = true;
        let deadline = Instant::now() + SHUTDOWN_TIMEOUT;
        while Instant::now() < deadline && transport::connect().is_ok() {
            std::thread::sleep(POLL_INTERVAL);
        }
    }

    // Only a shutdown that was actually delivered earns this wait: it is the
    // time a daemon that stopped listening gets to finish releasing its
    // image. A daemon nobody could even connect to was never asked to die —
    // waiting on it is five seconds spent watching a survivor not move
    // (#667); the reap below has its own graceful SIGTERM window.
    if asked
        && let Some(pid) = recorded
        && !wait_for_recorded_exit(pid, PROCESS_EXIT_TIMEOUT)
    {
        log::warn!("daemon pid {pid} released its endpoint but has not exited yet");
    }

    // With the pid read at the top, not from the pidfile: a shutdown that got
    // as far as its cleanup deleted nothing we rely on here, but a build that
    // still removes the pidfile mid-shutdown — or one whose exit stalled after
    // the cleanup — would otherwise leave the reap with no pid to act on, and
    // the survivor holding the singleton lock against every later launch
    // (#653).
    reap_recorded_daemon(recorded);

    if transport::endpoint_exists() {
        transport::remove_stale_endpoint();
    }
}

/// Whether the recorded daemon process actually exited within `timeout`. The
/// endpoint file only says the daemon stopped listening; this is what says its
/// executable image is no longer mapped.
#[cfg(windows)]
fn wait_for_recorded_exit(pid: u32, timeout: Duration) -> bool {
    crate::daemon::winproc::wait_for_exit(pid, timeout)
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn wait_for_recorded_exit(pid: u32, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    while process_alive(pid as libc::pid_t) {
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(POLL_INTERVAL);
    }
    true
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
fn wait_for_recorded_exit(_pid: u32, _timeout: Duration) -> bool {
    true
}

/// `recorded` is a pid the caller captured before asking the daemon to die;
/// the pidfile is the first fallback, because a shutdown that stalled after
/// its cleanup may have already deleted it — and the pid in the singleton
/// lock file is the last one, for the #667 state where the pidfile is gone
/// entirely but a survivor still holds the seat.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn reap_recorded_daemon(recorded: Option<u32>) {
    let Some(pid) = recorded
        .or_else(pidfile::read)
        .or_else(crate::daemon::singleton::holder_pid)
    else {
        return;
    };
    if pid <= 1 || pid == std::process::id() {
        clear_daemon_records();
        return;
    }
    if !process_alive(pid as libc::pid_t) {
        clear_daemon_records();
        return;
    }
    match process_identity(pid as libc::pid_t) {
        ProcessIdentity::OurDaemon => {
            log::warn!("reaping unreachable daemon (pid {pid}); its sessions will be hung up");
            if !reap_process(pid as libc::pid_t) {
                // The pid is the only handle left on the survivor; keep the
                // file so the next attempt still has someone to reap.
                return;
            }
        }
        // The recorded pid now belongs to some unrelated program: the record
        // is stale, not the process.
        ProcessIdentity::Foreign => {}
        ProcessIdentity::Unknown => {
            // Alive but unnameable. Deleting the record here is what used to
            // strand the machine (#667): the pid is the only handle on
            // whatever this is, so it must outlive this attempt.
            log::warn!(
                "recorded daemon pid {pid} is alive but its executable cannot be identified; \
                 keeping its record and leaving it alone"
            );
            return;
        }
    }
    clear_daemon_records();
}

/// Clears both records of a daemon the reap has confirmed dealt with — the
/// pidfile, and the pid in the lock file (which is only touched if the seat
/// is actually free; see `clear_record_if_free`).
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn clear_daemon_records() {
    pidfile::remove();
    crate::daemon::singleton::clear_record_if_free();
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
enum ProcessIdentity {
    /// Named like a daemon of ours: safe to reap.
    OurDaemon,
    /// Named like something else: the recorded pid has been reused.
    Foreign,
    /// Alive, but neither its executable path nor its comm name is readable.
    Unknown,
}

/// What the process behind `pid` is, judged by name — by executable path
/// first, and by the kernel's comm name when the path is unreadable.
///
/// The path is unreadable in exactly the case the reap exists for: on macOS
/// `proc_pidpath` fails outright for a live process whose binary has been
/// deleted, which is every daemon still running through an update that
/// replaced the installation. The comm name is recorded at `exec` time and
/// survives the deletion on both platforms.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn process_identity(pid: libc::pid_t) -> ProcessIdentity {
    let named = process_path(pid)
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .or_else(|| process_comm(pid));
    match named {
        Some(name) if is_reapable_daemon_name(&name) => ProcessIdentity::OurDaemon,
        Some(_) => ProcessIdentity::Foreign,
        None => ProcessIdentity::Unknown,
    }
}

#[cfg(target_os = "macos")]
fn process_comm(pid: libc::pid_t) -> Option<String> {
    if pid <= 0 {
        return None;
    }
    // 2 * MAXCOMLEN, the buffer libproc's own callers use; proc_name refuses
    // anything smaller.
    let mut buf = [0u8; 64];
    let len =
        unsafe { libc::proc_name(pid, buf.as_mut_ptr() as *mut libc::c_void, buf.len() as u32) };
    if len <= 0 {
        return None;
    }
    Some(String::from_utf8_lossy(&buf[..len as usize]).into_owned())
}

#[cfg(target_os = "linux")]
fn process_comm(pid: libc::pid_t) -> Option<String> {
    if pid <= 0 {
        return None;
    }
    let comm = std::fs::read_to_string(format!("/proc/{pid}/comm")).ok()?;
    let comm = comm.trim();
    (!comm.is_empty()).then(|| comm.to_string())
}

/// Whether the process is gone by the end.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn reap_process(pid: libc::pid_t) -> bool {
    if signal_and_await_exit(pid, libc::SIGTERM, REAP_TERM_TIMEOUT) {
        return true;
    }
    if signal_and_await_exit(pid, libc::SIGKILL, REAP_KILL_TIMEOUT) {
        return true;
    }
    log::error!("daemon pid {pid} survived SIGKILL; leaving it behind");
    false
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn signal_and_await_exit(pid: libc::pid_t, sig: libc::c_int, timeout: Duration) -> bool {
    unsafe { libc::kill(pid, sig) };
    wait_for_recorded_exit(pid as u32, timeout)
}

/// Whether `pid` is a process that still exists — where a zombie does not
/// count. A zombie answers `kill(pid, 0)` like the living, but it holds no
/// lock, no endpoint and no image, and no signal can end it: counting it
/// alive made the reap SIGTERM-then-SIGKILL a corpse for the full eight
/// seconds of both timeouts before giving up on it. Older GUI builds did
/// not wait on their daemon children, so those can remain zombies.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn process_alive(pid: libc::pid_t) -> bool {
    let exists = unsafe { libc::kill(pid, 0) == 0 };
    exists && !is_zombie(pid)
}

#[cfg(target_os = "macos")]
fn is_zombie(pid: libc::pid_t) -> bool {
    let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<libc::proc_bsdinfo>() as libc::c_int;
    let got = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTBSDINFO,
            0,
            &mut info as *mut _ as *mut libc::c_void,
            size,
        )
    };
    if got == size {
        return info.pbi_status == libc::SZOMB;
    }
    // Measured, not assumed: for a zombie this call fails outright while
    // `kill(pid, 0)` still succeeds — unlike a live process with a deleted
    // executable, whose state (though not its path) stays readable. A pid we
    // may signal but cannot introspect is a corpse.
    true
}

#[cfg(target_os = "linux")]
fn is_zombie(pid: libc::pid_t) -> bool {
    let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else {
        // Readable state is the same boundary as on macOS: signalable but
        // not introspectable is a corpse, not a daemon.
        return true;
    };
    // The state field follows the comm's closing paren — the comm itself may
    // contain spaces and parens.
    stat.rsplit_once(')')
        .is_some_and(|(_, rest)| rest.trim_start().starts_with('Z'))
}

#[cfg(windows)]
fn reap_recorded_daemon(recorded: Option<u32>) {
    use crate::daemon::winproc;

    let Some(pid) = recorded.or_else(pidfile::read) else {
        return;
    };
    if pid <= 4 || pid == std::process::id() {
        pidfile::remove();
        return;
    }
    let procs = winproc::snapshot();
    let matches = procs
        .iter()
        .find(|p| p.pid == pid)
        .is_some_and(|entry| is_reapable_daemon_name(&entry.name));
    if matches {
        log::warn!("reaping unreachable daemon (pid {pid}); its sessions will be hung up");
        // One deadline across the whole tree: this runs synchronously before
        // the first window exists, and a crash that left many hosts behind
        // must not multiply the wait by their count.
        let mut targets = winproc::descendants(&procs, pid);
        targets.push(pid);
        winproc::terminate_and_wait_all(&targets, Instant::now() + REAP_WAIT_TIMEOUT);
    }
    pidfile::remove();
}

#[cfg(windows)]
const REAP_WAIT_TIMEOUT: Duration = Duration::from_secs(2);

/// Stops the daemon and then makes the installation directory actually
/// replaceable, which is more than `stop` alone can promise: a daemon that
/// died without cleaning up leaves its ConPTY hosts (OpenConsole.exe) running,
/// orphaned, each holding the installed image open — invisible to the pidfile
/// and fatal to any installer's `DeleteFile`.
///
/// Terminates every process whose executable lives under `install_dir`
/// (except the caller), then waits until the replaceable images there can be
/// opened for writing. An error names what is still locked, so the update log
/// finally says *why* an upgrade could not replace its files.
#[cfg(windows)]
pub fn stop_for_update(install_dir: &Path) -> Result<(), String> {
    use crate::daemon::winproc;

    stop();

    let deadline = Instant::now() + UPDATE_CLEAR_TIMEOUT;
    let holdouts = winproc::processes_running_from(install_dir);
    for &pid in &holdouts {
        log::warn!(
            "terminating pid {pid} still running from {}",
            install_dir.display()
        );
    }
    winproc::terminate_and_wait_all(&holdouts, deadline);

    wait_until_images_unlocked(install_dir, deadline)
}

#[cfg(windows)]
const UPDATE_CLEAR_TIMEOUT: Duration = Duration::from_secs(10);

/// Waits until every .exe and .dll directly in `dir` can be opened for
/// writing — the same access an installer needs to replace it. Only the top
/// level: that is where the locked images (7shell.exe, OpenConsole.exe,
/// conpty.dll) live, and a recursive sweep would stall on unrelated content.
#[cfg(windows)]
fn wait_until_images_unlocked(dir: &Path, deadline: Instant) -> Result<(), String> {
    // Never probe our own image: the legitimate callers run from a staged
    // copy outside `dir`, but if someone invokes the *installed* binary with
    // this flag, its own image can never open for writing and the wait would
    // only ever time out.
    let own = std::env::current_exe().and_then(std::fs::canonicalize).ok();
    let images: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|error| format!("reading {}: {error}", dir.display()))?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| {
                    ext.eq_ignore_ascii_case("exe") || ext.eq_ignore_ascii_case("dll")
                })
        })
        .filter(|path| {
            // Excluding takes a positive identification: a candidate that
            // cannot be canonicalized (delete-pending, held by a scanner) is
            // a lock to wait out, not ours to skip.
            !own.as_deref()
                .is_some_and(|own| std::fs::canonicalize(path).is_ok_and(|path| path == own))
        })
        .collect();

    let mut locked: Vec<&PathBuf> = images.iter().collect();
    loop {
        locked.retain(|path| std::fs::OpenOptions::new().write(true).open(path).is_err());
        if locked.is_empty() {
            return Ok(());
        }
        if Instant::now() >= deadline {
            let names: Vec<String> = locked
                .iter()
                .filter_map(|path| path.file_name())
                .map(|name| name.to_string_lossy().into_owned())
                .collect();
            return Err(format!(
                "these files in {} are still in use by another process: {}",
                dir.display(),
                names.join(", ")
            ));
        }
        std::thread::sleep(POLL_INTERVAL);
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
fn reap_recorded_daemon(_recorded: Option<u32>) {}

#[cfg(target_os = "macos")]
fn process_path(pid: libc::pid_t) -> Option<PathBuf> {
    if pid <= 0 {
        return None;
    }
    let mut buf = [0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    let len =
        unsafe { libc::proc_pidpath(pid, buf.as_mut_ptr() as *mut libc::c_void, buf.len() as u32) };
    if len <= 0 {
        return None;
    }
    Some(PathBuf::from(
        String::from_utf8_lossy(&buf[..len as usize]).into_owned(),
    ))
}

#[cfg(target_os = "linux")]
fn process_path(pid: libc::pid_t) -> Option<PathBuf> {
    if pid <= 0 {
        return None;
    }
    let path = std::fs::read_link(format!("/proc/{pid}/exe")).ok()?;
    Some(PathBuf::from(strip_deleted_marker(
        path.to_string_lossy().into_owned(),
    )))
}

/// A deleted executable's `/proc/<pid>/exe` reads as "/path/name (deleted)".
/// The marker is the kernel's, not part of the name — left in place it made a
/// replaced daemon read as foreign, which dropped its record without reaping
/// it (#667).
#[cfg(any(target_os = "linux", test))]
fn strip_deleted_marker(path: String) -> String {
    match path.strip_suffix(" (deleted)") {
        Some(stripped) => stripped.to_string(),
        None => path,
    }
}

#[cfg(test)]
mod exe_name_tests {
    use super::*;

    #[test]
    fn every_legitimate_daemon_name_is_reapable_with_and_without_exe() {
        for name in [
            "7shell",
            "7shell-server",
            "tty7-app",
            "tty7-server",
            "tty7",
            "7shell.exe",
            "7shell-server.exe",
            "tty7-app.exe",
            "tty7-server.exe",
            "tty7.exe",
        ] {
            assert!(is_reapable_daemon_name(name), "{name} is a daemon of ours");
        }
    }

    #[test]
    fn the_current_executable_name_remains_reapable() {
        let own = std::env::current_exe()
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        assert!(
            is_reapable_daemon_name(&own),
            "{own} launched this process and must stay in the set"
        );
    }

    #[test]
    fn foreign_process_names_are_never_reapable() {
        for name in [
            "explorer.exe",
            "sleep",
            "tty7d",
            "not7shell",
            "7shell2",
            "7shell.",
            "",
        ] {
            assert!(
                !is_reapable_daemon_name(name),
                "{name:?} must be protected from the reap"
            );
        }
    }

    #[cfg(windows)]
    #[test]
    fn windows_matches_daemon_names_case_insensitively() {
        assert!(is_reapable_daemon_name("TTY7-APP.EXE"));
        assert!(is_reapable_daemon_name("Tty7-Server"));
        assert!(is_reapable_daemon_name("TTY7"));
    }

    /// The kernel's " (deleted)" marker on a replaced executable is not part
    /// of its name; treating it as one made an updated-under daemon read as
    /// foreign, which dropped its record without reaping it (#667).
    #[test]
    fn the_deleted_marker_is_not_part_of_a_process_name() {
        assert_eq!(
            strip_deleted_marker("/opt/tty7/tty7-server (deleted)".into()),
            "/opt/tty7/tty7-server"
        );
        assert_eq!(
            strip_deleted_marker("/opt/tty7/tty7-server".into()),
            "/opt/tty7/tty7-server"
        );
        // Only the trailing marker is the kernel's.
        assert_eq!(
            strip_deleted_marker("/tmp/x (deleted)/tty7-server".into()),
            "/tmp/x (deleted)/tty7-server"
        );
    }

    /// A zombie answers `kill(pid, 0)` like the living but holds nothing and
    /// cannot be signalled dead; counting it alive made the reap spend both
    /// kill timeouts on a corpse. The GUI never waits on the daemons it
    /// spawns, so this is the ordinary afterlife of a crashed daemon.
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn a_zombie_is_not_an_alive_process() {
        let mut child = std::process::Command::new("true")
            .spawn()
            .expect("spawn true");
        let pid = child.id() as libc::pid_t;
        // It has exited; nobody has waited: a zombie, once the exit lands.
        let deadline = Instant::now() + Duration::from_secs(5);
        while !is_zombie(pid) {
            assert!(
                Instant::now() < deadline,
                "the unwaited child must read as a zombie"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(
            unsafe { libc::kill(pid, 0) == 0 },
            "a zombie still answers signal 0 — that is the trap"
        );
        assert!(
            !process_alive(pid),
            "a corpse is not a process the reap can act on"
        );
        let _ = child.wait();
    }

    /// The comm fallback is what identifies a daemon whose executable path is
    /// unreadable — on macOS `proc_pidpath` fails outright once the binary is
    /// deleted. This process is alive and its own comm must resolve.
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn a_live_process_resolves_its_own_comm_name() {
        let comm = process_comm(std::process::id() as libc::pid_t)
            .expect("this process is alive; its comm name must be readable");
        assert!(!comm.is_empty());
    }

    #[test]
    fn strip_exe_suffix_only_strips_a_trailing_exe() {
        assert_eq!(strip_exe_suffix("7shell.exe"), "7shell");
        assert_eq!(strip_exe_suffix("7shell.EXE"), "7shell");
        assert_eq!(strip_exe_suffix("7shell"), "7shell");
        assert_eq!(strip_exe_suffix(".exe"), "");
        assert_eq!(strip_exe_suffix("exe"), "exe");
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::io::ErrorKind;
    use std::os::unix::net::UnixStream;

    #[test]
    fn a_missing_pidfile_is_not_a_dead_daemon() {
        let dead = |_| false;
        let alive = |_| true;

        // The case the caller has to keep handling itself: no pidfile is no
        // evidence. The daemon may have died between `transport::bind` (which
        // writes daemon.port) and `pidfile::write_current`, or never managed
        // the write at all — a refused connect is then the only signal that
        // the endpoint file is stale, and skipping the cleanup on it leaves
        // the spawn poll paying the refusal delay this whole path exists to
        // avoid.
        assert!(!recorded_daemon_is_dead_with(None, dead));

        // A recorded pid the OS has handed to something else is likewise not
        // evidence of death — it is alive, just not ours. `reap_recorded_daemon`
        // is what checks the executable before killing anything.
        assert!(!recorded_daemon_is_dead_with(Some(4242), alive));

        // Our own pid: an in-process daemon, so certainly not dead.
        assert!(!recorded_daemon_is_dead_with(
            Some(std::process::id()),
            dead
        ));

        // Reserved low pids are never a daemon of ours; refuse to call them
        // dead so nothing downstream reaps them.
        for reserved in [0, 1, 4] {
            assert!(
                !recorded_daemon_is_dead_with(Some(reserved), dead),
                "pid {reserved} must never be treated as our dead daemon"
            );
        }

        // The one case that is evidence: a plausible pid that is gone.
        assert!(recorded_daemon_is_dead_with(Some(4242), dead));
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn reap_guard_rejects_a_live_process_of_another_executable() {
        // By path: a PATH with GNU coreutils first resolves `sleep` to `gsleep`.
        let mut child = std::process::Command::new("/bin/sleep")
            .arg("30")
            .spawn()
            .expect("spawn sleep");
        let pid = child.id() as libc::pid_t;

        assert!(process_alive(pid), "the sleep child is alive and ours");
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let basename = process_path(pid).and_then(|p| p.file_name().map(|n| n.to_os_string()));
            if basename == Some("sleep".into()) {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "process_path resolves an arbitrary pid, not just our parent \
                 (still {basename:?} after 5s)"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(
            matches!(process_identity(pid), ProcessIdentity::Foreign),
            "sleep must read as a foreign process — OurDaemon would mean the reap \
             could kill it, Unknown would mean its record is never cleared"
        );

        let _ = child.kill();
        let _ = child.wait();
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn signal_and_await_exit_observes_the_death_it_caused() {
        // By path: a PATH with GNU coreutils first resolves `sleep` to `gsleep`.
        let mut child = std::process::Command::new("/bin/sleep")
            .arg("30")
            .spawn()
            .expect("spawn sleep");
        let pid = child.id() as libc::pid_t;
        let reaper = std::thread::spawn(move || {
            let _ = child.wait();
        });

        assert!(
            signal_and_await_exit(pid, libc::SIGTERM, std::time::Duration::from_secs(5)),
            "the child must be seen exiting within the grace window"
        );
        assert!(!process_alive(pid), "and be gone afterwards");
        reaper.join().unwrap();
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn process_alive_is_false_once_the_process_is_gone() {
        // By path: a PATH with GNU coreutils first resolves `sleep` to `gsleep`.
        let mut child = std::process::Command::new("/bin/sleep")
            .arg("30")
            .spawn()
            .expect("spawn sleep");
        let pid = child.id() as libc::pid_t;
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(!process_alive(pid));
    }

    #[test]
    fn version_handshake_reads_a_matching_reply() {
        use crate::daemon::protocol::{ClientMsg, DaemonMsg, DaemonVersion, PROTOCOL_VERSION};

        let (mut client, mut daemon) = UnixStream::pair().unwrap();
        let server = std::thread::spawn(move || {
            let msg = ClientMsg::read(&mut daemon).unwrap();
            assert_eq!(msg, ClientMsg::Version);
            DaemonMsg::Version(DaemonVersion {
                protocol: PROTOCOL_VERSION,
                build: "test".into(),
                features: Vec::new(),
                instance: "inst-test".into(),
            })
            .encode(&mut daemon)
            .unwrap();
        });

        match query_daemon_version(&mut client) {
            VersionProbe::Speaks(got) => {
                assert_eq!(got.protocol, PROTOCOL_VERSION);
                assert_eq!(got.build, "test");
            }
            other => panic!("a live daemon must answer, got {other:?}"),
        }
        server.join().unwrap();
    }

    #[test]
    fn version_handshake_treats_a_hangup_as_legacy() {
        use crate::daemon::protocol::ClientMsg;

        let (mut client, mut daemon) = UnixStream::pair().unwrap();
        let server = std::thread::spawn(move || {
            let _ = ClientMsg::read(&mut daemon);
            drop(daemon);
        });

        assert_eq!(query_daemon_version(&mut client), VersionProbe::Legacy);
        server.join().unwrap();
    }

    #[test]
    fn version_handshake_treats_silence_as_unresponsive() {
        let (mut client, daemon) = UnixStream::pair().unwrap();
        let start = Instant::now();
        assert_eq!(
            query_daemon_version(&mut client),
            VersionProbe::Unresponsive
        );
        assert!(start.elapsed() >= HANDSHAKE_TIMEOUT);
        drop(daemon);
    }

    #[test]
    fn connect_to_stale_socket_path_fails() {
        let dir = std::env::temp_dir().join(format!("7shell-spawn-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("daemon.sock");
        let err = UnixStream::connect(&path).unwrap_err();
        assert!(matches!(
            err.kind(),
            ErrorKind::NotFound | ErrorKind::ConnectionRefused
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
