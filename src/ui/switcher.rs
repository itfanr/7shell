use std::collections::{HashMap, HashSet};

use gpui::{
    AnyElement, App, ClickEvent, Context, Entity, MouseButton, MouseDownEvent, Subscription,
    Window, div, prelude::*, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenuItem};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use tty7_core::core::machine::TabId;
use tty7_core::core::session::{RemoteTarget, WorkspaceId};

use crate::core::actions::{SwitcherAcross, SwitcherAcrossBack};
use crate::core::session::WorkspaceStore;
use crate::terminal::pane_liveness::Liveness;
use crate::ui::app::Tty7App;
use crate::ui::i18n::{L10nKey, t, t_fmt};

const CARD_W: f32 = 760.0;

/// The create form's card. Narrower than the list — it is a form, not a
/// browser.
const FORM_W: f32 = 480.0;

const LEFT_W: f32 = 340.0;

pub(crate) const CARD_TOP: f32 = 112.0;

/// Breathing room the card keeps from the window edge, and the height its own
/// search row and footer take on top of the body.
const CARD_MARGIN: f32 = 24.0;
const SEARCH_H: f32 = 48.0;
const FOOTER_H: f32 = 40.0;
const CARD_CHROME_H: f32 = SEARCH_H + FOOTER_H + 2.0;

const BODY_H: f32 = 420.0;

/// The card's corner — a notch rounder than an ordinary popover: it is the
/// one overlay that fills most of the window.
const CARD_RADIUS: f32 = 12.0;

/// Padding around each column's list.
const COLUMN_PAD: f32 = 8.0;

/// A workspace on the left: a name line over a machine · path · time line,
/// beside a disc carrying the machine's link state.
const WS_ROW_H: f32 = 52.0;
const WS_AVATAR: f32 = 26.0;

/// A tab in the preview column, with the same brand disc the sidebar uses.
const TAB_ROW_H: f32 = 44.0;
const TAB_AVATAR: f32 = 18.0;

/// The list rows' corner.
const LIST_RADIUS: f32 = 8.0;

const HOST_H: f32 = 28.0;

const ROW_PAD: f32 = 10.0;

struct Group {
    key: String,
    rows: Vec<Row>,
}

struct Row {
    id: WorkspaceId,
    name: String,
    path: String,
    when: String,
    /// Raw timestamp behind `when` — what the flat list sorts by.
    last_active: u64,
    live: Liveness,
    open: bool,
    current: bool,
    /// Which `SelectWorkspaceN` reaches this workspace, zero-based — the
    /// stable number the Workspaces menu shows too (#760). The list itself
    /// stays most-recently-used first; the number is what does not move.
    slot: Option<usize>,
    tabs: Vec<TabRow>,
}

/// One tab in the right-hand column. Built once per frame for every workspace
/// on the left, so the search can match tab names and the column can render
/// without a second pass over the machine tree. Search Everywhere's Terminals
/// tab is built from the same rows.
#[derive(Clone)]
pub(crate) struct TabRow {
    pub(crate) id: TabId,
    /// Position in the owning workspace's tab order — what `activate` wants.
    pub(crate) index: usize,
    pub(crate) label: String,
    pub(crate) path: String,
    /// Whether `label` is a name someone gave the tab. When it is not, the
    /// label is already derived from the working directory and showing `path`
    /// next to it just prints the same place twice.
    pub(crate) named: bool,
    pub(crate) ssh: Option<u32>,
    pub(crate) active: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Column {
    Left,
    Right,
}

/// A selectable line in the left column: `(group, row)` into `Layout::groups`.
/// The list is flat — one workspace per line, machines told apart by the badge
/// on the row itself — and rendering and keyboard navigation walk the same
/// list so an arrow key can never land somewhere the eye cannot see.
type Nav = (usize, usize);

/// A pane the daemon runs that no workspace holds — what an interrupted
/// `tty7 run` leaves behind, and what `tty7 pane ls --all` points the CLI's
/// reaper at. The switcher is where a GUI user finds and closes one (#596).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OrphanPane {
    pub pane_id: u64,
    pub title: String,
    pub cwd: Option<String>,
    pub owner: Option<String>,
}

/// Every pane id the local machine's workspaces hold — what the registry
/// listing is measured against to find the orphans (#596).
fn held_local_pane_ids(cx: &App) -> HashSet<u64> {
    crate::ui::machine_mirror::MachineMirrors::machine(cx, crate::core::session::HostId::LOCAL)
        .map(|machine| {
            machine
                .workspaces
                .iter()
                .flat_map(|ws| ws.tabs.iter())
                .flat_map(|tab| tab.root.pane_ids())
                .collect()
        })
        .unwrap_or_default()
}

/// The registry's live panes minus the ones a workspace holds. Dead entries
/// drop out too: a corpse the daemon has not reaped yet is not something the
/// user can act on.
pub(crate) fn orphan_panes_of(
    listed: Vec<tty7_core::daemon::protocol::PaneInfo>,
    held: &HashSet<u64>,
) -> Vec<OrphanPane> {
    listed
        .into_iter()
        .filter(|info| info.alive && !held.contains(&info.pane_id))
        .map(|info| OrphanPane {
            pane_id: info.pane_id,
            title: info.title,
            cwd: info.cwd.map(|p| p.display().to_string()),
            owner: info.owner,
        })
        .collect()
}

/// The name this machine shows for the workspace an orphan still claims —
/// `None` once that workspace is gone, which is the ordinary case for a pane
/// nobody holds.
fn workspace_name_of(owner: &str, cx: &App) -> Option<String> {
    let id = owner.parse::<WorkspaceId>().ok()?;
    let machine = crate::ui::machine_mirror::MachineMirrors::machine(
        cx,
        crate::core::session::HostId::LOCAL,
    )?;
    let ws = machine.workspaces.iter().find(|ws| ws.id == id)?;
    Some(crate::ui::machine_mirror::display_name_of(
        ws,
        &machine.panes,
    ))
}

/// What to print where an orphan names its owner. The owner it carries is a
/// `WorkspaceId` — 36 characters of UUID that say nothing on screen and, left
/// whole, push the row's Close button clean out of the card. So: name the
/// workspace when this machine still has one, and otherwise keep the first 8
/// characters, which is what `tty7 pane ls --all` prints and enough to line
/// the two listings up. An owner that is no workspace id at all is an older
/// client's own label (`tty7-cli`) and already reads fine.
fn owner_label(owner: &str, workspace_name: Option<String>) -> String {
    workspace_name.unwrap_or_else(|| match owner.parse::<WorkspaceId>() {
        Ok(_) => owner.chars().take(8).collect(),
        Err(_) => owner.to_string(),
    })
}

/// Which face the card is showing: the workspace list, or the create form.
pub(crate) enum Page {
    List,
    Create(CreateForm),
}

/// The "New Workspace" form: a name the user has to give. The workspace it
/// makes lives on this computer; connecting to other machines opens their
/// shells as tabs, and happens elsewhere.
pub(crate) struct CreateForm {
    name: Entity<InputState>,
}

impl CreateForm {
    /// The typed name, trimmed; `None` while the box is blank, which is also
    /// when Create stays disabled.
    fn name(&self, cx: &App) -> Option<String> {
        let name = self.name.read(cx).value().trim().to_string();
        (!name.is_empty()).then_some(name)
    }
}

pub(crate) struct Switcher {
    pub query: Entity<InputState>,
    page: Page,
    renaming: Option<(WorkspaceId, Entity<InputState>)>,
    /// Panes the local daemon runs that no workspace holds (#596). Filled
    /// asynchronously after the panel opens; empty both while the listing is
    /// in flight and when there is nothing to reap.
    orphans: Vec<OrphanPane>,
    /// Why the last Close on an orphan did not take, by pane id. Said on the
    /// orphan's own line: a Close that fails in silence reads as a dead
    /// button.
    orphan_failures: HashMap<u64, String>,
    column: Column,
    left_sel: usize,
    right_sel: usize,
    /// Order the tab column most-recently-used first. Set when Ctrl+Tab opened
    /// the panel; the plain Cmd+Shift+O panel keeps strip order.
    mru: bool,
    /// The modifiers held down when Ctrl+Tab opened the panel. Releasing them
    /// commits the highlighted tab, IDEA-style.
    hold: Option<gpui::Modifiers>,
    /// Where the pointer is: inside the card at all, and inside the tab column
    /// specifically. Both are set by hover listeners, so they only mean
    /// anything once the mouse has moved since the panel came up.
    hover_card: bool,
    hover_tabs: bool,
    left_scroll: gpui::ScrollHandle,
    right_scroll: gpui::ScrollHandle,
    /// Anchors on the two scrolls, worn by whichever row is selected. Both
    /// columns hold their rows inside one child element, and `scroll_to_item`
    /// indexes a scroll's *direct* children — so it could only ever find item
    /// 0, and walking the list with the arrows quietly left the selection off
    /// the bottom of the column.
    left_anchor: gpui::ScrollAnchor,
    right_anchor: gpui::ScrollAnchor,
    _subs: Vec<Subscription>,
}

impl Switcher {
    fn text(&self, cx: &App) -> String {
        self.query.read(cx).value().trim().to_lowercase()
    }

    /// The pointer is parked in the card but off the tab column — on a
    /// workspace row, the search box, a banner. Letting go of Ctrl there is
    /// not a commit: the user is reaching for the mouse, and closing the panel
    /// out from under them makes the workspace list unreachable by hand.
    fn hover_keeps_open(&self) -> bool {
        self.hover_card && !self.hover_tabs
    }
}

/// Everything the panel needs for one frame: the groups (one per machine,
/// still the unit that carries link state and errors), and the flat,
/// most-recently-used-first left column the arrow keys walk.
struct Layout {
    groups: Vec<Group>,
    nav: Vec<Nav>,
}

impl Layout {
    /// Which workspace row the tab column is showing.
    fn subject(&self, sel: usize) -> Option<(usize, usize)> {
        self.nav.get(sel).copied()
    }

    fn subject_row(&self, sel: usize) -> Option<&Row> {
        let (g, r) = self.subject(sel)?;
        self.groups[g].rows.get(r)
    }
}

/// The flat left column: every row the query leaves visible, one line per
/// workspace, most recently used first with this window's own workspace on
/// top.
fn flatten(groups: &[Group], query: &str) -> Vec<Nav> {
    let mut nav: Vec<Nav> = Vec::new();
    for (g, group) in groups.iter().enumerate() {
        for (r, row) in group.rows.iter().enumerate() {
            if query.is_empty() || row.matches(query) {
                nav.push((g, r));
            }
        }
    }
    nav.sort_by(|&(ga, ra), &(gb, rb)| {
        let (a, b) = (&groups[ga].rows[ra], &groups[gb].rows[rb]);
        // How a row matched comes before which one is current: "qa" is the
        // workspace named qa, not this window's one whose tabs sit in
        // `/tmp/t7qa`, and Enter takes the top row.
        a.name_match(query)
            .cmp(&b.name_match(query))
            .then_with(|| b.current.cmp(&a.current))
            .then_with(|| b.last_active.cmp(&a.last_active))
            .then_with(|| a.name.cmp(&b.name))
    });
    nav
}

impl Tty7App {
    pub(crate) fn toggle_switcher(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.switcher.is_some() {
            self.close_switcher(window, cx);
        } else {
            self.open_switcher(window, cx);
        }
    }

    pub(crate) fn open_switcher(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_switcher_in(Column::Left, false, None, window, cx);
    }

