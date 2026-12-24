//! In-band file transfers started by the programs inside a pane: ZMODEM
//! (`rz`/`sz`) and trzsz (`trz`/`tsz`).
//!
//! A transfer is the pane's own output. A program on the far end prints an
//! announce — ZMODEM's `**<CAN>B` hex header or trzsz's `ESC 7 ::TRZSZ:…`
//! line — and the terminal is expected to notice, keep those bytes off the
//! grid, answer in the same channel, and show progress. Nothing here is
//! ours to initiate: both protocols arm the moment their announce arrives
//! on the output stream, which is why the whole feature lives behind the
//! reader thread's [`TransferHub`].
//!
//! The bytes flow through one place. `DaemonMsg::Output` lands in the
//! reader's batch, [`TransferHub::divert`] looks at it before the emulator
//! sees a byte of it, and everything from the first sync byte onward goes
//! to a transfer session instead of the grid. Replies travel the other way
//! as plain bytes the view writes down the pane's link — the same route a
//! paste takes — so a local ConPTY pane and a native-SSH channel behave
//! alike.
//!
//! Progress and file picks cross the thread boundary through the hub as
//! well: the reader thread runs the state machine, the UI thread polls the
//! status snapshot, drains replies, and hands over chosen files. Nothing
//! in this module touches gpui.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Instant;

pub(crate) mod paths;
pub(crate) mod trzsz;
pub(crate) mod zmodem;

/// Which wire protocol a session speaks. The announce says so, and the two
/// never mix: each has its own frames, its own handshake, its own progress
/// shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Protocol {
    Zmodem,
    Trzsz,
}

impl Protocol {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Protocol::Zmodem => "ZMODEM",
            Protocol::Trzsz => "trzsz",
        }
    }
}

/// Who pushes bytes. `Upload` sends this machine's files to the pane's
/// host (remote `rz`/`trz`), `Download` writes the pane host's files here
/// (remote `sz`/`tsz`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Direction {
    Upload,
    Download,
}

impl Direction {
    pub(crate) fn arrow(self) -> &'static str {
        match self {
            Direction::Upload => "↑",
            Direction::Download => "↓",
        }
    }
}

/// Where a session stands. `WaitingFiles` is the upload's pause for the
/// user to pick what to send — the only state a human input can change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phase {
    /// Armed, the handshake still running.
    Starting,
    /// Upload waiting for the user to pick files (or drop them on the
    /// pane).
    WaitingFiles,
    /// Bytes moving.
    Running,
    /// Finished cleanly. `TransferStatus::saved` names what landed here.
    Done,
    /// The peer gave up, a frame was corrupt beyond repair, or a timeout
    /// ran out.
    Failed,
    /// Cancelled from this side — the user, or a pane teardown.
    Cancelled,
}

impl Phase {
    /// Over means over: no more bytes will move in either direction. A
    /// finished phase keeps the last status on the pane until the view
    /// dismisses the bar.
    pub(crate) fn finished(self) -> bool {
        matches!(self, Phase::Done | Phase::Failed | Phase::Cancelled)
    }
}

/// The snapshot the UI renders. Rebuilt by the engine as things move; the
/// hub hands out clones so the reader thread never shares interior state
/// with a paint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TransferStatus {
    pub(crate) protocol: Protocol,
    pub(crate) direction: Direction,
    pub(crate) phase: Phase,
    /// The file moving right now, bare-named for a progress row.
    pub(crate) file: String,
    pub(crate) bytes_done: u64,
    pub(crate) bytes_total: u64,
    /// Why a session ended in [`Phase::Failed`]. Absent for Done and
    /// Cancelled.
    pub(crate) error: Option<String>,
    /// Files written on this machine, for a finished download's reveal.
    pub(crate) saved: Vec<PathBuf>,
    /// The session index, so the UI can tell one transfer from the next
    /// without holding a stale reference.
    pub(crate) serial: u64,
}

impl TransferStatus {
    fn starting(protocol: Protocol, direction: Direction, serial: u64) -> Self {
        TransferStatus {
            protocol,
            direction,
            phase: Phase::Starting,
            file: String::new(),
            bytes_done: 0,
            bytes_total: 0,
            error: None,
            saved: Vec::new(),
            serial,
        }
    }

    /// The one-line shape a transfer row shows: arrow, name, bytes moved.
    /// Asserted on by the tests that play both peers; the pane's bar
    /// composes its own richer row.
    #[cfg(test)]
    pub(crate) fn summary(&self) -> String {
        let moved = paths::human_size(self.bytes_done);
        let total = paths::human_size(self.bytes_total);
        format!("{} {}  {moved}/{total}", self.direction.arrow(), self.file)
    }
}

/// What the hub tells the UI. Progress is deliberately absent — the paint
/// reads [`TransferHub::status`] on its own cadence — so a multi-megabyte
/// transfer floods neither channel with events.
#[derive(Debug, Clone)]
pub(crate) enum TransferEvent {
    /// A session armed: show the transfer bar. Uploads with `needs_files`
    /// want the file picker raised at once. The bar reads the live snapshot
    /// off [`TransferHub::status`], so no copy rides the event.
    Started { needs_files: bool },
    /// A download asked where its files should land before any byte of it
    /// is written here. The view raises a folder picker and answers
    /// through [`TransferHub::choose_download_dir`] — or declines with
    /// [`TransferHub::dismiss_download_dir`], which aborts the transfer
    /// in its own protocol's words.
    NeedsDir,
    /// The session ended. `message` is a plain-language line for the
    /// pane's notice; `status.saved` names the downloads that landed.
    Finished {
        status: TransferStatus,
        message: String,
    },
}

