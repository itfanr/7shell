use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use crate::daemon::control::{
    ControlClient, ControlEvent, ControlHello, ControlHelloOk, ControlRequest, EventSink,
    KEEPALIVE_DEAD_AFTER, KEEPALIVE_IDLE_BEFORE_PING,
    KEEPALIVE_PING_INTERVAL, LinkShutdown, ReplyOk,
};
use crate::host::{
    ContentLimits, ContentQuery, ContentResults, Entry, Host, HostId, Meta, SearchHit,
    SharedHost, ShellInventory, WatchHandle, WatchSub,
};

pub struct RemoteHost {
    id: HostId,
    client: Arc<ControlClient>,
    separator: char,
    watches: Arc<WatchRegistry>,
}

impl RemoteHost {
    pub fn connect<R, W>(
        r: R,
        w: W,
        connection_key: &str,
        hello: &ControlHello,
    ) -> io::Result<Arc<RemoteHost>>
    where
        R: Read + Send + 'static,
        W: Write + Send + 'static,
    {
        Self::connect_with(r, w, None, connection_key, hello)
    }

    pub fn over_tcp(
        sock: std::net::TcpStream,
        connection_key: &str,
        hello: &ControlHello,
    ) -> io::Result<Arc<RemoteHost>> {
        let r = sock.try_clone()?;
        let closer: Arc<dyn LinkShutdown> = Arc::new(sock.try_clone()?);
        Self::connect_with(r, sock, Some(closer), connection_key, hello)
    }

    #[cfg(unix)]
    pub fn over_unix(
        sock: std::os::unix::net::UnixStream,
        connection_key: &str,
        hello: &ControlHello,
    ) -> io::Result<Arc<RemoteHost>> {
        let r = sock.try_clone()?;
        let closer: Arc<dyn LinkShutdown> = Arc::new(sock.try_clone()?);
        Self::connect_with(r, sock, Some(closer), connection_key, hello)
    }

    pub fn connect_with<R, W>(
        r: R,
        w: W,
        shutdown: Option<Arc<dyn LinkShutdown>>,
        connection_key: &str,
        hello: &ControlHello,
    ) -> io::Result<Arc<RemoteHost>>
    where
        R: Read + Send + 'static,
        W: Write + Send + 'static,
    {
        let watches = Arc::new(WatchRegistry::default());
        let sink_watches = Arc::clone(&watches);
        let id = HostId::from_connection_key(connection_key);
        let sink: EventSink = Box::new(move |event| match event {
            ControlEvent::Watch { .. } | ControlEvent::WatchOverflow { .. } => {
                sink_watches.dispatch(event);
            }
            other => crate::daemon::control::observe_event(id, other),
        });

        let client = Arc::new(ControlClient::connect_with(r, w, shutdown, hello, sink)?);
        let separator = client.hello().separator;
        let host = Arc::new(RemoteHost {
            id,
            client: Arc::clone(&client),
            separator,
            watches,
        });
        spawn_keepalive(Arc::downgrade(&client));
        Ok(host)
    }

    pub fn peer(&self) -> &ControlHelloOk {
        self.client.hello()
    }

    pub fn home(&self) -> PathBuf {
        PathBuf::from(&self.client.hello().home)
    }

    pub fn client(&self) -> &Arc<ControlClient> {
        &self.client
    }

    pub fn into_shared(self: Arc<Self>) -> SharedHost {
        self
    }

    fn call(&self, req: ControlRequest) -> io::Result<ReplyOk> {
        self.client.call(req)
    }
}

fn wire_path(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

fn wire_paths(paths: &[PathBuf]) -> Vec<String> {
    paths.iter().map(|p| wire_path(p)).collect()
}

fn wrong_shape(expected: &str, got: &ReplyOk) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("control peer answered with {got:?} where {expected} was required"),
    )
}

impl Host for RemoteHost {
    fn id(&self) -> HostId {
        self.id
    }

    fn separator(&self) -> char {
        self.separator
    }

    fn is_absolute(&self, p: &Path) -> bool {
        let s = p.to_string_lossy();
        if self.separator == '\\' {
            let mut c = s.chars();
            let drive = matches!(
                (c.next(), c.next(), c.next()),
                (Some(a), Some(':'), Some('\\' | '/')) if a.is_ascii_alphabetic()
            );
            drive || s.starts_with("\\\\") || s.starts_with('\\') || s.starts_with('/')
        } else {
            s.starts_with('/')
        }
    }

