# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Finite checks for F98's model and parent cases and FUSE closing.

Time is an ordered mark or reporting deadline. Clock failure ends the
wait without another time read. Kill request and effect are separate.
The model covers no kernel
timing, bytes, mount command ABI or #553 daemon waiting.
"""

from collections import deque
from dataclasses import dataclass, replace


@dataclass(frozen=True)
class Mount:
    write: str = "idle"
    stop: bool = False
    helper: bool = False
    exited: str = ""
    reaped: bool = False
    cutoff_due: bool = False
    cutoff: bool = False
    boot_cap: bool = True
    clock_failed: bool = False
    force_ended: bool = False
    original: bool = True
    commands: tuple = ()
    unreaped_commands: tuple = ()
    detach: str = ""
    confirmed: bool = False
    sibling: bool = True
    expired: bool = False
    recorded: bool = False
    served_while_held: bool = False
    report: tuple = ()


def report(state, fault):
    timeout_failed = state.unreaped_commands and fault != "forget timeout failure"
    success = (
        state.exited == "clean" and not state.cutoff_due
        and state.confirmed and not timeout_failed
    )
    if fault == "detach means success" and state.confirmed:
        success = True
    reason = "cut off" if state.cutoff or state.exited == "aborted" else "failed"
    named_commands = state.unreaped_commands
    if "force" in state.commands and not state.force_ended:
        if fault != "omit unreaped force at bound" or not state.expired:
            named_commands += ("umount --force --lazy",)
    if fault == "label late exit cutoff" and state.cutoff_due and reason == "failed":
        reason = "cut off"
    return (
        0 if success else 1,
        "" if success else reason,
        not state.confirmed,
        not state.reaped,
        () if fault == "omit unreaped command" and state.confirmed else named_commands,
    )


def force_detach(state, fault):
    kill = ("kill",)
    force = ("force",) if state.original or fault == "unchecked path" else ()
    if (
        fault == "wait for reap"
        or (fault == "skip force without boot cap" and not state.boot_cap)
        or (fault == "skip force on failed sample" and state.clock_failed)
    ):
        force = ()
    commands = force + kill if fault == "detach before kill" else kill + force
    return replace(
        state, cutoff=True, commands=commands,
        detach="forced" if force else "refused", sibling=fault != "stop both",
    )


def mount_steps(state, fault):
    if state.report:
        return
    if state.cutoff and not state.exited:
        yield "kill takes effect", replace(state, exited="killed")
    if state.detach == "forced" and not state.force_ended:
        yield "force command exits", replace(state, force_ended=True)
    if state.clock_failed and state.cutoff:
        if fault == "wait on after failure":
            yield "wait after clock failure", state
        observed = replace(state, reaped=bool(state.exited))
        yield "check once after clock failure", replace(observed, report=report(observed, fault))
        return
    if not state.exited:
        if state.write == "idle" and not state.stop:
            yield "claim and enter", replace(state, write="held")
        if state.write == "held" and fault == "service while held":
            yield "serve", replace(state, served_while_held=True)
        if not state.stop and not state.cutoff:
            yield "internal stop", replace(state, stop=True)
        if not state.helper and not state.cutoff:
            yield "helper requests exit", replace(state, helper=True)
        if state.write != "held":
            if state.helper:
                yield "helper ends child", replace(state, exited="helper")
            yield "process cutoff ends child", replace(state, exited="aborted")
        if state.recorded or (state.stop and state.write == "idle"):
            end = "failed" if state.stop else "clean"
            yield "child exits", replace(state, exited=end)

    if state.write == "held":
        action = "write returns after kill" if state.exited == "killed" else "write returns"
        yield action, replace(state, write="returned")
    if state.write == "returned" and not state.recorded:
        if not state.exited or (fault == "late service" and state.exited == "killed"):
            yield "record", replace(state, recorded=True)
    if state.exited and not state.reaped:
        result = replace(state, reaped=True)
        if not state.cutoff:
            result = replace(result, detach="ordinary", commands=("ordinary",))
            if fault == "skip ordinary detach" and state.exited == "clean":
                result = replace(result, commands=(), report=(0, "", True, False, ()))
            if fault == "skip late ordinary detach" and state.cutoff_due:
                result = replace(result, commands=(), report=report(result, fault))
        yield "observe child exit", result

    if not (state.cutoff_due or state.reaped):
        if state.original:
            yield "replace target", replace(state, original=False)
        mark = "mark with helper and writer held" if state.helper and state.write == "held" else "mark"
        due = replace(state, cutoff_due=True)
        yield mark, due if state.exited else force_detach(due, fault)
        without_cap = replace(due, boot_cap=False)
        yield "lab end already passed", (
            without_cap if state.exited else force_detach(without_cap, fault)
        )
        failed = replace(without_cap, clock_failed=True)
        yield "failed clock sample", (
            without_cap if state.exited else force_detach(failed, fault)
        )
        doubtful = without_cap
        if not state.exited and fault != "ignore boot doubt":
            doubtful = force_detach(doubtful, fault)
            if fault == "end awake wait on boot doubt":
                doubtful = replace(doubtful, report=report(doubtful, fault))
        yield "doubtful clock sample", doubtful
    if state.cutoff and state.detach == "forced":
        fault_during_wait = replace(state, boot_cap=False, clock_failed=True)
        yield "sample fails during forced wait", fault_during_wait
        yield "forced wait fails", fault_during_wait
        if state.boot_cap:
            yield "boot doubt during forced wait", replace(state, boot_cap=False)
    if state.detach == "ordinary":
        lazy = replace(state, detach="lazy", commands=(*state.commands, "lazy"))
        yield "ordinary attempt fails in time", lazy
        yield "ordinary attempt times out", replace(lazy, unreaped_commands=("umount",))
    if state.detach in {"ordinary", "lazy", "forced"}:
        result = replace(state, confirmed=True, detach="done", force_ended=state.cutoff)
        outcome = report(result, fault)
        if state.cutoff and not state.boot_cap:
            action = "force confirms without boot cap"
        elif state.detach == "lazy" and state.unreaped_commands:
            action = "timeout and lazy detach"
        elif state.detach == "lazy" and outcome[0] == 0:
            action = "timely failure and lazy detach"
        elif outcome[0] == 0:
            action = "clean exit and detach"
        elif state.cutoff_due and state.detach in {"ordinary", "lazy"}:
            action = "late exit and ordinary detach"
        else:
            action = "detach confirms"
        yield action, replace(result, report=outcome)
    if state.cutoff or (state.cutoff_due and not state.exited) or state.detach == "lazy":
        result = replace(state, expired=True)
        if state.detach == "lazy":
            result = replace(result, unreaped_commands=(*state.unreaped_commands, "umount -l"))
        if fault != "unbounded confirmation":
            result = replace(result, report=report(result, fault))
        deadline = "awake deadline without boot cap" if not state.boot_cap else "reporting deadline"
        yield deadline, result
        if state.cutoff and (state.boot_cap or fault == "use invalid boot cap"):
            yield "lab end caps forced wait", result


def mount_rule(before, action, after):
    assert not after.served_while_held, "serving thread ran in a held write"
    assert not (before.exited and not before.recorded and after.recorded), (
        "child recorded after termination took effect"
    )
    assert after.sibling, "sibling changed"
    if "force" in after.commands:
        assert after.original, "replacement detached"
        assert after.commands == ("kill", "force"), "forced before kill request"
    if action == "lab end caps forced wait":
        assert before.boot_cap, "lab end used without a valid boot cap"
    assert action != "wait after clock failure", "parent waited after clock failure"
    if action == "doubtful clock sample":
        assert not after.report, "boot doubt ended the awake wait"
    if after.expired:
        assert after.report, "no result at reporting deadline"
    if after.report:
        if after.cutoff or (after.cutoff_due and not after.reaped):
            assert "kill" in after.commands, "parent ignored a due cutoff"
            assert not after.original or "force" in after.commands, (
                "parent reported without attempting force"
            )
        elif after.reaped:
            assert "ordinary" in after.commands, "ordinary detach skipped"
        status, reason, missing_detach, missing_reap, named_commands = after.report
        assert not after.unreaped_commands or status == 1, "timeout failure lost"
        if after.clock_failed:
            assert action == "check once after clock failure", "missing final nonblocking check"
            assert after.reaped == bool(before.exited), "wrong child exit observation"
        expected = after.unreaped_commands
        if "force" in after.commands and not after.force_ended:
            expected += ("umount --force --lazy",)
        assert named_commands == expected, "unreaped command not named"
        clean = after.reaped and after.exited == "clean"
        proved = after.confirmed and not after.cutoff_due and clean and not after.unreaped_commands
        assert (status == 0) == proved, "wrong run status"
        assert missing_detach == (not after.confirmed), "wrong detach evidence"
        assert missing_reap == (not after.reaped), "wrong reap evidence"
        if after.cutoff or after.exited == "aborted":
            assert (status, reason) == (1, "cut off"), "wrong cutoff report"
        elif not proved:
            assert (status, reason) == (1, "failed"), "ordinary failure mislabeled"


@dataclass(frozen=True)
class Binding:
    kind: str
    write: str = "idle"
    closing: bool = False
    live_state: bool = True
    aborted: bool = False
    crossed_abort: bool = False
    uncertain: bool = False
    purge_owed: bool = True
    purge: bool = False
    # An earlier acknowledged purge is insufficient if a separate affected
    # write was still in the device at abort.
    earlier_ack: bool = False
    proof: bool = False
    shutdown_decision: bool = False
    locked: bool = False
    pending: frozenset = frozenset()
    worked: frozenset = frozenset()


OPERATIONS = ("teardown", "logout", "revocation")


def binding_steps(state, fault):
    if state.kind == "reply" and state.write == "idle" and not state.closing:
        yield "claim", replace(state, write="claimed")
    ready = "claimed" if state.kind == "reply" else "idle"
    if state.write == ready and not state.purge and (
        not state.closing or fault == "enter after close"
    ):
        yield "enter", replace(state, write="held")
    open_entry = state.kind == "reply" and state.write == "idle"
    if not state.closing:
        yield "close admission", replace(
            state, closing=True, shutdown_decision=open_entry and fault != "omit shutdown claim",
        )
    if not state.aborted:
        held = state.write == "held"
        yield "abort", replace(
            state,
            closing=True,
            aborted=True,
            crossed_abort=held,
            uncertain=held,
            shutdown_decision=state.shutdown_decision or (
                open_entry and fault != "omit shutdown claim"
            ),
            live_state=state.live_state and fault != "free at abort",
            purge=state.purge or fault == "abort acknowledges",
        )
    if state.write == "held":
        for outcome in ("late error", "late whole return"):
            yield outcome, replace(
                state, write="returned",
                uncertain=state.uncertain and fault != "forget abort overlap",
            )
    if state.closing and state.write == "claimed":
        yield "settle refused claim", replace(state, write="refused")
    in_flight = state.write in {"claimed", "held"}
    if state.live_state and state.closing and not in_flight:
        yield "release", replace(state, live_state=False)
    early_purge = (
        (fault == "purge before drain" and state.write == "held")
        or (fault == "purge before claim settles" and state.write == "claimed")
    )
    # This records an accepted purge. It does not enter the device for a notification.
    if state.purge_owed and not (state.aborted or state.purge) and (not in_flight or early_purge):
        action = "apply purge during closing" if state.closing else "apply purge"
        yield action, replace(state, purge=True)
    # Positive evidence on any other obligations cannot discharge this write.
    if not state.proof:
        yield "other revocation proofs arrive", replace(state, proof=True)
    if not state.locked:
        yield "lock", replace(state, locked=True)
    else:
        yield "unlock", replace(state, locked=False)
    if not state.locked or fault == "wake locked":
        yield "wake", state
    if not state.locked or fault == "complete locked":
        yield "complete operation", state
    for name in OPERATIONS:
        if name not in state.pending | state.worked:
            yield f"start {name}", replace(state, pending=state.pending | {name})
        if name not in state.pending:
            continue
        result = state
        if fault != "serialize operations" or not state.pending - {name}:
            result = replace(
                state, pending=state.pending - {name}, worked=state.worked | {name}
            )
        yield f"check progress of {name}", result
    for name in ("logout", "revocation"):
        if state.proof and state.aborted:
            can_succeed = state.purge or state.earlier_ack or (
                not state.purge_owed and fault != "require unowed purge"
            ) or (fault == "success without purge" and not state.crossed_abort)
            result = "success" if can_succeed and not state.uncertain else "incomplete"
            if name in state.worked:
                case = "" if state.purge_owed else " with no purge owed"
                yield f"{name}{case} reports {result}", state


def binding_rule(before, action, after):
    if action.startswith("check progress of "):
        name = action.removeprefix("check progress of ")
        assert name in after.worked, "one operation waits for another"
    if not before.closing and after.closing and before.kind == "reply":
        if before.write == "idle":
            assert after.shutdown_decision, "open entry lost its shutdown decision"
    assert not (action == "enter" and before.closing), "entry after closing"
    assert after.live_state or after.write != "held", "writer lost its live state"
    assert not (action == "abort" and after.purge != before.purge), "abort acked purge"
    if action.startswith("apply purge"):
        assert before.write != "claimed", "purge before claim settles"
        assert before.write != "held", "purge before drain"
    if action.endswith("reports success"):
        assert not before.crossed_abort, "success despite a write under way at abort"
        assert not before.purge_owed or before.purge or before.earlier_ack, (
            "success without an owed purge acknowledged before abort"
        )
    if action.endswith("reports incomplete") and not before.purge_owed:
        assert before.crossed_abort, "failure requires a purge that is not owed"
    assert not (before.locked and action in {"wake", "complete operation"}), (
        "wake or completion under fence lock"
    )


def explore(initial_states, steps, rule, fault=""):
    queue = deque((state, ()) for state in initial_states)
    seen = set(initial_states)
    actions = set()
    while queue:
        state, trace = queue.popleft()
        edges = tuple(steps(state, fault))
        for action, successor in edges:
            actions.add(action)
            try:
                rule(state, action, successor)
            except AssertionError as error:
                return len(seen), actions, (str(error), (*trace, action))
            if successor not in seen:
                seen.add(successor)
                queue.append((successor, (*trace, action)))
    return len(seen), actions, None


def check(label, initial, steps, rule, required, plants):
    count, actions, failure = explore(initial, steps, rule)
    assert failure is None, failure
    assert set(required) <= actions, set(required) - actions
    print(f"{label}: {count} reachable states; baseline passed")
    for plant, expected in plants.items():
        _, _, failure = explore(initial, steps, rule, plant)
        assert failure is not None and failure[0] == expected, (plant, failure)
        issue, trace = failure
        print(f"  {plant}: {issue} ({' / '.join(trace)})")


if __name__ == "__main__":
    check(
        "F98 mount and parent", (Mount(),), mount_steps, mount_rule,
        ("mark", "kill takes effect", "detach confirms", "reporting deadline",
         "helper requests exit", "helper ends child", "process cutoff ends child",
         "observe child exit", "write returns",
         "ordinary attempt fails in time", "ordinary attempt times out",
         "timely failure and lazy detach", "timeout and lazy detach",
         "replace target", "clean exit and detach", "mark with helper and writer held",
         "write returns after kill", "late exit and ordinary detach",
         "failed clock sample", "doubtful clock sample", "lab end already passed",
         "force confirms without boot cap", "awake deadline without boot cap",
         "lab end caps forced wait", "boot doubt during forced wait",
         "sample fails during forced wait", "forced wait fails",
         "force command exits", "check once after clock failure"),
        {
            "service while held": "serving thread ran in a held write",
            "late service": "child recorded after termination took effect",
            "wait for reap": "parent reported without attempting force",
            "detach before kill": "forced before kill request",
            "unbounded confirmation": "no result at reporting deadline",
            "detach means success": "wrong run status",
            "skip ordinary detach": "ordinary detach skipped",
            "skip late ordinary detach": "ordinary detach skipped",
            "label late exit cutoff": "ordinary failure mislabeled",
            "ignore boot doubt": "parent ignored a due cutoff",
            "skip force on failed sample": "parent reported without attempting force",
            "wait on after failure": "parent waited after clock failure",
            "end awake wait on boot doubt": "boot doubt ended the awake wait",
            "forget timeout failure": "timeout failure lost",
            "omit unreaped command": "unreaped command not named",
            "omit unreaped force at bound": "unreaped command not named",
            "skip force without boot cap": "parent reported without attempting force",
            "use invalid boot cap": "lab end used without a valid boot cap",
            "unchecked path": "replacement detached",
            "stop both": "sibling changed",
        },
    )
    check(
        "FUSE closing", tuple(Binding(kind, purge_owed=owed, earlier_ack=ack)
                              for kind in ("reply", "untracked", "notice")
                              for owed, ack in ((False, False), (True, False), (True, True))),
        binding_steps, binding_rule,
        ("claim", "enter", "abort", "late error", "late whole return", "apply purge",
         "logout reports incomplete", "revocation reports incomplete",
         "logout reports success", "revocation reports success", "release", "settle refused claim",
         "apply purge during closing",
         "logout with no purge owed reports success", "revocation with no purge owed reports success",
         "logout with no purge owed reports incomplete", "revocation with no purge owed reports incomplete"),
        {
            "enter after close": "entry after closing",
            "omit shutdown claim": "open entry lost its shutdown decision",
            "free at abort": "writer lost its live state",
            "abort acknowledges": "abort acked purge",
            "purge before drain": "purge before drain",
            "purge before claim settles": "purge before claim settles",
            "forget abort overlap": "success despite a write under way at abort",
            "success without purge": "success without an owed purge acknowledged before abort",
            "require unowed purge": "failure requires a purge that is not owed",
            "serialize operations": "one operation waits for another",
            "wake locked": "wake or completion under fence lock",
            "complete locked": "wake or completion under fence lock",
        },
    )