/// One protocol session, running on the reader thread.
trait Engine: Send {
    /// Feed pane output. Every byte here belongs to the session: the
    /// caller diverted them from the grid the moment the announce
    /// matched.
    fn feed(&mut self, bytes: &[u8], now: Instant, out: &mut Emitted);
    /// Drive timeouts. Called from the UI thread's poll, so it must never
    /// touch the disk or block — only queue bytes and move states.
    fn tick(&mut self, now: Instant, out: &mut Emitted);
    /// Hand over the files an upload should send. Ignored outside
    /// [`Phase::WaitingFiles`].
    fn offer_files(&mut self, files: &[PathBuf], now: Instant, out: &mut Emitted);
    /// Cancel from this side.
    fn cancel(&mut self, now: Instant, out: &mut Emitted);
    /// The current snapshot.
    fn status(&self) -> &TransferStatus;
    /// Set once the session ended, carrying what the UI should say. The
    /// status the engine leaves behind is the same snapshot.
    fn finished(&self) -> Option<(TransferStatus, String)>;
}

/// Bytes an engine wants written down the pane's link this instant.
/// Engines only push; the hub owns the queue they fill.
#[derive(Default, Debug)]
pub(crate) struct Emitted {
    pub(crate) writes: Vec<Vec<u8>>,
}

impl Emitted {
    fn send(&mut self, bytes: &[u8]) {
        self.writes.push(bytes.to_vec());
    }
}

/// Everything the hub holds, behind one mutex. The reader thread is the
/// only writer during a transfer; the UI thread takes the lock to drain,
/// poll and answer — all short, non-blocking critical sections.
struct HubInner {
    /// A live session, from the announce that armed it to its end.
    engine: Option<Box<dyn Engine>>,
    /// A download whose announce arrived but whose landing folder nobody
    /// chose yet. The far end's bytes pile up here, off the grid, until
    /// the view answers the folder picker — or gives up on its own and
    /// the session is cancelled in protocol words.
    pending: Option<Pending>,
    /// The announce detector, holding what a split sync word needs.
    hunt: Hunt,
    /// Replies waiting for the view to write down the pane's link.
    outbound: std::collections::VecDeque<Vec<u8>>,
    /// Lifecycle notices waiting for the view.
    events: std::collections::VecDeque<TransferEvent>,
    /// Config gates, pushed down from the settings on every poll.
    enabled_zmodem: bool,
    enabled_trzsz: bool,
    /// Where downloads land; `None` defers to the SFTP panel's default.
    save_dir: Option<PathBuf>,
    /// Counts sessions so the UI can tell transfer N from N+1.
    serial: u64,
}

/// A download held for the folder question.
struct Pending {
    kind: Announce,
    /// A trzsz announce's direction letter can trail its sync word by a
    /// batch; until it shows, the download decision is still open.
    decided: bool,
    /// The announce bytes, plus whatever the far end sent while nobody
    /// answered — its retransmits, which the session never needs to see.
    bytes: Vec<u8>,
}

/// The per-pane handle. Cheap to clone; every method takes the lock and
/// returns quickly, so neither the reader nor a paint ever waits on the
/// other for more than a queue push.
#[derive(Clone)]
pub(crate) struct TransferHub {
    inner: std::sync::Arc<Mutex<HubInner>>,
}

impl TransferHub {
    pub(crate) fn new(enabled_zmodem: bool, enabled_trzsz: bool) -> Self {
        TransferHub {
            inner: std::sync::Arc::new(Mutex::new(HubInner {
                engine: None,
                pending: None,
                hunt: Hunt::default(),
                outbound: std::collections::VecDeque::new(),
                events: std::collections::VecDeque::new(),
                enabled_zmodem,
                enabled_trzsz,
                save_dir: None,
                serial: 0,
            })),
        }
    }

