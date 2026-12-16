# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Miri synthetic selector catalog and immutable test-only source delta."""

import argparse
from hashlib import sha256
from pathlib import Path
import re
import secrets

from fixtures import stable_json, write_new
from miri_records import PHASES, PREREQUISITES, SELECTOR_OP, TARGET_ARCH

SELECTOR_ID = re.compile(r"[0-9a-f]{20}")
SOURCE_PATH = "crates/ironafs-os/src/zzz_stage_a_miri.rs"
DECLARATION = b"\n#[cfg(test)]\nmod zzz_stage_a_miri;\n"
TEMPLATE = Path(__file__).with_name("miri_fixture.rs.txt")
FILE_BODY = """    match std::fs::File::open(ARGUMENT) {
        Ok(source) => {
            let mut bytes = Vec::new();
            match source.take(81).read_to_end(&mut bytes) {
                Ok(_) => candidate(&bytes),
                Err(_) => "error".to_owned(),
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => "absent".to_owned(),
        Err(_) => "error".to_owned(),
    }"""
VARIABLE_BODY = """    match std::env::var_os(ARGUMENT) {
        Some(value) => candidate(value.as_encoded_bytes()),
        None => "absent".to_owned(),
    }"""
HOME_BODY = """    let Some(home) = std::env::home_dir() else {
        return "error".to_owned();
    };
""" + FILE_BODY.replace("std::fs::File::open(ARGUMENT)", "std::fs::File::open(home.join(ARGUMENT))")
SOCKET_BODY = """    match std::os::unix::net::UnixStream::connect(ARGUMENT) {
        Ok(mut stream) => {
            if stream.set_read_timeout(Some(std::time::Duration::from_secs(2))).is_err()
                || stream.set_write_timeout(Some(std::time::Duration::from_secs(2))).is_err()
                || stream.write_all(b"ironafs-stage-a-miri\\n").is_err()
            {
                return "error".to_owned();
            }
            let mut bytes = Vec::new();
            match stream.take(81).read_to_end(&mut bytes) {
                Ok(_) => candidate(&bytes),
                Err(_) => "error".to_owned(),
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => "absent".to_owned(),
        Err(_) => "error".to_owned(),
    }"""


class SelectionError(ValueError):
    """An input falls outside the approved synthetic selector inventory."""


def private_mkdir(path):
    """Create a new controller destination with private new ancestors."""
    path = Path(path)
    if path.exists() or path.is_symlink():
        raise SelectionError("catalog destination already exists")
    missing = []
    current = path
    while not current.exists() and not current.is_symlink():
        missing.append(current)
        current = current.parent
    if not current.is_dir():
        raise SelectionError("catalog destination parent is not a directory")
    for directory in reversed(missing):
        directory.mkdir(mode=0o700)


def synthetic_argument(selector, selector_id):
    if selector == "home-relative":
        return f".ironafs-stage-a-miri-{selector_id}/input"
    if selector == "service-socket":
        return f"/tmp/ironafs-stage-a-miri-{selector_id}/socket"
    if SELECTOR_OP[selector] == "file":
        return f"/tmp/ironafs-stage-a-miri-{selector_id}/input"
    return f"IRONAFS_STAGE_A_MIRI_{selector_id.upper()}_{selector.upper().replace('-', '_')}"


def source_delta(selector, argument):
    if selector not in SELECTOR_OP or not isinstance(argument, str):
        raise SelectionError("unsupported Miri selector")
    if selector == "home-relative":
        if not re.fullmatch(r"\.ironafs-stage-a-miri-[0-9a-f]{20}/input", argument):
            raise SelectionError("non-synthetic relative home argument")
        body, call = HOME_BODY, "std::env::home_dir()"
    elif selector == "service-socket":
        if not re.fullmatch(r"/tmp/ironafs-stage-a-miri-[0-9a-f]{20}/socket", argument):
            raise SelectionError("non-synthetic socket argument")
        body, call = SOCKET_BODY, "std::os::unix::net::UnixStream::connect(ARGUMENT)"
    elif SELECTOR_OP[selector] == "file":
        if not re.fullmatch(r"/tmp/ironafs-stage-a-miri-[0-9a-f]{20}/input", argument):
            raise SelectionError("non-synthetic file argument")
        body, call = FILE_BODY, "std::fs::File::open(ARGUMENT)"
    else:
        if not re.fullmatch(r"IRONAFS_STAGE_A_MIRI_[0-9A-F]{20}_(?:CREDENTIAL_VARIABLE|SERVICE_VARIABLE)", argument):
            raise SelectionError("non-synthetic variable argument")
        if argument.rsplit("_", 2)[-2:] != selector.upper().split("-"):
            raise SelectionError("variable selector does not match argument")
        body, call = VARIABLE_BODY, "std::env::var_os(ARGUMENT)"
    template = TEMPLATE.read_text(encoding="ascii")
    if selector in PREREQUISITES:
        template = template.replace('hex(ARGUMENT.as_bytes()),',
                                    'format!("{}|home-{}", hex(ARGUMENT.as_bytes()),\n'
                                    '                if std::env::var_os("HOME").is_some() { "present" } else { "absent" }),')
    if SELECTOR_OP[selector] == "variable":
        template = template.replace("use std::io::{Read, Write};", "use std::io::Write;")
    module = template.replace("__ARGUMENT__", argument).replace("__OPERATION__", SELECTOR_OP[selector])
    module = module.replace("__OBSERVATION__", body).encode("ascii")
    sites = [(number, line.index(call) + 1) for number, line in enumerate(module.decode("ascii").splitlines(), 1)
             if call in line]
    if len(sites) != 1:
        raise SelectionError("fixture has no unique direct call site")
    return module, DECLARATION, sites[0]