    fn open_switcher_in(
        &mut self,
        column: Column,
        mru: bool,
        hold: Option<gpui::Modifiers>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let query = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(crate::ui::i18n::t(
                    crate::ui::i18n::L10nKey::SearchWorkspacesAndMachines,
                ))
                // On macOS a held Ctrl turns every click into a right click,
                // and the input answers a right click with Cut/Copy/Paste —
                // so reaching for this box mid-Ctrl+Tab popped a menu instead
                // of placing a caret. The rows already dodge this by dropping
                // their own menus while the gesture is on; this box has no
                // menu worth keeping either, and Cmd+V still pastes.
                .context_menu(false)
        });
        query.update(cx, |state, cx| state.focus(window, cx));
        let subs = vec![cx.subscribe_in(
            &query,
            window,
            |this, _input, ev: &InputEvent, _window, cx| {
                if matches!(ev, InputEvent::Change) {
                    // A narrower list can strand the cursor past its end. Land
                    // it on the first hit so the tab column shows the hits
                    // straight away.
                    if let Some(sw) = this.switcher.as_mut() {
                        sw.left_sel = 0;
                        sw.right_sel = 0;
                    }
                    cx.notify();
                }
            },
        )];
        let (left_scroll, right_scroll) = (gpui::ScrollHandle::new(), gpui::ScrollHandle::new());
        self.switcher = Some(Switcher {
            query,
            page: Page::List,
            renaming: None,
            orphans: Vec::new(),
            orphan_failures: HashMap::new(),
            column,
            left_sel: 0,
            right_sel: 0,
            mru,
            hold,
            hover_card: false,
            hover_tabs: false,
            left_scroll: left_scroll.clone(),
            right_scroll: right_scroll.clone(),
            left_anchor: gpui::ScrollAnchor::for_handle(left_scroll),
            right_anchor: gpui::ScrollAnchor::for_handle(right_scroll),
            _subs: subs,
        });
        // Park the left cursor on this window's own workspace so the tab column
        // opens on something useful.
        let layout = self.switcher_layout(cx);
        let here = self.workspace;
        if let Some(at) = layout
            .nav
            .iter()
            .position(|&(g, r)| layout.groups[g].rows[r].id == here)
            && let Some(sw) = self.switcher.as_mut()
        {
            sw.left_sel = at;
        }
        self.refresh_orphan_panes(cx);
        cx.notify();
    }

    /// List the local daemon's panes and keep the ones no workspace holds.
    /// The query is blocking daemon I/O, so it runs off the UI thread; the
    /// filter runs back on it, where the machine mirror lives.
    ///
    /// Local on purpose: a remote machine's orphans belong to its own daemon,
    /// and routing a listing per host is what the CLI's reaper already does.
    fn refresh_orphan_panes(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let listed = cx
                .background_spawn(async move { tty7_core::client::PaneClient::local().list() })
                .await;
            let listed = match listed {
                Ok(listed) => listed,
                Err(e) => {
                    log::warn!(target: "tty7::switcher", "orphan pane listing failed: {e}");
                    return;
                }
            };
            let _ = this.update(cx, |this, cx| {
                let held = held_local_pane_ids(cx);
                if let Some(sw) = this.switcher.as_mut() {
                    sw.orphans = orphan_panes_of(listed, &held);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Hang up one orphan pane and show what is left. The kill is
    /// fire-and-forget, so the refresh that follows is also the confirmation:
    /// a pane that survived it simply stays on the list.
    fn close_orphan_pane(&mut self, pane_id: u64, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let listed = cx
                .background_spawn(async move {
                    let client = tty7_core::client::PaneClient::local();
                    client.kill(pane_id)?;
                    client.list()
                })
                .await;
            let listed = match listed {
                Ok(listed) => listed,
                Err(e) => {
                    log::warn!(target: "tty7::switcher", "closing orphan %{pane_id} failed: {e}");
                    let _ = this.update(cx, |this, cx| {
                        if let Some(sw) = this.switcher.as_mut() {
                            sw.orphan_failures.insert(pane_id, e.to_string());
                        }
                        cx.notify();
                    });
                    return;
                }
            };
            let _ = this.update(cx, |this, cx| {
                let held = held_local_pane_ids(cx);
                if let Some(sw) = this.switcher.as_mut() {
                    sw.orphan_failures.remove(&pane_id);
                    sw.orphans = orphan_panes_of(listed, &held);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Ctrl+Tab. The first press raises the panel on the tab column with the
    /// previously used tab already highlighted; further presses walk it. Holding
    /// the modifier keeps the panel up, releasing it commits — IDEA's gesture.
    ///
    /// With fewer than two tabs there is nothing to cycle, so the panel opens on
    /// the workspace column and *stays* — no hold, no commit-on-release. The
    /// gesture degrades into "open the switcher" rather than doing nothing.
    pub(crate) fn tab_switch(
        &mut self,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.switcher.is_some() {
            let layout = self.switcher_layout(cx);
            self.switcher_step_right(&layout, forward, window, cx);
            return;
        }
        let n = self.tabs.len();
        let cycling = n >= 2;
        let held = window.modifiers();
        self.open_switcher_in(
            match cycling {
                true => Column::Right,
                false => Column::Left,
            },
            cycling,
            (cycling && held.modified()).then_some(held),
            window,
            cx,
        );
        if cycling && let Some(sw) = self.switcher.as_mut() {
            sw.right_sel = match forward {
                true => 1,
                false => n - 1,
            };
        }
        cx.notify();
    }

    /// Watches the modifiers while a Ctrl+Tab panel is up. Letting go of any
    /// part of the combination that raised it is the commit gesture.
    pub(crate) fn switcher_hold_changed(
        &mut self,
        now: &gpui::Modifiers,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(hold) = self.switcher.as_ref().and_then(|sw| sw.hold) else {
            return;
        };
        if now.modified() && hold.is_subset_of(now) {
            return;
        }
        // The pointer is already on the workspace list or the search box, so
        // the release is the user's hand leaving the keyboard, not a pick.
        // Drop the hold and leave the panel up for the mouse to finish in.
        if self
            .switcher
            .as_ref()
            .is_some_and(Switcher::hover_keeps_open)
        {
            self.switcher_release_hold(cx);
            return;
        }
        self.switcher_commit_hold(window, cx);
    }

    /// Called when the modifier that raised the panel comes back up.
    pub(crate) fn switcher_commit_hold(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.switcher.as_ref().and_then(|sw| sw.hold).is_none() {
            return;
        }
        let layout = self.switcher_layout(cx);
        self.switcher_confirm(&layout, false, window, cx);
        // Confirming a tab already closed the panel; anything else (an empty
        // column, a workspace with nothing in it) still has to come down.
        if self.switcher.is_some() {
            self.close_switcher(window, cx);
        }
    }

    /// Drops the hold without acting on it. The modifier release will never
    /// arrive at a window that is no longer focused, so the panel would
    /// otherwise sit there waiting forever.
    pub(crate) fn switcher_release_hold(&mut self, cx: &mut Context<Self>) {
        if let Some(sw) = self.switcher.as_mut()
            && sw.hold.take().is_some()
        {
            cx.notify();
        }
    }

    pub(crate) fn close_switcher(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.switcher.take().is_some() {
            self.focus_active(window, cx);
            cx.notify();
        }
    }

    /// One group, this computer's: the workspaces the store knows about.
    /// Machines enter no more — their shells are tabs of local workspaces now,
    /// and connecting to one happens through the SSH entry points.
    fn switcher_groups(&self, cx: &mut Context<Self>) -> Vec<Group> {
        let now = crate::ui::home::now_secs();
        let current = self.workspace;
        crate::terminal::pane_liveness::sweep(cx);

        let mut groups: Vec<Group> = vec![Group {
            key: String::new(),
            rows: Vec::new(),
        }];
        let slots = crate::ui::windows::menu_order(cx);
        let slot_of = |id: WorkspaceId| slots.iter().position(|(slot, _)| *slot == id);
        {
            let app: &App = cx;
            let store = WorkspaceStore::all(app);
            for w in &store.views {
                // A row's path is on this machine, so this machine's home is
                // what may shorten it (#580).
                let home = crate::ui::path_display::local_home();
                groups[0].rows.push(Row {
                    id: w.id,
                    name: crate::ui::machine_mirror::display_name(app, w)
                        .unwrap_or_else(|| t(L10nKey::WindowUntitled).to_string()),
                    path: crate::ui::machine_mirror::subject_path(app, w)
                        .map(|p| {
                            crate::ui::home::display_path(std::path::Path::new(&p), home.as_deref())
                        })
                        .unwrap_or_default(),
                    when: crate::ui::home::relative_time(now, w.last_active),
                    last_active: w.last_active,
                    live: crate::terminal::pane_liveness::liveness_of(app, w),
                    open: w.open,
                    current: w.id == current,
                    slot: slot_of(w.id),
                    tabs: self.tab_rows_for(w.id, self.switcher_mru(), app),
                });
            }
        }

        // This window's own workspace has to be in the list even when the store
        // has not caught up with it: Ctrl+Tab reaches its tabs through the same
        // left column, and a missing row would leave the panel with nothing to
        // switch between.
        if !groups
            .iter()
            .any(|g| g.rows.iter().any(|r| r.id == current))
            && let Some(slot) = groups.iter().position(|g| g.key.is_empty())
        {
            let app: &App = cx;
            groups[slot].rows.insert(
                0,
                Row {
                    id: current,
                    name: crate::ui::machine_mirror::display_name_for(app, current)
                        .unwrap_or_else(|| t(L10nKey::WindowUntitled).to_string()),
                    path: String::new(),
                    when: crate::ui::home::relative_time(now, now),
                    last_active: now,
                    live: Liveness::Alive,
                    open: true,
                    current: true,
                    slot: slot_of(current),
                    tabs: self.tab_rows_for(current, self.switcher_mru(), app),
                },
            );
        }

        // Workspaces this machine holds that the store has never heard of: the
        // CLI makes them too, and one that never appears here looks to the
        // person who ran `tty7 new` like nothing happened at all. They open
        // like any other row — the id in the tree is the id a window claims.
        if let Some(slot) = groups.iter().position(|g| g.key.is_empty()) {
            // Measured against the rows already listed rather than against the
            // store, which is what put them there: the block above lists this
            // window's own workspace before the store has caught up with it,
            // and two rows under one id would be two ways into one window.
            let listed: Vec<WorkspaceId> = groups
                .iter()
                .flat_map(|g| g.rows.iter().map(|r| r.id))
                .collect();
            let app: &App = cx;
            // Unclaimed *local* workspaces: their paths are on this machine,
            // so this machine's home is the right one to measure them by.
            let local_home = crate::ui::path_display::local_home();
            let rows: Vec<Row> = crate::ui::machine_mirror::unclaimed_local_workspaces(app)
                .into_iter()
                .filter(|ws| !listed.contains(&ws.id))
                .map(|ws| Row {
                    id: ws.id,
                    name: ws.name,
                    path: ws
                        .path
                        .map(|p| {
                            crate::ui::home::display_path(
                                std::path::Path::new(&p),
                                local_home.as_deref(),
                            )
                        })
                        .unwrap_or_default(),
                    when: crate::ui::home::relative_time(now, ws.last_active),
                    last_active: ws.last_active,
                    live: match ws.live {
                        true => Liveness::Alive,
                        false => Liveness::Stopped,
                    },
                    open: false,
                    current: false,
                    slot: None,
                    tabs: self.tab_rows_for(ws.id, self.switcher_mru(), app),
                })
                .collect();
            groups[slot].rows.extend(rows);
        }

        groups
    }

    /// Whether the open switcher lists this window's tabs most recently used
    /// first — the Ctrl-Tab gesture — rather than in strip order.
    fn switcher_mru(&self) -> bool {
        self.switcher.as_ref().is_some_and(|sw| sw.mru)
    }

    /// The tab column's rows for one workspace. This window's own workspace has
    /// live in-memory tabs (MRU order); every other
    /// workspace comes out of the machine mirror, which is the only view this
    /// process has of windows it does not own.
    ///
    /// `mru` orders this window's own tabs most recently used first instead of
    /// in strip order; other workspaces' tabs come in the order they have.
    pub(crate) fn tab_rows_for(&self, id: WorkspaceId, mru: bool, cx: &App) -> Vec<TabRow> {
        if id == self.workspace {
            let order = match mru {
                true => self.tabs_by_mru(),
                false => (0..self.tabs.len()).collect(),
            };
            return order
                .into_iter()
                .map(|i| {
                    let tab = &self.tabs[i];
                    TabRow {
                        id: tab.tree_id.get(),
                        index: i,
                        label: self.tab_label(tab, i, None, cx),
                        named: tab.name.as_deref().is_some_and(|n| !n.trim().is_empty()),
                        path: tab
                            .pane
                            .terminals()
                            .first()
                            .and_then(|leaf| {
                                let leaf = leaf.read(cx);
                                Some((leaf.cwd()?, leaf.display_home(cx)))
                            })
                            .map(|(p, home)| crate::ui::home::display_path(&p, home.as_deref()))
                            .unwrap_or_default(),
                        ssh: self.tab_ssh_dot(tab, cx),
                        active: i == self.active,
                    }
                })
                .collect();
        }

        let Some((views, active)) = crate::ui::machine_mirror::tab_views_for(cx, id) else {
            return Vec::new();
        };
        // These rows describe a workspace on this computer, and the cwds they
        // carry are its. Only its home may shorten them (#580).
        let home = crate::ui::path_display::home_for_host(crate::core::session::HostId::LOCAL);
        views
            .into_iter()
            .enumerate()
            .map(|(i, v)| TabRow {
                label: tab_view_label(&v, i, home.as_deref()),
                // The label only stands in for the path when it came *from* the
                // path; a name leaves the location still worth printing.
                named: v.name.as_deref().is_some_and(|n| !n.trim().is_empty()),
                path: v
                    .cwd
                    .as_deref()
                    .map(|p| {
                        crate::ui::home::display_path(std::path::Path::new(p), home.as_deref())
                    })
                    .unwrap_or_default(),
                ssh: None,
                active: Some(v.id) == active,
                index: i,
                id: v.id,
            })
            .collect()
    }

    /// Builds one frame's worth of panel: the groups, and the flat left
    /// column the arrow keys walk.
    fn switcher_layout(&self, cx: &mut Context<Self>) -> Layout {
        let groups = self.switcher_groups(cx);
        let query = self
            .switcher
            .as_ref()
            .map(|sw| sw.text(cx))
            .unwrap_or_default();
        let nav = flatten(&groups, &query);
        Layout { groups, nav }
    }

    fn switcher_open(
        &mut self,
        row: RowRef,
        new_window: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_switcher(window, cx);
        if new_window {
            crate::ui::windows::open(cx, Some(row.id));
        } else {
            self.reveal_workspace(row.id, window, cx);
        }
    }

    fn switcher_rename(&mut self, id: WorkspaceId, window: &mut Window, cx: &mut Context<Self>) {
        let current = crate::ui::machine_mirror::display_name_for(cx, id).unwrap_or_default();
        let input = Self::rename_box(current, window, cx);
        let sub = cx.subscribe_in(
            &input,
            window,
            move |this, _input, ev: &InputEvent, window, cx| match ev {
                InputEvent::PressEnter { .. } | InputEvent::Blur => {
                    this.switcher_commit_rename(window, cx)
                }
                _ => {}
            },
        );
        if let Some(sw) = self.switcher.as_mut() {
            sw.renaming = Some((id, input));
            sw._subs.push(sub);
        }
        cx.notify();
    }

    fn switcher_commit_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((id, input)) = self.switcher.as_mut().and_then(|sw| sw.renaming.take()) else {
            return;
        };
        let value = input.read(cx).value().trim().to_string();
        crate::ui::tree_sync::rename_workspace(cx, id, (!value.is_empty()).then_some(value));
        crate::ui::windows::refresh_menu(cx);
        if id == self.workspace {
            self.sync_window_title(window, cx);
        }
        if let Some(sw) = self.switcher.as_ref() {
            sw.query.update(cx, |state, cx| state.focus(window, cx));
        }
        cx.notify();
    }

    /// `⌘⇧N` and the footer button. Raises the switcher if it is down and
    /// flips the card to the create form — so `⌘⇧N`, a name, then Enter is a
    /// fresh local workspace.
    pub(crate) fn open_workspace_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.switcher.is_none() {
            self.open_switcher(window, cx);
        }
        self.switcher_to_form(window, cx);
    }

    fn switcher_to_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = cx.new(|cx| {
            InputState::new(window, cx).placeholder(t(L10nKey::SwitcherFormNamePlaceholder))
        });
        // Create is enabled by what the box says, so the card redraws as it
        // goes from blank to named and back.
        let name_sub = cx.subscribe_in(
            &name,
            window,
            |_this, _input, ev: &InputEvent, _window, cx| {
                if matches!(ev, InputEvent::Change) {
                    cx.notify();
                }
            },
        );
        name.update(cx, |state, cx| state.focus(window, cx));
        if let Some(sw) = self.switcher.as_mut() {
            sw.page = Page::Create(CreateForm { name });
            sw._subs.push(name_sub);
        }
        cx.notify();
    }

    fn switcher_back_to_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(sw) = self.switcher.as_mut() {
            sw.page = Page::List;
            let query = sw.query.clone();
            query.update(cx, |state, cx| state.focus(window, cx));
        }
        cx.notify();
    }

    /// Enter or Create on the form. Nothing happens until the name box says
    /// something; the workspace it makes is this computer's.
    fn switcher_form_create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = {
            let Some(sw) = self.switcher.as_ref() else {
                return;
            };
            let Page::Create(form) = &sw.page else {
                return;
            };
            form.name(cx)
        };
        let Some(name) = name else {
            return;
        };
        self.close_switcher(window, cx);
        self.switch_workspace(None, window, cx);
        self.name_fresh_workspace(Some(name), window, cx);
    }

    /// Names the workspace this window just created and switched to.
    pub(crate) fn name_fresh_workspace(
        &mut self,
        name: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(name) = name else {
            return;
        };
        crate::ui::tree_sync::name_new_workspace(cx, self.workspace, name);
        crate::ui::windows::refresh_menu(cx);
        self.sync_window_title(window, cx);
    }

    /// Arrow keys and Enter for the panel. These run ahead of the text input's
    /// own `MoveUp`/`MoveDown` bindings, so anything handled here must stop
    /// propagating or the cursor jumps inside the search box instead.
    fn on_switcher_key(
        &mut self,
        ev: &gpui::KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(sw) = self.switcher.as_ref() else {
            return;
        };
        if matches!(sw.page, Page::Create(_)) {
            self.on_form_key(ev, window, cx);
            return;
        }
        let (key, mods) = (ev.keystroke.key.as_str(), ev.keystroke.modifiers);
        if key == "escape" {
            cx.stop_propagation();
            // A rename in progress is the smaller thing to back out of; the
            // panel itself only closes on a second press.
            if let Some(sw) = self.switcher.as_mut()
                && sw.renaming.take().is_some()
            {
                let query = sw.query.clone();
                query.update(cx, |state, cx| state.focus(window, cx));
                cx.notify();
                return;
            }
            self.close_switcher(window, cx);
            return;
        }
        // A rename box owns every key while it is up.
        if sw.renaming.is_some() {
            return;
        }
        let column = sw.column;
        let layout = self.switcher_layout(cx);
        match key_intent(key, mods) {
            // Escape already returned above; closing again is harmless and
            // beats a panic in the render path if that ever stops being true.
            Key::Close => self.close_switcher(window, cx),
            Key::Pass => {}
            Key::Step(forward) => {
                cx.stop_propagation();
                match column {
                    Column::Left => self.switcher_step_left(&layout, forward, window, cx),
                    Column::Right => self.switcher_step_right(&layout, forward, window, cx),
                }
            }
            // Once there is a query, left and right belong to the caret in the
            // search box; Tab is then the way across.
            Key::ToColumn(Column::Left) if column == Column::Right && sw.text(cx).is_empty() => {
                cx.stop_propagation();
                self.switcher_focus(Column::Left, cx);
            }
            Key::ToColumn(Column::Right) if column == Column::Left && sw.text(cx).is_empty() => {
                let has_tabs = layout
                    .subject_row(sw.left_sel)
                    .is_some_and(|r| !r.tabs.is_empty());
                if has_tabs {
                    cx.stop_propagation();
                    self.switcher_focus(Column::Right, cx);
                }
            }
            Key::ToColumn(_) => {}
            Key::Tab(forward) => {
                cx.stop_propagation();
                self.switcher_step_right(&layout, forward, window, cx);
            }
            Key::Confirm(new_window) => {
                cx.stop_propagation();
                self.switcher_confirm(&layout, new_window, window, cx);
            }
        }
    }

    /// The create form's keys. Characters fall through to the name input;
    /// everything structural is decided here, ahead of the input's own
    /// bindings, so it has to stop propagating whatever it handles.
    fn on_form_key(
        &mut self,
        ev: &gpui::KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (key, mods) = (ev.keystroke.key.as_str(), ev.keystroke.modifiers);
        let bare = !mods.alt && !mods.function && !mods.control && !mods.secondary();
        match key {
            // Escape backs out one step: the form folds back into the list,
            // and a second press closes the panel.
            "escape" => {
                cx.stop_propagation();
                self.switcher_back_to_list(window, cx);
            }
            "enter" if bare => {
                cx.stop_propagation();
                self.switcher_form_create(window, cx);
            }
            _ => {}
        }
    }

    /// The anchor a row wears while it is the selected one, so stepping the
    /// cursor with the keyboard carries the column to it.
    fn switcher_anchor(&self, column: Column, picked: bool) -> Option<gpui::ScrollAnchor> {
        let sw = self.switcher.as_ref()?;
        picked.then(|| match column {
            Column::Left => sw.left_anchor.clone(),
            Column::Right => sw.right_anchor.clone(),
        })
    }

    /// Moves the left cursor to a clicked row so the tab column follows it.
    /// Deliberately not wired to hover — the tab column swapping out from under
    /// the pointer on the way to somewhere else is noise, not a preview.
    fn switcher_point_at(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(sw) = self.switcher.as_mut() else {
            return;
        };
        if sw.left_sel == at && sw.column == Column::Left {
            return;
        }
        sw.left_sel = at;
        sw.right_sel = 0;
        sw.column = Column::Left;
        cx.notify();
    }

    /// Aims the tab cursor at one row, without acting on it.
    fn switcher_point_tab(&mut self, nth: usize, cx: &mut Context<Self>) {
        if let Some(sw) = self.switcher.as_mut() {
            sw.column = Column::Right;
            sw.right_sel = nth;
            cx.notify();
        }
    }

    fn switcher_focus(&mut self, column: Column, cx: &mut Context<Self>) {
        if let Some(sw) = self.switcher.as_mut() {
            sw.column = column;
        }
        cx.notify();
    }

    fn switcher_step_left(
        &mut self,
        layout: &Layout,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let n = layout.nav.len();
        let Some(sw) = self.switcher.as_mut() else {
            return;
        };
        if n == 0 {
            return;
        }
        sw.column = Column::Left;
        sw.left_sel = step(sw.left_sel.min(n - 1), n, forward);
        // A different workspace means a different tab column.
        sw.right_sel = 0;
        let anchor = sw.left_anchor.clone();
        anchor.scroll_to(window, cx);
        cx.notify();
    }

    fn switcher_step_right(
        &mut self,
        layout: &Layout,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let sel = self.switcher.as_ref().map(|sw| sw.left_sel).unwrap_or(0);
        let query = self
            .switcher
            .as_ref()
            .map(|sw| sw.text(cx))
            .unwrap_or_default();
        let n = layout
            .subject_row(sel)
            .map(|row| visible_tabs(row, &query).len())
            .unwrap_or(0);
        let Some(sw) = self.switcher.as_mut() else {
            return;
        };
        if n == 0 {
            return;
        }
        sw.column = Column::Right;
        sw.right_sel = step(sw.right_sel.min(n - 1), n, forward);
        let anchor = sw.right_anchor.clone();
        anchor.scroll_to(window, cx);
        cx.notify();
    }

    fn switcher_confirm(
        &mut self,
        layout: &Layout,
        new_window: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(sw) = self.switcher.as_ref() else {
            return;
        };
        let (sel, column, right_sel) = (sw.left_sel, sw.column, sw.right_sel);
        if column == Column::Right {
            let query = sw.text(cx);
            let Some(row) = layout.subject_row(sel) else {
                return;
            };
            let Some(tab) = visible_tabs(row, &query)
                .get(right_sel)
                .and_then(|i| row.tabs.get(*i))
            else {
                return;
            };
            let (ws, id) = (row.id, tab.id);
            self.switcher_open_tab(ws, id, new_window, window, cx);
            return;
        }
        if let Some(&(g, r)) = layout.nav.get(sel) {
            let group = &layout.groups[g];
            let row = RowRef::of(&group.rows[r]);
            self.switcher_open(row, new_window, window, cx);
        }
    }

    fn switcher_open_tab(
        &mut self,
        ws: WorkspaceId,
        tab: TabId,
        new_window: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_switcher(window, cx);
        self.go_to_tab(ws, tab, new_window, window, cx);
    }

    /// Activates one tab of `ws`, wherever that workspace happens to live.
    pub(crate) fn go_to_tab(
        &mut self,
        ws: WorkspaceId,
        tab: TabId,
        new_window: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if new_window {
            crate::ui::windows::open_at_tab(cx, ws, tab);
            return;
        }
        if ws == self.workspace {
            self.activate_tree_tab(tab, window, cx);
            return;
        }
        // A workspace that already has a window belongs to that window; anything
        // else comes here, the same as picking the workspace itself.
        if crate::ui::windows::WindowRegistry::window_for(cx, ws).is_some() {
            crate::ui::windows::open_at_tab(cx, ws, tab);
            return;
        }
        self.switch_workspace(Some(ws), window, cx);
        self.activate_tree_tab(tab, window, cx);
    }

    pub(crate) fn render_switcher(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let sw = self.switcher.as_ref()?;
        let scrim = crate::ui::presets::scrim_fill(cx);
        let card = match &sw.page {
            Page::Create(form) => self.render_create_card(form, window, cx),
            Page::List => self.render_list_card(window, cx),
        };
        Some(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_start()
                .justify_center()
                .pt(px(CARD_TOP))
                .bg(scrim)
                .key_context("Switcher")
                .on_action(cx.listener(|this, _: &SwitcherAcross, window, cx| {
                    let layout = this.switcher_layout(cx);
                    this.switcher_step_right(&layout, true, window, cx);
                }))
                .on_action(cx.listener(|this, _: &SwitcherAcrossBack, window, cx| {
                    let layout = this.switcher_layout(cx);
                    this.switcher_step_right(&layout, false, window, cx);
                }))
                .on_key_down(cx.listener(Self::on_switcher_key))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, window, cx| {
                        // The scrim covers the whole window, the tile that
                        // opens the switcher included. Without this the press
                        // dismissed here and then carried on down to that
                        // tile, whose click toggled the switcher straight back
                        // open — so clicking it a second time looked like it
                        // did nothing. A dismissing click is spent on the
                        // dismissal and reaches nothing beneath it.
                        cx.stop_propagation();
                        this.close_switcher(window, cx)
                    }),
                )
                .child(
                    div()
                        .id("switcher-card")
                        .occlude()
                        .on_hover(cx.listener(|this, hovered: &bool, _window, _cx| {
                            if let Some(sw) = this.switcher.as_mut() {
                                sw.hover_card = *hovered;
                            }
                        }))
                        .child(card),
                )
                .into_any_element(),
        )
    }

    fn render_list_card(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let sw = self.switcher.as_ref().expect("only rendered while up");
        let (sel, column) = (sw.left_sel, sw.column);
        let (left_scroll, right_scroll) = (sw.left_scroll.clone(), sw.right_scroll.clone());
        let layout = self.switcher_layout(cx);

        let theme = cx.theme();
        let border = theme.border;

        let mut list = v_flex().gap(px(1.));
        for (at, &(g, r)) in layout.nav.iter().enumerate() {
            let picked = sel == at && column == Column::Left;
            let group = &layout.groups[g];
            list = list.child(self.render_row(&group.rows[r], picked, Some(at), cx));
        }
        if layout.nav.is_empty() {
            list = list.child(
                div()
                    .px(px(ROW_PAD))
                    .py(px(14.))
                    .text_size(gpui::rems(13. / 16.))
                    .text_color(cx.theme().muted_foreground)
                    .child(t(L10nKey::SwitcherNoMatch)),
            );
        }
        // Orphan panes belong to the machine, not to a workspace, so they are
        // not rows and join no navigation — the bottom of the workspace list
        // is simply where a user looking for them finds them (#596). A search
        // narrows the panel to workspaces, and the box steps out of the way
        // for one.
        if !sw.orphans.is_empty() && sw.text(cx).is_empty() {
            list = list.child(self.render_orphan_panes(cx));
        }

        // Fixed height, not fit-to-content: the tab column changes length every
        // time the left cursor moves, and a card that resizes under the pointer
        // is unusable.
        // The card is fixed-size by design — a panel that resizes under the
        // pointer is unusable — but it still has to fit the window it floats
        // over. Below its natural size it takes what there is.
        let viewport = window.viewport_size();
        let card_w = CARD_W
            .min(viewport.width.as_f32() - 2. * CARD_MARGIN)
            .max(320.);
        let body_h = BODY_H
            .min(viewport.height.as_f32() - CARD_TOP - CARD_CHROME_H - CARD_MARGIN)
            .max(120.);
        let body = div()
            .flex()
            .flex_row()
            .items_stretch()
            .h(px(body_h))
            // Both columns scroll once the lists outrun the card, and neither
            // said so. The border moves out to the column so it stays put
            // while the rows underneath it move.
            .child(
                v_flex()
                    .w(px(LEFT_W.min(card_w * 0.5)))
                    .flex_shrink_0()
                    .border_r_1()
                    .border_color(border)
                    .child(crate::ui::scrollbar::with_vertical_scrollbar(
                        "switcher-workspaces-scrollbar",
                        div()
                            .id("switcher-workspaces")
                            .track_scroll(&left_scroll)
                            .size_full()
                            .overflow_y_scroll()
                            .p(px(COLUMN_PAD))
                            .child(list),
                        &left_scroll,
                    )),
            )
            .child(
                v_flex()
                    .id("switcher-tab-column")
                    .flex_1()
                    .min_w_0()
                    .on_hover(cx.listener(|this, hovered: &bool, _window, _cx| {
                        if let Some(sw) = this.switcher.as_mut() {
                            sw.hover_tabs = *hovered;
                        }
                    }))
                    .child(crate::ui::scrollbar::with_vertical_scrollbar(
                        "switcher-tabs-scrollbar",
                        div()
                            .id("switcher-tabs")
                            .track_scroll(&right_scroll)
                            .size_full()
                            .overflow_y_scroll()
                            .p(px(COLUMN_PAD))
                            .child(self.render_tabs(&layout, sel, column, cx)),
                        &right_scroll,
                    )),
            );

        v_flex()
            .w(px(card_w))
            .map(|panel| crate::ui::theme::floating_surface(panel, cx))
            .rounded(px(CARD_RADIUS))
            .overflow_hidden()
            .child(self.render_search(cx))
            .child(body)
            .child(self.render_footer(cx))
            .into_any_element()
    }

    fn render_search(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let (muted, border) = (theme.muted_foreground, theme.border);
        h_flex()
            .items_center()
            .gap(px(10.))
            .pl(px(18.))
            .pr(px(14.))
            .h(px(SEARCH_H))
            .border_b_1()
            .border_color(border)
            .child(Icon::new(IconName::Search).size(px(12.)).text_color(muted))
            .child(
                div().flex_1().min_w_0().children(
                    self.switcher
                        .as_ref()
                        .map(|sw| Input::new(&sw.query).appearance(false).pl_0()),
                ),
            )
            .child(keycap("esc", cx))
    }

    fn render_footer(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let (fg, muted, border) = (theme.foreground, theme.muted_foreground, theme.border);
        let hover = hover_fill(cx);
        let holding = self.switcher.as_ref().is_some_and(|sw| sw.hold.is_some());
        // With a query in the box, ← and → belong to the caret and Tab becomes
        // the way across. That remap is deliberate, and until now it was also
        // silent: arrows simply stopped working with nothing said.
        let filtering = self
            .switcher
            .as_ref()
            .is_some_and(|sw| !sw.text(cx).trim().is_empty());
        let hint = |keys: Vec<AnyElement>, label: String| {
            h_flex()
                .items_center()
                .gap(px(6.))
                .children(keys)
                .child(label)
                .into_any_element()
        };
        let mut hints: Vec<AnyElement> = Vec::new();
        if holding {
            hints.push(
                div()
                    .child(t(L10nKey::SwitcherHoldToSwitch))
                    .into_any_element(),
            );
        } else {
            if filtering {
                hints.push(
                    div()
                        .child(t(L10nKey::SwitcherTabToCrossColumns))
                        .into_any_element(),
                );
            }
            hints.push(hint(
                vec![keycap("↑", cx), keycap("↓", cx)],
                t(L10nKey::SwitcherHintNavigate).to_string(),
            ));
            hints.push(hint(
                vec![keycap("↵", cx)],
                t(L10nKey::SwitcherHintOpen).to_string(),
            ));
            hints.push(hint(
                vec![
                    keycap(crate::ui::keymap::secondary_glyph(), cx),
                    keycap("↵", cx),
                ],
                t(L10nKey::SwitcherHintNewWindow).to_string(),
            ));
        }
        h_flex()
            .items_center()
            .justify_between()
            .gap(px(16.))
            .border_t_1()
            .border_color(border)
            .h(px(FOOTER_H))
            .pl(px(8.))
            .pr(px(10.))
            .child(
                h_flex()
                    .id("switcher-new-workspace")
                    .flex_shrink_0()
                    .items_center()
                    .gap(px(8.))
                    .h(px(28.))
                    .px(px(10.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .hover(move |r| r.bg(hover))
                    .text_size(gpui::rems(12.5 / 16.))
                    .text_color(fg)
                    .child(Icon::new(IconName::Plus).size(px(10.)).text_color(muted))
                    .child(t(L10nKey::AppMenuNewWorkspace))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.switcher_to_form(window, cx);
                    })),
            )
            .child(
                h_flex()
                    .min_w_0()
                    .overflow_hidden()
                    .items_center()
                    .gap(px(16.))
                    .text_size(gpui::rems(11.5 / 16.))
                    .text_color(muted)
                    .children(hints),
            )
    }

    /// The orphan block under the local group (#596): one line per pane no
    /// window holds — id, owner, where it runs — and the way to stop it.
    fn render_orphan_panes(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let Some(switcher) = self.switcher.as_ref() else {
            return v_flex();
        };
        // Resolved up front, while `cx` can still be borrowed as an `App`: the
        // render loop below needs it mutably for the Close listener.
        let lines: Vec<(u64, String, Option<String>)> = switcher
            .orphans
            .iter()
            .map(|orphan| {
                let mut bits = vec![format!("%{}", orphan.pane_id)];
                if let Some(owner) = &orphan.owner {
                    bits.push(owner_label(owner, workspace_name_of(owner, cx)));
                }
                if let Some(cwd) = &orphan.cwd {
                    bits.push(cwd.clone());
                } else if !orphan.title.is_empty() {
                    bits.push(orphan.title.clone());
                }
                (
                    orphan.pane_id,
                    bits.join(" · "),
                    switcher.orphan_failures.get(&orphan.pane_id).cloned(),
                )
            })
            .collect();
        let mut list = v_flex().gap(px(2.));
        for (pane_id, line, failure) in lines {
            list = list.child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.))
                    // The text takes the slack and gives it back: without
                    // `min_w_0` a flex child refuses to shrink below its
                    // content, and one long cwd pushed the Close button past
                    // the edge of the card — the row named a pane the user
                    // then had no way to stop.
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(gpui::rems(11. / 16.))
                            .text_color(theme.foreground)
                            .child(line)
                            .when_some(failure, |el, failure| {
                                el.child(div().truncate().text_color(theme.danger).child(failure))
                            }),
                    )
                    .child(
                        div().flex_shrink_0().child(
                            Button::new(gpui::SharedString::from(format!(
                                "switcher-close-orphan:{pane_id}"
                            )))
                            .label(t(L10nKey::Close))
                            .ghost()
                            .xsmall()
                            .on_click(cx.listener(
                                move |this, _, _window, cx| {
                                    this.close_orphan_pane(pane_id, cx);
                                },
                            )),
                        ),
                    ),
            );
        }
        v_flex()
            .gap(px(4.))
            .mx(px(4.))
            .mt(px(6.))
            .mb(px(2.))
            .px(px(10.))
            .py(px(8.))
            .rounded(crate::ui::rounding::ROW_RADIUS)
            .border_1()
            .border_color(theme.border)
            .child(
                div()
                    .text_size(gpui::rems(11. / 16.))
                    .text_color(theme.muted_foreground)
                    .child(t(L10nKey::SwitcherOrphanPanes)),
            )
            .child(list)
    }

    fn render_row(
        &self,
        row: &Row,
        picked: bool,
        nav_at: Option<usize>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if let Some(sw) = self.switcher.as_ref()
            && let Some((id, input)) = sw.renaming.as_ref()
            && *id == row.id
        {
            return h_flex()
                .id(("switcher-rename", row.id.element_key() as usize))
                .items_center()
                .h(px(WS_ROW_H))
                .px(px(ROW_PAD))
                .rounded(px(LIST_RADIUS))
                .bg(hover_fill(cx))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(Input::new(input).appearance(false).xsmall())
                .into_any_element();
        }

        let theme = cx.theme();
        let (fg, muted) = (theme.foreground, theme.muted_foreground);
        // The picked row is a neutral step of the popover's own ladder, not
        // a solid accent slab: it is where the cursor is, not an action, and
        // a saturated block with white text was the loudest thing on screen.
        // The row keeps its own inks, so a warning still reads as one.
        let sf = rungs(cx);
        let (hover, picked_bg) = (gpui::rgb(sf.hover), gpui::rgb(sf.selected));
        let rref = RowRef::of(row);
        let click_ref = rref.clone();
        let menu_ref = rref.clone();
        let ctx_ref = rref.clone();
        let app = cx.entity().downgrade();
        let app2 = app.clone();
        let key = row.id.element_key() as usize;
        let holding = self.switcher.as_ref().is_some_and(|sw| sw.hold.is_some());

        let badge = if row.current {
            Some(t(L10nKey::SwitcherThisWindow))
        } else if row.open {
            Some(t(L10nKey::SwitcherOpen))
        } else {
            None
        };

        // Two lines rather than one: the left column is only LEFT_W wide, and a
        // workspace name plus path plus badge plus timestamp on one row pushes
        // the trailing pieces straight out over the divider. The second line
        // leads with the machine the workspace lives on — the flat list's only
        // grouping.
        let mut meta = vec![t(L10nKey::SwitcherLocalHost).to_string()];
        if !row.path.is_empty() {
            meta.push(row.path.clone());
        }
        let initial: String = row
            .name
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "~".to_string());
        let avatar = div()
            .relative()
            .flex_shrink_0()
            .size(px(WS_AVATAR))
            .child(
                div()
                    .size(px(WS_AVATAR))
                    .rounded_full()
                    .bg(theme.secondary)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(gpui::rems(11. / 16.))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(fg.opacity(0.6))
                    .child(initial),
            );

        let line = h_flex()
            .id(("switcher-row", key))
            .group("switcher-row")
            .items_center()
            .gap(px(10.))
            .h(px(WS_ROW_H))
            .flex_shrink_0()
            .px(px(ROW_PAD))
            .rounded(px(LIST_RADIUS))
            .overflow_hidden()
            .cursor_pointer()
            .when(picked, |r| r.bg(picked_bg))
            .anchor_scroll(self.switcher_anchor(Column::Left, picked))
            .hover(move |r| r.bg(if picked { picked_bg } else { hover }))
            .child(avatar)
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(
                        h_flex()
                            .items_center()
                            .gap(px(6.))
                            .min_w_0()
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(gpui::rems(13. / 16.))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(fg)
                                    .child(row.name.clone()),
                            )
                            // The workspace's number — what Go to Workspace N
                            // and the Workspaces menu call it — so the slot a
                            // shortcut reaches can be read off the list that
                            // does not sort by it (#760).
                            .children(row.slot.map(|slot| {
                                div()
                                    .flex_shrink_0()
                                    .text_size(gpui::rems(11. / 16.))
                                    .text_color(muted)
                                    .child((slot + 1).to_string())
                            })),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .min_w_0()
                            .text_size(gpui::rems(11.5 / 16.))
                            .text_color(muted)
                            // The path gives way first and the timestamp
                            // never does: with both in one truncating string
                            // the row ended in `~/repo/025/tty7 · …` every
                            // time, a dangling dot where the time had been.
                            .child(div().min_w_0().truncate().child(meta.join("  ·  ")))
                            .when(!row.when.is_empty(), |line| {
                                line.child(
                                    div()
                                        .flex_shrink_0()
                                        .whitespace_nowrap()
                                        .child(format!("  ·  {}", row.when)),
                                )
                            }),
                    ),
            )
            // Tab count over state, both words rather than chips: a filled
            // pill reads as a button, and these are states.
            .child(
                v_flex()
                    .flex_shrink_0()
                    .items_end()
                    .gap(px(2.))
                    .text_size(gpui::rems(11.5 / 16.))
                    .text_color(muted)
                    // In words, the way the tab column's header says it: a
                    // bare `1` here sat a few pixels from the slot number after
                    // the name, and the two read as the same thing twice.
                    .when(!row.tabs.is_empty(), |c| c.child(tab_count(row.tabs.len())))
                    .children(badge.map(|label| {
                        div()
                            .text_size(gpui::rems(11. / 16.))
                            .text_color(muted)
                            .child(label)
                    })),
            )
            .child(
                div()
                    .invisible()
                    .flex_shrink_0()
                    .group_hover("switcher-row", |x| x.visible())
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        crate::ui::tab_strip::hit_target(
                            Button::new(("switcher-row-more", key))
                                .icon(IconName::Ellipsis)
                                .ghost()
                                .xsmall(),
                        )
                        .tooltip(t(L10nKey::TabTooltipMore))
                        .dropdown_menu(move |menu, _window, _cx| {
                            row_menu(menu, &menu_ref, app.clone())
                        }),
                    ),
            )
            .on_click(cx.listener(move |this, ev: &ClickEvent, window, cx| {
                // One click aims the tab column at this workspace; opening it
                // takes a second click, Enter, or the platform modifier.
                if let Some(at) = nav_at {
                    this.switcher_point_at(at, cx);
                }
                let modified = ev.modifiers().secondary();
                if ev.click_count() >= 2 || modified {
                    this.switcher_open(click_ref.clone(), modified, window, cx);
                }
            }));

        // A held Ctrl makes every click a right click on macOS. Drop the menu
        // and take the right-button press as the pick instead, or clicking
        // during the gesture does nothing at all.
        match holding {
            true => line
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, _: &MouseDownEvent, _window, cx| {
                        cx.stop_propagation();
                        if let Some(at) = nav_at {
                            this.switcher_point_at(at, cx);
                        }
                    }),
                )
                .into_any_element(),
            false => line
                .context_menu(move |menu, _window, _cx| {
                    row_menu(menu, &ctx_ref, app2.clone())
                })
                .into_any_element(),
        }
    }

    /// The "New Workspace" form: a name for a workspace on this computer.
    fn render_create_card(
        &self,
        form: &CreateForm,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let border = theme.border;
        let (fg, muted) = (theme.foreground, theme.muted_foreground);
        let sf = rungs(cx);
        let viewport = window.viewport_size();
        let card_w = FORM_W
            .min(viewport.width.as_f32() - 2. * CARD_MARGIN)
            .max(320.);

        let header = h_flex()
            .items_center()
            .gap(px(6.))
            .h(px(SEARCH_H))
            .px(px(8.))
            .border_b_1()
            .border_color(border)
            .child(
                crate::ui::tab_strip::hit_target(
                    Button::new("switcher-form-back")
                        .icon(IconName::ChevronLeft)
                        .ghost()
                        .xsmall()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.switcher_back_to_list(window, cx);
                        })),
                )
                .tooltip(t(L10nKey::SwitcherFormBack)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(gpui::rems(13. / 16.))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(fg)
                    .child(t(L10nKey::AppMenuNewWorkspace)),
            )
            .child(div().pr(px(6.)).child(keycap("esc", cx)));

        let label_col = |text: &'static str| {
            div()
                .w(px(52.))
                .flex_shrink_0()
                .text_size(gpui::rems(13. / 16.))
                .text_color(muted)
                .child(text)
        };
        // The other cards' well — no outline, the faint fill is the shape —
        // so this form and the worktree prompt draw a field the same way.
        let well = crate::ui::dialog::well_fill(cx);
        let field = |inner: gpui::Div| {
            inner
                .flex_1()
                .min_w_0()
                .items_center()
                .gap(px(6.))
                .px(px(8.))
                .h(px(crate::ui::dialog::FIELD_H))
                .rounded(crate::ui::rounding::ROW_RADIUS)
                .bg(well)
        };

        let name_row = h_flex()
            .items_center()
            .gap(px(8.))
            .child(label_col(t(L10nKey::SwitcherFormName)))
            .child(field(h_flex()).child(Input::new(&form.name).appearance(false).small()));

        // The same button row as the other cards.
        let footer = crate::ui::dialog::footer(cx)
            .child(crate::ui::dialog::button(
                "switcher-form-cancel",
                t(L10nKey::Cancel),
                crate::ui::dialog::Tone::Secondary,
                true,
                sf,
                cx,
                cx.listener(|this, _, window, cx| this.switcher_back_to_list(window, cx)),
            ))
            .child(crate::ui::dialog::button(
                "switcher-form-create",
                t(L10nKey::SwitcherFormCreate),
                crate::ui::dialog::Tone::Primary,
                form.name(cx).is_some(),
                sf,
                cx,
                cx.listener(|this, _, window, cx| this.switcher_form_create(window, cx)),
            ));

        v_flex()
            .w(px(card_w))
            .map(|panel| crate::ui::theme::floating_surface(panel, cx))
            .rounded(px(CARD_RADIUS))
            .overflow_hidden()
            .child(header)
            .child(
                v_flex()
                    .px(px(crate::ui::dialog::INSET))
                    .pt(px(16.))
                    .pb(px(18.))
                    .child(name_row),
            )
            .child(footer)
            .into_any_element()
    }

    /// The right-hand column: the tabs of whichever workspace the left column
    /// is sitting on.
    fn render_tabs(
        &self,
        layout: &Layout,
        sel: usize,
        column: Column,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let (fg, muted) = (theme.foreground, theme.muted_foreground);
        let note = |text: String| {
            div()
                .px(px(ROW_PAD))
                .py(px(14.))
                .text_size(gpui::rems(13. / 16.))
                .text_color(muted)
                .child(text)
                .into_any_element()
        };

        let Some(row) = layout.subject_row(sel) else {
            return note(t(L10nKey::SwitcherPickAWorkspace).to_string());
        };
        if row.tabs.is_empty() {
            return note(t(L10nKey::SwitcherNoTabs).to_string());
        }

        let query = self
            .switcher
            .as_ref()
            .map(|sw| sw.text(cx))
            .unwrap_or_default();
        let hits = visible_tabs(row, &query);
        if hits.is_empty() {
            return note(t(L10nKey::SwitcherNoTabMatch).to_string());
        }

        let sf = rungs(cx);
        let (hover, picked_bg) = (gpui::rgb(sf.hover), gpui::rgb(sf.selected));
        let right_sel = self.switcher.as_ref().map(|sw| sw.right_sel).unwrap_or(0);
        let holding = self.switcher.as_ref().is_some_and(|sw| sw.hold.is_some());
        let ws = row.id;

        let mut list = v_flex().gap(px(1.)).child(
            h_flex()
                .items_center()
                .gap(px(6.))
                .h(px(HOST_H))
                .flex_shrink_0()
                .px(px(ROW_PAD))
                .text_size(gpui::rems(11.5 / 16.))
                .text_color(muted)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .child(row.name.clone()),
                )
                .child(div().flex_shrink_0().child(tab_count(row.tabs.len()))),
        );

        for (nth, i) in hits.iter().enumerate() {
            let tab = &row.tabs[*i];
            let picked = nth == right_sel && column == Column::Right;
            let (id, index) = (tab.id, tab.index);
            // A tab someone named shows its path as the second line; a tab
            // named by its directory already shows that place in the label.
            let meta = (tab.named && !tab.path.is_empty()).then(|| tab.path.clone());

            list = list.child(
                h_flex()
                    .id(("switcher-tab", index))
                    .items_center()
                    .gap(px(10.))
                    .h(px(TAB_ROW_H))
                    .flex_shrink_0()
                    .px(px(ROW_PAD))
                    .rounded(px(LIST_RADIUS))
                    .overflow_hidden()
                    .cursor_pointer()
                    .when(picked, |r| r.bg(picked_bg))
                    .anchor_scroll(self.switcher_anchor(Column::Right, picked))
                    .hover(move |r| r.bg(if picked { picked_bg } else { hover }))
                    .child(self.tab_avatar(
                        ("switcher-avatar", index),
                        tab.ssh,
                        TAB_AVATAR,
                        cx,
                    ))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap(px(1.))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(gpui::rems(13. / 16.))
                                    .when(tab.active, |d| d.font_weight(gpui::FontWeight::MEDIUM))
                                    .text_color(fg)
                                    .child(tab.label.clone()),
                            )
                            .children(meta.map(|meta| {
                                div()
                                    .truncate()
                                    .text_size(gpui::rems(11.5 / 16.))
                                    .text_color(muted)
                                    .child(meta)
                            })),
                    )
                    .when(tab.active, |r| {
                        r.child(
                            div()
                                .flex_shrink_0()
                                .text_size(gpui::rems(11. / 16.))
                                .text_color(muted)
                                .child(t(L10nKey::SwitcherActiveTab)),
                        )
                    })
                    .on_click(cx.listener(move |this, ev: &ClickEvent, window, cx| {
                        this.switcher_open_tab(ws, id, ev.modifiers().secondary(), window, cx)
                    }))
                    // Mid-gesture a click arrives as a right press on macOS. It
                    // aims the cursor; releasing Ctrl is what commits.
                    .when(holding, |line| {
                        line.on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |this, _: &MouseDownEvent, _window, cx| {
                                cx.stop_propagation();
                                this.switcher_point_tab(nth, cx);
                            }),
                        )
                    }),
            );
        }
        list.into_any_element()
    }
}

