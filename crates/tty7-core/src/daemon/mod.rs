pub mod control;
pub mod duplex;
pub mod history;
pub mod pane;
pub mod pidfile;
pub mod procinfo;
pub mod procstat;
pub mod protocol;
pub(crate) mod remote;
/// Disclaiming the launcher's privacy attribution at startup (#909).
#[cfg(target_os = "macos")]
pub mod responsibility;
pub mod scrollback;
pub mod server;
pub mod singleton;
pub mod spawn;
pub mod ssh;
pub mod transport;

pub(crate) mod shell_integration;

#[cfg(windows)]
pub(crate) mod winproc;

/// The Windows environment refresh new panes get (#333). Only the registry
/// reader and the spawn wiring are Windows-only; the merge itself is a pure
/// function, so `cfg(test)` keeps the module compiling everywhere and its
/// semantics tested on every platform's CI runner rather than only on Windows.
#[cfg(any(windows, test))]
pub(crate) mod windows_env;