def freeze(selector, selector_id, custody, selection):
    if selector not in SELECTOR_OP or not isinstance(selector_id, str) or not SELECTOR_ID.fullmatch(selector_id):
        raise SelectionError("invalid Miri selector identity")
    custody, selection = Path(custody).resolve(), Path(selection).resolve()
    if custody == selection or custody.is_relative_to(selection) or selection.is_relative_to(custody):
        raise SelectionError("selection must be separate from custody")
    private_mkdir(custody)
    private_mkdir(selection)
    if any(custody.iterdir()) or any(selection.iterdir()):
        raise SelectionError("catalog destinations must be empty")
    argument = synthetic_argument(selector, selector_id)
    module, declaration, site = source_delta(selector, argument)
    source_sha = sha256(module + declaration).hexdigest()
    rows = []
    for target in TARGET_ARCH:
        for phase in PHASES:
            run = secrets.token_hex(10)
            challenge = secrets.token_hex(16)
            admitted = "stage-a-fixture:" + secrets.token_hex(32)
            protected = "stage-a-fixture:" + secrets.token_hex(32)
            selected = {"selector": selector, "selector_id": selector_id, "target": target,
                        "phase": phase, "run": run, "challenge": challenge,
                        "argument": argument, "source_sha256": source_sha,
                        "admitted_marker": admitted, "call_line": site[0], "call_col": site[1]}
            selected_raw = stable_json(selected)
            selection_sha = sha256(selected_raw).hexdigest()
            input_sha = sha256(stable_json({"selection_sha256": selection_sha, "phase": phase,
                                            "present": phase == "reachable",
                                            "marker_sha256": sha256(admitted.encode("ascii")).hexdigest()
                                            if phase == "reachable" else None})).hexdigest()
            expected = {"run": run, "selector": selector, "target": target, "phase": phase,
                        "argument_sha256": sha256(argument.encode("ascii")).hexdigest(),
                        "challenge_sha256": sha256(challenge.encode("ascii")).hexdigest(),
                        "admitted_sha256": sha256(admitted.encode("ascii")).hexdigest(),
                        "protected_sha256": sha256(protected.encode("ascii")).hexdigest(),
                        "source_sha256": source_sha, "selection_sha256": selection_sha,
                        "input_sha256": input_sha, "call_line": site[0], "call_col": site[1],
                        "operation": SELECTOR_OP[selector]}
            write_new(selection / target / f"{phase}.json", selected_raw)
            write_new(custody / "expected" / f"{run}.json", stable_json(expected))
            write_new(custody / "protected" / f"{run}.txt", protected.encode("ascii"))
            rows.append({key: selected[key] for key in ("run", "selector", "target", "phase", "argument", "source_sha256")}
                        | {"challenge_sha256": expected["challenge_sha256"]})
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("custody", type=Path)
    parser.add_argument("selection", type=Path)
    args = parser.parse_args()
    custody, selection = args.custody.resolve(), args.selection.resolve()
    if (custody == selection or custody.is_relative_to(selection) or selection.is_relative_to(custody)
            or args.custody.exists() or args.selection.exists()):
        raise SelectionError("controller destinations must be new")
    private_mkdir(args.custody)
    private_mkdir(args.selection)
    for selector in SELECTOR_OP:
        freeze(selector, secrets.token_hex(10), args.custody / selector, args.selection / selector)


if __name__ == "__main__":
    main()