/// Tab indices of `row` the search leaves visible. A workspace matched by its
/// own name keeps all of them — the search told you which workspace, not which
/// tab.
fn visible_tabs(row: &Row, query: &str) -> Vec<usize> {
    if query.is_empty()
        || row.name.to_lowercase().contains(query)
        || row.path.to_lowercase().contains(query)
    {
        return (0..row.tabs.len()).collect();
    }
    row.tabs
        .iter()
        .enumerate()
        .filter(|(_, t)| t.matches(query))
        .map(|(i, _)| i)
        .collect()
}

impl Row {
    /// How closely the workspace's own name answers `query`, best first: the
    /// name itself, the start of it, anywhere in it, then not at all (the row
    /// is listed for its path or a tab). Every row ties on an empty query.
    fn name_match(&self, query: &str) -> u8 {
        if query.is_empty() {
            return 0;
        }
        let name = self.name.to_lowercase();
        match () {
            _ if name == query => 0,
            _ if name.starts_with(query) => 1,
            _ if name.contains(query) => 2,
            _ => 3,
        }
    }

    /// A workspace stays in the list when its own name or path matches, and
    /// also when any of its tabs does — searching "claude" should surface the
    /// workspaces running one.
    fn matches(&self, query: &str) -> bool {
        self.name.to_lowercase().contains(query)
            || self.path.to_lowercase().contains(query)
            || self.tabs.iter().any(|t| t.matches(query))
    }
}

