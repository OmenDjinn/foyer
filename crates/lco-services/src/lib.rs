//! The services behind the NXE host that need no window: the controller pages, the chords, the Steam prompts, the
//! PresentMon sessions, graphics modes and the halt of a game while the guide is in front. No Slint, no UI;
//! `lco-nxe` keeps the glue that puts them on screen. SPDX-License-Identifier: GPL-3.0-only
pub mod calib;
pub mod chords;
pub mod downloads;
pub mod halt;
pub mod launch;
pub mod modes;
pub mod pads;
pub mod presentmon;
pub mod saves;
pub mod saves_page;
pub mod start_page;
pub mod steam;
