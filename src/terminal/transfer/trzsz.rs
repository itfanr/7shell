//! trzsz: the framed protocol behind `trz` and `tsz`.
//!
//! A remote `trz` wants to *receive*: this pane uploads. A remote `tsz`
//! wants to *send*: this pane downloads. Both open with the announce line
//! `ESC 7 ::TRZSZ:TRANSFER:<R|D|S>:<version>:<id>:<port>CR LF` — `S`
//! means the remote sends, `R`/`D` mean it receives (`D` with directory
//! support). The hunt in [`super`] matches the announce's head; this
//! module reads the letter and picks the direction.
//!
//! Everything after is newline-framed: `#TYPE:payload LF`, where integers
//! ride as decimal text and everything else as base64 over zlib. The one
//! exception is binary-mode `DATA` (`#DATA:<len>LF` plus raw bytes) —
//! this client answers its `ACT` with `binary: false`, which the remote
//! honors by staying in base64 mode even under `trz -b`/`tsz -b`, so only
//! one encoding is ever on the wire. The whole flow is a strict
//! request/answer lockstep:
//!
//! * upload (`trz`): our `ACT`, its `CFG`, our `NUM`, then per file our
//!   `NAME`/`SIZE`/`DATA`…/`MD5`, each answered `SUCC`; we close with an
//!   `EXIT` frame and the remote prints its saved-file summary.
//! * download (`tsz`): our `ACT`, its `CFG`, then its
//!   `NUM`/`NAME`/`SIZE`/`DATA`…/`MD5`, each answered `SUCC`; we send
//!   `EXIT` after the last checksum, and the summary lands on the grid.
//!
//! Frames may end `!LF` when a Windows peer writes them — the trailing
//! `!` is part of the line and stripped here. The reference is the trzsz
//! Python tree (`libs/utils.py`, `libs/transfer.py`, `svr/rz`, `svr/sz`).

use std::collections::{HashMap, HashSet};
use std::io::{Read as _, Write as _};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder};
use md5::{Digest, Md5};
use serde_json::Value as Json;

use super::{Direction, Emitted, Engine, Phase, Protocol, TransferStatus};
use crate::terminal::transfer::paths;

/// The longest frame this client accepts. A frame carries at most one
/// ~1 MiB data chunk, base64 and zlib inflated; sixteen MiB leaves room
/// for every legal shape with a wide margin.
const MAX_LINE: usize = 16 * 1024 * 1024;

/// An announce line that never closes is not an announce.
const ANNOUNCE_MAX: usize = 512;

/// Deadlines. The remote arms a 20 s alarm around every data chunk, so
/// the client-side stall deadline sits under it; waiting for the user to
/// pick files has no remote counterpart and gets minutes instead.
const IDLE_TIMEOUT: Duration = Duration::from_secs(20);
const NO_FILES_TIMEOUT: Duration = Duration::from_secs(300);

/// The first upload chunk, doubled on every answer up to [`Self::buf_cap`]
/// — the shape `send_file_data`'s pacing takes, at loopback speed.
const FIRST_CHUNK: usize = 1024;

/// The chunk ceiling: the remote's `CFG.bufsize`, clamped to one MiB so a
/// single frame never floods the pane's link.
const CHUNK_CEILING: usize = 1024 * 1024;

/// zlib+base64, the wire encoding for everything but integers.
fn encode_payload(bytes: &[u8]) -> String {
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
    let compressed = match enc.write_all(bytes).and_then(|()| enc.finish()) {
        Ok(compressed) => compressed,
        Err(_) => return String::new(),
    };
    BASE64.encode(compressed)
}

fn decode_payload(payload: &str) -> Option<Vec<u8>> {
    let compressed = BASE64.decode(payload).ok()?;
    let mut out = Vec::new();
    ZlibDecoder::new(&compressed[..])
        .read_to_end(&mut out)
        .ok()?;
    Some(out)
}

/// One newline-framed message, as `#TYPE:payload`.
fn send_frame(out: &mut Emitted, typ: &str, payload: &str) {
    let mut line = String::with_capacity(typ.len() + payload.len() + 3);
    line.push('#');
    line.push_str(typ);
    line.push(':');
    line.push_str(payload);
    line.push('\n');
    out.send(line.as_bytes());
}

/// A decimal answer — `SUCC` counts and lengths ride as text.
fn send_int(out: &mut Emitted, typ: &str, value: u64) {
    send_frame(out, typ, &value.to_string());
}

/// Anything but an integer — strings, JSON, digests — rides zlib+base64.
fn send_bytes(out: &mut Emitted, typ: &str, bytes: &[u8]) {
    send_frame(out, typ, &encode_payload(bytes));
}

/// Split a line into its frame. Junk around the frame is tolerated the
/// way the reference reads it: the last `#` opens the real frame.
fn parse_frame(line: &[u8]) -> Option<(String, String)> {
    let at = line.iter().rposition(|b| *b == b'#')?;
    let rest = &line[at + 1..];
    let colon = rest.iter().position(|b| *b == b':')?;
    let typ = std::str::from_utf8(&rest[..colon]).ok()?.to_string();
    let payload = std::str::from_utf8(&rest[colon + 1..]).ok()?.to_string();
    Some((typ, payload))
}

/// End the session in failure. A `FAIL` frame goes back so a remote
/// blocked on its next read unwinds instead of hanging.
fn fail(
    status: &mut TransferStatus,
    finished: &mut Option<(TransferStatus, String)>,
    message: String,
    out: &mut Emitted,
) {
    if finished.is_some() {
        return;
    }
    send_bytes(out, "FAIL", message.as_bytes());
    status.phase = Phase::Failed;
    status.error = Some(message.clone());
    *finished = Some((status.clone(), message));
}

/// End the session in success, with the line the pane's notice shows.
fn finish_done(
    status: &mut TransferStatus,
    finished: &mut Option<(TransferStatus, String)>,
    message: String,
) {
    if finished.is_some() {
        return;
    }
    status.phase = Phase::Done;
    *finished = Some((status.clone(), message));
}

