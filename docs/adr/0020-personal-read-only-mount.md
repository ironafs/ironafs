<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0020: A personal, read-only Linux mount

Status: proposed (2026-12-29). Class S (#634). The owner accepts by merging
and rules separately on each Firm line below. Drafts hold 0018 and 0019.

One user mounts one volume in one cell, anonymously and in the foreground.
The mount uses IPv4 on unmanaged Linux, initially only in disposable tests
with model servers. It takes one settings file and offers fresh reads,
with no login, writes, kept answers, recovery or local endpoints. Ordinary
machines and network use stay gated.

## Context

**INSPECTED at `569afcbd`.** [ADR 0004](0004-architecture.md) describes the
shared daemon, [ADR 0005](0005-ironafs-os.md) its OS sites, and
[ADRs 0015](0015-callback-admission.md) and [0016](0016-uncached-mount-listings-and-times.md)
the callback and fresh-read rules. The [first mount specification](../specs/first-read-only-mount.md)
describes the lab launcher and records kernel questions. The configuration
[syntax](../specs/config-syntax.md), [schema](../specs/config-schema.md) and
[state-directory specification](../specs/state-directory.md) govern their
respective formats. **OPEN.** The order below needs its own kernel evidence.

## Decision

1. **Working. Settings.** The command line names one volume, the target and
   an absolute settings path. Use the existing syntax. Allow exactly one
   canonical `[cells."<cell>"]` with a nonempty `servers` list of numeric
   IPv4 location endpoints and optional `protocol = "afs3"`. Require
   `network.families = "ipv4"` and `discovery.enabled = false`. Refuse other
   keys, tables or values. Read no drop-ins, classic files or policy. There
   is no discovery or reload. The volume is the root. Refuse crossings.
   Apply ADR 0016 with neither lab crossing nor lab kind-call records.

   As the user, check the immediate settings directory by path, then open
   the file with `O_NOFOLLOW | O_NONBLOCK`. Take type, owner, mode and bytes
   from that file descriptor. Require a directory and a regular file
   respectively, each owned by the user or root, with
   `mode & 0o022 == 0`. With an access ACL, the group bits show the ACL
   mask, which bounds every named entry (acl(5)). Read no ACL attribute.
   Read up to 262,144 bytes and one more to detect excess. Refuse a failed
   check or read, or an oversized file. This is not #520's checked walk:
   control of an earlier component can change the configured cell name
   and select among the model location servers. Show IPv4 and unmanaged
   at startup. Revisit if this profile needs a wider input contract.

2. **Firm. Unmanaged admission.** Use the host's mount namespace.
   Require positive absence of `/etc/ironafs/policy.d/`, `/var/lib/ironafs`
   and `/run/ironafs/boot-record`. Qualify the latter two with regular-daemon
   packaging, including marker survival until reboot. Walk each prefix
   from `/` one component at a time without following links. Each existing
   directory must be root-owned with `mode & 0o022 == 0`. Only a definite
   `ENOENT` from a checked parent proves absence. An empty policy directory
   counts as present.

   Use one immutable unmanaged policy with anonymous allowed, no required
   authenticated floor, pin, token, intent, legacy permission or
   attestation. Keep fresh cell and credential generations and host UUID
   in memory for this run alone. FIPS is `auto`. O31.4 requires reading the
   host switch from the first authenticating release. This build does
   not read it, and row 1a leaves that check gated on G.

   Check before mount, every outgoing open, every packet hand-off
   (including callback replies and Rx control), and reply submission.
   Check at least once a second in the worker loop while idle or waiting
   for a call. Use the result in the same turn for the policy in force
   under N7. On presence or uncertainty, withdraw policy, fence sends
   and replies, retire the generation and close under ADR 0015.2 and
   .4–6. The worker exits and the parent follows decision 4. The filesystem
   check and the protected action are separate. See decision 18.

3. **Firm. Model traffic.** Pin separate IPv4 address/port sets per build
   for location and file model peers. Use the in-process model transport.
   The file selects only location peers from its set. A location reply
   can select only a file peer from the other set. Check role and tuple
   at opening, each hand-off and again in the transport. Allow only
   location and read-only file calls, ADR 0015 callback replies to file
   model peers, and their Rx control traffic. The transport has no
   network socket. On fatal transport failure the worker fences under
   decision 2 and exits with failure. A disposable fixture signals the
   parent on fixture failure and enforces teardown.

   The ordinary gate can lift disposable hosting and fixture session
   control. Actual network traffic needs a new reviewed destination
   boundary. ADR 0015's gates and the separate real-server lab permission
   retain their own scope.

4. **Working. Launch and end.** The installed launcher has one `sudo`
   entry with `env_reset` and `NOSETENV`. The parent applies sheet
   11’s dump control first, then masks SIGINT, SIGTERM, SIGHUP and SIGTSTP
   before opening anything or spawning. It takes the first three as stop
   signals from a descriptor or equivalent handler-free wait. SIGTSTP
   stays masked. Neither process installs a signal handler (ADR 0005.1.2).
   The worker has its own process group and inherits the mask. The parent
   stops it through the control channel or with SIGKILL. Revisit if the
   root-step evidence fails.

   1. Check `SUDO_UID`, `SUDO_GID` and decision 2. Refuse missing, invalid
      or zero IDs. Require a target directly below
      `/mnt/ironafs-personal/<uid>/`. Check root-owned ancestors writable
      only by root, without symlinks or dot components. Lock the uid
      directory through cleanup. Read `/proc/self/mountinfo` before
      touching the target. Refuse a mount there and require an empty
      directory with the same ownership and path checks.
   2. Open the FUSE device. Spawn the fixed worker with safe `std`.
      Pass the device on stdin and one end of a local stream socket pair
      on stdout for two-way control. The parent keeps only its end of
      the socket. User output goes to stderr. On entry the worker applies
      sheet 11’s dump control, then checks `/proc/self/fd` for exactly
      descriptors 0, 1 and 2 plus the listing descriptor, which must be
      greater than 2 and is then closed. This precedes cloning stdio or
      dropping privilege. Check `Threads: 1` in `/proc/self/status`
      immediately before and after the sheet 25 drop. Verify dump suppression,
      clear capabilities and set and verify no-new-privileges before settings.
   3. The control channel uses one fixed octet each for ready, serve and
      stop. Within the startup bound the worker reads settings as the
      user, sends ready and waits for serve before any call or request.
      Send error, wrong octet or EOF ends startup. A worker started by
      hand has no mount.
   4. Recheck absence, mount under sheet 15 without `allow_other`, and
      check identity and flags in mountinfo. Keep L3’s flags and 5.12’s
      write refusals. Close the parent’s device copy and send the serve
      octet. During startup, a stop cancels launch. Check before spawning,
      mounting and sending serve.
   5. Wait for worker exit or a stop signal, whichever comes first.
      The worker’s 5.13 loop checks the channel while idle, while waiting
      for a call, and before handing off packets or submitting replies.
      The stop octet or EOF makes it fence and exit. Keep finite waits
      and the callback turn during calls.

   | Failure or end | Parent action | Try unmount? | Report |
   |---|---|---|---|
   | Before spawn succeeds | Close launch descriptors. | No. | Launch failed or cancelled. |
   | Before ready (bad octet, EOF, error, timeout or stop) | Close the device copy, kill if live and reap. | No. | Launch failed or cancelled. |
   | Pre-mount check fails or stop cancels mount | Close the device copy, kill if live and reap. | No. | Launch refused or cancelled. |
   | Mount refused for certain | Close the device copy, kill if live and reap. | No. | Mount refused. |
   | Uncertain mount or failed read-back | Close the device copy, kill if live and reap. | If verified. | Mount setup failed and cleanup result. |
   | Serve octet not delivered or cancelled | Kill if live and reap. | If verified. | Start failure or cancellation and cleanup result. |
   | Worker ends by itself | Reap and check mountinfo. | If verified. | Worker outcome and cleanup result. |
   | Stop requested while serving | Send stop. Kill on timeout, including a stopped worker. Reap. | If verified. | Stop outcome, forced kill if used, and cleanup result. |
   | Stop octet not delivered, including `EPIPE` | Skip the cooperative wait. Kill if live and reap. | If verified. | Stop delivery failed and cleanup result. |
   | Worker not reaped within the cleanup bound | End cleanup. | No. | Worker and mount cleanup unconfirmed. |
   | Mount already gone | Confirm absence in mountinfo. | No. | Mount absent. Preserve any prior failure. |
   | Mount identity uncertain | Leave the target alone. | No. | Mount cleanup unconfirmed. |
   | Mount busy | Leave the mount in place. | `umount2(target, 0)` already failed with `EBUSY`. | Cleanup failed. |
   | Parent dies | None. The worker fences on EOF when it can run. | No. | No parent result. |

   “Kill” means SIGKILL. All following waits share a cleanup deadline.
   Unmount only after reaping and verifying this run’s mount in mountinfo.
   Use `umount2(target, 0)` and confirm absence. Any error, uncertainty or
   missed cleanup deadline is failure. On an ordinary machine an administrator
   clears a mount left by parent death or failed cleanup. A disposable
   fixture ends the session or reuses the uid only after the mount and
   holders are gone. On failed cleanup, discard the system and verify
   its kernel and holders are gone first. Q1 and Q7 gate ordinary use.

   The root step must show mount-after-inheritance and sudo signal
   routing, close-on-exec and sudo’s default `closefrom` (sudoers(5)),
   closed-peer control writes returning errors without killing either
   process, and dump, trace and device protection across exec and ID
   resets. No settings, FUSE or network data go to the parent.

| OS operation | Accepted route or approval needed before code | Supplier |
|---|---|---|
| Clocks, fresh randomness, dumps, mount, role IDs and capability clearance | ADR 0005 sheets 1, 8, 11, 15, 25 and 26. Qualify the personal launch and reset gaps. | Root-step and worker changes, with the #394 holds |
| File metadata, mountinfo, lock, control stream and stdio spawn/reap/kill | Safe `std` APIs with the native checks in decision 4. | Root-step change |
| Linux open flags and no-follow path opens, no-new-privileges, signal masking and handler-free stop wait, unmount | Site approval and target ABI evidence under ADR 0011 before code. Includes `O_NOFOLLOW`, `O_DIRECTORY` and `O_NONBLOCK`. #394 holds remain. | Settings reader and root-step changes |
| Worker wait on device and stop with a deadline | Site approval needed. Sheet 30 is a one-fd UDP wait. | Idle-loop change (#632 for related wait work) |

### Firm lines for this build

Each quoted passage is from ADR 0004. A disposition applies only to the
personal build above. The regular daemon and the separate lab exceptions
keep their own rules.

5. **Firm, C45.1.** “**The control endpoint** is open to any local user.”
   For one user, the command line and foreground outcome replace control
   and status commands. Ends before a control service.
6. **Firm, C45.2.** “**The adapter endpoint** is open only to adapter processes the daemon
   itself registered.” No external adapters attach to this in-process
   binding. C45.2 needs no exception. Keep C45.3's registration.
7. **Firm, O16.1.** “Every diagnostic surface has two projections.” Provide only
   the invoking user's view under O16.3–4. Administrators lose the aggregate
   view. Ends before a second context or shared diagnostics.
8. **Firm, O19.1.** “OS policy carries a small, stable envelope that every client version
   reads: `min_client_version`, a `required` list of keys, and the mode
   directive of point 5.” This unmanaged build cannot take policy.
   Decision 2 refuses any source. Ends before managed hosting.
9. **Firm, O19.3.** “Either makes the
   policy **incompatible**: health is "failed" with the reason, new
   admissions are blocked and existing grants are fenced, at start and on
   reload.” Decision 2 refuses and fences on presence. Operators lose
   minimum-version and required-key diagnoses. Ends before policy reading.
10. **Firm, O19.5.** “Returning to unmanaged needs either the envelope directive
    `mode = "unmanaged"`, delivered by the managed source before the host
    is unassigned, or the audited administrator command
    `afs config unmanage`, which succeeds only when no policy source is
    present.” Use the absence checks in decision 2. If policy disappears
    without either step and both regular-daemon records are absent, a
    fresh run starts unmanaged without reporting that policy was lost.
    An observed appearance still ends the current run. Ends before policy use.
11. **Firm, O19.6.** “An unknown value of a known
    security key (N8, point 2) refuses the cells it applies to, and only
    those.” Reject any policy because the build cannot serve it; the
    cost is loss of policy-value diagnostics. With one cell there is no
    unaffected cell to keep serving. Decision 2 fences live work and N8.2
    still applies to the sole cell's local settings. Ends before policy use.
12. **Firm, O19.7.** “The daemon validates the whole policy, envelope included, as one
    unit.” The operator loses schema and envelope diagnostics. Decision
    2 refuses even empty or valid policy. Ends before policy reading.
13. **Firm, N8.3.** “The state directory carries a format version from the first release
    (M2a in the plan).” No personal state survives. Decision 2 refuses
    regular state of any format. Ends before persistence or release.
14. **Firm, N11.6.** “The per-boot record lives in a daemon-only directory the service
    manager creates for each boot (on Linux under `/run`, as C43,
    point 4), is written before the first request is served, and its
    presence is the only evidence that an earlier instance ran in this
    boot.” A personal run leaves no marker and may restart in the same
    boot after teardown. A regular daemon marker still refuses start.
    Ends before persistence, managed service or authenticated intent.
15. **Firm, N27.6.** “Each cell has a configuration generation,
    kept in the state directory and changed on every change of its protocol
    identifier, so `afs3`, then another identifier, then `afs3` again is
    three generations.” Use decision 2's ephemeral generation. There is no
    generation history. Ends before protocol change or cross-run reuse.
16. **Firm, O9.4.** “Audit is never dropped silently.” Report failures and
    cleanup outcomes in foreground output. There is no crash-gap guarantee.
    A disposable fixture records the test outcome. Ordinary runs have
    no outside completion check. Ends before durable effects or release.
17. **Firm, O9.5.** “daemon start and stop” are among the audited operations.
    The parent reports the worker and unmount outcomes. Ordinary runs
    write only ephemeral foreground output, with no durable OS audit
    record or tamper-resistant provenance. Ends before other audited
    operations, durable effects or release.
18. **Firm, O23.** “The model names who the client defends against, with what,
    and what remains.” No adversary enters or leaves scope. Include these
    residuals in the guide under O23.3. Revisit before wider use.
    - **Hostile fileserver and network attacker.** Answers lack
      authentication. Where later reachable, strangers can disturb reads
      and other clients' writes may wait for a silent client.
    - **Malicious cell configuration or DNS answer.** Control of an earlier
      settings-path component can choose the cell name and model location
      peers. The model transport bounds its effect.
    - **Another local user.** A process of the same uid can kill or stop the
      worker. A stopped worker hangs the mount until killed, including
      by the parent on user stop. In disposable mapping tests, pages can
      outlast revocation up to teardown.
    - **Local administrator and site management.** A missing policy can
      silently yield unmanaged at a fresh start (decision 10). Detection
      of persistent appearances can take up to one second of loop time
      plus a blocked device write. A stopped worker makes no checks.
      Transient appearances between checks can be missed. On ordinary
      machines, parent death during a mount or a busy unmount leaves a
      dead mount until an administrator unmounts it. A stopped worker
      may need to be killed first. See decisions 16–17 for audit loss.

19. **Firm, C15.2.** “On revocation the layer asks the kernel to drop the
    file's resident pages, so the next fault reaches the daemon and fails.”
    Skip the unproved purge only in disposable tests. Decisions 2 and 4
    fence calls and late replies. Kernel pages can still answer faults
    until teardown. Ends before ordinary use.
20. **Firm, C15.5.** “Where no such mechanism is demonstrated, the row does not qualify for
    that layer (O46, point 3) until one is.” Disposable tests may measure
    unqualified private mappings. Old data can outlast revocation within
    the one-user synthetic fixture. Q3 or demonstrated refusal is required
    before ordinary use.
21. **Firm, L4.2.** “When the handle's authority is revoked, the
    layer asks the kernel to drop the file's resident pages, so the next
    fault reaches the daemon and fails”. Decision 19's fixture teardown
    replaces the purge until ordinary use, with the same exposure. Shared
    mappings remain refused. Show that refusal before ordinary use (Q3).
22. **Firm, L4.2.** “where none
    is demonstrated, the kernel's row does not qualify for this layer
    (C15, point 5).” Allow decision 20's unqualified disposable tests,
    with the same mapped-page risk. Q3 still gates ordinary use.

ADR 0015, points 1–6, and ADR 0016, points 1–2, apply. C13, C16, C18, L1,
L3, the rest of C15 and L4, N7, N8.2, O24 and O25 apply. The disposable
exception relies on the fixture ordering for C18.7, with no grant or
binding carried to a successor account. C20 applies as read with ADR 0016.

### Decisions that depend on each other

Record each ruling separately. If a needed exception is refused, the
listed use stays closed until its Firm rules can be kept.

| Decisions | What stays closed if an exception is refused |
|---|---|
| 5, 7 | Foreground build without the control endpoint and administrator projection |
| 8–12, with decision 2 | Start without policy delivery or validation |
| 10, 13–15 | Stateless start, including another start in the same boot |
| 13, 16–17 | Stateless start and stop without audit or persisted crash gaps |
| 18, with 1–4, 10, 16–17, 19–22 | Personal build or any exception whose O23 residual is refused |
| 19 and 21 | Disposable runs that omit the Linux page purge |
| 20 and 22 | Disposable runs on an unqualified private mapping path |

## Consequences

One slow server request delays INTERRUPT, FORGET and RELEASE (C39.2).
An older build can refuse a newer settings file. See decision 18.

## Alternatives considered

Two sudo invocations leave nobody responsible for unmount on worker
exit. The waiting parent supplies that cleanup and is privileged only
for launch, stop and unmount. `fusermount3` would add a separate privileged
helper contract. `SCM_RIGHTS` would add peer and descriptor checks that
inheritance from the parent avoids. A systemd unit would add a service
manager dependency to a foreground launch.

## Acceptance evidence

Record the controlling revision and show each planted fault failing its
test on the same implementation. The release and kernel gates remain closed
on missing or inconclusive evidence.

| Requirement | Test | Planted fault |
|---|---|---|
| Disposable models and confinement (3) | Trace calls, callback replies and Rx control at each boundary. Try wrong roles, addresses and ports, then stop the fixture and fail the model transport. | Bypass a tuple check or ignore fixture stop or fatal transport failure. |
| Unmanaged and one run (2) | Plant each path, an empty policy directory, an intermediate symlink and a boot record without state. Check startup, idle, packets and reply submission. Verify exit, no resumption and fresh identity after teardown. | Follow a symlink, skip a callback or control check, or reuse a permit. |
| One file and written choices (1) | Check uid, type, mode, ACL mask, absolute path, final symlink, read limit and ancestor redirect. Reject IPv6, two cells, missing DNS-off and extra keys. Inspect startup notice. | Read as root, reopen after checking, accept group write or an extra byte, use DNS by default, or omit the notice. |
| Root order and L3 (4) | Trace flags, descriptor and thread checks, competing starts and startup timeouts. Run 10.5’s set-id and write refusal cases. | Touch an occupied target before mountinfo, mount before ready, skip lock or read-back, accept missing stderr or an extra descriptor, skip a thread check, reap before killing or set `allow_other`. |
| O25 and O26 (4) | Test dump collector positive control, reset windows, same-uid trace and device access across exec and drop. | Omit dump disable or read-back after a reset. |
| Fence, path, delegation and session (4, 19–22) | Exercise Decision 4’s failure rows, masked signals, closed control channel, blocked write and live mappings. Test path denial apart from passed handles and fixture teardown before session end. | Install a handler, wait unbounded after SIGKILL, skip cleanup on worker exit or `EPIPE`, or hide a busy mount with lazy detach. |

ADR 0015's [Prerequisites](0015-callback-admission.md#prerequisites) define
the row triggers, suppliers and only evidence-gathering exceptions. Each row
below requires recorded and reviewed evidence on the exact revision named
in its revision column. In the kernel rows, record the exact kernel build,
mount flags, launcher, fixture and client revision for every target.

| Gate | Exact revision to record | Venue | Supplier | Action closed |
|---|---|---|---|---|
| ADR 0015 row 1a | Outgoing owner, transport and policy inputs that run | Simulator, with the permitted isolated thread evidence | D; G for FIPS only | Opening any outgoing connection or handing a packet to its transport; host switch check as in row 1a |
| ADR 0015 row 1 | First fileserver opening, binding and admission paths that run | Simulator and permitted isolated thread evidence | D and A; G for rxkad and FIPS | Opening admission or a fileserver connection, with row 1's additional G triggers |
| ADR 0015 row 2 | Closing and service stop paths that run | Simulator and permitted isolated thread evidence | D | Opening admission |
| Root step and preflight | Launcher, worker and host-path packaging | Disposable Linux; inherited device mounted after spawn, dump gaps, flags and failure cleanup | Root-step change and regular daemon packaging, unfiled | Mounting with this launcher |
| Q1 and bounded end | Exact device writer, separate stop process and runner | Each candidate Linux kernel, including blocked write and waiting callers at abort and exit | #554, #555 and separate-process follow-up, unfiled | Ordinary machine even with models |
| Q2 and L2.5 | Cache settings and direct driver | Each kernel, 10.5 adapted to repeat lookup, stat and read after change as the permitted uid; delegation tested apart | Kernel acceptance run | Ordinary machine even with models |
| Q3 and Q7 | Exact mount, mapping modes, fence, session and account-stop code | Each kernel; measure resident versus new faults after revocation and failed purge, mapping refusal and holder cleanup at session/account end | Mapping and session-end follow-up, unfiled | Ordinary machine even with models |
| Path and delegation | Exact mount step and binding | Each kernel; second uid and uid 0 by path; passed file or directory descriptor with revocation and no path/extra authority | Root-step follow-up and C13/C18 binding acceptance | Ordinary machine even with models |
| Real network | Candidate transport and destination boundary | Isolated packet and boundary tests | Separate reviewed destination-boundary change, unfiled | Any network socket or non-model peer |
| ADR 0015 row 3 | Reachable service and receive limits that run | Row 3 load test | C | Reachable admission |
| ADR 0015 row 4 | Reachable service and endpoint lifecycle that run | TC1, TC3 and TC5 under Prerequisites | B and D | Reachable admission |
| ADR 0015 row 7 | Candidate and each supported server build, mode and address-change case | Two clients in the test cell under the Prerequisites | E, accepted by the owner | Release or first use outside simulator, lab and test cell |
| Q11 | Production driver | Concurrency, invalidations and submission suite | #485(b) | Production driver |
| Q12 | Production node table | Contract lookup and claim tests | #91 | Production lookup record |
| Kept answers | Candidate with retention | Cache and revocation acceptance suite | Separate kept-answer design, unfiled | Reusing answers |
| ADR 0015 row 5 | Candidate and applicable server builds | Simulator and TC2 | A | Trust without a cap in that release, mode and path |
| ADR 0015 row 6a | Keepalive and permit code that runs | Keepalive invariant tests | F | Sending keepalives |
| ADR 0015 row 6b | Candidate and applicable server builds | TK1 under Prerequisites | F | Callback trust in that mode |

## Review

- 2026-12-29. Drafted at `569afcbd`. First review by Gemini 4 Neon on
  `6c743208`: one blocker, eight majors and one minor. Repaired the launch,
  policy timing, path checks, flags, residuals, coupled decisions, OS gates,
  acceptance cases, sweep and form. C45.2 needs no waiver. Kernel and
  launcher claims remain open.
- Second review by Gemini 4 Neon on `f7f98ae2`: four majors and two minors.
  Specified stop, descriptor and policy checks, completed the coupling
  table and audit price, preserved the lab option and restored the base pin.
- Third review by Gemini 4 Neon on `7a2044ee`: two majors and one minor.
  Made signal handling handler-free, specified bounded failure paths and
  ordered the parent and worker entry checks.
- Before merge, record two independent strongest-tier reviews by families
  that wrote neither the ADR nor the changed lines, and a security review.
  Run `reuse lint` and `cargo xtask check`.

### Sweep, 2026-12-29

Searched the tracked tree for ADRs `0004`, `0005`, `0015`, `0016` and
`0020`, the affected identifiers below, and `allow_other`, `unmanaged`,
`boot record`, `configuration generation`, `FIPS switch`, `host UUID`,
`adapter endpoint`, `private mappings`, `one thread`, `keepalive`,
`Q11` and `Q12`. Read the governing passages at the hits. Historical runs,
test fixtures and shared-daemon or other platform rules keep their scope.

| Rules | Disposition of governing hits | Maintainer | Contributors and their agents | Bots |
|---|---|---|---|---|
| C1, C11–12, C39.1–2, .5, C45, O16 | ADR 0004 core and operations, IPC and VFS notes scope one in-process binding. Windows IPC and IPC scheduling remain shared-service rules. | Rule on endpoints and user view | Use one binding and projection | Test the personal interface separately |
| L2.5, L5.1, L7, L32.1, .4, L34.1, L42.1–2 | OS layer ADR and sheets 14–15 preserve the shared launch and flags. Mount spec 5.1 and 8 and the codec note identify the personal option. | Qualify the personal target and launch | Keep the shared wrapper route | Run per-kernel mount and denial cases |
| C15.2, .5, L4.2, C18.7, Q11–12 | Core and OS ADR, VFS note and mount spec sections 1, 5.11, 5.13 and 12–13 distinguish the disposable exception, ordinary purge gate and production lookup and driver. | Rule on the mapping pairs | Keep the session fence and omit crossings | Record teardown, kernel and driver revisions |
| O17.1, .4, O18.1, .3, .5, O19.1, .3, .5–7, N8.3, N11.6, N27.6 | Operations and negotiation ADRs, syntax, schema, state and incarnation notes scope personal inputs and generations. DNS stays unused. | Agree on exact host paths and policy exceptions | Enforce one file and runtime fences | Plant path and generation faults |
| O9, O10, O23 | Operations ADR and events note scope foreground diagnostics and residuals. | Rule on the audit cost | Keep the guide and report exit outcomes | Treat missing fixture completion as failure |
| C26.5, C32.4, C34.2, ADRs 0015–0016 | Core ADR, callback, Rx, DNS, keepalive and location notes scope model traffic and per-run identity. The 0015 gates and 0016 lab-only records and crossing remain at their source. | Keep later openings gated | Keep the transport and both peer roles confined | Run exact-revision packet and refusal tests |

The ADR index and ADR 0004 overview record the proposal. The specification
index points readers to this scope.
