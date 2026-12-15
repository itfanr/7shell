//! The left host rail: every saved SSH host, one click from a terminal. The
//! strip's panel-left tile folds it away, and the choice rides in the config
//! the way the right panel's visibility does. A right-click offers the
//! settings list's own verbs for the row — edit the host in Settings, or
//! take it off the list.

use gpui::{AnyElement, Context, FontWeight, WeakEntity, Window, div, prelude::*, px, rems};
use gpui_component::menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use crate::core::config::Config;
use crate::core::ssh_profile::SshProfile;
use crate::ui::i18n::{L10nKey, t, t_fmt};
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
    /// under it. A click opens it in a new tab; the second click of a
    /// double-click is swallowed, so a hurried press still lands one
    /// connection. A right-click offers the settings list's own verbs — edit
    /// the host, or take it off the list.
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
        let app = cx.entity().downgrade();
        h_flex()
            .id(("host-rail-row", i))
            .cursor_pointer()
            .rounded(px(6.))
            .px(px(ROW_PAD_X))
            .py(px(ROW_PAD_Y))
            .hover(move |s| s.bg(gpui::rgb(hover)))
            .on_click(cx.listener(move |this, ev: &gpui::ClickEvent, window, cx| {
                if rail_click_opens_tab(ev.click_count()) {
                    this.connect_ssh_profile(id, window, cx);
                }
            }))
            .context_menu(move |menu, _window, _cx| Self::host_row_menu(menu, id, &app))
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

    /// The row's right-click menu: the settings list's own verbs, so the same
    /// words mean the same act wherever a saved host shows up.
    fn host_row_menu(menu: PopupMenu, id: uuid::Uuid, app: &WeakEntity<Tty7App>) -> PopupMenu {
        let (edit, remove) = (app.clone(), app.clone());
        menu.item(PopupMenuItem::new(t(L10nKey::SettingsEditHost)).on_click(
            move |_, window, cx| {
                let _ = edit.update(cx, |this, cx| {
                    this.open_ssh_profile_in_settings(id, window, cx)
                });
            },
        ))
        .item(
            PopupMenuItem::new(t(L10nKey::SettingsRemoveHost)).on_click(move |_, window, cx| {
                let _ = remove.update(cx, |this, cx| this.rail_remove_host(id, window, cx));
            }),
        )
    }

    /// The rail's remove: one warning prompt, then the same confirmed delete
    /// the settings list runs. The menu item is a plain click, so the prompt
    /// stands between the gesture and a host leaving the list for good.
    pub(crate) fn rail_remove_host(
        &mut self,
        id: uuid::Uuid,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The prompt names the row as it is shown, so an unnamed host reads
        // by its endpoint rather than by an empty pair of quotes.
        let name = cx
            .global::<Config>()
            .ssh_profiles
            .iter()
            .find(|p| p.id == id)
            .map(|p| match p.name.trim().is_empty() {
                true => crate::core::ssh_profile::to_connect_string(p),
                false => p.name.clone(),
            });
        let Some(name) = name else {
            return;
        };
        let detail = t(L10nKey::FileTreeDeleteFileBody);
        let answer = window.prompt(
            gpui::PromptLevel::Warning,
            &t_fmt(L10nKey::FileTreeDeleteTitle, &[("name", &name)]),
            Some(detail),
            &crate::ui::confirm_answers(t(L10nKey::Delete), t(L10nKey::Cancel)),
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            let Ok(0) = answer.await else {
                return;
            };
            let _ = this.update_in(cx, |this, _, cx| this.delete_profile_confirmed(id, cx));
        })
        .detach();
    }
}

/// A click opens the host; the second click of the same double-click is
/// swallowed, because the first click already opened the tab and taking the
/// second too would dial a connection nobody asked for.
fn rail_click_opens_tab(click_count: usize) -> bool {
    click_count == 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_double_click_lands_one_tab_not_two() {
        assert!(rail_click_opens_tab(1));
        assert!(!rail_click_opens_tab(2));
        assert!(!rail_click_opens_tab(3));
    }
}

#[cfg(test)]
mod gpui_tests {
    use super::*;
    use crate::core::session::Session;
    use gpui::{Entity, TestAppContext, VisualTestContext};

    fn harness(cx: &mut TestAppContext) -> (Entity<Tty7App>, VisualTestContext) {
        crate::core::config::pin_test_config_dir();
        cx.executor().allow_parking();
        cx.update(|cx| {
            gpui_component::init(cx);
            cx.set_global(Config::default());
            crate::ui::keymap::init(cx);
        });
        let window = cx.add_window(|window, cx| {
            let app =
                cx.new(|cx| Tty7App::with_session(None, Some(Session::default()), window, cx));
            gpui_component::Root::new(app, window, cx)
        });
        cx.background_executor.run_until_parked();
        let app = window
            .update(cx, |root, _, _| {
                root.view()
                    .clone()
                    .downcast::<Tty7App>()
                    .unwrap_or_else(|_| panic!("window root wraps a Tty7App"))
            })
            .unwrap();
        let vcx = VisualTestContext::from_window(window.into(), cx);
        (app, vcx)
    }

    /// The rail's remove lands on the same confirmed delete the settings
    /// list's Remove button runs, so a host taken off from the rail goes the
    /// same way — off the list, and its frecency entry with it.
    #[gpui::test]
    fn removing_a_host_from_the_rail_takes_its_frecency_along(cx: &mut TestAppContext) {
        crate::ui::i18n::set_locale("en");
        let (app, mut vcx) = harness(cx);
        let id = app.update_in(&mut vcx, |app, _window, cx| {
            let mut p = SshProfile::new("build-box");
            p.user = "me".to_string();
            p.host = "build-box".to_string();
            let id = p.id;
            let cfg = cx.global_mut::<Config>();
            cfg.ssh_profiles = vec![p];
            cfg.ssh_profile_frecency.insert(id, Default::default());
            app.delete_profile_confirmed(id, cx);
            id
        });
        vcx.background_executor.run_until_parked();
        app.update(&mut vcx, |_, cx| {
            let cfg = cx.global::<Config>();
            assert!(
                cfg.ssh_profiles.iter().all(|p| p.id != id),
                "the removed host is off the list"
            );
            assert!(
                !cfg.ssh_profile_frecency.contains_key(&id),
                "its frecency entry goes with it"
            );
        });
    }
}