/// A save that ended early leaves nothing behind: a cancelled or failed
/// download must not present a half-written file as its work.
fn drop_partial(path: &std::path::Path) {
    let _ = std::fs::remove_file(path);
}

/// A download that reached its checksum closes the file and counts. The
/// landed path goes straight into the status snapshot the UI will show.
fn finish_download_file(
    target: &mut Option<(std::fs::File, PathBuf)>,
    files_done: &mut u32,
    status: &mut TransferStatus,
) {
    if let Some((file, path)) = target.take() {
        drop(file);
        status.saved.push(path);
    }
    *files_done += 1;
    status.file.clear();
    status.bytes_done = 0;
    status.bytes_total = 0;
}

/// Read the next chunk of an upload and put it on the wire.
fn send_chunk(
    up: &mut UpFile,
    buf_size: usize,
    status: &mut TransferStatus,
    finished: &mut Option<(TransferStatus, String)>,
    out: &mut Emitted,
) {
    let want = buf_size.min(up.left.min(usize::MAX as u64) as usize);
    let mut buf = vec![0u8; want];
    let read = match up.file.read(&mut buf) {
        Ok(n) => n,
        Err(_) => {
            fail(
                status,
                finished,
                String::from("could not read the file to send"),
                out,
            );
            return;
        }
    };
    buf.truncate(read);
    if read == 0 && up.left > 0 {
        fail(
            status,
            finished,
            String::from("the file shrank while it was being sent"),
            out,
        );
        return;
    }
    up.hash.update(&buf);
    up.left -= read as u64;
    up.last_len = read;
    up.sent += read as u64;
    status.bytes_done = up.sent;
    send_bytes(out, "DATA", &buf);
}

/// Open the next upload file and put its `NAME` frame on the wire. In
/// directory mode the remote parses JSON (`recv_json`), elsewhere a plain
/// string (`recv_string`) — both ride zlib+base64.
fn open_upload_file(
    files: &[PathBuf],
    idx: usize,
    dir_mode: bool,
    status: &mut TransferStatus,
    finished: &mut Option<(TransferStatus, String)>,
    out: &mut Emitted,
) -> Option<(std::fs::File, String, u64)> {
    let path = &files[idx];
    let Ok(file) = std::fs::File::open(path) else {
        fail(
            status,
            finished,
            String::from("could not open one of the files to send"),
            out,
        );
        return None;
    };
    let size = file.metadata().map(|m| m.len()).unwrap_or(0);
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| String::from("file"));
    if dir_mode {
        let name_json = serde_json::json!({
            "path_name": [name],
            "path_id": idx as i64,
            "is_dir": false,
        })
        .to_string();
        send_bytes(out, "NAME", name_json.as_bytes());
    } else {
        send_bytes(out, "NAME", name.as_bytes());
    }
    Some((file, name, size))
}

/// A trzsz session: upload behind `trz`, download behind `tsz`.
pub(crate) struct Session {
    save_dir: PathBuf,
    st: St,
    status: TransferStatus,
    finished: Option<(TransferStatus, String)>,
    last_peer_byte_at: Instant,
    /// Bytes waiting for their newline. Everything the remote sends is
    /// newline-framed once the announce is behind it.
    buf: Vec<u8>,
    /// The remote runs `trz -d`/`tsz -d`: `NAME` frames are JSON.
    dir_mode: bool,
    // Download.
    expect_num: u32,
    expect_size: u64,
    step: u64,
    hash: Md5,
    target: Option<(std::fs::File, PathBuf)>,
    claimed: HashSet<PathBuf>,
    /// `path_id` → the local root name it already landed under, so the
    /// children of one renamed directory nest inside the same root.
    roots: HashMap<i64, String>,
    files_done: u32,
    // Upload.
    files: Vec<PathBuf>,
    file_idx: usize,
    up: Option<UpFile>,
    buf_cap: usize,
    buf_size: usize,
}

struct UpFile {
    file: std::fs::File,
    name: String,
    size: u64,
    /// Bytes of this file not yet read+sent.
    left: u64,
    /// Bytes of this file sent so far.
    sent: u64,
    /// The length of the chunk now in flight; the `SUCC` must echo it.
    last_len: usize,
    hash: Md5,
}

enum St {
    /// The announce line is still assembling; the direction letter has
    /// not arrived.
    ArmWait,
    /// `ACT` is out; the remote's `CFG` decides the frame parameters.
    WaitCfg,
    // Download.
    DlNum,
    DlName,
    DlSize,
    DlData,
    DlMd5,
    // Upload.
    WaitingFiles,
    UpNum,
    UpName,
    UpSize,
    UpData,
    UpMd5,
}

impl Session {
    pub(crate) fn new(serial: u64, save_dir: PathBuf) -> Self {
        // The announce's letter corrects this: `S` downloads, `R`/`D`
        // upload. Download is the shape `starting` already gives.
        let status = TransferStatus::starting(Protocol::Trzsz, Direction::Download, serial);
        Session {
            save_dir,
            st: St::ArmWait,
            status,
            finished: None,
            last_peer_byte_at: Instant::now(),
            buf: Vec::new(),
            dir_mode: false,
            expect_num: 0,
            expect_size: 0,
            step: 0,
            hash: Md5::new(),
            target: None,
            claimed: HashSet::new(),
            roots: HashMap::new(),
            files_done: 0,
            files: Vec::new(),
            file_idx: 0,
            up: None,
            buf_cap: CHUNK_CEILING,
            buf_size: FIRST_CHUNK,
        }
    }

    /// The `CFG` frame's parameters. Only two matter here: whether `NAME`
    /// frames are JSON, and how large a data chunk the remote accepts.
    fn load_config(&mut self, payload: &str) {
        let Some(bytes) = decode_payload(payload) else {
            return;
        };
        let Ok(cfg) = serde_json::from_slice::<Json>(&bytes) else {
            return;
        };
        if cfg.get("directory").and_then(Json::as_bool) == Some(true) {
            self.dir_mode = true;
        }
        if let Some(bufsize) = cfg.get("bufsize").and_then(Json::as_u64) {
            self.buf_cap = bufsize.clamp(1024, CHUNK_CEILING as u64) as usize;
            self.buf_size = self.buf_size.min(self.buf_cap);
        }
    }

