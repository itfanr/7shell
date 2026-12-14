use std::sync::{Arc, Mutex};

use gpui::{App, Global};
use tty7_core::daemon::control::ControlClient;
use tty7_core::host::HostId;

use crate::core::session::WorkspaceStore;

/// How often the pump wakes: to reconnect, and to drain the daemon's pushes.
pub(crate) const PUMP_TICK: std::time::Duration = std::time::Duration::from_millis(250);

pub const RECONNECT_FIRST: std::time::Duration = std::time::Duration::from_secs(1);
pub const RECONNECT_CAP: std::time::Duration = std::time::Duration::from_secs(30);

/// The reconnect schedule for the control link, shared with the daemon the
/// same way the rest of the pump's timing is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Backoff {
    attempt: u32,
}

impl Backoff {
    pub fn attempt(&self) -> u32 {
        self.attempt
    }

    pub fn delay(&self) -> std::time::Duration {
        let secs = 1u64.checked_shl(self.attempt).unwrap_or(u64::MAX);
        RECONNECT_FIRST
            .saturating_mul(u32::try_from(secs).unwrap_or(u32::MAX))
            .min(RECONNECT_CAP)
    }

    pub fn advance(&mut self) -> std::time::Duration {
        let delay = self.delay();
        self.attempt = self.attempt.saturating_add(1);
        delay
    }

    pub fn reset(&mut self) {
        self.attempt = 0;
    }
}

/// This machine's daemon pushes, queued by the observer below and drained by
/// the pump: a layout delta, a resync order, a CLI asking for a window.
static EVENTS: Mutex<Vec<(HostId, tty7_core::daemon::control::ControlEvent)>> =
    Mutex::new(Vec::new());

fn drain_events(cx: &mut App) {
    let Ok(mut queue) = EVENTS.lock() else {
        return;
    };
    for (_, event) in std::mem::take(&mut *queue) {
        use tty7_core::daemon::control::ControlEvent;
        match event {
            ControlEvent::Layout { workspace, delta } => {
                crate::ui::tree_sync::on_layout_delta(cx, HostId::LOCAL, &workspace, *delta);
            }
            ControlEvent::LayoutResync => {
                log::info!("the daemon dropped layout deltas for this client; re-pulling");
                crate::ui::machine_mirror::MachineMirrors::refresh(cx, HostId::LOCAL);
                for (workspace, _) in crate::ui::windows::WindowRegistry::open_windows(cx) {
                    if WorkspaceStore::host_of(cx, workspace) != HostId::LOCAL {
                        continue;
                    }
                    crate::ui::tree_sync::resync_window_from_tree(cx, workspace);
                }
            }
            ControlEvent::GuiOpen { workspace, .. } if workspace.is_some() => {
                let workspace = workspace.expect("guarded above");
                crate::ui::windows::open_named_workspace_from_cli(cx, workspace);
            }
            ControlEvent::GuiOpen { path, .. } => {
                crate::ui::windows::open_from_cli(cx, path.map(std::path::PathBuf::from));
            }
            other => log::debug!("unhandled control event from the local daemon: {other:?}"),
        }
    }
}

#[derive(Default)]
pub struct LocalLink {
    client: Option<Arc<ControlClient>>,
    /// The daemon process the current link is talking to, by its hello
    /// instance — empty until the first connect records one. Survives
    /// `invalidate` on purpose: forgetting it there would make every
    /// reconnect a first sighting, and a daemon that came back as a
    /// *different* process would never be noticed (#553).
    instance: String,
    backoff: Backoff,
    next_attempt: Option<std::time::Instant>,
    attempting: bool,
    pumping: bool,
}

impl Global for LocalLink {}

impl LocalLink {
    pub fn install(cx: &mut App) {
        crate::daemon::control::set_event_observer(Arc::new(|host, event| {
            if let Ok(mut queue) = EVENTS.lock() {
                queue.push((host, event));
            }
        }));
        let link = cx.default_global::<LocalLink>();
        if link.pumping {
            return;
        }
        link.pumping = true;
        cx.spawn(async move |cx| {
            loop {
                cx.update(|cx| {
                    Self::tick(cx);
                    drain_events(cx);
                });
                cx.background_executor().timer(PUMP_TICK).await;
            }
        })
        .detach();
    }

