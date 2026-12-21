//! ZMODEM: the frames, the handshake, and the two sessions a terminal
//! finds itself in — receiver when the remote runs `sz`, sender when it
//! runs `rz`.
//!
//! Everything on the wire follows lrzsz byte for byte: hex and binary
//! headers, ZDLE escaping, CRC-16/CCITT and CRC-32 subpackets, the CAN
//! cancel run and the `'OO'` goodbye. The reference for every constant and
//! every quirk is the Uwe Ohse lrzsz tree (`zm.c`, `lrz.c`, `lsz.c`) —
//! including the three subtleties this file would get wrong from the spec
//! alone:
//!
//! * a remote `rz` and a remote `sz` both open with the same `**<CAN>B`
//!   sync word, and only the header type behind it separates them —
//!   `ZRQINIT` (type 0) is a sender calling for a receiver, `ZRINIT`
//!   (type 1) is a receiver calling for a sender. The hunt in
//!   [`super`] needs that split before any session exists.
//! * only `ZSINIT`, `ZFILE` and `ZDATA` carry a data subpacket behind the
//!   header; every other header is followed by the next header (or the
//!   raw `'OO'`). The decoder enters its data state after exactly those
//!   three types, and stays in it across the `ZCRCG`/`ZCRCQ` subpackets a
//!   streaming frame is made of.
//! * a compliant sender escapes a *superset* of what lrzsz escapes
//!   (`zm.c`'s `zsendline_tab` skips most controls unless the peer asked
//!   for `ESCCTL`); receivers decode escapes unconditionally, so escaping
//!   every control byte is always safe and never wrong.
//!
//! The state machines sit behind the [`Engine`](super::Engine) surface:
//! pane output in, reply bytes and progress out. All file access happens
//! here on the reader thread, in small chunks, the way lrzsz itself does.

use std::collections::HashSet;
use std::io::{Read as _, Seek as _, Write as _};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::{Direction, Emitted, Engine, Phase, Protocol, TransferStatus};
use crate::terminal::transfer::paths;

// ---------------------------------------------------------------------------
// Constants (lrzsz zmodem.h)
// ---------------------------------------------------------------------------

/// The sync word every ZMODEM header starts with — `ZPAD ZPAD ZDLE ZHEX`,
/// or `**<CAN>B`. A remote `rz` and a remote `sz` both send it; the header
/// type that follows separates them.
pub(crate) const SYNC_WORD: &[u8] = b"**\x18B";

const ZPAD: u8 = b'*';
const ZDLE: u8 = 0x18;
const ZBIN: u8 = b'A';
const ZHEX: u8 = b'B';
const ZBIN32: u8 = b'C';

pub(crate) const ZRQINIT: u8 = 0;
pub(crate) const ZRINIT: u8 = 1;
const ZSINIT: u8 = 2;
const ZACK: u8 = 3;
const ZFILE: u8 = 4;
const ZSKIP: u8 = 5;
const ZNAK: u8 = 6;
const ZABORT: u8 = 7;
const ZFIN: u8 = 8;
const ZRPOS: u8 = 9;
const ZDATA: u8 = 10;
const ZEOF: u8 = 11;

const ZCRCE: u8 = b'h';
const ZCRCG: u8 = b'i';
const ZCRCQ: u8 = b'j';
const ZCRCW: u8 = b'k';
const ZRUB0: u8 = b'l';
const ZRUB1: u8 = b'm';

const CAN: u8 = 0x18;
const XON: u8 = 0x11;
const XOFF: u8 = 0x13;
const BS: u8 = 0x08;

/// ZRINIT capability flags (byte ZF0) this terminal advertises as a
/// receiver.
pub(crate) const CANFDX: u8 = 0x01;
pub(crate) const CANOVIO: u8 = 0x02;
pub(crate) const CANFC32: u8 = 0x20;

/// ZFILE conversion request: binary, no newline munging.
const ZCBIN: u8 = 1;

/// `Ctrl+C` behind the cancel bytes, for the shell wrapper a transfer
/// might be running under: `sz` stops on SIGINT even mid-stream.
const INTERRUPT: u8 = 0x03;

const MAX_SUBPACKET: usize = 16 * 1024;
const CHUNK: usize = 8192;

/// What we send to stop a transfer: lrzsz's `canistr` — ten CANs followed
/// by ten backspaces.
const CANCEL_RUN_BYTES: [u8; 20] = [
    CAN, CAN, CAN, CAN, CAN, CAN, CAN, CAN, CAN, CAN, BS, BS, BS, BS, BS, BS, BS, BS, BS, BS,
];

// ---------------------------------------------------------------------------
// CRC
// ---------------------------------------------------------------------------

/// CRC-16, the `updcrc` form lrzsz ships (`crctab.c`, after Stephen
/// Satchell): the byte enters through the result side, not the table
/// index. With the MSB-first CCITT table this is the exact function
/// every lrzsz build folds its frames with.
fn crc16_upd(crc: u16, byte: u8) -> u16 {
    CRC16_TABLE[((crc >> 8) & 0xff) as usize] ^ (crc << 8) ^ byte as u16
}

/// The two zero injections that close a CRC-16 chain. lrzsz puts this
/// raw value on the wire (`crc = updcrc(0,updcrc(0,crc));` then the big
/// end first), and a receiver folding data plus those same bytes lands
/// on exactly zero.
fn crc16_finish(crc: u16) -> u16 {
    crc16_upd(crc16_upd(crc, 0), 0)
}

/// CRC-32 as zlib computes it: reflected, poly 0xEDB88320, init and final
/// complement handled by the callers.
fn crc32_upd(crc: u32, byte: u8) -> u32 {
    CRC32_TABLE[((crc ^ byte as u32) & 0xff) as usize] ^ (crc >> 8)
}

const CRC16_TABLE: [u16; 256] = build_crc16();
const CRC32_TABLE: [u32; 256] = build_crc32();

const fn build_crc16() -> [u16; 256] {
    let mut table = [0u16; 256];
    let mut i = 0;
    while i < 256 {
        let mut crc = (i as u16) << 8;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 0x8000 != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
            bit += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
}

const fn build_crc32() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut crc = i as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
            bit += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
}

// ---------------------------------------------------------------------------
// Encoding: the send side
// ---------------------------------------------------------------------------

/// One byte through ZDLE escaping, the conservative form: every control
/// byte (anything with neither 0x40 nor 0x20 nor 0x10 set — the `& 0x60`
/// test) goes out as `ZDLE` plus its xor-0x40 twin. Receivers decode
/// escapes unconditionally, so the superset is compatible with every peer
/// lrzsz talks to.
fn zescape(out: &mut Vec<u8>, byte: u8) {
    if byte & 0x60 == 0 {
        out.push(ZDLE);
        out.push(byte ^ 0x40);
    } else {
        out.push(byte);
    }
}

fn push_hex(out: &mut Vec<u8>, byte: u8) {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    out.push(DIGITS[(byte >> 4) as usize]);
    out.push(DIGITS[(byte & 0xf) as usize]);
}

/// A hex header — the form every handshake opens with, and the form this
/// terminal answers with: printable, self-describing, and what lrzsz's
/// `zshhdr` sends, down to the CR and the high `LF` that make it readable
/// on a cooked line, and the XON that uncorks a peer stuck on flow
/// control (`ZFIN` and `ZACK` go without, per the C).
fn hex_header(ty: u8, hdr: &[u8; 4], out: &mut Vec<u8>) {
    out.extend_from_slice(SYNC_WORD);
    push_hex(out, ty);
    for b in hdr {
        push_hex(out, *b);
    }
    let mut crc = hdr.iter().fold(crc16_upd(0, ty), |c, b| crc16_upd(c, *b));
    crc = crc16_finish(crc);
    push_hex(out, (crc >> 8) as u8);
    push_hex(out, (crc & 0xff) as u8);
    out.push(b'\r');
    out.push(0x8a); // `'\n' | 0x80`
    if ty != ZFIN && ty != ZACK {
        out.push(XON);
    }
}

/// A binary header with CRC-16, lrzsz's `zsbhdr`.
fn bin_header16(ty: u8, hdr: &[u8; 4], out: &mut Vec<u8>) {
    out.push(ZPAD);
    out.push(ZDLE);
    out.push(ZBIN);
    let mut crc = crc16_upd(0, ty);
    zescape(out, ty);
    for b in hdr {
        crc = crc16_upd(crc, *b);
        zescape(out, *b);
    }
    let crc = crc16_finish(crc);
    zescape(out, (crc >> 8) as u8);
    zescape(out, (crc & 0xff) as u8);
}

/// A binary header with CRC-32, lrzsz's `zsbh32`.
/// A CRC-32 binary header. The engine answers in hex headers throughout —
/// lrzsz reads both, and hex needs no byte-stuffing edge cases — so this
/// exists for the tests that play a peer sending lrzsz's `zsbhdr32` shape.
#[cfg(test)]
fn bin_header32(ty: u8, hdr: &[u8; 4], out: &mut Vec<u8>) {
    out.push(ZPAD);
    out.push(ZDLE);
    out.push(ZBIN32);
    let mut crc = 0xFFFF_FFFF;
    crc = crc32_upd(crc, ty);
    zescape(out, ty);
    for b in hdr {
        crc = crc32_upd(crc, *b);
        zescape(out, *b);
    }
    for byte in (!crc).to_le_bytes() {
        zescape(out, byte);
    }
}

fn subpacket16(data: &[u8], end: u8, out: &mut Vec<u8>) {
    let crc = data.iter().fold(0u16, |c, b| crc16_upd(c, *b));
    for b in data {
        zescape(out, *b);
    }
    out.push(ZDLE);
    out.push(end);
    let crc = crc16_finish(crc16_upd(crc, end));
    zescape(out, (crc >> 8) as u8);
    zescape(out, (crc & 0xff) as u8);
    if end == ZCRCW {
        out.push(XON);
    }
}