    /// One answered frame, dispatched on the lockstep state.
    fn handle_frame(&mut self, typ: &str, payload: &str, out: &mut Emitted) {
        // `CFG` decides parameters in every state; the lockstep never
        // makes it a per-state answer. In a download it is also the
        // handshake's last step: after it the `NUM` frame opens.
        if typ == "CFG" {
            self.load_config(payload);
            if matches!(self.st, St::WaitCfg) {
                self.st = St::DlNum;
            }
            return;
        }
        // An older remote may skip `CFG` and open with `NUM` right away;
        // our defaults are its defaults.
        if typ == "NUM" && matches!(self.st, St::WaitCfg) {
            self.st = St::DlNum;
        }
        // A refusal carries the remote's own text; surface it before any
        // per-state expectations get a say.
        if typ == "FAIL" || typ == "fail" {
            let message = decode_payload(payload)
                .and_then(|bytes| String::from_utf8(bytes).ok())
                .map(|text| format!("the remote reported: {text}"))
                .unwrap_or_else(|| String::from("the remote reported a failure"));
            fail(&mut self.status, &mut self.finished, message, out);
            return;
        }
        let status = &mut self.status;
        let finished = &mut self.finished;
        match self.st {
            // ---------------------------------------------------------
            // Download: the remote sends NUM/NAME/SIZE/DATA/MD5.
            // ---------------------------------------------------------
            St::DlNum => match typ {
                "NUM" => {
                    let Some(num) = payload.trim().parse::<u32>().ok() else {
                        fail(
                            status,
                            finished,
                            String::from("the remote sent a file count that is not a number"),
                            out,
                        );
                        return;
                    };
                    self.expect_num = num;
                    send_int(out, "SUCC", num as u64);
                    if num == 0 {
                        send_bytes(out, "EXIT", b"");
                        finish_done(status, finished, String::from("0 file(s) downloaded"));
                        return;
                    }
                    self.st = St::DlName;
                }
                _ => unexpected(status, finished, typ, out),
            },
            St::DlName => match typ {
                "NAME" => {
                    if self.dir_mode {
                        Self::open_dir_entry(
                            &self.save_dir,
                            &mut self.claimed,
                            &mut self.roots,
                            &mut self.target,
                            &mut self.step,
                            &mut self.st,
                            payload,
                            status,
                            finished,
                            out,
                        );
                    } else {
                        Self::open_plain_entry(
                            &self.save_dir,
                            &mut self.claimed,
                            &mut self.target,
                            &mut self.step,
                            &mut self.st,
                            payload,
                            status,
                            finished,
                            out,
                        );
                    }
                }
                _ => unexpected(status, finished, typ, out),
            },
            St::DlSize => match typ {
                "SIZE" => {
                    let Some(size) = payload.trim().parse::<u64>().ok() else {
                        fail(
                            status,
                            finished,
                            String::from("the remote sent a file size that is not a number"),
                            out,
                        );
                        return;
                    };
                    self.expect_size = size;
                    self.step = 0;
                    self.hash = Md5::new();
                    status.bytes_total = size;
                    status.bytes_done = 0;
                    send_int(out, "SUCC", size);
                    if size == 0 {
                        // An empty file: no DATA frames follow.
                        finish_download_file(&mut self.target, &mut self.files_done, status);
                        Self::after_file(
                            &mut self.st,
                            self.expect_num,
                            &mut self.files_done,
                            &self.files,
                            &mut self.file_idx,
                            &mut self.up,
                            self.dir_mode,
                            status,
                            finished,
                            out,
                        );
                    } else {
                        self.st = St::DlData;
                    }
                }
                _ => unexpected(status, finished, typ, out),
            },
            St::DlData => match typ {
                "DATA" => {
                    let Some(bytes) = decode_payload(payload) else {
                        fail(
                            status,
                            finished,
                            String::from("the remote sent a data frame that does not decode"),
                            out,
                        );
                        return;
                    };
                    if self.step + bytes.len() as u64 > self.expect_size {
                        fail(
                            status,
                            finished,
                            String::from("the file data ran past its size"),
                            out,
                        );
                        return;
                    }
                    let Some((file, _)) = self.target.as_mut() else {
                        fail(
                            status,
                            finished,
                            String::from("no file is open for the data"),
                            out,
                        );
                        return;
                    };
                    if file.write_all(&bytes).is_err() {
                        if let Some((_, path)) = self.target.take() {
                            drop_partial(&path);
                        }
                        fail(
                            status,
                            finished,
                            String::from("could not write the received bytes to disk"),
                            out,
                        );
                        return;
                    }
                    self.hash.update(&bytes);
                    self.step += bytes.len() as u64;
                    status.bytes_done = self.step;
                    send_int(out, "SUCC", bytes.len() as u64);
                    if self.step == self.expect_size {
                        self.st = St::DlMd5;
                    }
                }
                _ => unexpected(status, finished, typ, out),
            },
            St::DlMd5 => match typ {
                "MD5" => {
                    let Some(want) = decode_payload(payload) else {
                        fail(
                            status,
                            finished,
                            String::from("the remote sent a checksum frame that does not decode"),
                            out,
                        );
                        return;
                    };
                    let got = self.hash.clone().finalize();
                    if got.as_slice() != want.as_slice() {
                        fail(
                            status,
                            finished,
                            String::from("the checksum did not match"),
                            out,
                        );
                        return;
                    }
                    send_bytes(out, "SUCC", &got);
                    finish_download_file(&mut self.target, &mut self.files_done, status);
                    Self::after_file(
                        &mut self.st,
                        self.expect_num,
                        &mut self.files_done,
                        &self.files,
                        &mut self.file_idx,
                        &mut self.up,
                        self.dir_mode,
                        status,
                        finished,
                        out,
                    );
                }
                _ => unexpected(status, finished, typ, out),
            },
            // ---------------------------------------------------------
            // Upload: the remote answers every frame with SUCC.
            // ---------------------------------------------------------
            St::WaitingFiles => {
                // The user has not chosen files; only `CFG` arrives, and
                // it is handled above.
            }
            St::UpNum => match typ {
                "SUCC" => {
                    let Some(n) = payload.trim().parse::<u64>().ok() else {
                        fail(
                            status,
                            finished,
                            String::from("the remote's answer is not a number"),
                            out,
                        );
                        return;
                    };
                    if n as usize != self.files.len() {
                        fail(
                            status,
                            finished,
                            String::from("the remote disagreed about the file count"),
                            out,
                        );
                        return;
                    }
                    Self::send_next_file(
                        &mut self.st,
                        &self.files,
                        &mut self.file_idx,
                        &mut self.up,
                        self.dir_mode,
                        status,
                        finished,
                        out,
                    );
                }
                _ => unexpected(status, finished, typ, out),
            },
            St::UpName => match typ {
                // The payload is the name the remote chose; only the ack
                // matters here.
                "SUCC" => {
                    let Some(up) = self.up.as_ref() else {
                        fail(status, finished, String::from("no file is in flight"), out);
                        return;
                    };
                    send_int(out, "SIZE", up.size);
                    self.st = St::UpSize;
                }
                _ => unexpected(status, finished, typ, out),
            },
            St::UpSize => match typ {
                "SUCC" => {
                    let Some(n) = payload.trim().parse::<u64>().ok() else {
                        fail(
                            status,
                            finished,
                            String::from("the remote's answer is not a number"),
                            out,
                        );
                        return;
                    };
                    let Some(up) = self.up.as_ref() else {
                        fail(status, finished, String::from("no file is in flight"), out);
                        return;
                    };
                    if n != up.size {
                        fail(
                            status,
                            finished,
                            String::from("the remote disagreed about the file size"),
                            out,
                        );
                        return;
                    }
                    send_chunk(
                        self.up.as_mut().unwrap(),
                        self.buf_size,
                        status,
                        finished,
                        out,
                    );
                    self.st = St::UpData;
                }
                _ => unexpected(status, finished, typ, out),
            },
            St::UpData => match typ {
                "SUCC" => {
                    let Some(n) = payload.trim().parse::<u64>().ok() else {
                        fail(
                            status,
                            finished,
                            String::from("the remote's answer is not a number"),
                            out,
                        );
                        return;
                    };
                    let Some(up) = self.up.as_ref() else {
                        fail(status, finished, String::from("no file is in flight"), out);
                        return;
                    };
                    if n != up.last_len as u64 {
                        fail(
                            status,
                            finished,
                            String::from("the remote acknowledged a different length"),
                            out,
                        );
                        return;
                    }
                    if up.left == 0 {
                        let digest = self.up.as_ref().map(|u| u.hash.clone().finalize());
                        if let Some(digest) = digest {
                            send_bytes(out, "MD5", &digest);
                        }
                        self.st = St::UpMd5;
                    } else {
                        // The lockstep held; grow the chunk.
                        self.buf_size = (self.buf_size * 2).min(self.buf_cap);
                        send_chunk(
                            self.up.as_mut().unwrap(),
                            self.buf_size,
                            status,
                            finished,
                            out,
                        );
                    }
                }
                _ => unexpected(status, finished, typ, out),
            },
            St::UpMd5 => match typ {
                "SUCC" => {
                    let Some(want) = decode_payload(payload) else {
                        fail(
                            status,
                            finished,
                            String::from("the remote's answer does not decode"),
                            out,
                        );
                        return;
                    };
                    let Some(up) = self.up.take() else {
                        fail(status, finished, String::from("no file is in flight"), out);
                        return;
                    };
                    let got = up.hash.finalize();
                    if got.as_slice() != want.as_slice() {
                        fail(
                            status,
                            finished,
                            String::from("the remote disagrees about the checksum"),
                            out,
                        );
                        return;
                    }
                    self.files_done += 1;
                    status.file.clear();
                    status.bytes_done = 0;
                    status.bytes_total = 0;
                    Self::after_file(
                        &mut self.st,
                        self.expect_num,
                        &mut self.files_done,
                        &self.files,
                        &mut self.file_idx,
                        &mut self.up,
                        self.dir_mode,
                        status,
                        finished,
                        out,
                    );
                }
                _ => unexpected(status, finished, typ, out),
            },
            // Download: `ACT` is out; only the remote's `CFG` is legal,
            // and it was handled above.
            St::WaitCfg => unexpected(status, finished, typ, out),
            // Only reachable before the announce letter landed, which
            // `feed` settles before any frame is parsed.
            St::ArmWait => {}
        }
    }

