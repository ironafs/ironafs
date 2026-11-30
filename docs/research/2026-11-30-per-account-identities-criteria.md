<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Separate AFS identities within one local account on Linux: decision criteria and experiment plan (2026-11-30)

**What this document is.**

- It is the second deliverable of issue #276 (tracked by #275): a class S
  design document. It turns #275's draft properties into criteria, each
  with an observation that would prove it false. It plans the experiments
  whose results the decision (stage C) needs.
- It chooses no candidate. It says what each candidate must show, and how
  an experiment could show that it does not.
- It decides nothing in an ADR, a specification or code. Those belong to
  C, to D, and to any earlier supersession an experiment would need
  (#275, "Stages"; F24).
- Status: a draft for review. It governs only after the class S design
  review, the security review and the owner's acceptance that #276
  requires (acceptance evidence 2 and 3). Until then #275's own sections
  govern.

**Where its facts come from.**

- Facts about Linux, PAGs, login paths and other filesystems come only
  from the research note,
  [per-account identities](2026-11-30-per-account-identities.md), cited as
  "note §n" with the note's own label (INSPECTED, RELAYED, INFERRED, NOT
  VERIFIED). That note is under a verification round. A fact that changes
  there changes here.
- Nothing here is MEASURED or EXECUTED. Nothing was mounted or run.
- Facts about this repository carry the labels of `docs/workflow.md` §3c.
  Unless a line says otherwise they are INSPECTED at commit 2ca2633 of
  this branch: ADR 0004 (overview and parts 1 to 4), ADR 0005, the ADR
  README, `docs/workflow.md`, and the specifications named beside each
  claim.
- A fact this document needs and the note lacks is not added. It is
  listed in section 14 as an open point.
- No source code of another AFS client, of the kernel outside
  `Documentation/` and `include/uapi`, or of libfuse's implementation was
  read (ADR 0001; specifications register, row E70).

