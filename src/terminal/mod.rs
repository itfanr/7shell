mod boxdraw;
mod cmd_editor;
mod color_scheme;
mod command_cursor;
mod completion;
pub mod element;
pub mod fps;
mod fuzzy;
mod generator;
mod highlight;
mod history;
mod hold;
pub(crate) mod images;
pub mod input;
mod link_hunt;
mod link_probe;
mod loopback;
pub mod palette;
pub(crate) mod pane_liveness;
pub(crate) mod parked_cursor;
pub(crate) mod prompt_reflow;
mod remote;
mod reverse_search;
pub(crate) mod scrollbar;
pub mod search;
mod signature;
mod size;
mod smart_select;
pub(crate) mod transfer;
mod typeahead;
pub mod view;

#[cfg(test)]
pub(crate) use remote::notify_desktop;
#[cfg(target_os = "windows")]
pub(crate) use remote::toast_activated;
pub use remote::{PaneRoute, RemoteTerminal, attach_refused, attach_unanswered};
pub use size::TermSize;
