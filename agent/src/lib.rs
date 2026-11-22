//! TouchMouse desktop agent.
//!
//! Modules:
//! - [`protocol`]: wire format v0.1 (see `docs/protocol.md`)
//! - [`inject`]:   platform input injection
//! - [`perms`]:    permission probe (macOS Accessibility/Automation, Linux uinput)
//! - [`server`]:   TCP control + UDP motion server

pub mod discovery;
pub mod inject;
pub mod keymap;
pub mod net;
pub mod pairing;
pub mod panel;
pub mod perms;
pub mod protocol;
pub mod server;