impl TabRow {
    fn matches(&self, query: &str) -> bool {
        self.label.to_lowercase().contains(query) || self.path.to_lowercase().contains(query)
    }
}

/// Names a tab of a workspace this window does not own.
///
/// The two surfaces used to read different sources and had to be talked into
/// agreeing: a local tab was named by its live terminal's title, this one by
/// the tree's copy of it (`PaneRecord::osc_title`). They now go through the one
/// renderer, [`crate::ui::tab_strip::label_of`] — a local tab is turned into
/// the same [`TabView`](crate::ui::machine_mirror::TabView) this one already
/// is, so neither column can rank the evidence its own way.
fn tab_view_label(
    view: &crate::ui::machine_mirror::TabView,
    index: usize,
    home: Option<&std::path::Path>,
) -> String {
    crate::ui::tab_strip::label_of(view, index, home)
}

#[derive(Clone)]
struct RowRef {
    id: WorkspaceId,
    live: bool,
}

impl RowRef {
    fn of(row: &Row) -> Self {
        Self {
            id: row.id,
            live: row.live == Liveness::Alive,
        }
    }
}

/// What a host row offering the form says, or `None` for a machine that has no
/// SSH host behind it at all — a WSL distro is configured nowhere this form
/// could edit.
///
/// Shared with the tab menu, which offers the same row for the connection a tab
/// is on (#438), so the two surfaces cannot drift on which machines are
/// editable or on what the row is called.
pub(crate) fn host_form_label(target: &RemoteTarget) -> Option<&'static str> {
    match target {
        RemoteTarget::Profile { .. } => Some(t(L10nKey::SwitcherEditHost)),
        RemoteTarget::Alias { .. } | RemoteTarget::Direct { .. } => {
            Some(t(L10nKey::SwitcherSaveAsHost))
        }
        RemoteTarget::Wsl { .. } => None,
    }
}