/// A CRC-32 data subpacket, for the same tests as [`bin_header32`].
#[cfg(test)]
fn subpacket32(data: &[u8], end: u8, out: &mut Vec<u8>) {
    let crc = data.iter().fold(0xFFFF_FFFFu32, |c, b| crc32_upd(c, *b));
    for b in data {
        zescape(out, *b);
    }
    out.push(ZDLE);
    out.push(end);
    let crc = !crc32_upd(crc, end);
    for byte in crc.to_le_bytes() {
        zescape(out, byte);
    }
    if end == ZCRCW {
        out.push(XON);
    }
}

// ---------------------------------------------------------------------------
// Decoding: the receive side
// ---------------------------------------------------------------------------

/// One thing the peer said. Headers and data subpackets surface as they
/// validate; a cancel run surfaces on its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Ev {
    Header {
        ty: u8,
        hdr: [u8; 4],
    },
    Sub {
        data: Vec<u8>,
        end: u8,
    },
    /// The peer sent the cancel run: the session is over, its way.
    Cancel,
}

/// What the hunt can decide about a candidate `**<CAN>B` + hex body.
pub(crate) enum StartVerdict {
    /// Fewer than the 18 bytes a hex header needs; keep holding.
    NeedMore,
    /// A valid `ZRQINIT`: a remote `sz` opened the session.
    Download,
    /// A valid `ZRINIT`: a remote `rz` opened the session.
    Upload,
    /// Hex that fails to decode or fails its CRC: ordinary output after
    /// all.
    Garbage,
}

