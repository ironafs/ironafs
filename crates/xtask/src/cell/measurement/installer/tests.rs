// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The service probe's effects on the init directory in a shell fixture.

use super::SERVICE_PROBE;
use crate::cell::archive::tests::{run_script, scratch_with};
use std::fs;
use std::os::unix::fs::PermissionsExt;

#[test]
fn service_probe_cleans_up_only_the_init_directory_it_created() {
    let (root, cwd) = scratch_with("service-probe", "etc");
    let initd = cwd.join("init.d");
    let script = format!(
        r#"fixture=/etc
cd "$fixture"
keep_file=$1
stat() {{ test "$*" = '-c %u ./init.d' && printf '0\n'; }}
find() {{ command find "$1" -prune \( -perm -020 -o -perm -002 \) -print; }}
invoke_rc_d() {{
    test "$*" = '--disclose-deny ironafs-measure-policy start' &&
    test -x ./init.d/ironafs-measure-policy &&
    test "$(command find ./init.d -prune -perm 0755 -print)" = ./init.d || return 1
    if test "$keep_file" = yes; then touch ./init.d/keep || return 1; fi
    return 101
}}
{}"#,
        SERVICE_PROBE
            .replace("/etc/init.d", "./init.d")
            .replace("invoke-rc.d", "invoke_rc_d")
    );

    let probe = |keep_file| run_script(&script, "fixture=/etc\n", &cwd, &[keep_file], &root);
    let created = probe("no");
    let removed = !initd.exists();
    let nonempty = probe("yes");
    let kept = initd.join("keep").is_file() && !initd.join("ironafs-measure-policy").exists();
    if kept {
        fs::remove_dir_all(&initd).unwrap();
    }
    if !initd.exists() {
        fs::create_dir(&initd).unwrap();
        fs::set_permissions(&initd, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let present = probe("no");
    let preserved = initd.is_dir() && fs::read_dir(&initd).unwrap().next().is_none();
    fs::remove_dir_all(root).unwrap();

    assert!(created.status.success(), "{created:?}");
    assert_eq!(created.stdout, b"101\ncreated\n");
    assert!(removed);
    assert!(nonempty.status.success(), "{nonempty:?}");
    assert_eq!(nonempty.stdout, b"101\ncreated\n");
    assert!(kept);
    assert!(present.status.success(), "{present:?}");
    assert_eq!(present.stdout, b"101\npresent\n");
    assert!(preserved);
}
