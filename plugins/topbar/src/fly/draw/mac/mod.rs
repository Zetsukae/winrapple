//! topbar flyouts: macOS-style flyout painting (Control Center, Spotlight Start, menu rows).
//! (split out of fly.rs; shares its items through `super::*`).

use super::*;

mod cal;
mod quick;
mod start;

pub(in crate::fly) use cal::ground;
pub(in crate::fly::draw) use cal::mac_cal;
pub(in crate::fly::draw) use quick::{mac_quick};
pub(in crate::fly::draw) use start::{mac_start, mac_menu_rows};
