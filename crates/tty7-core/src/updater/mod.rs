//! Release-download plumbing for 7shell's own auto-updater.
//!
//! `outcome` is the record the updater helper leaves for the next GUI launch,
//! `checksums` verifies a downloaded release asset against the release's
//! sha256 manifest, `proxy` resolves the effective HTTP(S)/SOCKS proxy, and
//! `download` is the HTTPS fetcher both run through. `downloader` gates the
//! parts that link a TLS stack: the static musl `tty7-server` — the binary
//! these once fetched for remote machines — never links one.

pub mod checksums;
pub mod outcome;

#[cfg(feature = "downloader")]
pub mod download;
#[cfg(feature = "downloader")]
pub mod proxy;

#[cfg(feature = "downloader")]
pub trait AssetFetcher: Send + Sync {
    fn get(&self, url: &str) -> Result<Vec<u8>, String>;

    fn get_with_progress(
        &self,
        url: &str,
        on_progress: &dyn Fn(u64, Option<u64>),
    ) -> Result<Vec<u8>, String> {
        let _ = on_progress;
        self.get(url)
    }
}
