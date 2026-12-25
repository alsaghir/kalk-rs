// SPDX-License-Identifier: GPL-3.0-or-later

//! Typing behavior for kalk-rs, modeled on KDE's Kalk.
//!
//! [`Input`] holds what the user has typed and decides what each key does. It
//! has no Qt dependency, so the user interface only forwards keys and shows
//! the outcome.

mod input;

pub use input::Input;