    fn read_dir(&self, dir: &Path, root: Option<&Path>) -> io::Result<Vec<Entry>> {
        match self.call(ControlRequest::ReadDir {
            dir: wire_path(dir),
            root: root.map(wire_path),
        })? {
            ReplyOk::Entries(e) => Ok(e),
            other => Err(wrong_shape("a directory listing", &other)),
        }
    }

    fn stat(&self, p: &Path) -> io::Result<Meta> {
        match self.call(ControlRequest::Stat { path: wire_path(p) })? {
            ReplyOk::Meta(m) => Ok(m),
            other => Err(wrong_shape("file metadata", &other)),
        }
    }

    fn exists(&self, p: &Path) -> bool {
        matches!(
            self.call(ControlRequest::Exists { path: wire_path(p) }),
            Ok(ReplyOk::Bool(true))
        )
    }

    fn read_file(&self, p: &Path, max_bytes: u64) -> io::Result<Vec<u8>> {
        let got = self.client.call_full(
            ControlRequest::ReadFile {
                path: wire_path(p),
                max_bytes,
            },
            &[],
        )?;
        match got.reply {
            ReplyOk::FileMeta { .. } => Ok(got.blob),
            other => Err(wrong_shape("file contents", &other)),
        }
    }

    fn canonicalize(&self, p: &Path) -> io::Result<PathBuf> {
        match self.call(ControlRequest::Canonicalize { path: wire_path(p) })? {
            ReplyOk::Path(s) => Ok(PathBuf::from(s)),
            other => Err(wrong_shape("a canonical path", &other)),
        }
    }

    fn search(
        &self,
        roots: &[PathBuf],
        query: &str,
        limit: usize,
        max_dirs: usize,
        show_hidden: bool,
    ) -> io::Result<Vec<SearchHit>> {
        match self.call(ControlRequest::Search {
            roots: wire_paths(roots),
            query: query.to_string(),
            limit: limit as u64,
            max_dirs: max_dirs as u64,
            show_hidden,
        })? {
            ReplyOk::Hits(h) => Ok(h),
            other => Err(wrong_shape("search hits", &other)),
        }
    }

