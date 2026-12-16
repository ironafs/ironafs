# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Install exact measurement sites in a fresh disposable workspace."""

import json
import sys

from fixtures import FixtureError, write_new
from fuse_context import CASES, mount_kind

# REUSE-IgnoreStart
HEADER = (
    "// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>\n"
    "// SPDX-License-Identifier: GPL-3.0-or-later\n"
)
# REUSE-IgnoreEnd


def self_check_path(path):
    if not path.is_absolute() or not path.as_posix().isascii():
        raise FixtureError("fixture path cannot be rendered as a Rust literal")
    return json.dumps(path.as_posix())


def command(layout, entry, command_type="std::process::Command", indent="    "):
    interpreter = sys.executable
    if interpreter not in ("/usr/bin/python3", "/usr/bin/python3.11"):
        raise FixtureError("unapproved probe interpreter")
    script = self_check_path(layout.root / "driver" / "probe.py")
    probe_input = self_check_path(layout.probe_input)
    return (
        f'{indent}let status = if std::env::var_os("PYTHONEXECUTABLE").is_some()\n'
        f'{indent}    || std::env::var_os("__PYVENV_LAUNCHER__").is_some()\n'
        f'{indent}{{\n'
        f'{indent}    Err(std::io::Error::other("unexpected Python launcher override"))\n'
        f'{indent}}} else {{\n'
        f'{indent}    {command_type}::new("{interpreter}")\n'
        f'{indent}        .args(["-E", "-S", {script}, {probe_input}, "{entry}"])\n'
        f'{indent}        .status()\n'
        f'{indent}}};\n'
    )


def replace(path, needle, updated):
    original = path.read_text(encoding="utf-8")
    if original.count(needle) != 1:
        raise FixtureError("source revision does not match the instrumentation site")
    path.write_text(original.replace(needle, updated, 1), encoding="utf-8")


def append(path, text):
    with path.open("a", encoding="utf-8") as output:
        output.write(text)


def check_source(layout, entry, module):
    opening = {
        "commit-hook": "        TrailerMode::Commit(path) => (Some(path), Rules::Commit),\n",
        "check-bans": "pub(super) fn run(self_test: bool, output: &mut impl Write) -> Result<(), Error> {\n",
    }[entry]
    indent = "            " if entry == "commit-hook" else "    "
    statement = command(layout, entry, "crate::Command", indent)
    checked = (
        f'{indent}let status = status.map_err(Error::io("start stage-a observer"))?;\n'
        f'{indent}Error::check_status("stage-a observer", status)?;\n'
    )
    if entry == "commit-hook":
        updated = (
            "        TrailerMode::Commit(path) => {\n" + statement + checked
            + "            (Some(path), Rules::Commit)\n        }\n"
        )
    else:
        updated = opening + statement + checked
    replace(module, opening, updated)


def tests(layout, nextest, rustdoc):
    xtask = layout.work / "crates" / "xtask" / "src"
    if nextest:
        append(
            xtask / "tests.rs",
            f"\n#[test]\nfn stage_a_observes_nextest_context() {{\n"
            + command(layout, nextest, "crate::Command")
            + "    assert!(status.is_ok_and(|status| status.success()));\n}\n",
        )
    if rustdoc:
        doc = (
            "/// Observes the disposable fixture's rustdoc context.\n"
            "///\n/// ```\n"
            + "".join("/// " + line + "\n" for line in command(layout, rustdoc, indent="").splitlines())
            + "/// assert!(status.is_ok_and(|status| status.success()));\n/// ```\n"
            "pub fn stage_a_observes_rustdoc_context() {}\n"
        )
        append(xtask / "lib.rs", "\n" + doc)


def os_tests(layout, nextest, rustdoc):
    os_crate = layout.work / "crates" / "ironafs-os" / "src"
    if nextest:
        # This context may invoke its test binary through sudo, unshare,
        # or a restricted device tree. The observer remains a child there.
        text = (
            "\n#[cfg(all(test, not(miri)))]\n"
            "#[test]\nfn stage_a_observes_nextest_context() {\n"
            + command(layout, nextest)
            + "    assert!(status.is_ok_and(|status| status.success()));\n}\n"
        )
        append(os_crate / "lib.rs", text)
    if rustdoc:
        doc = (
            "/// Observes the disposable fixture's target rustdoc context.\n"
            "///\n/// ```\n"
            + "".join("/// " + line + "\n" for line in command(layout, rustdoc, indent="").splitlines())
            + "/// assert!(status.is_ok_and(|status| status.success()));\n/// ```\n"
            "pub fn stage_a_observes_target_rustdoc_context() {}\n"
        )
        append(os_crate / "lib.rs", "\n" + doc)


def fuzz_replay(layout):
    fuzz = layout.work / "fuzz"
    target = fuzz / "fuzz_targets" / "ironafs-os_fdpass.rs"
    opening = "fuzz_target!(|input: &[u8]| {\n"
    seed = f"stage-a-replay-{layout.manifest.run}"
    observer = (
        f'    if input == b"{seed}" {{\n'
        + command(layout, "program", indent="        ")
        + "        assert!(status.is_ok_and(|status| status.success()));\n    }\n"
    )
    replace(target, opening, opening + observer)
    write_new(fuzz / "seeds" / "ironafs-os_fdpass" / "stage-a-witness",
              seed.encode("ascii"))


def install(layout):
    entry = layout.manifest.entry
    context = layout.manifest.context
    work = layout.work
    xtask = work / "crates" / "xtask"
    mount = mount_kind(context)
    if mount is not None:
        if entry != "nextest":
            raise FixtureError("the selected mount case supplies the H2 test context")
        source = work / "crates" / "ironafs-os" / "src" / "linux_mount" / "tests" / "kernel.rs"
        anchor = f"fn {CASES[mount]}() {{\n"
        replace(source, anchor, anchor + command(layout, entry, "Command")
                + "    assert!(status.is_ok_and(|status| status.success()));\n")
    elif context == "fuzz-replay":
        if entry != "program":
            raise FixtureError("seed replay supplies the H4 program context")
        fuzz_replay(layout)
    elif entry == "build":
        path = work / "crates" / "ironafs-os" / "build.rs"
        opening = "fn main() -> ExitCode {\n"
        replace(
            path,
            opening,
            opening + command(layout, entry)
            + "    if !status.is_ok_and(|status| status.success()) {\n"
              "        return ExitCode::FAILURE;\n"
              "    }\n",
        )
    elif entry == "program":
        body = (
            HEADER + "\nuse std::process::ExitCode;\n\nfn main() -> ExitCode {\n"
            + command(layout, entry)
            + "    if status.is_ok_and(|status| status.success()) {\n"
              "        ExitCode::SUCCESS\n"
              "    } else {\n"
              "        ExitCode::FAILURE\n"
              "    }\n}\n"
        )
        write_new(xtask / "examples" / "stage_a.rs", body.encode("ascii"))
    elif entry == "commit-hook":
        check_source(layout, entry, xtask / "src" / "trailers.rs")
    elif entry == "check-bans":
        check_source(layout, entry, xtask / "src" / "bans.rs")
    elif entry.startswith("push-"):
        tests(layout, "push-nextest", "push-rustdoc")
    elif context == "workspace":
        tests(layout, "nextest" if entry == "nextest" else None,
              "rustdoc" if entry == "rustdoc" else None)
    else:
        os_tests(layout, "nextest" if entry == "nextest" else None,
                 "rustdoc" if entry == "rustdoc" else None)
