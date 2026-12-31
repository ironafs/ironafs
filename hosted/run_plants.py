# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""Run hosted kernel fault plants against IronAFS's lab mount tests.

Standard library only; intended to be invoked with `python3 -I`.
"""

import argparse
import json
import os
import pathlib
import platform
import re
import shutil
import subprocess
import sys
import tempfile
import time

KERNEL_PREFIX = "mount::tests::kernel::"
PTRACE_PREFIXES = (
    "cutoff::parent_death_",
    "lab::killed_socket_parent_",
    "lab_shutdown::mount_lab_parent_death_",
)
PASS_RE = re.compile(r"^test result: ok\. 1 passed; 0 failed; 0 ignored;", re.M)
FAIL_RE = re.compile(r"^test result: FAILED\. 0 passed; 1 failed; 0 ignored;", re.M)


def default_target():
    machine = platform.machine()
    if machine == "x86_64":
        return "x86_64-unknown-linux-gnu"
    if machine in ("aarch64", "arm64"):
        return "aarch64-unknown-linux-gnu"
    return f"{machine}-unknown-linux-gnu"


def repo_root():
    return pathlib.Path(__file__).resolve().parent.parent


def slug(text):
    return re.sub(r"[^A-Za-z0-9._-]+", "_", text).strip("_")


def parse_shard(value):
    parts = value.split("/")
    if len(parts) != 2 or not parts[0].isdigit() or not parts[1].isdigit():
        raise argparse.ArgumentTypeError(f"shard must be I/N (1-indexed), got {value!r}")
    index, total = int(parts[0]), int(parts[1])
    if total < 1 or index < 1 or index > total:
        raise argparse.ArgumentTypeError(f"invalid shard {value!r}: require 1 <= I <= N")
    return index, total


def select_shard(plants, shard):
    if shard is None:
        return list(plants)
    index, total = shard
    return [plant for i, plant in enumerate(plants) if (i % total) == (index - 1)]


def load_plants(path):
    with open(path, "r", encoding="utf-8") as handle:
        data = json.load(handle)
    if not isinstance(data, list) or not data:
        raise ValueError(f"{path}: expected a non-empty JSON array")
    return data


def validate_plants(root, plants):
    errors = []
    seen_names = set()
    seen_mutations = set()
    required = ("name", "file", "old", "new", "cases", "expect")
    for idx, entry in enumerate(plants):
        if not isinstance(entry, dict):
            errors.append(f"entry {idx}: not an object")
            continue
        missing = [k for k in required if k not in entry]
        if missing:
            errors.append(f"entry {idx}: missing keys {missing}")
            continue
        name = entry["name"]
        rel_file = entry["file"]
        old = entry["old"]
        new = entry["new"]
        cases = entry["cases"]
        expect = entry["expect"]
        if not isinstance(name, str) or not name.strip():
            errors.append(f"entry {idx}: invalid name")
            continue
        if name in seen_names:
            errors.append(f"{name}: duplicate plant name")
        seen_names.add(name)
        if not isinstance(rel_file, str) or not rel_file or rel_file.startswith("/"):
            errors.append(f"{name}: invalid relative file path {rel_file!r}")
            continue
        target = (root / rel_file).resolve()
        try:
            target.relative_to(root.resolve())
        except ValueError:
            errors.append(f"{name}: file escapes repository: {rel_file}")
            continue
        if not target.is_file():
            errors.append(f"{name}: missing file {rel_file}")
            continue
        if not isinstance(old, str) or not old:
            errors.append(f"{name}: old text must be a non-empty string")
        if not isinstance(new, str):
            errors.append(f"{name}: new text must be a string")
        if old == new:
            errors.append(f"{name}: old and new text are identical")
        mutation_key = (rel_file, old, new)
        if mutation_key in seen_mutations:
            errors.append(f"{name}: duplicate mutation on {rel_file}")
        seen_mutations.add(mutation_key)
        if isinstance(old, str) and old:
            source = target.read_text(encoding="utf-8")
            count = source.count(old)
            if count != 1:
                errors.append(f"{name}: old text occurs {count} times in {rel_file} (expected 1)")
        if not isinstance(cases, list) or not cases or not all(isinstance(c, str) and c for c in cases):
            errors.append(f"{name}: cases must be a non-empty list of strings")
        else:
            if len(set(cases)) != len(cases):
                errors.append(f"{name}: duplicate case names")
            for case in cases:
                if not case.startswith(KERNEL_PREFIX):
                    errors.append(f"{name}: case {case!r} does not start with {KERNEL_PREFIX!r}")
        if not isinstance(expect, str) or not expect:
            errors.append(f"{name}: expect must be a non-empty string")
        helper = entry.get("c_helper")
        if helper is not None:
            if not isinstance(helper, dict):
                errors.append(f"{name}: c_helper must be an object")
            else:
                h_name = helper.get("name")
                h_src = helper.get("source")
                if not isinstance(h_name, str) or not h_name or "/" in h_name:
                    errors.append(f"{name}: invalid c_helper.name {h_name!r}")
                if not isinstance(h_src, str) or not (root / h_src).is_file():
                    errors.append(f"{name}: missing c_helper.source {h_src!r}")
    return errors


def git_diff_quiet(root):
    proc = subprocess.run(
        ["git", "diff", "--quiet"],
        cwd=root,
        stdin=subprocess.DEVNULL,
        capture_output=True,
        timeout=30,
    )
    return proc.returncode == 0


def as_text(value):
    if value is None:
        return ""
    if isinstance(value, bytes):
        return value.decode("utf-8", errors="replace")
    return value


def run_cargo_artifact(root, cmd, predicate, timeout_s):
    start = time.monotonic()
    try:
        proc = subprocess.run(
            cmd,
            cwd=root,
            stdin=subprocess.DEVNULL,
            capture_output=True,
            text=True,
            timeout=timeout_s,
        )
    except subprocess.TimeoutExpired as exc:
        elapsed = round(time.monotonic() - start, 2)
        out = as_text(exc.stdout) + as_text(exc.stderr)
        return None, False, True, elapsed, out
    elapsed = round(time.monotonic() - start, 2)
    combined = proc.stdout + ("\n" if proc.stdout and proc.stderr else "") + proc.stderr
    if proc.returncode != 0:
        return None, False, False, elapsed, combined
    found = None
    for line in proc.stdout.splitlines():
        line = line.strip()
        if not line.startswith("{"):
            continue
        try:
            item = json.loads(line)
        except json.JSONDecodeError:
            continue
        if predicate(item):
            found = item["executable"]
    if not found or not os.access(found, os.X_OK):
        return None, False, False, elapsed, combined + "\nmissing executable artifact\n"
    return found, True, False, elapsed, combined


def build_programs(root, target, timeout_s, build_log_path, helper=None, helper_dir=None):
    """Build the three programs exactly as ci.yml's lab-mount step does."""
    logs = []
    specs = [
        (
            "lab-tests",
            [
                "cargo", "test", "--offline", "-j", "3",
                "-p", "ironafs-rx-lab", "--lib",
                "--target", target, "--locked", "--no-run",
                "--message-format", "json",
            ],
            lambda item: (
                item.get("reason") == "compiler-artifact"
                and bool(item.get("executable"))
                and bool(item.get("profile", {}).get("test"))
            ),
        ),
        (
            "ironafs-rx-mount",
            [
                "cargo", "build", "--offline", "-j", "3",
                "-p", "ironafs-rx-lab", "--bin", "ironafs-rx-mount",
                "--target", target, "--locked",
                "--message-format", "json",
            ],
            lambda item: (
                item.get("reason") == "compiler-artifact"
                and item.get("target", {}).get("name") == "ironafs-rx-mount"
                and bool(item.get("executable"))
            ),
        ),
        (
            "ironafs-rx-mount-routes",
            [
                "cargo", "build", "--offline", "-j", "3",
                "-p", "ironafs-rx-lab", "--bin", "ironafs-rx-mount-routes",
                "--target", target, "--locked",
                "--message-format", "json",
            ],
            lambda item: (
                item.get("reason") == "compiler-artifact"
                and item.get("target", {}).get("name") == "ironafs-rx-mount-routes"
                and bool(item.get("executable"))
            ),
        ),
        (
            "mount-socket-child",
            [
                "cargo", "build", "--offline", "-j", "3",
                "-p", "ironafs-rx-lab", "--example", "mount-socket-child",
                "--target", target, "--locked",
                "--message-format", "json",
            ],
            lambda item: (
                item.get("reason") == "compiler-artifact"
                and item.get("target", {}).get("name") == "mount-socket-child"
                and bool(item.get("executable"))
            ),
        ),
    ]
    artifacts = {}
    ok = True
    timed_out = False
    for label, cmd, pred in specs:
        exe, step_ok, step_to, elapsed, output = run_cargo_artifact(root, cmd, pred, timeout_s)
        logs.append(f"=== build {label} ({elapsed}s, ok={step_ok}, timeout={step_to}) ===\n{output}\n")
        if not step_ok:
            ok = False
            timed_out = timed_out or step_to
            break
        artifacts[label] = exe
    if ok and helper is not None:
        out_bin = os.path.join(helper_dir, helper["name"])
        src = str(root / helper["source"])
        start = time.monotonic()
        try:
            proc = subprocess.run(
                ["cc", "-pthread", src, "-o", out_bin],
                cwd=root,
                stdin=subprocess.DEVNULL,
                capture_output=True,
                text=True,
                timeout=60,
            )
            elapsed = round(time.monotonic() - start, 2)
            out = proc.stdout + proc.stderr
            if proc.returncode != 0 or not os.access(out_bin, os.X_OK):
                ok = False
            else:
                artifacts["c_helper"] = (helper["name"], out_bin)
            logs.append(f"=== build c_helper {helper['name']} ({elapsed}s, rc={proc.returncode}) ===\n{out}\n")
        except subprocess.TimeoutExpired as exc:
            elapsed = round(time.monotonic() - start, 2)
            ok = False
            timed_out = True
            logs.append(
                f"=== build c_helper {helper['name']} ({elapsed}s, timeout=True) ===\n"
                f"{as_text(exc.stdout)}{as_text(exc.stderr)}\n"
            )
    build_log_path.write_text("".join(logs), encoding="utf-8", errors="replace")
    return ok, timed_out, artifacts