    /// Asked only of a peer that announces [`feature::CONTENT_SEARCH`]: one
    /// that predates the request cannot decode it, and a frame it cannot
    /// decode takes the whole link down. Such a peer answers `Unsupported`
    /// here without a byte on the wire, which the panel words as "update the
    /// server" rather than as a search that found nothing.
    ///
    /// [`feature::CONTENT_SEARCH`]: crate::daemon::control::feature::CONTENT_SEARCH
    fn search_content(
        &self,
        roots: &[PathBuf],
        query: &ContentQuery,
        limits: &ContentLimits,
    ) -> io::Result<ContentResults> {
        if !self
            .peer()
            .has_feature(crate::daemon::control::feature::CONTENT_SEARCH)
        {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                format!(
                    "the tty7-server on this host (build {}) cannot search file contents",
                    self.peer().build
                ),
            ));
        }
        match self.call(ControlRequest::SearchContent {
            roots: wire_paths(roots),
            query: query.clone(),
            limits: *limits,
        })? {
            ReplyOk::ContentHits(found) => Ok(found),
            other => Err(wrong_shape("content search results", &other)),
        }
    }

    fn write_file(&self, p: &Path, bytes: &[u8]) -> io::Result<Meta> {
        match self
            .client
            .call_with_blob(ControlRequest::WriteFile { path: wire_path(p) }, bytes)?
        {
            ReplyOk::Meta(m) => Ok(m),
            other => Err(wrong_shape("the written file's metadata", &other)),
        }
    }

    fn create_file_new(&self, p: &Path) -> io::Result<()> {
        self.expect_unit(ControlRequest::CreateFileNew { path: wire_path(p) })
    }

    fn create_dir(&self, p: &Path, recursive: bool) -> io::Result<()> {
        self.expect_unit(ControlRequest::CreateDir {
            path: wire_path(p),
            recursive,
        })
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.expect_unit(ControlRequest::Rename {
            from: wire_path(from),
            to: wire_path(to),
        })
    }

    fn link_rtt(&self) -> Option<std::time::Duration> {
        // A ping of our own rather than whatever the keepalive last left
        // behind: that one only fires on an idle link, and a link being polled
        // for this is by definition not idle, so its number would age out of
        // date exactly while someone is watching it.
        if self.client.is_connected()
            && let Err(e) = self.client.ping()
        {
            // The last good measurement below still stands. A link that has
            // just gone down reports the distance it had while it was up,
            // which is better than a blank until something notices it is gone.
            log::debug!("could not ping {:?}: {e}", self.id);
        }
        self.client.last_rtt()
    }

    /// The peer owns these panes' PTYs, so it is the one that can walk their
    /// process trees. A peer that does not announce the feature is not asked:
    /// it would answer `Err` and the caller cannot tell that apart from a pane
    /// serving nothing.
    fn pane_procs(&self, pane_id: u64) -> Option<crate::daemon::protocol::PaneProcs> {
        if !self
            .peer()
            .has_feature(crate::daemon::control::feature::PANE_PROCS)
        {
            return None;
        }
        match self.call(ControlRequest::PaneProcs { pane_id }) {
            Ok(ReplyOk::PaneProcs(procs)) => Some(procs),
            Ok(other) => {
                log::warn!("PaneProcs answered with {other:?}");
                None
            }
            Err(e) => {
                log::debug!("could not read pane {pane_id}'s processes: {e}");
                None
            }
        }
    }

    fn remove(&self, p: &Path, recursive: bool) -> io::Result<()> {
        self.expect_unit(ControlRequest::Remove {
            path: wire_path(p),
            recursive,
        })
    }

    fn repo_root(&self, p: &Path) -> io::Result<Option<PathBuf>> {
        match self.call(ControlRequest::RepoRoot { path: wire_path(p) })? {
            ReplyOk::OptPath(s) => Ok(s.map(PathBuf::from)),
            other => Err(wrong_shape("a repository root", &other)),
        }
    }

    fn shells(&self) -> io::Result<ShellInventory> {
        match self.call(ControlRequest::Shells)? {
            ReplyOk::Shells(inv) => Ok(inv),
            other => Err(wrong_shape("a shell inventory", &other)),
        }
    }

    fn watch(&self, dirs: &[PathBuf]) -> io::Result<WatchSub> {
        let id = match self.call(ControlRequest::WatchOpen {
            dirs: wire_paths(dirs),
        })? {
            ReplyOk::WatchId(id) => id,
            other => return Err(wrong_shape("a watch id", &other)),
        };

        let (tx, rx) = smol::channel::unbounded();
        self.watches.insert(id, tx, dirs.to_vec());

        Ok(WatchSub::new(
            rx,
            Box::new(RemoteWatch {
                id,
                client: Arc::clone(&self.client),
                watches: Arc::clone(&self.watches),
            }),
        ))
    }

    fn is_connected(&self) -> bool {
        self.client.is_connected()
    }
}

impl RemoteHost {
    fn expect_unit(&self, req: ControlRequest) -> io::Result<()> {
        match self.call(req)? {
            ReplyOk::Unit => Ok(()),
            other => Err(wrong_shape("an acknowledgement", &other)),
        }
    }
}

impl std::fmt::Debug for RemoteHost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RemoteHost")
            .field("id", &self.id)
            .field("separator", &self.separator)
            .field("connected", &self.is_connected())
            .finish()
    }
}

#[derive(Default)]
struct WatchRegistry {
    subs: Mutex<HashMap<u64, WatchEntry>>,
}

struct WatchEntry {
    tx: smol::channel::Sender<Vec<PathBuf>>,
    dirs: Vec<PathBuf>,
}

impl WatchRegistry {
    fn insert(&self, id: u64, tx: smol::channel::Sender<Vec<PathBuf>>, dirs: Vec<PathBuf>) {
        if let Ok(mut subs) = self.subs.lock() {
            subs.insert(id, WatchEntry { tx, dirs });
        }
    }

    fn set_dirs(&self, id: u64, dirs: Vec<PathBuf>) {
        if let Ok(mut subs) = self.subs.lock()
            && let Some(entry) = subs.get_mut(&id)
        {
            entry.dirs = dirs;
        }
    }

    fn remove(&self, id: u64) {
        if let Ok(mut subs) = self.subs.lock() {
            subs.remove(&id);
        }
    }