    /// Push the settings toggles down. Read from the poll so a flip takes
    /// effect without rebuilding the pane.
    pub(crate) fn set_enabled(&self, zmodem: bool, trzsz: bool) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.enabled_zmodem = zmodem;
            inner.enabled_trzsz = trzsz;
        }
    }

    /// Choose where downloads land, ahead of any transfer on this pane.
    /// The shipped pane always uses the SFTP default, so this is a test
    /// hook — but a test hook with nowhere else to live.
    #[cfg(test)]
    pub(crate) fn set_save_dir(&self, dir: PathBuf) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.save_dir = Some(dir);
        }
    }

    /// Look at one output batch before the emulator parses it.
    ///
    /// The batch is edited in place to keep only what may reach the grid;
    /// every byte from the first sync word of an announce moves to a
    /// transfer session instead. The answer says whether a session is now
    /// live (or was already), so the caller knows to wake the UI even
    /// when nothing remains for the emulator — a transfer's replies leave
    /// through the outbound queue, and only a poll drains it.
    ///
    /// A false-positive candidate — four sync bytes whose CRC never
    /// checks out — comes right back: the batch is rebuilt to exactly
    /// what the grid would have seen without a hunt at all.
    pub(crate) fn divert(&self, batch: &mut Vec<u8>, now: Instant) -> bool {
        let Ok(mut inner) = self.inner.lock() else {
            return false;
        };

        // A live session eats everything. Its parser carries bytes across
        // batches, so no framing decision is ever left to the caller.
        if inner.engine.is_some() {
            let mut out = Emitted::default();
            if let Some(engine) = inner.engine.as_mut() {
                engine.feed(batch, now, &mut out);
            }
            queue_emitted(&mut inner, out);
            finish_engine_if_over(&mut inner);
            batch.clear();
            return true;
        }

        // A download waiting for its folder eats everything too: nothing
        // of the transfer belongs on the grid while nobody has answered
        // where it lands. A trzsz announce whose direction letter trails
        // in the next batch decides here — an upload arms at once, a
        // download raises the question.
        if inner.pending.is_some() {
            let mut held = inner.pending.take().expect("just checked");
            held.bytes.extend_from_slice(batch);
            batch.clear();
            if !held.decided
                && let Some(letter) = trzsz_direction_letter(&held.bytes)
            {
                held.decided = true;
                if letter == b'S' {
                    inner.events.push_back(TransferEvent::NeedsDir);
                    inner.pending = Some(held);
                } else {
                    let dir = inner
                        .save_dir
                        .clone()
                        .unwrap_or_else(crate::ui::sftp::local_download_dir);
                    inner.arm_from(held.kind, announce_line(held.bytes), dir, now);
                }
            } else {
                inner.pending = Some(held);
            }
            return true;
        }

        match inner.hunt.scan(batch) {
            Scan::None => false,
            Scan::Arm {
                kind,
                armed,
                shown,
                keep,
            } => {
                // The batch keeps the ordinary output ahead of the word;
                // the word and everything after it belong to the session.
                batch.truncate(keep);
                let enabled = match kind {
                    Announce::Trzsz => inner.enabled_trzsz,
                    Announce::ZmodemDownload | Announce::ZmodemUpload => inner.enabled_zmodem,
                };
                if !enabled {
                    // A transfer the user switched off is just output,
                    // like before the feature existed. The bytes the hunt
                    // borrowed come back — minus the few that were never
                    // off the grid to begin with.
                    batch.extend_from_slice(&armed[shown.min(armed.len())..]);
                    return false;
                }
                // A download writes to this machine: hold the session
                // until the view says where. A trzsz announce whose
                // direction letter has not landed yet holds undecided and
                // decides when the next batch brings the letter.
                let download = match kind {
                    Announce::ZmodemDownload => true,
                    Announce::ZmodemUpload => false,
                    Announce::Trzsz => match trzsz_direction_letter(&armed) {
                        Some(b'S') => true,
                        Some(_) => false,
                        None => {
                            inner.pending = Some(Pending {
                                kind,
                                decided: false,
                                bytes: armed,
                            });
                            return true;
                        }
                    },
                };
                if download {
                    inner.pending = Some(Pending {
                        kind,
                        decided: true,
                        bytes: armed,
                    });
                    inner.events.push_back(TransferEvent::NeedsDir);
                    return true;
                }
                let dir = inner
                    .save_dir
                    .clone()
                    .unwrap_or_else(crate::ui::sftp::local_download_dir);
                inner.arm_from(kind, armed, dir, now);
                true
            }
        }
    }

    /// Drive the live session's timeouts from the poll. Idle deadlines
    /// are the only thing that can end a session without peer bytes.
    pub(crate) fn tick(&self, now: Instant) {
        let Ok(mut inner) = self.inner.lock() else {
            return;
        };
        if inner.engine.is_none() {
            return;
        }
        let mut out = Emitted::default();
        if let Some(engine) = inner.engine.as_mut() {
            engine.tick(now, &mut out);
        }
        queue_emitted(&mut inner, out);
        finish_engine_if_over(&mut inner);
    }

    /// Hand the files a user picked to the waiting upload.
    pub(crate) fn offer_files(&self, files: Vec<PathBuf>, now: Instant) {
        let Ok(mut inner) = self.inner.lock() else {
            return;
        };
        let Some(engine) = inner.engine.as_mut() else {
            return;
        };
        let mut out = Emitted::default();
        engine.offer_files(&files, now, &mut out);
        queue_emitted(&mut inner, out);
        finish_engine_if_over(&mut inner);
    }

    /// Cancel the live session from this side: protocol cancel bytes go
    /// out, the peer unwinds, and the bar closes.
    pub(crate) fn cancel(&self, now: Instant) {
        let Ok(mut inner) = self.inner.lock() else {
            return;
        };
        let Some(engine) = inner.engine.as_mut() else {
            return;
        };
        let mut out = Emitted::default();
        engine.cancel(now, &mut out);
        queue_emitted(&mut inner, out);
        finish_engine_if_over(&mut inner);
    }

    /// Arm the held download into the folder the user picked. The far
    /// end has been waiting on the announce's answer the whole time, so
    /// the session starts from the announce bytes held back at the
    /// divert — its handshake replies leave at once.
    pub(crate) fn choose_download_dir(&self, dir: PathBuf, now: Instant) {
        let Ok(mut inner) = self.inner.lock() else {
            return;
        };
        let Some(pending) = inner.pending.take() else {
            return;
        };
        inner.hunt = Hunt::default();
        let bytes = if pending.kind == Announce::Trzsz {
            announce_line(pending.bytes)
        } else {
            pending.bytes
        };
        inner.arm_from(pending.kind, bytes, dir, now);
    }

    /// The held download is declined: no folder, no transfer. The
    /// session is built for one call only — to say no in its own
    /// protocol's words — and its last status goes out as the usual
    /// `Finished` notice.
    pub(crate) fn dismiss_download_dir(&self, now: Instant) {
        let Ok(mut inner) = self.inner.lock() else {
            return;
        };
        let Some(pending) = inner.pending.take() else {
            return;
        };
        inner.hunt = Hunt::default();
        let dir = inner
            .save_dir
            .clone()
            .unwrap_or_else(crate::ui::sftp::local_download_dir);
        let serial = inner.serial.wrapping_add(1);
        inner.serial = serial;
        let mut engine: Box<dyn Engine> = match pending.kind {
            Announce::Trzsz => Box::new(trzsz::Session::new(serial, dir)),
            Announce::ZmodemDownload => Box::new(zmodem::Session::new_receiver(serial, dir)),
            Announce::ZmodemUpload => Box::new(zmodem::Session::new_sender(serial)),
        };
        let mut out = Emitted::default();
        engine.cancel(now, &mut out);
        let status = engine.status().clone();
        let message = engine
            .finished()
            .map(|(_, message)| message)
            .unwrap_or_else(|| String::from("cancelled"));
        queue_emitted(&mut inner, out);
        inner
            .events
            .push_back(TransferEvent::Finished { status, message });
    }

    /// Whether a download sits waiting for its folder — the view's cue
    /// that a picker answer still belongs to this pane.
    #[cfg(test)]
    pub(crate) fn awaiting_dir(&self) -> bool {
        let Ok(inner) = self.inner.lock() else {
            return false;
        };
        inner.pending.is_some()
    }

    /// Where the folder dialog starts: the configured download dir, else
    /// the user's Downloads.
    pub(crate) fn download_dir_hint(&self) -> PathBuf {
        self.inner
            .lock()
            .ok()
            .and_then(|inner| inner.save_dir.clone())
            .unwrap_or_else(crate::ui::sftp::local_download_dir)
    }

    /// Take the bytes the view should write down the pane's link. Drained
    /// every poll; each entry is one protocol frame or a piece of one.
    pub(crate) fn take_outbound(&self) -> Vec<Vec<u8>> {
        let Ok(mut inner) = self.inner.lock() else {
            return Vec::new();
        };
        inner.outbound.drain(..).collect()
    }

    /// Take the lifecycle notices for the pane's bar and hints.
    pub(crate) fn take_events(&self) -> Vec<TransferEvent> {
        let Ok(mut inner) = self.inner.lock() else {
            return Vec::new();
        };
        inner.events.drain(..).collect()
    }

    /// The live session's snapshot for the paint, if one is running.
    pub(crate) fn status(&self) -> Option<TransferStatus> {
        let inner = self.inner.lock().ok()?;
        inner.engine.as_ref().map(|e| e.status().clone())
    }

    /// Whether an upload sits waiting for files — the drop handler's cue
    /// to feed the session instead of pasting paths.
    pub(crate) fn awaiting_files(&self) -> bool {
        let Ok(inner) = self.inner.lock() else {
            return false;
        };
        inner
            .engine
            .as_ref()
            .is_some_and(|e| e.status().phase == Phase::WaitingFiles)
    }
}