def run_kernel_case(artifacts, outside, test_name, case_timeout, log_path):
    """Run one kernel case with the exact ci.yml sandbox command and fixture layout."""
    short = test_name[len(KERNEL_PREFIX):]
    needs_ptrace = short.startswith(PTRACE_PREFIXES)
    bounding = "-all,+sys_admin,+dac_override,+setuid,+setgid,+setpcap,+kill"
    if needs_ptrace:
        bounding += ",+sys_ptrace"

    fixture = tempfile.mkdtemp(prefix="ironafs-mount.", dir="/tmp")
    start = time.monotonic()
    timed_out = False
    returncode = None
    output = ""
    extra_logs = ""
    try:
        os.chmod(fixture, 0o755)
        for name in ("lab-tests", "ironafs-rx-mount", "ironafs-rx-mount-routes", "mount-socket-child"):
            dst = os.path.join(fixture, name)
            shutil.copyfile(artifacts[name], dst)
            os.chmod(dst, 0o755)
        if "c_helper" in artifacts:
            h_name, h_bin = artifacts["c_helper"]
            dst = os.path.join(fixture, h_name)
            shutil.copyfile(h_bin, dst)
            os.chmod(dst, 0o755)

        cmd = [
            "sudo", "-n",
            "timeout", "--signal=KILL", f"{case_timeout}s",
            "unshare", "--mount", "--propagation", "private",
            "--pid", "--fork", "--kill-child", "--mount-proc", "--",
            "setpriv", f"--bounding-set={bounding}",
            "--no-new-privs", "--inh-caps=-all", "--ambient-caps=-all", "--",
            "env",
            "-u", "IRONAFS_MOUNT_TEST_ACTION",
            "-u", "IRONAFS_MOUNT_TEST_IO",
            "-u", "IRONAFS_MOUNT_PROCESS_CASE",
            f"IRONAFS_MOUNT_TEST_OUTSIDE={outside}",
            f"IRONAFS_MOUNT_TEST_DIR={fixture}",
            os.path.join(fixture, "lab-tests"),
            "--ignored", "--exact", test_name, "--color", "never",
        ]
        try:
            proc = subprocess.run(
                cmd,
                stdin=subprocess.DEVNULL,
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
                text=True,
                errors="replace",
                timeout=case_timeout + 30,
            )
            returncode = proc.returncode
            output = proc.stdout or ""
            if returncode in (124, 137):
                timed_out = True
        except subprocess.TimeoutExpired as exc:
            timed_out = True
            returncode = -9
            output = as_text(exc.output)

        try:
            found = subprocess.run(
                [
                    "sudo", "-n", "find", fixture, "-xdev",
                    "-type", "f", "-name", "*.log",
                    "-print", "-exec", "tail", "-n", "60", "--", "{}", ";",
                ],
                stdin=subprocess.DEVNULL,
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
                text=True,
                errors="replace",
                timeout=30,
            )
            extra_logs = found.stdout or ""
        except (subprocess.TimeoutExpired, OSError) as exc:
            extra_logs = f"(failed to collect fixture *.log: {exc})\n"
    finally:
        try:
            subprocess.run(
                ["sudo", "-n", "rm", "-rf", "--one-file-system", "--", fixture],
                stdin=subprocess.DEVNULL,
                capture_output=True,
                timeout=30,
            )
        except (subprocess.TimeoutExpired, OSError):
            pass

    elapsed = round(time.monotonic() - start, 2)
    full_log = output
    if extra_logs:
        full_log += "\n=== fixture *.log ===\n" + extra_logs
    log_path.write_text(full_log, encoding="utf-8", errors="replace")
    return returncode, timed_out, elapsed, output


