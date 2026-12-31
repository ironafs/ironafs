<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Personal mount launcher

Status: proposed (2026-12-31). Raised in issue #649.

Kind: behaviour. Class: S, because the launcher holds mount authority
through cleanup. See the [review classes](README.md#review-class-per-kind).

## 1. What this implements

| Contract | Invariant, in its words |
|---|---|
| [ADR 0020](../adr/0020-personal-read-only-mount.md#decision), 2 (Firm) | “Only a definite `ENOENT` from a checked parent proves absence.” |
| ADR 0020, 4 (Working) | “Only that parent mounts, signals its own unreaped child and ends its own mount (O24.1).” “Its fixed worker drops to the invoking user before reading settings, control or request data.” “No other local user can hold a shared or an exclusive lock on it.” |
| [ADR 0004 L3](../adr/0004-architecture-2-os-layers.md#l3-afs-never-grants-local-privilege-on-a-posix-layer), 1–3 (Firm) | “The mount is always `nosuid,nodev`.” “As a second barrier, the attribute mapping clears set-uid and set-gid bits and never presents a device node.” |
| [ADR 0004 L7](../adr/0004-architecture-2-os-layers.md#l7-linux-hosting-a-small-privileged-mount-step-an-unprivileged-daemon) (Working) | “For the personal build, one parent mounts and unmounts at the approved target. The worker drops privilege before reading settings or serving.” |
| [ADR 0004 L37.1](../adr/0004-architecture-2-os-layers.md#l37-tier-1-targets) (Working) | “Mount evidence qualifies the recorded build in its venue; rerun the applicable cases before claiming a different build”. |
| [ADR 0004 O24–O26](../adr/0004-architecture-3-operations.md#o24-least-privilege-for-every-process), O24.1 and O25.1–2 (Firm), O26.2 and .5 (Working) | “No long-lived IronAFS service or adapter runs as root or SYSTEM.” “No memory image that IronAFS controls contains a token, key or session key.” “The non-dumpable setting is verified at startup and after any transition that can reset it”. |
| [ADR 0005](../adr/0005-ironafs-os.md#2-the-closed-list), 1.2, 2, 5.6–5.7, 6–7 and [ADR 0011](../adr/0011-linux-abi-headers-before-implementation.md#decision), 1, 3–4 (Firm for the rules, Working for site rows) | “Every foreign item and every site is in this table. Anything not in it is not allowed.” “An implementation PR cannot approve its own header list.” |

[First mount](first-read-only-mount.md#54a-the-personal-mounts-stop-interface)
§5.4 point 5, §5.4a, §5.12, §10.5 and Q1, Q9–Q10 govern the stop,
refusals and kernel evidence. [ADR 0020's gates](../adr/0020-personal-read-only-mount.md#acceptance-evidence)
apply in full.

## 2. Scope

1. This is the disposable personal launcher for one anonymous model
   mount. Settings, traffic, policy fencing and mapping limits follow
   ADR 0020 decisions 1–3 and 18–22. The first mount specification owns
   service and stop. Its §5.4 owns the separate lab and model runner.
   Ordinary hosting and real traffic keep their ADR 0020 gates.
   [ADR 0020 decisions 1–4: Firm for 2–3, Working for 1 and 4]

## 3. The design in short

1. Protect both images first. The parent checks entry, policy and target,
   holds the lock, opens the device and starts the worker. The worker
   verifies the hand-off, drops privilege and reports ready. The parent
   mounts, proves the attachment, closes its device copy and releases
   service. The same parent takes the cut. Follow §5.4a for every control
   octet, priority and deadline. [ADR 0020 decision 4: Working]

## 4. Terms

1. **Fixture** means the outside owner of a disposable host and session.
   **Cut** means the end sequence in first mount §5.4a point 6.
   **Custody** means sole ownership of the spawned child's wait and
   signal handle until exit is collected. These terms name the authority
   used by the checks below. [OWN]

## 5. Specification

### 5.1 Installed entry and exec

1. Package one sudo rule for the fixed absolute parent image and the
   three positional arguments (volume, target, absolute settings
   path). Qualify `env_reset`, `NOSETENV`, the exact command match and
   root run-as profile. Refuse caller overrides of the entry state.
   The package checks the parent image before invocation.
   Both image paths are regular executables with root-owned,
   link-free components writable only by root. The package also
   fixes interpreter and library resolution before execution. The
   parent checks the fixed worker path before spawn. Fixture
   packaging holds those paths stable through exec. Use §10.5 entry.
   [ADR 0020 decision 4, Installed entry and exec: Working]
2. The parent checks count and shape, including §5.10, before use.
   It passes only those checked arguments and the numeric IDs as
   separate arguments to the fixed worker image. The worker starts
   with an empty environment and checks that argument form before
   use. The two fixed images need no role selector in caller input.
   A descriptor-bound exec would add an exec site and descriptor
   checks to the immutable package path. [OWN]

### 5.2 IDs and role

1. Accept only one ASCII decimal value in each of `SUDO_UID` and
   `SUDO_GID`, in 1–4294967294. Take them from the qualified sudo
   entry. Require all parent UIDs to be zero. Require effective
   `CAP_SYS_ADMIN` in the fixture host's user and mount
   namespaces, checked against fixture-established namespace
   identities and capability read-back. Mount refusal still fails
   the run. Test root without the effective capability and root
   in a foreign namespace. Names and read-back are subject to QL2.
   [ADR 0020 decisions 2 and 4: Firm for 2, Working for 4]
2. The worker takes the sheet 25 transition, including sheet 11 after
   each attempted setter. Read `Threads: 1` from
   `/proc/self/status` immediately before and after the transition.
   Use sheet 26, verify ambient capability absence, and set and
   read back no-new-privileges. Accept only the invoking IDs and
   empty groups. Any failure or partial drop ends before settings,
   control or requests are read and before ready. Use §10.5 role.
   [ADR 0020 decision 4, IDs and role: Working]

### 5.3 Dump control

1. In both images run sheet 11 as the first action of main, before
   the parent mask or worker descriptor checks. Verify both core
   limits are zero and dumpability reads back as zero. Keep sheet
   11's order before exec and after any reset, including a failed
   exec. Qualify the safe spawn error path and repeat the parent
   check on spawn failure. Hold the launch on the continuous proof
   required by [the #394 holds](../reviews/2026-12-14-394-a6-amendment.md#holds-and-earliest-dependent-work).
   QL3 includes the entry and reset gaps. Use §10.5 dumps.
   [ADR 0004 O25.1–2: Firm; O26.2 and .5: Working]

### 5.4 Inherited state and budgets

1. Set or verify the caller state before opening, locking or
   spawning. The installed sudo profile supplies umask `077`, a
   root-owned limit profile, no controlling terminal, normal
   scheduling and no armed timers. Use `/` as the working
   directory. The entry qualification must establish the exact
   scheduling, affinity, timer and memory settings for both
   images, including through exec. The parent verifies its limits and
   standard descriptors without opening a path. Use only the selected
   diagnostic sink. The profile stays closed if the installed entry
   cannot establish the other state against a hostile caller (QL1–QL3).
   The worker inherits only the chosen state.
   [ADR 0020 decision 4, Inherited state and budgets: Working]
2. Require unlimited soft and hard CPU limits for the parent.
   Check soft and hard address space, data, stack and descriptor
   limits against the build's root-owned qualified minima. Allow
   room for peak preflight and for abort and cleanup together.
   Reserve cleanup state before spawn and keep it through end.
   Qualify those minima under Q10 with allocation and descriptor
   pressure. Diagnostic writes take place after the cut and reap
   decision, in one bounded best-effort attempt with a qualified
   sink. An output failure makes the run fail. The fixture still
   records the two outcomes. Use §10.5 budgets. [OWN]

### 5.5 Signal mask

1. After the first dump step, block and read back the admitted
   asynchronous signals before opens or spawn. Include INT, TERM,
   HUP, QUIT, TSTP, TTIN, TTOU and the maskable timer signals.
   Qualify the full set on each target. Exclude synchronous
   faults, platform-reserved signals and signals that cannot be
   blocked. Leave SIGPIPE to §5.8's qualified write route. Keep
   the mask through cleanup and across worker
   exec. Put the worker in a separate process group at spawn.
   Observe pending stop before spawn and at §5.4a's checks. A
   stop that races spawn takes the pre-mount cut. Use §10.5 mask.
   [ADR 0020 decision 4, Signal mask: Working]

### 5.6 Dispositions and child custody

1. Select default dispositions for the three stop signals and
   SIGCHLD, with no auto-reap. Read them back before spawn. Qualify
   the remaining dispositions with the entry profile. Install no
   handler. Take stop from the three-signal set with a bounded
   synchronous wait. Cap each wait by the next due step and
   §5.4a's observation budget. Leave other signals outside the
   stop set. An interruption keeps the original deadline.
   [ADR 0005 1.2: Firm; ADR 0020 decision 4, Dispositions and child custody: Working]
2. Use one owned child handle in the parent. A collected exit
   ends signal authority. Loss of custody proof bars signalling
   and leaves reap unconfirmed. Use §5.4a for any authorized
   detach. The cut never waits for exit before detach. Safe child
   wait and kill need QL4's exclusive custody proof. A separate
   process-handle API would add acquisition and signalling sites.
   Use §10.5 custody. [OWN]

### 5.7 Parent signal exposure

1. Qualify the exact sudo relay and terminal arrangement against
   the invoking user. An invocation that could relay a fatal or
   stopping delivery outside the mask is ineligible. Verify this
   from entry to exit, including the interval before mask setup,
   a pending stop and the interval inside mount or detach.
   SIGKILL and SIGSTOP from the kernel or a permitted privileged
   sender remain outside the parent's protection. The same uid
   can also stop or kill the worker. The fixture owns recovery
   when the parent cannot run. Use §10.5 relay and QL1.
   [ADR 0020 decisions 4 and 18: Working for 4, Firm for 18]

### 5.8 Descriptor entry and hand-off

1. Require valid inherited descriptors 0–2 and qualify sudo
   `closefrom` at 3 without caller override. Use safe stdio
   inheritance for device 0, control 1 and diagnostics 2. Start
   with a nonblocking owned device and one Unix stream pair.
   The parent reads only launcher control from the worker. It reads
   no settings, device payload or network data.
   Close the worker's peer in the parent immediately after spawn.
   Keep private descriptors close-on-exec. The worker verifies
   `/proc/self/fd` contains exactly 0–2 and its own listing fd
   above 2. Close that listing before cloning stdio or dropping
   IDs. Prove the scan identifies its own listing, including with
   closed standard descriptors and under reuse. The device is
   inherited before mount. The parent closes its copy before
   serve. [ADR 0020 decision 4, Descriptor entry and hand-off: Working]
2. Use a safe `UnixStream` view of a clone of fd 1 for control,
   never buffered stdout. Follow §5.4a for mode and timeout
   changes. Prove the stream route returns closed-peer errors,
   on either end, without signal death. Require the same property
   of any diagnostic write. Qualify the fixture's nonblocking
   diagnostic sink as fixed by the entry, including refusal of a
   substituted sink. A route needing direct SIGPIPE control or a
   `MSG_NOSIGNAL` fallback fails qualification. Use §10.5 hand-off
   and QL4. [ADR 0020 decision 4, Detach scope: Working]

### 5.9 Live stdio at exit

1. The original fds 0 and 1 remain live when clones drop. Treat
   only worker exit as closing the originals. The worker starts
   no process or program and writes only control octets to fd 1.
   Verify exit closes all child copies and parent loss leaves
   the worker with EOF when it can run. Use §10.5 originals.
   [ADR 0020 decision 4, Live stdio at exit: Working]

### 5.10 Target and lock

1. Require exactly `/mnt/ironafs-personal/<uid>/<name>`, with the
   checked decimal uid and one nonempty basename. Refuse NUL,
   empty and dot components. Check unmanaged absence before
   launch and again before mount. Use the checked component
   walk of decision 2 for those paths. The worker applies
   decision 2's live fences. Use §10.5 target and admission.
   [ADR 0020 decisions 2 and 4: Firm for 2, Working for 4]
2. Acquire point 3's lock and read mountinfo before touching the
   target. Require the verified
   host namespace, private ancestry, and no attachment at or
   below the target. Walk from a checked root by descriptor with
   no links. Check each directory's owner, mode and type. Retain
   the checked empty target and its identity. Recheck mountinfo,
   namespace and path under the lock before mount. Establish
   distinct outcomes for no mount, a verified mount, and failed
   or contradictory evidence under §5.4a points 3 and 6. [ADR 0020 decision 4, Target and lock: Working]
3. The fixture preinstalls a single root-only regular lock file per
   target at `/run/ironafs-personal/<uid>/<name>`. Use the checked
   walk. Require root ownership, directory mode `0700` and a regular
   file with mode `0600` and one link. Open it and try the exclusive lock
   once, without blocking. Refuse a busy or unqualified lock
   immediately. Keep it through cleanup. The fixture keeps
   successor launches closed after an unconfirmed end until
   teardown. A lock on the visible target would require proving
   denial of locking from every accessible target alias. Use
   §10.5 lock and QL5. [OWN]

### 5.11 Options and refusal

1. Use sheet 15's personal profile. Read back `user_id`, `group_id`,
   `nosuid` and `nodev`. Require absence of `allow_other`. Check L3
   and the refusals in first mount §5.12. Do not send serve
   without verified read-back. If spawn fails, close launch
   descriptors and release the lock. Treat refusal as definite
   only if launch never entered the call or qualified evidence
   proves the call attached nothing (QL5). End the worker with no
   detach in those cases. On uncertainty use §5.4a's
   attachment rules. Use §10.5 mount, restrictions and stop.
   [ADR 0004 L3.1–3: Firm; ADR 0020 decision 4, Options and refusal: Working]

### 5.12 OS routes

1. This table lists the owner approval inputs and the proofs owed.
   The new header lists are proposed orders. QL6 validates them
   before approval. After the launcher specification is accepted,
   owner approval of new or changed rows and headers is a
   separate change with zero code. A later change implements
   approved sites in `ironafs-os` with native ABI proof. Pin and
   compare the accepted inventory as ADR 0011 points 1 and 3–4
   require. Amend ADR 0004 C5.5 and ADR 0005 to admit the
   personal parent where it needs a new site and the personal
   worker explicitly for sheets 25 and 26. Both rows need
   implementation before worker use. Keep the #394 holds.
   [ADR 0005 2 and 7: Firm; ADR 0011 1, 3–4: Firm; ADR 0020 decision 4, OS routes: Working]

| Operation | Route and ordered Linux headers for direct calls | Proof owed in addition to the common checks below |
|---|---|---|
| Boot and awake `clock_gettime`; worker entropy via `syscall(SYS_getrandom)` | Reuse rows 1 and 8. `time.h`; `errno.h`, `unistd.h`, `sys/syscall.h`. | Keep sheet clocks and typed randomness. Fail before ready on entropy error. Prove deadline, suspend and timing behavior in stop. |
| `setrlimit(RLIMIT_CORE)`, dumpability `prctl` set and get | Reuse row 11. `sys/resource.h`, `sys/prctl.h`. | Keep reset order, exact read-back and gap controls in dumps. |
| `mount` | Reuse row 15, personal profile. `sys/mount.h`. | Prove the typed option string, actual flags, denial without authority, and original shared and lab profile options. |
| `setgroups`, `setresgid`, `setresuid`, `getgroups`, `getresgid`, `getresuid`; capability `syscall` set and get | Change caller scope of rows 25 and 26. `grp.h`, `unistd.h`; `unistd.h`, `sys/syscall.h`, `linux/capability.h`. | Preserve both private A6 interfaces and sheet controls. Prove the same call and read-back order in role. |
| Checked `openat` and adoption of its returned fd | New checked-open row. `fcntl.h`, `unistd.h`, `errno.h`. | Use typed profiles with `O_CLOEXEC` and `O_NOFOLLOW`. Use `O_DIRECTORY` for walk directories, `O_PATH` for unmanaged presence leaves, `O_NONBLOCK` for device and settings input. Anchor the walk in owned directories, including a root bootstrap. Adopt only success, once. Check leaf type from the owned fd. Verify device identity for the qualified host. Only definitive absence from a checked parent passes. |
| `getrlimit` and `fcntl` read-back of descriptor flags and modes | New limits and descriptor read-back rows. `sys/resource.h`, `errno.h`; `fcntl.h`, `errno.h`. | Read the admitted limits in §5.3–§5.4 and verify standard fd validity before taking safe borrows. Check diagnostic mode and close-on-exec where required. Preserve native types, resource selectors and exact `F_GETFD` / `F_GETFL` arity. |
| `prctl(PR_SET_NO_NEW_PRIVS)`, `prctl(PR_GET_NO_NEW_PRIVS)` | New no-new-privileges row. `sys/prctl.h`, `errno.h`. | Set only 1, use typed unused zero operands, require checked success and read-back of exactly 1. |
| `sigaction`, `pthread_sigmask`, signal set operations and `sigtimedwait` | New signal row. `signal.h`, `time.h`, `pthread.h`, `errno.h`. | No handlers. Prove default/reset and exact mask read-back. Prove valid timeout and typed outcomes for delivery, expiry, interruption and errors. Verify signal threading, relay and scheduler overrun with mask, custody and relay. |
| Two-descriptor model `poll` | New device/control wait row. `poll.h`, `errno.h`. | Use two distinct borrowed roles, one wait, a checked 1–250 ms interval and the safe result checks of sheet 31 adapted to two slots. Preserve each role's readiness, error, hangup and invalid bits. Consume no bytes. Use first mount §5.4a point 7 and seams §5.7a for due work and short pauses, including the 1 ms live-call cap. |
| UDP `poll` routes | Rows 30 and 31 retain `poll.h` and existing roles. The model uses neither. | If separately admitted later, row 30 is live handed UDP only. Qualify row 31's personal control in its stop slot with every admitted role present. |
| Exact `umount2` | New detach row. `sys/mount.h`, `errno.h`. | Prove a single typed flag union, path and errno handling, and Q9–Q10 cases. |
| Wall sample, awake pause, change to `/`, argument and environment handling | Safe std wall clock, timed pause, working-directory and process APIs. | Prove clock failures and unchanged due times, bounded elapsed waits, exact worker arguments and environment. |
| Path and fd metadata, namespace identity, directory and proc listings, mountinfo, settings, device and ordinary file I/O, descriptor clone/drop, file try-lock | Safe std filesystem and fd ownership APIs. | Prove anchored identity and namespace read-back, complete bounded parsing, no target traversal through FUSE, live fence cadence, correct flag lifetime, no leaks, lock exclusion and held-write outcome. |
| Unix pair, nonblocking mode, read timeout, read/write and stdio inheritance, spawn, process group, child try-wait and kill, exit status | Safe std stream, stdio and child APIs. | Prove no mode change at the other peer, bounded I/O and deadlines, process and descriptor custody, precise failure status, and closed-peer handling. |
| Sudo entry, packaged controls and outside fixture | Qualified installed service and disposable test venue (QL1–QL5). | Prove exact privileges, signal relay, resource setup, stable paths and fixture teardown. Fixture setup and teardown supply no launcher call rights. |

2. For each direct row run ADR 0005 §5.6's C11 ABI assertions and
   native link and behaviour tests on `x86_64-unknown-linux-gnu`,
   `aarch64-unknown-linux-gnu`, `x86_64-unknown-linux-musl` and
   `aarch64-unknown-linux-musl`. Prove prototypes, constants, types,
   sizes, alignment and offsets for actual operands, including variadics and syscall
   widths. Use §6's success, failure, refusal, Miri and owned
   validator controls. Plant an unapproved site, a reordered header,
   an ABI change, and a UDP role in the model. Until proof is
   recorded the affected route is MISSING. [ADR 0005 5.6–5.7 and 6: Firm; ADR 0011 4: Firm]

### 5.13 Detach scope

1. Use only `umount2(target, MNT_FORCE | MNT_DETACH | UMOUNT_NOFOLLOW)`
   with authority under first mount §5.4a points 3 and 6.
   Confirm the recorded attachment is topmost and its checked
   ancestry is still private, without an ancestor overmount.
   For failed initial read-back take only the disposable exception
   there. Contradiction, an unproved later identity or an external
   disappearance bars a detach of that path. Check the result and
   mountinfo for confirmation within the cut budget. Report
   uncertainty if confirmation is missing. The fixture owns
   propagation. Q9 owns any later identity route. Use §10.5 detach.
   [ADR 0020 decision 4, Detach scope: Working]

## 6. Arithmetic

1. Check the decimal ID accumulation and size or duration conversions
   before use. Refuse overflow. Take the deadlines, serve timeout,
   receive caps and settings cap from first mount §5.4a and ADR 0020
   decision 1. Bounds on native path and proc inputs are build
   qualification inputs under QL2; refuse excess and truncation.
   [OWN]

## 7. Errors and failure

1. Before spawn, a failed check refuses without mount and releases
   owned resources. After spawn, apply first mount §5.4a and §5.11
   of this page for cancellation, mount refusal, uncertain attachment
   and late or unconfirmed cleanup. Report detach and reap as separate
   outcomes. The observer records caller failure and fixture end
   separately. Never resume a cut run. [ADR 0020 decisions 4, 16–18: Working for 4, Firm for 16–18]

## 8. Security

1. The caller controls its inputs and inherited state. A second user
   can try to occupy the target lock. A worker can stop in a device
   write. §§5.1–5.11 bound those inputs and authority. ADR 0020
   decision 18 gives the residuals. The outside fixture keeps the
   session until the mount and holders are gone, or discards the
   system and records failure. [ADR 0020 decisions 4 and 18: Working for 4, Firm for 18]

## 9. How the invariants are kept

| Invariant from §1 | Requirement and cases in §10.5 |
|---|---|
| Checked absence | §5.10, admission |
| Exclusive parent, privilege drop, lock | §§5.2, 5.6, 5.10, 5.13, role, custody, lock, detach |
| Flags, set-id and device mode | §5.11, mount, restrictions |
| Personal hosting and exact build | §§5.8, 5.11 and 10.5, hand-off, stop |
| Least privilege and continuous dump protection | §§5.2–5.3, role, dumps |
| Closed sites and prior approval | §5.12, inventory |

## 10. Tests

The launcher implementation supplies these cases. Venue names below
follow [first mount §10.5](first-read-only-mount.md#105-acceptance-cases).
No case here is EXECUTED.

### 10.1 Golden vectors

No new byte layout.

### 10.2 Round-trip properties

No new encoder or decoder pair.

### 10.3 Reject corpus

Behaviour refusals are in §10.5.

### 10.4 Fuzz target

No new wire decoder. Apply ADR 0005 §6 to owned foreign-result validation.

### 10.5 Acceptance cases

1. Run each plant alone on the same implementation and show the intended
   assertion turn red. M is the finite model without privilege, device
   or network. E is the native launcher in the two disposable P1 guest
   kernels in [first mount §12.1](first-read-only-mount.md#121-observed-behaviour).
   H runs the same personal build in the four L37.1 hosted venues.
   ABI runs the isolated `ironafs-os` proof build on the four Linux
   triples in §5.12, including the ADR 0005 library floors. Use the
   installed build and its fault variants at E/H. Use separate
   positive-control fixtures for collection and an unsuppressed
   closed-peer write. Shared/lab controls exercise only their existing
   option and wait profiles. [OWN]
2. Record exact binaries, build profile, flags, library and toolchain,
   kernel build, image, architecture, runner label, confinement and
   sudo version and policy. Record the specification, site approval,
   launcher, worker, driver, fixture, package and controlling gate
   revisions, test paths, and the actual mount options and detach flags. For each
   stop run keep separate observations of caller bytes/error and both
   clocks, detach identity/result and entry-to-return time, and worker
   exit/reap. Record teardown and surviving holders separately.
   Requalify changes under L37.1 and ADR 0005 §5.7.
   [ADR 0004 L37.1: Working; ADR 0005 5.7: Firm]

| Case (requirement) | Venue | Start, event and expected result | Plant that makes it fail |
|---|---|---|---|
| Entry (§5.1) | E/H | Invoke the installed entry with the valid three arguments. Only the fixed worker starts, with empty environment and the selected IDs. Malformed arguments, role substitution and an unqualified installation refuse. | Trust PATH, caller argv[0], a preserved environment or caller executable path. Substitute a link, nonregular executable, wrong owner or writable component. |
| Role (§5.2) | M/E/H, ABI | Start with the allowed sudo IDs. Observe exact role transition and single thread on both sides. No input read or ready on loss of authority or a failed check. | Use zero, overflow or malformed sudo IDs, a wrong saved ID, extra group, residual capability, unset no-new-privileges, extra thread before or after drop, or uid 0 without host mount authority. |
| Dumps (§5.3) | E/H, ABI | Run the positive collector first and recover its synthetic marker. Plant markers in launch, live and teardown buffers. In each protected image sample through entry, exec and every setter, including failures. Require both limits zero, exact dumpability, no controlled image, no disallowed tracing or device access. | Skip a limit, reset or read-back. Admit a reset policy or exec gap that permits collection or access. |
| Budgets (§5.4, §6) | E/H | Bring hostile caller state individually, then run at qualified minima under load. Normalize or refuse before opens. Hold or fill diagnostics at cut; cut and record outcomes even on file-size error. | Keep hostile cwd, umask, tty, schedule, timer or memory setup. Plant tight `RLIMIT_AS`, `RLIMIT_DATA`, `RLIMIT_STACK`, `RLIMIT_NOFILE` or finite CPU. Allocate cleanup state late or block on diagnostics. |
| Mask (§5.5) | M/E/H, ABI | Deliver terminal and timer signals before spawn, in service and at cut. Check the worker mask and group. Queue a stop before spawn and race one with spawn. No mount after stop. | Leave a terminal or timer signal unmasked, inherit the parent group, or spawn on observed stop. |
| Custody (§5.6) | M/E/H, ABI | Enter with `SIG_IGN` for SIGCHLD or a stop signal, or auto-reap set. Require corrected dispositions, stop observed, and only the owned unreaped child signalled. | Keep the ignored disposition or auto-reap. Lose reap proof and kill anyway. Wait for reap before detach. |
| Relay (§5.7) | E/H | From the invoking uid exercise sudo relay, terminal and process-group deliveries, including before mask setup. Request each permitted stop. No fatal or stopping delivery reaches the parent outside the allowed route. | Enable an unsafe relay or a terminal arrangement that exposes the parent. |
| Hand-off and originals (§§5.8–5.9) | M/E/H | Observe the exact inventory and I/O roles through ready and serve. Drop only a clone and verify originals live until exit. Exercise each closed peer and worker exit. | Missing stderr, substituted diagnostic sink, extra descriptor, leaked listing or parent peer, retained device copy, parent reading worker input, unprotected write, descendant, stray stdout or a claim that dropping a clone closed fd 0. |
| Target (§5.10) | M/E/H | Walk the qualified empty target after mountinfo. Reject an occupied, linked, dot or ambiguous target and a contradictory read-back. Leave a sibling mount alone. | Read target first, follow a link, accept a dot component or occupancy, skip a propagation check, or accept contradictory identity. |
| Lock (§5.10) | E/H | Before launch and during cleanup, try both lock modes as a distinct uid. Both fail. A competing start over either held mode refuses immediately before touching the target. Repeat with a planted setup that lets the other uid obtain either lock. Both the setup and the busy start fail. | Qualify the broken setup, touch the target before locking, block on the lock, release early, or replace the lock object. |
| Admission (§5.10) | M/E/H | Plant each unmanaged path, empty policy directory, intermediate link and boot marker without state. Check refusal before launch or mount, and fence at idle, outgoing opens, hand-off including control and callbacks, and reply. A fresh run after teardown uses fresh identity. Test daemon marker survival to reboot. | Accept an indeterminate absence, follow a link, skip one live check, retire a marker early or reuse a permit. |
| Mount (§5.11) | M/E/H, ABI | Verify exact options and read-back. Fail spawn and exec. Confirm descriptors close and no unowned child survives. Fail mount definitely. End without detach. For uncertain attachment use the stop cases. | Add `allow_other`, change either ID or flag, leak a launch fd, send serve without proof, or detach after definite refusal. |
| Restrictions (§5.11) | E/H | Present a synthetic set-uid-root executable and set-group-id bits and a device node. Verify mapping and unchanged process IDs. Isolate the mount-flag barrier with a set-id mode positive control. Run §5.12's writes, mode and flag refusals and distinguish existing versus missing names with `O_RDONLY \\| O_CREAT`. | Omit either L3 barrier or accept a prohibited write or open. |
| Inventory (§5.12) | ABI, M/E/H | Check staged approval, then exact sites and native proof. Model wait has device and control only, with separate error flags and bounded idle cost. | Approve with implementation, reorder headers, change a prototype, member type or constant, use an unapproved site or pass UDP to the model wait. |
| Detach and stop (§§5.5–5.13, §7) | M/E/H as in first mount §10.5 | Run every Personal stop row with its plant. Include stopped and already-dead workers, real held device writes, the initial read-back exception and failed later identity. Check exact detach flags, separate caller/detach/reap records, and fixture session end with every mount and holder gone. On failure discard the disposable system. | Use a wrong attachment or flag, suppress a wait failure with control, treat detach as purge, wait for reap or output, or end the fixture session with a holder live. |
| Settings and model confinement (§2) | M/E/H | Run ADR 0020's one-file and disposable-model acceptance rows, including ancestor redirect, positive reads and teardown. Keep wrong destinations and traffic roles out, even during closing. | Read as root, skip a size or permission check, omit the startup notice, bypass a tuple check or ignore fatal model failure. |

3. All rows of ADR 0020's acceptance gate table keep their exact triggers,
   suppliers, venues and revision requirements. In particular, mount
   qualification also needs regular-daemon packaging, site approval and
   the accepted stop text. The disposable matrix leaves ordinary hosts
   gated on Q1–Q3, Q7, Q9–Q10, path and delegation and L2.5. Keep ADR
   0015's admission and release gates, Q11–Q12 and the separate kept-answer
   and network gates. Acceptance of this page lifts the launcher
   specification gate alone. [ADR 0020, Acceptance evidence: Firm]

## 11. Revisit if

1. Q9 or Q10 fails. Settings needs a wider input contract. L7's
   outstanding-request crash tests prove clean restart, tier 1
   confinement blocks direct mount, or post-abort results change.
   A hosted image or label changes, a servicing date moves or
   qualification fails. Dumps revisit on a control change, marker
   leak, verified exclusion, or new reset path. Sites revisit on
   an equivalent safe interface, changed required decision, header
   or library, or a failed role, wait or personal mount proof.
   [ADR 0020 decisions 1 and 4: Working; ADR 0004 L7, L37 and O26: Working; ADR 0005 2: Working]

## 12. Sources

| Id | Kind | Source and locator | Used in |
|---|---|---|---|
| D1 | DECISION | [ADR 0020](../adr/0020-personal-read-only-mount.md), accepted 2026-12-29, decisions 1–4, 16–22, launcher duties and gates | §§1–11, 13 |
| D2 | DECISION | [ADR 0004](../adr/0004-architecture.md), accepted 2026-11-20 as amended, C5.5, L3, L7, L37.1, O24–O26 | §§1, 5, 9–11 |
| D3 | DECISION | [ADR 0005](../adr/0005-ironafs-os.md), accepted 2026-11-21 as amended, points 1.2, 2, 5.6–5.7, 6–7 and named sheets, and [ADR 0011](../adr/0011-linux-abi-headers-before-implementation.md), accepted 2026-12-14, points 1, 3–4 | §§1, 5, 10–11, 13 |
| D4 | DECISION | [First mount](first-read-only-mount.md), personal stop text and its 2026-12-31 [state tables](../reviews/2026-12-31-647-stop-state-tables.md), §§5.4, 5.4a, 5.12, 10.5, Q1, Q9–Q10; [seams](seams-and-scheduling.md#57a-the-linux-mount-owners-wait) §5.7a | §§1–11, 13 |
| E72, E74 | DOCUMENTATION | Registered v7.3 FUSE mount options and control filesystem, and UAPI `stat.h` type and set-id bits. See [register](README.md#register-of-editions). | §§5.11, 5.13, 10.5 via first mount and L3 |
| D5 | DECISION | [ADR 0001](../adr/0001-licence-and-dont-copy.md), accepted 2026-11-18, and [ADR 0007](../adr/0007-fuse-sources-not-read.md), accepted 2026-11-30, source rules | §§12–13 |

### 12.1 Observed behaviour

No new observations. P1 and FM23–FM26 keep the limits in first mount
§5.4a point 1 and §12.1. They supply test venues and controls.

## 13. Open questions

All QL items are MISSING under #649 until the follow-up qualification
records them. First mount Q1, Q9 and Q10 keep their own suppliers and
measurements.

| Question | Deciding measurement and what it blocks |
|---|---|
| QL1. Installed elevation and relay | On each exact sudo, policy, terminal and package build, trace the command match, executable and loader identity, environment and closefrom from hostile entry. Measure delivery during entry, wait and cleanup, including out-of-mask relay and parent stall. Blocks entry qualification. |
| QL2. Entry read-backs and budgets | Compare proc limits, status, namespace identities, mountinfo and fd listings with independent fixture observations. Exercise malformed, substituted, over-cap and unreadable data. Measure stack, memory and descriptor peaks, timer and scheduling state and preflight/cut under pressure. Blocks role, target and budget qualification. |
| QL3. Dump/reset gap | Test piped and file collectors, real exec and partial ID transitions, same-uid trace and device-access denial at each gap, with a working marker collector. Keep the #394 hold. Blocks protected image use. |
| QL4. Safe library hand-off and custody | Trace the exact standard library build across spawn, process-group setup, clone, mode changes, closed peer and exit under descriptor and PID churn. Include filled output, pre-spawn pending stop, parent loss and missing reap proof. Blocks hand-off, signalling and output routes. |
| QL5. Lock and attachment | Run §10.5 lock and target cases on the exact filesystems and confinement. Check both lock modes before launch, busy refusal, attachment replacement, propagation, and independent holder cleanup. Trace refused mount returns against independent attachment observations to qualify which prove no effect. Blocks root step qualification. |
| QL6. Header order and ABI | On each of the four triples, identify the ordered direct header providers with the native compiler, run prototype, type, layout and flag controls and the relevant link-and-run checks. Blocks any candidate row with an unsettled header, declaration or kernel floor. |
| First mount Q1, Q9, Q10 | Run the cited held-write, hostile path and ordinary-host identity cases and measure parent loss and every stop budget interval separately on each exact candidate. Blocks ordinary hosting even with models. |

## 14. Review

The launcher review record is pending under #649. The
[stop state tables](../reviews/2026-12-31-647-stop-state-tables.md)
record the inherited stop ordering.
