// SPDX-FileCopyrightText: 2027 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The three fixed mount entry selections.

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    Ordinary,
    Routes,
    Combined,
}

mod sealed {
    pub(crate) trait Sealed {}
    impl Sealed for super::Ordinary {}
    impl Sealed for super::Routes {}
    impl Sealed for super::Combined {}
}

pub(super) trait Selection: sealed::Sealed {
    const MODE: Mode;
}

pub(super) struct Ordinary;
pub(super) struct Routes;
pub(super) struct Combined;

impl Selection for Ordinary {
    const MODE: Mode = Mode::Ordinary;
}

impl Selection for Routes {
    const MODE: Mode = Mode::Routes;
}

impl Selection for Combined {
    const MODE: Mode = Mode::Combined;
}

impl Mode {
    #[cfg(target_os = "linux")]
    pub(super) const fn notice(self, child: bool) -> Option<&'static str> {
        match (self, child) {
            (Self::Ordinary, _) => None,
            (Self::Routes, false) => Some("mount mode: kept volume routes"),
            (Self::Routes, true) => Some("mount mode: kept volume routes (serving child)"),
            (Self::Combined, false) => {
                Some("mount mode: kept directories; production promise supplier returns None")
            }
            (Self::Combined, true) => Some(
                "mount mode: kept directories (serving child); production promise supplier returns None",
            ),
        }
    }
}