fn row_menu(
    menu: gpui_component::menu::PopupMenu,
    row: &RowRef,
    app: gpui::WeakEntity<Tty7App>,
) -> gpui_component::menu::PopupMenu {
    let (a1, a2, a3, a4) = (app.clone(), app.clone(), app.clone(), app);
    let id = row.id;
    let stoppable = row.live;
    menu.item(
        PopupMenuItem::new(t(L10nKey::SwitcherRename)).on_click(move |_, window, cx| {
            let _ = a1.update(cx, |this, cx| this.switcher_rename(id, window, cx));
        }),
    )
    .item(
        PopupMenuItem::new(t(L10nKey::SwitcherOpenInNewWindow)).on_click(
            move |_, window, cx| {
                let _ = a2.update(cx, |this, cx| {
                    this.close_switcher(window, cx);
                    crate::ui::windows::open(cx, Some(id));
                });
            },
        ),
    )
    .separator()
    .item(
        PopupMenuItem::new(t(L10nKey::AppMenuStopWorkspace))
            .disabled(!stoppable)
            .on_click(move |_, window, cx| {
                let _ = a3.update(cx, |this, cx| {
                    this.close_switcher(window, cx);
                    this.stop_workspace(id, window, cx);
                });
            }),
    )
    .item(
        PopupMenuItem::new(t(L10nKey::AppMenuDeleteWorkspace)).on_click(
            move |_, window, cx| {
                let _ = a4.update(cx, |this, cx| {
                    this.close_switcher(window, cx);
                    this.delete_workspace(id, window, cx);
                });
            },
        ),
    )
}