    /// After one download file closed or one upload file was accepted:
    /// the next file, or the goodbye that ends the session. The session's
    /// fields ride as parameters so the caller can hold `status` and
    /// `finished` across the call.
    #[allow(clippy::too_many_arguments)]
    fn after_file(
        st: &mut St,
        expect_num: u32,
        files_done: &mut u32,
        files: &[PathBuf],
        file_idx: &mut usize,
        up: &mut Option<UpFile>,
        dir_mode: bool,
        status: &mut TransferStatus,
        finished: &mut Option<(TransferStatus, String)>,
        out: &mut Emitted,
    ) {
        let done = *files_done;
        match st {
            St::DlMd5 | St::DlSize => {
                if done >= expect_num {
                    send_bytes(out, "EXIT", b"");
                    finish_done(status, finished, format!("{done} file(s) downloaded"));
                    return;
                }
                *st = St::DlName;
            }
            _ => {
                if *file_idx >= files.len() {
                    send_bytes(out, "EXIT", b"");
                    finish_done(status, finished, format!("{done} file(s) uploaded"));
                    return;
                }
                Self::send_next_file(st, files, file_idx, up, dir_mode, status, finished, out);
            }
        }
    }

    /// Open the file at `*file_idx`, put its `NAME` out, and arm the
    /// upload lockstep for it.
    #[allow(clippy::too_many_arguments)]
    fn send_next_file(
        st: &mut St,
        files: &[PathBuf],
        file_idx: &mut usize,
        up: &mut Option<UpFile>,
        dir_mode: bool,
        status: &mut TransferStatus,
        finished: &mut Option<(TransferStatus, String)>,
        out: &mut Emitted,
    ) {
        let idx = *file_idx;
        let Some((file, name, size)) =
            open_upload_file(files, idx, dir_mode, status, finished, out)
        else {
            return;
        };
        *file_idx += 1;
        *up = Some(UpFile {
            file,
            name: name.clone(),
            size,
            left: size,
            sent: 0,
            last_len: 0,
            hash: Md5::new(),
        });
        status.file = name;
        status.bytes_total = size;
        status.bytes_done = 0;
        status.phase = Phase::Running;
        *st = St::UpName;
    }