    pub fn client(cx: &mut App) -> Option<Arc<ControlClient>> {
        let link = cx.default_global::<LocalLink>();
        link.client.as_ref().filter(|c| c.is_connected()).cloned()
    }

    /// Whether the local daemon advertised `feature` on its control hello.
    /// `false` while the link is down, for the same reason.
    pub fn supports(cx: &App, feature: &str) -> bool {
        cx.try_global::<LocalLink>()
            .and_then(|link| link.client.as_ref())
            .is_some_and(|c| c.is_connected() && c.hello().has_feature(feature))
    }

    fn tick(cx: &mut App) {
        let now = std::time::Instant::now();
        let link = cx.default_global::<LocalLink>();
        if link.attempting {
            return;
        }
        if let Some(client) = &link.client {
            if client.is_connected() {
                return;
            }
            log::info!("lost the control link to the local daemon; reconnecting");
            link.client = None;
        }
        match due(
            link.next_attempt,
            link.backoff.attempt(),
            link.backoff.delay(),
            now,
        ) {
            Due::Now => {}
            Due::Wait => return,
            Due::ScheduleAt(at) => {
                link.next_attempt = Some(at);
                return;
            }
        }
        link.next_attempt = None;
        link.attempting = true;
        let _ = link.backoff.advance();

        cx.spawn(async move |cx| {
            let connected = cx
                .background_executor()
                .spawn(async move { connect_blocking() })
                .await;
            cx.update(|cx| {
                let link = cx.default_global::<LocalLink>();
                link.attempting = false;
                match connected {
                    Ok(client) => {
                        log::info!("control link to the local daemon is up");
                        // A daemon that died and came back is a *new process*
                        // whose registry knows nothing about the panes this
                        // window is showing — and from the client's side a
                        // killed daemon is indistinguishable from one whose
                        // shells all exited at once (its DeathReporter says
                        // nothing while it shuts down, and a kill says nothing
                        // ever), so the panes on screen are probably lying
                        // about being alive. The instance id in the hello is
                        // the only way to tell "same daemon, link hiccuped"
                        // from "new daemon": compare before syncing, or
                        // `on_link_up` would push the window of dead panes up
                        // as the new daemon's truth (#553).
                        let restarted = {
                            let link = cx.default_global::<LocalLink>();
                            crate::ui::tree_sync::note_instance(
                                &mut link.instance,
                                &client.hello().instance,
                            )
                        };
                        let link = cx.default_global::<LocalLink>();
                        link.client = Some(client);
                        link.backoff.reset();
                        link.next_attempt = None;
                        crate::ui::machine_mirror::MachineMirrors::refresh(
                            cx,
                            tty7_core::host::HostId::LOCAL,
                        );
                        if restarted {
                            // The link installed just above is this new
                            // daemon's own and answers right now, so the pull
                            // goes out on it. Dropping it first — which is what
                            // a caller that killed the daemon itself has to do —
                            // would leave every window waiting out another
                            // connect, and a pull that runs out its fifteen
                            // seconds waiting owes a `Replace` a window with
                            // tabs on screen never claims back.
                            crate::ui::tree_sync::resync_local_windows_from_tree(cx);
                        } else {
                            crate::ui::tree_sync::on_link_up(cx, tty7_core::host::HostId::LOCAL);
                        }
                    }
                    Err(e) => {
                        // The control listener comes up with the embedded
                        // server; a refusal here would be a bug in our own
                        // process, and anything else the pump retries.
                        log::debug!("local control link attempt failed: {e}");
                    }
                }
            });
        })
        .detach();
    }
}

/// What a tick should do about reconnecting.
#[derive(Debug, PartialEq, Eq)]
enum Due {
    /// Try now.
    Now,
    /// Something is already scheduled and is not due yet.
    Wait,
    /// Nothing was scheduled; put the next attempt here and come back.
    ScheduleAt(std::time::Instant),
}