/// Hand the engine's replies to the outbound queue, newest last.
fn queue_emitted(inner: &mut HubInner, out: Emitted) {
    for write in out.writes {
        inner.outbound.push_back(write);
    }
}

/// Seat an engine for `kind` and let it loose on the announce bytes. The
/// one place a session is born; downloads arrive here once a folder is
/// chosen, uploads straight from the hunt.
impl HubInner {
    fn arm_from(&mut self, kind: Announce, bytes: Vec<u8>, dir: PathBuf, now: Instant) {
        let serial = self.serial.wrapping_add(1);
        self.serial = serial;
        let mut engine: Box<dyn Engine> = match kind {
            Announce::Trzsz => Box::new(trzsz::Session::new(serial, dir)),
            Announce::ZmodemDownload => Box::new(zmodem::Session::new_receiver(serial, dir)),
            Announce::ZmodemUpload => Box::new(zmodem::Session::new_sender(serial)),
        };
        // The engine sees the announce whole — the few bytes of a split
        // word that leaked to the grid included.
        let mut out = Emitted::default();
        engine.feed(&bytes, now, &mut out);
        let needs_files = engine.status().phase == Phase::WaitingFiles;
        self.engine = Some(engine);
        self.events
            .push_back(TransferEvent::Started { needs_files });
        queue_emitted(self, out);
    }
}

/// The direction letter a trzsz announce carries: `S` means the far end
/// sends, `R`/`D` mean it receives. `None` says the letter has not come
/// through yet — the sync word can complete a batch ahead of it.
fn trzsz_direction_letter(armed: &[u8]) -> Option<u8> {
    const WORD: &[u8] = b"\x1b7::TRZSZ:TRANSFER:";
    let at = memchr::memmem::find(armed, WORD)?;
    armed.get(at + WORD.len()).copied()
}

/// The announce line alone: everything through its line end. A held
/// download's later bytes can only be the far end asking again while
/// nobody answered, and the session parses them as noise if they ride
/// along.
fn announce_line(bytes: Vec<u8>) -> Vec<u8> {
    match bytes.iter().position(|b| *b == b'\n') {
        Some(nl) => bytes[..=nl].to_vec(),
        None => bytes,
    }
}