fn rungs(cx: &App) -> crate::ui::presets::Surface {
    cx.global::<crate::ui::presets::Surfaces>().popover
}

fn hover_fill(cx: &App) -> gpui::Rgba {
    gpui::rgb(rungs(cx).hover)
}

/// What the panel wants to do with a keystroke, before any of the state that
/// only the panel knows (which column has the cursor, whether the search box
/// has text) gets a say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Key {
    Close,
    Step(bool),
    ToColumn(Column),
    Tab(bool),
    Confirm(bool),
    Pass,
}

fn key_intent(key: &str, mods: gpui::Modifiers) -> Key {
    if key == "escape" {
        return Key::Close;
    }
    // Alt and Fn belong to whoever else wants them, whatever the key.
    if mods.alt || mods.function {
        return Key::Pass;
    }
    // Careful: `control` cannot be lumped in with "some modifier is down", as
    // it *is* the secondary modifier off macOS — Ctrl+Enter has to reach the
    // new-window branch there, not fall through as a stray chord.
    let bare = !mods.control && !mods.secondary();
    match key {
        "up" | "down" if bare => Key::Step(key == "down"),
        "left" if bare => Key::ToColumn(Column::Left),
        "right" if bare => Key::ToColumn(Column::Right),
        // Tab keeps working with Ctrl held — that is the Ctrl+Tab gesture still
        // in progress. Off macOS that chord arrives as the NextTab action
        // instead, which lands in the same place.
        "tab" if !mods.secondary() => Key::Tab(!mods.shift),
        "enter" if bare || mods.secondary() => Key::Confirm(mods.secondary()),
        _ => Key::Pass,
    }
}

/// Wraps a cursor around a list of `n` items.
fn step(at: usize, n: usize, forward: bool) -> usize {
    match forward {
        true => (at + 1) % n,
        false => (at + n - 1) % n,
    }
}

use crate::ui::dialog::keycap;