def judge_case(returncode, timed_out, test_name, output, expect):
    if timed_out:
        return "TIMED OUT"
    if returncode == 0 and PASS_RE.search(output):
        return "NOT CAUGHT"
    test_reported_failure = (
        returncode != 0
        and FAIL_RE.search(output) is not None
        and (
            f"    {test_name}\n" in output
            or f"---- {test_name} stdout ----" in output
            or f"test {test_name} ... FAILED" in output
        )
    )
    if test_reported_failure and expect in output:
        return "CAUGHT"
    return "WRONG FAILURE"


def run_control(label, root, target, outside, cases, build_timeout, case_timeout, logs_dir):
    build_log = logs_dir / f"{label}-build.log"
    ok, build_to, artifacts = build_programs(root, target, build_timeout, build_log)
    if not ok:
        return {
            "kind": "control",
            "name": label,
            "verdict": "TIMED OUT" if build_to else "BUILD FAILED",
            "build_log": str(build_log),
            "cases": [],
        }
    case_results = []
    all_passed = True
    for idx, test_name in enumerate(cases, 1):
        case_log = logs_dir / f"{label}-{idx:02d}-{slug(test_name)}.log"
        rc, timed_out, elapsed, output = run_kernel_case(
            artifacts, outside, test_name, case_timeout, case_log
        )
        passed = (not timed_out) and rc == 0 and PASS_RE.search(output) is not None
        if not passed:
            all_passed = False
        case_results.append({
            "case": test_name,
            "verdict": "PASS" if passed else ("TIMED OUT" if timed_out else "FAIL"),
            "returncode": rc,
            "elapsed_s": elapsed,
            "log": str(case_log),
        })
    return {
        "kind": "control",
        "name": label,
        "verdict": "PASS" if all_passed else "FAIL",
        "build_log": str(build_log),
        "cases": case_results,
    }