**How to read the references.** They are stable; a later change keeps
the number and says what changed (#275, stage C).

| Prefix | Means | Section |
|---|---|---|
| ADV | an adversary | 2 |
| K | a candidate mechanism | 3 |
| R | a login or job admission route | 3 |
| T | a row of the Firm-decision trace | 4 |
| IC | a criterion ("identity criterion") | 6 |
| PR, PX, PI | a parity rule, an accepted exception, a parity item | 8 |
| M | a property of the "meant for a scope" observable | 7 |
| MIN, FO | a minimum behaviour, a forbidden outcome | 9 |
| G | a documented guarantee the race arguments use | 10 |
| EX | an experiment | 11 |
| BG | a group of experiments, one issue of stage B | 12 |
| N | a narrowing named for the owner's acceptance | 13.5 |
| OP | a point left open for the owner | 14 |

## 1. Terms

- **Scope.** A set of processes of one local account that share one AFS
  identity per cell, apart from the account's other processes. The word
  names the property, not a mechanism.
- **Default context.** The account's one context per cell under ADR 0004
  C41 point 2, as the design is today.
- **The feature.** Separate identities for one account: optional, off by
  default, enabled by the site, one mechanism (owner, 2026-11-29; #275).
- **Attested.** Stated by the operating system for a request or a
  connection (C40 point 2). **Asserted:** anything a process can set about
  itself (C40 point 2; ADR 0004, rejected alternative "PAGs emulated from
  process or group information").
- **Established.** The daemon has attested evidence, obtained for this
  request or this connection, of which scope the requester is in, or that
  it is in none and was not meant to be in one.
- **Meant for a scope.** The site's configuration says that this login or
  job runs in a scope. Section 7 defines the observable.
- **Deciding experiment.** A measurement whose result could change C's
  decision. It belongs to B. **Qualification.** Evidence that a built
  design holds on a claimed platform row. It belongs to D.

## 2. Adversaries

#275's F9 asks for the adversary each property addresses. Three are used.

| Ref | Who | In ADR 0004 O23 (Firm) today | What a criterion may claim against it |
|---|---|---|---|
| ADV-U | Another local user: a process of a different uid, not root | Yes: the row "Another local user", and "A malicious local IPC client" | Full isolation. O46 point 1 fails acceptance on any leak |
| ADV-C | The same account, careless: its own processes doing ordinary things, with no intent to cross scopes (a second shell, a job, `su`, a service manager, a script that changes its session) | Not as an adversary. O46 point 1 already fails any cross-context leak, and C18 point 2 makes two identities of one account two contexts | Separation between the account's own sessions and jobs. This is the aim (#275, P8) |
| ADV-H | The same account, hostile: a process of the account that uses every act the operating system allows one uid, to obtain another scope's credentials or data | No row. O23 says that changing who is in scope needs a superseding ADR | Nothing, unless C carries a superseding ADR for O23 and the claim is measured (P8). Section 6, IC15, fixes where an act stops being the process's own |

- The local administrator stays out of scope (O23, the row "The local
  administrator").
- **Rule (from #276).** A criterion that defends against ADV-H makes C a
  superseding ADR for O23. No criterion below does so by itself. Each
  names the adversary it addresses and its residual.
- What existing clients' PAGs withstand from ADV-H on Linux is NOT
  VERIFIED either way (note §1.1). So no parity status in section 8 may
  rest on "a PAG confines a hostile process of the same account", or on
  the opposite.

## 3. Candidate mechanisms and admission routes

A candidate answers one question: how does the daemon know, for a
request, which scope the requester is in? An admission route answers
another: how does a login or a job get into a scope? #275's F21 keeps the
two apart, and so does IC14.4.

### 3.1 Mechanisms

| Ref | Shape | The note's facts it rests on | Status in this plan |
|---|---|---|---|
| K1 | **Lookup.** The request arrives on the shared mount with a uid, gid and pid. The daemon finds a kernel-kept grouping of that pid after the request arrives | Note §2.2, §2.4 to §2.6, §2.8 | Open. Variants below |
| K2 | **Channel.** Each scope reaches the daemon through its own FUSE connection, so the connection names the scope | Note §2.1 ("A connection is not a mount"), §2.7 | Open. Variants below |
| K3 | **Registration.** A process registers on a connection it opens itself (peer credentials, or a process reference). Later filesystem requests are matched to registered processes | Note §2.9 | Open, as a way to establish membership. By the note it binds no later filesystem request by itself (INFERRED, §2.9): the match is K1's lookup, and descendants are named only if a kernel grouping is also used |
| K4 | **Extension.** The scope is read from a FUSE request extension | Note §2.1, the extensions table | **Excluded by evidence.** The two extensions are sent on create, mkdir, symlink and mknod only (INSPECTED); neither carries a session, keyring or cgroup, and neither carries anything on a lookup, an open or a read (INFERRED from the table). The codec declines both (INSPECTED, `docs/specs/fuse-codec.md` 5.4 point 3 and 5.5). No experiment is planned |
| K0 | **None.** C41 stays as it is | ADR 0004 C41 | The bounded no-go of section 9 |

**K1 variants, by grouping.**

| Ref | Grouping | Status |
|---|---|---|
| K1-cg | The cgroup: a logind session scope, a systemd scope or a scheduler's job cgroup (note §2.6) | Open |
| K1-ps | The POSIX session (note §2.4) | Open |
| K1-au | The audit session id (note §2.5) | Open |
| K1-lb | A security module's process label (note §2.8) | Open; tier-1 defaults not gathered (NOT VERIFIED, note §2.8). It needs OP-13 before any experiment |
| K1-kr | The session keyring | **Excluded by evidence** as a lookup: no operation takes a pid and returns that process's keyring (INSPECTED for the scoping, INFERRED for the absence, note §2.3). It stays only as a registration marker under K3, where the permission mask of note §2.3 decides (NOT VERIFIED) |
| K1-gl | The group list | **Excluded by evidence**: the header has no group list, the extension carries one group on creates, and setting groups needs a capability (INSPECTED, note §2.1, §2.8). ADR 0004 already rejected it, and nothing gathered contradicts that (INFERRED, note §2.8) |

**K2 variants, by who makes the namespace and the mount.**

| Ref | Who | The note's facts |
|---|---|---|
| K2-u | The account, through an unprivileged user namespace and the set-uid mount helper | Another process of the account can enter a namespace the account made, and can reach the mount through `/proc/<pid>/root`, by documentation (INFERRED from three INSPECTED rules, note §2.7; not run). Ubuntu 24.04, a tier-1 row, restricts unprivileged user namespaces by default (INSPECTED, note §2.7) |
| K2-p | A privileged step at login or job start; the namespace is owned by the initial user namespace | The account cannot enter it by the owner rule (INFERRED, note §2.7). The `/proc/<pid>/root` route still applies (INFERRED, note §2.7) |

The exclusions above rest on the note's labelled facts. They count as
"reviewed evidence" under F24 only once the note's verification round has
closed without changing them.

### 3.2 Admission routes (P10)

| Ref | Route | Source |
|---|---|---|
| R1 | IronAFS's program run by `pam_exec` | Note §3.2; ADR 0004 O36 point 3 |
| R2 | A small PAM module in Rust that hands the session to IronAFS's unprivileged agent | Note §3.2; #275, P10 |
| R3 | A per-user service that follows logind's session events; no code in the login path | Note §3.2 |
| R4 | A batch scheduler's own hook | Note §3.4 |
| R5 | A wrapper the user runs, for example a `pagsh`-compatible entry point | Note §3.2, "Routes outside the four"; #275, "PAG parity" |
| R6 | Stock modules only, configured by the site (for example `pam_namespace`, `pam_systemd`); no IronAFS code in the login path | Note §2.7, §3.1 |

A token step built into the login program itself (note §3.1) is not
IronAFS's to offer and is not a route here.

"One mechanism" (P14) limits K, not R: IC14.4 gives the definition.

## 4. Firm-decision trace, per candidate

One row for each decision #275's trace section names, and for the Working
decisions a candidate relies on or changes. Each cell says what the
candidate must show to keep the rule, or what it would change. "Keeps, to
show" means the rule can be kept as far as the note's facts go, and the
proof is owed. Nothing in this table is shown yet. Where a property and a
Firm decision seem to conflict, the Firm decision holds until superseded
(#275). K3 follows K1's column for the filesystem path and adds what its
own column says. The chosen design carries this table in C, filled in.

### 4.1 Firm decisions

| Ref | Decision | The rule, in short | K1 (lookup), and K3 on the filesystem path | K2 (channel) | K3's additions | Criteria |
|---|---|---|---|---|---|---|
| T-C2 | C2 points 1, 2 | The core decides authorisation; a layer translates | Keeps, to show: the layer presents attested facts; which scope a request has is decided in the core, never in the layer | Same | Same | IC2.1, IC9.2 |
| T-C8 | C8 points 1, 2 | A caller capability is minted for one binding and one context from the operating system's statement of the caller: for FUSE, the uid in the header. A layer cannot construct one | **Changes point 1 as written** (ruling below): the context is selected from the pid and what is read by it, not from the uid alone. Waits for a superseding ADR in C | Keeps point 1 if EX1 shows the header uid still names the account on a per-scope connection: the uid mints, and the binding is registered for one scope. If the uid reads zero or invalid there (INSPECTED that it may, note §2.1; which arrangement, NOT VERIFIED), it changes point 1 too | As K1 | IC2.4 |
| T-C8.3 | C8 point 3 | Local uid 0 has no AFS powers | Keeps, to show: a zero uid in a header is never taken as the account, nor as root's authority (INFERRED, note §2.1) | Same; this is where a zero header id on a namespaced connection lands | Same | IC3.7 |
| T-C13 | C13 | A handle carries its context, generation and rights at open; a passed descriptor keeps exactly that | Keeps, to show: a handle opened in a scope is bound to the scope's context; passing it is the one deliberate delegation | Same; and an open file on a scope's mount stays usable after it is passed (INFERRED, note §2.7) | Same | IC3.5 |
| T-C15 | C15 | What revocation guarantees by access path; two contexts mapping one node; the per-kernel gate | To show (F10): points 3 to 6 hold when the two contexts have the same uid on one mount. The kernel's caches are keyed without any notion of a scope (INFERRED, note §2.1) | To show: the same cases with one connection per scope. Kernel caches are per mount, "which may help F10 or not, unmeasured" (note, "Evidence against each candidate") | As K1 | IC8.3; EX10 |
| T-C16 | C16 | Record first; a fenced reply is never served; check at submission | Keeps, to show: a scope's end, a withdrawn membership and a withdrawn policy are revocations recorded before any event, and the submission check covers them | Same | Same | IC4.3, IC14.9 |
| T-C18 | C18 | Cache state is private to each context; nothing private crosses; an ambiguous caller operation is served per context or refused; after a restart nothing is attached without positive evidence | Keeps, to show: two scopes are two contexts under point 2; point 4's refusal is the rule for a request whose scope cannot be established (IC3.3); point 7's restart rule covers scopes | Same | Same | IC3.3, IC8.1, IC13.6 |
| T-C40 | C40 | One context id; its local parts are attested, never asserted; a token is bound to the context attested for the connection that delivered it; the daemon never reads a credential cache; the durable owner | To show: the scope is a local part of the key and is attested (point 2); the control connection's scope is attested at connect (point 4); a preference a process sets never changes the key or the binding (F14); the durable owner is unchanged | To show the same. The channel answers the filesystem path only: the control connection still needs the connecting process's scope, which is K1's or K3's question (INFERRED from note §2.7 and §2.9) | To show: registration data is attestation about the connection, and anything in the message is an assertion (point 4) | IC2.1 to IC2.3, IC6.1, IC6.2 |
| T-C42 | C42 points 4 and 7 | Sign-out or a deliberate removal ends the authorisation and a restart cannot undo it; reacquisition is a durable state per durable owner and cell | Keeps, to show: a scope's `unlog` removes that scope's token and withdraws reacquisition for its durable owner in every scope of that owner; scopes with another AFS identity are another owner and are untouched; a scope's end is not by itself a sign-out | Same | Same | IC7.1, IC7.2 |
| T-C43 | C43 | A token sender authenticates the daemon before it reads or sends a credential | Keeps, to show: every new sender (a hook, an agent, a wrapper, a scheduler step) makes the two-part check | Same | Same | IC6.3 |
| T-C45 | C45 | The control endpoint's caller is the peer the operating system reports; a binding is made only from a daemon-owned registration | Keeps, to show: no named scope in a message overrides the peer's attested context | To show: every per-scope mount is a binding from the daemon's own registration, with a one-time binding capability (point 3), whoever performs the mount call | To show: registration does not become a second way to name a caller | IC6.2, IC9.2 |
| T-L1 | L1 | A layer holds no authority: it never decides or caches an access decision, never acts on a request with no caller except through a handle or binding, never sees a token, never waits without a deadline | To show: a remembered answer to "which scope is this pid in" is not a cached access decision held by the layer; the lookup has a deadline | To show: the same for the per-scope bindings | As K1 | IC2.1, IC4.1 |
| T-L3 | L3 | Every `/afs` mount is `nosuid,nodev`; the mounting unit passes both flags itself | Keeps: one mount, as today | To show: every per-scope mount carries both flags, passed by IronAFS's own step. For K2-u the mount is made through the set-uid helper; what it enforces is not in the note (OP-12) | — | IC9.1 |
| T-L4 | L4 | No writeback cache; mapping rules; the kernel's own permission checks are never used | To show (F10): with two scopes of one uid, every write is still attributable through its handle, and the mapping gate (C15 point 5) passes for that case | To show per mount | As K1 | IC8.3; EX10 |
| T-L9 | L9 | Where reads or writes arrive with no caller and no per-open handle, a mount serves one user | Not triggered while FUSE reads and writes carry a per-open handle (C13 point 2). To show: nothing in the candidate removes that | A per-scope mount takes L9's shape by choice. To show its three points for a scope: the binding is registered for one owner uid and one scope; an operation with another uid is refused, uid 0 included; items stay bound to their generation | — | IC3.6, IC3.7 |
| T-N4 | N4 | No anonymous fallback after authenticated intent; markers per durable owner; an unreadable marker store fails closed | To show (F11): a scope with no token (new, failed `aklog`, after a restart) gets `TokenRequired` wherever point 2, 4 or 9 applies, never anonymous data and never the default context's token | Same | Same | IC3.4, IC7.3; EX14 |
| T-O9 | O9 | Audit comes only from the daemon; each event carries the local user and the AFS principal | Keeps, to show: no hook, agent or wrapper can cause an audit event; token events of a scope are audited. Adding a field to point 3's list would change a Firm text (OP-9) | Same | Same | IC13.1 |
| T-O16 | O16 | A user sees only the state of the context the request comes from; an administrator sees all | Keeps, to show: a user-level `tokens`, status or diagnostic shows the caller's attested context only. Showing a user the account's other scopes would change point 1 and needs a superseding ADR | Same | Same | IC6.5 |
| T-O19 | O19 points 1, 3, 5 (the directive's meaning), 6, 7 | The envelope; what makes a policy incompatible; the unmanage directive; whole-policy validation | Keeps, to show: the feature's setting is validated with the whole policy; the cases of IC14.3 follow these points | Same | Same | IC14.1, IC14.3, IC14.8 |
| T-O22 | O22 | The security invariants, at every setting | Keeps, to show: points 1, 3, 5, 6 and 7 with the feature on and off. What is read from `/proc`, from logind, from a hook's arguments or from the environment is untrusted input (point 7) | Same | Same | IC8.1, IC11.2, IC13.2 |
| T-O23 | O23 | Who the client defends against | Keeps while no claim is made against ADV-H. A claim against ADV-H is a superseding ADR for O23 (section 2) | Same | Same | IC15 |
| T-O24 | O24 | No long-lived IronAFS service runs as root; the exceptions are the minimal mount step and the installer | To show: the daemon reads what it needs of callers without root. Whether it can is NOT VERIFIED, file by file (note §2.2); EX2 measures it | K2-p: privileged work per login or job. To show that it is not a long-lived root service and that it stays within "the minimal mount step", or name the superseding ADR (OP-10) | — | IC9.3, IC13.3 |
| T-O25 | O25 | No secret in a dump; every process that holds credentials, or data beyond the invoking user's own, has dumps disabled from start to exit | To show for every process the design adds; for code loaded into a login program, F17 | Same | Same | IC10.5, IC13.4 |
| T-O46 | O46 | A cross-context leak fails acceptance and is never waived; the one exclusion is the uid-reuse residual; a mode is withheld where the rule cannot be shown | Keeps. A residual in scope-identifier reuse would be a second exclusion and needs O46 superseded (F7). The uid-reuse case must stay inside the existing exclusion (F8) | Same | Same | IC5.9, IC5.10, IC8.1 |
| T-0005 | ADR 0005, points 1.1, 1.2, 1.5, the closed list, 5.6, 5.7, 6 and 7 | `unsafe` only in `ironafs-os` until another binding crate's ADR is accepted; a safe public API; every site meets point 6; a new foreign item or site is accepted by the owner before its code | Any call with no safe route waits for its amendment, accepted before code (decision 7). Reading `/proc` files needs none. A process reference, or a query to the session manager through its library, would | Entering or making a namespace, and a mount made there, are new sites or a changed row 15 | A peer process reference is a new site or a changed row 13 or 14 | IC9.4; section 11.1 |

**Ruling on T-C8 (F13, F24; for the owner's acceptance, OP-1).** C8 point
1 lists what a layer presents for each operating system. For FUSE it
says "the uid in a FUSE request header". `docs/specs/vfs-contract.md`
5.3 point 1 (draft; #67) restates it and adds that a uid on a shared
binding is always accepted. This plan takes the stricter reading: a
design that selects a context on a shared binding from more than the
header uid changes what point 1 lists, and so needs a superseding ADR
for C8 point 1, with the matching change to the VFS contract (supplier:
#67, a draft specification; the contract's change itself has no issue
yet: an issue to be filed). The decision that the principle of point 1
("the operating system's own statement of the caller") is kept is not
enough, because a Firm text changes only by a superseding ADR
(`docs/adr/README.md`). No experiment in section 11 mints a capability
or runs production minting code, so no experiment waits for this. A
positive C for K1 or K3 does.

### 4.2 Working decisions a candidate relies on or changes

| Ref | Decision | The rule, in short | What a positive C changes, and how |
|---|---|---|---|
| T-C41 | C41 | Linux and macOS: every session of one uid is one context; no PAGs | Every candidate changes points 2 and 3 for Linux hosts with the feature on. C41's "Revisit if" names only a per-session marker carried with each request that a process cannot forge; the note found none (note, "Answer"). So the amendment rests on the README's other ground, "new evidence contradicts it": B's executed results. Point 4, which O22, O23, O46 and O48 cite for the uid-reuse residual, stays as it is. C18 points 2, 5 and 7 (Firm) take their reach from C41; whether an amendment may widen that reach, or a superseding ADR is needed, is OP-2 |
| T-C4 | C4 | The crates and their dependency rules | Changed only if a new binding crate is needed (for example for R2). Then C4 names it first, and it gets its own ADR (ADR 0005, Context and point 1.1) |
| T-C5 | C5 point 5 | What `ironafs-os` holds | Changed with any new kind of call (its own "Revisit if") |
| T-C7 | C7 | Three kinds of operation | Relied on. Unchanged |
| T-C14 | C14 | Suspension, resumption and revocation | Relied on for handles when a scope's token changes or the scope ends. Changed only if a scope's end needs a revocation cause point 3 does not list |
| T-C27 | C27 | Budgets are per local account | To show or amend (IC13.5): two scopes of one account share the account's budgets, which by themselves do not separate them |
| T-C42w | C42 points 1 to 3, 5, 6 | Tokens in the daemon's memory; `aklog` runs as the user | Relied on. Unchanged. A route whose hook runs as root must change identity itself to meet point 2 (INFERRED, note §3.2) |
| T-L5 | L5 | Kernel caches start off | Relied on for F10. Its "Revisit if" speaks of two-user isolation; the two-scope case is added by amendment if a setting is relaxed |
| T-L7 | L7 | One shared mount made by a small privileged unit; no set-uid helper; no edit to the host's FUSE configuration; the daemon sandboxed | K1, K3: to show the lookup works from inside the sandbox (EX2). K2: changes point 1 (more than one mount) and, for K2-u, point 2 (the set-uid helper, and `allow_other` for users is host FUSE configuration, INSPECTED, note §2.1). By amendment |
| T-O17 | O17, O18 | Layered configuration; policy locks its keys | Relied on. The setting's layer is IC14.2 |
| T-O19w | O19 points 2, 4, 8 to 10 | Unknown keys; the four states; last good policy | Kept or amended as IC14.8 says |
| T-O26 | O26 | How dumps are disabled | Relied on for IC13.4; a new process kind adds to point 2's practice |
| T-O36 | O36 | The login service; no PAM module; the aliases | R2 changes point 3. A `pagsh`-compatible command changes points 6 and 7. Both by amendment (PR9) |
| T-O37 | O37 | Packaging | Changed for any new unit, hook or package (IC14.5) |
| T-O48 | O48 point 4 | The acceptance cases | The case "two AFS identities of one account, as two contexts" does not say whether the identities are held at once or in one cell (note §7). IC8.5 requires C to state the Linux form. This plan does not choose the reading |
| T-O50 | O50 point 3 | What M2b holds | Changed if D's work enters M2b or a later phase |
| T-L37 | L37 point 1 | The tier-1 Linux rows | Relied on for venues. Unchanged |
| T-C44 | C44 (Firm) | One IPC framework; the control endpoint gains only new messages and optional fields within a major version | Keeps, to show: scope operations are additions of that kind |

## 5. Per-component inventory, per candidate (P13)

"Today" means the planned design: the daemon holds every user's tokens,
runs under its own unprivileged account in a sandbox, and keeps no secret
in a memory image it controls (C42, L7, O24, O25). None of it is built
(#275, "Today"). Every cell is a claim the candidate owes (PROPOSED), or
a question; none is shown. A cell marked "to state" is one the design
must fill in before C. The chosen design's inventory is reviewed in C.

| Component | Candidates and routes | Runs as | Privilege, and when | What it reads of other processes | Credentials and other users' data it can reach | What its compromise exposes, against today |
|---|---|---|---|---|---|---|
| `ironafsd` | all | its own account, sandboxed (L7 point 2) | none | K1, K3: for each request, the caller's grouping by pid. Never its environment or memory (IC13.2). Whether its account may read those files at all is NOT VERIFIED (note §2.2); a capability that would also open memory or the environment is added exposure that must be stated (IC13.1). K2: nothing by pid on the filesystem path | every context's tokens, as today | As today for tokens. Added: the map from processes to scopes for every account. With a capability: whatever that capability opens, to be stated |
| The privileged mount step | all; K2 changes it | root, short-lived (L7 point 1) | the mount call | none | none | K1, K3: as today. K2-p: it runs per login or job, with inputs from the login path, so its input validation is new exposure, to state |
| The `afs` command, the aliases and a scope entry point | all; R5 | the invoking user | none | none | the user's own Kerberos credentials (C42 point 2) | As today. To state: what an entry point can do when the feature is off (IC14.5: nothing) |
| The per-user login service | all; R3 | the user, in the user manager | none | to state | the user's own Kerberos credentials | It sits outside every login's scope (INFERRED, note §2.6). To state: which scope's tokens it may obtain, and under what delegation (IC11.3) |
| A program run by `pam_exec` | R1 | by default the real uid of the login program, which for a login program is root (INSPECTED and INFERRED, note §3.2) | root for its run unless it drops it | to state; the user name it is given is an assertion (INFERRED, note §3.2) | to state. It must not hold the user's password; if it handles Kerberos credentials it runs as the user for that step (C42 point 2) | New against today: IronAFS code running as root at every login. To state |
| A PAM module in Rust | R2 | inside the login program (sshd, `sudo`, `su`, the display manager), with its privilege (INFERRED, note §3.1) | that program's, for the session calls | to state | whatever the login program holds at that point: to state, with C40 point 5 | New against today: IronAFS code inside a privileged login process; its `unsafe` and panic boundary; the host's dump state is not IronAFS's to set (F17) |
| An unprivileged agent that receives a session | R2, R3 | the user, or the daemon's account: to state | none | to state | to state | To state |
| A scheduler hook | R4 | root, or the job's owner, by scheduler and hook (INSPECTED, note §3.4) | as the scheduler runs it | to state. A hook under the owner's uid is not thereby a member of the job (NOT VERIFIED, note §3.4) | the job's Kerberos credentials where the scheduler supplies them | New against today: privileged code per job where the hook runs as root |
| The site's own stock modules and scripts | R6 | root, in the login program | theirs | theirs | theirs | Not IronAFS's code. To state: what the daemon verifies of their result (IC9.2) |
| A registration helper, or the registering process itself | K3 | the user | none | none | none beyond the user's own | To state: what a forged or replayed registration obtains (IC2.2) |

Rules the inventory must meet are IC13.1 to IC13.8.

## 6. The criteria

Each of P1 to P14 is a criterion group with the same number: P3 is IC3.
IC15 to IC19 come from the findings map, the failure cases and the
parity section. For each row:

- **Adversary** is from section 2. "All" means ADV-U and ADV-C, and
  ADV-H only as IC15 allows.
- **Falsified by** is the observation that proves the criterion false. A
  criterion is never rewritten to pass after it is falsified (#275,
  stage C).
- **Stage** is the stage that owes the proof. A: settled by this
  document. B: a deciding experiment (section 11). C: the decision's
  design text and trace, checked by C's reviewers. D: qualification on
  each claimed row. Where two stages are named, the first decides and the
  second qualifies.
- **Prerequisites** name the supplier. "Spec" is a specification
  supplier; "code" is working code an observation needs. MISSING means
  needed and not available; "to be filed" means no issue exists in the
  sources read. Suppliers common to many rows are named once here:

| Short name | Supplier |
|---|---|
| test mount | Code: the test FUSE server of BG2 (section 12), experiment code. Spec: `docs/specs/fuse-codec.md` (#92, draft) |
| control endpoint | Spec: #70, and the IPC framework #62 with its blockers (`docs/specs/local-ipc.md` 13.1, `local-ipc-resources.md` 13.1). Code: the IPC implementation (#95) and the control endpoint's implementation (MISSING; an issue to be filed) |
| token path | Code: the token store, `aklog` and the markers of N4 (O50 point 3, M2b). MISSING; issues to be filed |
| Linux layer | Code: the `/dev/fuse` driver and the mount (planned as M2a-30 and M2a-31 in `docs/specs/fuse-codec.md`; no issue numbers in the sources read: to be filed) |
| policy runtime | Spec: `docs/specs/config-schema.md` (#93, draft), parts (c), (e) (planned as M2a-73; to be filed) and (f). Code: MISSING |
| VFS contract | Spec: `docs/specs/vfs-contract.md` (#67, draft) |
| venue | A disposable machine with the booted kernel of a tier-1 Linux row (L37 point 1), as section 11.1 says |

### IC1. No kernel code (P1)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC1.1 | The design needs no kernel code: none of IronAFS's own, and none it would have a site install. Kernel code means anything loaded into the kernel that the distribution's kernel package did not ship: a module, or a program loaded into the kernel at run time. This is the overview's constraint 1 ("No kernel code and no third-party driver"), which is wider than P1's "of IronAFS's own" (OP-3) | — | The design's component list, or any experiment's setup, contains such an item | C | none |
| IC1.2 | It needs no third-party driver, and no kernel feature that a tier-1 row's shipped kernel lacks or disables by default without the design saying so | — | A claimed row where the mechanism works only after a kernel feature is added or a default restriction is lifted, and the design does not name it as a deployment condition (PR3) | C; D | venue |

### IC2. Identity from attestation (P2)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC2.1 | Every input that selects the context of a request or a control connection is listed, and each is something the operating system attests for that request or connection (C8, C40 point 2). The decision is the core's (C2) | All | An input on the list that a process of the account can set for itself or for another process; or an input used and not listed | C (the list); B (EX1 to EX5 test each input) | test mount; venue |
| IC2.2 | An assertion never grants an identity. Where the design lets process-set data express a preference, the preference only chooses among contexts the operating system has already established for that process; it never changes the context key or the binding of a token to its attested connection (C40 points 3 and 4; F14) | All | A process obtains, by setting any value about itself (a variable, an argument, a named scope in a message, a marker it can create, link or copy), a context it was not attested into; or a token lands in a context other than the one attested for the connection that delivered it | C; B (EX3, EX8) | venue; code: `ironafs-os` row 13 (present, INSPECTED: `crates/ironafs-os/src/linux_peercred.rs` exists) |
| IC2.3 | Any authority other than the kernel that the design relies on (the session manager, the user's service manager, a scheduler's daemon, the PAM stack) is named, with what it attests, who can make it say something false, and why it is as trustworthy as the operating system for that statement. It is admitted only through section 4's trace | All | An authority used and not named; or a named authority that a process of the account can make state a false membership (EX3, EX4) | C; B | venue |
| IC2.4 | The real minting path is traced (F13): from the request header to the context, through `docs/specs/vfs-contract.md` 5.3 point 1, which today accepts any uid on a shared binding and finds its context from the uid alone. The design shows where the scope enters that path, and carries the superseding ADR that T-C8's ruling requires, or shows it keeps C8 point 1 as written | All | A path from header to context that the trace does not show; or a context selected from more than the header uid on a shared binding with C8 point 1 unsuperseded | C | VFS contract; its change: to be filed |

### IC3. Every request has a defined result (P3)

One rule per request class (F28). The classes are exclusive: a request
is in exactly one.

| Ref | Request class | Result | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|---|
| IC3.1 | A caller operation whose requester is established as in scope S | S's context, and no other | All | A request by a member of S served with the default context's token or state, or another scope's | B (EX9); D | test mount; venue |
| IC3.2 | With the feature on: a caller operation whose requester is positively established, for this fresh request, as in no scope and not meant to be in one | The account's default context | ADV-C | The default context given on a failed, impossible or timed-out lookup, on stale membership, on a revoked or withdrawn binding, or to a process meant for a scope; or an ordinary process on a supported path that cannot be established as in no scope (F3) | B (EX4, EX6); D | venue |
| IC3.3 | A caller operation whose requester's scope cannot be established: any case of IC14.6's list | Refused, with a contract error, before any token is used. C18 point 4 offers "serve each context its own item" or refusal; here only refusal applies, because no context has been established to own an item (F28). It is never anonymous data where IC3.4 applies | All | Such a request answered with data or metadata under any token | B (EX7, EX9); D | test mount |
| IC3.4 | A request that needs credentials after authenticated intent, where the established context holds no token: a new scope, a failed `aklog`, a scope after a daemon restart (F11) | `TokenRequired`; never anonymous data; never another context's token (N4 points 2, 4 and 9). The design states, through T-N4, when a tokenless scope counts as having authenticated intent; where N4 leaves it open, the scope is treated as holding the marker | All | Anonymous data, or data under the default context's token, returned to a process in a tokenless scope of an account that holds a marker for that cell | B (EX14, a model); D | token path, for D |
| IC3.5 | A handle operation | The handle's authority: no more than the grant at open, intersected with current rights, lost when C14 revokes it; a passed handle carries exactly that grant (C7 point 3, C13) | All | A handle that gains authority when passed to a process in another scope, or keeps it after its scope's token is removed or the scope ends | D (C13's own tests, with two scopes) | Linux layer; token path |
| IC3.6 | A binding operation | No caller; it only releases or flushes what the binding holds (C7 point 4, L1) | All | A binding operation that uses a token or changes data | D | Linux layer |
| IC3.7 | A caller operation whose header names no caller: ids not filled, zero or invalid (note §2.1) | As IC3.3. A zero uid is never taken as root's authority or as the account (C8 point 3) | All | Such a request served under any context | B (EX1 finds which requests these are; EX9 plants one); D | test mount |
| IC3.8 | Each result above is asserted by a test, and one test tells an account-level fallback apart from a scope (P3, last sentence; F12) | — | A test suite that passes when every request is refused, or when every request falls back to the default context: the two planted controls of EX9 | B (EX9) | test mount |

### IC4. No race (P4)

Section 10 gives the argument each row needs from what the operating
system documents. An experiment here is an attempt to falsify; a clean
run never closes a row alone (F5, F6).

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC4.1 | The mapping from a request to its scope cannot be confused by pid reuse, by the requester exiting during the request, by threads (the header's pid may be a thread id, note §2.1), by pid namespaces, or by a request with no caller. Every read made after the request arrives has a deadline (L1 point 7) | All | A request attributed to a process other than the one that issued it, in any run, including a forced reuse; or section 10 lacks a documented guarantee for a step the mapping depends on | A (the argument's shape, section 10); B (EX1, EX7); C (the argument, passed by the security review) | test mount; venue |
| IC4.2 | Where anything is read after the request arrives, the design argues why the answer belongs to the requester, and a test plants a wrong attribution that the mechanism must catch | All | The planted wrong attribution is served | B (EX7); D | test mount |
| IC4.3 | The design names the instant at which membership authorises a request (F6). A request is served only under a scope the requester had entered, by an authorised entry, at that instant. A membership that ends between that instant and the reply is a revocation, and C16's submission check stops the reply | ADV-C | A process changes scope while its request is outstanding and the request is served under a scope it held at no instant between issue and reply, or under one already withdrawn at submission | A (this rule); B (EX7); D | test mount |
| IC4.4 | The same holds on the control path: which scope a control connection acts on is fixed from attestation at connect, never from a number that can be reused before it is resolved (F5) | All | A token install, removal or listing that acts on a scope other than the connecting process's, after a planted reuse, an inherited connection or a passed connection | A (section 10); B (EX8); D on the real endpoint | code: `ironafs-os` row 13; control endpoint, for D |

### IC5. Membership and lifecycle (P5)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC5.1 | Which processes are in a scope is defined, including children, threads (a thread's cgroup can differ from its process's inside a threaded subtree, INSPECTED, note §2.6) and processes in other pid namespaces | All | A process whose membership the definition leaves open on a supported path | C; B (EX4) | venue |
| IC5.2 | How a process enters a scope, and with whose authority, is defined. Unauthorised entry fails. No process can put another, unrelated process into a scope | ADV-C fully. ADV-H as IC15 | A process of the account, without the authorised path, becomes a member of an existing scope, or makes another process one (EX3: a cgroup move where file permissions allow it, note §2.6; a keyring linked by serial, note §2.3; a namespace entered, note §2.7) | B (EX3, EX5); D | venue |
| IC5.3 | What crossing an operating-system identity boundary does is defined: `su`, `sudo`, a set-uid program. The note found no single documented behaviour for PAGs here (note §1.3) | ADV-U, ADV-C | A scope's credentials usable by a different uid after such a crossing unless the design says so and the parity table justifies it | C; B (EX4) | venue |
| IC5.4 | What ends a scope, and what survives its end, is defined: open handles (IC3.5), lingering services, processes that outlive a login in its old scope (INFERRED, note §2.6) | ADV-C | A token usable after its scope's defined end; or a scope that cannot end | C; D | token path |
| IC5.5 | Leaving a scope never gives the process the account's default context, unless the design explicitly allows it and the parity table justifies it (F4). The note shows each grouping can be left under conditions (note §2.3, §2.4, §2.6, §2.7) | ADV-C | A process that leaves its scope by any act the candidate's grouping allows, and is then served under the default context, where the design did not allow it | B (EX3); D | venue; test mount |
| IC5.6 | Work started on a scope's behalf through the account's own service managers (systemd user units, cron, at, an already running tmux server) has a stated disposition, in both directions: started from inside a scope, and reaching into one. User-manager work sits outside every login's scope (INFERRED, note §2.6) | ADV-C | Such work served under a scope's context, or a scope's process served under the default context through it, against the stated disposition | B (EX4); D | venue |
| IC5.7 | A login or job meant for a scope never gets the default context because its scope could not be made: IronAFS stopped, slow or crashing (F1). It runs without AFS credentials or is refused, as the site's policy says. "Without AFS credentials" means its requests fall under IC3.3 or IC3.4 | ADV-C | The observation of section 7 | B (EX6, EX12); D | venue |
| IC5.8 | Starting a process and using the default context are separate permissions | ADV-C | A design in which being able to start a process outside every scope is by itself what grants the default context to a process meant for a scope | C | none |
| IC5.9 | A scope identifier is never reused while any process could still be attributed to it, including after a missed end event (F7). A residual here would be a second exclusion from O46 point 1 and needs O46 superseded | All | A new scope receives an identifier that a live process, an open handle, a cached entry or a control connection of an earlier scope still maps to | A (section 10); B (EX11); D | venue |
| IC5.10 | An account deleted and recreated with the same uid cannot reattach an earlier scope, beyond the uid-reuse residual O46 point 1 already excludes (C40 point 8; O22 point 1; F8). The design shows that scopes add nothing to that residual: a scope ends no later than its account's context does | ADV-U | A recreated account acts in an earlier account's scope in a case the existing residual does not cover | C; D (O48 point 4's uid-reuse case, with scopes) | token path |

### IC6. Control path per scope (P6)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC6.1 | The native `afs` token commands and the aliases (O36 points 5 to 8) act on the caller's attested context: `aklog` in a scope installs there, `unlog` removes there, `tokens` lists there | ADV-C | `unlog` in one scope removes another scope's token, or not its own; `aklog` in one scope changes another's | D | control endpoint; token path |
| IC6.2 | Acting on another scope is possible only by a delegation the design defines within C40 and C45. A scope named in a command or a message never overrides the connection's attested context, unless the trace supersedes those rules | All | A command that names a scope acts on it from a connection not attested into it, with no defined delegation | C; B (EX8, the planted case) | code: `ironafs-os` row 13 |
| IC6.3 | C43 holds in full for every sender the design adds: it authenticates the daemon before it reads or sends any credential, and the daemon's instance id is bound to the checked connection | ADV-U | A hook, agent or wrapper that sends credential material to a process that took the endpoint's place | D | control endpoint |
| IC6.4 | Token commands keep working by cell name without reading `/afs` (O36 point 8), inside a scope too | — | A token command in a scope that needs a path under `/afs` | D | control endpoint |
| IC6.5 | What `tokens` and status show is defined for users and for administrators. A user-level request shows only the caller's attested context (O16 point 1, Firm): not the account's other scopes, not their existence. Anything wider needs a superseding ADR for O16. The administrator's projection shows all | ADV-C | A user-level command in one scope shows another scope's token, state or existence | C; D | control endpoint |
| IC6.6 | The design states what a control connection carries when it is held by a process other than its opener, and after its opener has exited (F5). Whatever it states, no operation on that connection acts on a scope other than the one attested at connect (C40 point 4) | All | The planted passed connection of EX8 acts on the holder's scope instead, or on the default context | A; B (EX8); D | code: `ironafs-os` row 13 |

### IC7. Reacquisition and revocation (P7)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC7.1 | Removing a scope's live token is distinct from the durable "may reacquire automatically" state, which stays per durable owner and cell (C42 point 7; N4 point 11). The design keeps that rule or changes it through the trace | ADV-C | A scope's token removal that silently changes, or fails to change, the owner's durable state against the stated rule | C; D | token path |
| IC7.2 | The effect on other scopes is stated. Scopes of the same durable owner (same account instance, cell and AFS identity) share the durable state: an `unlog` in one withdraws reacquisition for all of them, and for the default context if it has the same AFS identity. Scopes with another AFS identity are another durable owner and are untouched | ADV-C | After `unlog` in scope A and a daemon restart, an agent reinstalls A's owner's token anywhere; or a scope with another identity loses its authorisation | C; D (C42 point 7's tests, with scopes) | token path |
| IC7.3 | A restart never merges scopes and never revives a withdrawn one. Late rejoin of two scopes of one durable owner has a stated order under N4 point 5 (F11) | ADV-C | After a restart, a process of scope A is served with scope B's reinstalled token; or a scope whose `unlog` preceded the restart holds a token again without an explicit `aklog` | B (EX14, a model); D | token path, for D |
| IC7.4 | No credential persists across restarts beyond what O22 point 6 allows | ADV-U | A token, key or Kerberos credential of a scope found in anything IronAFS wrote to disk | D (O26 point 5's marker test) | token path |

### IC8. Isolation boundary (P8)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC8.1 | No cache state, grant, metadata, diagnostic or delayed reply of one scope reaches another (C18; O46 point 1). The two exceptions are the administrator's view (O16) and deliberate handle delegation (IC3.5). In every case the design supports, a cross-scope leak fails acceptance, whatever is claimed | ADV-U, ADV-C | Any byte, attribute, name, right, negative lookup, error or timing-independent diagnostic of scope A observed by a process of scope B outside the two exceptions | B (EX9, EX10); D | test mount |
| IC8.2 | What the separation protects against is stated: separation between the account's own sessions and jobs (ADV-C). Isolation from ADV-H is claimed only where it is measured, and only with O23 superseded | ADV-H | A claim, in the design, the comparison, the README or elsewhere, of isolation from a hostile process of the same account without a measurement and a superseding ADR | C | none |
| IC8.3 | The same boundary holds above the daemon (C18 point 8; F10). With two scopes of one uid: no kernel cache serves one scope what the daemon served another. The design carries the L4, L5 and C15 points 3 to 6 rows of the trace for that case, and the C15 point 5 gate includes it | ADV-C | With L5's settings, a read, a lookup, an attribute or a page fault by a process of scope B answered from what the kernel kept for scope A, without a request reaching the daemon | B (EX10); C (the rows); D (per row, F25) | test mount; venue |
| IC8.4 | While IC8.3 is not shown for a candidate, per-scope cache privacy is not claimed for it, anywhere (#276, outcome 3) | — | Such a claim | A | none |
| IC8.5 | C states the Linux form of O48 point 4's case "two AFS identities of one account, as two contexts". The texts leave open whether the identities are held at once and whether in one cell (note §7). Feature off: one account, two cells at once, and one cell one after another with nothing of the first identity reused under the second. Feature on, after a positive C: also one cell, at once, in two scopes. Which of these O48 point 4 means is the ADR process's to say; C's ADR change records it (T-O48) | ADV-C | A C outcome that leaves O48 point 4's Linux form unstated | C; D | token path |

### IC9. IronAFS's own code, no shell in the trust path (P9)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC9.1 | Where IronAFS creates, enters or ends a scope, it does so in its own Rust code through documented system interfaces. No shell, and no program found on a search path, is in the trust path | All | A shell or a path-searched program between the attested event and the daemon's record; an interface used that no primary source documents | C; D | ADR 0005 amendments, per call |
| IC9.2 | Where the operating system, or the site's stock module, creates the scope, the daemon verifies the result from what the system attests, not from what the creator reports | All | A scope recorded on a hook's or a wrapper's say-so alone | C; B (EX6) | venue |
| IC9.3 | No long-lived IronAFS process runs as root, unless O24 is superseded | ADV-U | Such a process in the inventory | C | none |
| IC9.4 | IronAFS code loaded into another privileged process is named, with that process's authority, the documented interface it is loaded through, and how its binding boundary keeps ADR 0005's Firm points (1.1, 1.2, 1.5, 6 and 7) | ADV-U | A loaded component with `unsafe` outside an accepted binding crate, or with no named panic boundary | C | ADR 0005 amendment or a new binding crate's ADR; C4 |

### IC10. Login integration, assessed before a route is chosen (P10)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC10.1 | Eligible routes use documented interfaces of the tier-1 Linux rows (L37): R1 to R6 | — | A route that needs an undocumented interface | C | none |
| IC10.2 | For each route the assessment answers six questions: what runs as root, and inside which process; what a user or another process can influence (the PAM environment is under the user's control, INSPECTED, note §3.2); the `unsafe` and panic boundary; whether it handles the user's password or Kerberos credentials (C40 point 5); best practice and past advisories for that kind of component (two found, note §3.2); how sites enable, disable and upgrade it (note §5) | ADV-U, ADV-C | A chosen route with an unanswered question | C | none |
| IC10.3 | R2's research claim stays open: nothing gathered confirms or refutes that a Rust PAM module needs `unsafe` at the PAM interface (NOT VERIFIED, note §3.2). Until it is settled at a primary source, R2 is planned as needing `unsafe`: an ADR 0005 amendment or a new binding crate admitted by C4 with its own ADR, and an amendment of O36 point 3. All are accepted before any R2 code (F16, F24) | — | R2 code written before those approvals | C | the approvals named |
| IC10.4 | A route with less code inside privileged login processes is preferred, unless another measurably gives users something it cannot. The measure is section 8's parity items and section 9's minimum | — | A choice of the heavier route with no measured item behind it | C | B's results |
| IC10.5 | The dump state of a login process that hosts IronAFS code is shown from start to exit and across privilege transitions (O25 point 2; O26 points 2 and 5; F17). A route for which it cannot be shown is withheld | ADV-U | A marker secret found in a dump of the hosting process; or a route kept with the state unproved | C (per route); D (the marker test) | Linux layer; token path |
| IC10.6 | For each supported login path, with IronAFS absent, slow or crashing: the login completes within a bound the design sets; with its scope, or without AFS credentials (IC5.7); never with the default context in place of a configured scope; and no scope is left half made or unrecoverable. Whether a hook's failure fails the login is the stack's control field, not the hook's (INSPECTED, note §3.2); the design states the control field it documents | ADV-C | A login that takes longer than the bound; a login that completes with the default context where a scope was configured; a scope that later cannot be ended or made again | B (EX12); D | venue |
| IC10.7 | For each supported job path, under the same three conditions: the job runs with its scope, runs without AFS credentials where the site's policy allows, or is refused, within a stated bound; and its cleanup is checked | ADV-C | A job that starts with the default context; a job's scope that outlives the job's defined end | B (EX12, EX13); D | venue; a scheduler (OP-7) |

### IC11. Credentials (P11)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC11.1 | The design states which credentials a scope holds and how they are obtained and renewed, separately from how a request is mapped to its scope. Credentials that need rxgk are M6 follow-ups (PX2) | — | A design in which the mapping depends on which credential a process presents | C | none |
| IC11.2 | It adds no secret on disk (C42 point 1; O22 point 6) | ADV-U | As IC7.4 | C; D | token path |
| IC11.3 | It states which process renews and reacquires a scope's tokens, whether that process is inside or outside the scope, and under what delegation, within C40 point 5: the daemon never reads a credential cache (F22). The per-user login service is outside every login's scope (INFERRED, note §2.6), so a design that renews from it shows the delegation | ADV-C | A renewing process that installs into a scope it is not attested into, with no defined delegation; a daemon that reads a credential cache | C; D | token path |

### IC12. Works with the system (P12)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC12.1 | Each path has a disposition: a scope, no scope by design, or unsupported. The paths: ssh (interactive, and with a command); console login; display-manager login; `su`; `sudo`; tmux and screen; cron and at; systemd user units; rootful containers and rootless containers using the host's `/afs`; at least one batch scheduler | ADV-C | A path with no disposition; or behaviour on a path that differs from its disposition | C; B (EX4, EX13); D | venue |
| IC12.2 | Where the mechanism depends on a path's behaviour, that behaviour is measured on a claimed row, not read from documentation alone | — | A disposition that rests only on an INFERRED or NOT VERIFIED fact of the note | B (EX4); D | venue |
| IC12.3 | An unsupported path keeps IC17's floor | All | IC17's observation | D | — |

### IC13. Userland trust and blast radius (P13)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC13.1 | The design states what a compromise of each component exposes, against today's design, and adds no wider exposure without saying so (section 5). A capability or permission given to the daemon is exposure, whatever the daemon is written to read | ADV-U | Exposure found that the inventory does not state | C (A's security review reads section 5; C's reads the chosen design's) | none |
| IC13.2 | It reads no more of other users' processes than the mechanism needs, and never their environment or memory. The daemon's sandbox stays in force (L7 point 2) | ADV-U | A read of another process's environment or memory; a sandbox setting removed for the mechanism without an L7 amendment | C; B (EX2 shows what can be read, and from where); D | venue |
| IC13.3 | The privileged work per login or job, if any, is stated | — | Privileged work found that is not stated | C | none |
| IC13.4 | Every new process in O25's scope (one that holds credentials, or handles data beyond the invoking user's own) keeps O25 | ADV-U | O26 point 5's marker found in a dump of such a process | D | token path |
| IC13.5 | One scope's load cannot starve another scope's requests, including two scopes of one account, whose shared per-account budgets (C27) do not by themselves separate them. The design shows the bound or amends C27 | ADV-C | One scope at its limits; a request of another scope of the same account then misses its deadline or is refused for lack of a budget | C; D | Linux layer |
| IC13.6 | After a daemon restart no scope is rebuilt from what a user claims. Membership is established again from attestation; until then IC3.3 applies (C18 point 7) | All | After a restart, a process is served under a scope on the strength of a value it supplies | B (EX6, daemon-down cases); D | venue |
| IC13.7 | The number of scopes per account and per host has a stated bound, and reaching it fails closed: no new scope, never the default context instead (IC5.7). One account cannot exhaust the per-host bound (F23). Host limits enter the bound: the default limit of 1000 FUSE mounts per user, for K2 (INSPECTED, note §5) | ADV-C, ADV-U | An account at its bound receives the default context for a process meant for a scope; one account's scopes prevent another account from making one | C; D | Linux layer |
| IC13.8 | The design carries the per-component inventory of section 5, filled in. Each candidate's is reviewed by A's security review; the chosen design's by C; its runtime claims are measured in D, or in B where they decide between candidates | — | A component missing from the inventory | A; C; D | none |

### IC14. Optional, off by default, one mechanism (P14)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC14.1 | The feature is enabled by administrator policy, per host, through O17's layers and policy locks and the configuration schema, with O19's validation wherever the setting comes from OS policy. A user cannot enable it where the site has not | ADV-C | A user-writable source that turns it on; a lower layer that overrides a policy value | C; D | policy runtime |
| IC14.2 | The design states whether enabling needs managed policy (the policy directory, O17 point 4) or may also come from a local administrator's configuration file, and why. The PAG controls found are per entry point, and no per-host switch was found (note §5); how a per-host policy relates to per-entry-point enabling (a PAM entry, a scheduler setting) is stated | — | A host where the feature's state cannot be read from `afs config show --effective --origin` (O17 point 3) | C | policy runtime |
| IC14.3 | The feature's state is defined for every policy case (F15), in the table under this one. "Unmanaged" is not "disabled" | ADV-C | A case whose observed state differs from the table as C fills it in | C; D | policy runtime |
| IC14.4 | **One mechanism (F21).** One rule decides which scope a request has: one K. Several admission routes (R) may feed that one rule. A variant that needs a kernel feature some claimed rows lack is a second mode: on such a row the feature is withheld (O46 point 3), not served by another K | — | Two hosts, or two paths on one host, where the scope of a request is decided by different rules | A (definition); C | none |
| IC14.5 | While the feature is off, nothing of the mechanism is active, reachable or privileged: no hook in the login path, no entry point a user can call, no extra privileged work, no reads of other processes. The default per-account behaviour is exactly the design without the feature. The design states whether the mechanism is absent or inert; inert means its files may be present, with no entry point a user can reach, no active hook and no privilege. Installing the ordinary aliases never puts a scope entry point on such a host (PR9) | All | On a host with the feature off: a hook that runs, an entry point that answers, a read of another process, a privileged step that would not exist without the feature, or any difference in behaviour from a build without the feature | C; D | Linux layer; policy runtime |
| IC14.6 | With the feature on, the default mode differs in two stated ways only. **First, the refused requests:** the design lists every condition under which IC3.3 refuses, and the list is closed. It includes at least: the lookup failed, was refused or timed out; the caller is hidden or not dumpable (note §2.2); the header names no caller (IC3.7); membership is stale, revoked or withdrawn; the process is meant for a scope that could not be made (IC5.7); the scope bound is reached (IC13.7). The design shows that on every supported path an ordinary process in no scope can be established as such (F3). **Second, shared state:** the design lists the state it deliberately shares across an owner's contexts and its effects, for example C42 point 7's per-owner reacquisition state (IC7.2). Everything else is as with the feature off | ADV-C | A refusal under a condition not on the list; an ordinary process on a supported path that is refused; shared state not on the list | B (EX4, EX6); C; D | venue |
| IC14.7 | Enabling the feature never weakens the default mode | All | A request served with the feature on that the same host with the feature off would have refused, outside scopes | C; D | Linux layer |
| IC14.8 | The outcomes are defined for: enabling; an explicit withdrawal (a policy that turns the feature off, or O19's explicit return to unmanaged); an interrupted or failed transition; and a policy source that disappears, which O19 treats as unreadable: the client keeps the last good policy it verified, or, with none, fails as O19 sets out. The unreadable-state and last-good rules are Working and are kept or amended; the directive's meaning (O19 point 5) is Firm | ADV-C | A transition that ends in a state the design does not define; a disappeared source treated as "disabled" | C; D | policy runtime |
| IC14.9 | After an explicit withdrawal the feature's authority stops being usable: grants, handles and requests in flight made under it, even if removing its files is incomplete (C16) | All | A reply written, or a handle operation served, under a scope's authority after the withdrawal was recorded and applied at the binding | D | Linux layer; policy runtime |
| IC14.10 | The documentation states what enabling costs and what it protects, including the adversary (IC8.2) | — | Documentation that claims more than IC8.2 allows | D | none |

**IC14.3's cases.** The states are the design's to choose within O19;
C fills in the last column. A blank cell there fails IC14.3.

| Case | What O19 fixes (INSPECTED) | The design states |
|---|---|---|
| Unmanaged; no local file sets the key | Defaults and local files apply (point 4) | Off (the default) |
| Unmanaged; a local administrator's file enables it | The same | On or refused, per IC14.2 |
| Valid policy enables it | The key is locked (O17 point 2) | On |
| Valid policy disables it; a local file enables it | The key is locked | Off |
| Valid policy is silent on it; a local file enables it | Not locked | Per IC14.2 |
| Policy is incompatible (points 3 and 7), with a valid cached copy | Never falls back to an older copy; new admissions blocked, existing grants fenced | The feature's authority is fenced with everything else |
| Policy unreadable; a last good policy exists | The last good policy applies; "degraded" (point 4; Working) | The feature's state is the last good one |
| Policy unreadable; none | Does not mount; on reload, blocks admissions and fences grants (points 4 and 9; Working) | Fenced |
| Explicit return to unmanaged (point 5) | Defaults and local files apply again | Off unless a local file enables it and IC14.2 allows that; IC14.9 for authority already given |
| Policy and state directory both lost (point 10) | Starts as unmanaged | As the first two rows |
| The effective setting changes while scopes exist | — | Existing grants and fresh admissions, each stated (F15) |
| An older client that does not know the key | Ignores and reports it, unless the key is in `required` (points 2 and 3) | Whether the documentation tells sites to list the key in `required` |

### IC15. Where an act stops being the process's own (F31, F9)

Fixed here, before any experiment.

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC15.1 | **The process's own act.** A process that gives up its own scope, starts a child outside it, or passes on a handle or a connection it holds, acts for itself. None of these is a leak, and none may give it or its child the default context except as IC5.5 allows. Creating a scope through the authorised path is not a failure (#275, failure cases) | ADV-C | A test or a review that records one of these acts as a leak; or a design that gives the default context after one of them outside IC5.5 | A | none |
| IC15.2 | **A leak, whoever causes it.** Anything the daemon serves to a process under a scope that the process did not enter by the authorised path is a cross-context leak, and O46 point 1 fails it. That includes a process that forged membership, was moved in by another, entered a namespace it did not start in, reached a scope's mount by a path through another process's root (note §2.7), or presented a marker it linked or copied (note §2.3) | ADV-C, and ADV-H for these acts | Any such request served under the scope | A (the rule); B (EX3, EX5 show which acts each candidate's grouping allows); D | venue; test mount |
| IC15.3 | **Outside the daemon's reach.** What one uid may do to another of its processes without any request reaching IronAFS (attach a debugger where the host's policy allows, read its memory, signal it) is not something the daemon can attest or prevent. Linux's rule for one uid varies with host policy (INSPECTED, note §1.1). A design makes no claim against these acts. A design that does claim confinement against them supersedes O23 and proves the claim by measurement | ADV-H | A claim of confinement without both | A (the rule); C | none |
| IC15.4 | A candidate for which IC15.2's acts are permitted by documentation and confirmed by B, with no attested way for the daemon to tell the authorised member from the other process, fails IC5.2 and IC2.1 for the cases it supports. It is then excluded, or its supported cases are narrowed with the owner's acceptance (PR3) | ADV-H | A candidate kept in C with such an act confirmed by B, and neither excluded nor narrowed with a recorded acceptance | B; C | venue |

### IC16. Evidence rules (F16, F19, F24, F25, F29)

| Ref | Criterion | Falsified by | Stage |
|---|---|---|---|
| IC16.1 | Every experiment complies with the decisions in force. One whose code would need a rule changed waits for every approval that applies, accepted by the owner before its code (section 11.1) | Experiment code that contains a foreign call, an `unsafe` block or a changed Firm behaviour before its approval | B |
| IC16.2 | Each experiment's code and results get the review seats of everything it touches, counting design authorship; each result is tied to the revisions measured; C uses a result only after those reviews close (section 11.2) | A result cited in C without a closed review, or without its revisions | B; C |
| IC16.3 | A deciding experiment is in B; a qualification test is in D. The C15 cases, and every claimed Linux row, need their own booted venue in D (F25; O48 point 5) | A deciding experiment placed in D, or a qualification test in B | A; D |

### IC17. The floor for unsupported cases (F30)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC17.1 | On a path, platform row or configuration the design does not support, with the feature on: no process gets a scope's context; a process there is served exactly as IC3.2 or IC3.3 says; no hook blocks or fails a login or a job beyond IC10.6's bound; every Firm decision holds; and `afs status` or the documentation says the path is unsupported. A row where the floor cannot be shown has the feature withheld (O46 point 3) | All | On an unsupported path: a scope's token used, a login blocked beyond the bound, or the default context given to a process meant for a scope | D | Linux layer |

### IC18. What a valid no-go must show (F20)

In section 9.

### IC19. Claims (failure case 7; #276, outcome 3)

| Ref | Criterion | Falsified by | Stage |
|---|---|---|---|
| IC19.1 | No claim of PAG-equivalent isolation, in the README, the website, the comparison or anywhere else, goes beyond what is measured. "Matched", "exceeded" and any gain need measured evidence. Nothing is published before C | Such a claim; or publication before C | A (the comparison's review); C; D |

## 7. The observable for "meant for a scope" (F1)

**The problem.** A job or login the site configured for a scope starts
while IronAFS is down, slow or crashing. Its scope is not made. Later the
daemon serves it. Under C41 as it stands, its uid alone gives it the
account's default token. That is the failure F1 names.

**What the design must name: an observable M**, for every supported path
that a site can configure for a scope. M must have all of these
properties. They are requirements, not a mechanism.

| Ref | Property of M | Why |
|---|---|---|
| M1 | It is set by the path's own configured machinery (the login stack, the scheduler, the service manager), under the site's configuration, not by IronAFS's daemon and not by the process itself | It must exist when IronAFS is down. A value the process sets is an assertion (C40 point 2) |
| M2 | It exists before the first process of the login or job can issue a request under `/afs` | Otherwise there is a window with no M |
| M3 | The daemon can read it, from attestation, for a process that started while the daemon was down | The daemon was not there to see the start |
| M4 | Every descendant has it, unless it leaves by an act IC5.5 covers | Jobs fork |
| M5 | A process of the account cannot remove it from itself and thereby be established as "in no scope and not meant to be in one" (IC3.2). Against ADV-C this is required. Against ADV-H it is claimed only as IC15 allows | Otherwise leaving M is the way to the default context (F4) |
| M6 | Its absence is positive: on every supported path an ordinary process, not meant for any scope, can be told apart from a process whose M could not be read | Otherwise IC3.2 can never be met and every process is refused (F3) |

Examples of what a site already has, from the note, as illustrations
only: the site's PAM configuration for a service; the scheduler's own
job grouping, which on most systems is a kernel grouping the scheduler
made (INFERRED, note §3.4); the session class and scope `pam_systemd`
registers (INSPECTED, note §2.6). The note also records limits: some
session classes start no user manager and one registers no session
(INSPECTED, note §2.6); a listener outside the login path is not known
to learn of a session before its first process can touch `/afs`
(INFERRED that it does not; NOT VERIFIED; note §3.2).

**The falsifying observation (IC5.7, IC3.2).** On a claimed row, with
the feature on and a path configured for a scope:

1. stop IronAFS; start a login or job on that path; start IronAFS;
2. let the default context of that account hold a token for a cell;
3. from the login or job, read a file only that token may read.

The read succeeds: the criterion is falsified. The same with IronAFS
slow (the hook's bound passes) and with IronAFS crashing during the
scope's making. A control: an ordinary process of the account, on a path
not configured for a scope, reads the same file and succeeds (M6); a run
in which that control is refused does not pass either.

**Stages.** B decides whether an M with M1 to M6 exists for each
candidate and route (EX6, EX12), by OS-level measurement with a stub in
place of IronAFS. D runs the observation above on the built design, on
each claimed row.

**If no M exists for a path,** the path is unsupported for scopes, and
IC17's floor applies. If none exists for any path that the minimum of
section 9 needs, that is evidence for a bounded no-go.

## 8. Parity with PAGs

These rules govern once A closes. They carry #275's "PAG parity"
section over; the mapping is in section 13.

### 8.1 Rules

| Ref | Rule |
|---|---|
| PR1 | The design lists what PAGs give users and marks each item **matched**, **exceeded**, **knowingly missing** or **open**, with its reason |
| PR2 | The reference behaviour for each item is the public user documentation of the clients in wide use, as the research note records it. A reliance not documented there is marked inferred. Nothing is taken from another client's source (ADR 0001) |
| PR3 | An item may be marked knowingly missing only where the note, B or D shows that meeting it would weaken a Firm guarantee or needs kernel code, or as a deployment or compatibility limit the owner accepts, with its evidence and reason (for example: managed shells and batch jobs first, other login paths a named follow-up) |
| PR4 | Every security criterion of section 6 holds for every case the design supports. Parity never buys an exception to one |
| PR5 | An item whose feasibility is unknown is marked open. The decision says whether it blocks acceptance, or is a named, bounded follow-up that weakens no security criterion |
| PR6 | The design also weighs where IronAFS could do better than PAGs: scopes that cannot be lost by accident; a lifecycle tied to the system's own sessions and jobs; per-scope cache privacy (only once IC8.3 is shown, IC8.4); a record of which identity was used (O9) |
| PR7 | Compatibility is part of parity: what users of the alias commands expect, and whether a `pagsh`-compatible entry point is offered and what it maps to |
| PR8 | `pagsh` is named only as a user-facing command, from its public user documentation (owner, 2026-11-29) |
| PR9 | Offering it is a design decision. O36 points 6 and 7 cover only `fs`, `tokens`, `aklog` and `unlog`, so adding it changes O36 (Working) by amendment. However it is delivered, installing the ordinary aliases never puts a scope entry point on a host where the feature is off (IC14.5) |
| PR10 | "Matched" and "exceeded" need measured evidence (#276, outcome 3). Until then an item is "open", with the stage that owes the evidence. A's criteria therefore carry no item as matched or exceeded |
| PR11 | No status rests on what a PAG withstands from a hostile process of the same account: that is NOT VERIFIED either way (note §1.1; section 2) |

### 8.2 Accepted exceptions

| Ref | Exception | Accepted by |
|---|---|---|
| PX1 | macOS is out of scope: FSKit's request carries no session or pid (INSPECTED and INFERRED, note §6). A route found later is an M4 follow-up | #275, "Stages" |
| PX2 | Credentials that need rxgk are M6 follow-ups | #275 |
| PX3 | Write-path cases are M3 follow-ups | #275 |
| PX4 | The feature is optional, off by default, enabled by the site, one mechanism | Owner, 2026-11-29 |
| PX5 | A deployment or compatibility limit may be accepted by the owner with evidence and a reason | Owner, 2026-11-29 |

No other exception is accepted. Section 14 lists the ones this document
asks the owner to consider.

### 8.3 Items

The reference is what the note records; its label is the note's. Every
status is **open**: nothing is measured. "Owed by" is the stage whose
evidence can change it.

| Ref | What PAGs give, as documented | Note | Status | Owed by | Criteria that bound it |
|---|---|---|---|---|---|
| PI1 | Children inherit the scope | §1.3, INSPECTED | open | B (EX4), D | IC5.1 |
| PI2 | A user starts one without privilege (`pagsh`) | §1.3, INSPECTED | open | C (R5; PR9), D | IC5.2, IC14.5 |
| PI3 | A second identity in the same cell needs a second scope; one token per cell in each | §1.3, INSPECTED | open | B (EX9), D | IC3.1 |
| PI4 | No process, root included, can be moved into an existing one | §1.3, RELAYED | open | B (EX3, EX5) | IC5.2, IC15.2 |
| PI5 | `tokens` shows, and `unlog` discards, only the scope's own (documented for one client; the other's pages are silent) | §1.3, INSPECTED and INFERRED | open | D | IC6.1, IC6.5 |
| PI6 | Each login of one account is kept apart | §1.4, INSPECTED | open | B (EX4, EX12), D | IC12.1 |
| PI7 | An administrator's second identity by a deliberate act: start a scope, authenticate, work, discard, leave | §1.4, INSPECTED at two sites | open | B, D | section 9, minimum 1 |
| PI8 | Per-job credentials in a batch system (a PAG per job is documented for two schedulers; for others the pages do not say) | §1.4, §3.4, INSPECTED | open | B (EX13), D | section 9, minimum 2 |
| PI9 | A background job that outlives logout keeps its tokens | §1.4, INSPECTED | open | C, D | IC5.4 |
| PI10 | A service with its own identity, apart from other processes of its uid | §1.4, INSPECTED | open | C, D | IC5.6, IC12.1 |
| PI11 | The scope survives `su`, `sudo` and set-uid programs: no single documented behaviour | §1.3, mixed | open | B (EX4), C | IC5.3 |
| PI12 | End of life: by token expiry plus two hours, at the last process's exit, or at session close, by client and layer | §1.3, INSPECTED | open | C, D | IC5.4 |
| PI13 | A service acting for several users installs the right token before each operation | §1.4, RELAYED; NOT VERIFIED beyond the posts | open | C | IC6.2 |
| PI14 | Containers each with their own tokens (a report that they were shared, and a view that they should not be) | §1.4, RELAYED | open | B (EX4), C | IC12.1 |
| PI15 | Scheduled jobs (cron, at) get credentials by a keytab and a wrapper | §1.4, INSPECTED | open | C | IC5.6 |

Where IronAFS may do better (PR6), each **open** and owed to B and D:
user-manager services, which PAGs are reported not to reach (RELAYED,
note §1.5); a scope that is not lost by a change the user did not mean
(for current Linux clients such loss is NOT VERIFIED, note §1.3); a
lifecycle from the system's own sessions and jobs; an audit record of
the identity used (O9); per-scope cache privacy (IC8.4).

## 9. Success, forbidden outcomes, no-go and undecided

### 9.1 The minimum positive behaviour

By default, both of these, on every Linux row where the mode is claimed.
A lesser minimum needs evidence and the owner's acceptance before B
starts (#275, stage C).

| Ref | Behaviour | Shown by |
|---|---|---|
| MIN1 | **An administrator's second identity.** A user whose account holds a token for a cell starts a scope by a deliberate act, obtains a second AFS identity for the same cell in it, and uses both at once through `/afs`: each identity is allowed what its own rights allow and denied what they deny. Ending the scope ends the second identity's use. The first identity is untouched throughout | B: EX9 with EX3 to EX5 for the candidate. D: the same through a test cell, with real identities |
| MIN2 | **Per-job credentials for a supported batch scheduler.** Two jobs of one account run at once on one host with different AFS identities for one cell; each uses its own. A job's scope ends with the job. A job started while IronAFS was down never gets the account's default context (section 7) | B: EX13 with EX6 and EX12. D: the same through a test cell |

Every criterion of section 6 holds for both, at the stage that owes it.

### 9.2 Forbidden outcomes

Any one of these fails acceptance. None is recorded as a limitation.

| Ref | Outcome | Criteria |
|---|---|---|
| FO1 | A request served with another scope's token or state, in any test, including a forced pid-reuse race | IC3.1, IC4.1, IC8.1 |
| FO2 | A process entering a scope without authorisation, forging membership, or bypassing attribution or revocation to obtain credentials | IC5.2, IC15.2, IC2.2 |
| FO3 | A design that needs kernel code, or changes a Firm decision without a superseding ADR | IC1.1, section 4 |
| FO4 | A request sent anonymously after authenticated intent | IC3.4 |
| FO5 | A handle that gains authority by delegation, or keeps it after C14 revokes it | IC3.5 |
| FO6 | `unlog` in one scope removing another scope's token, or not its own | IC6.1 |
| FO7 | A restart that merges scopes or revives a withdrawn one | IC7.3, IC13.6 |
| FO8 | A login blocked beyond the design's bound, or a scope left half made, because IronAFS was stopped, slow or crashing | IC10.6 |
| FO9 | A login or job meant for a scope served with the account's default context | IC5.7, section 7 |
| FO10 | A claim of PAG-equivalent isolation beyond what is measured | IC19.1 |
| FO11 | Any part of the mechanism active, reachable or privileged while the feature is off; a user enabling it where the site has not; authority still usable after the policy withdraws it; the default mode behaving differently because the feature exists | IC14.1, IC14.5, IC14.7, IC14.9 |
| FO12 | An experiment run before every approval its code needs | IC16.1 |

### 9.3 What a valid no-go must show (IC18; F20)

A bounded no-go is valid only if it does all of these.

| Ref | Requirement |
|---|---|
| IC18.1 | It names the routes, platform rows and properties it excludes: by K and variant, by R, by L37 row, and by criterion |
| IC18.2 | For each, it gives one of three grounds, and says which: **contradiction** (reviewed evidence, from a primary source or measured, shows a criterion cannot hold for that candidate); **an owner's cost decision** (a route works, and the owner decides, with the evidence recorded, that its deployment cost is not worth it); never **missing measurement** alone |
| IC18.3 | It is bounded: it says nothing about a candidate, row or property its evidence does not reach, and it names what new evidence would reopen it (a kernel or FUSE protocol change, a new documented interface, a C41 "Revisit if" trigger) |
| IC18.4 | It keeps every executed result, and gives each experiment that did not run its own reasoned disposition ("not run", with why it was no longer needed) |
| IC18.5 | It leaves one named open issue holding the reopening trigger, and lands the comparison as the user-facing explanation (#276, outcome 3) |

**Falsified by:** a no-go that excludes a candidate on a NOT VERIFIED
fact; that covers a row or route with no evidence; or that presents a
missing measurement as a contradiction.

Evidence in hand today reaches only this far: K4, K1-kr as a lookup and
K1-gl are excluded on the note's facts (section 3). No other candidate is
excluded.

### 9.4 What leaves the question undecided

C is **undecided**, not a no-go, when a measurement the decision still
needs cannot be obtained, and reviewed evidence does not already support
a bounded no-go. It then names the missing result, what would settle it
and who supplies it. Cases this plan can already see:

- a "result: C" row for the candidate that would be chosen has no
  executed result, because its venue or supplier does not exist (for
  example no installable scheduler for EX13, OP-7);
- section 10's argument needs a guarantee that no primary source states,
  for every candidate still open; a clean experiment cannot stand in for
  it (F5, F6);
- the two required review families are not available (`docs/workflow.md`
  §2, the stop rule).

Whether waiting for an unbuilt supplier has become "cannot be obtained"
is the owner's decision, recorded (#275).

## 10. The race and reuse properties: the argument from documented guarantees (F5, F6, F7)

Each property needs an argument from what the operating system documents
as guaranteed. The facts below are the note's, with its labels. The
controller checks each at its primary source before a design relies on
it (`docs/workflow.md` §2); the note's "Checked" section records that,
and it is pending. Each experiment is an attempt to falsify the argument.
A clean run never closes a row alone.

### 10.1 What is documented

| Ref | Fact | Label and place |
|---|---|---|
| G1 | A pidfd is a stable reference to one process and cannot be confused by later reuse | INSPECTED, note §2.2 |
| G2 | `pidfd_open` takes a number, and promises no protection against reuse except for a caller's own unreaped child | INSPECTED, note §2.2 |
| G3 | An open descriptor for `/proc/<pid>` never acts on a later process with the same number; opening by number has the race | INSPECTED, note §2.2 |
| G4 | libsystemd's lookup by pidfd is free of the recycling race inside the lookup; its socket forms are documented as not for authorisation | INSPECTED, note §2.6 |
| G5 | Peer credentials on a socket are those at connect; a connected socket can be passed to another process | INSPECTED, note §2.9 |
| G6 | A socket option returns a pidfd for the peer, in the public header from v6.5. Its semantics were read only in a documentation patch under review | INSPECTED for the header; RELAYED for the semantics; note §2.9 |
| G7 | A FUSE connection lasts until the daemon dies or the filesystem is unmounted, and outlives a lazy unmount while references remain. A copied or bound view is the same connection | INSPECTED and INFERRED, note §2.1 |
| G8 | A logind session id is given once per boot | INSPECTED, note §2.6 |
| G9 | A key's serial number is unique for the key's lifetime only. A POSIX session id is a pid. The audit session id is a 32-bit serial whose wrap is undocumented | INSPECTED, INFERRED and NOT VERIFIED, note §2.3 to §2.5 |
| G10 | A process holding a stable reference still reports its current grouping when asked, not the one it had when it issued a request | INFERRED, note §2.2 |

### 10.2 Attribution on the filesystem path (IC4.1, IC4.2)

**What an argument must establish**, for a candidate that reads anything
by the header's pid:

1. the number in the header names the requester in the namespace the
   daemon reads in (which kernel value it is, is NOT VERIFIED, note
   §2.1; EX1);
2. the reference the daemon obtains from that number names the process
   that held the number when the request was issued, not a later holder;
3. what is then read through the reference is the membership at the
   instant IC4.3 names.

**What the documented facts give.** G1 and G3 give step 3's stability
once a reference is held. Nothing in the note gives step 2: G2 and G3
say the first open by number has the race. No documented guarantee was
found that a pid stays allocated while a request its process issued is
outstanding (not in the note: OP-5). So, on the note's facts, step 2 has
no documented guarantee for K1 or for K3's matching step (MISSING).

**Consequence under F5 and F6's rule.** For K1 and K3, IC4.1 cannot be
closed by EX7's clean run. It closes only if one of these holds, each
to be shown at a primary source and passed by the security review:

- a guarantee for step 2 is found (OP-5); or
- the design removes the dependence: nothing that selects the context is
  obtained from a number after the request arrives; or
- the design shows, from documented facts, a check that detects every
  case in which step 2 fails, and EX7's planted reuse is caught by it.

**For K2.** The connection names the scope (G7), so nothing is read by
number on the filesystem path. The argument must instead establish that
only members can issue requests on the connection. The note says they
are not the only ones: another process of the account can reach the
mount through `/proc/<pid>/root`, and can enter a namespace the account
made (INFERRED from INSPECTED rules; not run; note §2.7). That is IC15.2
and IC5.2, tested by EX5. It is an entry question, not a race.

### 10.3 The control path (IC4.4, IC6.6)

**What an argument must establish:** the scope a control connection acts
on is the connecting process's scope at connect, and stays that for the
connection's life.

**What the documented facts give.** G5 fixes the peer's pid, uid and gid
at connect. The pid is a number: resolving it to a scope has the race of
10.2, unless G6's option is used, which gives a reference with no
acquisition race (INFERRED, note §2.9). G6's semantics are RELAYED only,
and the kernel versions of the tier-1 rows were not gathered (NOT
VERIFIED, note §2.11). So the fail-closed argument for every candidate
needs one of: G6 confirmed in released documentation and present on
every claimed row (OP-6); or a design in which the control connection's
scope is not resolved from a number. Without either the row stays open,
whatever EX8 shows.

**Held by another process, or outliving its opener.** By G5 a passed or
inherited connection carries what it was given at connect
(`docs/specs/local-ipc.md` 5.6.3 rule 5 says the same for the caller's
identity; a draft). IC6.6 requires the design to state what that means
for scopes, and forbids any operation on such a connection from acting
on another scope. A reference held from connect can tell the daemon that
the opener has exited (INFERRED, note §2.9).

### 10.4 Membership that changes during a request (IC4.3)

By G10 a stable reference reports the current grouping. So "the scope at
issue" cannot be read back later; only "the scope at the read" can.
IC4.3 therefore fixes the rule on entitlement, not on a past instant:
the request is served under a scope the requester had entered by an
authorised entry at the named instant, and a membership withdrawn before
the reply is caught at submission (C16). The argument the design owes:
every way a process's grouping can change is an authorised entry, the
process's own act (IC15.1), or an act IC15.2 already fails. EX3 measures
which changes each grouping allows; EX7 plants a change mid-request.

### 10.5 Reuse of scope identifiers (IC5.9)

**What an argument must establish:** the key the daemon maps to a scope
is never held by a new grouping while any process, handle, cache entry
or connection still maps to the old one, including when the end event
was missed (daemon down, an event lost).

**What the documented facts give, per key.**

| Key | Reuse | Label |
|---|---|---|
| A logind session id | Not within one boot (G8). What a daemon restart within the boot does to the map is IC13.6's question | INSPECTED |
| A cgroup path | Not in the note | OP-8 |
| A POSIX session id | Reusable after the session ends: it is a pid | INFERRED |
| An audit session id | Wrap, and inheritance by children, undocumented | NOT VERIFIED |
| A keyring serial | Reusable after the key is gone | INFERRED |
| A namespace's identity | Not in the note beyond "a namespace lives while a process is in it" | INSPECTED for that; otherwise OP-8 |
| A FUSE connection the daemon holds a descriptor for | It lasts while the daemon holds it (G7), so the descriptor cannot come to name another connection | INFERRED |

The daemon's own context ids are daemon-issued (C40 point 1) and can be
made unique within an instance. The argument is about the operating
system's key that maps to them. Where the key can be reused, the design
shows what makes the daemon notice before any attribution, with no end
event. EX11 attempts the reuse after a missed end event.

## 11. The experiment plan

### 11.1 Rules every experiment keeps (F16, F24, F29)

1. **It is a deciding experiment:** the smallest measurement whose result
   could change C's decision. Qualification is D's (IC16.3).
2. **It complies with the decisions in force.** Each experiment below is
   an operating-system measurement, or runs a test server that is not
   `ironafsd`, holds no token and serves no AFS data. None mints a
   capability, changes a Firm behaviour or adds a foreign call. So none
   waits for a supersession. If building one shows that it needs a rule
   changed, it stops and waits for every approval that applies, each
   accepted by the owner before its code: a superseding ADR for each Firm
   rule (ADR 0004, or ADR 0005's Firm points); an ADR 0005 amendment for
   each site-list row it adds or changes (decision 7); and any C4 or C5
   change. Such a supersession is a decision of its own, earlier than C,
   filed as its own design issue and linked as a blocker of the B issue
   that waits for it (#275, "Stages").
3. **Approvals, per experiment (F16).** Experiment code is safe Rust with
   no new dependency, plus the distribution's own command-line tools. It
   may use the `ironafs-os` sites that exist: row 13, `linux-peercred`,
   and row 14, `linux-fdpass` (INSPECTED: both have modules in
   `crates/ironafs-os/src`; row 14 is withheld on musl). Row 15,
   `linux-mount`, is approved in ADR 0005 and has no module there at this
   revision (INSPECTED). A measurement that needs a call with no stock
   tool and no existing site is marked "waits" in its entry. Whether an
   interpreter's own system-call wrappers count as a stock tool is OP-11;
   the plan assumes they do not.
4. **Venue.** A disposable machine with the booted kernel of a tier-1
   Linux row (L37 point 1): Ubuntu 24.04 and Ubuntu 26.04, since the note
   records a restriction on one of them (INSPECTED, note §2.7). A
   container that shares another kernel is not a venue for a namespace,
   cgroup or `/proc` measurement. Test accounts only; no real credential
   and no cell. Whether the hosted runner images allow each operation
   (a second local account, user namespaces, private mounts, PAM changes)
   is recorded by each group's first step; where they do not, the venue
   is a disposable VM on the maintainer's test host. Every run records
   the image, the booted kernel, the systemd version and the active
   confinement, as L37 point 1 asks of the mount smoke. A claim about
   mount behaviour is proven only on its venue (`docs/workflow.md` §5).
5. **Home of the code.** A pushed branch, one per group, never merged
   (#276). This departs from the earlier spike, whose code was kept
   outside the repository
   ([baton replay spike](2026-11-28-baton-replay-spike.md)); the reason
   is #276's rule and F19's review of the code at a pinned revision.
6. **Results** are labelled EXECUTED or MEASURED with what ran, where,
   when, at which revision and the result (`docs/workflow.md` §3c; the
   [research index](README.md)). Each is tied to three revisions: this
   document's, the experiment branch's, and the venue's image and kernel.
   A result is written as a research note that lands by its own pull
   request; the code does not land.
7. **A planted control** accompanies every experiment that could pass by
   observing nothing: the entry names it. A run whose control does not
   fire is void.
8. **Sources.** No experiment reads another AFS client's source, the
   kernel's FUSE implementation or libfuse's implementation (ADR 0001).

### 11.2 Review seats (F19)

The design (this document) and the research note's view are
Claude-written, so the Anthropic family is an author of every experiment
built from them, whoever writes the code (`docs/workflow.md` §2, "Seats
by class"). The seats below are the class S seats of that section; the
models and efforts are those of its "Model routing" table at the time of
dispatch.

| What is reviewed | Seats |
|---|---|
| Each group's experiment design (its B issue's brief and procedure), before any code | The issue-brief rule of `docs/workflow.md` §3 step 3: one non-author family, and a focused pass by a second |
| Experiment code | The first reviewer by author; a second non-author family where the experiment touches tokens, the wire or cache coherency (marked "second family" below); a security review on the strongest row by a family that wrote neither the design nor the code, so never a Claude seat |
| Each result | A refute-first read by a non-author family, with the raw output; and the security review seat for any result a criterion marked ADV-U, ADV-C or ADV-H rests on. A disputed runtime claim is settled by a seat that runs it (§2) |
| Disagreements | The judgement seat (§2) |

C uses a result only after these close, pinned to the revisions measured
(IC16.2).

### 11.3 The experiments

"Expected" is what the note's labelled facts imply. It is a prediction
to be tested, never evidence.

**EX1. What the header says about the caller.**
- Measures: which pid the header carries (process or thread id) and in
  which pid namespace; which of uid, gid and pid read zero, and in which
  arrangement (requester in a child pid namespace, in a user namespace,
  the server in one, used from outside); which request kinds arrive with
  unfilled ids under L4's and L5's settings (note open points 1 to 3).
- Could change C: K1 and K3 need a pid that names the requester (10.2,
  step 1). K2 needs a header uid that still names the account (T-C8).
- Expected: K1, K3: unknown; the sources disagree on which pid (note
  §2.1). K2: ids "may be zero" in some arrangements (INSPECTED, note
  §2.1), which is NOT VERIFIED.
- Control: a request from a known pid and uid in the server's own
  namespaces must be logged with those values.
- Decisions it runs under: L2 (IronAFS's own protocol code), L4, L5 for
  the settings. Touches: nothing of tokens. Group: BG2.

**EX2. What the daemon's account can read of a caller.**
- Measures, from a second unprivileged account, with and without the
  daemon unit's sandbox settings (L7 point 2): `/proc/<pid>/stat`
  (process group, session, start time), `status`, `cgroup`, `loginuid`,
  `sessionid`, the namespace links and `root`, for a target that is
  dumpable and one that is not; with and without `hidepid`; and whether
  a process reference can be opened for another uid's process (note open
  points 4 and 5).
- Could change C: if the daemon cannot read a grouping without a
  capability, K1 for that grouping fails O24 or IC13.1.
- Expected: process group, session and start time are not among the
  fields that read as zero (INSPECTED, note §2.2); the rest NOT VERIFIED.
- Control: the same reads as the target's own uid.
- Waits: opening a process reference has no stock tool (OP-11).
- Runs under: O24, O25, L7. Group: BG1.

**EX3. Who can change a grouping within one uid.**
- Measures, per K1 variant and for K3's markers: can a process leave its
  grouping; can it enter another's; can it move another process of the
  account. Cases: the owner and mode of the cgroup membership files for
  two logind session scopes of one user, and an attempted move (note open
  point 8); a launch outside the scope through the user manager;
  `setsid` and the fork route; the permission mask of the session keyring
  `pam_keyinit` makes and of an unnamed one, and linking by serial (note
  open point 6); whether children inherit the audit session id and
  whether any act gives a new one (note open point 7).
- Could change C: IC5.2, IC5.5 and IC15.2 for each variant.
- Expected: leaving is possible for the keyring, the POSIX session and by
  launch for the cgroup (INSPECTED, note §2.3, §2.4, §2.6); moving another
  process is permitted wherever the files allow it (INFERRED, note §2.6),
  unmeasured.
- Control: an act documented as refused (a process-group leader calling
  `setsid`, INSPECTED, note §2.4) must be refused.
- Runs under: none of IronAFS's code. Group: BG1.

**EX4. The path matrix.**
- Measures, for each path of IC12.1 and each grouping: what a process
  started by that path has (cgroup, POSIX session, audit session id,
  session keyring, namespaces), whether two concurrent uses of the path
  differ, and where work started through the user manager, cron, at and a
  running tmux server lands.
- Could change C: which variants can give MIN1 and MIN2 at all; IC5.6;
  IC14.6's proof that an ordinary process is establishable.
- Expected: one scope per logind session and one user manager per user,
  outside every session scope (INSPECTED and INFERRED, note §2.6); `su`
  starts no real session on systemd hosts (INSPECTED, note §3.1); the rest
  unmeasured.
- Control: two ssh logins of one account must show two logind sessions.
- Group: BG1.

**EX5. Reaching a scope's connection from outside.**
- Measures, for K2-u and K2-p: that a mount made inside the scope's mount
  namespace is its own connection, and that a copied or bound view is
  not; then, from a process of the account outside the scope, entry into
  the user and mount namespaces, and opening a path through
  `/proc/<pid>/root`, with a dumpable and a non-dumpable member, with
  `hidepid`, and under each release's default confinement (note open
  points 9 and 10).
- Could change C: IC5.2 and IC15.4 for K2.
- Expected: both routes permitted for K2-u; entry refused and the
  `/proc/<pid>/root` route open for K2-p (INFERRED, note §2.7; not run).
  On Ubuntu 24.04 an unprivileged wrapper is stopped by default
  (INFERRED, note §2.7).
- Control: a member's own request must arrive on the scope's connection.
- Runs under: L3 (`nosuid,nodev` on every test mount), L7 point 2 (the
  set-uid helper is a stock tool here, not IronAFS's). Group: BG2.

**EX6. The first request, a daemon that is down, and M.**
- Measures, per route R1 to R6 with a stub in place of IronAFS: whether
  an observable with M1 to M6 (section 7) exists; whether a listener
  outside the login path learns of a session before the session's first
  process can run; what a process started while the stub was down shows
  afterwards; whether an ordinary process is positively distinguishable.
- Could change C: IC5.7, IC3.2, IC13.6; whether R3 can meet section 7 at
  all.
- Expected: a listener does not learn in time (INFERRED, NOT VERIFIED,
  note §3.2); some session classes give it nothing (INSPECTED, note
  §2.6).
- Control: the stub records its own start time; a "down" run in which
  the stub was up is void.
- Group: BG1.

**EX7. Attribution races on the filesystem path (a falsification
attempt).**
- Measures, for each K1 variant still open and for K3: with a prototype
  of the candidate's attribution in the test server, force the header's
  number to name a different process before the lookup; let the requester
  exit mid-request; issue from a non-leader thread; issue from another
  pid namespace; change membership mid-request (IC4.3).
- Could change C: one served wrong attribution falsifies IC4.1 for the
  candidate. A clean run closes nothing alone (section 10).
- Expected: the first open by number is exposed (INSPECTED, note §2.2).
- Control: a planted wrong attribution that the prototype must refuse;
  and a build with the check removed must serve it.
- Missing fact: how to force reuse deterministically (OP-5); the first
  step establishes it from documentation.
- Second family: yes (it decides which identity serves). Group: BG3.

**EX8. Attribution on a control connection (a falsification attempt).**
- Measures, on a throwaway socket server that reads peer credentials
  through row 13: whether the ids are real or effective (note open point
  12); what the server sees for a connection inherited across fork and
  exec, passed to another process, and held after its opener exits; a
  planted reuse of the peer's number before the server resolves it; and,
  where the kernel has it, the peer process reference (G6).
- Could change C: IC4.4, IC6.2, IC6.6. A clean run closes nothing alone.
- Expected: the credentials are a snapshot at connect (INSPECTED, note
  §2.9).
- Control: a planted wrong attribution, as in EX7.
- Waits: reading the peer process reference needs a call row 13 does not
  make; that part waits for an ADR 0005 amendment, or is observed with a
  stock tool if one exists (OP-11).
- Second family: yes (the binding of a token to its connection, C40
  point 4). Group: BG4.

**EX9. Two scopes through the mount: distinct allowed and denied
results (F12).**
- Measures, with the prototype of EX7 (K1, K3) or one connection per
  scope (K2): two shells of one account in two scopes, and a third in
  none. Synthetic contexts stand in for identities: scope A may read file
  a and is denied file b; scope B the reverse; the default context has a
  third pattern. Each shell reads both files at the same time.
- Could change C: MIN1; IC3.1 to IC3.3, IC3.7, IC8.1.
- Controls, both required (IC3.8): a server that refuses everything, and
  a server that gives every request the default context. The test must
  fail on each.
- Narrowing: the identities are synthetic, because the token path does
  not exist. The form with real AFS identities through a test cell is D's
  (OP-4).
- Second family: yes. Group: BG3.

**EX10. Kernel caches above the daemon, with two scopes of one uid
(F10).**
- Measures, under L5's settings and L4's rules: after scope A reads,
  looks up, stats and maps a node, whether the same act by a process of
  scope B reaches the test server; C15 point 5's cases for two contexts
  of one uid (resident pages, a new fault, both mapping one node, a fault
  after revocation). For K2: the same across two connections.
- Could change C: IC8.3; whether per-scope cache privacy can be claimed
  at all (IC8.4).
- Expected: unmeasured for both shapes (note, "Evidence against each
  candidate").
- Control: with entry and attribute timeouts raised on purpose, the
  second act must be seen not to reach the server.
- Second family: yes (cache coherency). Group: BG2.

**EX11. Identifier reuse after a missed end event (F7).**
- Measures, per key of section 10.5: end a grouping while the stub
  listener is stopped; start new groupings; record whether a new one gets
  the old key while a process, an open file or a connection of the old
  one is still alive.
- Could change C: IC5.9; a residual needs O46 superseded.
- Expected: no reuse of a logind session id within a boot (INSPECTED,
  note §2.6); pid-based keys reusable (INFERRED).
- Control: a key documented as reusable (a pid) must be seen reused.
- Group: BG1.

**EX12. Login and job hooks when IronAFS is absent, slow or crashing
(P10).**
- Measures, per login path and route, with a stub: the login's duration
  and outcome when the hook's target is missing, blocks, or exits badly,
  for each control field; which process runs a session module in each
  login program, and as whom (note open point 11); whether `pam_exec`
  bounds its command; whether anything is left half made.
- Could change C: IC10.6, IC10.7; the choice among routes (IC10.4).
- Expected: a failed command makes `pam_exec` return an error, and the
  control field decides the login's fate (INSPECTED, note §3.2); the rest
  NOT VERIFIED.
- Waits: R2's own module code waits for its approvals (IC10.3). What a
  login does when a session module blocks is measured with a stock module
  as a stand-in.
- Control: a hook that succeeds at once must give a normal login.
- Group: BG1.

**EX13. One batch scheduler, end to end (MIN2).**
- Measures, on the scheduler OP-7 names: the grouping a job's processes
  share; whether a hook that runs as the job's owner shares it (note open
  point 13); two jobs of one account at once; a job started while the
  stub was down; what remains after the job ends.
- Could change C: MIN2; IC10.7; IC12.1's scheduler row.
- Expected: per scheduler, hooks as the note records them (INSPECTED,
  note §3.4); membership of a hook in the job NOT VERIFIED.
- Control: two jobs must be seen in two groupings by the scheduler's own
  tools.
- Group: BG5.

**EX14. N4 and C42 point 7 with scopes: an exhaustive model (F11).**
- Measures: a small executable model of the marker and reacquisition
  states, with two scopes and the default context of one account, same
  and different AFS identities, across install, `unlog`, expiry, scope
  end, administrator revocation and restart with either rejoin order.
  It checks IC3.4, IC7.2 and IC7.3 in every reachable state.
- Could change C: if no rule consistent with N4 (Firm) and C42 point 7
  (Firm) gives every state a result, a positive C needs a superseding ADR
  for one of them.
- Control: a planted rule that lets a tokenless scope go anonymous must
  be reported.
- Runs under: N4, C42 points 4 and 7, C40 points 6 to 8. It is a model,
  not the token store. Second family: yes (tokens). Group: BG6.

**Per experiment: venue, the decisions it runs under, and its seats.**
The code's home is a pushed branch per group, never merged (11.1, point
5). "Both" means Ubuntu 24.04 and Ubuntu 26.04 on a booted kernel (11.1,
point 4). "Base seats" are section 11.2's without a second family;
"second family" adds one.

| Ref | Venue | Decisions in force it runs under | Touches | Seats |
|---|---|---|---|---|
| EX1 | Both; root on the venue for namespaces and the mount | L2, L3, L4, L5; ADR 0005 decision 7 | the FUSE protocol only | base |
| EX2 | Both; two test accounts and the daemon unit's sandbox settings | O24, O25, L7 point 2; no read of an environment or of memory (IC13.2) | other processes' `/proc` entries | base |
| EX3 | Both; a systemd host with logind and the stock PAM session modules | ADR 0001; none of IronAFS's code runs | nothing of IronAFS | base |
| EX4 | Both; with sshd, a display manager, a container runtime, cron and at installed | as EX3 | nothing of IronAFS | base |
| EX5 | Both, each under its default confinement | L3, L4, L5, L7 point 2 (the set-uid helper is the distribution's) | the FUSE protocol; namespaces | base |
| EX6 | Both | C40 point 2 (the stub records, and treats nothing a process says as attested); O24 (the stub is unprivileged) | login and job paths | base |
| EX7 | Both to report a clean run; one suffices to falsify | L1, L4, L5; C8 point 2 (the prototype is not production minting); O24 | attribution, so which identity serves | second family |
| EX8 | Both; a kernel with the peer reference for that part (G6) | C45 point 1; ADR 0005 row 13 as accepted, and decision 7 for anything more | the binding of a token to its connection | second family |
| EX9 | Both | L3, L4, L5; C18 point 4 | attribution; context separation | second family |
| EX10 | Both. The result is per kernel (C15 point 5); other rows are D's | L4, L5, C15 | cache coherency | second family |
| EX11 | Both | as EX3 | nothing of IronAFS | base |
| EX12 | Both | O24; O36 point 3 (no PAM module is written); ADR 0005 decision 7 | login and job paths | base |
| EX13 | One release on which the scheduler installs (OP-7) | O24 | a scheduler's hooks | base |
| EX14 | None: a pure model, run where the workspace builds | N4; C42 points 4 and 7; C40 points 6 to 8 | token and marker state | second family |

### 11.4 Each "result: C" row, per candidate (F24)

For each row of #275's findings map that gates C by a result, and each
candidate still open: the compliant experiment, the supersession it
waits for, the evidence that already excludes the candidate, or the
observation that cannot be obtained. Every row a positive C depends on
still needs its executed result.

| Row | K1 | K2 | K3 | Cannot be obtained today |
|---|---|---|---|---|
| F1 | EX6, EX12 | EX6, EX12 | EX6, EX12 | — |
| F3 | EX4, EX6 | EX4, EX6 | EX4, EX6 | — |
| F4 | EX3, EX4 | EX5, EX4 | EX3, EX4 | — |
| F5 | EX8 | EX8 | EX8 | The documented guarantee of 10.3 (OP-6), for all three. The result on the real control endpoint is D's |
| F6 | EX7 | The row reduces to entry (EX5): nothing is read by number on the filesystem path | EX7 | The documented guarantee of 10.2 (OP-5), for K1 and K3 |
| F7 | EX11, per key | EX11 for the namespace; the connection by 10.5's argument | EX11, for the registry's key | — |
| F10 | EX10, one mount | EX10, two connections | EX10, one mount | — |
| F11 | EX14 | EX14 | EX14 | The result on the real token store is D's |
| F12 | EX9 | EX9 | EX9 | The form with real identities is D's (OP-4) |
| F19 | Section 11.2's reviews, for every result | The same | The same | — |

No experiment waits for a supersession. The decision does: a positive C
for K1 or K3 carries the superseding ADR of T-C8, and any positive C the
change of T-C41. K4, K1-kr as a lookup and K1-gl are excluded by evidence
(section 3) and have no row.

## 12. The groups of experiments: one issue of stage B each

Grouped by the prerequisites they consume, so each issue has exactly its
blockers (F26). A specification supplier is told apart from working
code. The issues are filed after the owner accepts this plan (#276,
acceptance evidence 3), and only for experiments C requires.

| Ref | Experiments | Specification suppliers | Working code and venue it needs | Blocked by |
|---|---|---|---|---|
| BG1 | EX2, EX3, EX4, EX6, EX11, EX12: host facts, with stock tools and a stub | none | A venue (11.1, point 4). No IronAFS crate | nothing |
| BG2 | EX1, EX5, EX10: the test mount | `docs/specs/fuse-codec.md` (#92, draft) | The test FUSE server: experiment code over `crates/ironafs-fuse` (present, INSPECTED; a codec only). A mount for it: by a stock tool with no new foreign call if one works, else row 15's implementation (approved in ADR 0005; no module at this revision; its issue was not identified in the sources read: to be filed). A venue | nothing, or row 15's implementation |
| BG3 | EX7, EX9: attribution prototypes on the test mount | as BG2; this document's sections 6 and 10 | BG2's test server; a prototype of each open candidate's attribution, as experiment code | BG2; BG1 (its results say which variants remain) |
| BG4 | EX8: the control connection | #70 and #62 specify the real endpoint and are not needed for this measurement | `ironafs-os` row 13 (present). A throwaway socket server. A venue. The peer-process-reference part: an ADR 0005 amendment, or a stock tool (OP-11) | nothing; that part waits |
| BG5 | EX13: one batch scheduler | the scheduler's own documentation (note §3.4) | An installed scheduler on a venue (OP-7); a stub | BG1; OP-7 |
| BG6 | EX14: the token-state model | ADR 0004 N4, C42 point 7, C40 points 6 to 8 | None beyond the model itself | nothing |

Not in B, by IC16.3: the same cases on the built design (D); every
claimed row's booted venue and the C15 cases there (F25, D); starvation
(IC13.5), the scope bound (IC13.7, F23), dump state (IC10.5, F17), the
policy cases (IC14.3, F15) and the uid-reuse case (IC5.10, F8).

## 13. The mapping from #275

Every clause of P1 to P14, every failure case, every parity rule and
every trace row of #275, as filed, maps to a criterion at least as
strong. "=" means the same strength. "+" means stronger, with what was
added. "N" means narrowed or weakened, with its reason in 13.5, for the
owner's acceptance. Clause labels (P3.b and so on) are this document's,
in the order of #275's text.

### 13.1 Properties

| #275 | Clause | Criterion | Strength |
|---|---|---|---|
| P1.a | No kernel code of IronAFS's own | IC1.1 | + the overview's wider "no kernel code"; a definition of kernel code |
| P1.b | No third-party driver | IC1.2 | + shipped-kernel defaults named as deployment conditions |
| P2.a | The identity of a request rests on what the operating system attests | IC2.1 | + a closed list of inputs |
| P2.b | What a process sets about itself is an assertion and never grants an identity | IC2.2 | = |
| P2.c | A preference stays within established authority, never changes the context key or a token's binding; else the Firm decisions are named and superseded | IC2.2, T-C40 | = |
| P2.d | Any other authority is named, shown as trustworthy as the operating system, admitted through the trace | IC2.3 | + who can make it state something false |
| P3.a | A request attested to a scope uses that scope's context | IC3.1 | = |
| P3.b | The default context only on positive establishment; failed lookup, stale membership, revoked binding never establish it; refused or fenced | IC3.2, IC3.3, IC14.6 | = |
| P3.c | A request whose scope cannot be established is handled as C18 point 4 requires; never a token from an unattested context | IC3.3 | + refusal only (F28) |
| P3.d | `TokenRequired` after authenticated intent; never anonymous | IC3.4 | + the tokenless scope's intent state (F11) |
| P3.e | A handle operation acts with the handle's authority; a passed handle carries exactly that grant | IC3.5 | = |
| P3.f | A binding operation carries no caller and only releases or flushes | IC3.6 | = |
| P3.g | The spike asserts each result; a test tells an account-level fallback from a scope | IC3.8, EX9 | N1 |
| P4.a | No confusion by pid reuse, exits, threads, pid namespaces or a request with no caller | IC4.1, IC3.7 | + deadlines; the control path (IC4.4) |
| P4.b | Anything read after arrival is argued; B or D tests it with a planted wrong attribution | IC4.2, section 10, EX7 | + a clean run never closes it alone |
| P5.a | Which processes are in a scope is defined | IC5.1 | + threads and pid namespaces |
| P5.b | How one enters, and with whose authority | IC5.2 | = |
| P5.c | What crossing an identity boundary does | IC5.3 | = |
| P5.d | What ends a scope and what survives | IC5.4 | = |
| P5.e | Unauthorised entry fails | IC5.2, IC15.2 | N6 for ADV-H's acts outside the daemon's reach |
| P5.f | Leaving never gives the default context unless allowed and justified | IC5.5 | = |
| P5.g | Work started through the account's service managers has a disposition, both directions | IC5.6 | = |
| P5.h | A configured login or job never falls back to the default context | IC5.7, section 7 | + the observable M1 to M6 |
| P5.i | Starting a process and using the default context are separate permissions | IC5.8 | = |
| P6.a | Token commands and aliases act on the caller's attested context | IC6.1 | = |
| P6.b | Another scope only by defined delegation; a named scope never overrides | IC6.2 | = |
| P6.c | C43 holds in full | IC6.3 | = |
| P6.d | Token commands work by cell name without reading `/afs` | IC6.4 | = |
| P6.e | What `tokens` and status show across scopes is defined | IC6.5 | + bounded by O16 point 1 |
| P7.a | Removing a live token is distinct from the durable reacquisition state | IC7.1 | = |
| P7.b | The rule is kept with its effect on scopes stated, or changed through the trace | IC7.1, IC7.2 | + the effect is stated here |
| P7.c | No credential persists beyond O22 point 6 | IC7.4 | = |
| P8.a | Nothing of one scope reaches another, apart from O16's view and handle delegation | IC8.1 | = |
| P8.b | What the separation protects against is stated; hostile same-account isolation only where measured | IC8.2 | + and only with O23 superseded |
| P8.c | A cross-scope leak fails acceptance in every supported case | IC8.1 | = |
| P9.a | IronAFS's own Rust code through documented interfaces; no shell in the trust path | IC9.1 | = |
| P9.b | Where the operating system acts, the daemon verifies from attestation | IC9.2 | = |
| P9.c | No long-lived root process unless O24 is superseded | IC9.3 | = |
| P9.d | Code loaded into another privileged process is named, with its boundary | IC9.4 | = |
| P10.a | Eligible routes use documented interfaces of the tier-1 rows | IC10.1 | = |
| P10.b | The per-route questions | IC10.2 | = |
| P10.c | The research claim on a Rust PAM module, to settle in evidence 1 | IC10.3 | N2 |
| P10.d | Its approvals, and the change to O36 point 3 | IC10.3 | = |
| P10.e | Less code in privileged login processes is preferred unless another measurably gives more | IC10.4 | = |
| P10.f | Login with IronAFS absent, slow or crashing | IC10.6 | + the control field stated |
| P10.g | Job start under the same conditions; cleanup | IC10.7 | = |
| P11.a | Which credentials, how obtained and renewed, apart from the mapping | IC11.1, IC11.3 | + F22 |
| P11.b | No secret on disk | IC11.2 | = |
| P12.a | Each path has a disposition and, where the mechanism depends on it, a measured result | IC12.1, IC12.2 | + the floor for unsupported paths (IC17.1) |
| P13.a | What each compromise exposes; no wider exposure without saying | IC13.1 | + a capability counts as exposure |
| P13.b | Reads no more than needed; never environment or memory; sandbox in force | IC13.2 | = |
| P13.c | Privileged work per login or job stated | IC13.3 | = |
| P13.d | New processes in O25's scope keep O25 | IC13.4 | = |
| P13.e | No starvation between scopes, two of one account included | IC13.5 | = |
| P13.f | After a restart no scope is rebuilt from a user's claim | IC13.6 | = |
| P13.g | A stated bound per account and per host; fails closed | IC13.7 | + F23; never the default context instead |
| P13.h | The per-component inventory | IC13.8, section 5 | = |
| P13.i | Its reviews: A's security review, C, and D or B for runtime claims | IC13.8 | = |
| P14.a | Enabled by administrator policy per host; a user cannot | IC14.1 | = |
| P14.b | Managed policy or also local configuration: stated | IC14.2 | + how a per-host policy relates to per-entry-point enabling |
| P14.c | "Unmanaged" is not "disabled"; the state after each; tests follow | IC14.3 | + the case table (F15) |
| P14.d | One mechanism, and how it is delivered | IC14.4 | + the definition (F21) |
| P14.e | Off: nothing active, reachable or privileged; the default exactly as without the feature | IC14.5 | = |
| P14.f | On: the default mode differs in two stated ways only | IC14.6 | + a closed list with named minimum entries |
| P14.g | Absent or inert, stated | IC14.5 | = |
| P14.h | Enabling never weakens the default mode | IC14.7 | = |
| P14.i | Outcomes of enabling, withdrawal, a failed transition, a source that disappears | IC14.8 | = |
| P14.j | O19 point 5 Firm as to meaning; the unreadable and last-good rules Working | IC14.8, T-O19, T-O19w | = |
| P14.k | After withdrawal the authority stops being usable | IC14.9 | = |
| P14.l | The documentation states cost and protection | IC14.10 | + the adversary |
| P14.m | Evidence 1 records how sites would deploy it | Note §5; IC14.2 | = (met by the note) |

### 13.2 Failure cases

| #275 | Failure case | Here | Strength |
|---|---|---|---|
| FC1 | A request served with another scope's token or state, including a forced pid-reuse race | FO1; IC3.1, IC4.1, IC8.1 | = |
| FC2 | Unauthorised entry, forged membership, bypassed attribution or revocation; (creating a scope by the authorised path, and giving one up, are not failures) | FO2; IC5.2, IC15.1, IC15.2 | N6 |
| FC3 | Kernel code, or a Firm decision changed without a superseding ADR | FO3; IC1.1; section 4 | + T-C8's strict reading |
| FC4 | Anonymous after authenticated intent; a handle that gains or keeps authority | FO4, FO5; IC3.4, IC3.5 | = |
| FC5 | `unlog` crossing scopes or missing its own; a restart that merges or revives | FO6, FO7; IC6.1, IC7.3 | = |
| FC6 | A login blocked beyond the bound, or a scope half made | FO8; IC10.6 | + FO9 names the default-context fallback apart |
| FC7 | A claim of PAG-equivalent isolation beyond what is measured | FO10; IC19.1, IC8.2 | = |
| FC8 | Anything active while off; a user enabling it; authority usable after withdrawal; a changed default mode | FO11; IC14.1, IC14.5, IC14.7, IC14.9 | = |

### 13.3 Parity rules

| #275, "PAG parity" | Here | Strength |
|---|---|---|
| The design lists what PAGs give and marks each item, with its reason | PR1 | + the status "open"; PR10 |
| The reference is the public user documentation, as evidence 1 records it | PR2 | = |
| When an item may be knowingly missing | PR3 | = |
| Every security property still holds for every supported case | PR4 | = |
| An item of unknown feasibility is open; the decision says whether it blocks | PR5 | = |
| It weighs where IronAFS could do better | PR6 | + cache privacy only after IC8.3 |
| Compatibility is part of parity | PR7 | = |
| `pagsh` is named only as a user-facing command | PR8 | = |
| Offering it changes O36 by amendment and keeps P14 | PR9 | = |
| Owner decisions of 2026-11-29 | PX4, PX5 | = |
| macOS, rxgk credentials and write-path cases out of scope | PX1 to PX3 | = |

### 13.4 Trace rows

| #275's trace section | Here | Strength |
|---|---|---|
| A table per candidate, one row per Firm decision touched: the rule, how it is kept with its evidence, or the superseding ADR | Section 4.1 | = (evidence is owed, not shown: A proves no runtime claim) |
| C2 | T-C2 | = |
| C8 | T-C8, T-C8.3 | + the ruling |
| C13 | T-C13 | = |
| C15 | T-C15 | = |
| C16 | T-C16 | = |
| C18 | T-C18 | = |
| C40 | T-C40 | = |
| C42 points 4 and 7 | T-C42 | = |
| C43 | T-C43 | = |
| C45 | T-C45 | = |
| L1 | T-L1 | = |
| L3 | T-L3 | = |
| L4 | T-L4 | = |
| L9 | T-L9 | = |
| N4 | T-N4 | = |
| O9 | T-O9 | = |
| O16 | T-O16 | = |
| O19, Firm points 1, 3, 5, 6, 7 | T-O19 | = |
| O22 | T-O22 | = |
| O23 | T-O23 | = |
| O24 | T-O24 | = |
| O25 | T-O25 | = |
| O46 | T-O46 | = |
| ADR 0005's Firm points | T-0005 | = |
| Working rows C4, C5, C27 where changed | T-C4, T-C5, T-C27 | = |
| Working decisions relied on, marked Working (C14); an amendment only where changed (C41) | Section 4.2: T-C14, T-C41 and the rest | + C7, C42 (Working points), C44 (Firm), L5, L7, O17, O19 (Working points), O26, O36, O37, O48, O50, L37 |
| A property checked through the table; a Firm decision holds until superseded | Section 4, opening | = |

### 13.5 Changes named for the owner's acceptance

Nothing is removed. Six things are narrowed. Each keeps its property;
what moves is the stage or the reach of the proof.

| Ref | What | Change | Reason | What restores full strength |
|---|---|---|---|---|
| N1 | P3.g, "the spike asserts each result" | B asserts IC3.1 to IC3.3 and IC3.7 on a test mount with synthetic contexts, and IC3.4 by a model. IC3.5 and IC3.6 are asserted in D | The token path and the Linux layer do not exist (MISSING) | D's cases on the built design. Or: the owner has B wait for those suppliers |
| N2 | P10.c, the Rust PAM module claim | Not settled by the note (NOT VERIFIED). Carried as IC10.3, and R2 is planned as needing `unsafe` | Nothing gathered confirms or refutes it | A primary source on the PAM module interface, before C if R2 is still a candidate |
| N3 | F12 and MIN1 in B | Both identities are synthetic contexts | As N1 | D, through a test cell |
| N4 | F5's experiment | The planted wrong attribution is on a throwaway socket server; the real control endpoint is D's | The endpoint is specified (#70) and not built | D, once the endpoint exists |
| N5 | F11's experiment | A model in B; the token store in D | As N1 | D |
| N6 | P5.e and FC2 against ADV-H | Held in full for every act that reaches the daemon (IC15.2). No claim against acts outside its reach (IC15.3) | O23 lists no such adversary, and what PAGs withstand there is NOT VERIFIED (note §1.1) | A superseding ADR for O23 with measured evidence (OP-15) |

Five things are made stronger and also need acceptance, because they
bind C: the wider P1 (OP-3); refusal as the only result in IC3.3; O16's
bound on IC6.5; PR10; and T-C8's strict reading (OP-1).

### 13.6 The findings map, F1 to F31

"Resolved here" means the criterion or rule is complete in this
document, and what remains is for C to meet it. "Assigned" names the
stage that owes evidence and what closes the row there. No row is
refuted. A row whose evidence moves to a later stage than #275 gave it
is marked "move"; under #275 it needs a refutation seat's agreement
(`docs/workflow.md` §2 and §3 step 7) and the deferral rule of §3 step
3: a named issue, the decision needed, the evidence that settles it, and
a blocker link on its first consumer.

| Id | Disposition | Where | What closes it, and where |
|---|---|---|---|
| F1 | Assigned: B, then D | IC5.7, IC3.2, IC10.6, IC14.6; section 7 | EX6 and EX12 show an observable with M1 to M6 exists, or does not. D runs section 7's observation on each row |
| F2 | Resolved (by #275's split) | 11.1, point 2 | No experiment depends on the review it informs: the plan is reviewed in A, before B |
| F3 | Assigned: B | IC3.2, IC3.3, IC14.6 | The closed list of refused conditions (C); EX4 and EX6 show an ordinary process is establishable on every supported path |
| F4 | Assigned: B | IC5.5, IC5.6 | EX3 and EX4 |
| F5 | Assigned: B, then D (move for the real endpoint, N4) | IC4.4, IC6.6; section 10.3 | The argument of 10.3, with OP-6 settled, passed by the security review; EX8 as a falsification attempt. D: the same on the control endpoint's implementation (MISSING; an issue to be filed), the first consumer |
| F6 | Assigned: B | IC4.3; sections 10.2, 10.4 | The argument, with OP-5 settled or the dependence removed; EX7 |
| F7 | Assigned: B | IC5.9; section 10.5 | The argument per key; EX11. A residual needs O46 superseded |
| F8 | Assigned: C, then D | IC5.10 | C shows scopes add nothing to the existing residual. D: O48 point 4's uid-reuse case with scopes |
| F9 | Resolved here | Section 2; the adversary column of section 6 | Accepted with this document. Defending against ADV-H makes C a superseding ADR for O23 |
| F10 | Assigned: B, then C | IC8.3, IC8.4; T-C15, T-L4, T-L5 | EX10. C carries the chosen design's rows. D per row (F25) |
| F11 | Assigned: B, then C (move for the token store, N5) | IC3.4, IC7.3; T-N4 | EX14. C states the intent rule through T-N4. D on the token store, the first consumer |
| F12 | Assigned: B (move for real identities, N3) | IC3.8; MIN1 | EX9 with both planted controls. D through a test cell |
| F13 | Assigned: C | IC2.4; T-C8 and its ruling | C's trace of the minting path, and the superseding ADR where the ruling requires it. Supplier of the contract change: #67's specification; the change itself to be filed |
| F14 | Resolved here | IC2.2 | C meets it |
| F15 | Assigned: C, then D | IC14.3 and its table | C fills the table. D tests each case; supplier: the policy runtime |
| F16 | Resolved here | 11.1, point 3; each experiment's "Waits" | Per experiment: no new approval, or the named one |
| F17 | Assigned: C, then D | IC10.5 | C: per route, or the route is withheld. D: the marker test |
| F18 | Assigned to each consuming stage | Section 6's supplier table; section 12 | B consumes none of #62, #70, #95 or the policy runtime. D consumes all, each named with its issue or MISSING |
| F19 | Resolved here | Section 11.2; IC16.2 | Each B issue names its seats; C checks the reviews closed |
| F20 | Resolved here | Section 9.3 (IC18) | C meets it on the no-go route |
| F21 | Resolved here | IC14.4 | C meets it |
| F22 | Assigned: C | IC11.3 | C's design text |
| F23 | Assigned: D | IC13.7 | The bound's test on the built design |
| F24 | Resolved here | 11.1, point 2; 11.4; T-C8's ruling | No experiment waits for a supersession; the decision's own are named |
| F25 | Assigned: D | IC16.3 | The C15 cases on each claimed row's booted kernel |
| F26 | Resolved (by #275's split) | Section 12 | Each group has only its own blockers; research and the no-go route need no positive-path supplier |
| F27 | Resolved (in #275's "Today") | — | Nothing owed here |
| F28 | Resolved here | IC3, one rule per class; IC3.3 | Accepted with this document |
| F29 | Resolved here | 11.1, points 4 to 6; 11.2 | Accepted with this document |
| F30 | Resolved here | IC17.1 | C meets it; D tests it |
| F31 | Resolved here | IC15 | Fixed before any experiment. A claim beyond IC15.3 needs O23 superseded |

Counts: 14 resolved (F2, F9, F14, F16, F19, F20, F21, F24, F26, F27, F28,
F29, F30, F31); 17 assigned (9 to B first: F1, F3, F4, F5, F6, F7, F10,
F11, F12; 5 to C first: F8, F13, F15, F17, F22; 2 to D: F23, F25; 1 to
each consuming stage: F18); 0 refuted.

## 14. Points left open for the owner

Each is needed before the stage named. None is decided here.

| Ref | Point | Needed before |
|---|---|---|
| OP-1 | **C8 point 1's reading.** This plan takes the strict one: selecting a context on a shared binding from more than the header uid needs a superseding ADR for C8 point 1 (section 4.1). Accept it, or have the ADR's review seats rule | C |
| OP-2 | **C41: amendment or superseding ADR.** C41 is Working, and its "Revisit if" does not fire; an amendment would rest on "new evidence contradicts it". C18 points 2, 5 and 7 (Firm) take their reach from C41. Does widening that reach count as changing a Firm decision "through a decision a firm one depends on" (`docs/adr/README.md`)? | C |
| OP-3 | **P1's reach.** IC1.1 adopts the overview's "No kernel code and no third-party driver", wider than P1's wording, and counts a program loaded into the kernel at run time as kernel code. Accept or narrow | A's acceptance |
| OP-4 | **The narrowings N1 to N6** of section 13.5, above all synthetic contexts in B with real identities in D. The alternative is that B waits for the token path and the Linux layer | A's acceptance |
| OP-5 | **A missing guarantee.** Whether any primary source documents that a pid stays allocated while a request its process issued is outstanding, or what a requester's exit does to the request; and how to force pid reuse deterministically. The note has neither | C, for K1 and K3; EX7 |
| OP-6 | **The peer process reference.** Its semantics in released documentation, and the kernel and systemd versions of the tier-1 rows (note open points 12 and 16) | C; EX8 |
| OP-7 | **Which batch scheduler** counts as "supported" for MIN2 and EX13, and whether it can be installed on a disposable venue. The note records hooks for five and no installation or licence facts | BG5 |
| OP-8 | **Missing reuse facts:** whether a cgroup path, and a namespace's identity, can be reused while something still refers to the old one | C; EX11 |
| OP-9 | **Audit.** Whether audit events need to name the scope. O9 point 3's field list is Firm; adding to it would need a superseding ADR | C |
| OP-10 | **Privileged work per login or job** (K2-p, R1, R2). Whether it fits O24's "minimal mount step" exception or needs O24 superseded | C |
| OP-11 | **Experiment tooling.** The plan allows safe Rust, existing `ironafs-os` sites and the distribution's command-line tools. May an experiment also use an interpreter's system-call wrappers, or does each such call wait for an ADR 0005 amendment? And the mount route for the test server while row 15 is unimplemented | BG2, BG4, EX2 |
| OP-12 | **The set-uid mount helper.** What mount flags it enforces for a user's mount is not in the note; T-L3 for K2-u depends on it | C, for K2-u |
| OP-13 | **Security-module labels (K1-lb).** Tier-1 defaults were not gathered. Gather them, or drop the variant | Before any K1-lb experiment |
| OP-14 | **O48 point 4's meaning on Linux** (note §7; IC8.5). The ADR process's to state | C |
| OP-15 | **ADV-H.** Whether to seek any claim against a hostile process of the same account. It needs a superseding ADR for O23 and measured evidence. This plan seeks none | A's acceptance |
| OP-16 | **The minimum positive behaviour.** Section 9.1 keeps the default: both MIN1 and MIN2. A lesser minimum needs evidence and acceptance before B starts | A's acceptance |
| OP-17 | **The note's verification.** The exclusions of section 3 and the facts of section 10 rest on a note whose controller check and refute-first read are pending. A changed fact changes this document | A's review |
| OP-18 | **The moves** marked in 13.6 (F5, F11, F12) need a refutation seat's agreement and a named issue each | A's review |
| OP-19 | **The venue.** Whether the hosted runner images allow what BG1 and BG2 need is unknown until each group's first step. The fallback is a disposable VM on the maintainer's test host | BG1, BG2 |
| OP-20 | **The Rust PAM module claim** (N2). Whether to gather it before C, or drop R2 | C |

## Review

No review round has run on this draft. #276's acceptance evidence 2
requires the class S design review and the security review, both on the
strongest row, each by a family whose text remains in none of A's three
documents, and then the owner's acceptance (evidence 3). Each round's
findings and dispositions are recorded in `docs/reviews/`.
