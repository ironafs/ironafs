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
respective formats. Use first mount 5.4a, 10.5, Q9 and Q10, reviewed at
`b020b99d`, with the bounded control drain and disposable host namespace
repairs to 5.4a, 10.5 and Q9. This profile depends on that text. The stop
bounds still need kernel evidence.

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
   decision 2 and exits with failure. A disposable fixture uses decision 4’s
   stop signals and owns outside teardown.

   The ordinary gate can lift disposable hosting and fixture session
   control. Actual network traffic needs a new reviewed destination
   boundary. ADR 0015's gates and the separate real-server lab permission
   retain their own scope.

4. **Working. Launch and end.** Follow
   [first mount 5.4a](../specs/first-read-only-mount.md#54a-the-personal-mounts-stop-interface)
   for hand-off, bounded control, progress checks, stop and cleanup. One
   root parent may mount, signal its own unreaped child and end its own
   mount (O24.1).
   It sees no settings, FUSE data or network data. Output cannot hold up
   the cut. Revisit if Q9 or Q10 fails.

   - **Entry.** Use one installed `sudo` entry with `env_reset` and
     `NOSETENV`. After sheet 11’s dump control and before opening or
     spawning, install and verify the mask allowed by the approved
     ADR 0005 site. It includes SIGINT, SIGTERM, SIGHUP, SIGQUIT,
     SIGTSTP, SIGTTIN and SIGTTOU. Only SIGINT, SIGTERM and SIGHUP
     request stop, through a handler-free wait. Cancel if stop is pending
     before spawn. Block other signals the site can safely mask, including
     I/O, timer and relay deliveries. Exclude synchronous fault signals
     and platform-reserved signals. Keep the mask through cleanup. The
     worker inherits it in its own process group. Neither installs a
     handler (ADR 0005.1.2).
   - **Parent protection.** Require all parent UIDs to be root and qualify
     the sudo and terminal paths against caller delivery of any unmasked
     signal that can kill or stop it. Refuse an unproved launch. SIGKILL
     and SIGSTOP cannot be masked. The kernel or a permitted privileged
     sender can deliver them to the parent, and a same-uid process can
     deliver them to the dropped worker. Root-owned launch policy supplies
     and verifies a parent with no CPU ceiling and enough descriptors
     through cleanup. Its only file writes are foreground diagnostics;
     file-size errors cannot delay cleanup. Sheet 11 sets both core limits
     to zero.
   - **Target.** Verify root authority in the mount namespace and nonzero
     numeric `SUDO_UID` and `SUDO_GID` from sudo. Check decision 2 before
     launch and again before mounting.
     Require an empty, unmounted directory directly below
     `/mnt/ironafs-personal/<uid>/`. The target and ancestors are
     root-owned, writable only by root and free of links or dot components.
     Take the exclusive uid directory lock without waiting, refuse a busy
     lock at once and hold it through cleanup. Read mountinfo before
     touching the target. Decision 2 applies in both venues. In disposable
     runs the fixture alone controls that system’s own mount namespace,
     makes propagation private from the root through the target before
     launch and allows no other changes through detach. Sole control and
     checked empty preflight give 5.4a detach authority after a failed
     first read-back without contradictory evidence. The launcher creates
     no namespace and changes no propagation. Q9 blocks ordinary hosts,
     where sole control is unavailable.
   - **Worker.** Spawn one fixed worker by absolute path with safe `std`.
     Require a regular executable and every path component, including the
     executable, to be root-owned, writable only by root and free of links.
     The installed launcher fixes the path independently of PATH, its
     argument zero, the environment and the caller. Clear the child
     environment and pass the verified invoking IDs as explicit arguments.
     Pass only the device on stdin, the
     private control peer on stdout and diagnostics on stderr. Pass
     neither the device nor either peer to further descendants. After
     sheet 11’s dump control, check `/proc/self/fd` for exactly fds 0, 1
     and 2 and the listing fd above 2. Close the listing before cloning
     stdio or dropping privilege. Check `Threads: 1` in `/proc/self/status`
     immediately before and after the sheet 25 drop. Verify the invoking IDs,
     no supplementary groups, dump protection, cleared capabilities and
     no-new-privileges before settings or service. A worker alone creates
     no mount.
   - **Options.** Approve ADR 0005 sheet 15’s typed personal choice for
     this profile. Set and read back the invoking `user_id` and
     `group_id`, `nosuid,nodev` and absence of `allow_other`. Apply 5.12’s
     write refusals. An unproved identity ends the run under 5.4a. The
     fixture keeps the session until the mount and holders are gone,
     discarding the disposable system if needed to establish that.

   | Failure outside 5.4a’s stop sequence | Disposition |
   |---|---|
   | Launch fails before a worker exists | Close the launch descriptors and refuse start. There is no mount to detach. |
   | Definite mount refusal with no attachment | Report the error and end the worker under 5.4a.6. Skip detach. Use 5.4a for uncertain results. |

   Direct calls selected below need accepted ADR 0005 sites and ADR 0011
   ABI evidence before code.

| Operation | Scope or approval still needed | Acceptance evidence |
|---|---|---|
| Clocks, randomness, dump and role checks, mount | Sheets 1, 8, 11, 25 and 26. Sheet 15’s personal option above. | Native launch tests, #394 holds and option read-back |
| Metadata, mountinfo, lock, stdio, process and stream control | Safe `std` as in 5.4a.8. Retain scoped child ownership. | Mount-after-inheritance, close-on-exec, sudo `closefrom`, process group and closed-peer tests |
| Checked opens, no-new-privileges, parent limits, signal mask and wait | Approve `openat` with relevant flags, no-new-privileges set and read-back, any direct limit read-back, and the parent mask and handler-free wait. | Plant links, wrong types, failed read-back and wait errors. Verify inherited limits and the effective mask. |
| Model device/control wait | Approve a two-descriptor site. The UDP profiles in rows 30 and 31 give no model approval. | 10.5 Personal stop cases with no network socket |
| Forced detach | Approve `umount2` for one attachment and the exact flags of 5.4a.6. | 10.5 Personal stop cases, Q9 identity and flags, Q10 bounds |
| Propagation changes, new identity calls, explicit SIGPIPE control or `MSG_NOSIGNAL` | No route selected. Refuse unsuitable propagation or unqualified control writes. Q9 must qualify any future identity operation. New direct calls need ADR 0005 approval. | Q9 propagation and identity plants, 10.5 closed-peer controls |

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
    The parent reports detach and reap without delaying the cut. Ordinary
    output is ephemeral, with no durable OS audit or trusted provenance.
    Ends before other audited operations, durable effects or release.
18. **Firm, O23.** “The model names who the client defends against, with what,
    and what remains.” No adversary enters or leaves scope. Include these
    residuals in the guide under O23.3. Revisit before wider use.
    - **Hostile fileserver and network attacker.** Answers lack
      authentication. Where later reachable, strangers can disturb reads
      and other clients' writes may wait for a silent client.
    - **Malicious cell configuration or DNS answer.** Control of an earlier
      settings-path component can choose the cell name and model location
      peers. The model transport bounds its effect.
    - **Another local user.** A process of the same uid can kill or stop
      the worker and stall reads until the parent cuts the mount. A lookup
      after detach may reach the local directory. Old handles and working
      directories keep only their old binding. Detach does not recall bytes
      already read or prove purge of cached pages or mappings.
    - **Local administrator and site management.** A missing policy can
      yield unmanaged at a fresh start (decision 10). Detection may take
      one second of loop time plus a blocked device write. A stopped worker
      makes no checks and transient appearances can be missed. The kernel
      or a privileged sender can still stop or kill the parent. Parent
      loss, ambiguous identity or failed detach can leave the mount
      behind. Q9 and Q10 gate ordinary use. Decisions 16–17 give the audit
      price.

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
| Launcher and L3 (4) | Check the fixed worker path and empty environment, privilege and descriptor inventories, flags, private ancestry and a competing start. Run 10.5’s set-id and write refusal cases. | Resolve the worker from PATH or caller input, allow a user-writable executable ancestor, pass caller variables, block on the lock, skip mountinfo or a read-back, leak a peer or set `allow_other`. |
| Parent entry and signals (4) | Test the exact sudo launch with terminal job control, relay, timer expiry, closed peers and caller-set limits. Verify only the three stop signals stop service through the parent. | Leave SIGQUIT or SIGTTOU unmasked, allow a fatal relay outside the mask, or accept the caller’s hard CPU limit. |
| O25 and O26 (4) | Test dump collector positive control, reset windows, same-uid trace and device access across exec and drop. | Omit dump disable or read-back after a reset. |
| End, path, delegation and session (4, 19–22) | Run 10.5 Personal stop cases on the exact build, with caller failure, detach and reap observed separately. Prove fixture teardown before session end. | Use 10.5’s plants, including reap before detach, wrong mount, ignored identity failure and treating detach as purge. |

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
| Root step and preflight | Launcher, worker and host-path packaging | Disposable Linux; decision 4 checks and 10.5 Personal stop cases | 5.4a, root-step site approvals and regular daemon packaging | Mounting with this launcher |
| Q1, Q9 and Q10 | Device writer, 5.4a stopper and driver on each exact kernel | 10.5 Personal stop cases, held writes, attachment identity and parent loss | #554, #555 and #485; first mount Q1, Q9 and Q10 | Ordinary machine even with models |
| Q2 and L2.5 | Cache settings and direct driver | Each kernel, 10.5 adapted to repeat lookup, stat and read after change as the permitted uid; delegation tested apart | Kernel acceptance run | Ordinary machine even with models |
| Q3 and Q7 | Exact mount, mapping modes, fence, session and account-stop code | Each kernel; measure resident versus new faults after revocation and failed purge, mapping refusal and holder cleanup at session/account end | 5.4a with first mount Q3 and Q7 measurements | Ordinary machine even with models |
| Path and delegation | Exact mount step and binding | Each kernel; second uid and uid 0 by path; passed file or directory descriptor with revocation and no path/extra authority | 5.4a and 10.5, with C13/C18 binding acceptance | Ordinary machine even with models |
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

- 2026-12-29. Drafted at `569afcbd`. The
  [review record](../reviews/2026-12-29-634-personal-mount.md) gives the
  seats, each round and the findings. C45.2 needs no waiver. Kernel and
  launcher claims remain open.
- 2026-12-29. Aligned decision 4 with the reviewed 5.4a at `b020b99d`.
  Checked the old stop table, L7, sheet 15 and the launch and session rules.
  The ADR keeps launcher policy and site choices. 5.4a owns the sequence.
- Rechecked decision 4 against `50fc5c6e` and the stop page. Restored the
  fixed worker and busy-lock refusal, made namespace ownership explicit,
  and put signal delivery and inherited limits under the root-step gate.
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