def run_one_plant(plant, root, target, outside, build_timeout, case_timeout, logs_dir):
    name = plant["name"]
    rel_file = plant["file"]
    target_path = root / rel_file
    old = plant["old"]
    new = plant["new"]
    cases = plant["cases"]
    expect = plant["expect"]
    helper = plant.get("c_helper")

    if not git_diff_quiet(root):
        raise RuntimeError(f"working tree is dirty before plant {name}")

    original_bytes = target_path.read_bytes()
    original_text = original_bytes.decode("utf-8")
    count = original_text.count(old)
    if count != 1:
        raise RuntimeError(f"{name}: expected 1 occurrence of old text in {rel_file}, found {count}")

    mutated_bytes = original_text.replace(old, new, 1).encode("utf-8")
    build_log = logs_dir / f"plant-{slug(name)}-build.log"
    helper_dir = tempfile.mkdtemp(prefix="ironafs-helper.")
    case_results = []
    verdict = "BUILD FAILED"
    planted_mtime_ns = None
    try:
        target_path.write_bytes(mutated_bytes)
        planted_mtime_ns = target_path.stat().st_mtime_ns
        ok, build_to, artifacts = build_programs(
            root, target, build_timeout, build_log, helper=helper, helper_dir=helper_dir
        )
        if not ok:
            verdict = "TIMED OUT" if build_to else "BUILD FAILED"
        else:
            for idx, test_name in enumerate(cases, 1):
                case_log = logs_dir / f"plant-{slug(name)}-{idx:02d}-{slug(test_name)}.log"
                rc, timed_out, elapsed, output = run_kernel_case(
                    artifacts, outside, test_name, case_timeout, case_log
                )
                c_verdict = judge_case(rc, timed_out, test_name, output, expect)
                case_results.append({
                    "case": test_name,
                    "verdict": c_verdict,
                    "returncode": rc,
                    "elapsed_s": elapsed,
                    "log": str(case_log),
                })
            verdicts = [c["verdict"] for c in case_results]
            if all(v == "CAUGHT" for v in verdicts):
                verdict = "CAUGHT"
            elif "NOT CAUGHT" in verdicts:
                verdict = "NOT CAUGHT"
            elif "TIMED OUT" in verdicts:
                verdict = "TIMED OUT"
            else:
                verdict = "WRONG FAILURE"
    finally:
        target_path.write_bytes(original_bytes)
        if planted_mtime_ns is not None:
            restored_stat = target_path.stat()
            if restored_stat.st_mtime_ns <= planted_mtime_ns:
                bump = planted_mtime_ns + 1_000_000
                os.utime(target_path, ns=(restored_stat.st_atime_ns, bump))
        shutil.rmtree(helper_dir, ignore_errors=True)

    if not git_diff_quiet(root):
        raise RuntimeError(f"git diff --quiet failed after restoring {rel_file} for plant {name}")

    return {
        "kind": "plant",
        "name": name,
        "file": rel_file,
        "expect": expect,
        "verdict": verdict,
        "build_log": str(build_log),
        "cases": case_results,
    }