/// A session that ran to its end leaves the engine seat: its last status
/// is delivered as a `Finished` event, and the stream goes back to
/// hunting.
fn finish_engine_if_over(inner: &mut HubInner) {
    let Some(engine) = inner.engine.as_ref() else {
        return;
    };
    if !engine.status().phase.finished() {
        return;
    }
    let Some(engine) = inner.engine.take() else {
        return;
    };
    let status = engine.status().clone();
    let message = match engine.finished() {
        Some((_, message)) => message,
        None => match status.phase {
            Phase::Cancelled => String::from("cancelled"),
            _ => String::new(),
        },
    };
    inner.hunt = Hunt::default();
    inner
        .events
        .push_back(TransferEvent::Finished { status, message });
}

/// What the hunt found in one batch.
enum Scan {
    /// No announce: the hunt has already edited the batch to exactly the
    /// bytes that reach the grid — possibly after restoring bytes a
    /// false start had borrowed.
    None,
    /// An announce is in hand. `armed` is what the engine starts on —
    /// the sync word whole, even where it straddled a batch boundary,
    /// plus everything after it. `shown` counts the armed bytes that
    /// already reached the grid through an earlier batch, so a disabled
    /// gate can hand back exactly the rest; `keep` is how much of this
    /// batch stays on the grid ahead of the word.
    Arm {
        kind: Announce,
        armed: Vec<u8>,
        shown: usize,
        keep: usize,
    },
}

/// The announces that arm a session, in the order they can appear.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Announce {
    /// trzsz's `ESC 7 ::TRZSZ:TRANSFER:R|D|S:…` line. The direction is
    /// inside the frame the session parses next.
    Trzsz,
    /// ZMODEM `**<CAN>B` + `00…`: a sender asking for a receiver — remote
    /// `sz`, so this pane downloads.
    ZmodemDownload,
    /// ZMODEM `**<CAN>B` + `01…`: a receiver asking for a sender — remote
    /// `rz`, so this pane uploads.
    ZmodemUpload,
}

impl Announce {
    /// The sync word that opens it, what the hunt matches byte for byte.
    fn sync(self) -> &'static [u8] {
        match self {
            Announce::Trzsz => b"\x1b7::TRZSZ:TRANSFER:",
            Announce::ZmodemDownload | Announce::ZmodemUpload => zmodem::SYNC_WORD,
        }
    }
}

/// Bytes that may still turn into a sync word's beginning: the word
/// minus one, for both protocols' words.
const TAIL_KEEP: usize = 18;

/// The rolling detector. Announces split across output batches all the
/// time — a PTY hands out whatever its reads happen to return — so the
/// hunt keeps a window of the previous batch's tail and only lets bytes
/// through once no announce could still start among them.
#[derive(Default)]
struct Hunt {
    /// The last bytes shown that may still turn into a sync word's
    /// beginning — or hide the head of a ZMODEM candidate. Kept only
    /// for matching; never shown twice.
    tail: Vec<u8>,
    /// A trzsz sync word's head that arrived without its rest: withheld
    /// from the grid until the next batch completes or disproves it.
    held: Vec<u8>,
    /// A ZMODEM sync word was seen and its hex body is accumulating:
    /// the candidate, held back whole until a CRC verdict.
    zmodem_body: Vec<u8>,
    /// How many bytes of `zmodem_body` had already reached the grid
    /// through an earlier batch's tail when the candidate was born.
    /// Restored around when the verdict calls the word a lie.
    zmodem_shown: usize,
}

