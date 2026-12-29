//! Unified, adaptive, theme-aware notification cards for topbar.
//! Keeps provider state separate from layout, animation, rendering, and the Win32 host window.
//!
//! Known limitations:
//! - The apps' own buttons and replies are on the cards of the Apple look only (`toast_acts`, `reply`), and only for apps
//!   that registered a class for them; Store apps that take clicks from Windows alone show none.
//! - A list on a message (other than the snooze time) is sent with the choice the app preset.
//! - Remaining client-specific Discord compatibility differences (e.g., Phoenix `LocalServer32` path mismatch).
//! - Advanced provider integrations (e.g., Discord RPC, KDE Connect cooperative reply pipes).

use super::*;

pub(crate) mod anim;
mod api;
pub(crate) mod app_icon;
mod apple;
mod cache;
mod card;
mod draft;
mod field;
pub(crate) mod draw;
pub(crate) mod icons;
pub(crate) mod liquid;
mod liquid_draw;
mod frost;
mod input;
pub(crate) mod measure;
pub(crate) mod model;
pub(crate) mod place;
pub(crate) mod queue;
mod reply;
pub(crate) mod spring;
#[cfg(test)]
mod tests;
#[cfg(feature = "notify-preview")]
pub(crate) mod preview;
#[cfg(feature = "notify-preview")]
mod preview_export;
#[cfg(feature = "notify-preview")]
mod preview_v5;
#[cfg(feature = "notify-preview")]
mod preview_bench;
#[cfg(feature = "notify-preview")]
mod preview_v5_4;
#[cfg(test)]
mod card_shot;
mod wnd;
mod wnd_sync;

pub(crate) use app_icon::icon_of_app;
pub(crate) use api::{
    toast_meta,
    apply_activate_result, drain_and_show, enqueue, filetime_hms, flush_pending, on_destroy, on_fullscreen,
    on_quiet_changed, on_theme_changed, prune_toast_meta, push_shot_auto, push_shot_saved,
    record_toast_meta, remove_shot_auto, split_toast_parts, update_shot_auto_copied,
};
pub(crate) use reply::second;
pub(crate) use model::{ToastCard, ToastSource};