    fn dispatch(&self, event: ControlEvent) {
        let (id, paths) = match event {
            ControlEvent::Watch { id, paths } => {
                (id, paths.into_iter().map(PathBuf::from).collect::<Vec<_>>())
            }
            ControlEvent::WatchOverflow { id } => {
                let dirs = self
                    .subs
                    .lock()
                    .ok()
                    .and_then(|s| s.get(&id).map(|e| e.dirs.clone()))
                    .unwrap_or_default();
                (id, dirs)
            }
            other => {
                log::trace!("control event not routed by RemoteHost: {other:?}");
                return;
            }
        };

        if paths.is_empty() {
            return;
        }
        let Ok(subs) = self.subs.lock() else { return };
        if let Some(entry) = subs.get(&id) {
            let _ = entry.tx.try_send(paths);
        }
    }
}

struct RemoteWatch {
    id: u64,
    client: Arc<ControlClient>,
    watches: Arc<WatchRegistry>,
}

impl WatchHandle for RemoteWatch {
    fn set_dirs(&self, dirs: &[PathBuf]) -> io::Result<()> {
        match self.client.call(ControlRequest::WatchSet {
            id: self.id,
            dirs: wire_paths(dirs),
        })? {
            ReplyOk::Unit => {
                self.watches.set_dirs(self.id, dirs.to_vec());
                Ok(())
            }
            other => Err(wrong_shape("an acknowledgement", &other)),
        }
    }
}

impl Drop for RemoteWatch {
    fn drop(&mut self) {
        self.watches.remove(self.id);
        // Posted, not called: the last handle is often let go on the UI
        // thread — a watcher whose repository changed, an open that landed
        // after its subscription moved on — and waiting there for the peer's
        // acknowledgement froze every window for a round trip each time.
        if self.client.is_connected() {
            let _ = self.client.post(ControlRequest::WatchClose { id: self.id });
        }
    }
}