impl Hunt {
    /// Scan one batch. The batch is edited in place and ends up holding
    /// exactly the bytes that may reach the grid; anything an announce
    /// needs is either withheld into the hunt's own state or handed
    /// back as [`Scan::Arm`] for the caller to start an engine on.
    fn scan(&mut self, batch: &mut Vec<u8>) -> Scan {
        // A ZMODEM candidate is already held back: new bytes complete
        // its 18-byte verdict before anything else is decided, and the
        // batch moves into the candidate whole.
        if !self.zmodem_body.is_empty() {
            let mut body = std::mem::take(&mut self.zmodem_body);
            let shown = std::mem::take(&mut self.zmodem_shown);
            body.extend_from_slice(batch);
            batch.clear();
            return match zmodem::classify_header_start(&body) {
                zmodem::StartVerdict::NeedMore => {
                    self.zmodem_body = body;
                    self.zmodem_shown = shown;
                    Scan::None
                }
                zmodem::StartVerdict::Download => Scan::Arm {
                    kind: Announce::ZmodemDownload,
                    armed: body,
                    shown,
                    keep: 0,
                },
                zmodem::StartVerdict::Upload => Scan::Arm {
                    kind: Announce::ZmodemUpload,
                    armed: body,
                    shown,
                    keep: 0,
                },
                // The word lied. The bytes the grid never saw come back
                // as the junk they are; the shown prefix stays as it
                // always was.
                zmodem::StartVerdict::Garbage => {
                    let mut tail = std::mem::take(&mut self.tail);
                    let back = body.split_off(shown.min(body.len()));
                    tail.extend_from_slice(&back);
                    if tail.len() > TAIL_KEEP {
                        tail.drain(..tail.len() - TAIL_KEEP);
                    }
                    self.tail = tail;
                    *batch = back;
                    Scan::None
                }
            };
        }

        // The window is the shown tail, a withheld fragment and this
        // batch: everything a sync word could straddle.
        let tail_len = self.tail.len();
        let held = std::mem::take(&mut self.held);
        let window_pre = tail_len + held.len();
        let mut window = Vec::with_capacity(window_pre + batch.len());
        window.extend_from_slice(&self.tail);
        window.extend_from_slice(&held);
        window.extend_from_slice(batch);

        // The earliest announce that appears at all. The two ZMODEM
        // directions share one sync word — the type byte inside decides
        // — so scanning it once covers both.
        let mut earliest: Option<(usize, Announce)> = None;
        for kind in [Announce::Trzsz, Announce::ZmodemDownload] {
            if let Some(at) = memchr::memmem::find(&window, kind.sync())
                && earliest.as_ref().is_none_or(|(known, _)| at < *known)
            {
                earliest = Some((at, kind));
            }
        }

        if let Some((at, kind)) = earliest {
            // The bytes of the word that already reached the grid, and
            // this batch's share that stays ahead of it.
            let shown = tail_len.saturating_sub(at);
            let keep = at.saturating_sub(window_pre);
            match kind {
                Announce::Trzsz => {
                    // The find itself proves the word whole, held
                    // fragment included. Whatever sat before it is the
                    // session's problem now.
                    return Scan::Arm {
                        kind,
                        armed: window[at..].to_vec(),
                        shown,
                        keep,
                    };
                }
                Announce::ZmodemDownload | Announce::ZmodemUpload => {
                    // The word alone is not proof: the type byte and
                    // CRC behind it decide direction and reality.
                    if window.len() - at < 18 {
                        // A candidate is born. It takes everything from
                        // the word's first byte on; a held fragment
                        // ahead of the word keeps waiting.
                        self.zmodem_body = window[at..].to_vec();
                        self.zmodem_shown = shown;
                        if at > tail_len {
                            if at < window_pre {
                                let mut kept = held;
                                kept.drain(..at - tail_len);
                                self.held = kept;
                            } else {
                                self.held = held;
                            }
                        }
                        batch.truncate(keep);
                        return Scan::None;
                    }
                    match zmodem::classify_header_start(&window[at..]) {
                        zmodem::StartVerdict::Download => {
                            return Scan::Arm {
                                kind: Announce::ZmodemDownload,
                                armed: window[at..].to_vec(),
                                shown,
                                keep,
                            };
                        }
                        zmodem::StartVerdict::Upload => {
                            return Scan::Arm {
                                kind: Announce::ZmodemUpload,
                                armed: window[at..].to_vec(),
                                shown,
                                keep,
                            };
                        }
                        // The word lied. Its bytes are junk on the grid,
                        // the same as they would have been without a
                        // hunt; the search below carries on.
                        zmodem::StartVerdict::Garbage | zmodem::StartVerdict::NeedMore => {}
                    }
                }
            }
        }

        // No announce armed. A trzsz word may still be starting at the
        // very edge of the window: hold its strict-prefix suffix back
        // until the next batch says otherwise.
        if let Some(at) = trzsz_hold_at(&window) {
            if at >= window_pre {
                let fragment = batch.split_off(at - window_pre);
                // An older fragment this one cannot be the continuation
                // of — there is non-matching output between them — goes
                // back to the grid ahead of the bytes that stay.
                if !held.is_empty() {
                    let mut whole = held;
                    whole.append(batch);
                    *batch = whole;
                }
                self.held = fragment;
                return Scan::None;
            }
            // The fragment reaches before this batch: everything the
            // batch brought may be part of the word, so it all waits.
            let mut held = held;
            held.extend_from_slice(batch);
            self.held = held;
            batch.clear();
            return Scan::None;
        }

        // Plain output. A held fragment that never grew into a word
        // goes back to the grid ahead of the batch, and the tail keeps
        // the last bytes that could still begin one.
        let mut tail = std::mem::take(&mut self.tail);
        if !held.is_empty() {
            let mut whole = held;
            whole.extend_from_slice(batch);
            *batch = whole;
        }
        tail.extend_from_slice(batch);
        if tail.len() > TAIL_KEEP {
            tail.drain(..tail.len() - TAIL_KEEP);
        }
        self.tail = tail;
        Scan::None
    }
}

