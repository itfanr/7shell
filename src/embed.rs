//! The terminal server, hosted inside the GUI process.
//!
//! Panes are ConPTY/pty sessions owned by a server loop that used to be a
//! separate process (`7shell --daemon`). It now runs on a background thread of
//! this process: the loop is unchanged — same endpoints, same protocol, same
//! singleton seat — only the process around it is gone. Clients in
//! `src/terminal` connect over the same loopback transport as before and
//! cannot tell the difference.

/// Start the server loop on a background thread and wait for its endpoint.
///
/// `claim` is the singleton seat the caller took on the main thread — taking
/// it there, before any window exists, is what makes a racing second launch
/// stand down and hand its request to this process. `Claim::Taken` reaching
/// this function is a caller bug: the seat holder exits, it does not start.
pub fn start(claim: crate::daemon::singleton::Claim) -> anyhow::Result<()> {
    let seat = match claim {
        crate::daemon::singleton::Claim::Held(seat) => Some(seat),
        crate::daemon::singleton::Claim::Taken => {
            anyhow::bail!("another instance holds the server seat");
        }
        crate::daemon::singleton::Claim::Unavailable(why) => {
            log::warn!("starting without the single-server lock: {why}");
            None
        }
    };
    std::thread::Builder::new()
        .name("7shell-embedded-server".into())
        .spawn(move || {
            if let Err(e) = crate::daemon::server::run_embedded(seat) {
                log::error!("the embedded server stopped: {e:#}");
            }
        })
        .map_err(|e| anyhow::anyhow!("could not start the server thread: {e}"))?;
    // Wait for the handshake rather than opening windows straight away: the
    // first probe is what records the server's version, and until that record
    // lands every pane-side feature gate (`local_daemon_supports`) reads
    // false. The wait is usually a few milliseconds.
    crate::daemon::spawn::wait_for_local_daemon();
    Ok(())
}