    /// A plain-mode `NAME`: the payload decodes to the file name.
    #[allow(clippy::too_many_arguments)]
    fn open_plain_entry(
        save_dir: &std::path::Path,
        claimed: &mut HashSet<PathBuf>,
        target: &mut Option<(std::fs::File, PathBuf)>,
        step: &mut u64,
        st: &mut St,
        payload: &str,
        status: &mut TransferStatus,
        finished: &mut Option<(TransferStatus, String)>,
        out: &mut Emitted,
    ) {
        let Some(bytes) = decode_payload(payload) else {
            fail(
                status,
                finished,
                String::from("the remote sent a name frame that does not decode"),
                out,
            );
            return;
        };
        let raw = String::from_utf8_lossy(&bytes).into_owned();
        let name = paths::sanitize_remote_name(&raw);
        let Some(path) = paths::save_path(save_dir, &name, claimed) else {
            fail(
                status,
                finished,
                String::from("could not find a free name for the download"),
                out,
            );
            return;
        };
        let Ok(file) = std::fs::File::create(&path) else {
            fail(
                status,
                finished,
                String::from("could not create the download file on this machine"),
                out,
            );
            return;
        };
        *target = Some((file, path));
        *step = 0;
        status.file = name.clone();
        status.bytes_total = 0;
        status.bytes_done = 0;
        status.phase = Phase::Running;
        send_bytes(out, "SUCC", name.as_bytes());
        *st = St::DlSize;
    }

    /// A directory-mode `NAME`: the payload is JSON —
    /// `{"path_name": [...], "path_id": n, "is_dir": bool}`. The first
    /// component names the entry's root, which all siblings sharing its
    /// `path_id` must land under; directories carry no data frames.
    #[allow(clippy::too_many_arguments)]
    fn open_dir_entry(
        save_dir: &std::path::Path,
        claimed: &mut HashSet<PathBuf>,
        roots: &mut HashMap<i64, String>,
        target: &mut Option<(std::fs::File, PathBuf)>,
        step: &mut u64,
        st: &mut St,
        payload: &str,
        status: &mut TransferStatus,
        finished: &mut Option<(TransferStatus, String)>,
        out: &mut Emitted,
    ) {
        let Some(bytes) = decode_payload(payload) else {
            fail(
                status,
                finished,
                String::from("the remote sent a name frame that does not decode"),
                out,
            );
            return;
        };
        let Ok(info) = serde_json::from_slice::<Json>(&bytes) else {
            fail(
                status,
                finished,
                String::from("the remote sent a name frame that is not JSON"),
                out,
            );
            return;
        };
        let Some(components) = info.get("path_name").and_then(Json::as_array) else {
            fail(
                status,
                finished,
                String::from("the remote's name frame has no path"),
                out,
            );
            return;
        };
        let mut names: Vec<String> = components
            .iter()
            .filter_map(|c| c.as_str())
            .map(paths::sanitize_remote_name)
            .collect();
        if names.is_empty() {
            fail(
                status,
                finished,
                String::from("the remote's name frame has no path"),
                out,
            );
            return;
        }
        let path_id = info.get("path_id").and_then(Json::as_i64);
        let is_dir = info.get("is_dir").and_then(Json::as_bool).unwrap_or(false);
        let root = match path_id.and_then(|id| roots.get(&id).cloned()) {
            Some(root) => root,
            None => {
                let Some(path) = paths::save_path(save_dir, &names[0], claimed) else {
                    fail(
                        status,
                        finished,
                        String::from("could not find a free name for the download"),
                        out,
                    );
                    return;
                };
                let root = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| names[0].clone());
                if let Some(id) = path_id {
                    roots.insert(id, root.clone());
                }
                root
            }
        };
        names[0] = root;
        let mut local = save_dir.to_path_buf();
        for name in &names {
            local.push(name);
        }
        if is_dir {
            if std::fs::create_dir_all(&local).is_err() {
                fail(
                    status,
                    finished,
                    String::from("could not create the download directory on this machine"),
                    out,
                );
                return;
            }
            status.file = names.last().cloned().unwrap_or_default();
            status.phase = Phase::Running;
            send_bytes(out, "SUCC", names[0].as_bytes());
            *st = St::DlName;
            return;
        }
        if names.len() > 1 {
            let Some(parent) = local.parent().map(|p| p.to_path_buf()) else {
                fail(
                    status,
                    finished,
                    String::from("the download path has no parent"),
                    out,
                );
                return;
            };
            if std::fs::create_dir_all(&parent).is_err() {
                fail(
                    status,
                    finished,
                    String::from("could not create the download directory on this machine"),
                    out,
                );
                return;
            }
        }
        let Ok(file) = std::fs::File::create(&local) else {
            fail(
                status,
                finished,
                String::from("could not create the download file on this machine"),
                out,
            );
            return;
        };
        *target = Some((file, local));
        *step = 0;
        status.file = names.last().cloned().unwrap_or_default();
        status.bytes_total = 0;
        status.bytes_done = 0;
        status.phase = Phase::Running;
        send_bytes(out, "SUCC", names[0].as_bytes());
        *st = St::DlSize;
    }
}

/// A frame type the lockstep never asked for.
fn unexpected(
    status: &mut TransferStatus,
    finished: &mut Option<(TransferStatus, String)>,
    typ: &str,
    out: &mut Emitted,
) {
    fail(
        status,
        finished,
        format!("unexpected frame from the remote: {typ}"),
        out,
    );
}