/// Where a strict prefix of the trzsz sync word starts, if the window
/// ends with one: the word may be arriving with its next bytes in the
/// next batch, so the fragment waits instead of showing. The longest
/// match wins — it starts earliest.
fn trzsz_hold_at(window: &[u8]) -> Option<usize> {
    let sync = Announce::Trzsz.sync();
    (1..sync.len())
        .rev()
        .find(|len| window.len() >= *len && window.ends_with(&sync[..*len]))
        .map(|len| window.len() - len)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> Instant {
        Instant::now()
    }

    fn hub() -> TransferHub {
        let hub = TransferHub::new(true, true);
        hub.set_save_dir(std::env::temp_dir());
        hub
    }

    /// A trzsz announce, as `trz`/`tsz` v1.1+ print it.
    fn trzsz_announce(mode: char) -> Vec<u8> {
        format!("\x1b7::TRZSZ:TRANSFER:{mode}:1.1.2:0123456789abcd:0\r\n").into_bytes()
    }

    #[test]
    fn plain_output_passes_whole() {
        let hub = hub();
        let mut batch = b"hello world\r\n".to_vec();
        assert!(!hub.divert(&mut batch, now()), "no announce, no session");
        assert_eq!(batch, b"hello world\r\n".to_vec());
        assert!(hub.status().is_none());
        assert!(hub.take_outbound().is_empty());
    }

    #[test]
    fn a_trzsz_announce_arms_and_diverts_from_its_first_byte() {
        let hub = hub();
        let mut batch = trzsz_announce('R');
        assert!(hub.divert(&mut batch, now()), "the announce must arm");
        assert!(batch.is_empty(), "every byte belongs to the session");
        let status = hub.status().expect("armed");
        assert_eq!(status.protocol, Protocol::Trzsz);
        assert_eq!(status.direction, Direction::Upload);
    }

    #[test]
    fn output_before_the_announce_stays_on_the_grid() {
        let hub = hub();
        let mut batch = b"prompt$ ".to_vec();
        batch.extend_from_slice(&trzsz_announce('S'));
        assert!(hub.divert(&mut batch, now()));
        assert_eq!(batch, b"prompt$ ".to_vec(), "the prompt line stays");
        // A download waits for its folder; once chosen, the session is a
        // download.
        assert!(hub.awaiting_dir());
        assert!(hub.status().is_none(), "no session until the folder");
        hub.choose_download_dir(std::env::temp_dir(), now());
        let status = hub.status().expect("armed");
        assert_eq!(status.direction, Direction::Download);
    }

    #[test]
    fn a_zmodem_zrqinit_from_sz_arms_a_download_and_answers_at_once() {
        let hub = hub();
        let mut batch = zmodem::test_support::hex_header(zmodem::ZRQINIT, &[0; 4]);
        assert!(hub.divert(&mut batch, now()));
        assert!(batch.is_empty());
        // A download waits for its folder first.
        assert!(hub.awaiting_dir());
        assert!(hub.status().is_none());
        assert!(
            hub.take_events()
                .iter()
                .any(|e| matches!(e, TransferEvent::NeedsDir))
        );
        hub.choose_download_dir(std::env::temp_dir(), now());
        let status = hub.status().expect("armed");
        assert_eq!(status.protocol, Protocol::Zmodem);
        assert_eq!(status.direction, Direction::Download);
        // A receiver answers at once: sz is waiting for ZRINIT.
        let replies = hub.take_outbound();
        assert!(
            replies.iter().any(|w| w.starts_with(b"**\x18B")),
            "the reply must be a hex header, got {replies:?}"
        );
    }

    #[test]
    fn a_declined_download_aborts_in_the_protocols_own_words() {
        let hub = hub();
        let mut batch = zmodem::test_support::hex_header(zmodem::ZRQINIT, &[0; 4]);
        assert!(hub.divert(&mut batch, now()));
        assert!(hub.awaiting_dir());
        hub.dismiss_download_dir(now());
        assert!(!hub.awaiting_dir(), "the question is settled");
        assert!(hub.status().is_none(), "no session was ever seated");
        let cancel = hub.take_outbound();
        assert!(
            cancel
                .iter()
                .any(|w| w.windows(3).any(|run| run == [0x18, 0x18, 0x18])),
            "the ZMODEM cancel run goes down the line: {cancel:?}"
        );
        let events = hub.take_events();
        let Some(TransferEvent::Finished { status, .. }) = events
            .iter()
            .find(|e| matches!(e, TransferEvent::Finished { .. }))
        else {
            panic!("the decline is a Finished notice: {events:?}");
        };
        assert_eq!(status.phase, Phase::Cancelled);
        assert_eq!(status.direction, Direction::Download);
    }

    #[test]
    fn a_trzsz_download_decline_sends_the_interrupt() {
        let hub = hub();
        let mut batch = trzsz_announce('S');
        assert!(hub.divert(&mut batch, now()));
        hub.dismiss_download_dir(now());
        let cancel = hub.take_outbound();
        assert!(
            cancel.iter().any(|w| w == b"\x03\n"),
            "trzsz's own interrupt goes down the line: {cancel:?}"
        );
        let events = hub.take_events();
        assert!(
            events
                .iter()
                .any(|e| matches!(e, TransferEvent::Finished { status, .. } if status.phase == Phase::Cancelled))
        );
    }

    #[test]
    fn bytes_while_a_download_waits_for_its_folder_stay_off_the_grid() {
        let hub = hub();
        let mut batch = zmodem::test_support::hex_header(zmodem::ZRQINIT, &[0; 4]);
        assert!(hub.divert(&mut batch, now()));
        // The far end asks again while the dialog stays open; the grid
        // never sees it.
        let mut retry = b"\r\nrz\r".to_vec();
        retry.extend_from_slice(&zmodem::test_support::hex_header(zmodem::ZRQINIT, &[0; 4]));
        assert!(hub.divert(&mut retry, now()));
        assert!(retry.is_empty(), "retries are swallowed: {retry:?}");
        hub.choose_download_dir(std::env::temp_dir(), now());
        assert!(hub.status().is_some());
    }

    #[test]
    fn a_trzsz_letter_in_a_later_batch_decides_upload_without_asking() {
        let hub = hub();
        let announce = trzsz_announce('R');
        // The sync word whole, the letter not yet.
        let mut first = announce[..19].to_vec();
        assert!(hub.divert(&mut first, now()), "armed with the word");
        assert!(first.is_empty());
        assert!(hub.awaiting_dir(), "held undecided");
        assert!(
            hub.take_events().is_empty(),
            "no question before the letter says which way"
        );
        let mut rest = announce[19..].to_vec();
        assert!(hub.divert(&mut rest, now()));
        assert!(!hub.awaiting_dir(), "the letter says upload: no question");
        let status = hub.status().expect("armed at once");
        assert_eq!(status.direction, Direction::Upload);
    }

    #[test]
    fn a_trzsz_letter_in_a_later_batch_asks_for_a_download() {
        let hub = hub();
        let announce = trzsz_announce('S');
        let mut first = announce[..19].to_vec();
        assert!(hub.divert(&mut first, now()));
        assert!(hub.awaiting_dir());
        let mut rest = announce[19..].to_vec();
        assert!(hub.divert(&mut rest, now()));
        assert!(
            hub.take_events()
                .iter()
                .any(|e| matches!(e, TransferEvent::NeedsDir)),
            "the letter says download: the question goes out"
        );
        hub.choose_download_dir(std::env::temp_dir(), now());
        let status = hub.status().expect("armed");
        assert_eq!(status.direction, Direction::Download);
        // Only the announce line reached the session: its ACT answer is
        // out, and nothing else answered the swallowed rest.
        let replies = hub.take_outbound();
        assert!(
            replies.iter().any(|w| w.starts_with(b"#ACT:")),
            "the ACT frame: {replies:?}"
        );
    }

    #[test]
    fn a_zmodem_zrinit_from_rz_arms_an_upload_waiting_for_files() {
        let hub = hub();
        let flags = zmodem::CANFC32 | zmodem::CANFDX | zmodem::CANOVIO;
        let mut batch = zmodem::test_support::hex_header(zmodem::ZRINIT, &[0, 0, 0, flags]);
        assert!(hub.divert(&mut batch, now()));
        let status = hub.status().expect("armed");
        assert_eq!(status.direction, Direction::Upload);
        assert_eq!(status.phase, Phase::WaitingFiles);
        assert!(hub.awaiting_files());
    }

    #[test]
    fn a_false_zmodem_sync_returns_its_bytes_to_the_grid() {
        let hub = hub();
        // The sync word followed by hex junk: the CRC will not validate.
        let junk = b"**\x18Bzzzzzzzzzzzzzz".to_vec();
        let mut batch = junk.clone();
        assert!(!hub.divert(&mut batch, now()), "no session may arm");
        assert_eq!(batch, junk, "the bytes come back whole");
        assert!(hub.status().is_none());
    }

    #[test]
    fn a_false_zmodem_sync_split_across_batches_comes_back_too() {
        let hub = hub();
        let word = b"**\x18B";
        let (head, tail) = word.split_at(3);
        // The sync word's head rides out on ordinary output — the tail
        // exists only so the hunt can still match it.
        let mut first = head.to_vec();
        first.extend_from_slice(b"some ordinary prompt output");
        assert!(!hub.divert(&mut first, now()), "a bare fragment passes");
        // The candidate completes here, fails its CRC, and every byte of
        // this batch stays exactly where it was.
        let mut second = tail.to_vec();
        second.extend_from_slice(b"zzzzzzzzzzzzzz");
        assert!(!hub.divert(&mut second, now()), "verdict: garbage");
        assert_eq!(
            second,
            [tail, &b"zzzzzzzzzzzzzz"[..]].concat(),
            "junk on the grid, same as without a hunt"
        );
        assert!(hub.status().is_none());
        // A real announce after a false start still arms.
        let mut third = trzsz_announce('R');
        assert!(hub.divert(&mut third, now()));
        assert!(hub.status().is_some());
    }

    #[test]
    fn a_sync_word_split_across_batches_is_seen_whole() {
        let hub = hub();
        let announce = trzsz_announce('S');
        let cut = 6; // inside `\x1b7::TRZSZ`
        let mut first = announce[..cut].to_vec();
        assert!(!hub.divert(&mut first, now()), "no arm on a fragment");
        assert!(first.is_empty(), "the fragment is held, not dropped");
        let mut rest = announce[cut..].to_vec();
        assert!(hub.divert(&mut rest, now()), "the rest completes it");
        assert!(rest.is_empty());
        hub.choose_download_dir(std::env::temp_dir(), now());
        let status = hub.status().expect("armed");
        assert_eq!(status.direction, Direction::Download);
    }

    #[test]
    fn a_zmodem_word_split_across_batches_arms_on_the_verdict() {
        let hub = hub();
        let word = zmodem::test_support::hex_header(zmodem::ZRQINIT, &[0; 4]);
        let mut first = word[..5].to_vec();
        assert!(!hub.divert(&mut first, now()));
        assert!(first.is_empty(), "the sync word's head is held back");
        let mut rest = word[5..].to_vec();
        assert!(hub.divert(&mut rest, now()));
        assert!(rest.is_empty());
        hub.choose_download_dir(std::env::temp_dir(), now());
        let status = hub.status().expect("armed");
        assert_eq!(status.direction, Direction::Download);
    }

    #[test]
    fn a_disabled_gate_leaves_the_announce_on_the_grid() {
        let hub = TransferHub::new(true, false);
        hub.set_save_dir(std::env::temp_dir());
        let mut batch = trzsz_announce('R');
        assert!(!hub.divert(&mut batch, now()));
        assert_eq!(batch, trzsz_announce('R'), "nothing diverted");
        assert!(hub.status().is_none());
    }

    #[test]
    fn the_status_summary_names_the_arrow_and_the_bytes() {
        let status = TransferStatus {
            protocol: Protocol::Zmodem,
            direction: Direction::Upload,
            phase: Phase::Running,
            file: String::from("build.log"),
            bytes_done: 1536,
            bytes_total: 2048,
            error: None,
            saved: Vec::new(),
            serial: 1,
        };
        assert_eq!(status.summary(), "↑ build.log  1.5K/2.0K");
    }
}