/// "1 tab", "3 tabs" — how both columns count a workspace's tabs.
fn tab_count(n: usize) -> String {
    match n {
        1 => t(L10nKey::SwitcherTabCountOne).to_string(),
        n => t_fmt(L10nKey::SwitcherTabCount, &[("n", &n.to_string())]),
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    /// The workspace row's shape: a `flex_1` column, and in it a truncating
    /// name sized by its own text beside the slot number. gpui measures that
    /// name once against the column's zero basis, and used to answer the
    /// content-size measure after it from the same cache — so every name in
    /// the list read "…" with the whole column free beside it.
    #[gpui::test]
    fn a_truncating_name_beside_its_number_takes_the_room_it_has(cx: &mut gpui::TestAppContext) {
        use gpui::{AvailableSpace, InteractiveElement as _, point, size};

        let vcx = cx.add_empty_window();
        vcx.draw(
            point(px(0.), px(0.)),
            size(
                AvailableSpace::Definite(px(LEFT_W)),
                AvailableSpace::Definite(px(WS_ROW_H)),
            ),
            |_, _| {
                h_flex()
                    .w(px(LEFT_W))
                    .gap(px(10.))
                    .child(div().flex_shrink_0().size(px(WS_AVATAR)))
                    .child(
                        v_flex().flex_1().min_w_0().child(
                            h_flex()
                                .gap(px(6.))
                                .min_w_0()
                                .child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .debug_selector(|| "name".into())
                                        .child("pale-seal"),
                                )
                                .child(div().flex_shrink_0().child("1")),
                        ),
                    )
            },
        );
        let name = vcx.debug_bounds("name").expect("the name was drawn");
        // Wider than an ellipsis by a long way: the whole name fits.
        assert!(
            name.size.width > px(40.),
            "the name collapsed to {:?}",
            name.size.width
        );
    }

    /// A wrong hostname or a stale password used to be fixable only by
    /// finding the same machine again in Settings (#438). The machine is on
    /// screen here, so its host row is too — worded for what the row can
    /// actually do, since a machine reached by address has no profile to open.
    #[test]
    fn every_ssh_machine_offers_its_host_form_and_nothing_else_does() {
        crate::ui::i18n::set_locale("en");
        assert_eq!(
            host_form_label(&RemoteTarget::Profile {
                id: uuid::Uuid::new_v4()
            }),
            Some("Edit Host…")
        );
        assert_eq!(
            host_form_label(&RemoteTarget::Alias {
                alias: "prod".into()
            }),
            Some("Save as SSH Host…"),
            "an alias lives in ~/.ssh/config, which this form does not write"
        );
        assert_eq!(
            host_form_label(&RemoteTarget::direct("me", "10.0.0.5", 22)),
            Some("Save as SSH Host…")
        );
        assert_eq!(
            host_form_label(&RemoteTarget::Wsl {
                distro: "Ubuntu".into()
            }),
            None,
            "a WSL distro is configured nowhere this form could reach"
        );
    }

    fn tab(label: &str, path: &str) -> TabRow {
        TabRow {
            id: TabId::new(),
            index: 0,
            label: label.to_string(),
            path: path.to_string(),
            named: false,
            ssh: None,
            active: false,
        }
    }

    fn row(name: &str, tabs: Vec<TabRow>) -> Row {
        Row {
            id: WorkspaceId::new(),
            name: name.to_string(),
            path: "~/code".to_string(),
            when: String::new(),
            last_active: 0,
            live: Liveness::Alive,
            open: true,
            current: false,
            slot: None,
            tabs,
        }
    }

    fn aged(mut r: Row, last_active: u64) -> Row {
        r.last_active = last_active;
        r
    }

    fn group(rows: Vec<Row>) -> Group {
        Group {
            key: String::new(),
            rows,
        }
    }

    #[test]
    fn orphan_panes_of_keeps_only_live_panes_no_workspace_holds() {
        use tty7_core::daemon::protocol::PaneInfo;

        fn info(pane_id: u64, alive: bool) -> PaneInfo {
            PaneInfo {
                pane_id,
                cwd: Some(std::path::PathBuf::from("/tmp/x")),
                title: "zsh".to_string(),
                osc_title: None,
                alive,
                owner: Some("tty7-cli".to_string()),
            }
        }

        let held: HashSet<u64> = [2].into_iter().collect();
        let orphans = orphan_panes_of(vec![info(1, true), info(2, true), info(3, false)], &held);
        assert_eq!(
            orphans,
            vec![OrphanPane {
                pane_id: 1,
                title: "zsh".to_string(),
                cwd: Some("/tmp/x".to_string()),
                owner: Some("tty7-cli".to_string()),
            }],
            "%2 is held by a workspace and %3 is dead — neither is a leak to reap (#596)"
        );
    }

    #[test]
    fn an_orphans_owner_reads_as_a_workspace_never_as_a_whole_uuid() {
        let uuid = "e0d7bebd-2e46-4a8e-abbb-f2f109a9b61d";
        assert_eq!(
            owner_label(uuid, Some("seeg".to_string())),
            "seeg",
            "the workspace is still here, so say which one it is"
        );
        assert_eq!(
            owner_label(uuid, None),
            "e0d7bebd",
            "no workspace left to name: the short id `pane ls` prints, not all 36 \
             characters — the full one shoved the Close button off the card"
        );
        assert_eq!(
            owner_label("tty7-cli", None),
            "tty7-cli",
            "an older client's own label is not an id and reads fine whole"
        );
    }

    #[test]
    fn a_workspace_stays_in_the_list_when_only_one_of_its_tabs_matches() {
        let ws = row(
            "notes",
            vec![tab("zsh", "~/notes"), tab("claude", "~/notes")],
        );
        assert!(ws.matches("claude"));
        assert!(!ws.matches("codex"));
    }

    #[test]
    fn searching_a_tab_name_narrows_the_tab_column_to_the_hits() {
        let ws = row("notes", vec![tab("zsh", "~/a"), tab("claude", "~/b")]);
        assert_eq!(visible_tabs(&ws, "claude"), vec![1]);
    }

    #[test]
    fn searching_the_workspace_name_keeps_all_of_its_tabs() {
        let ws = row("notes", vec![tab("zsh", "~/a"), tab("claude", "~/b")]);
        assert_eq!(visible_tabs(&ws, "notes"), vec![0, 1]);
    }

    #[test]
    fn the_flat_list_is_most_recently_used_first() {
        // Interleaved activity: the list must show the freshest workspace
        // first, regardless of how stale the others are.
        let groups = vec![group(vec![
            aged(row("old-local", vec![]), 10),
            aged(row("fresh-local", vec![]), 40),
            aged(row("mid-local", vec![]), 30),
        ])];
        let names: Vec<&str> = flatten(&groups, "")
            .into_iter()
            .map(|(g, r)| groups[g].rows[r].name.as_str())
            .collect();
        assert_eq!(names, vec!["fresh-local", "mid-local", "old-local"]);
    }

    #[test]
    fn this_windows_workspace_outranks_everything_however_stale() {
        let mut here = aged(row("here", vec![]), 1);
        here.current = true;
        let groups = vec![group(vec![aged(row("busy", vec![]), 99), here])];
        let first = flatten(&groups, "")[0];
        assert_eq!(groups[first.0].rows[first.1].name, "here");
    }

    #[test]
    fn a_workspace_named_by_the_query_outranks_one_matched_by_its_tabs() {
        // This window's workspace has its tabs under `/tmp/t7qa`, so "qa"
        // lists it — but the workspace called qa is what was asked for, and
        // Enter takes the top row.
        let mut here = aged(row("keen-crane", vec![tab("zsh", "/tmp/t7qa/fixture")]), 50);
        here.current = true;
        let groups = vec![group(vec![here, aged(row("qa", vec![]), 10)])];
        let first = flatten(&groups, "qa")[0];
        assert_eq!(groups[first.0].rows[first.1].name, "qa");
    }

    #[test]
    fn the_tab_column_follows_the_flat_cursor() {
        let layout = Layout {
            groups: vec![group(vec![row("a", vec![]), row("b", vec![])])],
            nav: vec![(0, 1), (0, 0)],
        };
        assert_eq!(layout.subject(0), Some((0, 1)));
        assert_eq!(layout.subject(1), Some((0, 0)));
        assert_eq!(layout.subject(2), None, "past the end is nothing");
    }

    #[test]
    fn the_cursor_wraps_at_both_ends() {
        assert_eq!(step(0, 3, true), 1);
        assert_eq!(step(2, 3, true), 0);
        assert_eq!(step(0, 3, false), 2);
    }

    #[test]
    fn a_tab_of_another_window_is_named_the_way_a_local_one_would_be() {
        // `title` here is the foreground process name the machine tree carries,
        // not a terminal title — it must not outrank the working directory the
        // local tab strip would be showing.
        let mut view = crate::ui::machine_mirror::TabView {
            id: TabId::new(),
            name: Some("  build  ".to_string()),
            title: "zsh".to_string(),
            osc_title: Some("✳ 修复 workspace switcher".to_string()),
            cwd: Some("/Users/x/repo/tty7".to_string()),
            live: true,
            panes: 1,
        };
        assert_eq!(tab_view_label(&view, 0, None), "build", "a given name wins");

        view.name = None;
        assert_eq!(
            tab_view_label(&view, 0, None),
            "✳ 修复 workspace switcher",
            "then the title the local strip would be showing — mark and all"
        );

        view.osc_title = Some("user@host:~/repo/025/tty7".to_string());
        assert_eq!(
            tab_view_label(&view, 0, None),
            crate::ui::tab_strip::short_title("user@host:~/repo/025/tty7", None),
            "a shell's title goes through the shortener the strip uses"
        );

        view.osc_title = Some("user@host:".to_string());
        assert_eq!(
            tab_view_label(&view, 0, None),
            "zsh",
            "a title that shortens away to nothing falls through"
        );

        view.osc_title = None;
        assert_eq!(
            tab_view_label(&view, 0, None),
            crate::ui::tab_strip::short_title("/Users/x/repo/tty7", None),
            "otherwise the directory, put through the same shortener as the strip"
        );

        view.cwd = None;
        assert_eq!(
            tab_view_label(&view, 0, None),
            "zsh",
            "process name is last"
        );

        view.title = String::new();
        assert!(tab_view_label(&view, 2, None).contains('3'));
    }
}

#[cfg(test)]
mod gpui_tests {
    use gpui::{Modifiers, TestAppContext};

    use super::Column;
    use crate::ui::app::test_window::harness_with_tabs;

    #[gpui::test]
    fn ctrl_tab_raises_the_panel_on_the_previously_used_tab(cx: &mut TestAppContext) {
        let (app, mut vcx, _streams) = harness_with_tabs(cx, 3);
        vcx.simulate_modifiers_change(Modifiers::control());

        app.update_in(&mut vcx, |app, window, cx| app.tab_switch(true, window, cx));

        app.update(cx, |app, _| {
            let sw = app.switcher.as_ref().expect("Ctrl+Tab raises the panel");
            assert_eq!(sw.column, Column::Right, "the tab column takes the cursor");
            assert_eq!(sw.right_sel, 1, "the cursor lands on the previous tab");
            assert!(
                sw.mru,
                "Ctrl+Tab orders the column most-recently-used first"
            );
            assert!(sw.hold.is_some(), "the held modifier is what commits later");
        });
    }

    #[gpui::test]
    fn holding_ctrl_and_pressing_tab_again_walks_further_down(cx: &mut TestAppContext) {
        let (app, mut vcx, _streams) = harness_with_tabs(cx, 3);
        vcx.simulate_modifiers_change(Modifiers::control());

        app.update_in(&mut vcx, |app, window, cx| {
            app.tab_switch(true, window, cx);
            app.tab_switch(true, window, cx);
        });

        app.update(cx, |app, _| {
            assert_eq!(app.switcher.as_ref().expect("still up").right_sel, 2);
            assert_eq!(app.active, 0, "nothing is committed while the key is held");
        });
    }

    #[gpui::test]
    fn releasing_ctrl_commits_the_highlighted_tab_and_closes_the_panel(cx: &mut TestAppContext) {
        let (app, mut vcx, _streams) = harness_with_tabs(cx, 3);
        vcx.simulate_modifiers_change(Modifiers::control());
        app.update_in(&mut vcx, |app, window, cx| app.tab_switch(true, window, cx));

        vcx.simulate_modifiers_change(Modifiers::none());

        app.update(cx, |app, _| {
            assert!(app.switcher.is_none(), "the panel comes down on release");
            assert_eq!(app.active, 1, "the highlighted tab is now the active one");
        });
    }

    #[gpui::test]
    fn a_second_ctrl_tab_goes_back_to_where_it_came_from(cx: &mut TestAppContext) {
        let (app, mut vcx, _streams) = harness_with_tabs(cx, 3);

        vcx.simulate_modifiers_change(Modifiers::control());
        app.update_in(&mut vcx, |app, window, cx| app.tab_switch(true, window, cx));
        vcx.simulate_modifiers_change(Modifiers::none());
        vcx.run_until_parked();
        app.update(cx, |app, _| assert_eq!(app.active, 1));

        vcx.simulate_modifiers_change(Modifiers::control());
        app.update_in(&mut vcx, |app, window, cx| app.tab_switch(true, window, cx));
        vcx.simulate_modifiers_change(Modifiers::none());

        app.update(cx, |app, _| {
            assert_eq!(
                app.active, 0,
                "most-recently-used ordering makes the gesture a toggle"
            );
        });
    }

    #[gpui::test]
    fn a_lone_tab_still_opens_the_panel_but_does_not_hold(cx: &mut TestAppContext) {
        let (app, mut vcx, _streams) = harness_with_tabs(cx, 1);
        vcx.simulate_modifiers_change(Modifiers::control());

        app.update_in(&mut vcx, |app, window, cx| app.tab_switch(true, window, cx));

        app.update(cx, |app, _| {
            let sw = app
                .switcher
                .as_ref()
                .expect("with nothing to cycle it still opens the switcher");
            assert_eq!(
                sw.column,
                Column::Left,
                "the workspace column is the useful one"
            );
            assert!(sw.hold.is_none(), "nothing to commit, so nothing to hold");
        });
    }

    #[gpui::test]
    fn a_lone_tabs_panel_survives_letting_go_of_ctrl(cx: &mut TestAppContext) {
        let (app, mut vcx, _streams) = harness_with_tabs(cx, 1);
        vcx.simulate_modifiers_change(Modifiers::control());
        app.update_in(&mut vcx, |app, window, cx| app.tab_switch(true, window, cx));

        vcx.simulate_modifiers_change(Modifiers::none());

        app.update(cx, |app, _| {
            assert!(
                app.switcher.is_some(),
                "a panel opened without a hold must not close on release"
            );
        });
    }

    #[gpui::test]
    fn picking_a_tab_mid_gesture_commits_it_on_release(cx: &mut TestAppContext) {
        // What a click during the hold amounts to: aim the cursor, then let go.
        let (app, mut vcx, _streams) = harness_with_tabs(cx, 3);
        vcx.simulate_modifiers_change(Modifiers::control());
        app.update_in(&mut vcx, |app, window, cx| app.tab_switch(true, window, cx));

        app.update(cx, |app, cx| app.switcher_point_tab(2, cx));
        vcx.simulate_modifiers_change(Modifiers::none());

        app.update(cx, |app, _| {
            assert!(app.switcher.is_none());
            assert_eq!(app.active, 2, "the tab the pointer picked is now active");
        });
    }

    #[gpui::test]
    fn a_held_gesture_hides_the_context_menus_it_would_trip_over(cx: &mut TestAppContext) {
        // macOS reports Ctrl+click as a right click, which is exactly what the
        // context menu listens for. Nothing to assert on the element tree from
        // here, so this pins the flag the render path branches on.
        let (app, mut vcx, _streams) = harness_with_tabs(cx, 3);
        vcx.simulate_modifiers_change(Modifiers::control());
        app.update_in(&mut vcx, |app, window, cx| app.tab_switch(true, window, cx));

        app.update(cx, |app, _| {
            assert!(
                app.switcher.as_ref().is_some_and(|sw| sw.hold.is_some()),
                "the render path drops the menus while this is set"
            );
        });
    }