fn spawn_keepalive(client: Weak<ControlClient>) {
    let _ = std::thread::Builder::new()
        .name("tty7-control-keepalive".into())
        .spawn(move || {
            let mut last_ping = Instant::now();
            loop {
                std::thread::sleep(Duration::from_secs(1));
                let Some(client) = client.upgrade() else {
                    return;
                };
                if !client.is_connected() {
                    return;
                }
                let idle = client.idle_for();
                if idle >= KEEPALIVE_DEAD_AFTER {
                    log::warn!("control link silent for {idle:?}; treating it as dead",);
                    client.close();
                    return;
                }
                if idle >= KEEPALIVE_IDLE_BEFORE_PING
                    && last_ping.elapsed() >= KEEPALIVE_PING_INTERVAL
                {
                    last_ping = Instant::now();
                    if let Err(e) = client.ping() {
                        log::debug!("control keepalive ping failed: {e}");
                    }
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::daemon::control::{
        ControlClientMsg, ControlReply, ControlServerMsg, MTime, WireError, WireErrorKind,
    };
    use std::net::{TcpListener, TcpStream};
    use std::sync::atomic::Ordering;
    use std::sync::mpsc;
    use std::thread;

    fn hello_ok(separator: char) -> ControlHelloOk {
        ControlHelloOk {
            control_version: crate::daemon::control::CONTROL_VERSION,
            protocol_version: crate::daemon::protocol::PROTOCOL_VERSION,
            build: "test".into(),
            separator,
            home: "/home/me".into(),
            features: vec![
                crate::daemon::control::feature::CONTROL.into(),
                crate::daemon::control::feature::HOST_RPC.into(),
            ],
            instance: "test-instance".into(),
        }
    }

    fn meta() -> Meta {
        Meta {
            is_dir: false,
            is_symlink: false,
            len: 12,
            mtime: Some(MTime {
                secs: 1_769_000_000,
                nanos: 7,
            }),
            readonly: false,
        }
    }

    fn host_with_peer<F>(
        separator: char,
        answer: F,
    ) -> (Arc<RemoteHost>, mpsc::Receiver<ControlRequest>)
    where
        F: Fn(&ControlRequest) -> Option<(ControlReply, Vec<u8>)> + Send + 'static,
    {
        host_with_peer_announcing(separator, &[], answer)
    }

    /// [`host_with_peer`], with a peer whose hello names `extra` features on
    /// top of the two every control peer has.
    fn host_with_peer_announcing<F>(
        separator: char,
        extra: &[&str],
        answer: F,
    ) -> (Arc<RemoteHost>, mpsc::Receiver<ControlRequest>)
    where
        F: Fn(&ControlRequest) -> Option<(ControlReply, Vec<u8>)> + Send + 'static,
    {
        let mut hello = hello_ok(separator);
        hello.features.extend(extra.iter().map(|f| f.to_string()));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let (seen_tx, seen_rx) = mpsc::channel();
        thread::spawn(move || {
            let (mut sock, _) = listener.accept().unwrap();
            match ControlClientMsg::read(&mut sock).unwrap() {
                ControlClientMsg::Hello(_) => {}
                other => panic!("expected Hello, got {other:?}"),
            }
            ControlServerMsg::HelloOk(hello).encode(&mut sock).unwrap();
            sock.flush().unwrap();
            loop {
                let (req_id, req) = match ControlClientMsg::read(&mut sock) {
                    Ok(ControlClientMsg::Request { req_id, req }) => (req_id, req),
                    Ok(ControlClientMsg::RequestBlob { req_id, req, blob }) => {
                        let _ = blob;
                        (req_id, req)
                    }
                    _ => return,
                };
                let reply = answer(&req);
                seen_tx.send(req).unwrap();
                match reply {
                    Some((reply, blob)) if blob.is_empty() => {
                        ControlServerMsg::Response { req_id, reply }
                            .encode(&mut sock)
                            .unwrap();
                    }
                    Some((reply, blob)) => {
                        ControlServerMsg::ResponseBlob {
                            req_id,
                            reply,
                            blob,
                        }
                        .encode(&mut sock)
                        .unwrap();
                    }
                    None => return,
                }
                sock.flush().unwrap();
            }
        });

        let sock = TcpStream::connect(addr).unwrap();
        let host = RemoteHost::over_tcp(
            sock,
            "ssh-alias:testbox",
            &ControlHello::host_rpc("tok", "laptop"),
        )
        .unwrap();
        (host, seen_rx)
    }

    #[test]
    fn link_rtt_pings_and_reports_what_came_back() {
        let (host, seen) = host_with_peer('/', |req| match req {
            ControlRequest::Ping => Some((ControlReply::Ok(ReplyOk::Pong), vec![])),
            other => panic!("unexpected request {other:?}"),
        });

        assert!(
            host.link_rtt().is_some(),
            "a ping that came back is a measurement"
        );
        assert_eq!(seen.recv().unwrap(), ControlRequest::Ping);
        assert_eq!(
            seen.try_recv().ok(),
            None,
            "one row is worth one round trip and no more"
        );
    }

    /// The latency row must mean the distance to the peer, not how long the
    /// peer spent on whatever was asked of it. Timing every call would put a
    /// `ReadFile` of a large file on that row and
    /// read as a network gone seconds slow.
    #[test]
    fn only_a_ping_is_timed() {
        let (host, _seen) = host_with_peer('/', |req| match req {
            ControlRequest::Ping => Some((ControlReply::Ok(ReplyOk::Pong), vec![])),
            ControlRequest::Exists { .. } => Some((ControlReply::Ok(ReplyOk::Bool(true)), vec![])),
            other => panic!("unexpected request {other:?}"),
        });

        assert_eq!(
            host.client().last_rtt(),
            None,
            "a link nothing has pinged has no measurement to report"
        );
        assert!(host.exists(Path::new("/etc/hosts")));
        assert_eq!(
            host.client().last_rtt(),
            None,
            "an ordinary call measures the peer's work, so it leaves the link's latency alone"
        );
        host.client().ping().unwrap();
        assert!(host.client().last_rtt().is_some());
    }

    /// A link that has just gone down keeps the distance it had while it was
    /// up. Blanking the row on the first failed ping would take the number
    /// away at exactly the moment someone is looking at it to work out why the
    /// pane has stopped responding.
    #[test]
    fn a_link_that_goes_down_keeps_its_last_measurement() {
        let served = std::sync::atomic::AtomicBool::new(true);
        let (host, _seen) = host_with_peer('/', move |req| match req {
            ControlRequest::Ping => match served.swap(false, Ordering::Relaxed) {
                true => Some((ControlReply::Ok(ReplyOk::Pong), vec![])),
                // Hanging up rather than answering, which is what a peer whose
                // machine went away looks like from here.
                false => None,
            },
            other => panic!("unexpected request {other:?}"),
        });

        let measured = host.link_rtt().expect("the first ping came back");
        assert_eq!(host.link_rtt(), Some(measured));
        assert!(!host.is_connected(), "the second ping took the link down");
        assert_eq!(host.link_rtt(), Some(measured));
    }

    #[test]
    fn shells_come_from_the_peer() {
        let (host, seen) = host_with_peer('/', |req| match req {
            ControlRequest::Shells => Some((
                ControlReply::Ok(ReplyOk::Shells(crate::core::shells::ShellInventory {
                    shells: vec![crate::core::shells::DetectedShell {
                        label: "zsh".into(),
                        program: "/usr/bin/zsh".into(),
                        args: vec!["--no-rcs".into()],
                        args_are_tty7_defaults: false,
                        user_authored: false,
                    }],
                    default_name: "zsh".into(),
                })),
                vec![],
            )),
            other => panic!("unexpected request {other:?}"),
        });

        let inv = host.shells().unwrap();
        assert_eq!(seen.recv().unwrap(), ControlRequest::Shells);
        assert_eq!(inv.default_name, "zsh");
        assert_eq!(inv.shells[0].program, "/usr/bin/zsh");
        assert_eq!(inv.shells[0].args, ["--no-rcs"]);
        assert!(!inv.shells[0].args_are_tty7_defaults);
    }

    #[test]
    fn path_arithmetic_follows_the_peer_not_the_client() {
        let (host, _seen) =
            host_with_peer('/', |_| Some((ControlReply::Ok(ReplyOk::Unit), vec![])));
        let host: &dyn Host = host.as_ref();

        assert_eq!(host.separator(), '/');
        assert_eq!(
            host.join(Path::new("/home/me"), "src"),
            PathBuf::from("/home/me/src"),
            "joins with the remote's separator on every client platform"
        );
        assert!(
            host.is_absolute(Path::new("/home/me")),
            "a POSIX remote path is absolute even where std::path disagrees"
        );
        assert!(!host.is_absolute(Path::new("home/me")));
        assert!(!host.is_absolute(Path::new("C:/home")));
    }

    #[test]
    fn a_windows_peer_gets_windows_path_semantics() {
        let (host, _seen) =
            host_with_peer('\\', |_| Some((ControlReply::Ok(ReplyOk::Unit), vec![])));
        let host: &dyn Host = host.as_ref();

        assert_eq!(host.separator(), '\\');
        assert_eq!(
            host.join(Path::new("C:\\src"), "main.rs"),
            PathBuf::from("C:\\src\\main.rs")
        );
        assert!(host.is_absolute(Path::new("C:\\src")));
        assert!(host.is_absolute(Path::new("\\\\server\\share")));
        assert!(!host.is_absolute(Path::new("src\\main.rs")));
    }

    #[test]
    fn read_methods_map_to_one_request_each() {
        let (host, seen) = host_with_peer('/', |req| {
            let reply = match req {
                ControlRequest::ReadDir { .. } => ReplyOk::Entries(vec![Entry {
                    name: "src".into(),
                    is_dir: true,
                    is_symlink: false,
                    ignored: false,
                }]),
                ControlRequest::Stat { .. } => ReplyOk::Meta(meta()),
                ControlRequest::Exists { .. } => ReplyOk::Bool(true),
                ControlRequest::Canonicalize { .. } => ReplyOk::Path("/real".into()),
                ControlRequest::RepoRoot { .. } => ReplyOk::OptPath(Some("/repo".into())),
                ControlRequest::Search { .. } => ReplyOk::Hits(vec![]),
                other => panic!("unexpected request {other:?}"),
            };
            Some((ControlReply::Ok(reply), vec![]))
        });
        let h: &dyn Host = host.as_ref();

        assert_eq!(
            h.read_dir(Path::new("/p"), Some(Path::new("/")))
                .unwrap()
                .len(),
            1
        );
        assert_eq!(h.stat(Path::new("/f")).unwrap(), meta());
        assert!(h.exists(Path::new("/f")));
        assert_eq!(
            h.canonicalize(Path::new("/a/../b")).unwrap(),
            PathBuf::from("/real")
        );
        assert_eq!(
            h.repo_root(Path::new("/p/deep")).unwrap(),
            Some(PathBuf::from("/repo"))
        );
        assert!(
            h.search(&[PathBuf::from("/p")], "q", 10, 100, false)
                .unwrap()
                .is_empty()
        );

        let sent: Vec<_> = (0..6).map(|_| seen.recv().unwrap()).collect();
        assert!(matches!(sent[0], ControlRequest::ReadDir { .. }));
        assert!(matches!(sent[1], ControlRequest::Stat { .. }));
        assert!(matches!(sent[2], ControlRequest::Exists { .. }));
        assert!(matches!(sent[3], ControlRequest::Canonicalize { .. }));
        assert!(matches!(sent[4], ControlRequest::RepoRoot { .. }));
        assert!(matches!(sent[5], ControlRequest::Search { .. }));
    }

    #[test]
    fn mutations_are_a_single_request_with_no_probe() {
        let (host, seen) = host_with_peer('/', |req| {
            let reply = match req {
                ControlRequest::Rename { .. } => ControlReply::Err(WireError::new(
                    WireErrorKind::AlreadyExists,
                    "/b already exists",
                )),
                _ => ControlReply::Ok(ReplyOk::Unit),
            };
            Some((reply, vec![]))
        });
        let h: &dyn Host = host.as_ref();

        h.create_file_new(Path::new("/new")).unwrap();
        h.create_dir(Path::new("/a/b"), true).unwrap();
        h.remove(Path::new("/gone"), false).unwrap();
        let e = h.rename(Path::new("/a"), Path::new("/b")).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::AlreadyExists);
        assert!(e.to_string().contains("/b already exists"));

        let sent: Vec<_> = (0..4).map(|_| seen.recv().unwrap()).collect();
        assert!(matches!(sent[0], ControlRequest::CreateFileNew { .. }));
        assert!(matches!(
            sent[1],
            ControlRequest::CreateDir {
                recursive: true,
                ..
            }
        ));
        assert!(matches!(sent[2], ControlRequest::Remove { .. }));
        assert!(matches!(sent[3], ControlRequest::Rename { .. }));
        assert_eq!(seen.try_recv().ok(), None, "no probing round trips");
    }

    #[test]
    fn file_contents_ride_the_blob_in_both_directions() {
        let content: Vec<u8> = (0..=255u8).cycle().take(70_000).collect();
        let served = content.clone();
        let (host, _seen) = host_with_peer('/', move |req| match req {
            ControlRequest::ReadFile { .. } => Some((
                ControlReply::Ok(ReplyOk::FileMeta { meta: meta() }),
                served.clone(),
            )),
            ControlRequest::WriteFile { .. } => {
                Some((ControlReply::Ok(ReplyOk::Meta(meta())), vec![]))
            }
            other => panic!("unexpected request {other:?}"),
        });
        let h: &dyn Host = host.as_ref();

        assert_eq!(h.read_file(Path::new("/f"), u64::MAX).unwrap(), content);
        h.write_file(Path::new("/f"), &content).unwrap();
    }

    #[test]
    fn read_file_over_the_limit_fails_without_transferring() {
        let (host, _seen) = host_with_peer('/', |_| {
            Some((
                ControlReply::Err(WireError::new(
                    WireErrorKind::FileTooLarge,
                    "/big is 900 MB, over the 10 MB limit",
                )),
                vec![],
            ))
        });
        let e = host
            .read_file(Path::new("/big"), 10 * 1024 * 1024)
            .unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::FileTooLarge);
        assert!(e.to_string().contains("900 MB"));
    }

    #[test]
    fn the_host_id_is_derived_from_the_connection_and_is_stable() {
        let (a, _sa) = host_with_peer('/', |_| Some((ControlReply::Ok(ReplyOk::Unit), vec![])));
        let (b, _sb) = host_with_peer('/', |_| Some((ControlReply::Ok(ReplyOk::Unit), vec![])));
        assert_eq!(a.id(), b.id(), "same connection key, same id");
        assert_eq!(a.id(), a.id());
        assert_ne!(a.id(), HostId::LOCAL, "a remote host is never the local id");
        assert_eq!(a.id(), HostId::from_connection_key("ssh-alias:testbox"));
    }

    #[test]
    fn watch_events_reach_the_subscription() {
        let (host, seen) = host_with_peer('/', |req| match req {
            ControlRequest::WatchOpen { .. } => {
                Some((ControlReply::Ok(ReplyOk::WatchId(7)), vec![]))
            }
            ControlRequest::WatchSet { .. } | ControlRequest::WatchClose { .. } => {
                Some((ControlReply::Ok(ReplyOk::Unit), vec![]))
            }
            other => panic!("unexpected request {other:?}"),
        });

        let sub = host.watch(&[PathBuf::from("/p")]).unwrap();
        assert!(matches!(
            seen.recv().unwrap(),
            ControlRequest::WatchOpen { .. }
        ));

        host.watches.dispatch(ControlEvent::Watch {
            id: 7,
            paths: vec!["/p/a".into(), "/p/b".into()],
        });
        assert_eq!(
            sub.events().recv_blocking().unwrap(),
            vec![PathBuf::from("/p/a"), PathBuf::from("/p/b")]
        );

        host.watches.dispatch(ControlEvent::Watch {
            id: 999,
            paths: vec!["/elsewhere".into()],
        });
        assert!(sub.events().is_empty());

        sub.set_dirs(&[PathBuf::from("/p"), PathBuf::from("/q")])
            .unwrap();
        assert!(matches!(
            seen.recv().unwrap(),
            ControlRequest::WatchSet { .. }
        ));

        host.watches.dispatch(ControlEvent::WatchOverflow { id: 7 });
        assert_eq!(
            sub.events().recv_blocking().unwrap(),
            vec![PathBuf::from("/p"), PathBuf::from("/q")],
            "overflow must name the updated set, not the one watch() opened with"
        );
    }

    #[test]
    fn dropping_the_subscription_closes_it_on_the_server() {
        let (host, seen) = host_with_peer('/', |req| match req {
            ControlRequest::WatchOpen { .. } => {
                Some((ControlReply::Ok(ReplyOk::WatchId(4)), vec![]))
            }
            _ => Some((ControlReply::Ok(ReplyOk::Unit), vec![])),
        });

        let sub = host.watch(&[PathBuf::from("/p")]).unwrap();
        assert!(matches!(
            seen.recv().unwrap(),
            ControlRequest::WatchOpen { .. }
        ));
        drop(sub);
        match seen.recv().unwrap() {
            ControlRequest::WatchClose { id } => assert_eq!(id, 4),
            other => panic!("expected WatchClose, got {other:?}"),
        }
    }

    #[test]
    fn a_dead_link_reports_disconnected() {
        let (host, _seen) = host_with_peer('/', |_| None);
        let h: &dyn Host = host.as_ref();
        assert!(h.is_connected());
        let e = h.stat(Path::new("/f")).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::ConnectionReset);
        assert!(!h.is_connected());
    }

    #[test]
    fn a_reply_of_the_wrong_shape_is_invalid_data() {
        let (host, _seen) =
            host_with_peer('/', |_| Some((ControlReply::Ok(ReplyOk::Pong), vec![])));
        let e = host.stat(Path::new("/f")).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::InvalidData);
        assert!(e.to_string().contains("Pong"));
    }

    #[test]
    fn remote_host_is_object_safe() {
        let (host, _seen) =
            host_with_peer('/', |_| Some((ControlReply::Ok(ReplyOk::Unit), vec![])));
        let shared: SharedHost = host.into_shared();
        assert_eq!(shared.separator(), '/');
    }

    #[test]
    fn a_peer_without_content_search_is_never_sent_the_request() {
        let (host, seen) = host_with_peer('/', |req| {
            panic!("an old peer was sent {req:?}");
        });
        let e = host
            .search_content(
                &[PathBuf::from("/p")],
                &crate::host::ContentQuery {
                    pattern: "x".into(),
                    ..Default::default()
                },
                &crate::host::ContentLimits::default(),
            )
            .unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::Unsupported);
        assert!(
            seen.recv_timeout(Duration::from_millis(200)).is_err(),
            "nothing may reach a peer that cannot decode it"
        );
        assert!(host.is_connected(), "the link survives the refusal");
    }

    #[test]
    fn a_peer_with_content_search_gets_one_request_carrying_the_query() {
        let (host, seen) = host_with_peer_announcing(
            '/',
            &[crate::daemon::control::feature::CONTENT_SEARCH],
            |_| {
                Some((
                    ControlReply::Ok(ReplyOk::ContentHits(ContentResults {
                        hits: vec![],
                        truncated: true,
                        files_searched: 3,
                    })),
                    vec![],
                ))
            },
        );
        let query = crate::host::ContentQuery {
            pattern: "needle".into(),
            whole_word: true,
            ..Default::default()
        };
        let found = host
            .search_content(
                &[PathBuf::from("/p")],
                &query,
                &crate::host::ContentLimits::default(),
            )
            .unwrap();
        assert!(found.truncated);
        assert_eq!(found.files_searched, 3);
        match seen.recv().unwrap() {
            ControlRequest::SearchContent {
                roots, query: q, ..
            } => {
                assert_eq!(roots, vec!["/p".to_string()]);
                assert_eq!(q, query);
            }
            other => panic!("expected SearchContent, got {other:?}"),
        }
    }
}