def format_table(records):
    headers = ("Kind", "Name", "Verdict", "Cases")
    rows = []
    for rec in records:
        case_summary = ", ".join(
            f"{c['case'].split('::')[-1]}={c['verdict']}({c['elapsed_s']}s)"
            for c in rec["cases"]
        ) or "-"
        rows.append((rec["kind"], rec["name"], rec["verdict"], case_summary))
    widths = [max([len(headers[i])] + [len(r[i]) for r in rows]) for i in range(4)]
    lines = [
        "  ".join(headers[i].ljust(widths[i]) for i in range(4)),
        "  ".join("-" * widths[i] for i in range(4)),
    ]
    for row in rows:
        lines.append("  ".join(row[i].ljust(widths[i]) for i in range(4)))
    return "\n".join(lines) + "\n"


def emit(record, jsonl_handle):
    line = json.dumps(record, sort_keys=True)
    print(line, flush=True)
    jsonl_handle.write(line + "\n")
    jsonl_handle.flush()


def main():
    root = repo_root()
    parser = argparse.ArgumentParser(description="Run hosted kernel fault plants.")
    parser.add_argument(
        "--plants",
        default=str(root / "hosted" / "plants.json"),
        help="Path to plants.json",
    )
    parser.add_argument(
        "--logs",
        default=str(root / "hosted" / "logs"),
        help="Directory for per-case logs and results.jsonl",
    )
    parser.add_argument(
        "--target",
        default=default_target(),
        help="Rust target triple",
    )
    parser.add_argument(
        "--shard",
        type=parse_shard,
        default=None,
        help="Split plants across jobs as I/N (1-indexed)",
    )
    parser.add_argument(
        "--case-timeout",
        type=int,
        default=600,
        help="Per-case timeout in seconds (default 600)",
    )
    parser.add_argument(
        "--build-timeout",
        type=int,
        default=600,
        help="Per-build command timeout in seconds (default 600)",
    )
    parser.add_argument(
        "--list",
        action="store_true",
        help="List selected plants and exit",
    )
    parser.add_argument(
        "--check",
        action="store_true",
        help="Validate plants.json without building or running",
    )
    args = parser.parse_args()

    plants = load_plants(args.plants)
    errors = validate_plants(root, plants)
    if args.check:
        if errors:
            for err in errors:
                print(f"ERROR: {err}", file=sys.stderr)
            return 1
        print(f"OK: {len(plants)} plants validated in {args.plants}")
        return 0
    if errors:
        for err in errors:
            print(f"ERROR: {err}", file=sys.stderr)
        return 1

    selected = select_shard(plants, args.shard)
    if args.list:
        for idx, plant in enumerate(selected, 1):
            print(f"{idx:2d}. {plant['name']} ({plant['file']})")
            for case in plant["cases"]:
                print(f"      case: {case}")
            print(f"      expect: {plant['expect']!r}")
        return 0

    if not selected:
        print("No plants selected for this shard.", flush=True)
        return 0

    if not git_diff_quiet(root):
        print("ERROR: working tree has unstaged diffs before starting", file=sys.stderr)
        return 1

    outside = os.readlink("/proc/self/ns/mnt")
    logs_dir = pathlib.Path(args.logs).resolve()
    logs_dir.mkdir(parents=True, exist_ok=True)
    jsonl_path = logs_dir / "results.jsonl"

    control_cases = []
    for plant in selected:
        for case in plant["cases"]:
            if case not in control_cases:
                control_cases.append(case)

    records = []
    with open(jsonl_path, "w", encoding="utf-8") as jsonl_handle:
        start_ctrl = run_control(
            "control-start",
            root,
            args.target,
            outside,
            control_cases,
            args.build_timeout,
            args.case_timeout,
            logs_dir,
        )
        records.append(start_ctrl)
        emit(start_ctrl, jsonl_handle)

        for plant in selected:
            rec = run_one_plant(
                plant,
                root,
                args.target,
                outside,
                args.build_timeout,
                args.case_timeout,
                logs_dir,
            )
            records.append(rec)
            emit(rec, jsonl_handle)

        end_ctrl = run_control(
            "control-end",
            root,
            args.target,
            outside,
            control_cases,
            args.build_timeout,
            args.case_timeout,
            logs_dir,
        )
        records.append(end_ctrl)
        emit(end_ctrl, jsonl_handle)

    table = format_table(records)
    (logs_dir / "summary.txt").write_text(table, encoding="utf-8")
    print("\n" + table, end="", flush=True)

    all_ok = (
        start_ctrl["verdict"] == "PASS"
        and end_ctrl["verdict"] == "PASS"
        and all(r["verdict"] == "CAUGHT" for r in records if r["kind"] == "plant")
    )
    return 0 if all_ok else 1


if __name__ == "__main__":
    sys.exit(main())
