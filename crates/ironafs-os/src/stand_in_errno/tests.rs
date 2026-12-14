// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Linux stand-ins keep each thread's errno separate.

use std::thread;

use super::{last_error, set_errno};

#[test]
fn errno_is_local_to_the_calling_thread() {
    set_errno(12);
    assert_eq!(last_error().raw_os_error(), Some(12));
    thread::spawn(|| {
        set_errno(9);
        assert_eq!(last_error().raw_os_error(), Some(9));
    })
    .join()
    .unwrap();
    assert_eq!(last_error().raw_os_error(), Some(12));
}
