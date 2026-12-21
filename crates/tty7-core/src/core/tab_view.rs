//! What a tab looks like to someone who is not the window showing it.
//!
//! A window renders its own tabs from live terminals: OSC titles, unread
//! counts. Everyone else — the switcher listing a workspace
//! it does not own, `7shell tab ls` on the other side of a socket — has only
//! the machine tree. This is the reading of that tree, kept in one place so
//! the CLI and the GUI name a tab the same way.

use crate::core::machine::{PaneRecord, TabId, Workspace};

/// Deliberately not serialisable: it is a reading of the machine tree, and
/// both sides that want one have the tree already. Putting it on the wire
/// would be sending a conclusion where the evidence has already gone.
#[derive(Debug, Clone, PartialEq)]
pub struct TabView {
    pub id: TabId,
    pub name: Option<String>,
    /// The foreground process of the tab's leading pane — "zsh", "vim".
    pub title: String,
    /// The title the tab's terminal reported over OSC 0/2, which is the name the
    /// window that owns it puts on its tab. See
    /// [`PaneRecord::osc_title`](crate::core::machine::PaneRecord::osc_title).
    pub osc_title: Option<String>,
    /// The machine this pane runs on, as 7shell named it when it dialled: the
    /// saved host's name, or the address a hand-dialled connection carries.
    /// It is set once for the pane's whole life, so it steadies the tab while
    /// the shell on the far side keeps rewriting its own title.
    pub host: Option<String>,
    pub cwd: Option<String>,
    pub live: bool,
    pub panes: usize,
}