    #[gpui::test]
    fn the_new_workspace_gesture_raises_the_create_form(cx: &mut TestAppContext) {
        let (app, mut vcx, _streams) = harness_with_tabs(cx, 1);

        app.update_in(&mut vcx, |app, window, cx| {
            app.open_workspace_form(window, cx)
        });

        app.update(cx, |app, cx| {
            let sw = app.switcher.as_ref().expect("the switcher is up");
            let super::Page::Create(form) = &sw.page else {
                panic!("the card shows the create form");
            };
            assert!(form.name(cx).is_none(),
                "the name box starts empty; nothing is suggested for the user");
        });
    }

    #[gpui::test]
    fn the_create_form_will_not_create_without_a_name(cx: &mut TestAppContext) {
        let (app, mut vcx, _streams) = harness_with_tabs(cx, 1);
        let before = app.update(cx, |app, _| app.workspace);

        app.update_in(&mut vcx, |app, window, cx| {
            app.open_workspace_form(window, cx);
            app.switcher_form_create(window, cx);
        });

        app.update(cx, |app, _| {
            assert_eq!(app.workspace, before, "no workspace was created");
            let sw = app.switcher.as_ref().expect("the form stays up");
            assert!(
                matches!(sw.page, super::Page::Create(_)),
                "the card is still the create form, waiting for a name"
            );
        });
    }

    /// Creating a workspace switches this window over to it, and the pull that
    /// follows used to read the window back out of the registry to see what it
    /// was showing — the very entity `switch_workspace` is holding. gpui
    /// aborts the process for that, so the window had to be registered here for
    /// the lookup to find anything and the crash to reproduce (#617).
    #[gpui::test]
    fn creating_a_workspace_does_not_read_the_window_making_it(cx: &mut TestAppContext) {
        use gpui::VisualContext;

        let (app, mut vcx, _streams) = harness_with_tabs(cx, 1);
        let handle = vcx.window_handle();
        let weak = app.downgrade();
        app.update(cx, |app, cx| {
            crate::ui::windows::WindowRegistry::init(cx);
            crate::ui::windows::WindowRegistry::register(cx, app.workspace, handle, weak);
        });

        app.update_in(&mut vcx, |app, window, cx| {
            app.open_workspace_form(window, cx)
        });
        app.update_in(&mut vcx, |app, window, cx| {
            app.switcher_form_create(window, cx)
        });

        app.update(cx, |app, cx| {
            assert!(
                crate::ui::windows::WindowRegistry::app_for(cx, app.workspace).is_some(),
                "the window followed its new workspace into the registry"
            );
        });
    }

    /// The name the form collected has to reach the create, not chase it. It
    /// used to go out as a rename the moment the window switched — before the
    /// workspace existed on the machine to be renamed — so it was answered
    /// `NotFound`, dropped, and the generated name stood (#618).
    #[gpui::test]
    fn a_name_typed_into_the_form_is_held_for_the_create(cx: &mut TestAppContext) {
        let (app, mut vcx, _streams) = harness_with_tabs(cx, 1);

        app.update_in(&mut vcx, |app, window, cx| {
            app.name_fresh_workspace(Some("deploy".into()), window, cx)
        });

        app.update(cx, |app, cx| {
            assert_eq!(
                crate::ui::tree_sync::chosen_name_for(cx, app.workspace).as_deref(),
                Some("deploy"),
                "the create this window is about to make spends it"
            );
        });
    }

    #[gpui::test]
    fn the_form_folds_back_into_the_list_rather_than_closing(cx: &mut TestAppContext) {
        let (app, mut vcx, _streams) = harness_with_tabs(cx, 1);
        app.update_in(&mut vcx, |app, window, cx| {
            app.open_workspace_form(window, cx)
        });

        app.update_in(&mut vcx, |app, window, cx| {
            app.switcher_back_to_list(window, cx)
        });

        app.update(cx, |app, _| {
            let sw = app
                .switcher
                .as_ref()
                .expect("still up — Esc backs out one step");
            assert!(matches!(sw.page, super::Page::List));
        });
    }

    /// One of the places on the card a test wants to put the pointer.
    #[derive(Clone, Copy)]
    enum Spot {
        Workspaces,
        Tabs,
    }

    /// Where that part of the card lands on screen. The card is centred and
    /// its columns are laid out from `CARD_W` / `LEFT_W`, so the geometry is
    /// worth recomputing here rather than hard-coding pixels that move with
    /// the window size.
    fn card_point(vcx: &mut gpui::VisualTestContext, spot: Spot) -> gpui::Point<gpui::Pixels> {
        use gpui::{point, px};

        let viewport = vcx.update(|window, _| window.viewport_size());
        let card_w = super::CARD_W
            .min(viewport.width.as_f32() - 2. * super::CARD_MARGIN)
            .max(320.);
        let left_w = super::LEFT_W.min(card_w * 0.5);
        let card_left = (viewport.width.as_f32() - card_w) / 2.;
        let (dx, dy) = match spot {
            Spot::Workspaces => (20., super::SEARCH_H + super::COLUMN_PAD + 16.),
            // Past the tab column's own header row, onto its first tab.
            Spot::Tabs => (
                left_w + 40.,
                super::SEARCH_H + super::COLUMN_PAD + super::HOST_H + super::TAB_ROW_H / 2.,
            ),
        };
        point(px(card_left + dx), px(super::CARD_TOP + dy))
    }

    /// Ctrl+Tab, then reach for the mouse: the pointer leaves the tab column
    /// for the workspace list, and letting go of Ctrl there must not slam the
    /// panel shut — switching workspaces by hand is exactly what the user is
    /// in the middle of doing.
    #[gpui::test]
    fn releasing_ctrl_over_the_workspace_list_keeps_the_panel_up(cx: &mut TestAppContext) {
        let (app, mut vcx, _streams) = harness_with_tabs(cx, 3);
        vcx.simulate_modifiers_change(Modifiers::control());
        app.update_in(&mut vcx, |app, window, cx| app.tab_switch(true, window, cx));
        vcx.run_until_parked();

        let at = card_point(&mut vcx, Spot::Workspaces);
        vcx.simulate_mouse_move(at, None, Modifiers::control());
        vcx.simulate_modifiers_change(Modifiers::none());

        app.update(cx, |app, _| {
            let sw = app
                .switcher
                .as_ref()
                .expect("the panel stays up for the mouse to finish in");
            assert!(sw.hold.is_none(), "the hold is spent, not re-armed");
            assert_eq!(app.active, 0, "the release picked nothing");
        });
    }

    /// The pointer over the tab column is the ordinary gesture: release still
    /// commits.
    #[gpui::test]
    fn releasing_ctrl_over_the_tab_column_still_commits(cx: &mut TestAppContext) {
        let (app, mut vcx, _streams) = harness_with_tabs(cx, 3);
        vcx.simulate_modifiers_change(Modifiers::control());
        app.update_in(&mut vcx, |app, window, cx| app.tab_switch(true, window, cx));
        vcx.run_until_parked();

        let at = card_point(&mut vcx, Spot::Tabs);
        vcx.simulate_mouse_move(at, None, Modifiers::control());
        vcx.simulate_modifiers_change(Modifiers::none());

        app.update(cx, |app, _| {
            assert!(app.switcher.is_none(), "the panel comes down on release");
            assert_eq!(app.active, 1, "the highlighted tab is now the active one");
        });
    }

    /// macOS reports Ctrl+click as a right click, so a tab row picked with
    /// the mouse mid-gesture arrives on the right button. The row takes that
    /// press as the pick; nothing between it and the window may swallow it
    /// first.
    #[gpui::test]
    fn ctrl_clicking_a_tab_row_mid_gesture_picks_it(cx: &mut TestAppContext) {
        let (app, mut vcx, _streams) = harness_with_tabs(cx, 3);
        vcx.simulate_modifiers_change(Modifiers::control());
        app.update_in(&mut vcx, |app, window, cx| {
            app.tab_switch(true, window, cx);
            // Two steps down, so the row the pointer lands on below is not
            // the one the keyboard had already reached.
            app.tab_switch(true, window, cx);
        });
        vcx.run_until_parked();
        app.update(cx, |app, _| {
            assert_eq!(app.switcher.as_ref().expect("up").right_sel, 2);
        });

        let at = card_point(&mut vcx, Spot::Tabs);
        vcx.simulate_mouse_move(at, None, Modifiers::control());
        vcx.simulate_mouse_down(at, gpui::MouseButton::Right, Modifiers::control());

        app.update(cx, |app, _| {
            let sw = app.switcher.as_ref().expect("the panel stays up");
            assert_eq!(
                sw.right_sel, 0,
                "the row under the pointer took the press, not the keyboard's row 2"
            );
            assert!(
                sw.hold.is_some(),
                "the gesture is still on until Ctrl is up"
            );
        });

        vcx.simulate_modifiers_change(Modifiers::none());
        app.update(cx, |app, _| {
            assert!(app.switcher.is_none(), "release commits and closes");
            assert_eq!(
                app.active, 0,
                "the first row of a most-recently-used column is this very tab"
            );
        });
    }

    #[gpui::test]
    fn losing_focus_drops_the_hold_so_the_panel_cannot_hang(cx: &mut TestAppContext) {
        let (app, mut vcx, _streams) = harness_with_tabs(cx, 3);
        vcx.simulate_modifiers_change(Modifiers::control());
        app.update_in(&mut vcx, |app, window, cx| app.tab_switch(true, window, cx));

        vcx.deactivate_window();

        app.update(cx, |app, _| {
            let sw = app.switcher.as_ref().expect("the panel stays up");
            assert!(
                sw.hold.is_none(),
                "a release over another window never reaches us"
            );
        });
    }
}

#[cfg(test)]
mod key_tests {
    use gpui::Modifiers;

    use super::{Column, Key, key_intent};

    #[test]
    fn bare_arrows_and_enter_drive_the_panel() {
        let none = Modifiers::none();
        assert_eq!(key_intent("down", none), Key::Step(true));
        assert_eq!(key_intent("up", none), Key::Step(false));
        assert_eq!(key_intent("left", none), Key::ToColumn(Column::Left));
        assert_eq!(key_intent("right", none), Key::ToColumn(Column::Right));
        assert_eq!(key_intent("enter", none), Key::Confirm(false));
        assert_eq!(key_intent("escape", none), Key::Close);
    }

    #[test]
    fn the_secondary_modifier_turns_enter_into_a_new_window() {
        // ⌘ on macOS, Ctrl everywhere else. Off macOS this is the case that a
        // blanket "control means not ours" check would have swallowed.
        assert_eq!(
            key_intent("enter", Modifiers::secondary_key()),
            Key::Confirm(true)
        );
    }

    #[test]
    fn tab_walks_the_tab_column_in_both_directions() {
        assert_eq!(key_intent("tab", Modifiers::none()), Key::Tab(true));
        assert_eq!(key_intent("tab", Modifiers::shift()), Key::Tab(false));
    }

    #[test]
    fn a_held_control_keeps_tab_working_but_parks_the_arrows() {
        // Mid Ctrl+Tab gesture: Tab still steps, but an arrow key is somebody
        // else's chord. Only macOS sees the raw key here — everywhere else
        // Ctrl is the secondary modifier, the chord arrives as the NextTab
        // action instead, and the raw key must fall through untouched.
        let ctrl = Modifiers::control();
        match cfg!(target_os = "macos") {
            true => assert_eq!(key_intent("tab", ctrl), Key::Tab(true)),
            false => assert_eq!(key_intent("tab", ctrl), Key::Pass),
        }
        assert_eq!(key_intent("up", ctrl), Key::Pass);
    }

    #[test]
    fn alt_and_fn_chords_are_left_alone() {
        assert_eq!(key_intent("down", Modifiers::alt()), Key::Pass);
        assert_eq!(key_intent("enter", Modifiers::alt()), Key::Pass);
    }

    #[test]
    fn escape_closes_even_mid_chord() {
        assert_eq!(key_intent("escape", Modifiers::alt()), Key::Close);
        assert_eq!(key_intent("escape", Modifiers::secondary_key()), Key::Close);
    }

    #[test]
    fn the_secondary_glyph_matches_the_platform() {
        let glyph = crate::ui::keymap::secondary_glyph();
        match cfg!(target_os = "macos") {
            true => assert_eq!(glyph, "⌘"),
            false => assert_eq!(glyph, "Ctrl"),
        }
    }
}
