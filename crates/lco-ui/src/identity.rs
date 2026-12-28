//! The stable console identity of a game lives in `lco_org::scan` (E3-5f.3), so the NXE console runs the
//! same scan without this crate. This module keeps the paths `crate::identity::...` working.

pub use lco_org::scan::*;