impl Engine for Session {
    fn feed(&mut self, bytes: &[u8], now: Instant, out: &mut Emitted) {
        if self.finished.is_some() {
            return;
        }
        self.last_peer_byte_at = now;
        self.buf.extend_from_slice(bytes);
        if matches!(self.st, St::ArmWait) {
            let Some(nl) = self.buf.iter().position(|b| *b == b'\n') else {
                if self.buf.len() > ANNOUNCE_MAX {
                    fail(
                        &mut self.status,
                        &mut self.finished,
                        String::from("not a trzsz transfer announce"),
                        out,
                    );
                }
                return;
            };
            let line: Vec<u8> = self.buf.drain(..=nl).collect();
            let Some(&letter) = line.get(19) else {
                fail(
                    &mut self.status,
                    &mut self.finished,
                    String::from("not a trzsz transfer announce"),
                    out,
                );
                return;
            };
            let direction = match letter {
                b'R' | b'D' => Direction::Upload,
                b'S' => Direction::Download,
                _ => {
                    fail(
                        &mut self.status,
                        &mut self.finished,
                        String::from("not a trzsz transfer announce"),
                        out,
                    );
                    return;
                }
            };
            self.status.direction = direction;
            // The remote sits in `recv_action`; the ACT goes out at once.
            let act = serde_json::json!({
                "lang": "rust",
                "confirm": true,
                "version": "1.1.2",
                "support_dir": true,
                "protocol": 1,
                // One encoding, always: the remote stays in base64 mode
                // even under -b.
                "binary": false,
            })
            .to_string();
            send_bytes(out, "ACT", act.as_bytes());
            if direction == Direction::Upload {
                self.st = St::WaitingFiles;
                self.status.phase = Phase::WaitingFiles;
            } else {
                self.st = St::WaitCfg;
            }
        }
        while let Some(nl) = self.buf.iter().position(|b| *b == b'\n') {
            let mut line: Vec<u8> = self.buf.drain(..=nl).collect();
            line.pop(); // the newline
            if line.last() == Some(&b'!') {
                // A Windows peer's newline is `!LF`; the `!` is part of
                // the line and no payload ends with one.
                line.pop();
            }
            let Some((typ, payload)) = parse_frame(&line) else {
                continue;
            };
            self.handle_frame(&typ, &payload, out);
            if self.finished.is_some() {
                return;
            }
        }
        if self.buf.len() > MAX_LINE {
            fail(
                &mut self.status,
                &mut self.finished,
                String::from("the remote sent a frame that is too large"),
                out,
            );
        }
    }

    fn tick(&mut self, now: Instant, out: &mut Emitted) {
        if self.finished.is_some() {
            return;
        }
        let idle = now.duration_since(self.last_peer_byte_at);
        let waiting_files = matches!(self.st, St::WaitingFiles);
        let limit = if waiting_files {
            NO_FILES_TIMEOUT
        } else {
            IDLE_TIMEOUT
        };
        if idle > limit {
            let message = if waiting_files {
                String::from("no files were chosen to send")
            } else {
                String::from("the transfer stalled")
            };
            fail(&mut self.status, &mut self.finished, message, out);
        }
    }

    fn offer_files(&mut self, files: &[PathBuf], now: Instant, out: &mut Emitted) {
        if self.finished.is_some() {
            return;
        }
        if !matches!(self.st, St::WaitingFiles) {
            return;
        }
        let wanted: Vec<PathBuf> = files.iter().filter(|p| p.is_file()).cloned().collect();
        if wanted.is_empty() {
            return;
        }
        self.files = wanted;
        self.file_idx = 0;
        send_int(out, "NUM", self.files.len() as u64);
        self.st = St::UpNum;
        self.status.phase = Phase::Running;
        self.last_peer_byte_at = now;
    }

    fn cancel(&mut self, _now: Instant, out: &mut Emitted) {
        if self.finished.is_some() {
            return;
        }
        if let Some((_, path)) = self.target.take() {
            drop_partial(&path);
        }
        // trzsz's own interrupt: a Ctrl+C lands in the raw stdin line the
        // remote is reading, and it unwinds cleanly.
        out.send(b"\x03\n");
        self.status.phase = Phase::Cancelled;
        self.finished = Some((self.status.clone(), String::from("cancelled")));
    }

    fn status(&self) -> &TransferStatus {
        &self.status
    }

