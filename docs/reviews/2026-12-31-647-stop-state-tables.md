<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Personal mount stop interface: state tables (#647)

Issue #647 criterion 2 asks for the state tables of the personal read-only
Linux mount's stop interface. The specification text landed with #666; building
the tables found one ordering gap on a personal wait return, which is closed
here.

## Introduction

These tables record the state-machine rules for ending a personal read-only
Linux mount across its two processes: the unprivileged **worker** that serves
the mount and the waiting root **parent** (launcher) that mounts, monitors,
signals and detaches it.

They are checked against `main` at `da7a3eb2a8ed87cb841c95d73fb3b74de981d521`
with this change, across:

- **FM**: `docs/specs/first-read-only-mount.md` (§5.2 "One request, from the
  device to the device", §5.3 "Waiting", §5.4 "The two processes, and how they
  end", §5.4a "The personal mount's stop interface", §5.5 "What the driver must
  offer", §5.10 "Connections and a server's own calls", §10.5 "Acceptance
  cases" and §13 "Open questions", Q9–Q10)
- **SS**: `docs/specs/seams-and-scheduling.md` (§5.3 "Waiting: the one blocking
  primitive", §5.4 "The `Rpc` interface", §5.7 "Production mapping" and §5.7a
  "The Linux mount owner's wait")
- **ADR 0020**: `docs/adr/0020-personal-read-only-mount.md` ("Decision",
  decisions 1, 2 and 4 including "Signal mask", and "Consequences")

Each row crosses one state with one event and gives the outcome and the
deciding section and point. Pairs that cannot occur are marked **Not possible**
with the reason. For the parent, `Clock fault` covers both a failed sample and
new monotonic doubt (FM §5.4a, point 6). One ordering gap found while checking
the specification is closed in this change; see
[What the tables found](#what-the-tables-found).

Control octets (FM §5.4a, point 4): `0x01` ready (worker to parent),
`0x02` serve (parent to worker), `0x03` check (parent to worker),
`0x04` answer (worker to parent), `0x05` stop (parent to worker).

---

## Worker state table

| Worker state | Event | Outcome | Rule |
|---|---|---|---|
| Launch checks and settings (before ready) | `serve` (`0x02`) | Not read before ready; any early byte stays buffered until the serve wait | FM §5.4a, points 2 and 4 |
| Launch checks and settings (before ready) | Progress check (`0x03`) | Not read before ready; if buffered early, fails launch as a wrong octet at the serve read | FM §5.4a, points 2 and 4 |
| Launch checks and settings (before ready) | Requested stop (`0x05`) | Not read before ready; if buffered early, fails launch as a wrong octet at the serve read | FM §5.4a, points 2 and 4 |
| Launch checks and settings (before ready) | Late answer | Not possible: the worker sends `0x04` and has accepted no check; an incoming `0x04` is a wrong octet unread until serve wait | FM §5.4a, points 2 and 4 |
| Launch checks and settings (before ready) | Control closed | Not read before ready; closed-peer write of `0x01` ready fails control without SIGPIPE death and fails launch | FM §5.4a, point 4; FM §10.5 (personal stop) |
| Launch checks and settings (before ready) | Control full | Full or short write of `0x01` ready fails control and fails launch | FM §5.4a, point 4; FM §10.5 (personal stop) |
| Launch checks and settings (before ready) | Control interrupted | No control read runs; interrupted write of `0x01` ready fails control at once (no retry) and fails launch | FM §5.4a, point 4; FM §10.5 (personal stop) |
| Launch checks and settings (before ready) | Control wrong octet | Not read before ready; any buffered byte other than `0x02` fails launch at the serve read | FM §5.4a, points 2 and 4 |
| Launch checks and settings (before ready) | Expired limit | Not possible in the worker: no worker timer runs before ready; parent's 41 awake s ready wait cuts from outside | FM §5.4a, points 4–6 |
| Launch checks and settings (before ready) | Clock fault | Failed startup sample refuses launch before ready; a valid boot regression on a later pre-ready sample moves boot doubt only and does not fail launch or the awake serve wait | FM §5.4, point 2; SS §5.3, point 2; SS §5.7a, point 4 |
| Launch checks and settings (before ready) | Sleep (host suspend) | No worker boot deadline is armed; continue launch checks on resume (episode alone keeps running) | FM §5.4, point 2; FM §10.5 (personal stop) |
| Launch checks and settings (before ready) | Other process ending (parent death) | Closed peer fails the `0x01` ready write (or yields EOF at serve read) and fails launch; if worker is held, fixture tears down | FM §5.4a, points 4 and 6; FM §10.5 (personal stop) |
| Launch checks and settings (before ready) | Two events seen in one step | No control step runs yet; any privilege, settings, unmanaged-admission, clock or `ready`-write failure refuses launch | FM §5.4, point 2; FM §5.4a, points 2 and 4; ADR 0020, decisions 1, 2 and 4 |
| Ready sent, waiting for serve | `serve` (`0x02`) | Check 41 awake s deadline on return; if valid and in time, clear timeout, restore nonblocking mode (setup error fails launch), run control step and enter startup calls | FM §5.4a, points 4 and 7 |
| Ready sent, waiting for serve | Progress check (`0x03`) | As first octet: wrong octet, fail launch; queued behind `0x02` serve: left unread for the control step before startup calls | FM §5.4a, points 4 and 7; FM §10.5 (personal stop) |
| Ready sent, waiting for serve | Requested stop (`0x05`) | As first octet: wrong octet, fail launch; queued behind `0x02` serve: left unread for the control step before startup calls, where it fails as forbidden before the first answer | FM §5.4a, points 4 and 7 |
| Ready sent, waiting for serve | Late answer | Not possible: the worker sends `0x04` and never accepts it; an incoming `0x04` fails launch as a wrong octet | FM §5.4a, point 4 |
| Ready sent, waiting for serve | Control closed | EOF or I/O error on blocking serve read fails launch | FM §5.4a, point 4 |
| Ready sent, waiting for serve | Control full | Not possible: the worker writes no control octet in this state | FM §5.4a, point 4 |
| Ready sent, waiting for serve | Control interrupted | Read `EINTR` retries once with only remaining awake time (no deadline renewal; setup error or expiry fails launch); 2nd `EINTR` fails launch; write `EINTR` not possible | FM §5.4a, point 4; FM §10.5 (personal stop) |
| Ready sent, waiting for serve | Control wrong octet | As first octet: any octet other than `0x02` fails launch; any extra byte queued behind `0x02` is left unread for the next control step | FM §5.4a, points 4 and 7 |
| Ready sent, waiting for serve | Expired limit | 41 awake s from ready expires (timeout or post-return check); fail launch without accepting a late `serve` | FM §5.4a, point 4 |
| Ready sent, waiting for serve | Clock fault | Failed sample fails launch; a valid regression of either monotonic clock moves boot doubt only and does not fail the awake serve wait (parent's deadlines bound from outside) | FM §5.4a, points 4–6; SS §5.3, point 2; SS §5.7, point 1 |
| Ready sent, waiting for serve | Sleep (host suspend) | 41 s serve wait uses awake time (pauses during suspend); continue with remaining awake time on resume (episode alone keeps running) | FM §5.4a, point 4; SS §5.3, point 2; FM §10.5 (personal stop) |
| Ready sent, waiting for serve | Other process ending (parent death) | EOF on blocking serve read fails launch if runnable; if held, EOF gives no bound and fixture tears down | FM §5.4a, points 4 and 6 |
| Ready sent, waiting for serve | Two events seen in one step | Failed sample, expiry or timeout/mode-switch error fails launch even if `0x02` arrived; any second byte queued behind `0x02` is judged at the next control step | FM §5.4a, points 4 and 7 |
| Startup calls | `serve` (`0x02`) | Forbidden out-of-phase octet; wait failure (ordinary stop), end startup without serving | FM §5.4a, point 4; FM §5.4, points 4–5 |
| Startup calls | Progress check (`0x03`) | Accept first check and hold its `0x04` answer until the negotiated INIT reply is accepted; a duplicate `0x03` is forbidden (wait failure) | FM §5.4a, points 4 and 7 |
| Startup calls | Requested stop (`0x05`) | Forbidden before the first answer is sent; wait failure (ordinary stop), suppress any held check, end startup | FM §5.4a, point 4; FM §5.4, points 4–5 |
| Startup calls | Late answer | Not possible: the worker sends `0x04` and has sent no answer yet; an incoming `0x04` is a wrong octet (wait failure) | FM §5.4a, point 4 |
| Startup calls | Control closed | EOF, hangup, `POLLERR`, `POLLNVAL` or I/O error takes wait failure (ordinary stop), suppress held check, end startup | FM §5.4a, point 4; FM §5.4, points 4–5 |
| Startup calls | Control full | Not possible: the worker writes no control octet during startup calls (first answer waits until INIT settles) | FM §5.4a, points 4 and 7 |
| Startup calls | Control interrupted | Control read `EINTR` retries once without pause or renewing startup deadline; 2nd `EINTR` takes wait failure; write `EINTR` not possible; interrupted call wait keeps due times | FM §5.4a, point 4; SS §5.7a, point 2 |
| Startup calls | Control wrong octet | Stop at first forbidden octet (or 4-octet cap); wait failure (ordinary stop), end startup | FM §5.4a, point 4; FM §5.4, points 4–5 |
| Startup calls | Expired limit | 20 boot s startup-calls deadline expires; skip control for that turn, fail startup and end (parent's 41 awake s startup deadline cuts from outside) | FM §5.4, point 2; FM §5.4a, points 5–7 |
| Startup calls | Clock fault | Failed sample or `ClockFailed` from wait (including doubt rise during `Clock::wait`) takes terminal stop (skip control, latch veto, `ClockFault` to Rx roles, end); valid boot doubt on a valid sample outside `Clock::wait` expires the 20 boot s startup deadline and ends startup | FM §5.10, point 3; FM §5.4, point 2; FM §5.4a, point 7; FM §10.5 (F96b and personal stop) |
| Startup calls | Sleep (host suspend) | 20 s startup-calls deadline runs on boot clock; re-evaluate on resume (if crossed, startup expires and ends; otherwise episode alone keeps startup running) | FM §5.4, point 2; FM §5.4a, point 5; SS §5.7a, point 4; FM §10.5 (personal stop) |
| Startup calls | Other process ending (parent death) | EOF at next control step takes wait failure and ends startup; if held, fixture tears down | FM §5.4a, points 4 and 6; FM §5.4, points 4–5 |
| Startup calls | Two events seen in one step | Terminal stop > expired startup deadline > device or (where the wait includes it) UDP wait failure on a personal wait return (skips control) > control failure > held `0x03` check; any failure suppresses the held check | FM §5.4a, points 4 and 7; FM §5.4, point 5; FM §5.10, point 3; SS §5.7a, points 2 and 6 |
| INIT exchange | `serve` (`0x02`) | Forbidden out-of-phase octet; wait failure (ordinary stop) | FM §5.4a, point 4; FM §5.4, points 4–5 |
| INIT exchange | Progress check (`0x03`) | Hold first check while waiting for INIT and across any major-only INIT reply; send `0x04` when kernel accepts the whole negotiated INIT reply; duplicate `0x03` is wait failure | FM §5.4a, points 4 and 7; FM §5.4, point 4 |
| INIT exchange | Requested stop (`0x05`) | Forbidden before the first answer is sent; wait failure (ordinary stop), suppress any held check | FM §5.4a, point 4; FM §5.4, points 4–5 |
| INIT exchange | Late answer | Not possible as incoming event (incoming `0x04` is a wrong octet, wait failure); if the first `0x04` is sent after parent startup expiry, parent rejects and cuts | FM §5.4a, points 4 and 6 |
| INIT exchange | Control closed | EOF, hangup, `POLLERR`, `POLLNVAL`, read error, or closed-peer write of the first `0x04` takes wait failure (ordinary stop) | FM §5.4a, point 4; FM §5.4, points 4–5 |
| INIT exchange | Control full | Not possible before negotiated INIT is accepted (no write); full or short write of the first `0x04` right after negotiated INIT acceptance takes wait failure | FM §5.4a, points 4 and 7; FM §5.4, points 4–5 |
| INIT exchange | Control interrupted | Read `EINTR` retries once without pause (2nd fails control); write `EINTR` on first `0x04` fails control at once; idle wait `EINTR` follows short-pause rules | FM §5.4a, point 4; SS §5.7a, points 2, 3 and 6 |
| INIT exchange | Control wrong octet | Stop at first forbidden octet (or 4-octet cap); wait failure (ordinary stop) | FM §5.4a, point 4; FM §5.4, points 4–5 |
| INIT exchange | Expired limit | Not possible in the worker: no worker deadline runs while waiting for INIT (helper is lab/model only); parent's 41 awake s startup deadline cuts from outside | SS §5.7a, point 2; FM §5.4, point 5; FM §5.4a, points 5–6 |
| INIT exchange | Clock fault | Failed sample or `ClockFailed` from short pause takes terminal stop (skip control, write no INIT reply, exit); valid doubt on a valid sample turns again before waiting | FM §5.10, point 3; FM §5.4, point 5; FM §5.4a, point 7; SS §5.7a, point 2; FM §10.5 (personal stop) |
| INIT exchange | Sleep (host suspend) | No worker request deadline; re-evaluate due boot times and episodes on resume, keep waiting for INIT | SS §5.7a, points 2 and 4; FM §10.5 (personal stop) |
| INIT exchange | Other process ending (parent death) | EOF on control takes wait failure (ordinary stop); if held in INIT reply write, fixture tears down | FM §5.4a, points 4 and 6; FM §5.4, points 4–5 |
| INIT exchange | Two events seen in one step | Terminal stop > device or (where the wait includes it) UDP wait failure on a personal wait return (after SS §5.7a, point 2 clock checks; puts loop into stopping so control is skipped, no `0x04` answer is written, and a waiting stop does not replace it) > control failure > normal INIT handling (refused INIT or device end also triggers ordinary stop, skipping control) | FM §5.4a, points 4 and 7; FM §5.4, points 4–5; FM §5.10, point 3; SS §5.7a, points 2 and 6 |
| Serving (idle) | `serve` (`0x02`) | Forbidden out-of-phase octet; wait failure (ordinary stop) | FM §5.4a, point 4; FM §5.4, points 4–5 |
| Serving (idle) | Progress check (`0x03`) | Drain control cleanly and send `0x04` answer in the current step; duplicate `0x03` is forbidden (wait failure) | FM §5.4a, points 4 and 7 |
| Serving (idle) | Requested stop (`0x05`) | After first answer sent: ordinary stop (suppress any pending answer, close owner, exit nonzero); if received before first answer was ever sent: forbidden (wait failure) | FM §5.4a, point 4; FM §5.4, point 5; FM §10.5 (personal stop) |
| Serving (idle) | Late answer | Not possible as incoming event (incoming `0x04` is a wrong octet, wait failure); a deferred `0x04` held from a prior no-send drain (including after an expired turn skipped control) is sent now if clean (parent rejects if expired) | FM §5.4a, points 4, 6 and 7 |
| Serving (idle) | Control closed | EOF, hangup, `POLLERR`, `POLLNVAL`, read error, or closed-peer write of `0x04` takes wait failure (ordinary stop) | FM §5.4a, point 4; FM §5.4, points 4–5 |
| Serving (idle) | Control full | Full or short write of `0x04` fails control; wait failure (ordinary stop) | FM §5.4a, point 4; FM §5.4, points 4–5 |
| Serving (idle) | Control interrupted | Read `EINTR` retries once without pause (2nd fails control); write `EINTR` on `0x04` fails control at once; idle wait `EINTR` keeps due times and takes short pause on no progress | FM §5.4a, point 4; SS §5.7a, points 2, 3 and 6 |
| Serving (idle) | Control wrong octet | Stop at first forbidden octet (or 4-octet cap); wait failure (ordinary stop) | FM §5.4a, point 4; FM §5.4, points 4–5 |
| Serving (idle) | Expired limit | Not possible in the worker: idle holds no request `Deadline`; parent's 41 awake s startup deadline (before first answer) or 10 awake s check limit cuts from outside | SS §5.7a, point 2; FM §5.4a, points 5–6 |
| Serving (idle) | Clock fault | Failed sample or `ClockFailed` from short pause (including doubt rise during `Clock::wait`) takes terminal stop; valid doubt on a valid sample outside `Clock::wait` turns again without stopping | FM §5.10, point 3; SS §5.7a, points 2–4; FM §10.5 (F96b and personal stop) |
| Serving (idle) | Sleep (host suspend) | No request deadline; on resume re-evaluate due boot times (policy check, any UDP schedule) and episodes; episode alone keeps service | SS §5.7a, point 4; ADR 0020, decision 2; FM §10.5 (personal stop) |
| Serving (idle) | Other process ending (parent death) | EOF on control takes wait failure (ordinary stop); if worker is held, fixture tears down | FM §5.4a, points 4 and 6; FM §5.4, points 4–5 |
| Serving (idle) | Two events seen in one step | Terminal stop > device or (where the wait includes it) UDP wait failure on a personal wait return (after SS §5.7a, point 2 clock checks; puts loop into stopping so control is skipped, no `0x04` answer is written, and a waiting `0x05` stop does not replace it) > control failure > `0x05` stop > `0x03` check answer (failure or stop suppresses pending answer; control turn runs before reading a ready FUSE request) | FM §5.4a, points 4 and 7; FM §5.10, point 3; SS §5.7a, points 2 and 6 |
| Serving (request in hand, before claim) | `serve` (`0x02`) | Forbidden out-of-phase octet; wait failure (ordinary stop) | FM §5.4a, point 4; FM §5.4, points 4–5 |
| Serving (request in hand, before claim) | Progress check (`0x03`) | Drain control cleanly and send `0x04` answer before packet hand-off, claim sample or local dispatch; duplicate `0x03` is wait failure | FM §5.4a, points 4 and 7; FM §5.5, point 5 |
| Serving (request in hand, before claim) | Requested stop (`0x05`) | After first answer sent: ordinary stop (suppress pending answer, close owner; finish received forget/release or write owed stop reply once, `TimedOut` over `Interrupted`, exit nonzero); before first answer: wait failure | FM §5.4a, point 4; FM §5.4, point 5; FM §10.5 (personal stop) |
| Serving (request in hand, before claim) | Late answer | Not possible as incoming event (incoming `0x04` is a wrong octet, wait failure); a `0x04` held from the no-send drain is sent at the pre-claim step if clean | FM §5.4a, points 4 and 7 |
| Serving (request in hand, before claim) | Control closed | Wait failure (ordinary stop): suppress pending answer, close owner, write owed stop reply (`TimedOut` if expired, else `Interrupted`, or finish forget/release) if device usable, exit nonzero | FM §5.4a, point 4; FM §5.4, points 4–5 |
| Serving (request in hand, before claim) | Control full | Full or short write of `0x04` takes wait failure (ordinary stop) | FM §5.4a, point 4; FM §5.4, points 4–5 |
| Serving (request in hand, before claim) | Control interrupted | Read `EINTR` retries once without pause or renewing request deadline (2nd fails control); write `EINTR` on `0x04` fails control at once | FM §5.4a, point 4 |
| Serving (request in hand, before claim) | Control wrong octet | Stop at first forbidden octet (or 4-octet cap); wait failure (ordinary stop) | FM §5.4a, point 4; FM §5.4, points 4–5 |
| Serving (request in hand, before claim) | Expired limit | 20 boot s request deadline expires; skip control for this turn and preserve `TimedOut` (clock-free FORGET/RELEASE have no deadline) | FM §5.2, points 2 and 7.2; FM §5.4a, point 7; FM §10.5 (personal stop) |
| Serving (request in hand, before claim) | Clock fault | Failed sample or `ClockFailed` from wait takes terminal stop (skip control, discard held reply, write nothing, exit); valid boot doubt on a valid sample expires the request's boot deadline (`TimedOut`) and service continues | FM §5.10, point 3; FM §5.2, point 7.2; FM §5.4, point 5; FM §5.4a, point 7; FM §10.5 (personal stop) |
| Serving (request in hand, before claim) | Sleep (host suspend) | 20 s request deadline runs on boot clock; if crossed during sleep, `TimedOut` is due on resume; otherwise episode alone keeps service | FM §5.2, point 2; ADR 0020, Consequences; SS §5.7a, point 4; FM §10.5 (personal stop) |
| Serving (request in hand, before claim) | Other process ending (parent death) | EOF on control takes wait failure (ordinary stop); if held, fixture tears down | FM §5.4a, points 4 and 6; FM §5.4, points 4–5 |
| Serving (request in hand, before claim) | Two events seen in one step | Terminal stop > expired request deadline (`TimedOut`, skipping control that turn) > control failure > `0x05` stop > `0x03` check answer; at equal ordinary-stop rank keep the first cause | FM §5.4a, points 4 and 7; FM §5.4, point 5; FM §5.5, point 5; FM §5.10, point 3; FM §10.5 (personal stop) |
| A slow server call | `serve` (`0x02`) | Forbidden out-of-phase octet; wait failure (ordinary stop), fence call | FM §5.4a, point 4; FM §5.4, points 4–5 |
| A slow server call | Progress check (`0x03`) | Answer `0x04` on the current clean live-call turn without waiting for the server reply (keeps a valid call progressing past 10 s within its 20 s deadline); duplicate `0x03` is wait failure | FM §5.4a, points 4 and 7; SS §5.7a, point 2; FM §10.5 (personal stop) |
| A slow server call | Requested stop (`0x05`) | After first answer sent: ordinary stop (suppress pending answer, fence and purge live call, close owner, write `TimedOut` if expired else `Interrupted`, exit nonzero); before first answer: wait failure | FM §5.4a, point 4; FM §5.4, point 5 |
| A slow server call | Late answer | Not possible as incoming event (incoming `0x04` is a wrong octet, wait failure); an outgoing `0x04` reaching the parent after expiry is rejected by the parent | FM §5.4a, points 4 and 6 |
| A slow server call | Control closed | Wait failure (ordinary stop): fence and purge live call, close owner, write `TimedOut` if expired else `Interrupted` | FM §5.4a, point 4; FM §5.4, points 4–5 |
| A slow server call | Control full | Full or short write of `0x04` takes wait failure (ordinary stop), fencing call | FM §5.4a, point 4; FM §5.4, points 4–5 |
| A slow server call | Control interrupted | Read `EINTR` retries once without pause or renewing call/request deadline (2nd fails control); write `EINTR` fails control at once; interrupted 1 ms live-call wait keeps due times | FM §5.4a, point 4; SS §5.7a, point 2 |
| A slow server call | Control wrong octet | Stop at first forbidden octet (or 4-octet cap); wait failure (ordinary stop), fencing call | FM §5.4a, point 4; FM §5.4, points 4–5 |
| A slow server call | Expired limit | 20 boot s request deadline expires; skip control for that turn, retire the connection if the call was handed off with neither a reply nor an abort (keep it otherwise) and preserve `TimedOut` | FM §5.2, point 7.2; FM §5.3, point 1; FM §5.4a, point 7; FM §5.10, point 2 |
| A slow server call | Clock fault | Failed sample or `ClockFailed` from wait (including doubt rise during `Clock::wait`) takes terminal stop (write nothing, exit); valid boot doubt on a valid sample outside `Clock::wait` expires the boot request deadline (`TimedOut`) and service continues | FM §5.10, point 3; FM §5.4, point 5; SS §5.7a, point 2; FM §10.5 (personal stop) |
| A slow server call | Sleep (host suspend) | 20 s request deadline counts suspend on boot clock (Rx retransmits stay on awake clock); on resume, `TimedOut` if crossed, else episode alone keeps call going | FM §5.3, point 1; ADR 0020, Consequences; SS §5.4, point 3; SS §5.7a, point 4; FM §10.5 (personal stop) |
| A slow server call | Other process ending (parent death) | EOF on control takes wait failure (ordinary stop), fencing call; if held, fixture tears down | FM §5.4a, points 4 and 6; FM §5.4, points 4–5 |
| A slow server call | Two events seen in one step | Terminal stop > expired request deadline (`TimedOut`, skipping control) > control failure > `0x05` stop > `0x03` check answer | FM §5.4a, points 4 and 7; FM §5.4, point 5; FM §5.10, point 3; FM §10.5 (personal stop) |
| The last drain | `serve` (`0x02`) | Forbidden octet; wait failure (ordinary stop), sending nothing in the drain | FM §5.4a, points 4 and 7; FM §5.2, point 7.1; FM §5.4, points 4–5 |
| The last drain | Progress check (`0x03`) | Drain control after each 64-receive batch's checks and hold the `0x04` answer for the next eligible step outside the no-send drain; duplicate `0x03` is wait failure | FM §5.4a, points 4 and 7; FM §5.2, point 7.1; FM §5.10, point 5; FM §10.5 (personal stop) |
| The last drain | Requested stop (`0x05`) | After first answer sent: record ordinary stop without sending a control answer (`TimedOut` still beats `Interrupted` at claim/stop); before first answer: wait failure | FM §5.4a, points 4 and 7; FM §5.2, point 7; FM §5.4, point 5 |
| The last drain | Late answer | Not possible as incoming event (incoming `0x04` is a wrong octet, wait failure without sending); any valid check read here defers its `0x04` until outside the drain | FM §5.4a, points 4 and 7; FM §5.2, point 7.1 |
| The last drain | Control closed | Wait failure (ordinary stop) without sending anything in the drain | FM §5.4a, points 4 and 7; FM §5.2, point 7.1; FM §5.4, points 4–5 |
| The last drain | Control full | Not possible: the no-send drain makes no control write | FM §5.2, point 7.1; FM §5.4a, point 7 |
| The last drain | Control interrupted | Read `EINTR` retries once without waiting, sending or renewing deadline (2nd fails control); write `EINTR` not possible (no write in drain) | FM §5.4a, points 4 and 7; FM §5.2, point 7.1 |
| The last drain | Control wrong octet | Stop at first forbidden octet (or 4-octet cap); wait failure without sending | FM §5.4a, points 4 and 7; FM §5.2, point 7.1; FM §5.4, points 4–5 |
| The last drain | Expired limit | Batch check finds 20 boot s request deadline expired; skip control for that turn, take fresh sample at claim and return `TimedOut` (1,024 receives without `WouldBlock` gives `Stale`) | FM §5.10, point 5; FM §5.2, point 7; FM §5.4a, point 7; FM §10.5 (personal stop) |
| The last drain | Clock fault | Failed sample takes terminal stop (skip control, discard held reply, write nothing, exit); valid boot doubt expires request deadline (`TimedOut` at claim) and service continues | FM §5.10, point 3; FM §5.2, point 7.2; FM §5.4, point 5; FM §5.4a, point 7; FM §10.5 (personal stop) |
| The last drain | Sleep (host suspend) | Request deadline counts suspend on boot clock; batch or claim sample returns `TimedOut` if crossed (skipping control), else episode alone keeps service | FM §5.2, point 7; SS §5.7a, point 4; FM §10.5 (personal stop) |
| The last drain | Other process ending (parent death) | EOF on control takes wait failure without sending; if held, fixture tears down | FM §5.4a, points 4, 6 and 7; FM §5.4, points 4–5 |
| The last drain | Two events seen in one step | Terminal stop > expired request deadline (`TimedOut`) > control failure > `0x05` stop > held `0x03` check (never sent inside the no-send drain) | FM §5.4a, points 4 and 7; FM §5.2, point 7; FM §5.10, point 3; FM §10.5 (personal stop) |
| A held device write | `serve` (`0x02`) | Not read while inside the write; on whole return settle/record first, then fail control at next step; on unaccepted return record nothing and end mount | FM §5.2, points 8–9; FM §5.4, point 5; FM §5.4a, point 4 |
| A held device write | Progress check (`0x03`) | Cannot be read or answered while held (parent cuts on check/startup expiry); on whole return settle/record first, then answer at next step; on unaccepted return end mount without answering | FM §5.2, points 8–9; FM §5.4, point 5; FM §5.4a, points 5–7 |
| A held device write | Requested stop (`0x05`) | Not read while held (`check` was last stop check; parent's 1 s grace cuts); on whole return settle/record first, then stop before next request; on unaccepted return end mount | FM §5.2, points 8–9; FM §5.4, point 5; FM §5.4a, points 5–7 |
| A held device write | Late answer | Not possible: worker neither reads nor writes control while inside the device write | FM §5.2, point 8 |
| A held device write | Control closed | Not observed while held; on whole return settle/record first, then EOF at next step takes wait failure; on unaccepted return end mount | FM §5.2, points 8–9; FM §5.4, point 5; FM §5.4a, point 4 |
| A held device write | Control full | Not possible: no control write runs inside the device write | FM §5.2, point 8 |
| A held device write | Control interrupted | Not possible for control (no control I/O runs inside the device write; any non-whole device write result ends the mount without retry) | FM §5.2, point 8 |
| A held device write | Control wrong octet | Not read while held; on whole return settle/record first, then fail control at next step; on unaccepted return end mount | FM §5.2, points 8–9; FM §5.4, point 5; FM §5.4a, point 4 |
| A held device write | Expired limit | Cannot check time while held; deadline cannot free it (parent cuts on check/startup expiry); if whole write returns late, settle/record the already-claimed reply | FM §5.2, points 7–9; FM §5.4, point 5; FM §5.4a, points 5–6 |
| A held device write | Clock fault | Cannot sample clock while held; on whole return settle/record first, then next sample takes terminal stop or valid-doubt handling | FM §5.2, points 8–9; FM §5.4, point 5; FM §5.10, point 3 |
| A held device write | Sleep (host suspend) | Cannot check time while held; claimed reply may be written late on resume with no fixed bound; settle/record on whole return, then apply resume checks | FM §5.2, points 7–9; FM §5.4, point 5; SS §5.7a, point 4 |
| A held device write | Other process ending (parent death) | Cannot observe EOF while held; EOF gives no bound and fixture ends mount and holders; if write returns whole and worker runs, settle first then EOF takes wait failure | FM §5.2, points 8–9; FM §5.4, point 5; FM §5.4a, points 4 and 6 |
| A held device write | Two events seen in one step | No control or clock step runs inside the write; on return settle the write first (unaccepted ends mount without retry), then apply next-step precedence | FM §5.2, points 8–9; FM §5.4, point 5; FM §5.4a, point 7 |
| Stopping | `serve` (`0x02`) | Control step skipped while stopping; finish stop | FM §5.4a, point 7 |
| Stopping | Progress check (`0x03`) | Control step skipped while stopping; neither read nor answered | FM §5.4a, point 7 |
| Stopping | Requested stop (`0x05`) | Control step skipped while stopping; second `stop` changes nothing | FM §5.4a, point 7; FM §5.5, point 5 |
| Stopping | Late answer | Not possible: control step is skipped while stopping; no answer is read or written | FM §5.4a, point 7 |
| Stopping | Control closed | Control step skipped while stopping; closing already owns the end | FM §5.4a, point 7 |
| Stopping | Control full | Not possible: control step is skipped; no control write runs | FM §5.4a, point 7 |
| Stopping | Control interrupted | Not possible: control step is skipped; no control read or write runs | FM §5.4a, point 7 |
| Stopping | Control wrong octet | Control step skipped while stopping; does not change stop cause | FM §5.4a, point 7 |
| Stopping | Expired limit | Control stays skipped; on ordinary stop with a still-owed reply for a request in hand, `TimedOut` beats `Stale` or `Interrupted`; on terminal stop write nothing | FM §5.4a, point 7; FM §5.4, point 5, step 3 |
| Stopping | Clock fault | Terminal fault found during `stop` upgrades cause to terminal and suppresses any still-owed ordinary reply; a doubt rise or regressed awake instant during Closing makes its 50 ms awake bound unmeasurable and latches the lasting veto; Closing and release still finish without a valid sample | FM §5.5, point 5; FM §5.4, point 5, step 3; FM §5.10, point 3; SS §5.4, point 5 |
| Stopping | Sleep (host suspend) | Closing and release need no valid sample (if Closing's 50 ms awake bound cannot be measured or is exceeded, latch veto and still reach Closed); crossed boot deadline on a still-owed ordinary reply gives `TimedOut` | FM §5.10, point 3; SS §5.4, point 5; FM §5.4, point 5, step 3 |
| Stopping | Other process ending (parent death) | Control step skipped; finish stop, drop device clone and exit (if held in final device write, fixture tears down) | FM §5.4a, points 6–7; FM §5.4, point 5, step 4 |
| Stopping | Two events seen in one step | Control stays skipped; terminal fault found during stop beats ordinary stop and suppresses any owed reply; at equal rank keep first cause; for an owed ordinary reply `TimedOut` beats `Stale` or `Interrupted` | FM §5.4a, point 7; FM §5.4, point 5; FM §5.5, point 5 |

---

## Parent state table

| Parent state | Event | Outcome | Rule |
|---|---|---|---|
| Before spawn | `ready` (`0x01`) | Not possible: no worker has been spawned yet | FM §5.4a, points 2 and 4 |
| Before spawn | Progress check answer (`0x04`) | Not possible: no worker or check exists yet | FM §5.4a, point 4 |
| Before spawn | Requested stop (`SIGINT`, `SIGTERM`, `SIGHUP`) | Cancel launch before spawn (never spawn with stop pending); close launch descriptors, no kill or detach | ADR 0020, decision 4 ("Signal mask"); FM §5.4a, point 6 |
| Before spawn | Late answer | Not possible: no worker or check exists yet | FM §5.4a, point 4 |
| Before spawn | Control closed | Not possible: no worker peer exists yet (a socketpair setup error before spawn refuses launch) | FM §5.4a, point 4; ADR 0020, decision 4 |
| Before spawn | Control full | Not possible: no control write runs before spawn | FM §5.4a, point 4 |
| Before spawn | Control interrupted | Not possible: no control read or write runs before spawn | FM §5.4a, point 4 |
| Before spawn | Control wrong octet | Not possible: no worker peer exists yet | FM §5.4a, point 4 |
| Before spawn | Expired limit | Not possible: no parent deadline is armed before spawn (ready wait starts at spawn return) | FM §5.4a, point 5 |
| Before spawn | Clock fault | Refuse launch before spawn, close launch descriptors and report failure with time unconfirmed | ADR 0020, decision 4; FM §5.4a, point 6 |
| Before spawn | Sleep (host suspend) | No parent deadline is armed yet; continue preflight on resume | FM §5.4a, point 5; FM §10.5 (personal stop) |
| Before spawn | Other process ending (worker exits) | Not possible: no worker has been spawned yet | FM §5.4a, point 2 |
| Before spawn | Mount identity failure or external disappearance | Preflight target, lock, private-ancestry or unmanaged-policy failure refuses launch immediately before spawn; no detach | ADR 0020, decisions 2 and 4; FM §5.4a, point 3 |
| Before spawn | Two events seen in one step | Any preflight, identity, clock failure or pending stop refuses launch before spawn | ADR 0020, decision 4; FM §5.4a, point 6 |
| Ready wait | `ready` (`0x01`) | Before 41 awake s expiry (and with no due cut or stop): accept ready and move to Before mount without waiting | FM §5.4a, points 4–6 |
| Ready wait | Progress check answer (`0x04`) | Forbidden octet before any check; stop reading, fail control and cancel before mount (no detach, SIGKILL if live, check reap in cut budget) | FM §5.4a, points 4 and 6 |
| Ready wait | Requested stop (`SIGINT`, `SIGTERM`, `SIGHUP`) | Cancel before mount without grace (no `0x05` sent, SIGKILL if live, check reap within cut budget, no detach) | FM §5.4a, points 4–6 |
| Ready wait | Late answer | Not possible as a valid answer (no check sent); any `0x04` is a forbidden octet (cancel before mount) | FM §5.4a, points 4 and 6 |
| Ready wait | Control closed | EOF, hangup, `POLLERR`, `POLLNVAL` or read error cancels before mount (ready-wait cleanup: no detach, kill if live, check reap) | FM §5.4a, points 4–6 |
| Ready wait | Control full | Not possible: parent writes no control octet before `serve` | FM §5.4a, point 4 |
| Ready wait | Control interrupted | Read `EINTR` retries once per step without renewing the 41 s deadline (2nd `EINTR` fails control and cancels before mount); write `EINTR` not possible | FM §5.4a, points 4 and 6 |
| Ready wait | Control wrong octet | Stop at first forbidden octet (or 2-octet cap, including a byte behind `0x01`); cancel before mount | FM §5.4a, points 4 and 6 |
| Ready wait | Expired limit | 41 awake s ready deadline expires; reject any buffered late `0x01` ready and cancel before mount | FM §5.4a, points 5–6; FM §10.5 (personal stop) |
| Ready wait | Clock fault | Close parent device copy, request SIGKILL of live unreaped worker (no mount to detach), check once without blocking for exit and report at once (marking time and any unproved reap unconfirmed) | FM §5.4a, points 2 and 6 |
| Ready wait | Sleep (host suspend) | 41 s ready deadline uses awake time; suspend raises an episode without monotonic doubt and keeps waiting on resume | FM §5.4a, point 5; SS §5.3, point 2; FM §10.5 (personal stop) |
| Ready wait | Other process ending (worker exits) | Cancel before mount with ready-wait cleanup (no detach); report reap | FM §5.4a, points 5–6 |
| Ready wait | Mount identity failure or external disappearance | Target, ancestry or unmanaged-policy check fails or is unreadable; cancel before mount (no detach) | FM §5.4a, points 3, 5 and 6; ADR 0020, decision 4 |
| Ready wait | Two events seen in one step | Due cut (clock fault, expiry, control/identity failure, exit) > stop > `0x01` ready; clock fault skips the 10 s reap wait | FM §5.4a, point 6 |
| Before mount (ready received) | `ready` (`0x01`) | Duplicate forbidden octet; stop reading and cancel before mount | FM §5.4a, points 4–6 |
| Before mount (ready received) | Progress check answer (`0x04`) | Forbidden octet before any check; stop reading and cancel before mount | FM §5.4a, points 4–6 |
| Before mount (ready received) | Requested stop (`SIGINT`, `SIGTERM`, `SIGHUP`) | Cancel at pre-mount check without grace (no mount, SIGKILL if live, check reap in cut budget) | FM §5.4a, points 5–6 |
| Before mount (ready received) | Late answer | Not possible as a valid answer (no check sent); any `0x04` is a forbidden octet (cancel before mount) | FM §5.4a, points 4–6 |
| Before mount (ready received) | Control closed | EOF or control error (including after worker's 41 s serve backstop while parent was held) uses ready-wait cleanup; do not mount | FM §5.4a, points 4–6; FM §10.5 (personal stop) |
| Before mount (ready received) | Control full | Not possible: parent writes no control octet before `serve` | FM §5.4a, point 4 |
| Before mount (ready received) | Control interrupted | Read `EINTR` retries once without pause (2nd fails control and cancels before mount); write `EINTR` not possible | FM §5.4a, points 4–6 |
| Before mount (ready received) | Control wrong octet | Stop at first forbidden octet (or 2-octet cap); cancel before mount | FM §5.4a, points 4–6 |
| Before mount (ready received) | Expired limit | Not possible for a parent deadline: ready deadline is satisfied and startup deadline starts at mount entry (if worker's serve backstop ended, parent cancels on EOF or exit) | FM §5.4a, point 5 |
| Before mount (ready received) | Clock fault | Close parent device copy, request SIGKILL of live unreaped worker (no mount), check once without blocking for exit and report at once (marking time and any unproved reap unconfirmed) | FM §5.4a, points 2 and 6 |
| Before mount (ready received) | Sleep (host suspend) | Ready deadline is done and startup deadline is unarmed; resume pre-mount check (cancel on EOF/exit if worker backstop ended) | FM §5.4a, point 5; FM §10.5 (personal stop) |
| Before mount (ready received) | Other process ending (worker exits) | Ready-wait cleanup (no mount, no detach); report reap | FM §5.4a, points 5–6 |
| Before mount (ready received) | Mount identity failure or external disappearance | Pre-mount identity, private-ancestry or unmanaged-policy check fails or is unreadable; cancel without mounting | FM §5.4a, points 3, 5 and 6; ADR 0020, decision 4 |
| Before mount (ready received) | Two events seen in one step | Due cut (clock fault, control/identity failure, exit) > stop; all cancel before mount (clock fault skips the 10 s reap wait) | FM §5.4a, points 5–6 |
| Mounting and read-back | `ready` (`0x01`) | Deferred while inside synchronous `mount`; at pre-serve check, duplicate forbidden octet fails control and cuts before `serve` | FM §5.4a, points 4–6 |
| Mounting and read-back | Progress check answer (`0x04`) | Deferred while inside `mount`; at pre-serve check, forbidden octet fails control and cuts before `serve` | FM §5.4a, points 4–6 |
| Mounting and read-back | Requested stop (`SIGINT`, `SIGTERM`, `SIGHUP`) | Deferred while inside `mount`; at pre-serve check, do not send `serve`, cut without grace (close device copy, kill, authorized detach, reap check) | FM §5.4a, points 5–6; FM §10.5 (personal stop) |
| Mounting and read-back | Late answer | Not possible as a valid answer (no check sent); any `0x04` is a forbidden octet (cut before `serve`) | FM §5.4a, points 4–6 |
| Mounting and read-back | Control closed | Deferred while inside `mount`; at pre-serve check, cut before `serve` with authorized detach if mounted (or on failed `serve` write at exit from this state) | FM §5.4a, points 4–6 |
| Mounting and read-back | Control full | Not possible during mount/read-back itself; if the `0x02` serve write transitioning to Startup watch is full or short, fail control and cut | FM §5.4a, points 4 and 6 |
| Mounting and read-back | Control interrupted | Read `EINTR` at pre-serve check retries once without renewing 41 s startup deadline (2nd fails control and cuts); interrupted `0x02` serve write fails control and cuts at once | FM §5.4a, points 4–6 |
| Mounting and read-back | Control wrong octet | Deferred while inside `mount`; at pre-serve check, stop at first forbidden octet (or 2-octet cap) and cut before `serve` | FM §5.4a, points 4–6 |
| Mounting and read-back | Expired limit | 41 awake s startup deadline (armed at mount entry) expires; cut before `serve` as soon as parent can act (no `serve` sent) | FM §5.4a, points 5–6; FM §10.5 (personal stop) |
| Mounting and read-back | Clock fault | As soon as parent can act: close device copy, SIGKILL live worker, attempt authorized detach, check once without blocking for exit, report at once (marking time and any unproved detach or reap unconfirmed) | FM §5.4a, point 6 |
| Mounting and read-back | Sleep (host suspend) | 41 s startup deadline uses awake time; suspend is episode only and continues on resume (no row bounds a held mount call) | FM §5.4a, point 5; SS §5.3, point 2; FM §10.5 (personal stop) |
| Mounting and read-back | Other process ending (worker exits) | Cut before `serve` without waiting for reap before detaching a proved attachment (definite mount refusal ends worker with no detach) | FM §5.4a, points 5–6; ADR 0020, decision 4 |
| Mounting and read-back | Mount identity failure or external disappearance | Definite mount refusal ends worker with no detach; failed initial read-back detaches without a mount ID only with sole fixture control, checked empty target and no contradiction (ordinary hosts lack authority); bad flags/IDs cut | FM §5.4a, points 2, 3 and 6; ADR 0020, decision 4; FM §10.5 (personal stop) |
| Mounting and read-back | Two events seen in one step | At pre-serve check: due cut (clock fault, expiry, mount/read-back/identity failure, control failure, exit) > stop; neither sends `serve` (clock fault skips the 10 s reap wait) | FM §5.4a, points 5–6 |
| Startup watch | `ready` (`0x01`) | Duplicate forbidden octet; stop reading and cut without grace | FM §5.4a, points 4 and 6 |
| Startup watch | Progress check answer (`0x04`) | For the outstanding first check, before 41 awake s startup expiry (and with no due cut or stop): accept first answer, schedule next check 1 awake s later and enter Healthy service (no check outstanding); unsolicited `0x04` before sending the first check is forbidden (cut without grace) | FM §5.4a, points 4–6 |
| Startup watch | Requested stop (`SIGINT`, `SIGTERM`, `SIGHUP`) | Cut without grace (checks are not healthy before the first accepted answer; do not send `0x05`) | FM §5.4a, points 4 and 6 |
| Startup watch | Late answer | At or after 41 awake s startup expiry: due cut wins over answer; reject late answer and cut without grace | FM §5.4a, points 5–6 |
| Startup watch | Control closed | EOF, hangup, `POLLERR`, `POLLNVAL`, read error, or closed-peer write of first `check` (or `serve` on entry) cuts without grace | FM §5.4a, points 4 and 6 |
| Startup watch | Control full | Full or short write of first `0x03` check (or `0x02` serve on entry) fails control and cuts without grace | FM §5.4a, points 4 and 6 |
| Startup watch | Control interrupted | Read `EINTR` retries once per step without renewing 41 s startup deadline (2nd fails control and cuts); write `EINTR` on first `check` (or `serve` on entry) fails control and cuts at once | FM §5.4a, points 4 and 6 |
| Startup watch | Control wrong octet | Stop at first forbidden octet (or 2-octet cap, including a 2nd `0x04` or any byte behind the 1st `0x04`); cut without grace | FM §5.4a, points 4 and 6 |
| Startup watch | Expired limit | 41 awake s startup deadline expires (no separate 10 s timer on first check); cut without grace | FM §5.4a, points 5–6; FM §10.5 (personal stop) |
| Startup watch | Clock fault | SIGKILL live worker, attempt authorized detach, check once without blocking for exit, report at once (marking time and any unproved detach or reap unconfirmed) | FM §5.4a, point 6 |
| Startup watch | Sleep (host suspend) | 41 s startup deadline uses awake time; suspend raises episode only (if worker's 20 boot s startup calls expired across sleep, parent cuts on EOF/exit on resume) | FM §5.4a, point 5; SS §5.3, point 2; FM §10.5 (personal stop) |
| Startup watch | Other process ending (worker exits) | Cut without grace; detach if authorized even after a clean exit | FM §5.4a, point 6 |
| Startup watch | Mount identity failure or external disappearance | Cut without grace; SIGKILL live worker; detach only if topmost identity is proved, else leave target alone and report uncertainty / unexpected disappearance | FM §5.4a, points 3 and 6; FM §10.5 (personal stop) |
| Startup watch | Two events seen in one step | Due cut > stop > first `0x04` answer; stop with buffered first answer cuts without grace because stop runs before accepting the answer | FM §5.4a, point 6 |
| Healthy service (no check outstanding) | `ready` (`0x01`) | Forbidden octet; stop reading and cut without grace | FM §5.4a, points 4 and 6 |
| Healthy service (no check outstanding) | Progress check answer (`0x04`) | Unsolicited forbidden octet (no check outstanding); stop reading and cut without grace | FM §5.4a, points 4 and 6 |
| Healthy service (no check outstanding) | Requested stop (`SIGINT`, `SIGTERM`, `SIGHUP`) | If no cut is due, send `0x05` stop; if delivered, enter Stop sent (grace) for 1 awake s with no check outstanding (failed write cuts without grace) | FM §5.4a, points 4 and 6 |
| Healthy service (no check outstanding) | Late answer | Not possible as a valid answer (no check outstanding); any `0x04` is a forbidden octet (cut without grace) | FM §5.4a, points 4 and 6 |
| Healthy service (no check outstanding) | Control closed | EOF, hangup, `POLLERR`, `POLLNVAL`, read error, or closed-peer write of next `check` or `stop` cuts without grace | FM §5.4a, points 4 and 6 |
| Healthy service (no check outstanding) | Control full | Full or short write when sending the next `0x03` check (at 1 s cadence) or `0x05` stop fails control and cuts without grace | FM §5.4a, points 4 and 6 |
| Healthy service (no check outstanding) | Control interrupted | Read `EINTR` retries once per step without renewing cadence (2nd fails control and cuts); write `EINTR` on next `check` or `stop` fails control and cuts at once | FM §5.4a, points 4 and 6 |
| Healthy service (no check outstanding) | Control wrong octet | Stop at first forbidden octet (or 2-octet cap); cut without grace | FM §5.4a, points 4 and 6 |
| Healthy service (no check outstanding) | Expired limit | No failure deadline is armed; when the 1 awake s cadence elapses, send `0x03` check and enter Healthy service (check outstanding) with a 10 awake s limit | FM §5.4a, point 5 |
| Healthy service (no check outstanding) | Clock fault | SIGKILL live worker, attempt authorized detach, check once without blocking for exit, report at once (marking time and any unproved detach or reap unconfirmed) | FM §5.4a, point 6 |
| Healthy service (no check outstanding) | Sleep (host suspend) | 1 s cadence and 0.25 s recheck use awake time; suspend is episode only and keeps service | FM §5.4a, point 5; SS §5.3, point 2; FM §10.5 (personal stop) |
| Healthy service (no check outstanding) | Other process ending (worker exits) | Cut without grace; confirm authorized detach even after a clean exit | FM §5.4a, point 6; FM §10.5 (personal stop) |
| Healthy service (no check outstanding) | Mount identity failure or external disappearance | Cut without grace; SIGKILL live worker; detach only if topmost identity is proved, else leave target alone and report uncertainty / unexpected disappearance | FM §5.4a, points 3 and 6; FM §10.5 (personal stop) |
| Healthy service (no check outstanding) | Two events seen in one step | Due cut > stop > 1 s cadence check send (do not send a new `0x03` check if a cut is due or stop is pending) | FM §5.4a, point 6 |
| Healthy service (check outstanding) | `ready` (`0x01`) | Forbidden octet; stop reading and cut without grace | FM §5.4a, points 4 and 6 |
| Healthy service (check outstanding) | Progress check answer (`0x04`) | Before 10 awake s expiry (and with no due cut or stop): accept answer, clear check deadline, schedule next check 1 awake s later and enter Healthy service (no check outstanding) | FM §5.4a, points 4–6 |
| Healthy service (check outstanding) | Requested stop (`SIGINT`, `SIGTERM`, `SIGHUP`) | If no cut is due, send `0x05` stop; if delivered, cancel check deadline and enter Stop sent (grace) for 1 awake s remembering one check was outstanding (failed write cuts without grace) | FM §5.4a, points 4 and 6 |
| Healthy service (check outstanding) | Late answer | At or after 10 awake s expiry: due cut wins over answer; reject late answer and cut without grace | FM §5.4a, points 5–6; FM §10.5 (personal stop) |
| Healthy service (check outstanding) | Control closed | EOF, hangup, `POLLERR`, `POLLNVAL`, read error, or closed-peer write of `stop` cuts without grace | FM §5.4a, points 4 and 6 |
| Healthy service (check outstanding) | Control full | Full or short write of `0x05` stop fails control and cuts without grace (no new `0x03` is sent while one is outstanding) | FM §5.4a, points 4 and 6 |
| Healthy service (check outstanding) | Control interrupted | Read `EINTR` retries once per step without renewing 10 s deadline (2nd fails control and cuts); write `EINTR` on `0x05` stop fails control and cuts at once | FM §5.4a, points 4 and 6 |
| Healthy service (check outstanding) | Control wrong octet | Stop at first forbidden octet (or 2-octet cap, including a 2nd `0x04` behind the 1st); cut without grace | FM §5.4a, points 4 and 6 |
| Healthy service (check outstanding) | Expired limit | 10 awake s answer limit expires; cut without grace (do not accept a late answer or enter grace) | FM §5.4a, points 5–6; FM §10.5 (personal stop) |
| Healthy service (check outstanding) | Clock fault | SIGKILL live worker, attempt authorized detach, check once without blocking for exit, report at once (marking time and any unproved detach or reap unconfirmed) | FM §5.4a, point 6 |
| Healthy service (check outstanding) | Sleep (host suspend) | 10 s answer limit uses awake time; suspend is episode only and keeps service | FM §5.4a, point 5; SS §5.3, point 2; FM §10.5 (personal stop) |
| Healthy service (check outstanding) | Other process ending (worker exits) | Cut without grace; confirm authorized detach even after a clean exit | FM §5.4a, point 6; FM §10.5 (personal stop) |
| Healthy service (check outstanding) | Mount identity failure or external disappearance | Cut without grace; SIGKILL live worker; detach only if topmost identity is proved, else leave target alone and report uncertainty / unexpected disappearance | FM §5.4a, points 3 and 6; FM §10.5 (personal stop) |
| Healthy service (check outstanding) | Two events seen in one step | Due cut > stop > `0x04` answer; stop with buffered valid `0x04` sends `0x05`, enters grace and consumes the one permitted in-flight answer (any later `0x04` ends grace) | FM §5.4a, points 4 and 6 |
| Stop sent (grace) | `ready` (`0x01`) | Forbidden octet; stop reading, end grace and enter Cut | FM §5.4a, points 4 and 6 |
| Stop sent (grace) | Progress check answer (`0x04`) | If a check was outstanding when stop was sent: discard the 1st answer without extending grace, and end grace on a 2nd; if no check was outstanding when stop was sent: forbidden octet, end grace and enter Cut | FM §5.4a, points 4 and 6; FM §10.5 (personal stop) |
| Stop sent (grace) | Requested stop (`SIGINT`, `SIGTERM`, `SIGHUP`) | Ignore further stop signals; keep original 1 awake s grace deadline | FM §5.4a, point 6 |
| Stop sent (grace) | Late answer | Old check deadline was cancelled on stop: if a check was outstanding, one answer crossing the old expiry during grace is discarded without extending grace; an answer at/after grace expiry loses to grace expiry (Cut) | FM §5.4a, points 4 and 6; FM §10.5 (personal stop) |
| Stop sent (grace) | Control closed | EOF, hangup, `POLLERR`, `POLLNVAL` or read error ends grace and enters Cut | FM §5.4a, points 4 and 6 |
| Stop sent (grace) | Control full | Not possible: parent sends no control in grace | FM §5.4a, point 6 |
| Stop sent (grace) | Control interrupted | Read `EINTR` retries once per step without renewing 1 s grace deadline (2nd fails control, ends grace and enters Cut); write `EINTR` not possible | FM §5.4a, points 4 and 6 |
| Stop sent (grace) | Control wrong octet | Stop at first forbidden octet (or 2-octet cap, including a 2nd `0x04` or an unsolicited `0x04`); end grace and enter Cut | FM §5.4a, points 4 and 6 |
| Stop sent (grace) | Expired limit | 1 awake s grace expires (prior check timer is cancelled); end grace and enter Cut | FM §5.4a, points 5–6; FM §10.5 (personal stop) |
| Stop sent (grace) | Clock fault | End grace at once: SIGKILL live worker, attempt authorized detach, check once without blocking for exit, report at once (marking time and any unproved detach or reap unconfirmed) | FM §5.4a, point 6 |
| Stop sent (grace) | Sleep (host suspend) | 1 s grace uses awake time; suspend is episode only and continues grace on resume | FM §5.4a, point 5; SS §5.3, point 2; FM §10.5 (personal stop) |
| Stop sent (grace) | Other process ending (worker exits) | End grace and enter Cut (detach even after clean exit if mount remains; report detach and reap separately) | FM §5.4a, point 6 |
| Stop sent (grace) | Mount identity failure or external disappearance | End grace and enter Cut; SIGKILL live worker; detach only if topmost identity is proved, else leave target alone and report uncertainty / unexpected disappearance | FM §5.4a, points 3 and 6; FM §10.5 (personal stop) |
| Stop sent (grace) | Two events seen in one step | Any grace-ending cut (clock fault, expiry, exit, control or identity failure, 2nd answer) wins over discarding a 1st answer or ignoring a repeated stop; clock fault skips the 10 s reap wait | FM §5.4a, point 6 |
| Cut | `ready` (`0x01`) | Ignore incoming control during Cut | FM §5.4a, point 6 |
| Cut | Progress check answer (`0x04`) | Ignore incoming control during Cut | FM §5.4a, point 6 |
| Cut | Requested stop (`SIGINT`, `SIGTERM`, `SIGHUP`) | Ignore further stop signals during Cut | FM §5.4a, point 6 |
| Cut | Late answer | Ignore incoming control during Cut | FM §5.4a, point 6 |
| Cut | Control closed | Ignore incoming control during Cut | FM §5.4a, point 6 |
| Cut | Control full | Not possible: parent sends no control during Cut | FM §5.4a, point 6 |
| Cut | Control interrupted | Not possible: parent neither reads nor writes control during Cut | FM §5.4a, point 6 |
| Cut | Control wrong octet | Ignore incoming control during Cut | FM §5.4a, point 6 |
| Cut | Expired limit | 10 awake s cut budget expires (synchronous `umount2` cannot be timed out mid-call); on return stop waiting, report unconfirmed detach/reap and failure, and end the run (never remount or resume) | FM §5.4a, points 5–6; FM §13 Q10 |
| Cut | Clock fault | Request SIGKILL of live unreaped worker and attempt any authorized detach if not yet taken, check once without blocking for worker exit, report at once (time and any unproved detach/reap unconfirmed; failure), and end the run (never remount or resume) | FM §5.4a, point 6 |
| Cut | Sleep (host suspend) | 10 s cut budget uses awake time; suspend is episode only and cleanup resumes on wake (no row bounds a held parent) | FM §5.4a, point 5; SS §5.3, point 2; FM §10.5 (personal stop) |
| Cut | Other process ending (worker exits) | Record reap separately; still finish any authorized detach (if detach is already done or none exists, enter Confirmed end if timely, else report late failure and end the run) | FM §5.4a, points 5–6 |
| Cut | Mount identity failure or external disappearance | Request SIGKILL of live unreaped worker if not yet taken; make no unauthorized detach; leave unproved or absent target alone (initial read-back exception only on disposable system with both fixture proofs), report uncertainty/failure and continue reap check within cut budget | FM §5.4a, points 3 and 6; FM §10.5 (personal stop) |
| Cut | Two events seen in one step | Ignore signals and control; clock fault runs any untaken SIGKILL/authorized detach, checks exit once and reports at once; cut expiry reports remaining unconfirmed outcomes as failure | FM §5.4a, points 5–6 |
| Detached, worker not yet reaped | `ready` (`0x01`) | Ignore incoming control during Cut | FM §5.4a, point 6 |
| Detached, worker not yet reaped | Progress check answer (`0x04`) | Ignore incoming control during Cut | FM §5.4a, point 6 |
| Detached, worker not yet reaped | Requested stop (`SIGINT`, `SIGTERM`, `SIGHUP`) | Ignore further stop signals during Cut | FM §5.4a, point 6 |
| Detached, worker not yet reaped | Late answer | Ignore incoming control during Cut | FM §5.4a, point 6 |
| Detached, worker not yet reaped | Control closed | Ignore incoming control during Cut | FM §5.4a, point 6 |
| Detached, worker not yet reaped | Control full | Not possible: parent sends no control during Cut | FM §5.4a, point 6 |
| Detached, worker not yet reaped | Control interrupted | Not possible: parent neither reads nor writes control during Cut | FM §5.4a, point 6 |
| Detached, worker not yet reaped | Control wrong octet | Ignore incoming control during Cut | FM §5.4a, point 6 |
| Detached, worker not yet reaped | Expired limit | 10 awake s cut budget expires while worker is still unreaped; stop waiting, report detach outcome and reap unconfirmed (failure), and end the run (never remount or resume) | FM §5.4a, points 5–6 |
| Detached, worker not yet reaped | Clock fault | SIGKILL and detach were already taken; check once without blocking for worker exit, report at once (time unconfirmed; reap confirmed if exited else unconfirmed; failure), and end the run (never remount or resume) | FM §5.4a, point 6 |
| Detached, worker not yet reaped | Sleep (host suspend) | Remaining cut budget uses awake time; suspend is episode only and reap polling resumes on wake | FM §5.4a, point 5; SS §5.3, point 2; FM §10.5 (personal stop) |
| Detached, worker not yet reaped | Other process ending (worker exits) | Reap worker, record reap separately from detach, report final outcome and enter Confirmed end if timely (if past cut bound, report late failure and end the run) | FM §5.4a, points 5–6 |
| Detached, worker not yet reaped | Mount identity failure or external disappearance | Not possible: detach has already been decided/completed and no further identity or progress check runs | FM §5.4a, points 3 and 6 |
| Detached, worker not yet reaped | Two events seen in one step | Ignore signals and control; clock fault checks exit once and reports at once; cut expiry reports late/unconfirmed failure | FM §5.4a, points 5–6 |
| Confirmed end | `ready` (`0x01`) | Not possible: run has ended; never remount or resume | FM §5.4a, point 6 |
| Confirmed end | Progress check answer (`0x04`) | Not possible: run has ended; never remount or resume | FM §5.4a, point 6 |
| Confirmed end | Requested stop (`SIGINT`, `SIGTERM`, `SIGHUP`) | Not possible: run has ended; never remount or resume | FM §5.4a, point 6 |
| Confirmed end | Late answer | Not possible: run has ended; never remount or resume | FM §5.4a, point 6 |
| Confirmed end | Control closed | Not possible: run has ended; never remount or resume | FM §5.4a, point 6 |
| Confirmed end | Control full | Not possible: run has ended; never remount or resume | FM §5.4a, point 6 |
| Confirmed end | Control interrupted | Not possible: run has ended; never remount or resume | FM §5.4a, point 6 |
| Confirmed end | Control wrong octet | Not possible: run has ended; never remount or resume | FM §5.4a, point 6 |
| Confirmed end | Expired limit | Not possible: run has ended; never remount or resume | FM §5.4a, point 6 |
| Confirmed end | Clock fault | Not possible: run has ended; never remount or resume | FM §5.4a, point 6 |
| Confirmed end | Sleep (host suspend) | Not possible: run has ended; never remount or resume | FM §5.4a, point 6 |
| Confirmed end | Other process ending (worker exits) | Not possible: run has ended; never remount or resume | FM §5.4a, point 6 |
| Confirmed end | Mount identity failure or external disappearance | Not possible: run has ended; never remount or resume | FM §5.4a, point 6 |
| Confirmed end | Two events seen in one step | Not possible: run has ended; never remount or resume | FM §5.4a, point 6 |

---

## Rule for two events in one step

### Worker precedence

1. **Inside a held device write** (from the fresh claim sample through write return): no control step, stop check or clock check runs (FM §5.2, point 8; FM §5.4, point 5). On return, settle the write first: any result other than the whole length records nothing and ends the mount without retry (FM §5.2, point 8; FM §5.4, point 5).
2. **Terminal stop** (failed full sample, `ClockFailed` from a wait, exhausted count or period, or needed rebind): takes precedence over every ordinary stop and over any request or startup deadline; skip control, discard held replies and write nothing (FM §5.4, point 5; FM §5.10, point 3; FM §5.4a, point 7).
3. **Already stopping**: skip the control step (FM §5.4a, point 7). A terminal fault found during `stop` upgrades the stop cause to terminal and suppresses any still-owed ordinary reply (FM §5.5, point 5). At equal ordinary-stop rank keep the first cause (FM §5.5, point 5).
4. **Expired startup or request deadline**: skip the control step for that turn and preserve `TimedOut` (FM §5.4a, point 7; FM §5.2, point 7.2). If an ordinary stop is already in effect for a request in hand, the request's deadline error (`TimedOut`) still takes precedence over `Stale` or `Interrupted` (FM §5.4, point 5, step 3).
5. **Device or UDP wait failure on a personal wait return**: after SS §5.7a, point 2's clock checks, a wait failure of the device or, where the wait includes it, of the UDP socket is taken before the control step; it puts the loop into stopping, so the control step is skipped, no `0x04` answer is sent and a waiting `0x05` stop does not replace the wait failure (FM §5.4a, points 4 and 7; SS §5.7a, point 6).
6. **Inside the control step** (nonblocking drain of up to four octets, stopping at the first forbidden octet): **control failure** (cap reached, forbidden or duplicate octet, EOF, `POLLERR`, `POLLNVAL`, hangup, read error, 2nd `EINTR`, or write failure) **wins over `0x05` stop**, and **both suppress a pending `0x04` answer** (FM §5.4a, point 4). Inside FM §5.2, point 7.1's no-send drain, a valid `0x03` check holds its answer for the next eligible step outside the drain (FM §5.4a, point 7).
7. **Before device dispatch**: on an idle turn, the bounded owner turn (including the control step) runs before reading a ready FUSE request (SS §5.7a, point 2).

### Parent precedence

1. **Before mount, during Mounting and read-back, or during Startup watch and Healthy service**: **a due cut** (clock fault, expired deadline, control failure, mount/identity failure, or worker exit) **wins over a stop signal, `0x01` ready or `0x04` answer**; no grace is granted on a due cut (FM §5.4a, point 6).
2. **Otherwise handle stop first**: if no cut is due, handle a stop signal ahead of `0x01` ready (cancel before mount) or `0x04` answer (in Startup watch, cut without grace because the first answer has not been accepted; in Healthy service with a check outstanding, send `0x05` stop, cancel the check deadline, enter grace and consume the one permitted in-flight answer) (FM §5.4a, points 4 and 6).
3. **Inside a control drain** (nonblocking drain of up to two octets, stopping at the first forbidden octet): any forbidden octet, duplicate, cap hit or EOF is a control failure (a due cut) and beats any valid first octet read in the same step (FM §5.4a, points 4 and 6).
4. **During Stop sent (grace)**: ignore further stop signals; any grace-ending cut (clock fault, grace expiry, worker exit, control or identity failure, or a 2nd/unsolicited `0x04` answer) wins over discarding a permitted 1st answer (FM §5.4a, points 4 and 6).
5. **During Cut and Detached, worker not yet reaped**: ignore stop signals and incoming control (FM §5.4a, point 6).
6. **Parent clock fault anywhere before or during Cut**: takes immediate precedence over waiting out the 10 awake s cut budget — close any parent device copy, request SIGKILL of any live unreaped worker and attempt any authorized detach if not yet taken, then check once without blocking for worker exit and report at once with time and any unproved detach or reap unconfirmed (FM §5.4a, points 2 and 6).

---

## What the tables found

Checking the specification cell by cell found one ordering gap on a personal
wait return carrying both a device or UDP wait failure (`device.invalid`,
`udp.hangup` or `udp.invalid`) and control readiness (`control.readable` with a
waiting `0x03` check or `0x05` stop): SS §5.7a, point 6 ordered stop ahead of
wait failures only for the lab stop wake and left the personal order unstated.

This change closes the gap consistently with FM §5.4a, point 4 (where failure
wins over stop and both suppress a pending answer, because answering after a
fatal failure would make a dead loop look healthy):

- FM §5.4a, point 7 states that on one personal wait return, after SS §5.7a,
  point 2's clock checks, a wait failure of the device or, where the wait
  includes it, of the UDP socket is taken before the control step, putting the
  loop into stopping so the control step is skipped, no answer is sent and a
  stop in the same return does not replace the failure.
- SS §5.7a, point 6 points to FM §5.4a, point 7 for that order.
- FM §10.5 adds a personal stop acceptance case testing both wait failures
  (device, and UDP where the wait includes it), each paired with a waiting
  check and with a waiting stop, with the planted fault of running the control
  step before checking device or UDP wait failures.

## Reviews

Class S specification text. `gemini:gemini-4-neon-high` wrote the tables, the
two specification sentences and the acceptance case.
`claude-code:claude-opus-5-6`, the maintainer's session, chose the order
(failure first), fixed the finding below and wrote this section. GPT and Claude
wrote much of the specification that the tables describe, and Gemini wrote
parts of it.

- **First and security seat, independent:** `glm:glm-5.3` at `max`
  (uncalibrated on IronAFS at this effort and for documents). It wrote none of
  this change or of the sections it implements. Range
  `da7a3eb2a8ed87cb841c95d73fb3b74de981d521..e153da7f712f7a5ab614f605df70ce0b97d65bdb`.
  It checked all 130 worker cells and all 154 parent cells against the cited
  text. Verdict: PASS 0/0/1, SECURITY PASS. Quota headroom: not reported.
- **Second seat:** none. The class does not require one here: the change
  touches no cache coherency, token or wire rule.

| Finding | Origin and kind | Disposition |
|---|---|---|
| m1: parent precedence item 1 left out the state "Mounting and read-back", though the table's own row applies the same order there | `origin:` first text; `kind:` consistency between parts | Fixed: the item names the state. Only that line changed |

GLM listed two points that the text does not settle, neither a defect: whether
"the only other thread" in FM §5.3, point 4 could be read to include the
personal model, and which of worker precedence items 4 and 5 is found first on
one wait return. Both of the latter end in an ordinary stop with no answer
sent. It took the missing lab process cutoff in the worker list as deliberate,
since that cutoff exists only in the lab mode.

## Checks

- EXECUTED full local check (`cargo xtask check`) at `64974cee36e7c75279372577a9a07b66f38d6f5a`, the join with `main` `45eb3614ce74dfeb6ff2ffd62263ae64324acc6d`: exit 0, 4,600 tests passed, 3 skipped (macOS arm64).
- Basis for carrying the review forward: the join brought #667 (the kept-route
  trial's text) and #668 (cache code). The added and removed lines of this
  change stayed the same. `docs/specs/seams-and-scheduling.md`, ADR 0020 and
  FM §5.3 to §5.5 and §5.10 did not change. What #667 changed in FM §5.2
  concerns only the lab's kept routes, not the order of stops, waits, control
  or deadlines that the tables use. The second join brought #669 (the volume
  record key), which changed none of the pages that the tables cite.

Written by gemini:gemini-4-neon-high and claude-code:claude-opus-5-6 for the maintainer.
