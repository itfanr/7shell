use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::daemon::protocol::NativeSshSpec;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum SessionAxis {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SessionPane {
    Leaf {
        #[serde(default)]
        cwd: Option<PathBuf>,
        #[serde(default)]
        pane_id: Option<u64>,
        /// The shell this pane was running. Without it a pane that has to be
        /// respawned — its daemon restarted, or this is a cold start — comes
        /// back on whatever the default shell is, which is how a bash pane
        /// turns into a PowerShell one.
        #[serde(default)]
        shell: Option<crate::daemon::protocol::ShellSpec>,
        #[serde(default)]
        ssh_spec: Option<Box<NativeSshSpec>>,
    },
    Split {
        axis: SessionAxis,
        #[serde(default = "default_ratio")]
        ratio: f32,
        a: Box<SessionPane>,
        b: Box<SessionPane>,
    },
}

fn default_ratio() -> f32 {
    0.5
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionTab {
    #[serde(default)]
    pub name: Option<String>,
    pub pane: SessionPane,
    /// The pinned sidebar group the tab was in. Carried so a tab reopened
    /// with ⌘⇧T goes back where it was, when that group is still there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<crate::core::group_key::GroupId>,
    /// The auto group the tab last resolved to, drawn until a probe answers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_auto: Option<crate::core::group_key::AutoKey>,
    #[serde(skip)]
    pub tree_id: Option<crate::core::machine::TabId>,
    /// Asleep in the tree: comes back as a placeholder holding `pane`, and
    /// nothing is spawned for it until it is woken. See
    /// [`Tab::hibernated`](crate::core::machine::Tab::hibernated).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hibernated: bool,
    /// What a sleeping tab is called while nothing in it runs to say — read
    /// off the tree's pane records, the same way the switcher names a tab of
    /// a window it does not own.
    #[serde(skip)]
    pub asleep_view: Option<crate::core::tab_view::TabView>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub active: usize,
    pub tabs: Vec<SessionTab>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct WorkspaceId(uuid::Uuid);

impl WorkspaceId {
    pub fn new() -> Self {
        Self(uuid::Uuid::new_v4())
    }

    pub fn element_key(&self) -> u64 {
        self.0.as_u64_pair().0
    }
}

impl Default for WorkspaceId {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Display for WorkspaceId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl std::str::FromStr for WorkspaceId {
    type Err = uuid::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        s.parse().map(WorkspaceId)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RemoteTarget {
    Profile {
        id: uuid::Uuid,
    },
    Alias {
        alias: String,
    },
    Direct {
        #[serde(default)]
        user: String,
        host: String,
        #[serde(default = "default_ssh_port")]
        port: u16,
    },
    Wsl {
        distro: String,
    },
}

fn default_ssh_port() -> u16 {
    22
}

impl RemoteTarget {
    pub fn direct(user: impl Into<String>, host: impl Into<String>, port: u16) -> RemoteTarget {
        RemoteTarget::Direct {
            user: user.into(),
            host: host.into().to_ascii_lowercase(),
            port,
        }
    }

    pub fn parse_direct(input: &str) -> Option<RemoteTarget> {
        let q = crate::core::ssh_profile::parse_quick_connect(input)?;
        let port = q.port_or_default();
        Some(RemoteTarget::direct(
            q.user.unwrap_or_default(),
            q.host,
            port,
        ))
    }

    pub fn connection_key(&self) -> String {
        match self {
            RemoteTarget::Profile { id } => format!("ssh-profile:{id}"),
            RemoteTarget::Alias { alias } => format!("ssh-alias:{alias}"),
            RemoteTarget::Direct { user, host, port } => {
                format!("ssh-direct:{user}@{}:{port}", host.to_ascii_lowercase())
            }
            RemoteTarget::Wsl { distro } => format!("wsl:{distro}"),
        }
    }

    pub fn is_ssh(&self) -> bool {
        match self {
            RemoteTarget::Profile { .. }
            | RemoteTarget::Alias { .. }
            | RemoteTarget::Direct { .. } => true,
            RemoteTarget::Wsl { .. } => false,
        }
    }

    /// Whether the far end is served by a tty7 daemon this computer installed
    /// and can therefore restart. SSH machines and WSL distros both are; a
    /// `--stdio` program is whatever the user named, and stopping it is its
    /// workspace's business.
    pub fn hosts_our_server(&self) -> bool {
        match self {
            RemoteTarget::Profile { .. }
            | RemoteTarget::Alias { .. }
            | RemoteTarget::Direct { .. }
            | RemoteTarget::Wsl { .. } => true,
        }
    }

    /// Whether this target can still be resolved into a connection. `Profile`
    /// is a bare config pointer and dangles once the profile is deleted;
    /// `Alias` dangles once the name leaves the ssh config (#485). The other
    /// targets carry everything they need. The alias half is injected because
    /// it belongs to the on-disk ssh config, which this crate cannot see.
    pub fn resolvable(
        &self,
        profiles: &[crate::core::ssh_profile::SshProfile],
        alias_known: impl Fn(&str) -> bool,
    ) -> bool {
        match self {
            RemoteTarget::Profile { id } => profiles.iter().any(|p| p.id == *id),
            RemoteTarget::Alias { alias } => alias_known(alias),
            RemoteTarget::Direct { .. } | RemoteTarget::Wsl { .. } => true,
        }
    }

    pub fn host_id(&self) -> crate::host::HostId {
        crate::host::HostId::from_connection_key(&self.connection_key())
    }
}

impl std::fmt::Display for RemoteTarget {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RemoteTarget::Profile { id } => write!(f, "{id}"),
            RemoteTarget::Alias { alias } => write!(f, "{alias}"),
            RemoteTarget::Direct { user, host, port } => {
                if !user.is_empty() {
                    write!(f, "{user}@")?;
                }
                write!(f, "{host}")?;
                if *port != 22 {
                    write!(f, ":{port}")?;
                }
                Ok(())
            }
            RemoteTarget::Wsl { distro } => write!(f, "wsl:{distro}"),
        }
    }
}

/// Who carried a workspace entry to its machine — removed with the
/// remote-daemon workspaces. `RemoteTarget` lives on for the connections the
/// app still dials itself (native SSH panes, WSL distros) and for naming an
/// SSH host worth editing (#438).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowView {
    #[serde(default)]
    pub id: WorkspaceId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<crate::core::window_state::WindowState>,
    #[serde(default)]
    pub open: bool,
    #[serde(default)]
    pub last_active: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    /// A reference mirrored off its machine's own listing at connect time —
    /// this client has never opened it. Launch restore skips these (its clock
    /// is another client's activity, not ours); opening one clears the mark.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub synced: bool,
}

impl Default for WindowView {
    fn default() -> Self {
        Self {
            id: WorkspaceId::new(),
            window: None,
            open: true,
            last_active: now_secs(),
            label: None,
            subject: None,
            synced: false,
        }
    }
}

impl WindowView {
    pub fn touch(&mut self) {
        self.last_active = now_secs();
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowViews {
    pub views: Vec<WindowView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active: Option<WorkspaceId>,
}

impl WindowViews {
    pub fn load() -> Option<Self> {
        let path = Self::path()?;
        let text = std::fs::read_to_string(&path).ok()?;
        match serde_json::from_str(crate::core::config::strip_bom(&text)) {
            Ok(loaded) => Some(loaded),
            Err(e) => {
                // The next `save` overwrites this file wholesale, so ignoring a
                // corrupt one quietly discards whatever it held. Keep a copy
                // aside first, the way `load_machine` does.
                log::warn!(
                    "failed to parse views at {}: {e}; quarantining it",
                    path.display()
                );
                crate::core::config::quarantine(&path);
                None
            }
        }
    }

    pub fn get(&self, id: WorkspaceId) -> Option<&WindowView> {
        self.views.iter().find(|w| w.id == id)
    }

    pub fn get_mut(&mut self, id: WorkspaceId) -> Option<&mut WindowView> {
        self.views.iter_mut().find(|w| w.id == id)
    }

    /// The workspaces `SelectWorkspace1`…`9`, the Workspaces menu and the
    /// switcher number, in the order the numbers keep: the order this client
    /// first had each one (#760). The list is append-only apart from
    /// deletions, so a number stays with its workspace however often it is
    /// switched to, closed or reopened — the MRU order it used to follow
    /// handed slot 1 to whichever one was used last.
    ///
    /// Synced references are left out: a machine's listing mirrored at
    /// connect time is not a workspace this client has had, and letting it in
    /// would hand the next nine slots to whatever another client made there.
    /// Opening one is what [`WindowViews::mark_claimed`] numbers it for.
    pub fn numbered(&self) -> impl Iterator<Item = &WindowView> {
        self.views.iter().filter(|w| !w.synced)
    }

    /// The entry for `id` stops being a synced reference and becomes this
    /// client's own. A synced entry is moved to the end first, so it takes
    /// the next free number rather than slotting in among — and shifting —
    /// the ones already handed out.
    pub fn mark_claimed(&mut self, id: WorkspaceId) {
        let Some(at) = self.views.iter().position(|w| w.id == id) else {
            return;
        };
        if self.views[at].synced {
            let mut view = self.views.remove(at);
            view.synced = false;
            self.views.push(view);
        }
    }

    pub fn open_views(&self) -> impl Iterator<Item = &WindowView> {
        self.views.iter().filter(|w| w.open)
    }

    pub fn workspace_to_restore(&self) -> Option<WorkspaceId> {
        let focused = self
            .active
            .filter(|id| self.get(*id).is_some_and(|w| w.open));
        focused
            .or_else(|| {
                self.open_views()
                    .max_by_key(|w| w.last_active)
                    .map(|w| w.id)
            })
            .or_else(|| {
                // Never a synced reference: its clock is another client's
                // activity, and "restore" landing on a workspace this client
                // has never opened would dial a machine unasked at launch.
                self.views
                    .iter()
                    .filter(|w| !w.synced)
                    .max_by_key(|w| w.last_active)
                    .map(|w| w.id)
            })
    }

    pub fn save(&self) {
        let Some(path) = Self::path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            if let Err(e) = std::fs::create_dir_all(parent) {
                log::warn!("failed to create views dir {}: {e}", parent.display());
                return;
            }
        }
        let json = match serde_json::to_string_pretty(self) {
            Ok(j) => j,
            Err(e) => {
                log::warn!("failed to serialize views: {e}");
                return;
            }
        };
        if let Err(e) = crate::core::config::write_atomic(&path, json.as_bytes()) {
            log::warn!("failed to write views to {}: {e}", path.display());
        }
    }

    fn path() -> Option<PathBuf> {
        crate::core::config::config_path("views.json")
    }
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
pub(crate) mod test_support {
    use std::path::PathBuf;
    use std::sync::{Mutex, MutexGuard};

    static SESSION_FILE: Mutex<()> = Mutex::new(());

    pub(crate) fn lock_session_file() -> MutexGuard<'static, ()> {
        SESSION_FILE.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn pin_config_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tty7-covtest-{}", std::process::id()));
        std::fs::create_dir_all(&dir).ok();
        crate::core::config::set_config_dir(dir.clone());
        dir
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::{lock_session_file, pin_config_dir};
    use super::*;

    fn view() -> WindowView {
        WindowView::default()
    }

    #[test]
    fn views_saved_with_a_remote_pointer_still_load() {
        // The remote-daemon workspaces are gone, and `WindowView` no longer
        // carries the pointer — but views.json files written before that do,
        // and serde drops unknown fields, so an old file must load rather
        // than quarantine.
        let id = uuid::Uuid::new_v4();
        let ws = uuid::Uuid::new_v4();
        let json = format!(
            r#"{{"views":[{{"id":"{ws}","open":true,"last_active":1700000000,"host":{{"target":{{"kind":"profile","id":"{id}"}},"workspace":"{ws}"}}}}]}}"#
        );
        let views: WindowViews = serde_json::from_str(&json).unwrap();
        assert_eq!(views.views.len(), 1);
        assert_eq!(views.views[0].id, WorkspaceId(ws));
        assert!(views.views[0].open);
        assert_eq!(views.views[0].last_active, 1700000000);
    }

    #[test]
    fn resolvable_covers_both_dangling_kinds() {
        let id = uuid::Uuid::new_v4();
        let mut profile = crate::core::ssh_profile::SshProfile::new("lager");
        profile.id = id;
        let profiles = std::slice::from_ref(&profile);

        let by_profile = RemoteTarget::Profile { id };
        assert!(by_profile.resolvable(profiles, |_| false));
        assert!(!by_profile.resolvable(&[], |_| true));

        let by_alias = RemoteTarget::Alias {
            alias: "build-box".into(),
        };
        assert!(by_alias.resolvable(&[], |a| a == "build-box"));
        assert!(!by_alias.resolvable(profiles, |_| false));

        // Self-contained targets never dangle.
        for target in [
            RemoteTarget::direct("me", "box.local", 22),
            RemoteTarget::Wsl {
                distro: "Ubuntu".into(),
            },
        ] {
            assert!(target.resolvable(&[], |_| false), "{target}");
        }
    }

    #[test]
    fn views_round_trip_through_their_file() {
        let _file = lock_session_file();
        pin_config_dir();
        let mut entry = view();
        entry.open = false;
        entry.last_active = 1_700_000_000;
        let id = entry.id;
        WindowViews {
            active: Some(id),
            views: vec![entry],
        }
        .save();
        let loaded = WindowViews::load().expect("a saved views file should load back");
        let only = &loaded.views[0];
        assert_eq!(only.id, id, "identity must survive a restart");
        assert!(!only.open);
        assert_eq!(only.last_active, 1_700_000_000);
        assert_eq!(loaded.active, Some(id));
    }

    #[test]
    fn a_corrupt_views_file_is_kept_aside_before_being_ignored() {
        let _file = lock_session_file();
        let dir = pin_config_dir();
        let path = dir.join("views.json");
        let aside = dir.join("views.json.corrupt");
        std::fs::remove_file(&aside).ok();
        std::fs::write(&path, "{ not json").unwrap();

        assert!(
            WindowViews::load().is_none(),
            "a corrupt file yields nothing rather than a guess"
        );
        assert_eq!(
            std::fs::read_to_string(&aside).as_deref().ok(),
            Some("{ not json"),
            "the next save overwrites views.json wholesale, so the old contents \
             must already be parked beside it"
        );

        std::fs::remove_file(&path).ok();
        std::fs::remove_file(&aside).ok();
    }

    #[test]
    fn an_empty_or_partial_file_decodes_to_defaults() {
        let empty: WindowViews = serde_json::from_str("{}").unwrap();
        assert!(empty.views.is_empty());
        assert!(empty.active.is_none());
        let partial: WindowViews = serde_json::from_str(r#"{"views":[{}]}"#).unwrap();
        assert_eq!(partial.views.len(), 1);
        assert!(!partial.views[0].open);
        assert!(!partial.views[0].synced);
    }

    #[test]
    fn connection_keys_match_the_contract_table() {
        let uuid = uuid::Uuid::parse_str("6a8f2a1e-1c1b-4f7a-9d3e-2b5c8e4a7f01").unwrap();
        assert_eq!(
            RemoteTarget::Profile { id: uuid }.connection_key(),
            "ssh-profile:6a8f2a1e-1c1b-4f7a-9d3e-2b5c8e4a7f01"
        );
        assert_eq!(
            RemoteTarget::Alias {
                alias: "devbox".into()
            }
            .connection_key(),
            "ssh-alias:devbox"
        );
        assert_eq!(
            RemoteTarget::direct("me", "box.local", 22).connection_key(),
            "ssh-direct:me@box.local:22"
        );
        assert_eq!(
            RemoteTarget::direct("me", "box.local", 2222).connection_key(),
            "ssh-direct:me@box.local:2222"
        );
        assert_eq!(
            RemoteTarget::Wsl {
                distro: "Ubuntu".into()
            }
            .connection_key(),
            "wsl:Ubuntu"
        );
    }

    #[test]
    fn only_ssh_machines_are_reached_over_ssh() {
        assert!(
            RemoteTarget::Profile {
                id: uuid::Uuid::nil()
            }
            .is_ssh()
        );
        assert!(
            RemoteTarget::Alias {
                alias: "devbox".into()
            }
            .is_ssh()
        );
        assert!(RemoteTarget::direct("me", "box.local", 22).is_ssh());
        assert!(
            !RemoteTarget::Wsl {
                distro: "Ubuntu".into()
            }
            .is_ssh(),
            "a distribution is reached through wsl.exe, not a connection"
        );
    }

    #[test]
    fn every_machine_but_a_stdio_one_has_a_server_to_restart() {
        assert!(
            RemoteTarget::Profile {
                id: uuid::Uuid::nil()
            }
            .hosts_our_server()
        );
        assert!(
            RemoteTarget::Alias {
                alias: "devbox".into()
            }
            .hosts_our_server()
        );
        assert!(RemoteTarget::direct("me", "box.local", 22).hosts_our_server());
        assert!(
            RemoteTarget::Wsl {
                distro: "Ubuntu".into()
            }
            .hosts_our_server(),
            "a distribution's server is installed and launched from here, like an SSH one"
        );
    }

    #[test]
    fn direct_targets_normalize_and_reuse_the_quick_connect_parser() {
        assert_eq!(
            RemoteTarget::parse_direct("ssh://me@Box.Local"),
            Some(RemoteTarget::direct("me", "box.local", 22))
        );
        assert_eq!(
            RemoteTarget::parse_direct("me@box.local:2222"),
            Some(RemoteTarget::direct("me", "box.local", 2222))
        );
        let shouty = RemoteTarget::Direct {
            user: "me".into(),
            host: "BOX.LOCAL".into(),
            port: 22,
        };
        assert_eq!(
            shouty.host_id(),
            RemoteTarget::direct("me", "box.local", 22).host_id()
        );
        assert_eq!(RemoteTarget::parse_direct(""), None);
        assert_eq!(RemoteTarget::parse_direct("me@box:0"), None);
        assert_ne!(
            RemoteTarget::Alias {
                alias: "Devbox".into()
            }
            .connection_key(),
            RemoteTarget::Alias {
                alias: "devbox".into()
            }
            .connection_key()
        );
    }

    #[test]
    fn open_views_partition_by_flag() {
        let mut open_one = view();
        open_one.open = true;
        let mut closed = view();
        closed.open = false;
        let open_id = open_one.id;
        let all = WindowViews {
            active: None,
            views: vec![open_one, closed],
        };
        assert_eq!(
            all.open_views().map(|w| w.id).collect::<Vec<_>>(),
            vec![open_id]
        );
    }

    #[test]
    fn launch_restore_never_lands_on_a_synced_reference() {
        // A synced entry's clock is another client's activity; restoring it
        // would dial its machine unasked at launch.
        let mut synced = view();
        synced.open = false;
        synced.synced = true;
        synced.last_active = 999;
        let mut mine = view();
        mine.open = false;
        mine.last_active = 10;
        let mine_id = mine.id;

        let all = WindowViews {
            active: None,
            views: vec![synced, mine],
        };
        assert_eq!(all.workspace_to_restore(), Some(mine_id));

        let mut only_synced = view();
        only_synced.open = false;
        only_synced.synced = true;
        let all = WindowViews {
            active: None,
            views: vec![only_synced],
        };
        assert_eq!(
            all.workspace_to_restore(),
            None,
            "nothing of this client's own to restore starts fresh instead"
        );
    }

    #[test]
    fn launch_restores_the_focused_workspace_not_the_most_recently_touched() {
        let mut focused = view();
        focused.open = true;
        focused.last_active = 100;
        let mut busier = view();
        busier.open = true;
        busier.last_active = 900;
        let (focused_id, busier_id) = (focused.id, busier.id);

        let all = WindowViews {
            active: Some(focused_id),
            views: vec![focused, busier],
        };
        assert_eq!(all.workspace_to_restore(), Some(focused_id));
        assert_eq!(
            all.open_views().count(),
            2,
            "the others stay open in the store — launch detaches them, this does not"
        );

        let all = WindowViews {
            active: None,
            ..all
        };
        assert_eq!(all.workspace_to_restore(), Some(busier_id));

        let mut closed = view();
        closed.open = false;
        let closed_id = closed.id;
        let mut open_one = view();
        open_one.open = true;
        let open_id = open_one.id;
        let all = WindowViews {
            active: Some(closed_id),
            views: vec![closed, open_one],
        };
        assert_eq!(all.workspace_to_restore(), Some(open_id));

        let mut first_closed = view();
        first_closed.open = false;
        first_closed.last_active = 100;
        let mut closed_last = view();
        closed_last.open = false;
        closed_last.last_active = 900;
        let closed_last_id = closed_last.id;
        let all = WindowViews {
            active: None,
            views: vec![first_closed, closed_last],
        };
        assert_eq!(all.workspace_to_restore(), Some(closed_last_id));

        let all = WindowViews {
            active: Some(WorkspaceId::new()),
            ..all
        };
        assert_eq!(all.workspace_to_restore(), Some(closed_last_id));

        assert_eq!(WindowViews::default().workspace_to_restore(), None);
    }

    #[test]
    fn an_open_workspace_outranks_a_more_recently_touched_detached_one() {
        let mut open_one = view();
        open_one.open = true;
        open_one.last_active = 100;
        let open_id = open_one.id;
        let mut detached = view();
        detached.open = false;
        detached.last_active = 900;

        let all = WindowViews {
            active: None,
            views: vec![open_one, detached],
        };
        assert_eq!(all.workspace_to_restore(), Some(open_id));
    }

    fn numbers(views: &WindowViews) -> Vec<WorkspaceId> {
        views.numbered().map(|w| w.id).collect()
    }

    #[test]
    fn workspace_numbers_do_not_follow_use() {
        let (a, b, c) = (view(), view(), view());
        let (a_id, b_id, c_id) = (a.id, b.id, c.id);
        let mut views = WindowViews {
            views: vec![a, b, c],
            ..WindowViews::default()
        };
        // Using the third one, closing the first: the MRU order the numbers
        // used to follow would now be c, b, a (#760).
        views.get_mut(c_id).unwrap().last_active = u64::MAX;
        views.get_mut(a_id).unwrap().open = false;
        views.active = Some(c_id);
        assert_eq!(numbers(&views), vec![a_id, b_id, c_id]);
    }

    #[test]
    fn a_synced_reference_takes_no_number_until_it_is_opened() {
        let a = view();
        let mut synced = view();
        synced.synced = true;
        synced.open = false;
        let b = view();
        let (a_id, s_id, b_id) = (a.id, synced.id, b.id);
        let mut views = WindowViews {
            views: vec![a, synced, b],
            ..WindowViews::default()
        };
        assert_eq!(numbers(&views), vec![a_id, b_id]);

        // Opened, it takes the next number instead of pushing `b` along.
        views.mark_claimed(s_id);
        assert_eq!(numbers(&views), vec![a_id, b_id, s_id]);
        assert!(!views.get(s_id).unwrap().synced);

        // Claiming one that already has its number leaves it where it is.
        views.mark_claimed(a_id);
        assert_eq!(numbers(&views), vec![a_id, b_id, s_id]);
    }

    #[test]
    fn deleting_a_workspace_closes_the_gap_behind_it() {
        let (a, b, c) = (view(), view(), view());
        let (a_id, b_id, c_id) = (a.id, b.id, c.id);
        let mut views = WindowViews {
            views: vec![a, b, c],
            ..WindowViews::default()
        };
        views.views.retain(|w| w.id != b_id);
        assert_eq!(numbers(&views), vec![a_id, c_id]);
    }
}