    fn finished(&self) -> Option<(TransferStatus, String)> {
        self.finished.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> Instant {
        Instant::now()
    }

    fn announce(mode: char) -> Vec<u8> {
        format!("\x1b7::TRZSZ:TRANSFER:{mode}:1.1.2:0123456789abcd:0\r\n").into_bytes()
    }

    /// Feed the session bytes and collect what it answered.
    fn replies(session: &mut Session, wire: &[u8], at: Instant) -> Vec<Vec<u8>> {
        let mut out = Emitted { writes: Vec::new() };
        session.feed(wire, at, &mut out);
        out.writes
    }

    fn scratch_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tty7-trzsz-{tag}-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn payloads_round_trip_through_zlib_and_base64() {
        let bytes: Vec<u8> = (0..=255u8).cycle().take(4096).collect();
        let encoded = encode_payload(&bytes);
        assert!(!encoded.contains('\n'));
        assert!(!encoded.contains('!'));
        assert_eq!(decode_payload(&encoded).as_deref(), Some(&bytes[..]));
    }

    #[test]
    fn a_frame_parses_out_of_a_junk_littered_line() {
        let line = b"some junk before #NUM:42 and more";
        let (typ, payload) = parse_frame(line).unwrap();
        assert_eq!(typ, "NUM");
        assert_eq!(payload, "42 and more");
        assert!(parse_frame(b"no frame here").is_none());
    }

    #[test]
    fn the_announce_picks_the_direction_and_answers_act() {
        let dir = scratch_dir("arm");
        let mut upload = Session::new(1, dir.clone());
        assert_eq!(
            upload.status().direction,
            Direction::Download,
            "before the letter"
        );
        let out = replies(&mut upload, &announce('R'), now());
        assert_eq!(upload.status().direction, Direction::Upload);
        assert_eq!(upload.status().phase, Phase::WaitingFiles);
        assert_eq!(out.len(), 1);
        assert!(out[0].starts_with(b"#ACT:"), "the ACT frame: {:?}", out[0]);
        let act = decode_payload(&String::from_utf8(out[0][5..out[0].len() - 1].to_vec()).unwrap())
            .unwrap();
        let act: Json = serde_json::from_slice(&act).unwrap();
        assert_eq!(act.get("confirm").and_then(Json::as_bool), Some(true));
        assert_eq!(act.get("binary").and_then(Json::as_bool), Some(false));

        let mut download = Session::new(2, dir);
        let out = replies(&mut download, &announce('S'), now());
        assert_eq!(download.status().direction, Direction::Download);
        assert!(out.iter().any(|w| w.starts_with(b"#ACT:")));
    }

    #[test]
    fn the_announce_letter_may_arrive_in_a_later_batch() {
        let dir = scratch_dir("split");
        let mut session = Session::new(3, dir.clone());
        let whole = announce('D');
        let out = replies(&mut session, &whole[..20], now());
        assert!(out.is_empty(), "the letter is not in yet: {out:?}");
        let out = replies(&mut session, &whole[20..], now());
        assert_eq!(session.status().direction, Direction::Upload);
        assert!(!out.is_empty(), "ACT goes out once the letter lands");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_download_lands_two_files_and_says_exit() {
        let dir = scratch_dir("dl");
        let mut session = Session::new(4, dir.clone());
        let t = now();
        let _ = replies(&mut session, &announce('S'), t);
        let cfg = serde_json::json!({"lang": "py", "bufsize": 65536, "timeout": 20}).to_string();
        let out = replies(
            &mut session,
            format!("#CFG:{}\n", encode_payload(cfg.as_bytes())).as_bytes(),
            t,
        );
        assert!(out.is_empty(), "CFG needs no answer: {out:?}");
        let out = replies(&mut session, b"#NUM:2\n", t);
        assert_eq!(out, vec![b"#SUCC:2\n".to_vec()]);
        // File one: five bytes.
        let out = replies(
            &mut session,
            format!("#NAME:{}\n", encode_payload(b"hello.txt")).as_bytes(),
            t,
        );
        assert_eq!(out.len(), 1, "SUCC with the local name: {out:?}");
        assert!(out[0].starts_with(b"#SUCC:"));
        let local_one = {
            let (file, path) = session.target.as_ref().unwrap();
            let _ = file;
            path.file_name().unwrap().to_string_lossy().into_owned()
        };
        assert_eq!(local_one, "hello.txt");
        let out = replies(&mut session, b"#SIZE:5\n", t);
        assert_eq!(out, vec![b"#SUCC:5\n".to_vec()]);
        let out = replies(
            &mut session,
            format!("#DATA:{}\n", encode_payload(b"world")).as_bytes(),
            t,
        );
        assert_eq!(out, vec![b"#SUCC:5\n".to_vec()]);
        let mut hash = Md5::new();
        hash.update(b"world");
        let digest = hash.finalize();
        let out = replies(
            &mut session,
            format!("#MD5:{}\n", encode_payload(&digest)).as_bytes(),
            t,
        );
        assert_eq!(
            out.len(),
            1,
            "the SUCC digest; the remote opens file two: {out:?}"
        );
        assert!(out[0].starts_with(b"#SUCC:"));
        // File two: zero bytes — no DATA frames at all.
        let out = replies(
            &mut session,
            format!("#NAME:{}\n", encode_payload(b"empty.bin")).as_bytes(),
            t,
        );
        assert_eq!(out.len(), 1);
        let out = replies(&mut session, b"#SIZE:0\n", t);
        assert_eq!(out.len(), 2, "SUCC 0, then the goodbye: {out:?}");
        assert!(out[0].starts_with(b"#SUCC:0"));
        assert!(out[1].starts_with(b"#EXIT:"));
        let (status, message) = session.finished().unwrap();
        assert!(matches!(status.phase, Phase::Done));
        assert_eq!(message, "2 file(s) downloaded");
        assert_eq!(status.saved.len(), 2);
        assert_eq!(std::fs::read(&status.saved[0]).unwrap(), b"world");
        assert_eq!(std::fs::read(&status.saved[1]).unwrap(), b"");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_checksum_mismatch_fails_the_download() {
        let dir = scratch_dir("md5");
        let mut session = Session::new(5, dir.clone());
        let t = now();
        let _ = replies(&mut session, &announce('S'), t);
        let _ = replies(&mut session, b"#NUM:1\n", t);
        let _ = replies(
            &mut session,
            format!("#NAME:{}\n", encode_payload(b"f.bin")).as_bytes(),
            t,
        );
        let _ = replies(&mut session, b"#SIZE:3\n", t);
        let _ = replies(
            &mut session,
            format!("#DATA:{}\n", encode_payload(b"abc")).as_bytes(),
            t,
        );
        let out = replies(
            &mut session,
            format!("#MD5:{}\n", encode_payload(&[0u8; 16])).as_bytes(),
            t,
        );
        assert!(
            out.iter().any(|w| w.starts_with(b"#FAIL:")),
            "the refusal: {out:?}"
        );
        let (status, _) = session.finished().unwrap();
        assert!(matches!(status.phase, Phase::Failed));
        assert!(status.saved.is_empty(), "a failed download leaves nothing");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_directory_download_nests_under_one_renamed_root() {
        let dir = scratch_dir("dirs");
        let mut session = Session::new(6, dir.clone());
        let t = now();
        let _ = replies(&mut session, &announce('S'), t);
        let cfg = serde_json::json!({"directory": true}).to_string();
        let _ = replies(
            &mut session,
            format!("#CFG:{}\n", encode_payload(cfg.as_bytes())).as_bytes(),
            t,
        );
        let _ = replies(&mut session, b"#NUM:2\n", t);
        // Two children of one argument root share `path_id` 7.
        let entry = |name: &[&str], id: i64, is_dir: bool| {
            serde_json::json!({"path_name": name, "path_id": id, "is_dir": is_dir}).to_string()
        };
        let out = replies(
            &mut session,
            format!(
                "#NAME:{}\n",
                encode_payload(entry(&["proj", "a.txt"], 7, false).as_bytes())
            )
            .as_bytes(),
            t,
        );
        assert_eq!(out.len(), 1, "SUCC proj: {out:?}");
        let root = out[0][6..out[0].len() - 1].to_vec();
        let root =
            String::from_utf8(decode_payload(&String::from_utf8(root).unwrap()).unwrap()).unwrap();
        let _ = replies(&mut session, b"#SIZE:2\n", t);
        let _ = replies(
            &mut session,
            format!("#DATA:{}\n", encode_payload(b"hi")).as_bytes(),
            t,
        );
        let _ = replies(
            &mut session,
            format!(
                "#MD5:{}\n",
                encode_payload(&{
                    let mut h = Md5::new();
                    h.update(b"hi");
                    h.finalize()
                })
            )
            .as_bytes(),
            t,
        );
        // The second child lands under the same root.
        let out = replies(
            &mut session,
            format!(
                "#NAME:{}\n",
                encode_payload(entry(&["proj", "b.txt"], 7, false).as_bytes())
            )
            .as_bytes(),
            t,
        );
        assert_eq!(out.len(), 1);
        let root_two = out[0][6..out[0].len() - 1].to_vec();
        let root_two =
            String::from_utf8(decode_payload(&String::from_utf8(root_two).unwrap()).unwrap())
                .unwrap();
        assert_eq!(root, root_two, "one `path_id`, one root");
        assert!(dir.join(&root).join("a.txt").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_upload_runs_the_whole_lockstep() {
        let dir = scratch_dir("ul");
        let file_path = dir.join("payload.bin");
        std::fs::write(&file_path, b"abcabc").unwrap();
        let mut session = Session::new(7, dir.clone());
        let t = now();
        let _ = replies(&mut session, &announce('R'), t);
        let mut out = Emitted { writes: Vec::new() };
        session.offer_files(&[file_path.clone()], t, &mut out);
        assert_eq!(out.writes, vec![b"#NUM:1\n".to_vec()]);
        // The remote's CFG arrives after the files were chosen.
        let cfg = serde_json::json!({"bufsize": 1024}).to_string();
        let _ = replies(
            &mut session,
            format!("#CFG:{}\n", encode_payload(cfg.as_bytes())).as_bytes(),
            t,
        );
        let out = replies(&mut session, b"#SUCC:1\n", t);
        assert_eq!(out.len(), 1, "the NAME frame: {out:?}");
        assert!(out[0].starts_with(b"#NAME:"));
        let name = String::from_utf8(
            decode_payload(&String::from_utf8(out[0][6..out[0].len() - 1].to_vec()).unwrap())
                .unwrap(),
        )
        .unwrap();
        assert_eq!(name, "payload.bin");
        let out = replies(
            &mut session,
            format!("#SUCC:{}\n", encode_payload(b"payload.bin")).as_bytes(),
            t,
        );
        assert_eq!(out, vec![b"#SIZE:6\n".to_vec()]);
        let out = replies(&mut session, b"#SUCC:6\n", t);
        assert_eq!(out.len(), 1, "the first DATA chunk: {out:?}");
        assert!(out[0].starts_with(b"#DATA:"));
        let data =
            decode_payload(&String::from_utf8(out[0][6..out[0].len() - 1].to_vec()).unwrap())
                .unwrap();
        assert_eq!(data, b"abcabc", "the whole small file in one chunk");
        let out = replies(&mut session, b"#SUCC:6\n", t);
        assert_eq!(out.len(), 1, "the MD5 frame: {out:?}");
        assert!(out[0].starts_with(b"#MD5:"));
        let digest =
            decode_payload(&String::from_utf8(out[0][5..out[0].len() - 1].to_vec()).unwrap())
                .unwrap();
        let mut hash = Md5::new();
        hash.update(b"abcabc");
        assert_eq!(digest, hash.finalize().to_vec());
        let out = replies(
            &mut session,
            format!("#SUCC:{}\n", encode_payload(&digest)).as_bytes(),
            t,
        );
        assert_eq!(out.len(), 1, "the goodbye: {out:?}");
        assert!(out[0].starts_with(b"#EXIT:"));
        let (status, message) = session.finished().unwrap();
        assert!(matches!(status.phase, Phase::Done));
        assert_eq!(message, "1 file(s) uploaded");
        let _ = std::fs::remove_file(&file_path);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_windows_newline_marker_is_stripped() {
        let dir = scratch_dir("crlf");
        let mut session = Session::new(8, dir.clone());
        let t = now();
        let _ = replies(&mut session, &announce('S'), t);
        let out = replies(&mut session, b"#NUM:1!\n", t);
        assert_eq!(out, vec![b"#SUCC:1\n".to_vec()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_fail_frame_carries_the_remote_message() {
        let dir = scratch_dir("fail");
        let mut session = Session::new(9, dir.clone());
        let t = now();
        let _ = replies(&mut session, &announce('S'), t);
        let out = replies(
            &mut session,
            format!("#FAIL:{}\n", encode_payload(b"no such file")).as_bytes(),
            t,
        );
        let (status, message) = session.finished().unwrap();
        assert!(matches!(status.phase, Phase::Failed));
        assert_eq!(message, "the remote reported: no such file");
        assert_eq!(
            status.error.as_deref(),
            Some("the remote reported: no such file")
        );
        assert!(
            !out.is_empty(),
            "the FAIL is answered so the remote unwinds"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cancelling_sends_the_interrupt_bytes() {
        let dir = scratch_dir("cancel");
        let mut session = Session::new(10, dir.clone());
        let t = now();
        let _ = replies(&mut session, &announce('S'), t);
        let mut out = Emitted { writes: Vec::new() };
        session.cancel(t, &mut out);
        assert!(
            out.writes.contains(&b"\x03\n".to_vec()),
            "Ctrl+C into the raw line: {:?}",
            out.writes
        );
        let (status, message) = session.finished().unwrap();
        assert!(matches!(status.phase, Phase::Cancelled));
        assert_eq!(message, "cancelled");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