/// The reconnect schedule, with the clock and the link's state passed in.
///
/// The very first attempt goes out immediately — at startup the daemon is
/// usually seconds from being up, and making the window wait a backoff for the
/// first try would be a visible stall — and only from the second does the
/// backoff get a say.
///
/// Nothing here reads a global or the wall clock, which is what lets it be
/// tested.
fn due(
    scheduled: Option<std::time::Instant>,
    attempts_so_far: u32,
    delay: std::time::Duration,
    now: std::time::Instant,
) -> Due {
    match scheduled {
        None if attempts_so_far == 0 => Due::Now,
        None => Due::ScheduleAt(now + delay),
        Some(at) if at > now => Due::Wait,
        Some(_) => Due::Now,
    }
}

fn connect_blocking() -> std::io::Result<Arc<ControlClient>> {
    use tty7_core::daemon::control::ControlHello;

    // The machine's real name, not "this computer": it is what a remote client
    // this window takes a workspace from is told ("opened on …"), and from over
    // there "this computer" names the wrong machine.
    let hello = ControlHello::gui(
        uuid::Uuid::new_v4().to_string(),
        crate::ui::remote_connect::client_hostname(),
    );
    let sink: tty7_core::daemon::control::EventSink = Box::new(local_event_sink);
    #[cfg(unix)]
    let client = {
        let stream = std::os::unix::net::UnixStream::connect(
            tty7_core::host::server::control_socket_path()?,
        )?;
        // Every other client socket goes through `tune` on its way up — 256 KiB
        // buffers on Unix, nodelay on Windows — because it is `connect_endpoint`
        // that calls it, and this is the one connect that does not go through
        // there. It is also the busiest: the control link carries every event
        // the window redraws from.
        tty7_core::daemon::transport::tune(&stream);
        ControlClient::over_unix(stream, &hello, sink)?
    };
    #[cfg(windows)]
    let client =
        ControlClient::over_tcp(tty7_core::host::server::connect_control()?, &hello, sink)?;
    Ok(Arc::new(client))
}

fn local_event_sink(event: tty7_core::daemon::control::ControlEvent) {
    tty7_core::daemon::control::observe_event(tty7_core::host::HostId::LOCAL, event);
}

#[cfg(test)]
mod schedule_tests {
    use super::*;
    use std::time::{Duration, Instant};

    const D: Duration = Duration::from_secs(2);

    #[test]
    fn the_very_first_attempt_goes_out_immediately() {
        // No backoff before anything has failed: at launch the daemon is
        // seconds from being up and a delay here is a visible stall.
        assert_eq!(due(None, 0, D, Instant::now()), Due::Now);
    }

    #[test]
    fn a_later_attempt_with_nothing_scheduled_gets_scheduled() {
        let now = Instant::now();
        assert_eq!(due(None, 1, D, now), Due::ScheduleAt(now + D));
        assert_eq!(
            due(None, 7, Duration::from_secs(30), now),
            Due::ScheduleAt(now + Duration::from_secs(30)),
            "the delay is the backoff's to decide, not this function's"
        );
    }

    #[test]
    fn a_scheduled_attempt_in_the_future_waits() {
        let now = Instant::now();
        assert_eq!(due(Some(now + D), 3, D, now), Due::Wait);
    }

    #[test]
    fn a_scheduled_attempt_that_has_come_due_fires() {
        let now = Instant::now();
        assert_eq!(due(Some(now - D), 3, D, now), Due::Now);
        assert_eq!(
            due(Some(now), 3, D, now),
            Due::Now,
            "exactly due counts as due, or a tick landing on the instant waits a whole round"
        );
    }

    /// Scheduling happens once. A tick that arrives while an attempt is
    /// pending must not push the deadline further out, or a busy window would
    /// starve the reconnect forever.
    #[test]
    fn ticking_repeatedly_does_not_move_a_pending_deadline() {
        let start = Instant::now();
        let at = start + D;
        for step in [0u64, 1, 100, 500] {
            let now = start + Duration::from_millis(step);
            assert_eq!(due(Some(at), 3, D, now), Due::Wait, "at +{step}ms");
        }
        assert_eq!(due(Some(at), 3, D, start + D), Due::Now);
    }
}
