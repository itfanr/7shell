//! The left host rail: every saved SSH host, one double-click from a
//! terminal. The strip's panel-left tile folds it away, and the choice rides
//! in the config the way the right panel's visibility does.

use gpui::{AnyElement, Context, FontWeight, Window, div, prelude::*, px, rems};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use crate::core::config::Config;
use crate::core::ssh_profile::SshProfile;
use crate::ui::i18n::{L10nKey, t};
use crate::ui::right_panel::{HEADING, META, TEXT};

use super::app::Tty7App;

/// The rail's resting width. Fixed for now: names elide, and a drag handle
/// can come later if a host ever really needs the room.
pub(crate) const HOST_RAIL_W: f32 = 200.;

/// The list's side inset and the air around a row's text.
const LIST_PAD_X: f32 = 6.;
const ROW_PAD_X: f32 = 8.;
const ROW_PAD_Y: f32 = 5.;

impl Tty7App {
    /// Fold or unfold the rail; the choice persists like the right panel's.
    pub(crate) fn toggle_host_rail(&mut self, cx: &mut Context<Self>) {
        let next = !cx.global::<Config>().show_host_rail;
        self.update_config(cx, |cfg| cfg.show_host_rail = next);
        cx.notify();
    }

    /// The rail itself: a titled list of saved hosts on the window's left,
    /// mounted below the spanning title bar — over the home view too, so a
    /// fresh install reaches its hosts without opening anything first.
    pub(crate) fn render_host_rail(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let hosts = crate::ui::ssh_connect::ssh_profiles_by_frecency(cx);
        let fg = cx.theme().foreground;
        let muted = cx.theme().muted_foreground;
        let hover = cx.global::<crate::ui::presets::Surfaces>().sidebar.hover;

        let body = if hosts.is_empty() {
            div()
                .px(px(LIST_PAD_X + ROW_PAD_X))
                .pt(px(2.))
                .text_size(rems(TEXT))
                .text_color(muted)
                .child(t(L10nKey::RailHostsEmpty).to_string())
                .into_any_element()
        } else {
            v_flex()
                .id("host-rail-list")
                .overflow_y_scroll()
                .px(px(LIST_PAD_X))
                .gap(px(2.))
                .children(
                    hosts
                        .into_iter()
                        .enumerate()
                        .map(|(i, profile)| Self::host_row(cx, i, profile, fg, muted, hover)),
                )
                .into_any_element()
        };

        v_flex()
            .flex_none()
            .w(px(HOST_RAIL_W))
            .h_full()
            .bg(crate::ui::theme::workspace_surface_color(cx))
            .border_r(crate::ui::theme::hairline(window))
            .border_color(cx.theme().sidebar_border)
            .child(
                div()
                    .flex_none()
                    .px(px(LIST_PAD_X + ROW_PAD_X))
                    .pt(px(10.))
                    .pb(px(4.))
                    .text_size(rems(HEADING))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(muted)
                    .child(t(L10nKey::RailHostsTitle).to_string()),
            )
            .child(body)
            .into_any_element()
    }

    /// One host: its name — or, unnamed, where it goes — with the endpoint
    /// under it. Two clicks, the second inside the first's double-click
    /// window, open it; a single click only answers with a hover fill, the
    /// same contract the switcher's rows keep.
    fn host_row(
        cx: &mut Context<Self>,
        i: usize,
        profile: SshProfile,
        fg: gpui::Hsla,
        muted: gpui::Hsla,
        hover: u32,
    ) -> AnyElement {
        let endpoint = crate::core::ssh_profile::to_connect_string(&profile);
        let (name, note) = match profile.name.trim().is_empty() {
            true => (endpoint.clone(), String::new()),
            false => (profile.name.clone(), endpoint),
        };
        let id = profile.id;
        h_flex()
            .id(("host-rail-row", i))
            .cursor_pointer()
            .rounded(px(6.))
            .px(px(ROW_PAD_X))
            .py(px(ROW_PAD_Y))
            .hover(move |s| s.bg(gpui::rgb(hover)))
            .on_click(cx.listener(move |this, ev: &gpui::ClickEvent, window, cx| {
                if ev.click_count() >= 2 {
                    this.connect_ssh_profile(id, window, cx);
                }
            }))
            .child(
                v_flex()
                    .min_w_0()
                    .gap(px(1.))
                    .child(
                        div()
                            .truncate()
                            .text_size(rems(TEXT))
                            .text_color(fg)
                            .child(name),
                    )
                    .when(!note.is_empty(), |col| {
                        col.child(
                            div()
                                .truncate()
                                .text_size(rems(META))
                                .text_color(muted)
                                .child(note),
                        )
                    }),
            )
            .into_any_element()
    }
}