/// The hunt's verdict on a candidate header start. A hex header is
/// `**<CAN>B` plus 14 hex chars — type, four header bytes, two CRC bytes —
/// so 18 bytes settle every question.
pub(crate) fn classify_header_start(bytes: &[u8]) -> StartVerdict {
    if bytes.len() < 18 {
        return StartVerdict::NeedMore;
    }
    if bytes[..4] != *SYNC_WORD {
        return StartVerdict::Garbage;
    }
    let mut decoded = [0u8; 7];
    for (i, pair) in bytes[4..18].as_chunks::<2>().0.iter().enumerate() {
        let hi = hex_nibble(pair[0]);
        let lo = hex_nibble(pair[1]);
        let (Some(hi), Some(lo)) = (hi, lo) else {
            return StartVerdict::Garbage;
        };
        decoded[i] = hi << 4 | lo;
    }
    // A receiver ends its accumulation over payload plus CRC at exactly
    // zero — that is the check `zrhhdr` makes.
    let crc = decoded.iter().fold(0u16, |c, b| crc16_upd(c, *b));
    if crc != 0 {
        return StartVerdict::Garbage;
    }
    match decoded[0] {
        ZRQINIT => StartVerdict::Download,
        ZRINIT => StartVerdict::Upload,
        _ => StartVerdict::Garbage,
    }
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Which state follows a validated header: `ZSINIT`, `ZFILE` and `ZDATA`
/// carry a data subpacket in the frame form the header used — hex and
/// CRC-16 headers pair with CRC-16 subpackets, a `ZBIN32` header with
/// CRC-32 ones. Every other header is followed by the next header, so
/// hunting resumes.
fn after_header(ty: u8, crc32: bool) -> St {
    match ty {
        ZSINIT | ZFILE | ZDATA => St::Data {
            crc32,
            out: Vec::new(),
        },
        _ => St::Hunt,
    }
}

/// The streaming decoder, one port of `zgethdr` + `zrdata` + `zdlread`.
/// It carries its buffer across batches — the peer's frames arrive in
/// whatever pieces the PTY hands out — and skips junk between frames the
/// way the C does, so a shell prompt's leftovers around a header never
/// break framing.
#[derive(Default)]
struct Decoder {
    buf: Vec<u8>,
    st: St,
}

#[derive(Default)]
enum St {
    #[default]
    Hunt,
    /// A raw CAN run in the open: five is a cancel.
    HuntCan(u8),
    /// After at least one ZPAD: more ZPADs, then ZDLE.
    Zpads,
    /// The byte after ZDLE that names the frame form.
    Kind,
    /// Hex digits: chars seen, decoded bytes so far.
    Hex(usize, [u8; 7]),
    /// The hex digits checked out; lrzsz's `zrhhdr` now swallows the
    /// line end before the header counts. `ate_cr` says a `\r` (or its
    /// parity-flavored form) was seen and one more byte is owed.
    HexEnd { ty: u8, hdr: [u8; 4], ate_cr: bool },
    /// Binary header bytes: form, seen count, bytes.
    Bin {
        crc32: bool,
        got: usize,
        acc: [u8; 9],
    },
    /// Same, after a ZDLE opened an escape.
    BinEsc {
        crc32: bool,
        got: usize,
        acc: [u8; 9],
        cans: u8,
    },
    /// Data subpacket bytes.
    Data { crc32: bool, out: Vec<u8> },
    /// After a ZDLE inside data; `cans` counts a CAN run.
    DataEsc { crc32: bool, out: Vec<u8>, cans: u8 },
    /// CRC bytes after a subpacket terminator.
    Crc {
        crc32: bool,
        out: Vec<u8>,
        end: u8,
        got: usize,
        acc: [u8; 4],
    },
    /// The same, after a ZDLE opened an escape.
    CrcEsc {
        crc32: bool,
        out: Vec<u8>,
        end: u8,
        got: usize,
        acc: [u8; 4],
        cans: u8,
    },
}

impl Decoder {
    fn feed(&mut self, bytes: &[u8]) -> Vec<Ev> {
        self.buf.extend_from_slice(bytes);
        let mut events = Vec::new();
        let mut pos = 0usize;
        while pos < self.buf.len() {
            let byte = self.buf[pos];
            self.step_byte(byte, &mut events);
            pos += 1;
        }
        self.buf.drain(..pos);
        events
    }

    /// One byte of decision. Every state consumes its byte — even the
    /// junk states, which just fall back to hunting.
    fn step_byte(&mut self, byte: u8, events: &mut Vec<Ev>) {
        match std::mem::take(&mut self.st) {
            St::Hunt => {
                self.st = if byte == ZPAD || byte == (ZPAD | 0x80) {
                    St::Zpads
                } else if byte == CAN {
                    St::HuntCan(1)
                } else {
                    St::Hunt // junk between frames, XON, line ends
                };
            }
            St::HuntCan(cans) => {
                if byte == CAN {
                    if cans + 1 >= 5 {
                        // The abort wipes whatever this batch had
                        // already decided — lrzsz jumps straight out.
                        events.clear();
                        events.push(Ev::Cancel);
                        self.st = St::Hunt;
                    } else {
                        self.st = St::HuntCan(cans + 1);
                    }
                } else if byte == ZPAD || byte == (ZPAD | 0x80) {
                    self.st = St::Zpads;
                } else {
                    self.st = St::Hunt;
                }
            }
            St::Zpads => {
                self.st = if byte == ZPAD || byte == (ZPAD | 0x80) {
                    St::Zpads
                } else if byte == ZDLE {
                    St::Kind
                } else {
                    St::Hunt
                };
            }
            St::Kind => {
                self.st = match byte {
                    ZBIN => St::Bin {
                        crc32: false,
                        got: 0,
                        acc: [0; 9],
                    },
                    ZBIN32 => St::Bin {
                        crc32: true,
                        got: 0,
                        acc: [0; 9],
                    },
                    ZHEX => St::Hex(0, [0; 7]),
                    _ => St::Hunt,
                };
            }
            St::Hex(chars, acc) => {
                if matches!(byte, XON | XOFF | 0x91 | 0x93) {
                    self.st = St::Hex(chars, acc);
                    return;
                }
                let Some(nibble) = hex_nibble(byte) else {
                    // A header that lied: back to hunting; the bytes
                    // behind it are somebody else's.
                    self.st = St::Hunt;
                    return;
                };
                let mut acc = acc;
                let i = chars / 2;
                if chars % 2 == 0 {
                    acc[i] = nibble << 4;
                } else {
                    acc[i] |= nibble;
                }
                let chars = chars + 1;
                if chars == 14 {
                    if acc.iter().fold(0u16, |c, b| crc16_upd(c, *b)) == 0 {
                        self.st = St::HexEnd {
                            ty: acc[0],
                            hdr: [acc[1], acc[2], acc[3], acc[4]],
                            ate_cr: false,
                        };
                    } else {
                        self.st = St::Hunt;
                    }
                } else {
                    self.st = St::Hex(chars, acc);
                }
            }
            St::HexEnd { ty, hdr, ate_cr } => {
                // `zrhhdr`: one byte after the hex, always taken in; a
                // `\r` (raw or with the parity bit set) asks for one
                // more throwaway, then the header is good.
                if !ate_cr && matches!(byte, b'\r' | 0x8a) {
                    self.st = St::HexEnd {
                        ty,
                        hdr,
                        ate_cr: true,
                    };
                } else {
                    events.push(Ev::Header { ty, hdr });
                    self.st = after_header(ty, false);
                }
            }
            St::Bin { crc32, got, acc } => self.bin_byte(byte, crc32, got, acc, 0, false, events),
            St::BinEsc {
                crc32,
                got,
                acc,
                cans,
            } => self.bin_byte(byte, crc32, got, acc, cans, true, events),
            St::Data { crc32, out } => {
                if byte == ZDLE {
                    self.st = St::DataEsc {
                        crc32,
                        out,
                        cans: 0,
                    };
                } else if matches!(byte, XON | XOFF | 0x91 | 0x93) {
                    self.st = St::Data { crc32, out };
                } else if out.len() >= MAX_SUBPACKET {
                    self.st = St::Hunt; // a corrupt length; start over
                } else {
                    let mut out = out;
                    out.push(byte);
                    self.st = St::Data { crc32, out };
                }
            }
            St::DataEsc { crc32, out, cans } => {
                if byte == CAN {
                    if cans + 1 >= 4 {
                        // The abort wipes whatever this batch had
                        // already decided — lrzsz jumps straight out.
                        events.clear();
                        events.push(Ev::Cancel);
                        self.st = St::Hunt;
                    } else {
                        self.st = St::DataEsc {
                            crc32,
                            out,
                            cans: cans + 1,
                        };
                    }
                    return;
                }
                match decode_escaped(byte) {
                    Esc::Data(d) => {
                        if out.len() >= MAX_SUBPACKET {
                            self.st = St::Hunt;
                        } else {
                            let mut out = out;
                            out.push(d);
                            self.st = St::Data { crc32, out };
                        }
                    }
                    Esc::End(end) => {
                        self.st = St::Crc {
                            crc32,
                            out,
                            end,
                            got: 0,
                            acc: [0; 4],
                        };
                    }
                    Esc::Skip => {
                        self.st = St::DataEsc {
                            crc32,
                            out,
                            cans: 0,
                        };
                    }
                    Esc::Bad => self.st = St::Hunt,
                }
            }
            St::Crc {
                crc32,
                out,
                end,
                got,
                acc,
            } => self.crc_byte(byte, crc32, out, end, got, acc, 0, false, events),
            St::CrcEsc {
                crc32,
                out,
                end,
                got,
                acc,
                cans,
            } => self.crc_byte(byte, crc32, out, end, got, acc, cans, true, events),
        }
    }

    /// One byte of a binary header, `escaped` saying a ZDLE is open and
    /// `cans` how many `CAN`s ran into each other there.
    #[allow(clippy::too_many_arguments)]
    fn bin_byte(
        &mut self,
        byte: u8,
        crc32: bool,
        got: usize,
        mut acc: [u8; 9],
        cans: u8,
        escaped: bool,
        events: &mut Vec<Ev>,
    ) {
        let need = if crc32 { 9 } else { 7 };
        if !escaped {
            if byte == ZDLE {
                self.st = St::BinEsc {
                    crc32,
                    got,
                    acc,
                    cans: 0,
                };
                return;
            }
            if matches!(byte, XON | XOFF | 0x91 | 0x93) {
                self.st = St::Bin { crc32, got, acc };
                return;
            }
            acc[got] = byte;
        } else if byte == CAN {
            // A cancel run cuts through whatever frame is open.
            if cans + 1 >= 4 {
                // The abort wipes whatever this batch had already
                // decided — lrzsz jumps straight out.
                events.clear();
                events.push(Ev::Cancel);
                self.st = St::Hunt;
            } else {
                self.st = St::BinEsc {
                    crc32,
                    got,
                    acc,
                    cans: cans + 1,
                };
            }
            return;
        } else {
            match decode_escaped(byte) {
                Esc::Data(d) => acc[got] = d,
                Esc::Skip => {
                    self.st = St::BinEsc {
                        crc32,
                        got,
                        acc,
                        cans: 0,
                    };
                    return;
                }
                Esc::End(_) | Esc::Bad => {
                    self.st = St::Hunt;
                    return;
                }
            }
        }
        let got = got + 1;
        if got == need {
            let valid = if crc32 {
                acc.iter().fold(0xFFFF_FFFFu32, |c, b| crc32_upd(c, *b)) == 0xDEBB_20E3
            } else {
                acc[..7].iter().fold(0u16, |c, b| crc16_upd(c, *b)) == 0
            };
            if valid {
                let ty = acc[0];
                events.push(Ev::Header {
                    ty,
                    hdr: [acc[1], acc[2], acc[3], acc[4]],
                });
                self.st = after_header(ty, crc32);
            } else {
                self.st = St::Hunt;
            }
        } else {
            self.st = St::Bin { crc32, got, acc };
        }
    }

    /// One CRC byte after a subpacket terminator, `cans` counting the
    /// `CAN`s that ran into each other behind a ZDLE.
    #[allow(clippy::too_many_arguments)]
    fn crc_byte(
        &mut self,
        byte: u8,
        crc32: bool,
        out: Vec<u8>,
        end: u8,
        got: usize,
        mut acc: [u8; 4],
        cans: u8,
        escaped: bool,
        events: &mut Vec<Ev>,
    ) {
        let need = if crc32 { 4 } else { 2 };
        if !escaped {
            if byte == ZDLE {
                self.st = St::CrcEsc {
                    crc32,
                    out,
                    end,
                    got,
                    acc,
                    cans: 0,
                };
                return;
            }
            if matches!(byte, XON | XOFF | 0x91 | 0x93) {
                self.st = St::Crc {
                    crc32,
                    out,
                    end,
                    got,
                    acc,
                };
                return;
            }
            acc[got] = byte;
        } else if byte == CAN {
            if cans + 1 >= 4 {
                // The abort wipes whatever this batch had already
                // decided — lrzsz jumps straight out.
                events.clear();
                events.push(Ev::Cancel);
                self.st = St::Hunt;
            } else {
                self.st = St::CrcEsc {
                    crc32,
                    out,
                    end,
                    got,
                    acc,
                    cans: cans + 1,
                };
            }
            return;
        } else {
            match decode_escaped(byte) {
                Esc::Data(d) => acc[got] = d,
                Esc::Skip => {
                    self.st = St::CrcEsc {
                        crc32,
                        out,
                        end,
                        got,
                        acc,
                        cans: 0,
                    };
                    return;
                }
                Esc::End(_) | Esc::Bad => {
                    self.st = St::Hunt;
                    return;
                }
            }
        }
        let got = got + 1;
        if got == need {
            let valid = if crc32 {
                let mut crc = 0xFFFF_FFFFu32;
                for b in out.iter().copied().chain(std::iter::once(end)).chain(acc) {
                    crc = crc32_upd(crc, b);
                }
                crc == 0xDEBB_20E3
            } else {
                let mut crc = 0u16;
                for b in out
                    .iter()
                    .copied()
                    .chain(std::iter::once(end))
                    .chain(acc[..2].iter().copied())
                {
                    crc = crc16_upd(crc, b);
                }
                crc == 0
            };
            if valid {
                events.push(Ev::Sub {
                    data: out.clone(),
                    end,
                });
                // A frame keeps streaming after `ZCRCG` and `ZCRCQ`;
                // `ZCRCE` and `ZCRCW` close it, so the next thing is a
                // header. The next subpacket's length and CRC start
                // from zero — reuse the buffer here and every later
                // subpacket in the frame fails its check.
                self.st = if matches!(end, ZCRCG | ZCRCQ) {
                    St::Data {
                        crc32,
                        out: Vec::new(),
                    }
                } else {
                    St::Hunt
                };
            } else {
                self.st = St::Hunt;
            }
        } else {
            self.st = St::Crc {
                crc32,
                out,
                end,
                got,
                acc,
            };
        }
    }
}

/// What a byte after ZDLE decodes to — the shared rules of `zdlread2`.
fn decode_escaped(byte: u8) -> Esc {
    match byte {
        ZCRCE | ZCRCG | ZCRCQ | ZCRCW => Esc::End(byte),
        ZRUB0 => Esc::Data(0x7f),
        ZRUB1 => Esc::Data(0xff),
        XON | XOFF | 0x91 | 0x93 => Esc::Skip,
        b if b & 0x60 == 0x40 => Esc::Data(b ^ 0x40),
        _ => Esc::Bad,
    }
}

#[derive(Debug)]
enum Esc {
    Data(u8),
    End(u8),
    Skip,
    Bad,
}

// ---------------------------------------------------------------------------
// Sessions
// ---------------------------------------------------------------------------

/// A ZMODEM session: receiver when the pane's host runs `sz`, sender when
/// it runs `rz`. The [`super::Engine`] impl drives both.
pub(crate) struct Session {
    side: Side,
    dec: Decoder,
    status: TransferStatus,
    finished: Option<(TransferStatus, String)>,
    /// The last byte the peer sent, for the idle deadlines.
    last_peer_byte_at: Instant,
}

enum Side {
    Receive(Rx),
    Send(Sx),
}

struct Rx {
    save_dir: PathBuf,
    phase: RxPhase,
    /// The file being written and where it landed.
    target: Option<(std::fs::File, PathBuf)>,
    written: u64,
    /// A `ZFILE` header arrived; the next subpacket is the file's name
    /// and metadata.
    expect_meta: bool,
    claimed: HashSet<PathBuf>,
    files_done: u32,
    resends: u8,
    since_progress: Instant,
}

enum RxPhase {
    /// `ZRINIT` is out; the sender may now send `ZSINIT`/`ZFILE`/`ZFIN`.
    File,
    /// `ZRPOS` is out; `ZDATA` and subpackets may follow.
    Data,
    /// Our `ZFIN` is out; `'OO'` closes the session.
    Oo(u8),
}

struct Sx {
    files: Vec<PathBuf>,
    idx: usize,
    cur: Option<SxFile>,
    phase: SxPhase,
    /// The peer said `CANFDX`: subpackets may stream without an ack each.
    can_fdx: bool,
    /// How many subpackets streamed since the last checkpoint ack.
    since_ack: u8,
    files_done: u32,
}

struct SxFile {
    file: std::fs::File,
    written: u64,
    size: u64,
    /// The encoded `ZFILE` offer, for one tick-driven resend.
    offer: Vec<u8>,
    /// The last data subpacket, for one ZNAK-driven resend.
    last_sent: Vec<u8>,
    acks_waited: u8,
}

#[derive(PartialEq)]
enum SxPhase {
    /// Waiting for the user to choose files.
    NeedFiles,
    /// `ZFILE` + name are out; `ZRPOS`/`ZSKIP`/`ZACK` decides.
    Offered,
    /// `ZDATA` is out; subpackets streaming.
    Data,
    /// `ZEOF` is out; the peer re-arms with `ZRINIT` or resyncs.
    EofSent,
    /// `ZFIN` is out; the peer's `ZFIN` then our `'OO'`.
    FinSent,
}

/// Deadlines. Peer rounds are patient — real `rz` retries for a minute —
/// so the timeouts here only fire when nobody is home.
const IDLE_TIMEOUT: Duration = Duration::from_secs(30);
const NO_FILES_TIMEOUT: Duration = Duration::from_secs(45);
const ACK_TIMEOUT: Duration = Duration::from_secs(15);
const DATA_TIMEOUT: Duration = Duration::from_secs(10);
const OO_TIMEOUT: Duration = Duration::from_secs(10);

impl Session {
    pub(crate) fn new_receiver(serial: u64, save_dir: PathBuf) -> Self {
        let status = TransferStatus::starting(Protocol::Zmodem, Direction::Download, serial);
        Session {
            side: Side::Receive(Rx {
                save_dir,
                phase: RxPhase::File,
                target: None,
                written: 0,
                expect_meta: false,
                claimed: HashSet::new(),
                files_done: 0,
                resends: 0,
                since_progress: Instant::now(),
            }),
            dec: Decoder::default(),
            status,
            finished: None,
            last_peer_byte_at: Instant::now(),
        }
    }

    pub(crate) fn new_sender(serial: u64) -> Self {
        let status = TransferStatus::starting(Protocol::Zmodem, Direction::Upload, serial);
        Session {
            side: Side::Send(Sx {
                files: Vec::new(),
                idx: 0,
                cur: None,
                phase: SxPhase::NeedFiles,
                can_fdx: false,
                since_ack: 0,
                files_done: 0,
            }),
            dec: Decoder::default(),
            status,
            finished: None,
            last_peer_byte_at: Instant::now(),
        }
    }
}

/// End the session in failure: silence the peer with the cancel run, poke
/// the shell behind it with an interrupt, record the message.
fn fail(
    status: &mut TransferStatus,
    finished: &mut Option<(TransferStatus, String)>,
    message: String,
    out: &mut Emitted,
) {
    if finished.is_some() {
        return;
    }
    out.send(&CANCEL_RUN_BYTES);
    out.send(&[INTERRUPT]);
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

/// ZMODEM moves offsets through the four header bytes ZP0..ZP3,
/// little-endian; four bytes is the protocol's whole address space, so
/// files beyond 4 GiB wrap — as they do for lrzsz.
fn pos_hdr(pos: u64) -> [u8; 4] {
    (pos as u32).to_le_bytes()
}

fn hdr_pos(hdr: &[u8; 4]) -> u64 {
    u32::from_le_bytes(*hdr) as u64
}

/// A save that ended early leaves nothing behind: a cancelled or failed
/// download must not present a half-written file as its work.
fn drop_partial(path: &std::path::Path) {
    let _ = std::fs::remove_file(path);
}

impl Rx {
    fn on_header(
        &mut self,
        ty: u8,
        hdr: [u8; 4],
        status: &mut TransferStatus,
        _finished: &mut Option<(TransferStatus, String)>,
        out: &mut Emitted,
    ) {
        match self.phase {
            RxPhase::File => match ty {
                ZRQINIT | ZRINIT => {
                    // Either a retry or a peer that started before we
                    // armed. Re-answer.
                    let mut reply = Vec::new();
                    hex_header(ZRINIT, &[0, 0, 0, CANFDX | CANOVIO | CANFC32], &mut reply);
                    out.send(&reply);
                }
                ZSINIT => {
                    // The subpacket behind it carries the attention
                    // string; acknowledge it in `on_sub`.
                    self.expect_meta = false;
                }
                ZFILE => {
                    self.expect_meta = true;
                }
                ZFIN => {
                    let mut reply = Vec::new();
                    hex_header(ZFIN, &[0; 4], &mut reply);
                    out.send(&reply);
                    self.phase = RxPhase::Oo(0);
                }
                _ => {}
            },
            RxPhase::Data => match ty {
                ZDATA => {}
                ZEOF => {
                    let pos = hdr_pos(&hdr);
                    if pos == self.written {
                        if let Some((file, path)) = self.target.take() {
                            drop(file);
                            status.saved.push(path);
                            self.files_done += 1;
                        }
                        self.written = 0;
                        status.file.clear();
                        status.bytes_done = 0;
                        status.bytes_total = 0;
                        let mut reply = Vec::new();
                        hex_header(ZRINIT, &[0, 0, 0, CANFDX | CANOVIO | CANFC32], &mut reply);
                        out.send(&reply);
                        self.phase = RxPhase::File;
                    } else {
                        // A short `ZEOF`: the tail went missing. Ask to
                        // continue from where we stand.
                        let mut reply = Vec::new();
                        bin_header16(ZRPOS, &pos_hdr(self.written), &mut reply);
                        out.send(&reply);
                    }
                }
                ZFIN => {
                    if let Some((file, path)) = self.target.take() {
                        drop(file);
                        drop_partial(&path);
                    }
                    let mut reply = Vec::new();
                    hex_header(ZFIN, &[0; 4], &mut reply);
                    out.send(&reply);
                    self.phase = RxPhase::Oo(0);
                }
                ZFILE => {
                    // The sender restarted the batch; anything half
                    // received goes away and the next subpacket is the
                    // new offer.
                    if let Some((file, path)) = self.target.take() {
                        drop(file);
                        drop_partial(&path);
                    }
                    self.written = 0;
                    self.expect_meta = true;
                }
                ZNAK => {
                    // Our last answer was garbled; repeat it.
                    let mut reply = Vec::new();
                    bin_header16(ZRPOS, &pos_hdr(self.written), &mut reply);
                    out.send(&reply);
                }
                _ => {}
            },
            RxPhase::Oo(_) => {}
        }
    }

    fn on_sub(
        &mut self,
        data: Vec<u8>,
        end: u8,
        status: &mut TransferStatus,
        finished: &mut Option<(TransferStatus, String)>,
        out: &mut Emitted,
    ) {
        if self.expect_meta {
            self.expect_meta = false;
            self.open_received_file(&data, status, finished, out);
            return;
        }
        // An attention string (ZSINIT), or any other stray subpacket
        // while no file is open: acknowledge and move on.
        let Some((file, _)) = self.target.as_mut() else {
            let mut reply = Vec::new();
            bin_header16(ZACK, &pos_hdr(self.written), &mut reply);
            out.send(&reply);
            return;
        };
        if file.write_all(&data).is_err() {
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
        self.written += data.len() as u64;
        status.bytes_done = self.written;
        if matches!(end, ZCRCQ | ZCRCW) {
            let mut reply = Vec::new();
            bin_header16(ZACK, &pos_hdr(self.written), &mut reply);
            out.send(&reply);
        }
    }

    /// The `ZFILE` subpacket: the name ends at a NUL (a space, from
    /// peers that skip it), then `size mtime mode serial left total` —
    /// the layout `wctxpn` writes and `procheader` reads.
    fn open_received_file(
        &mut self,
        meta: &[u8],
        status: &mut TransferStatus,
        finished: &mut Option<(TransferStatus, String)>,
        out: &mut Emitted,
    ) {
        let sep = meta
            .iter()
            .position(|b| *b == 0 || *b == b' ')
            .unwrap_or(meta.len());
        if sep == 0 {
            fail(
                status,
                finished,
                String::from("the sender sent a file header without a name"),
                out,
            );
            return;
        }
        let raw_name = String::from_utf8_lossy(&meta[..sep]).into_owned();
        let name = paths::sanitize_remote_name(&raw_name);
        let fields = std::str::from_utf8(&meta[sep..]).unwrap_or("");
        let size = fields
            .split_whitespace()
            .next()
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
        let Some(path) = paths::save_path(&self.save_dir, &name, &mut self.claimed) else {
            fail(
                status,
                finished,
                String::from("could not find a free name for the download"),
                out,
            );
            return;
        };
        match std::fs::File::create(&path) {
            Ok(file) => {
                self.target = Some((file, path));
                self.written = 0;
                self.resends = 0;
                status.file = name;
                status.bytes_total = size;
                status.bytes_done = 0;
                status.phase = Phase::Running;
            }
            Err(_) => {
                fail(
                    status,
                    finished,
                    String::from("could not create the download file on this machine"),
                    out,
                );
                return;
            }
        }
        // `ZRPOS 0` opens the data phase; binary, the way lrzsz answers.
        let mut reply = Vec::new();
        bin_header16(ZRPOS, &pos_hdr(0), &mut reply);
        out.send(&reply);
        self.phase = RxPhase::Data;
    }

    fn tick(
        &mut self,
        now: Instant,
        idle_for: Duration,
        status: &mut TransferStatus,
        finished: &mut Option<(TransferStatus, String)>,
        out: &mut Emitted,
    ) {
        match self.phase {
            RxPhase::File => {
                if idle_for > IDLE_TIMEOUT {
                    fail(
                        status,
                        finished,
                        String::from("timed out waiting for the sender to start"),
                        out,
                    );
                }
            }
            RxPhase::Data => {
                if now.duration_since(self.since_progress) > DATA_TIMEOUT {
                    self.resends += 1;
                    if self.resends > 5 {
                        fail(
                            status,
                            finished,
                            String::from("the sender stopped answering"),
                            out,
                        );
                        return;
                    }
                    // Ask again from where we stand — lrzsz's error
                    // recovery, one ZRPOS at the received offset.
                    let mut reply = Vec::new();
                    bin_header16(ZRPOS, &pos_hdr(self.written), &mut reply);
                    out.send(&reply);
                    self.since_progress = now;
                }
            }
            RxPhase::Oo(_) => {
                if idle_for > OO_TIMEOUT {
                    let files = self.files_done;
                    finish_done(status, finished, format!("{files} file(s) received"));
                }
            }
        }
    }
}

impl Sx {
    fn on_header(
        &mut self,
        ty: u8,
        hdr: [u8; 4],
        status: &mut TransferStatus,
        finished: &mut Option<(TransferStatus, String)>,
        out: &mut Emitted,
    ) {
        if ty == ZRINIT {
            // The receiver's capability word rides in ZF0; `CANFDX` lets
            // subpackets stream without an ack each.
            self.can_fdx = hdr[3] & CANFDX != 0;
            if self.phase == SxPhase::NeedFiles {
                // A live `rz` answered: the pane may now ask for files.
                status.phase = Phase::WaitingFiles;
            }
        }
        match self.phase {
            SxPhase::NeedFiles => {
                // The user has not chosen files yet; `rz` can call all
                // it wants.
            }
            SxPhase::Offered => match ty {
                ZRPOS => {
                    let Some(file) = self.cur.as_mut() else {
                        return;
                    };
                    let pos = hdr_pos(&hdr);
                    if pos <= file.size {
                        let _ = file.file.seek(std::io::SeekFrom::Start(pos));
                        file.written = pos;
                    }
                    let at = file.written;
                    let mut reply = Vec::new();
                    bin_header16(ZDATA, &pos_hdr(at), &mut reply);
                    out.send(&reply);
                    self.phase = SxPhase::Data;
                    self.since_ack = 0;
                    self.send_chunk(status, finished, out);
                }
                ZSKIP => {
                    if let Some(file) = self.cur.take() {
                        drop(file.file);
                    }
                    status.file.clear();
                    // The receiver wants the rest of the batch, or the
                    // goodbye if this was the last file.
                    self.start_next(status, finished, out);
                }
                ZNAK => {
                    // The offer was garbled on the way out; the same
                    // bytes again. The tick budget bounds the retries.
                    if let Some(file) = self.cur.as_ref() {
                        out.send(&file.offer);
                    }
                }
                ZABORT => {
                    fail(status, finished, String::from("the receiver aborted"), out);
                }
                _ => {}
            },
            SxPhase::Data => match ty {
                ZACK => {
                    self.since_ack = 0;
                    self.send_chunk(status, finished, out);
                }
                ZRPOS => {
                    // The receiver lost its place; resend from there.
                    let Some(file) = self.cur.as_mut() else {
                        return;
                    };
                    let pos = hdr_pos(&hdr);
                    if pos <= file.written {
                        let _ = file.file.seek(std::io::SeekFrom::Start(pos));
                        file.written = pos;
                    }
                    let at = file.written;
                    let mut reply = Vec::new();
                    bin_header16(ZDATA, &pos_hdr(at), &mut reply);
                    out.send(&reply);
                    self.since_ack = 0;
                    self.send_chunk(status, finished, out);
                }
                ZSKIP => {
                    if let Some(file) = self.cur.take() {
                        drop(file.file);
                    }
                    status.file.clear();
                    self.start_next(status, finished, out);
                }
                ZNAK => {
                    // The subpacket was garbled on the way out; the
                    // same bytes again.
                    if let Some(file) = self.cur.as_ref() {
                        out.send(&file.last_sent);
                    }
                }
                ZABORT => {
                    fail(status, finished, String::from("the receiver aborted"), out);
                }
                ZFIN => {
                    // The receiver is leaving mid-file; follow it out.
                    let mut reply = Vec::new();
                    hex_header(ZFIN, &[0; 4], &mut reply);
                    out.send(&reply);
                    self.phase = SxPhase::FinSent;
                }
                _ => {}
            },
            SxPhase::EofSent => match ty {
                ZRINIT => {
                    self.files_done += 1;
                    if let Some(file) = self.cur.take() {
                        drop(file.file);
                    }
                    status.file.clear();
                    self.start_next(status, finished, out);
                }
                ZRPOS => {
                    // The receiver lost data after all; resend from the
                    // offset it asked for.
                    let Some(file) = self.cur.as_mut() else {
                        return;
                    };
                    let pos = hdr_pos(&hdr);
                    if pos <= file.size {
                        let _ = file.file.seek(std::io::SeekFrom::Start(pos));
                        file.written = pos;
                    }
                    let at = file.written;
                    let mut reply = Vec::new();
                    bin_header16(ZDATA, &pos_hdr(at), &mut reply);
                    out.send(&reply);
                    self.phase = SxPhase::Data;
                    self.since_ack = 0;
                    self.send_chunk(status, finished, out);
                }
                ZABORT => {
                    fail(status, finished, String::from("the receiver aborted"), out);
                }
                _ => {}
            },
            SxPhase::FinSent => {
                if ty == ZFIN {
                    out.send(b"OO");
                    let files = self.files_done;
                    finish_done(status, finished, format!("{files} file(s) sent"));
                }
            }
        }
    }

    fn tick(
        &mut self,
        now: Instant,
        last_peer: &mut Instant,
        status: &mut TransferStatus,
        finished: &mut Option<(TransferStatus, String)>,
        out: &mut Emitted,
    ) {
        let idle_for = now.duration_since(*last_peer);
        match self.phase {
            SxPhase::NeedFiles => {
                if idle_for > NO_FILES_TIMEOUT {
                    fail(
                        status,
                        finished,
                        String::from("no files were chosen to send"),
                        out,
                    );
                }
            }
            SxPhase::Offered => {
                if idle_for > ACK_TIMEOUT {
                    let waiting = self.cur.as_ref().map(|f| f.acks_waited).unwrap_or(0);
                    if waiting < 3 {
                        // The offer may have drowned; send it again.
                        if let Some(file) = self.cur.as_mut() {
                            file.acks_waited += 1;
                            out.send(&file.offer);
                        }
                        *last_peer = now;
                    } else {
                        fail(
                            status,
                            finished,
                            String::from("the receiver never answered"),
                            out,
                        );
                    }
                }
            }
            SxPhase::Data => {
                if idle_for > ACK_TIMEOUT {
                    fail(
                        status,
                        finished,
                        String::from("the receiver stopped answering"),
                        out,
                    );
                }
            }
            SxPhase::EofSent => {
                if idle_for > ACK_TIMEOUT {
                    fail(
                        status,
                        finished,
                        String::from("the receiver stopped answering"),
                        out,
                    );
                }
            }
            SxPhase::FinSent => {
                if idle_for > OO_TIMEOUT {
                    let files = self.files_done;
                    finish_done(status, finished, format!("{files} file(s) sent"));
                }
            }
        }
    }

    /// Offer the next file of the batch, or say goodbye.
    fn start_next(
        &mut self,
        status: &mut TransferStatus,
        finished: &mut Option<(TransferStatus, String)>,
        out: &mut Emitted,
    ) {
        if self.idx >= self.files.len() {
            let mut reply = Vec::new();
            hex_header(ZFIN, &[0; 4], &mut reply);
            out.send(&reply);
            self.phase = SxPhase::FinSent;
            return;
        }
        let path = self.files[self.idx].clone();
        self.idx += 1;
        let Ok(file) = std::fs::File::open(&path) else {
            fail(
                status,
                finished,
                String::from("could not open one of the files to send"),
                out,
            );
            return;
        };
        let size = file.metadata().map(|m| m.len()).unwrap_or(0);
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| String::from("file"));
        // The batch estimate rides in the metadata tail, per `wctxpn`:
        // this file plus everything after it, out of the whole batch.
        let files_left = (self.files.len() - self.idx + 1) as u32;
        let total_left = self.files.len() as u32;
        let mut sxf = SxFile {
            file,
            written: 0,
            size,
            offer: Vec::new(),
            last_sent: Vec::new(),
            acks_waited: 0,
        };
        sxf.offer = zfile_meta_subpacket(&name, size, files_left, total_left);
        let mut reply = Vec::new();
        bin_header16(ZFILE, &[0, 0, 0, ZCBIN], &mut reply);
        reply.extend_from_slice(&sxf.offer);
        out.send(&reply);
        self.cur = Some(sxf);
        self.phase = SxPhase::Offered;
        status.file = name;
        status.bytes_total = size;
        status.bytes_done = 0;
        status.phase = Phase::Running;
    }

    /// Stream the current file: read, frame, send — until a subpacket
    /// that requires an ack goes out (`ZCRCQ`, or `ZCRCW` when the peer
    /// cannot take full duplex) or the file ends (`ZEOF`). Every eighth
    /// subpacket one `ZCRCQ` checkpoint asks for an ack so a bulk send
    /// never floods the pipe unboundedly.
    fn send_chunk(
        &mut self,
        status: &mut TransferStatus,
        finished: &mut Option<(TransferStatus, String)>,
        out: &mut Emitted,
    ) {
        loop {
            let Some(file) = self.cur.as_mut() else {
                return;
            };
            let mut chunk = vec![0u8; CHUNK];
            let read = match file.file.read(&mut chunk) {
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
            chunk.truncate(read);
            if read == 0 {
                // End of file: `ZEOF` carries the bytes sent.
                let pos = file.written;
                let mut reply = Vec::new();
                bin_header16(ZEOF, &pos_hdr(pos), &mut reply);
                out.send(&reply);
                status.bytes_done = pos;
                self.phase = SxPhase::EofSent;
                return;
            }
            file.written += read as u64;
            status.bytes_done = file.written;
            let checkpoint = self.since_ack >= 7;
            let end = if file.written >= file.size {
                ZCRCE
            } else if !self.can_fdx {
                ZCRCW
            } else if checkpoint {
                ZCRCQ
            } else {
                ZCRCG
            };
            self.since_ack = if checkpoint { 0 } else { self.since_ack + 1 };
            let mut sub = Vec::new();
            subpacket16(&chunk, end, &mut sub);
            let wait_ack = matches!(end, ZCRCQ | ZCRCW);
            file.last_sent = sub;
            out.send(&file.last_sent);
            if wait_ack {
                return;
            }
        }
    }
}

impl Engine for Session {
    fn feed(&mut self, bytes: &[u8], now: Instant, out: &mut Emitted) {
        if self.finished.is_some() {
            return;
        }
        self.last_peer_byte_at = now;
        if let Side::Receive(rx) = &mut self.side {
            rx.since_progress = now;
        }
        for ev in self.dec.feed(bytes) {
            if self.finished.is_some() {
                break;
            }
            match ev {
                Ev::Header { ty, hdr } => match &mut self.side {
                    Side::Receive(rx) => {
                        rx.on_header(ty, hdr, &mut self.status, &mut self.finished, out)
                    }
                    Side::Send(sx) => {
                        sx.on_header(ty, hdr, &mut self.status, &mut self.finished, out)
                    }
                },
                Ev::Sub { data, end } => match &mut self.side {
                    Side::Receive(rx) => {
                        rx.on_sub(data, end, &mut self.status, &mut self.finished, out)
                    }
                    Side::Send(_) => {}
                },
                Ev::Cancel => {
                    if let Side::Receive(rx) = &mut self.side
                        && let Some((_, path)) = rx.target.take()
                    {
                        drop_partial(&path);
                    }
                    let message = String::from("the peer cancelled the transfer");
                    self.status.phase = Phase::Failed;
                    self.status.error = Some(message.clone());
                    self.finished = Some((self.status.clone(), message));
                    return;
                }
            }
        }
        // The goodbye is raw bytes, not frames.
        if let Side::Receive(rx) = &mut self.side {
            let mut done: Option<String> = None;
            if let RxPhase::Oo(seen) = &mut rx.phase {
                for b in bytes {
                    if *b == b'O' {
                        *seen += 1;
                        if *seen >= 2 {
                            done = Some(format!("{} file(s) received", rx.files_done));
                            break;
                        }
                    } else {
                        *seen = 0;
                    }
                }
            }
            if let Some(message) = done {
                finish_done(&mut self.status, &mut self.finished, message);
            }
        }
    }

    fn tick(&mut self, now: Instant, out: &mut Emitted) {
        if self.finished.is_some() {
            return;
        }
        match &mut self.side {
            Side::Receive(rx) => rx.tick(
                now,
                now.duration_since(self.last_peer_byte_at),
                &mut self.status,
                &mut self.finished,
                out,
            ),
            Side::Send(sx) => sx.tick(
                now,
                &mut self.last_peer_byte_at,
                &mut self.status,
                &mut self.finished,
                out,
            ),
        }
    }

    fn offer_files(&mut self, files: &[PathBuf], now: Instant, out: &mut Emitted) {
        if self.finished.is_some() {
            return;
        }
        let Side::Send(sx) = &mut self.side else {
            return;
        };
        if sx.phase != SxPhase::NeedFiles {
            return;
        }
        let wanted: Vec<PathBuf> = files.iter().filter(|p| p.is_file()).cloned().collect();
        if wanted.is_empty() {
            return;
        }
        sx.files = wanted;
        sx.idx = 0;
        self.last_peer_byte_at = now;
        sx.start_next(&mut self.status, &mut self.finished, out);
    }

    fn cancel(&mut self, _now: Instant, out: &mut Emitted) {
        if self.finished.is_some() {
            return;
        }
        if let Side::Receive(rx) = &mut self.side
            && let Some((_, path)) = rx.target.take()
        {
            drop_partial(&path);
        }
        out.send(&CANCEL_RUN_BYTES);
        out.send(&[INTERRUPT]);
        self.status.phase = Phase::Cancelled;
        let message = String::from("cancelled");
        self.finished = Some((self.status.clone(), message));
    }

    fn status(&self) -> &TransferStatus {
        &self.status
    }

    fn finished(&self) -> Option<(TransferStatus, String)> {
        self.finished.clone()
    }
}

/// The ZFILE metadata subpacket: name, NUL, then `size mtime mode serial
/// left total` — the fields `wctxpn` writes and `procheader` parses, in
/// the order it parses them. Mtime and mode stay zero so the receiver
/// keeps its own defaults; the batch estimate rides in the last two
/// fields.
fn zfile_meta_subpacket(name: &str, size: u64, files_left: u32, total_left: u32) -> Vec<u8> {
    let meta = format!("{name}\0{size} 0 0 0 {files_left} {total_left}");
    let mut sub = Vec::new();
    subpacket16(meta.as_bytes(), ZCRCW, &mut sub);
    sub
}

#[cfg(test)]
pub(crate) mod test_support {
    /// A hex header exactly as lrzsz's `zshhdr` sends it, for tests that
    /// play the peer.
    pub(crate) fn hex_header(ty: u8, hdr: &[u8; 4]) -> Vec<u8> {
        let mut out = Vec::new();
        super::hex_header(ty, hdr, &mut out);
        out
    }

    /// A binary CRC-16 header.
    pub(crate) fn bin_header16(ty: u8, hdr: &[u8; 4]) -> Vec<u8> {
        let mut out = Vec::new();
        super::bin_header16(ty, hdr, &mut out);
        out
    }

    /// A CRC-16 data subpacket.
    pub(crate) fn subpacket16(data: &[u8], end: u8) -> Vec<u8> {
        let mut out = Vec::new();
        super::subpacket16(data, end, &mut out);
        out
    }

    /// A CRC-32 data subpacket.
    pub(crate) fn subpacket32(data: &[u8], end: u8) -> Vec<u8> {
        let mut out = Vec::new();
        super::subpacket32(data, end, &mut out);
        out
    }

    /// A binary CRC-32 header.
    pub(crate) fn bin_header32(ty: u8, hdr: &[u8; 4]) -> Vec<u8> {
        let mut out = Vec::new();
        super::bin_header32(ty, hdr, &mut out);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> Instant {
        Instant::now()
    }

    /// Feed the session bytes and collect what it answered.
    fn replies(session: &mut Session, wire: &[u8], at: Instant) -> Vec<Vec<u8>> {
        let mut out = Emitted { writes: Vec::new() };
        session.feed(wire, at, &mut out);
        out.writes
    }

    /// A scratch directory for session tests, cleaned by the caller.
    fn scratch_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tty7-zmodem-{tag}-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn crc16_matches_the_lrzsz_vector() {
        // The Satchell `updcrc` variant is not the catalog CRC-16/XMODEM;
        // its check value for "123456789" is 0xBEEF.
        let crc = b"123456789".iter().fold(0u16, |c, b| crc16_upd(c, *b));
        assert_eq!(format!("{crc:04x}"), "beef");
    }

    #[test]
    fn crc32_matches_the_zlib_vector() {
        // The wire form is the ones-complement of the raw chain; that
        // complement is what zlib publishes (0xCBF43926 for "123456789").
        let crc = b"123456789"
            .iter()
            .fold(0xFFFF_FFFFu32, |c, b| crc32_upd(c, *b));
        assert_eq!(format!("{:08x}", !crc), "cbf43926");
    }

    #[test]
    fn the_wire_crc_zeros_a_receiver_chain() {
        let data = b"streaming bytes, controls and all \x00\x01\x11\x13\x18\x7f";
        let crc = crc16_finish(data.iter().fold(0u16, |c, b| crc16_upd(c, *b)));
        let mut chain = data.iter().fold(0u16, |c, b| crc16_upd(c, *b));
        chain = crc16_upd(chain, (crc >> 8) as u8);
        chain = crc16_upd(chain, (crc & 0xff) as u8);
        assert_eq!(chain, 0);
    }

    #[test]
    fn escaping_covers_every_control_and_round_trips() {
        for byte in 0..=255u8 {
            let mut wire = Vec::new();
            zescape(&mut wire, byte);
            assert!(!wire.is_empty() && wire.len() <= 2);
            let back = match wire[0] {
                ZDLE => match decode_escaped(wire[1]) {
                    Esc::Data(d) => d,
                    other => panic!("byte {byte:#04x} decoded as {other:?}"),
                },
                b => b,
            };
            assert_eq!(back, byte, "byte {byte:#04x} did not round trip");
        }
        // Every control byte took the two-byte road.
        for byte in 0..=255u8 {
            let mut wire = Vec::new();
            zescape(&mut wire, byte);
            if byte & 0x60 == 0 {
                assert_eq!(wire[0], ZDLE, "control {byte:#04x} went out raw");
            }
        }
    }

    #[test]
    fn a_hex_header_round_trips_through_the_decoder() {
        let wire = test_support::hex_header(ZRQINIT, &[0; 4]);
        let mut dec = Decoder::default();
        let events = dec.feed(&wire);
        assert_eq!(
            events,
            vec![Ev::Header {
                ty: ZRQINIT,
                hdr: [0; 4]
            }]
        );
    }

    #[test]
    fn binary_headers_round_trip_in_both_crc_widths() {
        let cases = [
            (false, ZRPOS, [0x11, 0x22, 0x33, 0x44u8]),
            (true, ZFILE, [0x55, 0x66, 0x77, 0x88u8]),
        ];
        for (crc32, ty, hdr) in cases {
            let wire = if crc32 {
                test_support::bin_header32(ty, &hdr)
            } else {
                test_support::bin_header16(ty, &hdr)
            };
            let mut dec = Decoder::default();
            let events = dec.feed(&wire);
            assert_eq!(events.len(), 1, "one header from {wire:?}");
            assert_eq!(events[0], Ev::Header { ty, hdr });
        }
    }

    #[test]
    fn subpackets_round_trip_in_both_crc_widths_and_all_ends() {
        let payload: Vec<u8> = (0..=255u8).cycle().take(300).collect();
        for crc32 in [false, true] {
            for end in [ZCRCE, ZCRCG, ZCRCQ, ZCRCW] {
                let wire = if crc32 {
                    test_support::subpacket32(&payload, end)
                } else {
                    test_support::subpacket16(&payload, end)
                };
                let mut dec = Decoder::default();
                // A subpacket needs a frame form: prime the decoder with
                // a binary ZDATA header, which opens the data state.
                let head = if crc32 {
                    test_support::bin_header32(ZDATA, &[0; 4])
                } else {
                    test_support::bin_header16(ZDATA, &[0; 4])
                };
                let events = dec.feed(&[head.as_slice(), wire.as_slice()].concat());
                let Some(Ev::Sub { data, end: got }) =
                    events.iter().rev().find(|e| matches!(e, Ev::Sub { .. }))
                else {
                    panic!("no subpacket decoded (crc32={crc32}, end={end:#x})");
                };
                assert_eq!(data, &payload);
                assert_eq!(*got, end);
            }
        }
    }

    #[test]
    fn a_corrupt_subpacket_yields_nothing() {
        let mut wire = test_support::subpacket16(b"hello", ZCRCW);
        // The wire's own last byte is the `ZCRCW` XON pad behind the
        // CRC; the corruption lands on the second CRC byte, escaped or
        // not.
        let last = wire.len() - 2;
        wire[last] ^= 0xff;
        let mut dec = Decoder::default();
        let head = test_support::bin_header16(ZDATA, &[0; 4]);
        let events = dec.feed(&[head.as_slice(), wire.as_slice()].concat());
        assert!(!events.iter().any(|e| matches!(e, Ev::Sub { .. })));
    }

    #[test]
    fn a_cancel_run_is_seen_whatever_the_state() {
        // Five raw CANs in the open.
        let mut dec = Decoder::default();
        let events = dec.feed(&[CAN; 5]);
        assert_eq!(events, vec![Ev::Cancel]);
        // The escaped form a sender inside a stream uses.
        let mut dec = Decoder::default();
        let head = test_support::bin_header16(ZDATA, &[0; 4]);
        let mut wire = head;
        wire.extend_from_slice(&[ZDLE, CAN, CAN, CAN, CAN]);
        let events = dec.feed(&wire);
        assert_eq!(events, vec![Ev::Cancel]);
    }

    #[test]
    fn frames_survive_garbage_between_them() {
        let junk = b"prompt text \r\n\x1b[31m";
        let wire = test_support::hex_header(ZRQINIT, &[0; 4]);
        let mut dec = Decoder::default();
        let events = dec.feed(&[junk.as_slice(), wire.as_slice()].concat());
        assert_eq!(
            events,
            vec![Ev::Header {
                ty: ZRQINIT,
                hdr: [0; 4]
            }]
        );
    }

    #[test]
    fn frames_survive_splitting_at_every_boundary() {
        let wire = test_support::subpacket16(b"payload bytes", ZCRCW);
        let head = test_support::bin_header16(ZDATA, &[0; 4]);
        let whole = [head.as_slice(), wire.as_slice()].concat();
        for cut in 0..whole.len() {
            let mut dec = Decoder::default();
            let mut events = dec.feed(&whole[..cut]);
            events.extend(dec.feed(&whole[cut..]));
            let sub = events.iter().filter_map(|e| match e {
                Ev::Sub { data, end } => Some((data, end)),
                _ => None,
            });
            let hit = sub
                .filter(|(d, _)| d.as_slice() == b"payload bytes")
                .count();
            assert_eq!(hit, 1, "cut at {cut}: {events:?} from {whole:?}");
        }
    }

    #[test]
    fn the_hunt_classifies_the_two_opening_headers() {
        let download = test_support::hex_header(ZRQINIT, &[0; 4]);
        let flags = CANFDX | CANOVIO | CANFC32;
        let upload = test_support::hex_header(ZRINIT, &[0, 0, 0, flags]);
        assert!(matches!(
            classify_header_start(&download),
            StartVerdict::Download
        ));
        assert!(matches!(
            classify_header_start(&upload),
            StartVerdict::Upload
        ));
        assert!(matches!(
            classify_header_start(&download[..10]),
            StartVerdict::NeedMore
        ));
        assert!(matches!(
            classify_header_start(b"**\x18Bzzzzzzzzzzzzzz"),
            StartVerdict::Garbage
        ));
        // A different header type is neither opener.
        let other = test_support::hex_header(ZFILE, &[0; 4]);
        assert!(matches!(
            classify_header_start(&other),
            StartVerdict::Garbage
        ));
    }

    #[test]
    fn the_file_offer_matches_the_lrzsz_layout() {
        let meta = zfile_meta_subpacket("report.txt", 13, 1, 1);
        let mut dec = Decoder::default();
        let mut wire = test_support::bin_header16(ZFILE, &[0, 0, 0, ZCBIN]);
        wire.extend_from_slice(&meta);
        let events = dec.feed(&wire);
        assert_eq!(
            events,
            vec![
                Ev::Header {
                    ty: ZFILE,
                    hdr: [0, 0, 0, ZCBIN]
                },
                Ev::Sub {
                    data: b"report.txt\x0013 0 0 0 1 1".to_vec(),
                    end: ZCRCW
                },
            ]
        );
    }

    #[test]
    fn a_sz_download_lands_the_file_and_says_goodbye() {
        let dir = scratch_dir("dl");
        let mut session = Session::new_receiver(7, dir.clone());
        let t = now();
        // sz opens; we answer with a hex ZRINIT advertising full duplex.
        let out = replies(&mut session, &test_support::hex_header(ZRQINIT, &[0; 4]), t);
        assert!(
            out.iter().any(|w| w.starts_with(SYNC_WORD)),
            "ZRINIT reply: {out:?}"
        );
        // The attention string, acknowledged with a ZACK.
        let mut wire = test_support::hex_header(ZSINIT, &[0; 4]);
        wire.extend_from_slice(&test_support::subpacket16(b"", ZCRCE));
        let out = replies(&mut session, &wire, t);
        assert!(!out.is_empty(), "ZACK for the attention string: {out:?}");
        // The offer: name, NUL, size 13.
        let mut wire = test_support::bin_header16(ZFILE, &[0, 0, 0, ZCBIN]);
        wire.extend_from_slice(&test_support::subpacket16(
            b"report.txt\x0013 0 0 0 1 1",
            ZCRCW,
        ));
        let out = replies(&mut session, &wire, t);
        assert!(
            out.iter().any(|w| w.starts_with(&[ZPAD, ZDLE, ZBIN])),
            "binary ZRPOS 0: {out:?}"
        );
        // The data, then the end of file at exactly 13 bytes.
        let mut wire = test_support::bin_header16(ZDATA, &[0, 0, 0, 0]);
        wire.extend_from_slice(&test_support::subpacket16(b"hello world!\n", ZCRCW));
        let out = replies(&mut session, &wire, t);
        assert!(!out.is_empty(), "ZACK 13: {out:?}");
        let out = replies(
            &mut session,
            &test_support::bin_header16(ZEOF, &[13, 0, 0, 0]),
            t,
        );
        assert!(
            out.iter().any(|w| w.starts_with(SYNC_WORD)),
            "re-arming ZRINIT: {out:?}"
        );
        // Nothing follows; sz says goodbye and we do too.
        let out = replies(&mut session, &test_support::hex_header(ZFIN, &[0; 4]), t);
        assert!(
            out.iter().any(|w| w.starts_with(SYNC_WORD)),
            "ZFIN reply: {out:?}"
        );
        let out = replies(&mut session, b"OO", t);
        assert!(out.is_empty(), "nothing left to say: {out:?}");
        let (status, message) = session.finished().expect("the session is over");
        assert!(matches!(status.phase, Phase::Done));
        assert_eq!(message, "1 file(s) received");
        assert_eq!(status.saved.len(), 1);
        assert_eq!(
            status.saved[0].file_name().unwrap().to_string_lossy(),
            "report.txt"
        );
        let content = std::fs::read(&status.saved[0]).unwrap();
        assert_eq!(content, b"hello world!\n");
        let _ = std::fs::remove_file(&status.saved[0]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Ten megabytes of the exact shape a real `sz` streams against us —
    /// CRC-32 subpackets, 1024 bytes each, `ZCRCG` so nothing is acked —
    /// arriving in ordinary 64 KiB batches. The point is the clock: the
    /// decode-to-disk path must keep up with a fast link, or every
    /// download feels like a modem.
    #[test]
    fn ten_megabytes_stream_at_wire_speed() {
        let dir = scratch_dir("speed");
        let mut session = Session::new_receiver(12, dir.clone());
        let t = now();
        let _ = replies(&mut session, &test_support::hex_header(ZRQINIT, &[0; 4]), t);
        let mut wire = test_support::bin_header32(ZSINIT, &[0; 4]);
        wire.extend_from_slice(&test_support::subpacket32(b"", ZCRCE));
        let out = replies(&mut session, &wire, t);
        assert!(!out.is_empty(), "ZACK for the attention string: {out:?}");
        let total = 10 * 1024 * 1024usize;
        let mut wire = test_support::bin_header32(ZFILE, &[0, 0, 0, ZCBIN]);
        wire.extend_from_slice(&test_support::subpacket32(
            format!("big.bin\x00{total} 0 0 0 1 1").as_bytes(),
            ZCRCW,
        ));
        let out = replies(&mut session, &wire, t);
        assert!(
            out.iter().any(|w| w.starts_with(&[ZPAD, ZDLE, ZBIN])),
            "binary ZRPOS 0: {out:?}"
        );

        // The stream: each 1024-byte subpacket carries one pseudo-random
        // pattern byte repeated, so the file can be checked afterwards
        // without holding a second copy of the payload... the wire itself
        // is what the sender would have put on the link.
        let block = 1024usize;
        let subpackets = total / block;
        let mut expected = Vec::with_capacity(total);
        let mut state = 0x1234_5678u32;
        let mut next = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 16) as u8
        };
        let started = Instant::now();
        let mut fed = 0usize;
        // One ZDATA header opens the stream; every block after it is a
        // `ZCRCG`/`ZCRCE` subpacket, exactly what lrzsz's `zsendfdata`
        // puts on the wire.
        let out = replies(
            &mut session,
            &test_support::bin_header32(ZDATA, &pos_hdr(0)),
            t,
        );
        assert!(out.is_empty(), "a ZDATA header draws no answer: {out:?}");
        for j in 0..subpackets {
            let fill = next();
            let mut chunk = vec![fill; block];
            expected.append(&mut chunk);
            let end = if j + 1 == subpackets { ZCRCE } else { ZCRCG };
            let wire = test_support::subpacket32(&expected[fed..fed + block], end);
            fed += block;
            let out = replies(&mut session, &wire, t);
            // `ZCRCG` draws no answer; only a stray `ZNAK` would show.
            assert!(
                out.iter().all(|w| !w.starts_with(&[ZPAD, ZDLE, ZBIN])),
                "nothing to answer while streaming: {out:?}"
            );
        }
        let elapsed = started.elapsed();
        let mbps = (total as f64 / elapsed.as_secs_f64()) / (1024.0 * 1024.0);
        eprintln!("10 MiB received in {elapsed:?} ({mbps:.1} MiB/s)");
        assert!(
            elapsed.as_millis() < 15_000,
            "the decode-to-disk path is the bottleneck: {elapsed:?}"
        );

        let out = replies(
            &mut session,
            &test_support::bin_header32(ZEOF, &pos_hdr(total as u64)),
            t,
        );
        assert!(
            out.iter().any(|w| w.starts_with(SYNC_WORD)),
            "re-arming ZRINIT: {out:?}"
        );
        let out = replies(&mut session, &test_support::hex_header(ZFIN, &[0; 4]), t);
        assert!(out.iter().any(|w| w.starts_with(SYNC_WORD)), "ZFIN reply");
        let _ = replies(&mut session, b"OO", t);
        let (status, message) = session.finished().expect("the session is over");
        assert!(matches!(status.phase, Phase::Done));
        assert_eq!(message, "1 file(s) received");
        let content = std::fs::read(&status.saved[0]).unwrap();
        assert_eq!(content.len(), total);
        assert!(content == expected, "every byte survived the round trip");
        let _ = std::fs::remove_file(&status.saved[0]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Three streamed CRC-32 blocks, the shape `sz` keeps up for a whole
    /// file: the parser must start every subpacket's length and CRC from
    /// zero, not carry the last one's bytes into the next.
    #[test]
    fn three_streamed_crc32_blocks_land_one_by_one() {
        let dir = scratch_dir("stream3");
        let mut session = Session::new_receiver(13, dir.clone());
        let t = now();
        let _ = replies(&mut session, &test_support::hex_header(ZRQINIT, &[0; 4]), t);
        let mut wire = test_support::bin_header32(ZFILE, &[0, 0, 0, ZCBIN]);
        wire.extend_from_slice(&test_support::subpacket32(b"s.bin\x0036 0 0 0 1 1", ZCRCW));
        let _ = replies(&mut session, &wire, t);
        let mut wire = test_support::bin_header32(ZDATA, &[0, 0, 0, 0]);
        wire.extend_from_slice(&test_support::subpacket32(&[b'a'; 12], ZCRCG));
        wire.extend_from_slice(&test_support::subpacket32(&[b'b'; 12], ZCRCG));
        wire.extend_from_slice(&test_support::subpacket32(&[b'c'; 12], ZCRCE));
        let out = replies(&mut session, &wire, t);
        assert!(out.is_empty(), "streaming blocks draw no answer: {out:?}");
        let out = replies(
            &mut session,
            &test_support::bin_header32(ZEOF, &[36, 0, 0, 0]),
            t,
        );
        assert!(
            out.iter().any(|w| w.starts_with(SYNC_WORD)),
            "ZEOF closes the file and re-arms, got {out:?}"
        );
        // sz says goodbye and we do too.
        let out = replies(&mut session, &test_support::hex_header(ZFIN, &[0; 4]), t);
        assert!(
            out.iter().any(|w| w.starts_with(SYNC_WORD)),
            "ZFIN reply: {out:?}"
        );
        let out = replies(&mut session, b"OO", t);
        assert!(out.is_empty(), "nothing left to say: {out:?}");
        let (status, message) = session.finished().expect("the session is over");
        assert!(matches!(status.phase, Phase::Done));
        assert_eq!(message, "1 file(s) received");
        let content = std::fs::read(&status.saved[0]).unwrap();
        let mut expected = vec![b'a'; 12];
        expected.extend_from_slice(&[b'b'; 12]);
        expected.extend_from_slice(&[b'c'; 12]);
        assert_eq!(content, expected);
        let _ = std::fs::remove_file(&status.saved[0]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_short_zeof_asks_for_the_missing_tail() {
        let dir = scratch_dir("short");
        let mut session = Session::new_receiver(0, dir.clone());
        let t = now();
        let _ = replies(&mut session, &test_support::hex_header(ZRQINIT, &[0; 4]), t);
        let mut wire = test_support::bin_header16(ZFILE, &[0, 0, 0, ZCBIN]);
        wire.extend_from_slice(&test_support::subpacket16(
            b"gone.txt\x00100 0 0 0 1 1",
            ZCRCW,
        ));
        let _ = replies(&mut session, &wire, t);
        let mut wire = test_support::bin_header16(ZDATA, &[0, 0, 0, 0]);
        wire.extend_from_slice(&test_support::subpacket16(b"partial", ZCRCW));
        let _ = replies(&mut session, &wire, t);
        // Seven of one hundred bytes; sz declares the end anyway.
        let out = replies(
            &mut session,
            &test_support::bin_header16(ZEOF, &[100, 0, 0, 0]),
            t,
        );
        assert!(
            out.iter()
                .any(|w| w.ends_with(&test_support::bin_header16(ZRPOS, &[7, 0, 0, 0]))),
            "ZRPOS 7: {out:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_rz_upload_sends_the_file_and_says_goodbye() {
        let dir = scratch_dir("ul");
        let file_path = dir.join("little.txt");
        std::fs::write(&file_path, b"payload").unwrap();
        let mut session = Session::new_sender(3);
        let flags = CANFDX | CANOVIO | CANFC32;
        // The receiver's opening word arrives before any files are chosen.
        let out = replies(
            &mut session,
            &test_support::hex_header(ZRINIT, &[0, 0, 0, flags]),
            now(),
        );
        assert!(out.is_empty(), "nothing goes out without files: {out:?}");
        let mut out = Emitted { writes: Vec::new() };
        session.offer_files(std::slice::from_ref(&file_path), now(), &mut out);
        assert!(
            out.writes
                .iter()
                .any(|w| w.starts_with(&[ZPAD, ZDLE, ZBIN])),
            "binary ZFILE offer: {:?}",
            out.writes
        );
        // The receiver picks the file up at offset zero.
        let out = replies(
            &mut session,
            &test_support::bin_header16(ZRPOS, &[0, 0, 0, 0]),
            now(),
        );
        // One stream: ZDATA, the payload behind a ZCRCE, then ZEOF at 7.
        let flat: Vec<u8> = out.into_iter().flatten().collect();
        assert!(
            flat.starts_with(&test_support::bin_header16(ZDATA, &[0, 0, 0, 0])),
            "ZDATA header first: {:02x?}",
            flat
        );
        assert!(
            flat.ends_with(&test_support::bin_header16(ZEOF, &[7, 0, 0, 0])),
            "ZEOF 7 last: {:02x?}",
            flat
        );
        assert!(
            flat.windows(7).any(|w| w == &b"payload"[..]),
            "the payload rides between the headers: {:02x?}",
            flat
        );
        // The receiver kept it and re-arms; there is no next file.
        let out = replies(
            &mut session,
            &test_support::hex_header(ZRINIT, &[0, 0, 0, flags]),
            now(),
        );
        assert!(
            out.iter().any(|w| w.starts_with(SYNC_WORD)),
            "ZFIN: {out:?}"
        );
        let out = replies(
            &mut session,
            &test_support::hex_header(ZFIN, &[0; 4]),
            now(),
        );
        assert_eq!(out, vec![b"OO".to_vec()]);
        let (status, message) = session.finished().unwrap();
        assert!(matches!(status.phase, Phase::Done));
        assert_eq!(message, "1 file(s) sent");
        let _ = std::fs::remove_file(&file_path);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn deadlines_end_a_silent_session() {
        let start = now();
        let later = start + Duration::from_secs(120);
        let dir = scratch_dir("t");
        let mut receiver = Session::new_receiver(0, dir.clone());
        let mut out = Emitted { writes: Vec::new() };
        receiver.tick(later, &mut out);
        assert!(matches!(receiver.status().phase, Phase::Failed));
        assert!(
            out.writes.contains(&CANCEL_RUN_BYTES.to_vec()),
            "the peer is silenced: {out:?}"
        );
        let mut sender = Session::new_sender(0);
        let mut out = Emitted { writes: Vec::new() };
        sender.tick(later, &mut out);
        assert!(matches!(sender.status().phase, Phase::Failed));
        assert_eq!(sender.finished().unwrap().1, "no files were chosen to send");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