/// Where a tab's displayed name comes from, best evidence first. Callers
/// render it themselves: a path is abbreviated one way in a 20-column tab
/// strip and another way in a terminal table, and only the GUI has a
/// translated string for a tab with nothing to say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabLabel<'a> {
    /// Someone named this tab, so nothing else gets a say.
    Named(&'a str),
    /// The machine the pane runs on. Second only to a given name because it
    /// is what 7shell called the tab when it opened, and it holds still: the
    /// shell on the far side rewrites its own title at every prompt, and a
    /// tab that follows that chatter renames itself under the user's eyes.
    Host(&'a str),
    /// The terminal's own title. Under [`Host`](Self::Host) because the host
    /// is what the tab was opened as, and a shell rewrites its title at every
    /// prompt — a pane on a dialled host keeps its host's name.
    ///
    /// A tab with no host shows the title: for it this is what the window
    ///
    /// It may well be a path (`user@host:~/dir` is what the shell integration
    /// sets), so a caller that abbreviates [`Cwd`](Self::Cwd) has to abbreviate
    /// this too.
    Osc(&'a str),
    /// The working directory of the tab's leading pane.
    Cwd(&'a str),
    /// The foreground process name. Thin, but it beats nothing.
    Process(&'a str),
    /// A tab holding a pane the tree knows nothing about.
    Unknown,
}

/// Cuts the `user@host:` head that a shell integration writes into its title,
/// leaving the path (or command) it actually names. A title with no such head
/// comes back untouched, and so does a bare
/// `host:`: that is a drive letter on Windows.
///
/// What stops the head being a head is a *port* after it: a tail of nothing
/// but digits makes the whole string an address rather than a titled
/// directory. `deploy@10.0.0.5:2222` is what a freshly dialled SSH pane calls
/// itself, and cutting it left the tab labelled with nothing but a port
/// number (#438).
///
/// Only a port. Anything else after the colon is a path and is kept, because
/// the paths that arrive here are not all `/…` or `~/…`: 7shell's own PowerShell
/// integration writes `ann@BOX:C:/src` for a cwd off the home drive, and
/// Debian's stock bash title is `\u@\h: \w` — a space, which belongs to the
/// head rather than to the path.
///
/// Here rather than in either renderer because both of them need it and they
/// have to agree: the GUI abbreviates the path that comes out, the CLI takes its
/// last segment, and neither can start by guessing where the path begins.
pub fn strip_host_prefix(raw: &str) -> &str {
    let Some((head, tail)) = raw.split_once(':') else {
        return raw;
    };
    if !head.contains('@') {
        return raw;
    }
    let is_port = !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit());
    match is_port {
        true => raw,
        false => tail.trim_start(),
    }
}

impl TabView {
    pub fn label(&self) -> TabLabel<'_> {
        if let Some(name) = self
            .name
            .as_deref()
            .map(str::trim)
            .filter(|n| !n.is_empty())
        {
            return TabLabel::Named(name);
        }
        if let Some(host) = self
            .host
            .as_deref()
            .map(str::trim)
            .filter(|h| !h.is_empty())
        {
            return TabLabel::Host(host);
        }
        if let Some(title) = self
            .osc_title
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
        {
            return TabLabel::Osc(title);
        }
        if let Some(cwd) = self.cwd.as_deref().map(str::trim).filter(|c| !c.is_empty()) {
            return TabLabel::Cwd(cwd);
        }
        match self.title.trim() {
            "" => TabLabel::Unknown,
            title => TabLabel::Process(title),
        }
    }
}

pub fn tab_views_of(ws: &Workspace, panes: &[PaneRecord]) -> Vec<TabView> {
    ws.tabs
        .iter()
        .map(|tab| {
            let ids = tab.root.pane_ids();
            let records: Vec<&PaneRecord> = ids
                .iter()
                .filter_map(|id| panes.iter().find(|p| p.id == *id))
                .collect();
            // The first pane stands in for the tab, the same way the strip shows
            // its focused leaf.
            let head = records.first();
            TabView {
                id: tab.id,
                name: tab.name.clone(),
                title: head.map(|p| p.title.clone()).unwrap_or_default(),
                osc_title: head.and_then(|p| p.osc_title.clone()),
                host: head.and_then(|p| p.ssh_spec.as_ref().and_then(|s| s.display_name.clone())),
                cwd: head.and_then(|p| p.cwd.clone()),
                live: records.iter().any(|p| p.live),
                panes: ids.len(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::machine::Tab;

    fn view() -> TabView {
        TabView {
            id: TabId::new(),
            name: None,
            title: String::new(),
            osc_title: None,
            host: None,
            cwd: None,
            live: true,
            panes: 1,
        }
    }

    #[test]
    fn a_label_prefers_the_name_then_the_title_then_the_place() {
        let named = TabView {
            name: Some("  deploy  ".into()),
            osc_title: Some("fixing the switcher".into()),
            cwd: Some("/work".into()),
            ..view()
        };
        assert_eq!(named.label(), TabLabel::Named("deploy"));

        // The window owning this tab shows its own title, so the switcher
        // listing the same tab has to show it too.
        let titled = TabView {
            osc_title: Some("  fixing the switcher  ".into()),
            cwd: Some("/work".into()),
            ..view()
        };
        assert_eq!(titled.label(), TabLabel::Osc("fixing the switcher"));

        let plain = TabView {
            cwd: Some("/work".into()),
            title: "zsh".into(),
            ..view()
        };
        assert_eq!(plain.label(), TabLabel::Cwd("/work"));
    }

    /// A dialled host steadies the tab above whatever the far shell writes
    /// into its title, and a name the user gave still wins over the host.
    #[test]
    fn a_pane_on_a_dialled_host_shows_the_host_over_the_title_chatter() {
        let steady = TabView {
            host: Some("deploy@10.0.0.5:2222".into()),
            osc_title: Some("fixing the switcher".into()),
            cwd: Some("/work".into()),
            title: "zsh".into(),
            ..view()
        };
        assert_eq!(steady.label(), TabLabel::Host("deploy@10.0.0.5:2222"));

        // A blank host is no host: the tab falls through to the title.
        let blank = TabView {
            host: Some("   ".into()),
            osc_title: Some("fixing the switcher".into()),
            ..view()
        };
        assert_eq!(blank.label(), TabLabel::Osc("fixing the switcher"));

        let renamed = TabView {
            name: Some("release".into()),
            host: Some("deploy@10.0.0.5:2222".into()),
            ..steady
        };
        assert_eq!(renamed.label(), TabLabel::Named("release"));
    }

    #[test]
    fn a_blank_name_is_no_name_and_a_bare_shell_falls_back_to_its_process() {
        let blank = TabView {
            name: Some("   ".into()),
            title: "zsh".into(),
            ..view()
        };
        assert_eq!(blank.label(), TabLabel::Process("zsh"));
        assert_eq!(view().label(), TabLabel::Unknown);
    }

    #[test]
    fn a_name_the_user_gave_wins_over_the_title() {
        let view = TabView {
            id: TabId::new(),
            name: Some("release".to_string()),
            title: "zsh".to_string(),
            osc_title: Some("fixing the switcher".to_string()),
            host: None,
            cwd: None,
            live: true,
            panes: 1,
        };
        assert_eq!(view.label(), TabLabel::Named("release"));
    }

    #[test]
    fn a_tab_is_read_through_its_leading_pane() {
        let mut ws = Workspace::default();
        let mut tab = Tab::leaf(1);
        tab.root = crate::core::machine::PaneNode::Split {
            axis: crate::core::machine::Axis::Horizontal,
            ratio: 0.5,
            a: Box::new(crate::core::machine::PaneNode::Leaf { pane: 1 }),
            b: Box::new(crate::core::machine::PaneNode::Leaf { pane: 2 }),
        };
        ws.tabs.push(tab);

        let panes = vec![
            PaneRecord {
                cwd: Some("/work".into()),
                title: "zsh".into(),
                osc_title: Some("user@host:~/work".into()),
                live: true,
                ..PaneRecord::new(1)
            },
            PaneRecord {
                osc_title: Some("fixing the switcher".into()),
                ..PaneRecord::new(2)
            },
        ];

        let views = tab_views_of(&ws, &panes);
        assert_eq!(views.len(), 1);
        assert_eq!(views[0].cwd.as_deref(), Some("/work"));
        assert_eq!(views[0].panes, 2);
        assert!(views[0].live, "one live pane makes the tab live");
        assert_eq!(
            views[0].osc_title.as_deref(),
            Some("user@host:~/work"),
            "the leading pane names the tab"
        );
    }

    #[test]
    fn a_host_prefix_is_only_cut_when_a_path_follows_it() {
        assert_eq!(strip_host_prefix("user@host:~/work"), "~/work");
        assert_eq!(strip_host_prefix("user@host:/srv/app"), "/srv/app");
        assert_eq!(
            strip_host_prefix("user@host: ~/work"),
            "~/work",
            "Debian's stock bash title puts a space after the colon"
        );
        assert_eq!(
            strip_host_prefix("ann@BOX:C:/src"),
            "C:/src",
            "7shell's own pwsh title names a drive when the cwd is off the home drive"
        );
        assert_eq!(strip_host_prefix("user@host:   "), "");
        assert_eq!(
            strip_host_prefix("deploy@10.0.0.5:2222"),
            "deploy@10.0.0.5:2222",
            "an address is the name, not a head to cut off it"
        );
        assert_eq!(
            strip_host_prefix("user@host:"),
            "",
            "a shell that has not placed itself yet leaves nothing to show"
        );
        assert_eq!(strip_host_prefix("C:/src"), "C:/src");
        assert_eq!(strip_host_prefix("vim — main.rs"), "vim — main.rs");
    }
}
