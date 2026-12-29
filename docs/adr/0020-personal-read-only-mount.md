<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0020: A personal, read-only Linux mount

Status: proposed. Class S (#634). The owner accepts by merging, with a
decision on each Firm exception below. Drafts hold 0018 and 0019.

One person runs one anonymous, foreground mount of one volume in one cell, at
an approved path they name. It is IPv4 only and starts only on an unmanaged
machine. It serves fresh reads, with no login, writes, kept answers, recovery,
management endpoint or adapter endpoint. Initially it runs only in a disposable
fixture with model servers. Ordinary machines, reachable callbacks, real-server
use and release have separate gates. This decision authorizes no real-server
run. The owner can accept or refuse each of decisions 5–22 independently. A
build that needs a refused exception stays closed until it can keep that line.

## Context

**INSPECTED at `569afcbd`.** [ADR 0004](0004-architecture.md) describes the
shared daemon. The [first mount specification](../specs/first-read-only-mount.md)
describes the single-thread read path, the separate real-server lab case and
open kernel questions. [ADR 0005](0005-ironafs-os.md), sheet 15, supplies the
direct mount boundary. [ADR 0015](0015-callback-admission.md) holds the callback
gates and [ADR 0016](0016-uncached-mount-listings-and-times.md) the uncached
listing and times rules. No new kernel behaviour is established here.

## Decision

1. **Working. Settings and scope.** Reuse the syntax and applicable schema
   checks of [config-syntax.md](../specs/config-syntax.md) and
   [config-schema.md](../specs/config-schema.md). The command line names the
   settings file, mount target and the single volume. Accept exactly one
   canonical `[cells."<cell>"]` with a nonempty `servers` list of numeric
   IPv4 location endpoints. Accept optional `protocol = "afs3"` there.
   Require `network.families = "ipv4"` and `discovery.enabled = false`.
   Refuse every other key, table outside those paths, value outside those
   restrictions, or invalid file. DNS discovery's ordinary default is on.
   Here there is no resolver, classic-file fallback, drop-in, policy reader,
   override or reload. The mount root is the named volume. Refuse crossings,
   including crossings that the real-server lab may make. Apply ADR 0016,
   including its ordinary uncached node and handle limits. Its lab-only
   crossing and kind-call records are outside this build.

   Read once under the invoking user's rights. Pin the immediate parent by
   descriptor and require it to be a directory writable only by root or
   that uid, owned by one of them. Use the descriptor-relative type precheck
   and no-follow, nonblocking open of schema 5.1, point 3. Require a regular
   file owned by root or the user and writable only by them. Take the
   authoritative type, ownership, mode and bytes from that same open file.
   Refuse indeterminate checks or extra write access, including via ACL.
   Read at most 262,144 bytes plus one to detect excess, and refuse excess
   or a failed read. Whoever controls an earlier path component can choose
   among the fixture's model location servers by redirecting the walk.
   Show the unmanaged and IPv4 choices at startup. Revisit if the file
   can select a destination beyond decision 3.

2. **Firm. Unmanaged for the whole run.** Propose fixed Linux paths for joint
   adoption by the regular daemon and this build: `/etc/ironafs/policy.d/`,
   `/var/lib/ironafs` for the regular daemon's state, and
   `/run/ironafs/boot-record` for its N11.6 marker. Require release-matched
   evidence that all regular-daemon starts use those paths and that the
   marker persists until reboot even when the daemon stops. The approved
   host setup excludes concurrent daemon activation, state creation and
   policy delivery for the life of the binding. Use the host view of those
   paths, including under mount isolation. Confirm absence by a
   descriptor-relative no-follow walk of trusted ancestors. Only a
   definite missing entry is absence. An empty policy directory, a
   symlink, an inaccessible ancestor, or an ambiguous result refuses
   start. Keep no boot record or state directory of this build's own.

   The immutable effective policy is **unmanaged**: anonymous explicitly
   allowed for this one configured cell, no token, authenticated intent,
   pin, live attestation or legacy permission, no required authenticated
   floor, and FIPS `auto` subject to O31.4 and supplier G. An unsupported
   or uncertain host mode refuses use. Use a fresh in-memory configuration
   generation and a fresh anonymous context and credential generation for
   each run, with a fresh host UUID that is discarded at exit. No
   reconnect, handle or reference inherits a prior run's identity. N7 and ADR 0015 judge every outgoing opening and hand-off,
   including failover or a moved volume, against the effective inputs then.

   Check the three absences at privileged preflight, before serving, at
   outgoing opens and hand-offs and at reply submission. Check during idle
   and pending work with a measured detection bound. The host's exclusion
   is required because a lookup and a send cannot exclude a concurrent
   installer. On appearance, change that defeats the check, or lost
   observation, withdraw the effective policy permanently for this run,
   fence sends and replies, retire the generation and close under ADR
   0015, points 2 and 4–6. A removal or repair gives no permission back.
   Detection latency, including a transient creation between checks, must
   be covered by the fixture or host exclusion proof. Without it start
   stays closed.

3. **Firm. Only fixture traffic.** The revision pins separate role-tagged
   IPv4 address and port sets for model location and model file service.
   The fixture owns both sets for the whole run. Use the existing in-process
   model transport, with no network-capable fallback or OS callback listener.
   The file can select a nonempty subset of the model location set. A location
   reply can select a file endpoint only after validating it against the
   independent model file set, including the port. Check role and exact
   tuple before opening and at every hand-off, and again in the transport.
   The only packets are the location and read-only file calls and their Rx
   control traffic, plus the permitted callback replies and their Rx
   control traffic under ADR 0015, point 6, to the fixture's file peer
   set. In particular, a callback's claimed source supplies no destination
   outside that set. Fixture loss ends the run. The protection applies
   before the first call, while idle, during retries and through closing.

   Passing the ordinary-machine gate can lift the disposable-host and
   fixture-controlled session requirements. To use an actual network, a
   separately reviewed opening must replace in-process confinement and
   model endpoint sets with a specified and tested destination boundary.
   Rows 3, 4 and 7 do only the jobs in the gate table. No gate in this ADR
   grants the real-server lab exception to the personal build.

4. **Working. Start, hand-off and end.** Revisit if the root-step or kernel
   measurements below fail. The root step and the one-thread driver
   outside tests need their own reviewed changes. The order is:

   1. The user runs the installed one-shot launcher through `sudo` with
      administrator authorization for the exact launcher and nominated
      nonzero uid and gid. The launcher uses the identity approved by that
      authorization. The fixture, and later the qualified host launcher,
      controls the mount namespace, the root-owned `/mnt/ironafs-personal`
      subtree and independent cleanup. Use trusted installed executables
      and a clean launch context. IronAFS installs no setuid helper. Root
      receives a target
      and an opaque settings path argument and does not open the settings
      file or parse server data.
   2. Before opening the device, root checks decision 2, the namespace
      identity and non-propagation, the installation and the nominated
      identity. Permit only an absolute target naming one dedicated empty
      root-owned leaf directly below the approved subtree. Walk from the
      trusted namespace root using held directory descriptors, rejecting
      links, dot components, writable or untrusted ancestors and mount
      aliases. The leaf is inaccessible before mounting. Refuse an existing
      mount, a nonempty directory and any target outside that subtree,
      including `/`, `/afs`, home directories and system, runtime, device and
      control paths. The controller excludes concurrent changes to mounts
      or protected paths there. Record the walked leaf's identity and
      verify that the target still names it at the mount boundary.
      A repeated path lookup alone is insufficient. Measure the complete
      check-to-mount and unmount paths against rename, link and namespace
      swaps. If the kernel and launcher cannot bind these operations to
      the checked target, the root step is closed.
   3. Root opens and verifies the FUSE device, keeps it close-on-exec at
      this stage, and mounts for that uid and gid under sheet 15 without
      `allow_other`. Require read-only and no-execute mount flags as well
      as L3. The root-step change supplies their OS inventory and native
      proof before use. A failure before mounting closes the device and
      stops. After the mount call root verifies the flags and records the
      mount identity with the controller before dropping privilege. The
      controller owns cleanup of that exact mount in the same namespace.
      A failed read-back or uncertain mount result takes that path too.
      The controller verifies what exists before attempting removal.
   4. The launcher clears supplementary groups, sets all real, effective
      and saved IDs to the nominated uid and gid, clears capabilities,
      sets no-new-privileges and verifies the irreversible drop. Then it
      execs the fixed serving executable with the FUSE descriptor on
      standard input. No other copy or privileged descriptor survives exec. The worker verifies its own
      rights, the provenance and type of the device and the launch
      binding before reading settings. An invocation outside a verified
      launch refuses to serve. No request is served and no transport opens
      before all checks pass. Failed drop, hand-off, exec,
      settings or INIT closes the serving copy and takes the cleanup path.
   5. Stop and loss of the fixture, policy or session first fence new
      work, retire the binding's authority and close as in decision 2.
      Apply C16 at submission, and prevent a late fetch from reaching a
      retired generation. End the worker and close its device. A
      separately authorized one-shot unmount in the same namespace
      verifies the recorded mount identity, then removes only that mount.
      Confirm the binding is gone, with no live device, request, open or
      mapping that can still use it, before the fixture ends the session
      or recycles the uid. On worker death, stop timeout, failed or
      ambiguous detach, fence the fixture from use. Enforce the external
      deadline and discard the disposable system if normal teardown
      cannot be proved. Verify that the discarded guest kernel and all
      holders are gone before releasing the fixture’s session record.
      Do not request guest logout or delete its account while the mount
      may still exist. A detach or an abort alone proves neither that
      waiters finished nor that pages are gone. Record failure and do
      not reuse the session or system. The independent host stop path,
      including failure of unmount and session or account withdrawal,
      stays closed until proved on each ordinary kernel. There is no
      replacement mount or automatic recovery.

   Compare the lab's privileged parent that waits for the child with this
   launch and a separate one-shot unmount. Choose the two short privileged
   actions because they leave no IronAFS root process waiting through
   requests, blocked I/O or idle time.

   Use one serving thread and the direct driver's single-binding
   check/write/record ordering in the first mount specification, 5.13.
   The service loop must listen for device, model work and stop while
   idle, honour finite deadlines, and service callbacks while calls are
   pending. A ready stop is applied before another send or submission. The independent stop bound must hold even if a device write
   cannot end. Refuse a second mount in the same session while there is
   any live binding or unresolved cleanup. The ordinary gate measures
   pathname denial for other uids, uid 0 included; privileged intervention
   by a host administrator stays outside O23's protection. A deliberately
   passed file descriptor is a separate test of C13 and C18.

### Firm exceptions for this build

Each quoted passage is from ADR 0004. A disposition applies only to the
personal build above. The regular daemon and the separate lab exceptions
keep their own rules.

5. **C45.1.** “**The control endpoint** is open to any local user.”
   Omit it because the foreground process has one user and no management.
   The user loses control and status commands; the command line and local
   foreground outcome take their place. Ends when a control service is needed.
6. **C45.2.** “**The adapter endpoint** is open only to adapter processes the daemon
   itself registered.” Omit it because the binding is in the core's process.
   External adapters cannot attach. Retain a core-owned one-shot registration
   and binding authority under C45.3. Ends before any separate adapter.
7. **O16.1.** “Every diagnostic surface has two projections.” Provide only
   the invoking context's foreground diagnostics. Administrators lose the
   aggregate view; shared or administrator-only data is withheld under
   O16.3–4. Ends before shared diagnostics or a second context.
8. **O19.1.** “OS policy carries a small, stable envelope that every client version
   reads: `min_client_version`, a `required` list of keys, and the mode
   directive of point 5.” This build reads none of it because it serves
   unmanaged hosts only. Sites cannot deliver a policy to this build;
   decision 2 refuses any policy source. Ends before managed hosting.
9. **O19.3.** “Either makes the
   policy **incompatible**: health is "failed" with the reason, new
   admissions are blocked and existing grants are fenced, at start and on
   reload.” Refuse the entire policy channel before inspecting the envelope.
   No minimum-version or unknown-required-key diagnosis is available;
   decision 2's refusal and fence cover both. Ends before policy reading.
10. **O19.5.** “Returning to unmanaged needs either the envelope directive
    `mode = "unmanaged"`, delivered by the managed source before the host
    is unassigned, or the audited administrator command
    `afs config unmanage`, which succeeds only when no policy source is
    present.” Use positive absence and the regular daemon's state and boot history
    checks at a fresh launch because this build has no management history
    of its own. It cannot diagnose a lost policy across its own runs; an
    observed appearance ends the run and disappearance never resumes it.
    Ends before this build can consume policy.
11. **O19.6.** “An unknown value of a known
    security key (N8, point 2) refuses the cells it applies to, and only
    those.” Reject any policy because the build cannot serve it; the
    price is loss of selective policy refusal and its diagnosis. Decision 2
    blocks every admission and fences live work. N8.2 still refuses an
    unknown security value in the settings of the sole cell. Ends before
    policy reading.
12. **O19.7.** “The daemon validates the whole policy, envelope included, as one
    unit.” Reject its presence without opening it to keep management out
    of this build. The operator loses schema and envelope diagnostics.
    The same refusal and fence apply even for empty or valid policy.
    Ends before policy reading.
13. **N8.3.** “The state directory carries a format version from the first release
    (M2a in the plan).” Keep no personal state to version because there is
    no recovery. Lose stored restrictions and continuity from this build;
    refuse any regular state directory, regardless of format. Ends before
    persistent state or release of this build.
14. **N11.6.** “The per-boot record lives in a daemon-only directory the service
    manager creates for each boot (on Linux under `/run`, as C43,
    point 4), is written before the first request is served, and its
    presence is the only evidence that an earlier instance ran in this
    boot.” The personal build provisions neither store nor marker; once fully
    ended it may start again in the same boot. This loses a record of a
    previous personal run. A regular daemon's marker always refuses the
    personal start, even with no state directory. Each personal run starts
    anonymous with no prior authenticated context or surviving binding.
    Ends before any persistent state, managed service or authenticated intent.
15. **N27.6.** “Each cell has a configuration generation,
    kept in the state directory and changed on every change of its protocol
    identifier, so `afs3`, then another identifier, then `afs3` again is
    three generations.” Use decision 2's ephemeral generation because no
    identity survives a run and the only protocol is fixed. Lose committed
    generation history and recovery; refuse regular state and protocol
    changes. Ends before a protocol change or any cross-run reuse.
16. **O9.4.** “Audit is never dropped silently.” Foreground output and the
    fixture's outcome record report observed failure, interruption or missing
    completion. With no audit store or trusted producer there are no
    guaranteed sequence gaps after a crash. This narrows O9.4 only for
    personal start and stop. Ends before a durable effect or release.
17. **O9.5.** “daemon start and stop” are among the audited operations.
    Show start, refusal and stop outcomes in foreground diagnostics for
    this transient process. These are user-controlled records without O9
    audit provenance. The controller checks for an unmatched start and
    reports failed or uncertain cleanup. Ends before other audited
    operations, durable effects or release.
18. **O23.** “The model names who the client defends against, with what, and what
    remains.” Add the residuals below for the anonymous, uncached mount.
    O23.3 requires these disclosures in the guide. Confinement and the gate table limit
    exposure. Reassess before any wider network, authority or cache use.

19. **Firm, C15.2.** “On revocation the layer asks the kernel to drop the
    file's resident pages, so the next fault reaches the daemon and fails.”
    On disposable fixtures only, skip this unproved per-file purge in
    the direct driver. Control the life of the binding and its test
    processes under decision 4. Ordinary calls and late replies are fenced.
    Resident pages and even new faults served from kernel state may still
    be readable until fixture teardown. Ends at teardown and cannot be
    used to qualify an ordinary kernel.
20. **Firm, C15.5.** “Where no such mechanism is demonstrated, the row does not qualify for
    that layer (O46, point 3) until one is.” Permit disposable tests to
    measure mappings before qualification, because there is no production
    mapping promise. Use synthetic data, one fixture user, no execution
    from the mount, and teardown of all holders. The fixture may still see
    old mapped data. Ends before an ordinary machine, where the full
    per-kernel gate or a demonstrated refusal is required.
21. **Firm, L4.2.** “When the handle's authority is revoked, the
    layer asks the kernel to drop the file's resident pages, so the next
    fault reaches the daemon and fails” is the purge obligation. Waive that
    request only on decision 19's disposable run. The fixture teardown
    replaces the per-file action and leaves the same mapped-page exposure
    until teardown. Ends before ordinary use. Shared mappings remain refused
    and their refusal needs evidence before mounting on each kernel.
22. **Firm, L4.2.** “where none
    is demonstrated, the kernel's row does not qualify for this layer
    (C15, point 5).” Permit only the unqualified disposable measurements
    in decision 20. No mapping or execution qualification follows. The
    fixture and the same per-kernel ordinary gate bound the exception;
    it ends before ordinary use.

ADR 0015, points 1–6, and ADR 0016, points 1–2, apply. C13, C16, C18, L1,
L3, the rest of C15 and L4, N7, N8.2, O24 and O25 apply. The disposable
exception relies on the fixture ordering for C18.7, with no grant or
binding carried to a successor account. C20 applies as read with ADR 0016.

## Consequences and alternatives

Unmanaged machines and IPv4 only. There is no recovery. Answers are
unauthenticated. Strangers able to reach a later exposed build can disturb
reads, and others' writes may wait for a silent client. A newer file with
additional keys can stop an older build. An earlier settings path component
can redirect selection among approved model location servers. The guide
states these and the mapping and audit limits. Reusing the shared daemon
would require its broader privilege and persistent management contracts.
Silently defaulting, restoring an older configuration or remounting on
failure would cross this build's startup and lifetime fences.

## Acceptance evidence

Record the controlling revision and show each planted fault failing its
test on the same implementation. The release and kernel gates remain closed
on missing or inconclusive evidence.

| Requirement | Test | Planted fault |
|---|---|---|
| 1, 3. Disposable model-only run; role and tuple confinement | Capture every attempted call, callback answer and control packet at idle, startup, failure and shutdown. Try wrong roles, addresses, ports, crafted replies, DNS misses and fixture loss. Compare both boundary traces. | Allow a location or callback to pick an unlisted endpoint, bypass either boundary in turn, or let the default resolver run. |
| 2. Unmanaged start and one-run policy | Plant each protected path, including an empty policy directory, marker without state, unreadable ancestor and alias. Repeat during idle, a pending call, a queued send and a held reply. Verify no resumption after removal. Start again in the same boot after verified personal teardown. | Treat an uncertain lookup as absence, ignore a live appearance, reuse an old generation, or allow a regular marker with no state. |
| 1. One settings file | Run as the user with files root alone can read, swapped types and parents, ACL or mode failures, an unapproved key and the exact size boundary. Redirect an ancestor and check the role limit. | Read as root, re-open after validation, accept one extra byte, or allow a drop-in or forbidden key. |
| 4. Root step, mount and descriptor | Observe each right and descriptor across launch and exec. Inject failure before and after every acquisition, replace a component and namespace during mount and cleanup, and test forbidden and occupied targets. Verify the flags, worker identity and bounded cleanup. | Pass the device before dropping rights, leave a copy, permit a swapped target, or unmount a different mount. |
| 4, 19–22. One binding, fence and session end | Exercise a stop amid idle or callback work, blocked writes, late replies, unclean exit, failed unmount, live mappings and a passed handle. Check release of all holders before session end. Measure path denial separately from deliberate delegation. | Submit after retirement, leave an inherited device, enable `allow_other`, or end the session on detach alone. |
| 1, 5–18. Limited service and disclosed price | Exercise fresh reads, refusal of writes and crossings, lost foreground output and silent-client states; inspect the warning, guide and exposed interfaces. | Keep an answer, add an endpoint, report success after lost cleanup, or omit a residual from the guide. |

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
| Root step and preflight | Exact mount, hand-off, teardown and host-path agreement code | Disposable Linux kernel test with outside cleanup | Root-step change, unfiled; regular daemon packaging and state owner for path agreement | A kernel mount with this launcher; model work inside the simulator may proceed within its gates |
| Q1 and bounded end | Exact device writer, separate stop process and runner | Each candidate Linux kernel, including blocked write and waiting callers at abort and exit | #554, #555 and separate-process follow-up, unfiled | Ordinary machine even with models |
| Q2 and L2.5 | Exact kernel cache settings and direct driver | Each kernel, first mount spec 10.5 on this build, both accounts; repeat lookup, stat and read after a change | Kernel acceptance run and root-step change | Ordinary machine even with models |
| Q3 and Q7 | Exact mount, mapping modes, fence, session and account-stop code | Each kernel; measure resident versus new faults after revocation and failed purge, mapping refusal and holder cleanup at session/account end | Mapping and session-end follow-up, unfiled | Ordinary machine even with models |
| Path and delegation | Exact mount step and binding | Each kernel; second uid and uid 0 by path; passed file or directory descriptor with revocation and no path/extra authority | Root-step follow-up and C13/C18 binding acceptance | Ordinary machine even with models |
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

- Proposed at `569afcbd`. Before merge, two independent strongest-tier
  reviews covering the ADR and changed decisions, a security review,
  `reuse lint` and `cargo xtask check`. Record each review and ruling here.
- Sweep covers ADR 0004's overview and four parts, ADR 0005 sheets 14–15,
  ADRs 0015–0016 and the specifications for the mount, VFS, configuration,
  state, callbacks, FUSE codec, events, IPC, DNS, keepalives, location and
  volume incarnation. The decision binds the maintainer, contributors
  and automation equally. Existing lab runs and historical evidence keep
  the scope and revisions under which they were recorded.
