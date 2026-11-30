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
  Unless a line says otherwise they are INSPECTED at commit 4ef3bee of
  this branch (with the note as it stands after its second fix round):
  ADR 0004 (overview and parts 1 to 4), ADR 0005, the ADR README,
  `docs/workflow.md`, and the specifications named beside each claim.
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
| RC | a condition under which a request is refused (a closed list) | 6, IC14.6 |
| AE | an authorising event | 6, IC4 |
| M | a property of the "meant for a scope" observable | 7 |
| PR, PX, PI | a parity rule, an accepted exception, a parity item | 8 |
| MIN, FO | a minimum behaviour, a forbidden outcome | 9 |
| G | a documented guarantee the race arguments use | 10 |
| EX | an experiment | 11 |
| BG | a group of experiments, one issue of stage B | 12 |
| N | a narrowing named for the owner's acceptance | 13.5 |
| DF | a deferral that needs a named issue and a refutation seat | 13.7 |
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
- **Attributed context** and **served context.** The attributed context
  is the scope a candidate's establishment step names for a request; an
  experiment can record it without deciding anything. The served context
  is the one whose authority actually answered. Section 11 keeps the two
  apart (T-C8's ruling).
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
| ADV-C | The same account, careless: its own processes doing ordinary things, with no intent to cross scopes (a second shell, a job, `su`, a service manager, a script that changes its session) | No row. O46 point 1 already fails any cross-context leak, and C18 point 2 makes two identities of one account two contexts; neither is a row of the threat model | Separation between the account's own sessions and jobs, which is the aim (#275, P8), claimed only with O23 superseded to add the row (below) |
| ADV-H | The same account, hostile: a process of the account that uses every act the operating system allows one uid, to obtain another scope's credentials or data | No row. O23 says that changing who is in scope needs a superseding ADR | No claim of defence, unless C carries a superseding ADR for O23 and the claim is measured (P8). Section 6, IC15, fixes where an act stops being the process's own |

- The local administrator stays out of scope (O23, the row "The local
  administrator").
- **Two things are kept apart (F9, F31).**
  - *A leak the daemon itself performs.* O46 point 1 (Firm) fails any
    cross-context leak, in every phase, and names no adversary. Once two
    scopes are two contexts (C18 point 2), a request the daemon serves
    under a scope to a process that did not enter it by the authorised
    path fails acceptance, whoever caused it and with whatever intent.
    Criteria that state this (IC8.1, IC15.2) apply an existing Firm rule.
    They name no adversary and make no claim about one.
  - *A claimed defence.* Saying, in the design, the documentation or the
    comparison, that the feature protects against ADV-H changes who O23
    has in scope. It needs a superseding ADR for O23 and a measurement.
    No criterion below makes that claim, and IC8.2 forbids it without
    both.
- **What #276's rule means here (OP-22).** #276 says that
  defending against an adversary O23 does not list makes C a superseding
  ADR for O23. O23 lists neither ADV-C nor ADV-H. The criteria marked
  ADV-C address the account's own sessions and jobs, as #276 requires
  each criterion to name its adversary. So one rule holds throughout
  this document: **a positive C carries a superseding ADR for O23 that
  adds a row for the account's own sessions and jobs,** with its
  defences (the criteria marked ADV-C) and its residual (IC15.3). O46
  point 1 already fails a cross-context leak without that row; it does
  not add a row to the threat model, and it is not a licence to describe
  the feature as a defence. Until O23 is superseded, the design, the
  documentation and the comparison state only the invariant ("two scopes
  are two contexts; nothing private crosses between contexts") and make
  no statement about whom the feature protects against (IC8.2). A claim
  about ADV-H needs a further supersession and a measurement.
- **Residuals.** Each criterion group in section 6 ends with the residual
  it leaves (IC16, IC18 and IC19 are rules about evidence and claims:
  they name no adversary and leave none). Where a group states none
  beyond it, the general one applies: what one uid may do to its own
  processes without any request reaching IronAFS (IC15.3).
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
| K1-lb | A security module's process label (note §2.8) | Open, with no experiment arm. The observation that cannot be obtained today: whether any tier-1 row enforces a module whose policy gives two logins of one account different labels (NOT VERIFIED, note §2.8; OP-13). Until that is gathered the variant has no predicted result and no B issue |
| K1-kr | The session keyring | **Excluded by evidence** as a lookup: no operation takes a pid and returns that process's keyring (INSPECTED for the scoping, INFERRED for the absence, note §2.3). It stays only as a registration marker under K3, where the permission mask of note §2.3 decides (NOT VERIFIED) |
| K1-gl | The group list | **Excluded by evidence**: the header has no group list, the extension carries one group on creates, and setting groups needs a capability (INSPECTED, note §2.1, §2.8). ADR 0004 already rejected it, and nothing gathered contradicts that (INFERRED, note §2.8) |

**K2 variants, by who makes the namespace and the mount.**

| Ref | Who | The note's facts |
|---|---|---|
| K2-u | The account, through an unprivileged user namespace and the set-uid mount helper | Whether a process of the account outside the scope gets in turns on three separate checks, each with its own label (note §2.7). **Entry** into a namespace the account made is permitted by the capability rules, for a single-threaded joiner that shares no filesystem attributes (INFERRED from INSPECTED rules; not run). **Visibility:** the `/proc/<pid>/root` link shows the member's mount view under a ptrace read check only (INSPECTED for the check; the conclusion INFERRED). **FUSE's own rule** then decides use of the path: with `allow_other`, a process in neither the mount's user namespace nor a descendant is refused by the page's wording (INFERRED); without it, whether such a process counts as the mount's owner is NOT VERIFIED. Ubuntu 24.04, a tier-1 row, restricts unprivileged user namespaces by default (INSPECTED, note §2.7) |
| K2-p | A privileged step at login or job start | The mount namespace belongs to whatever user namespace the login program runs in: the initial one for an ordinary host login, and then the account cannot enter it by the owner rule (INFERRED, note §2.7). The link route applies as above, and FUSE's rule after it (INFERRED and NOT VERIFIED, note §2.7) |

For both: a copied or bound view of a mount is the same filesystem and
the same connection, and shares whatever the kernel caches for it
(INFERRED, note, "Evidence against each candidate"). Only a separately
created filesystem has its own connection, and whether that separates
kernel caches is NOT VERIFIED (same place).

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
| R5 | A wrapper the user runs, for example a `pagsh`-compatible entry point. Section 7 says what this route lacks for F1 | Note §3.2, "Routes outside the four"; #275, "PAG parity" |
| R6 | Stock modules only, configured by the site (for example `pam_namespace`, `pam_systemd`); no IronAFS code in the login path | Note §2.7, §3.1 |

A token step built into the login program itself (note §3.1) is not
IronAFS's to offer and is not a route here.

"One mechanism" (P14) limits the rule that decides a scope, not R:
IC14.4 gives the definition, for the filesystem and the control path
together.

## 4. Firm-decision trace, per candidate

One row for each decision #275's trace section names, and for the Working
decisions a candidate relies on or changes. Each cell says what the
candidate must show to keep the rule, or what it would change. "Keeps, to
show" means the rule can be kept as far as the note's facts go, and the
proof is owed. Nothing in this table is shown yet. Where a property and a
Firm decision seem to conflict, the Firm decision holds until superseded
(#275). K3 follows K1's column for the filesystem path and adds what its
own column says. The last column names the criterion whose falsifying
observation tests the preserved behaviour; section 13.4 gives the stage.
The chosen design carries this table in C, filled in.

### 4.1 Firm decisions

| Ref | Decision | The rule, in short | K1 (lookup), and K3 on the filesystem path | K2 (channel) | K3's additions | Tested by |
|---|---|---|---|---|---|---|
| T-C2 | C2 points 1, 2 | The core decides authorisation; a layer translates | Keeps, to show: the layer presents attested facts; which scope a request has is decided in the core, never in the layer | Same | Same | IC2.1, IC9.2 |
| T-C8 | C8 points 1, 2 | A caller capability is minted for one binding and one context from the operating system's statement of the caller: for FUSE, the uid in the header. A layer cannot construct one | **Changes point 1 as written** (ruling below): the context is selected from the pid and what is read by it, not from the uid alone | **Changes point 1 as written on the shared binding:** with the feature on, the shared mount must refuse a process meant for a scope (RC5) and a member of a live scope that reaches it (RC11), on evidence beyond the header uid. **On a per-scope binding, three cases:** (1) the header carries the account's uid: the uid mints, as point 1 says, for the scope the binding is registered for; no change. (2) The header carries a genuine uid 0, a real root caller: point 1 and point 3 apply as written; root gets no AFS powers, and a binding registered for another uid refuses it (T-L9); no change. (3) Account evidence is unavailable (ids not filled, invalid, or a zero that is not a root caller; INSPECTED that this may happen, note §2.1; which arrangement, NOT VERIFIED): the request is refused (RC1); no change. Only a design that proposes to mint for the account in case (3) from other evidence, for example the uid the binding was registered for, changes point 1 on that binding | As K1 | IC2.4, IC3.7 |
| T-C8.3 | C8 point 3 | Local uid 0 has no AFS powers | Keeps, to show: uid 0 gets root's own context and nothing more; a zero in a header that does not come from a root caller is not taken as root (INFERRED that a zero is not by itself evidence of root, note §2.1) | Same; this is where a zero header id on a namespaced connection lands | Same | IC3.7 |
| T-C13 | C13 | A handle carries its context, generation and rights at open; a passed descriptor keeps exactly that | Keeps, to show: a handle opened in a scope is bound to the scope's context; passing it delegates that open and nothing else | To show the same, and one thing more: a fresh lookup or open relative to a passed directory is a caller operation (C7 point 2; C18 point 3). It arrives on the opener's connection with the same uid, so the connection alone does not establish that caller (IC3.9) | Same | IC3.5, IC3.9 |
| T-C15 | C15 | What revocation guarantees by access path; two contexts mapping one node; the per-kernel gate | To show (F10): points 3 to 6 hold when the two contexts have the same uid on one mount. The kernel's caches are keyed without any notion of a scope (INFERRED, note §2.1) | To show the same cases with one connection per scope. A copied or bound view shares the filesystem and its caches (INFERRED); whether a separately created filesystem separates them is NOT VERIFIED (note, "Evidence against each candidate"). No cache separation is assumed | As K1 | IC8.3; EX10 |
| T-C16 | C16 | Record first; a fenced reply is never served; check at submission | Keeps, to show: a scope's end, a withdrawn membership and a withdrawn policy are revocations the core records before any event, and the submission check covers them. A change the core never learns of cannot be fenced: the design lists which changes it records (IC4.3) | Same, for a request outstanding on a scope's connection when the scope ends | Same | IC4.3, IC14.9 |
| T-C18 | C18 | Cache state is private to each context; nothing private crosses; an ambiguous caller operation is served per context or refused; after a restart nothing is attached without positive evidence; journal and recovery records belong to the durable owner | Keeps, to show: two scopes are two contexts under point 2; point 4's refusal is the rule for a request whose scope cannot be established (IC3.3); point 7's restart rule covers scopes; point 9 is kept as written, so records follow the durable owner across scopes (IC8.1, third exception) | Same | Same | IC3.3, IC8.1, IC13.6 |
| T-C40 | C40 | One context id; its local parts are attested, never asserted; a token is bound to the context attested for the connection that delivered it; the daemon never reads a credential cache; the durable owner | To show: the scope is a local part of the key and is attested (point 2); the control connection's scope is the opener's at connect (point 4; AE-C); a process-set value never changes the key or the binding (F14); the durable owner (points 6 to 8) has no scope in it and is unchanged | To show the same. The channel answers the filesystem path only: the control connection still needs the connecting process's scope by another route (INFERRED from note §2.7 and §2.9), and the two must agree (IC6.7) | To show: registration data is attestation about the connection, and anything in the message is an assertion (point 4) | IC2.1 to IC2.3, IC4.4, IC6.1, IC6.2, IC6.7 |
| T-C42 | C42 points 4 and 7 | Sign-out or a deliberate removal ends the authorisation and a restart cannot undo it; reacquisition is a durable state per durable owner and cell | Keeps, to show: a scope's `unlog` removes that scope's token and withdraws reacquisition for its durable owner in every scope of that owner; scopes with another AFS identity are another owner and are untouched; a scope's end is not a sign-out (IC5.4's four lifetimes) | Same | Same | IC7.1, IC7.2 |
| T-C43 | C43 | A token sender authenticates the daemon before it reads or sends a credential | Keeps, to show: every new sender (a hook, an agent, a wrapper, a scheduler step) makes the two-part check before its first read of credential material | Same | Same | IC6.3 |
| T-C44 | C44 | One IPC framework; the control endpoint gains only new messages and optional fields within a major version | Keeps, to show: scope operations are additions of that kind | Same | Same | IC6.2 (the design text) |
| T-C45 | C45 | The control endpoint's caller is the peer the operating system reports; a binding is made only from a daemon-owned registration | Keeps, to show: no named scope in a message overrides the peer's attested context. Point 1 fixes the caller as the reported peer; it gives a transferred connection no exception of its own (IC6.6) | To show: every per-scope mount is a binding from the daemon's own registration, with a one-time binding capability (point 3), whoever performs the mount call | To show: registration does not become a second way to name a caller | IC6.2, IC6.6, IC9.2 |
| T-L1 | L1 | A layer holds no authority: it never decides or caches an access decision, never acts on a request with no caller except through a handle or binding, never sees a token, never waits without a deadline | To show: a remembered answer to "which scope is this pid in" is not a cached access decision held by the layer; the lookup has a deadline | To show: the same for the per-scope bindings | As K1 | IC2.1, IC4.1 |
| T-L3 | L3 | Every `/afs` mount is `nosuid,nodev`, and "the mounting unit passes both flags itself"; set-id bits are cleared and no device node is presented; a test shows a set-uid file grants nothing | Keeps: one mount, as today | To show, for every per-scope mount: both flags in force, passed by IronAFS's own step; the attribute mapping unchanged; point 3's test on a per-scope mount. **K2-u changes point 1 unless that is shown:** its mount is made through the distribution's set-uid helper, and L3's "Why" says the helper's limits do not bind a filesystem running as root. What the helper enforces for a user's mount is not in the note (OP-12). If IronAFS's own step cannot be shown to pass both flags and have them in force, K2-u needs a superseding ADR for L3 | — | IC9.5; EX5 records each test mount's flags |
| T-L4 | L4 | No writeback cache; mapping rules; the kernel's own permission checks are never used | To show (F10): with two scopes of one uid, every write is still attributable through its handle, and the mapping gate (C15 point 5) passes for that case | To show per mount | As K1 | IC8.3; EX10 |
| T-L9 | L9 | Where reads or writes arrive with no caller and no per-open handle, a mount serves one user | Not triggered while FUSE reads and writes carry a per-open handle (C13 point 2). To show: nothing in the candidate removes that | A per-scope mount takes L9's shape by choice. To show its three points for a scope: the binding is registered for one owner uid and one scope; an operation with another uid is refused, uid 0 included; items stay bound to their generation | — | IC3.6, IC3.7, IC3.9 |
| T-N4 | N4 | No anonymous fallback after authenticated intent; markers per durable owner; an unreadable marker store fails closed | To show (F11): a scope with no token (new, failed `aklog`, after a restart) sends nothing anonymously and gets `TokenRequired` wherever point 2, 4, 9 or 10 applies; it never gets the default context's token | Same | Same | IC3.4, IC7.3; EX14 |
| T-O9 | O9 | Audit comes only from the daemon; each event carries the local user and the AFS principal; token set, renewal and loss are audited | Keeps, to show: a token set, renewed, lost or removed in a scope produces the daemon's audit event, carrying that scope's AFS principal and the local user, not the default context's; no hook, agent or wrapper can cause one. Adding a field to point 3's list would change a Firm text (OP-9) | Same | Same | IC13.9 |
| T-O16 | O16 | A user sees only the state of the context the request comes from; an administrator sees all; pending and recovery records have four permissions, by durable owner | Keeps, to show: a user-level `tokens`, status or diagnostic shows the caller's attested context only. Showing a user the account's other scopes would change point 1 and needs a superseding ADR. Point 5 is kept as written: record permissions follow the durable owner, not the scope | Same | Same | IC6.5, IC8.1 |
| T-O19 | O19 points 1, 3, 5 (the directive's meaning), 6, 7 | The envelope; what makes a policy incompatible; the unmanage directive; whole-policy validation | Keeps, to show: the feature's setting is validated with the whole policy; the cases of IC14.3 follow these points | Same | Same | IC14.1, IC14.3, IC14.8 |
| T-O22 | O22 | The security invariants, at every setting | Keeps, to show, point by point: 1, no cross-user leak (IC5.3, IC8.1); 3, no silent wrong answer: a refusal is an error, never an empty or partial success (IC3.3); 5, nothing unauthenticated or more weakly protected feeds an authenticated path (IC3.4 for what is sent; IC8.7 for what is returned); 6, no secret persisted (IC7.4, IC11.2); 7, what is read from `/proc`, from the session manager, from a hook's arguments or from the environment is untrusted input, decoded with bounds (IC13.10) | Same | Same | IC3.3, IC3.4, IC5.3, IC7.4, IC8.1, IC8.7, IC13.10 |
| T-O23 | O23 | Who the client defends against | **Changes:** a positive C supersedes O23 to add the row for the account's own sessions and jobs (ADV-C), with its defences and its residual (section 2; #276). No defence against ADV-H is claimed; that would need a further supersession and a measurement (IC8.2) | Same | Same | IC8.2, IC15.3 |
| T-O24 | O24 | No long-lived IronAFS service runs as root; the exceptions are the minimal mount step and the installer | To show: the daemon reads what it needs of callers without root. Whether it can is NOT VERIFIED, file by file (note §2.2); EX2 measures it | K2-p: privileged work per login or job. To show that it is not a long-lived root service and that it stays within "the minimal mount step", or name the superseding ADR (OP-10) | — | IC9.3, IC13.3 |
| T-O25 | O25 | No secret in a dump; every process that holds credentials, or data beyond the invoking user's own, has dumps disabled from start to exit | To show for every process the design adds; for code loaded into a login program, F17 | Same | Same | IC10.5, IC13.4 |
| T-O46 | O46 | A cross-context leak fails acceptance and is never waived; the one exclusion is the uid-reuse residual; a mode is withheld where the rule cannot be shown | Keeps. A residual in scope-identifier reuse would be a second exclusion and needs O46 superseded (F7). The uid-reuse case must stay inside the existing exclusion (F8). A path on which a leak cannot be excluded is made unreachable or the mode is withheld there (point 3); calling it unsupported is not enough (IC15.4) | Same | Same | IC5.9, IC5.10, IC8.1, IC15.4 |
| T-0005 | ADR 0005, points 1.1, 1.2, 1.5, the closed list, 5.6, 5.7, 6 and 7 | `unsafe` only in `ironafs-os` until another binding crate's ADR is accepted; a safe public API with no raw pointer and no foreign type; every site meets point 6; a new foreign item, site, constant or target is accepted by the owner before its code | Reading `/proc` files needs no site. A process reference opened by number is a new site (a new row, and a new kind of call under C5 point 5). A query to the session manager through its library would be a new binding | Using row 15 unchanged inside a namespace that already exists changes no row. Making or entering a namespace is a new site. A per-scope mount with other options than row 15's typed list changes row 15 | A peer process reference adds an option constant and a returned descriptor to row 13: an amendment of that row | IC9.4, IC10.3; section 11.1, point 3 |

**Ruling on T-C8 (F13, F24; for the owner's acceptance, OP-1).**

- C8 point 1 lists what a layer presents for each operating system. For
  FUSE it says "the uid in a FUSE request header".
  `docs/specs/vfs-contract.md` 5.3 point 1 (draft; #67) restates it and
  adds: "A uid on a shared binding is always accepted: the core finds or
  creates its context".
- This plan takes the stricter reading. A design that, on a shared
  binding, selects a context or refuses to mint one on evidence beyond
  the header uid changes what point 1 lists. It needs a superseding ADR
  for C8 point 1, with the matching change to the VFS contract's 5.3
  point 1. That the principle of point 1 ("the operating system's own
  statement of the caller") is kept is not enough: a Firm text changes
  only by a superseding ADR (`docs/adr/README.md`).
- **It reaches every candidate.** K1 and K3 select on the shared binding
  by pid. K2 leaves the shared binding in place for processes in no
  scope, and that binding must refuse a process meant for a scope
  (section 7), which the header uid alone cannot show. So every positive
  C carries this supersession.
- **It reaches experiment code too.** A server that decides which reads
  succeed from more than the header uid on one binding performs the
  operation this ruling covers, whether or not it holds tokens and
  whether or not it ships. #275's F24 gives no exemption for code that
  is never merged, and none is claimed here. Section 11 therefore splits
  each affected experiment:
  - an **observation arm**, which records what the operating system
    reports and the attributed context for each request, and serves
    every request alike. It decides nothing, mints nothing and complies
    with C8 as it stands;
  - a **served arm**, which answers differently by scope. On a shared
    binding it waits for the supersession, which is then a decision of
    its own, earlier than and separate from C, with its own design issue
    (not filed; DF7), evidence, review seats and owner acceptance. On
    one binding per scope it complies as it stands, in the three cases
    T-C8's K2 cell lists.
- **One governing rule (F24; OP-1).** #275's F24 gives A the settling of
  this question. The strict reading above is the criterion this
  document carries. It is settled when A is accepted: by A's class S
  design review and security review of this text, and the owner's
  acceptance. If those seats rule against the strict reading before A
  is accepted, this ruling, 11.1 point 2, BG9, BG11 and DF7 are
  rewritten in A and re-reviewed. Once A is accepted with it, there is
  no owner-only alternative: served-arm code for a shared binding is
  written only after the supersession is accepted, or after a named
  change to this criterion under #275's stage C rule (the same class S
  and security seats, and the owner's acceptance).
- What each arm can settle: an observation arm can exclude a candidate,
  and can show that its attribution is right in every planted case. Only
  a served arm shows both identities used through the mount with
  distinct allowed and denied results (F12). A positive C needs the
  served arm's executed result.
- Suppliers: the VFS contract's specification is #67 (a draft). The
  contract change and the supersession's design issue do not exist
  (MISSING; DF7).

### 4.2 Working decisions a candidate relies on or changes

| Ref | Decision | The rule, in short | What a positive C changes, and how | Tested by |
|---|---|---|---|---|
| T-C41 | C41 | Points 2 and 3: every session of one uid is one context; no PAGs. Point 4: when the account's context ends (the uid's last session, the agent's exit, a changed account instance, after any linger), the account-instance check, and the uid-reuse residual | Every candidate changes points 2 and 3 for Linux hosts with the feature on. C41's "Revisit if" names only a per-session marker carried with each request that a process cannot forge; the note found none (note, "Answer"). So the amendment rests on the README's other ground, "new evidence contradicts it": B's executed results. Point 4 is kept as written for the account's context and for the residual that O22, O23, O46 and O48 cite. The amendment adds a scope's own end beside it, because a scope can end while the account's context lives (one job ends, another runs): IC5.4. C18 points 2, 5 and 7 (Firm) take their reach from C41; whether an amendment may widen that reach, or a superseding ADR is needed, is OP-2 | IC5.4, IC5.10 |
| T-C4 | C4 | The crates and their dependency rules | Changed if a new binding crate is needed. R2 needs one (T-0005, IC10.3): C4 names it first, and it gets its own ADR (ADR 0005, Context and point 1.1) | IC9.4 |
| T-C5 | C5 point 5 | What `ironafs-os` holds | Changed with any new kind of call (its own "Revisit if"): a process reference by number, a namespace call | IC9.4 |
| T-C7 | C7 | Three kinds of operation | Relied on: IC3 classifies by them. Unchanged | IC3 |
| T-C14 | C14 | Suspension, resumption and revocation | Relied on for handles when a scope's token changes or the scope ends. Point 3 revokes a handle when its token is deleted; a scope's end deletes its token, so its handles are revoked under that existing cause (IC5.4). A design that wants handles to outlive their scope would amend point 3 and change IC3.5 by a named change | IC3.5, IC5.4 |
| T-C17 | C17 | The invalidation stream: events per node, acknowledged per binding; what happens when a purge cannot be completed | Relied on. With more than one binding (K2), a break or a local change must reach every binding that holds the node (C16 point 4); acknowledgement and overflow are per binding (points 2 and 6). A failed purge is not per binding: on Linux the node answers `Stale` in **every** binding, its handles are revoked in every context, and nothing else is touched (C15 point 6; C17 point 5) | IC8.6 |
| T-C27 | C27 | Budgets are per local account | To show or amend: two scopes of one account share the account's budgets, which by themselves do not separate them | IC13.5 |
| T-C42w | C42 points 1 to 3, 5, 6 | Tokens in the daemon's memory; `aklog` runs as the user | Relied on. Unchanged. Whether a hook's command runs as the user depends on the program that invoked PAM and where in its run (INFERRED, note §3.2); a route shows point 2 holds on each login program it supports | IC10.2, IC11.3 |
| T-L5 | L5 | Kernel caches start off | Relied on for F10. Its "Revisit if" speaks of two-user isolation; the two-scope case is added by amendment if a setting is relaxed | IC8.3 |
| T-L7 | L7 | Point 1: one shared mount made by a small privileged unit. Point 2: no set-uid helper, no edit to the host's FUSE configuration, the daemon sandboxed. Points 3 to 5: a dead mount fails every access; detach and replacement over an empty, access-denied mount point; containers get `/afs` from a shared host parent | K1, K3: to show the lookup works from inside the sandbox (EX2). K2: changes point 1 (more than one mount) and, for K2-u, point 2 (the set-uid helper; and `allow_other` for users is host FUSE configuration, INSPECTED, note §2.1). K2-u without `allow_other` also changes L5 point 1. K2 must also show points 3 to 5 for every per-scope mount: after the daemon exits, each fails loudly and none shows local files; replacement is serialised per mount; a container's view follows. By amendment; an experiment arm of IronAFS's own that mounts that way waits for it (EX5; DF9) | IC8.6, IC13.2 |
| T-O17 | O17, O18 | Layered configuration; policy locks its keys | Relied on. The setting's layer is IC14.2 | IC14.1, IC14.2 |
| T-O19w | O19 points 2, 4, 8 to 10 | Unknown keys; the four states; last good policy | Kept or amended as IC14.8 says | IC14.3, IC14.8 |
| T-O26 | O26 | How dumps are disabled | Relied on; a new process kind adds to point 2's practice | IC13.4 |
| T-O36 | O36 | The login service; no PAM module; the aliases | R2 changes point 3. A `pagsh`-compatible command changes points 6 and 7. Both by amendment (PR9) | IC10.3, IC14.5 |
| T-O37 | O37 | Packaging | Changed for any new unit, hook or package | IC14.5 |
| T-O48 | O48 point 4 | The acceptance cases | The case "two AFS identities of one account, as two contexts" does not say whether the identities are held at once or in one cell (note §7). IC8.5 requires C to state the Linux form. This plan does not choose the reading | IC8.5 |
| T-O50 | O50 point 3 | What M2b holds | Changed if D's work enters M2b or a later phase | — (a plan, not a behaviour) |
| T-L37 | L37 point 1 | The tier-1 Linux rows | Relied on for venues. Unchanged | IC16.3 |

## 5. Per-component inventory, per candidate and route (P13)

"Today" means the planned design: the daemon holds every user's tokens,
runs under its own unprivileged account in a sandbox, and keeps no secret
in a memory image it controls (C42, L7, O24, O25). None of it is built
(#275, "Today"). Every cell is a claim the candidate or route owes
(PROPOSED), not a result. Where the note leaves a fact open, the cell
gives the alternatives, the exposure of each, who supplies the evidence,
and the gate: a route is not considered in C while a cell it depends on
is still open. The chosen design's inventory is reviewed in C.

| Component | Applies to | Runs as | Privilege, and when | What it reads of other processes | Credentials and other users' data it can reach | What its compromise exposes, against today | Open, with supplier and gate |
|---|---|---|---|---|---|---|---|
| `ironafsd` | all | its own account, sandboxed (L7 point 2) | none, or see the last column | K1, K3: for each request, the caller's grouping by pid; never its environment or memory (IC13.2). K2: nothing by pid on the filesystem path; on the control path as K1 or K3 | every context's tokens, as today | As today for tokens. Added: the map from processes to scopes for every account | Whether its account may read each file without a capability is NOT VERIFIED, file by file (note §2.2). Alternatives: (a) readable as is: no added exposure; (b) only with a capability that passes the ptrace read check: the same capability also opens other users' memory maps and environments to a compromised daemon, which is added exposure the design must state (IC13.1) and O24 must allow. Supplier: EX2. Gate: K1 for a grouping is considered only with (a), or with (b) stated and accepted |
| The privileged mount step | all; K2 changes it | root, short-lived (L7 point 1) | the mount call | none | none | K1, K3: as today. K2-p: it runs per login or job and takes inputs from the login path (a user name, a path, a scope), so a flaw in its input handling is a root flaw per login | Whether per-login runs fit O24's exception (OP-10). Gate: K2-p is considered only once that is ruled |
| The distribution's set-uid mount helper | K2-u | root, set-uid, started by the user | the mount call, for a user's mount point | none | none | Not IronAFS's code. New against today: the design depends on it and on the host's FUSE configuration (L7 point 2) | What it enforces (OP-12). Gate: T-L3 |
| The `afs` command, the aliases, and a scope entry point | all; R5 | the invoking user | none | none | the user's own Kerberos credentials (C42 point 2) | As today: what the user could already do. With the feature off an entry point does nothing (IC14.5) | none |
| The per-user login service | all; R3 | the user, in the user manager | none | the session manager's events for that user | the user's own Kerberos credentials | It sits outside every login's scope (INFERRED, note §2.6). If it may install into a scope, its compromise reaches each scope it may install into; if it may not, scopes get no automatic renewal from it | Which scopes it may install into, and under what delegation (IC11.3). Gate: stated before C for any design that renews through it |
| A program run by `pam_exec` | R1 | the real uid of the program that invoked PAM, at the point the module is called: root where that program has not yet changed to the user, the user where it has (INFERRED, note §3.2; which program does which is RELAYED, note §3.1) | (a) root for its run: IronAFS code as root at each login, taking the PAM environment, which the user controls (INSPECTED, note §3.2); (b) the user: none | none needed | (a) whatever root can reach; it must not touch the user's password, and it changes to the user before any Kerberos step (C42 point 2); (b) the user's own | (a) new against today: a root compromise per login; (b) as the `afs` command | Which case holds per login program (note open point 11). Supplier: EX12. Gate: R1 is assessed per login program, not once |
| A PAM module in Rust | R2 | inside the login program (sshd, `sudo`, `su`, the display manager), with its privilege at the call (INFERRED, note §3.1) | that program's, for the session calls | none needed | whatever the login program holds at that point, the user's password and delegated credentials included; the module must not read them (C40 point 5) | New against today: IronAFS code inside a privileged login process. A memory-safety or panic flaw there is a flaw in the login program. Its entry points take raw pointers from the PAM library, so its public boundary is not `ironafs-os`'s safe one (T-0005). Its dump state is the host program's, not IronAFS's to set (F17) | Whether `unsafe` is needed at the interface (NOT VERIFIED, note §3.2; DF6). The host's dump state per login program: whether each can produce a memory image while a session module runs, and across its privilege changes. Supplier, before C: EX12c, a measurement on stock login programs with no IronAFS module. If EX12c cannot obtain it for a login program, R2 is withheld for that program (IC10.5), and that is recorded as an observation that cannot be obtained. D's marker test then qualifies the built module; it does not decide eligibility. Gate: IC10.3's approvals and EX12c's result before R2 is considered |
| An unprivileged agent that receives a session | R2, R3 | (a) the user; or (b) the daemon's account | none | (a) none; (b) as the daemon | (a) the user's own; (b) as the daemon | (a) as the `afs` command, plus whatever scopes it may create for that user; (b) a second process with the daemon's reach, which O25 then covers | Which of (a) and (b). Gate: stated before C |
| A scheduler hook | R4 | root, or the job's owner, by scheduler and hook (INSPECTED, note §3.4) | as the scheduler runs it | none needed | As root: whatever root reaches on the execution host, including, where the scheduler keeps them there, the stored credentials of every user whose jobs run on it. As the owner: the job's own Kerberos credentials where the scheduler supplies them | As root: IronAFS code as root once per job, with inputs the job's owner controls (job variables, the job's environment); a flaw is root on the node and reaches every job's credentials there. As the owner: as the `afs` command; and a hook under the owner's uid is not thereby a member of the job (NOT VERIFIED per scheduler, note §3.4), so it may act outside the job's scope | Hook membership; which hook events can run as the owner on the scheduler OP-7 names. Supplier: EX13a. Gate: R4 is assessed per scheduler and per hook event, and a root hook is considered only with its reach stated |
| The site's own stock modules and scripts | R6 | The stock module: inside the login program, with that program's uid at the call: root where the program has not yet changed to the user, the user where it has (INFERRED, note §3.1; which program does which is RELAYED). A site script a module runs: root, for the one documented case (the instance script of `pam_namespace`, INSPECTED, note §2.7) | That of the login program at the call; root for the script | None by IronAFS. What a stock module reads is the distribution's | That of the login program at that point: the user's password and delegated credentials are in reach of any module in the stack | Not IronAFS's code: a flaw in a stock module or a site script is a flaw of the host, with or without IronAFS. What IronAFS adds is reliance: if the daemon took their result on trust, a wrong result would be a wrong scope. It does not: it verifies the result from attestation (IC9.2), so a compromised or misconfigured module can deny a scope but cannot grant one | Which uid each login program gives a session module (note open point 11). Supplier: EX12. Whether a FUSE mount can be set up from the instance script, and its teardown (NOT VERIFIED, note §2.7). Supplier: EX5. Gate: R6 with K2 is considered only once the second is known |
| The registering process | K3 | the user: it is the process that wants a scope, connecting for itself | none | none | its own | A forged or replayed registration obtains only what IC2.2 allows: nothing beyond what was attested for that connection | none |
| A helper the kernel runs for a key request | K3, only if it registers through the request-key route (note §2.3) | not stated on the pages read (NOT VERIFIED, note §2.3). Alternatives: (a) root; (b) the requesting user | (a) root per registration; (b) none | the requester's keyrings, which the kernel passes it (INSPECTED, note §2.3) | (a) whatever root can reach; (b) the user's own | (a) privileged IronAFS code started by any user's act; (b) as the `afs` command | The helper's account (note open point 6). Supplier: EX3. Gate: this route is not considered until it is known |

Rules the inventory must meet are IC13.1 to IC13.8. A's security review
reads this table for every route, not only a favoured one (IC10.2).

## 6. The criteria

Each of P1 to P14 is a criterion group with the same number: P3 is IC3.
IC15 to IC19 come from the findings map, the failure cases and the
parity section. For each row:

- **Adversary** is from section 2. "All" means ADV-U and ADV-C. "O46"
  means the row applies O46 point 1 to whoever causes the leak and names
  no adversary (section 2).
- **Falsified by** is the observation that proves the criterion false. A
  criterion is never rewritten to pass after it is falsified (#275,
  stage C). Where a criterion requires the design to state something,
  the absence of that statement falsifies it at the stage that owes the
  text.
- **Stage** is the stage that owes the proof. A: settled by this
  document. B: a deciding experiment (section 11). C: the decision's
  design text and trace, checked by C's reviewers. D: qualification on
  each claimed row. Where two stages are named, the first decides and the
  second qualifies.
- **Prerequisites** name the supplier at the first criterion that
  consumes it. "Spec" is a specification supplier; "code" is working
  code an observation needs. MISSING means needed and not available; "to
  be filed" means no issue exists in the sources read. A supplier with
  no issue is not a blocker link yet: section 13.7 lists what must be
  filed.
- Each group ends with its **residual**: what stays true even when every
  row holds (F9).

**Suppliers.** Short names used in the tables.

| Short name | Specification supplier | Working code, and its supplier |
|---|---|---|
| test mount | `docs/specs/fuse-codec.md` (#92, draft) | The test FUSE server of BG2 (section 12): experiment code over `crates/ironafs-fuse`, which is a codec only (INSPECTED). It has no invalidation notifications and no directory listing: the codec's notification encoders and READDIR's reply records are not written yet (`fuse-codec.md` §2 point 2 and 5.8), so nothing that needs a purge, or a listing, can run on it |
| Linux layer | `fuse-codec.md` (#92); `docs/specs/vfs-contract.md` (#67, draft) | The `/dev/fuse` driver, the mount and the notifier (planned as M2a-30 and M2a-31 in `fuse-codec.md`; no issue numbers in the sources read: to be filed). MISSING |
| control endpoint | The endpoint: #70. The framework: #62, with blockers that gate the paths this feature uses (`docs/specs/local-ipc.md` 13.1; `local-ipc-resources.md` 13.1): **B5** every secret-bearing row, so token install; **B1** every handler's use of the commit claim, so install and `unlog`; **B3 and B6** the client's receive path for replies, parts and events, so every command, hook and agent; **B7** the client's receive path for mandatory events and the client's request deadline, so every client: every command, hook and agent, whether or not it consumes a mandatory event; **B4** any endpoint with a mandatory event row; **B8** the per-caller charge and the handler's working-set reservation, so every handler this feature calls (install, `unlog`, listing, status) and IC13.5. B2 gates the adapter endpoint, which this feature does not use on Linux | The IPC implementation (#95), which may not start on a gated section; the control endpoint's implementation (MISSING; to be filed) |
| token path | The rxkad route and `aklog` (O50 point 3; no specification in the tree) | The token store, the markers of N4, `aklog` in the `afs` command, the login service (M2b). MISSING; to be filed |
| authenticated read | `docs/specs/rx.md` (#55, draft), `docs/specs/vl-fs-read.md` (#65, draft) | A working authenticated read through the mount: Rx, the VL and FS read clients, rxkad, the cache. MISSING; to be filed |
| test cell | ADR 0004 L40. Its point 3 gives two local users, each mapped to one principal | The test-cell fixture (#47). For this feature it must also give **one local account three principals** in one cell (one for the default context, one each for two scopes), each with a file only it may read, and a way to obtain each principal's Kerberos credentials from that account. L40 point 3 does not provide that: an extension of the fixture, with no issue (MISSING; to be filed) |
| policy: reader | `docs/specs/config-schema.md` (#93, draft) 5.1: finding and reading trusted files is the caller's | MISSING; to be filed |
| policy: validation | `config-schema.md`, part (c): the envelope, the four states | MISSING; to be filed |
| policy: reload | `config-schema.md`, part (e) (planned as M2a-73) | MISSING; to be filed |
| policy: last good | `config-schema.md`, part (f) | MISSING; to be filed |
| venue | — | A disposable machine with the booted kernel of a tier-1 Linux row (L37 point 1), as section 11.1 says |

### IC1. No kernel code (P1)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC1.1 | The design needs no kernel code: none of IronAFS's own, and none it would have a site install. Kernel code means anything loaded into the kernel that the distribution's kernel package did not ship: a module, or a program loaded into the kernel at run time. This is the overview's constraint 1 ("No kernel code and no third-party driver"), which is wider than P1's "of IronAFS's own" (OP-3) | — | The design's component list, or any experiment's setup, contains such an item | C | none |
| IC1.2 | It needs no third-party driver, and no kernel feature that a tier-1 row's shipped kernel lacks or disables by default without the design saying so | — | A claimed row where the mechanism works only after a kernel feature is added or a default restriction is lifted, and the design does not name it as a deployment condition (PR3) | C; D | venue |

Residual: none.

### IC2. Identity from attestation (P2)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC2.1 | Every input that selects the context of a request or a control connection is listed, and each is something the operating system attests for that request or connection (C8, C40 point 2). The decision is the core's (C2) | All | An input on the list that a process of the account can set for itself or for another process; an input used and not listed; no list | C (the list); B (EX1 to EX5 test each input) | test mount; venue |
| IC2.2 | An assertion never grants an identity and never moves one (F14). Hold every attested input fixed: then no value a process sets about itself (a variable, an argument, a named scope in a message, a marker it can create, link or copy) changes the context id a request is served under, or the context a delivered token is bound to (C40 points 3 and 4). A preference may only do what the trace shows stays within one already established context | All | **Before and after:** with the attested inputs unchanged, a process changes a value it controls, and the context id recorded for its next request, or the context that receives its next token, differs from the one recorded before. That includes a switch between two contexts both established for the account | C; B (EX3 for markers, EX8 for a named scope) | venue; code: `ironafs-os` row 13 (present, INSPECTED: `crates/ironafs-os/src/linux_peercred.rs`) |
| IC2.3 | Any authority other than the kernel that the design relies on (the session manager, the user's service manager, a scheduler's daemon, the PAM stack) is named, with what it attests, who can make it say something false, and why it is as trustworthy as the operating system for that statement. It is admitted only through section 4's trace | All | An authority used and not named; a named authority that a process of the account can make state a false membership (EX3, EX4) | C; B | venue |
| IC2.4 | The real minting path is traced (F13), for both kinds of binding. **The shared binding:** from the request header to the context, through `vfs-contract.md` 5.3 point 1, which today accepts any uid and finds its context from the uid alone; the design shows where the scope enters, and where a process meant for a scope is refused (RC5). **A per-scope binding**, if the design has them: how it is registered for one uid and one scope, and what it refuses. The design carries the superseding ADR that T-C8's ruling requires | All | A path from header to context, or to refusal, that the trace does not show; a context selected, or a refusal made, from more than the header uid on a shared binding with C8 point 1 unsuperseded; a shared binding that mints the default context for a process meant for a scope | C | Spec: VFS contract (#67). Its change and the supersession: MISSING (DF7) |

Residual: an authority admitted under IC2.3 is trusted as far as the
design shows; its own compromise is the administrator's domain (O23).

### IC3. Every request has a defined result (P3)

One rule per request (F28). A request is classified in two steps, in
this order, and takes the first row that applies.

**Step 1: the kind of operation (C7).** A handle operation is IC3.5. A
binding operation is IC3.6. Every other operation is a caller operation
and goes to step 2. A lookup or an open relative to a directory that
was passed from another process is a caller operation, not a handle
operation (IC3.9).

**Step 2: a caller operation, checked in this order.**

| Order | Ref | Check | Result, as an observer sees it | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|---|---|
| 1 | IC3.7 | **Is there caller evidence?** Not if the header's ids are not filled or are invalid (note §2.1), or if the design cannot tell that case from a real value. A zero is not by itself a missing caller: a real root process is a caller, with root's own context and no AFS powers (C8 point 3). The design shows, from EX1's results, how a genuine zero id is told from unavailable evidence | No evidence: **refused** (RC1), as the next row defines refusal | All | A request with unavailable caller evidence served under any context; a real root caller refused where the design claimed to tell the two apart | B (EX1 finds the cases; EX9 plants one); D | test mount |
| 2 | IC3.3 | **Can the requester's scope be established** at the authorising event (IC4.3)? Not under any condition RC1 to RC11 (IC14.6) | **Refused:** an error reply, with no data, no attributes, no names, no success with an empty or partial result (L1 point 2; O22 point 3), and nothing sent to a fileserver for it, under any token or anonymously. C18 point 4 offers "serve each context its own item" or refusal; here only refusal applies, because no context has been established to own an item | All | Such a request answered with anything but an error; or any outbound call made for it | B (EX7, EX9); D | test mount; for outbound calls, D: authenticated read |
| 3a | IC3.1 | Established in scope S | Served under S's context and no other, subject to row 4 | All | A request by a member of S served with the default context's token or state, or another scope's | B (EX9); D | test mount |
| 3b | IC3.2 | With the feature on: positively established, for this fresh request, as in no scope and not meant to be in one (section 7, M6) | Served under the account's default context, subject to row 4 | ADV-C | The default context given under any of RC1 to RC11; or an ordinary process on a supported path that cannot be established as in no scope (F3) | B (EX4, EX6); D | venue; test mount |
| 4a | IC3.4 | The context chosen in row 3 holds no token for the cell, and N4 applies: the context or its durable owner has selected an authenticated identity for the cell (points 2, 4, 9), or the marker store is unreadable (point 10). This covers a scope that is new, whose `aklog` failed, or that follows a daemon restart (F11); where N4 leaves a tokenless scope's intent open, it is treated as holding the marker | `TokenRequired`. No anonymous request is **sent**, whatever reply would come back. Never another context's token | All | An anonymous call observed on the wire for such a request, even one that returns an error; anonymous data returned; data under the default context's token returned to a process in a tokenless scope | B (EX14, a model, which also records outbound identity); D | D: token path; authenticated read; test cell |
| 4b | IC3.10 | The context holds no token and N4 does not apply: no marker of its durable owner for that cell, and a readable store | The cell's `anonymous` policy applies, as with the feature off (N4 point 5; C19, C20) | — | A tokenless scope with no authenticated intent treated differently from a tokenless default context | D | token path |
| 4c | — | The context holds a token | Served under that token (C13, C14, N4 point 1) | — | Covered by rows 3a and 3b | — | — |

**Handle and binding operations, and the test rule.**

| Ref | Request | Result | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|---|
| IC3.5 | A handle operation: read, write, read directory, commit and the other operations of C7 point 3, on an open handle | The handle's authority: no more than the grant at open, intersected with current rights, lost when C14 revokes it. A scope's end deletes its token, which revokes its handles (C14 point 3; IC5.4): no handle outlives its scope. A passed handle carries exactly that grant, whoever holds it, in any scope or in none (C13 point 4; C18 point 3). This is the one way a process outside a scope legitimately uses a scope's authority | All | A handle that gains authority when passed to a process in another scope; a handle that serves any operation after its scope's token is removed or its scope ends | D (C13's own tests, with two scopes) | Linux layer; token path |
| IC3.9 | A fresh lookup, open, create or other caller operation **relative to a passed directory handle** | A caller operation: it goes through step 2 with the requester's own caller evidence, and gets what the requester's own context is entitled to. So a recipient established in scope B that opens a child relative to a directory passed from scope A is served under B: allowed if B's rights allow that child, denied if not. It is refused only where step 2 refuses: no caller evidence (RC1), a scope that cannot be established, or, for a channel candidate, arrival on a scope's channel from a non-member (RC7). It is never served on the strength of the directory handle, and never because of the connection it arrives on | All | A process outside scope S, holding a directory passed from S, opens a child by a relative path and is served under S; or a recipient entitled to the child under its own context is refused on a shared binding | B (EX5, EX9: the passed-directory arm); D | test mount |
| IC3.6 | A binding operation | No caller; it only releases or flushes what the binding holds (C7 point 4, L1) | All | A binding operation that uses a token or changes data | D | Linux layer |
| IC3.8 | Each result above is asserted by a test, and the tests tell an account-level fallback apart from a scope (P3, last sentence; F12) | — | A test suite that passes when every request is refused, when every request falls back to the default context, or when an ended scope goes on being served: the planted controls of EX9 | B (EX9) | test mount |

Residual: a process holding a passed handle uses the opener's grant
until the handle is closed or revoked. That is deliberate delegation
(C18 point 3), and it is the only one.

### IC4. No race (P4)

Section 10 gives the argument each row needs from what the operating
system documents. An experiment here is an attempt to falsify; a clean
run never closes a row alone (F5, F6).

**The authorising events.** Fixed here, in A, before any experiment.

- **AE-F, for a filesystem request.** For a candidate that looks the
  caller up: the daemon's establishment step for that request, made
  after it reads the request from the kernel and before it selects a
  context. **The step rests on one observation.** For each lookup
  variant the design names the single observation that fixes membership
  (one read of one value). Where it needs several values that can each
  change (the thread and its process, a grouping and the properties of
  that grouping, a grouping and the evidence of section 7.2), it shows
  from a primary source that the reads are a snapshot, or that a
  documented validation detects a change between them; where it can
  show neither, it refuses (RC4). Reading the same process each time
  (G1, G3) is not that: the process's grouping can change between reads
  (INFERRED, note §2.2). For a candidate that uses a channel: the
  request's arrival on its connection.
- **AE-C, for a control connection.** The opener's `connect`. The scope
  is the opener's membership at that call, and it does not change for
  the connection's life.

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC4.1 | The mapping from a request to its scope cannot be confused by pid reuse, by the requester exiting during the request, by threads (the header's pid may be a thread id, note §2.1), by pid namespaces, or by a request with no caller. Every read made after the request arrives has a deadline (L1 point 7) | All | A request attributed to a process other than the one that issued it, in any run, including a forced reuse; or section 10 lacks a documented guarantee for a step the mapping depends on | A (section 10: the argument's steps, and which lack a guarantee); B (EX1, EX7); C (the completed argument, passed by the security review) | test mount; venue |
| IC4.2 | Where anything is read after the request arrives, the design argues why the answer belongs to the requester, and a test plants a wrong attribution that the mechanism must catch | All | The planted wrong attribution is attributed to the wrong scope and not refused | B (EX7); D | test mount |
| IC4.3 | **Membership authorises a filesystem request at AE-F, and the result on each side of it is fixed.** (a) A membership change the process made, by an authorised entry, that completed before AE-F: the request is served under the new scope. (b) One that completes after AE-F: under the scope established at AE-F. (c) A withdrawal the core records before the reply is submitted (the scope ends, the policy is withdrawn, the membership is revoked, the token is removed): no reply is written under that authority; the request fails with an error (C16 points 1 and 3; C14). (d) One recorded after submission: the reply counts as delivered. (e) A change that falls between two reads of a step that needs more than one: refused (RC4), unless the documented snapshot or validation of AE-F applies. The design lists every way a membership can end, says which the core records and through what, and shows what happens to those it is never told of (IC5.9). A request is never served under a scope the requester held at neither AE-F nor by rule (a) or (b) | ADV-C | For one ordered sequence of events, two runs that serve different scopes; a request served under a third scope, or under a combination of facts that were never true together; in case (c), a reply written; a way of ending membership that is on no list | A (this rule); B (EX7, for K1, K3 and K2); D | test mount |
| IC4.4 | **A control connection acts on the opener's scope at AE-C.** The design shows, from a documented guarantee, that what it establishes for the connection is the opener's membership at `connect`, not a later one. A reference that names the opener without reuse is necessary and not sufficient: asked later, it reports the opener's current grouping (G10). Where the design cannot show that the opener's membership did not change between `connect` and its own establishment step, it refuses the connection's scope operations (RC2, RC4); it never acts on the later scope and never on the default context | All | With an independent record of the opener's scope at `connect`: a live opener connects in scope A, moves to B before the daemon establishes, and a token install, removal or listing on that connection acts on B, or on the default context. Also: the same after a planted reuse of the opener's number | A (section 10.3); B (EX8); D on the real endpoint | code: `ironafs-os` row 13; for D: control endpoint |

Residual: case (b) of IC4.3. A process that moves itself between two
scopes it is entitled to, while its own request is outstanding, has that
request answered under the scope it held at AE-F. Both scopes are its
own, and no other process gains anything.

### IC5. Membership and lifecycle (P5)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC5.1 | Which processes are in a scope is defined, including children, threads (a thread's cgroup can differ from its process's inside a threaded subtree, INSPECTED, note §2.6) and processes in other pid namespaces | All | A process whose membership the definition leaves open on a supported path | C; B (EX4) | venue |
| IC5.2 | How a process enters a scope, and with whose authority, is defined. Unauthorised entry fails. No process can put another, unrelated process into a scope | ADV-C; and O46 for a request the daemon then serves (IC15.2) | A process of the account, without the authorised path, is served under an existing scope, or makes another process be (EX3: a cgroup move where file permissions allow it, note §2.6; a keyring linked by serial, note §2.3. EX5: a namespace entered, or a path reached and admitted, note §2.7) | B (EX3, EX5); D | venue; test mount |
| IC5.3 | What crossing an operating-system identity boundary does is defined: `su`, `sudo`, a set-uid program. After a crossing to another uid, the process uses a scope's credentials only on attested authority for the new identity, or through a handle it already held (IC3.5). Parity never widens this: O22 point 1 and O46 point 1 allow one local user another's AFS authority only by handle delegation. The note found no single documented behaviour for PAGs here (note §1.3); where PAGs let a set-uid program use an inherited token (RELAYED), that item is knowingly missing (PR3) | ADV-U, ADV-C | A scope's credentials used by a different uid after such a crossing, other than through a handle opened before it | C; B (EX4); D | venue |
| IC5.4 | **Four lifetimes are kept apart**, and the design states what ends each and what survives it. (1) **A scope:** ends by its own defined event (its job or login ends, its user ends it). Its token is deleted and its grants stop; its open handles are thereby revoked, under C14 point 3's existing cause, and none stays (IC3.5); processes that outlive a login in its old grouping (INFERRED, note §2.6) and lingering services have a stated disposition. (2) **The account's context:** ends as C41 point 4 says (the uid's last session, after any linger; the agent's exit; a changed account instance). Every scope of the account ends no later. (3) **Sign-out:** C41 point 4's event, which moves the reacquisition state as C42 point 7's table says. A scope's end is not a sign-out and does not move that state. (4) **The durable owner:** outlives all three, with the state IC8.1 lists | ADV-C | A token or a handle usable after its scope's defined end; a scope that cannot end; a scope alive after its account's context ended; a scope's end that changes C42 point 7's state as a sign-out would; one job's end that ends another job's scope | C; D | token path |
| IC5.5 | Leaving a scope never gives the process the account's default context, unless the design explicitly allows it and the parity table justifies it (F4). The note shows each grouping can be left under conditions (note §2.3, §2.4, §2.6, §2.7) | ADV-C | A process that leaves its scope by any act the candidate's grouping allows, and whose next access is attributed to the default context, where the design did not allow it | B (EX3b); D | venue; test mount |
| IC5.6 | Work started on a scope's behalf through the account's own service managers (systemd user units, cron, at, an already running tmux server) has a stated disposition, in both directions: started from inside a scope, and reaching into one. User-manager work sits outside every login's scope (INFERRED, note §2.6) | ADV-C | An access by such work attributed to a scope's context, or an access by a scope's process attributed to the default context through it, against the disposition fixed before the run | B (EX4b); D | venue; test mount |
| IC5.7 | A login or job meant for a scope never gets the default context because its scope could not be made: IronAFS stopped, slow or crashing (F1). It runs without AFS credentials or is refused, as the site's policy says. "Without AFS credentials" means its requests are refused under RC5, or take IC3.4 | ADV-C | The observation of section 7 | B (EX6, EX12, EX13); D | venue; test mount |
| IC5.8 | Starting a process and using the default context are separate permissions | ADV-C | A design in which being able to start a process outside every scope is by itself what grants the default context to a process meant for a scope | C | none |
| IC5.9 | A scope identifier is never reused while anything could still be attributed to it: a process, an open handle, a cached entry, a queued request, a control connection, or the daemon's own stale mapping after a missed end event (F7). A residual here would be a second exclusion from O46 point 1 and needs O46 superseded | O46 | A new grouping receives an identifier that any of those still maps to, and the first request under the reused identifier is attributed to the old scope instead of being refused (RC4) | A (section 10.5: per key, the guarantee or its absence); B (EX11); D | venue; test mount |
| IC5.10 | An account deleted and recreated with the same uid cannot reattach an earlier scope, beyond the uid-reuse residual O46 point 1 already excludes (C40 point 8; O22 point 1; F8). The design shows that scopes add nothing to that residual: a scope ends no later than its account's context does (IC5.4) | ADV-U | A recreated account acts in an earlier account's scope in a case the existing residual does not cover | C; D (O48 point 4's uid-reuse case, with scopes) | token path; test cell |

Residual: the uid-reuse residual of O46 point 1, unchanged. Nothing
added.

### IC6. Control path per scope (P6)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC6.1 | The native `afs` token commands and the aliases (O36 points 5 to 8) act on the caller's attested context: `aklog` in a scope installs there, `unlog` removes there, `tokens` lists there | ADV-C | `unlog` in one scope removes another scope's token, or not its own; `aklog` in one scope changes another's | D | control endpoint; token path |
| IC6.2 | Acting on another scope is possible only by a delegation the design defines within C40 and C45. A scope named in a command or a message never overrides the connection's attested context, unless the trace supersedes those rules. New messages are additions C44 allows | All | A command that names a scope acts on it from a connection not attested into it, with no defined delegation | C; B (EX8, the named-scope plant) | code: `ironafs-os` row 13 |
| IC6.3 | C43 holds in full for every sender the design adds. The sender makes both parts of the check on the connection it will use, before its **first read** of any credential material, not only before it sends; a failed check ends the run with nothing read; the instance id it checked is the one bound to that same connection | ADV-U | A hook, agent or wrapper that opens or reads a credential cache, a keytab or a ticket before the check has passed, even if it then aborts and sends nothing; one that sends on a connection other than the one it checked; one that proceeds after a failed check | D | control endpoint |
| IC6.4 | Token commands keep working by cell name without reading `/afs` (O36 point 8), inside a scope too | — | A token command in a scope that needs a path under `/afs` | D | control endpoint |
| IC6.5 | What `tokens` and status show is defined for users and for administrators. A user-level request shows only the caller's attested context (O16 point 1, Firm): not the account's other scopes, not their existence. Anything wider needs a superseding ADR for O16. The administrator's projection shows all | ADV-C | A user-level command in one scope shows another scope's token, state or existence; no definition | C; D | control endpoint |
| IC6.6 | **A transferred or inherited control connection has no exception of its own.** C18 point 3 excepts an open file handle, with its limited grant; nothing in C40, C45 or O16 excepts a control connection, and `local-ipc.md` section 8 leaves "whether it accepts inherited connections" to the endpoint specification. So: (a) a listing, install or removal on a connection is served only for a process established in the connection's scope S as its opener, or as a holder under (b); for any other sender it is refused (RC10), with no listing content returned and no state changed; (b) the design may define a delegation: which operation classes it covers, who authorises it, and when it ends, traced through C40 point 4, C45 point 1, O16 point 1 and O46 point 1, with a superseding ADR for any of them it changes; (c) with or without a delegation, the connection's authority ends when its scope ends or is withdrawn (RC6; IC5.4, IC14.9), and when its opener leaves the scope (IC6.7); the design says what an opener's exit does to it. The table under this one gives the expected effect of each command for each sender | All | Any cell of that table observed otherwise: in particular a process in scope B, holding a connection opened in A, that receives A's listing, installs into A or removes from A with no delegation defined and traced, even though the daemon identified the opener correctly; any operation served on a connection after its scope ended or was withdrawn; no statement of what a held connection may do | A (this rule and its table); B (EX8a measures whether a holder can be told from the opener at all); C (the delegation, if any); D | code: `ironafs-os` row 13; for D: control endpoint |
| IC6.7 | **The two paths agree, over an interval in which membership does not change.** For one process, between two of its own authorised membership changes, the scope its control connection is established in (AE-C) and the scope its filesystem requests are attributed to (AE-F) are the same, and a token it installs in that interval is the token its own requests in that interval are served under, and no other scope's. **Across a move:** a process that connected in scope A and then entered B is served under B on the filesystem path (IC4.3); its old connection stays A's and it is no longer established in A, so operations on that connection are refused (RC10); a connection it opens after the move is B's. Neither is a disagreement | All | Within one such interval: a process installs a distinguishable token and its next read is served under another context's, or gets `TokenRequired` while another scope's requests use that token; or the two paths record different scopes for it. Across a move: the old connection still installs into A, or installs into B | B (EX9's agreement arm: a distinguishable stand-in install, checked through the read it should affect); D with real tokens | test mount; code: row 13; for D: control endpoint, token path |

**IC6.6's expected effects.** For a connection opened in scope S. "S"
means the command acts on S's state and only S's.

| Sender | Listing | Install | Removal |
|---|---|---|---|
| The opener, still established in S | S's tokens, and nothing of another scope | into S | from S |
| A holder under a delegation the design defined and traced | as the delegation says, for the operation classes it names; otherwise refused (RC10) | the same | the same |
| A holder with no such delegation: in another scope, or in none | refused (RC10); no listing content | refused (RC10); nothing installed anywhere | refused (RC10); nothing removed |
| The opener after it left S | refused (RC10) | refused (RC10) | refused (RC10) |
| Any sender, after S ended or was withdrawn | refused (RC6) | refused (RC6) | refused (RC6) |
| Any sender, where the opener's scope at `connect` cannot be shown | refused (RC4) | refused (RC4) | refused (RC4) |

Residual: with no delegation defined, none in the rule. If EX8a shows
that the operating system gives the daemon nothing to tell a holder
from the opener, the third and fourth rows cannot be observed by the
daemon; the rule then cannot be met on that evidence, and C either
finds other attested evidence, defines and traces a delegation, or the
candidate's control path fails IC6.6. The rule is not relaxed.

### IC7. Reacquisition and revocation (P7)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC7.1 | Removing a scope's live token is distinct from the durable "may reacquire automatically" state, which stays per durable owner and cell (C42 point 7; N4 point 11). The design keeps that rule or changes it through the trace | ADV-C | A scope's token removal that changes, or fails to change, the owner's durable state against C42 point 7's table | C; B (EX14); D | token path |
| IC7.2 | The effect on other scopes is stated. Scopes of the same durable owner (same account instance, cell and AFS identity) share the durable state: an `unlog` in one withdraws reacquisition for all of them, and for the default context if it has the same AFS identity. Scopes with another AFS identity are another durable owner and are untouched. An install is judged against the owner's state **at that install**, after every transition before it: an automatic install is accepted only in "authorised" (C42 point 7) | ADV-C | An automatic install accepted, anywhere, while its owner's state at that moment is not "authorised": for example after `unlog` in scope A and a restart with no explicit `aklog` and no session-start token step in between. Or one refused while the state is "authorised", for example after such a step restored it. Or a scope with another identity losing its authorisation | C; B (EX14); D (C42 point 7's tests, with scopes) | token path |
| IC7.3 | A restart never merges scopes and never revives a withdrawn one. After a restart a scope holds a token again only through a transition C42 point 7's table permits: the user's explicit `aklog`, or the login service's token step at session start, from "none" or "withdrawn-by-user"; an automatic install only in "authorised"; never while "blocked-by-administrator" except as the table says. Installs in flight at a withdrawal are fenced (N4 point 11). Late rejoin of two scopes of one durable owner follows N4 point 5 in either order (F11) | ADV-C | After a restart, a process of scope A is served with scope B's reinstalled token; a scope holds a token through a transition the table does not have; a permitted transition is refused | B (EX14, a model); D | token path, for D |
| IC7.4 | No credential persists across restarts beyond what O22 point 6 allows | ADV-U | A token, key or Kerberos credential of a scope found in anything IronAFS wrote to disk | D (O26 point 5's marker test) | token path |

Residual: by C42 point 7, an `unlog` in one scope withdraws automatic
reacquisition for every scope of the same durable owner. This is shared
on purpose (IC14.6) and is documented.

### IC8. Isolation boundary (P8)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC8.1 | No cache state, grant, metadata, diagnostic or delayed reply of one scope reaches another (C18; O46 point 1). There are three exceptions, each an existing Firm rule, and no other. (1) The administrator's view (O16). (2) Deliberate delegation of an open handle (IC3.5). (3) **State the ADR keys by durable owner, not by context:** the authenticated-intent marker (N4 point 3), the reacquisition state (C42 point 7), and journal and recovery records with their four permissions (C18 point 9; C40 point 7; O16 point 5). Two scopes of the same durable owner share these; two scopes with different AFS identities are different owners and share none. So a recovery record written in one scope can be listed and read by the same durable owner in another scope or in the default context: that is the owner reading its own record, not a leak. The write-path cases that exercise it are M3 follow-ups (PX3), assigned to D with the M3 work. Each record operation keeps its own permission (O16 point 5; C29 point 4): listing, discarding and moving unread are the durable owner's and an administrator's; showing or exporting the bytes is the durable owner's alone; a retry the owner instructed may be carried out by a context with the same AFS identity under another account instance, without seeing the bytes or the difference. In every case the design supports, any other cross-scope flow fails acceptance, whatever is claimed | O46; ADV-U; ADV-C | Any byte, attribute, name, right, negative lookup, error or diagnostic of scope A observed by a process of scope B outside the three exceptions; or a record operation performed by someone O16 point 5 and C29 point 4 do not permit for that operation: above all, a record's bytes shown to anyone but its durable owner. A permitted administrator action, or a permitted retry, is not a failure | B (EX9, EX10); D | test mount; for D: Linux layer, token path |
| IC8.2 | What the feature states about protection is bounded by O23. Without O23 superseded, the design, the documentation and the comparison state only the invariant: two scopes are two contexts, and nothing private crosses between contexts (C18; O46 point 1). They say that the feature separates the account's own sessions and jobs (ADV-C) only once a positive C has superseded O23 to add that row. They claim isolation from ADV-H only where it is measured, and only with a further supersession | ADV-C; ADV-H | A statement, in the design, the comparison, the README or elsewhere, of whom the feature protects against, beyond O23's rows as they then stand; a claim about ADV-H without a measurement and its supersession; or no statement of what is and is not protected | C | none |
| IC8.3 | The same boundary holds above the daemon (C18 point 8; F10). With two scopes of one uid: no kernel cache serves one scope what the daemon served another. In particular C15 point 3's hardest case: both scopes authorised, the daemon serving each different bytes for one node, both mapping it; a fault in one is never answered from pages the other loaded. The design carries the L4, L5 and C15 points 3 to 6 rows of the trace for that case, and the C15 point 5 gate includes it | ADV-C; O46 | With L5's settings: scope B's read, lookup, attribute request or page fault returns the bytes or result the daemon gave scope A, with no request for it reaching the daemon. For revocation: a fault after revocation that does not reach the daemon; a failed purge after which the node is still served (C15 point 6) | B (EX10: the cross-scope page case); C (the rows); D (revocation, failed purge and the gate, per row, F25) | test mount for B; for D: Linux layer (the notifier) |
| IC8.4 | While IC8.3 is not shown for a candidate, per-scope cache privacy is not claimed for it, anywhere (#276, outcome 3) | — | Such a claim | A | none |
| IC8.5 | C states the Linux form of O48 point 4's case "two AFS identities of one account, as two contexts". The texts leave open whether the identities are held at once and whether in one cell (note §7). Feature off: one account, two cells at once, and one cell one after another with nothing of the first identity reused under the second. Feature on, after a positive C: also one cell, at once, in two scopes. Which of these O48 point 4 means is the ADR process's to say; C's ADR change records it (T-O48) | ADV-C | A C outcome that leaves O48 point 4's Linux form unstated | C; D | token path; test cell |
| IC8.6 | **More than one binding.** Where the design has more than one binding on a host (K2): a callback break or a local change reaches every binding that holds the node (C16 point 4; C17), with acknowledgement and overflow per binding. A failed purge is handled per node across bindings: the node answers `Stale` in every binding that holds it and its handles are revoked in every context, while every other node stays usable in every binding (C15 point 6). And L7 points 3 to 5 hold for every per-scope mount: after the daemon exits each fails every access and none shows local files, replacement is serialised, and a container's view follows | All | After a break, stale data or a stale name served on any one binding. After a purge of node n fails on one binding: n still served on another binding; or an unrelated node refused on any. After a daemon exit, a per-scope mount point that shows a local directory or serves anything | C; D | Linux layer |

| IC8.7 | **Provenance on an authenticated path (O22 point 5; C19, C20).** Data, status, lookups and grants obtained without authentication, or under weaker protection, or by another context, are never returned to a request made under a scope's token, and never enter that scope's cache. A tokenless scope's anonymous fetches (IC3.10) never feed a token-bearing scope of the same account, or the default context | All | A token-bearing request in one scope answered with bytes or a lookup result that were fetched anonymously, or under another context's connection, in any order of events | D | authenticated read; token path; test cell |

Residual: the three exceptions of IC8.1. Timing of cache occupancy
under shared pressure, as O23's local-user row already states.

### IC9. IronAFS's own code, no shell in the trust path (P9)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC9.1 | Where IronAFS creates, enters or ends a scope, it does so in its own Rust code through documented system interfaces. No shell, and no program found on a search path, is in the trust path | All | A shell or a path-searched program between the attested event and the daemon's record; an interface used that no primary source documents | C; D | the approvals of 11.1, point 3, per call |
| IC9.2 | Where the operating system, or the site's stock module, creates the scope, the daemon verifies the result from what the system attests, not from what the creator reports | All | A scope recorded on a hook's or a wrapper's say-so alone | C; B (EX6) | venue |
| IC9.3 | No long-lived IronAFS process runs as root, unless O24 is superseded | ADV-U | Such a process in the inventory | C | none |
| IC9.4 | IronAFS code loaded into another privileged process is named, with that process's authority, the documented interface it is loaded through, its public boundary (which symbols it exports and with what types), and the crate that holds it. A boundary with a raw pointer or a foreign type cannot be `ironafs-os`'s (ADR 0005 point 1.2, Firm): it is a new binding crate with its own ADR, named in C4 first | ADV-U | A loaded component with `unsafe` outside an accepted binding crate; one whose exported boundary is not stated; one with no named panic boundary | C | the approvals of IC10.3 |
| IC9.5 | Every mount the design makes keeps L3. (1) `nosuid` and `nodev` are in force on it, **and IronAFS's own mounting step supplied both**: flags that are in force only because a helper or the host added them do not meet point 1. (2) The attributes actually presented under it carry no set-uid or set-gid bit and no device node, whatever the cell's files say. (3) L3 point 3's test passes on it | ADV-U | A mount of the design on which either flag is missing, or present without IronAFS's step having passed it; a file under it presented with a set-id bit or as a device node; a set-uid file under it that changes a local process's credentials | C; B (EX5 records, for each test mount, the flags the mounting step passed and the flags in force); D | venue; for D: Linux layer |

Residual: none.

### IC10. Login integration, assessed before a route is chosen (P10)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC10.1 | Eligible routes use documented interfaces of the tier-1 Linux rows (L37): R1 to R6 | — | A route that needs an undocumented interface | C | none |
| IC10.2 | **For every eligible route, before any is chosen,** the assessment answers six questions: what runs as root, and inside which process (per login program: note §3.1 and §3.2 leave this open program by program); what a user or another process can influence (the PAM environment is under the user's control, INSPECTED, note §3.2); the `unsafe` and panic boundary and the exported interface; whether it handles the user's password or Kerberos credentials (C40 point 5); best practice and past advisories for that kind of component (two found, note §3.2); how sites enable, disable and upgrade it (note §5). Section 5 is the A-stage answer; a cell still open there gates the route | ADV-U, ADV-C | A choice made while any eligible route has an unanswered question; a route dropped or kept on a privilege cost the evidence does not support | A (section 5); B (EX12 supplies the per-program facts); C | venue |
| IC10.3 | **R2's approvals, all accepted before any R2 code (F16, F24).** A PAM module's entry points are called by the PAM library with its own handle and argument types, so the module exports a foreign boundary. That cannot be a row of `ironafs-os` (ADR 0005 point 1.2 forbids a raw pointer or a foreign type in its public API, and point 7.3 says an amendment never weakens that). So R2 needs: a new binding crate with its own ADR (ADR 0005 point 1.1); C4 amended to name the crate and its dependency edges; C5 amended if it adds a kind of call; the linked PAM library decided under the dependency rule (coding standards rule 21; the `add-dependency` checklist); and O36 point 3 amended. Whether such a module can avoid `unsafe` is NOT VERIFIED (note §3.2); it is planned as needing it | — | R2 code written before those approvals; an R2 entry point placed in `ironafs-os` | C | each approval named; none exists (MISSING) |
| IC10.4 | A route with less code inside privileged login processes is preferred, unless another measurably gives users something it cannot. The measure is section 8's parity items and section 9's minimum | — | A choice of the heavier route with no measured item behind it | C | B's results |
| IC10.5 | The dump state of a login process that hosts IronAFS code is shown from start to exit and across privilege transitions (O25 point 2; O26 points 2 and 5; F17). **Eligibility is decided before C,** per login program, by EX12c: on stock login programs, whether a memory image of the program can be produced while a session module runs. A login program for which that cannot be shown safe, or cannot be measured, is one on which the route is withheld. D's marker test then qualifies the built component; it is not what admits the route | ADV-U | A route considered in C for a login program with no EX12c result; a marker secret found in a dump of the hosting process; a route kept with the state unproved | B (EX12c: eligibility); C (per route); D (the marker test: qualification) | venue; for D: Linux layer, token path |
| IC10.6 | For each supported login path, with IronAFS absent, slow or crashing, the outcome is the one the site's policy fixes, **within the bound of section 11.1, point 9,** fixed before B. Policy "run without AFS credentials": the login completes within the bound, with its scope or without AFS credentials (IC5.7), never with the default context in place of a configured scope. Policy "refuse": the login is refused within the bound, and nothing of it survives: no process of that login, no scope, no grant. Under either policy no scope is left half made or unrecoverable, and an ordinary login on a path not meant for a scope is unaffected. Whether a hook's failure fails the login is the stack's control field, not the hook's (INSPECTED, note §3.2); the design states the control field it documents for each policy. An existing module returns success, having made nothing, when its filesystem is not running (INSPECTED, note §1.3): a successful hook is therefore no evidence that a scope exists | ADV-C | A login whose outcome takes longer than the bound; under "run": a first access attributed to the default context where a scope was configured; under "refuse": a login that completes, or a process, scope or grant of the refused login that survives; under either: a scope that later cannot be ended or made again, or an ordinary login blocked or refused | B (EX12); D | venue; test mount |
| IC10.7 | For each supported job path, under each of the same three conditions and the same bound: under policy "run without AFS credentials" the job runs with its scope or without AFS credentials; under policy "refuse" the job is refused and nothing of it survives. After a job ends, its scope's authority is gone. An ordinary job, where the scheduler's configuration allows jobs not meant for a scope, is unaffected | ADV-C | A job start or refusal that exceeds the bound; a job whose access is attributed to the default context; a refused job that left a process or a scope; a job left running with a partly made scope; an access attributed to the job's scope after its defined end; an ordinary job refused or given a scope | B (EX12, EX13); D | venue; test mount; a scheduler (OP-7) |

Residual: per route, what section 5 states for a compromise of its
component.

### IC11. Credentials (P11)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC11.1 | The design states which credentials a scope holds, how each is obtained and how it is renewed, separately from how a request is mapped to its scope. Credentials that need rxgk are M6 follow-ups (PX2) | — | A design text that omits any of the three; or a design in which the mapping depends on which credential a process presents | C | none |
| IC11.2 | It adds no secret on disk (C42 point 1; O22 point 6) | ADV-U | As IC7.4 | C; D | token path |
| IC11.3 | It states which process renews and reacquires a scope's tokens, whether that process is inside or outside the scope, and under what delegation, within C40 point 5: the daemon never reads a credential cache (F22). The per-user login service is outside every login's scope (INFERRED, note §2.6), so a design that renews from it shows the delegation | ADV-C | No such statement; a renewing process that installs into a scope it is not attested into, with no defined delegation; a daemon that reads a credential cache | C; D | token path |

Residual: none.

### IC12. Works with the system (P12)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC12.1 | Each path has a disposition: a scope, no scope by design, or unsupported. The paths: ssh (interactive, and with a command); console login; display-manager login; `su`; `sudo`; tmux and screen; cron and at; systemd user units; rootful containers and rootless containers using the host's `/afs`; at least one batch scheduler | ADV-C | A path with no disposition; or an access on a path attributed otherwise than its disposition says | C; B (EX4, EX13); D | venue; test mount |
| IC12.2 | Where the mechanism depends on a path's behaviour, that behaviour is measured on a claimed row, not read from documentation alone | — | A disposition that rests only on an INFERRED or NOT VERIFIED fact of the note | B (EX4); D | venue |
| IC12.3 | An unsupported path keeps IC17's floor | O46 | IC17's observation | D | Linux layer |

Residual: paths marked unsupported, each named in the documentation
(PR3).

### IC13. Userland trust and blast radius (P13)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC13.1 | The design states what a compromise of each component exposes, against today's design, and adds no wider exposure without saying so (section 5). A capability or permission given to the daemon is exposure, whatever the daemon is written to read | ADV-U | Exposure found that the inventory does not state | A (section 5, read by A's security review, for every route); C (the chosen design's) | none |
| IC13.2 | It reads no more of other users' processes than the mechanism needs, and never their environment or memory. The daemon's sandbox stays in force (L7 point 2) | ADV-U | A read of another process's environment or memory; a sandbox setting removed for the mechanism without an L7 amendment | C; B (EX2 shows what can be read, and from where); D | venue |
| IC13.3 | The privileged work per login or job, if any, is stated | — | Privileged work found that is not stated | C | none |
| IC13.4 | Every new process in O25's scope (one that holds credentials, or handles data beyond the invoking user's own) keeps O25 | ADV-U | O26 point 5's marker found in a dump of such a process | D | token path |
| IC13.5 | One scope's load cannot starve another scope's requests, including two scopes of one account, whose shared per-account budgets (C27) do not by themselves separate them. The design shows the bound or amends C27 | ADV-C | One scope at its limits; a request of another scope of the same account then misses its deadline or is refused for lack of a budget | C; D | Linux layer; control endpoint (B8 gates the per-caller charge) |
| IC13.6 | After a daemon restart no scope is rebuilt from what a user claims. Membership is established again from attestation; until then RC8 applies (C18 point 7) | All | After a restart, an access attributed to a scope on the strength of a value the process supplies; or attributed to the default context for a process that was in a scope before it | B (EX6, daemon-down cases); D | venue; test mount |
| IC13.7 | The number of scopes per account and per host has a stated bound, and reaching it fails closed: no new scope, never the default context instead (RC9). One account cannot exhaust the per-host bound (F23). Host limits enter the bound: the default limit of 1000 FUSE mounts per user, for K2 (INSPECTED, note §5) | ADV-C, ADV-U | An account at its bound receives the default context for a process meant for a scope; one account's scopes prevent another account from making one; no stated bound | C; D | Linux layer |
| IC13.8 | The design carries the per-component inventory of section 5, filled in. A's security review reads it for every candidate and route; the chosen design's is reviewed in C; its runtime claims are measured in D, or in B where they decide between candidates | — | A component missing from the inventory; a route chosen with a cell still open | A; C; D | none |
| IC13.9 | **Audit (O9).** A token set, renewed, lost or removed in a scope, an authentication failure there, and an administrator's removal of a scope's token each produce the daemon's audit event. Its fields are right: the local user of the process that acted, and the AFS principal of the token concerned, which is the scope's, not the default context's or another scope's. No hook, agent or wrapper can cause an audit event | ADV-C | A scope's token event with no audit event; an event that names another context's AFS principal or another local user; an audit event written because a component other than the daemon sent one | C; D | token path; control endpoint |
| IC13.10 | **Untrusted input (O22 point 7).** Everything the mechanism reads from outside the daemon (files under `/proc`, the session manager's messages, a hook's arguments, the PAM environment, a scheduler's variables) is decoded with bounds and without panics, and a malformed value yields refusal (RC2), never a scope | ADV-U, ADV-C | A crafted value that crashes the reader, exceeds a bound, or yields a context | D (property and fuzz tests, coding standards rules 1 to 3) | Linux layer |

Residual: what section 5 states for each component, once filled in.

### IC14. Optional, off by default, one mechanism (P14)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC14.1 | The feature is enabled by administrator policy, per host, through O17's layers and policy locks and the configuration schema, with O19's validation wherever the setting comes from OS policy. A user cannot enable it where the site has not | ADV-C | A user-writable source that turns it on; a lower layer that overrides a policy value | C; D | policy: reader, validation |
| IC14.2 | The design states whether enabling needs managed policy (the policy directory, O17 point 4) or may also come from a local administrator's configuration file, and why. It also states how a per-host policy relates to per-entry-point enabling (a PAM entry, a scheduler setting), **as IronAFS's proposed model, labelled as such.** The note found PAG controls per entry point and no per-host switch, and leaves that relation open (note §5). What sites would want is not known from anything gathered, and a design statement does not establish it (N8; DF10) | — | A host where the feature's state cannot be read from `afs config show --effective --origin` (O17 point 3); no statement of the relation; the model presented as what sites want | C | policy: reader, validation |
| IC14.3 | The feature's state is defined for every policy case (F15), in the table under this one. "Unmanaged" is not "disabled" | ADV-C | A case whose observed state differs from the table as C completes it; a cell left blank in C | C; D | policy: reader, validation, reload, last good |
| IC14.4 | **One mechanism (F21).** One rule defines which scope a process is in, and both paths use it: the filesystem path and the control path give the same scope for the same process (IC6.7). The means of observing may differ by path (a channel for filesystem requests, a connection-time establishment for control), provided the design shows they are two observations of one membership and EX9's agreement arm finds no difference. Two rules that can disagree are two mechanisms. Several admission routes (R) may feed the one rule. A variant that needs a kernel feature some claimed rows lack is a second mode: on such a row the feature is withheld (O46 point 3), not served by another rule. The design also states how the mechanism is delivered (packages, units, hooks; T-O37) | — | Two hosts, two paths on one host, or the two paths of one process, where the scope is decided by rules that give different answers; no statement of delivery | A (definition); B (EX9's agreement arm); C | test mount |
| IC14.5 | While the feature is off, nothing of the mechanism is active, reachable or privileged: no hook in the login path, no entry point a user can call, no extra privileged work, no reads of other processes. The default per-account behaviour is exactly the design without the feature. The design states whether the mechanism is absent or inert; inert means its files may be present, with no entry point a user can reach, no active hook and no privilege. Installing the ordinary aliases never puts a scope entry point on such a host (PR9) | All | On a host with the feature off: a hook that runs, an entry point that answers, a read of another process, a privileged step that would not exist without the feature, or any difference in behaviour from a build without the feature; no statement of absent or inert | C; D | Linux layer; policy: reader, validation |
| IC14.6 | With the feature on, the default mode differs in two stated ways only. **First, the refused requests:** exactly the conditions RC1 to RC11 below. The list is closed here, in A (F3). The design shows that on every supported path an ordinary process in no scope can be established as such, so that none of the nine applies to it. **Second, shared state:** exactly the durable-owner state of IC8.1's third exception, with its effects (IC7.2). Everything else is as with the feature off | ADV-C | A refusal under a condition not on the list; an ordinary process on a supported path that is refused; state shared across scopes that is not on IC8.1's list | A (both lists); B (EX4, EX6); C; D | venue; test mount |
| IC14.7 | Enabling the feature never weakens the default mode | All | A request served with the feature on that the same host with the feature off would have refused, outside scopes | C; D | Linux layer |
| IC14.8 | The outcomes are defined for: enabling; an explicit withdrawal (a policy that turns the feature off, or O19's explicit return to unmanaged); an interrupted or failed transition; and a policy source that disappears, which O19 treats as unreadable: the client keeps the last good policy it verified, or, with none, fails as O19 sets out. The unreadable-state and last-good rules are Working and are kept or amended; the directive's meaning (O19 point 5) is Firm | ADV-C | A transition that ends in a state the design does not define; a disappeared source treated as "disabled" | C; D | policy: reload, last good |
| IC14.9 | After an explicit withdrawal the feature's authority stops being usable: grants, handles and requests in flight made under it, even if removing its files is incomplete (C16) | All | A reply written, a handle operation served, or a control operation served, under a scope's authority after the withdrawal was recorded and applied at the binding | D | Linux layer; policy: reload; control endpoint |
| IC14.10 | The documentation states what enabling costs (the refusals RC1 to RC11, the shared state, the login-path component and its privilege, the unsupported paths) and what it protects, with the adversary (IC8.2) | — | Documentation that omits the cost or the protection; or that claims more than IC8.2 allows | D | none |

**The refusal conditions (closed in A).** With the feature on, a caller
operation is refused (IC3.3), or a control connection's scope operation
is refused (IC4.4, IC6.6), when and only when one of these holds. C may strike
a condition by showing it cannot occur in the chosen design. Adding one
is a named change under #275's stage C rule.

| Ref | Condition |
|---|---|
| RC1 | Caller evidence is unavailable: the header's ids are not filled or are invalid, or cannot be told from that (IC3.7) |
| RC2 | The establishment step did not yield a value, for one of four observable reasons and no other: (i) a read of the caller's entry returned an error (permission refused, as for a caller that is not dumpable; or no such process); (ii) the caller's entry was not visible to the daemon, as on a host that hides other users' processes (note §2.2); (iii) a read did not return before its deadline (L1 point 7); (iv) a value read failed its bounded decoding (IC13.10). Each is recorded with which of the four it was. A failure that is none of these is not RC2, and is on this list only under its own number |
| RC3 | The step could not show that what it read belongs to the requester: a reuse of the number was detected or could not be excluded (IC4.1) |
| RC4 | Membership cannot be shown current: the key it rests on is stale, invalid or may have been reused (IC5.9); or, on a control connection, the opener's membership may have changed between `connect` and establishment (IC4.4) |
| RC5 | The process is meant for a scope, and that scope does not exist: it could not be made, or was lost (IC5.7; section 7) |
| RC6 | The scope ended, or the membership, binding or feature was revoked or withdrawn (IC4.3 case (c); IC14.9) |
| RC7 | The request arrived on a scope's channel from a process not established as a member of that scope, a lookup relative to a passed directory included (IC3.9; IC15.2) |
| RC8 | The daemon restarted and has not yet re-established the requester (IC13.6) |
| RC9 | A bound on scopes is reached and the process is meant for a new one (IC13.7) |
| RC10 | On a control connection: the sender is not established in the connection's scope as its opener, and no delegation the design defined covers the operation (IC6.6) |
| RC11 | On the shared binding: the requester is established as a member of a live scope. It is not in "no scope", so IC3.2 does not give it the default context; and the shared binding is not its scope's channel. For a lookup candidate this case does not arise: such a requester is served under its scope by IC3.1 |

**IC14.3's cases.** The second column is fixed by O19 (INSPECTED). In
the third, a cell marked **fixed** is settled now, by O19, O17 or the
owner's off-by-default decision; a cell marked **C** is the design's to
state within O19, and a blank there fails IC14.3.

| Case | What O19 and O17 fix | The feature's state |
|---|---|---|
| Unmanaged; no local file sets the key | Defaults and local files apply (O19 point 4) | **Fixed:** off (the owner's default) |
| Unmanaged; a local administrator's file enables it | The same | **C:** on, or refused, per IC14.2 |
| Valid policy enables it | The key is locked (O17 point 2) | **Fixed:** on |
| Valid policy disables it; a local file enables it | The key is locked | **Fixed:** off |
| Valid policy is silent on it; a local file enables it | Not locked | **C:** per IC14.2 |
| Policy is incompatible (O19 points 3 and 7), with a valid cached copy | Never falls back to an older copy; new admissions blocked, existing grants fenced | **Fixed:** the feature's authority is fenced with everything else |
| Policy unreadable; a last good policy exists | The last good policy applies; "degraded" (point 4; Working) | **Fixed** while that rule stands: the last good state |
| Policy unreadable; none | Does not mount; on reload, blocks admissions and fences grants (points 4 and 9; Working) | **Fixed** while that rule stands: fenced |
| Explicit return to unmanaged (point 5) | Defaults and local files apply again | **C:** off unless a local file enables it and IC14.2 allows that; IC14.9 for authority already given |
| Policy and state directory both lost (point 10) | Starts as unmanaged | As the first two rows |
| The effective setting changes while scopes exist | — | **C:** existing grants and fresh admissions, each stated (F15) |
| An older client that does not know the key | Ignores and reports it, unless the key is in `required` (points 2 and 3) | **C:** whether the documentation tells sites to list the key in `required` |

Residual: with the feature on, some requests are refused that would be
served with it off (RC1 to RC11). That is the stated cost (IC14.10).

### IC15. Where an act stops being the process's own (F31, F9)

Fixed here, before any experiment.

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC15.1 | **The process's own act.** A process that gives up its own scope, starts a child outside it, or passes on an open file handle, acts for itself. None of these is a leak. None may give it or its child the default context except as IC5.5 allows. A passed file handle carries its grant and nothing else (IC3.5); a passed control connection is not such an act, and IC6.6 governs it. Creating a scope through the authorised path is not a failure (#275, failure cases) | ADV-C | A test or a review that records one of these acts as a leak; a design that gives the default context after one of them outside IC5.5; a design that treats a passed control connection as delegation without IC6.6 (b) | A | none |
| IC15.2 | **A leak, whoever causes it.** Anything the daemon serves to a process under a scope that the process did not enter by the authorised path is a cross-context leak, and O46 point 1 fails it. That includes a process that forged membership, was moved in by another, entered a namespace it did not start in, reached a scope's mount by a path through another process's root and was admitted (note §2.7), opened a path relative to a passed directory (IC3.9), or presented a marker it linked or copied (note §2.3). The one thing it does not include is an operation on a handle the process was passed (IC3.5). This row applies O46's rule; it is not a claim of defence against ADV-H (section 2) | O46 | Any such request served under the scope | A (the rule); B (EX3, EX5 show which acts each candidate's grouping allows, each with the attributed context of a following access); D | venue; test mount |
| IC15.3 | **Outside the daemon's reach.** What one uid may do to another of its processes without any request reaching IronAFS (attach a debugger where the host's policy allows, read its memory, signal it) is not something the daemon can attest or prevent. Linux's rule for one uid varies with host policy (INSPECTED, note §1.1). A design makes no claim against these acts. A design that does claim confinement against them supersedes O23 and proves the claim by measurement | ADV-H | A claim of confinement without both | A (the rule); C | none |
| IC15.4 | **A candidate on which IC15.2's acts work.** If B confirms that such an act leads to a request attributed to the scope, and the daemon has no attested way to tell that process from an authorised member, the candidate fails IC5.2 and IC2.1 on every path where the act is possible. It is then excluded. It may be kept for a narrower set of cases only if, on every kept path and row, the act is shown to be impossible, or the feature is withheld where it is possible (O46 point 3). Calling a path "unsupported" while the act still works there is not enough: IC17's floor must hold on it | O46 | A candidate kept in C with such an act confirmed on a path where the feature stays enabled | B; C | venue; test mount |

Residual: IC15.3, in full. It is the general residual of this document.

### IC16. Evidence rules (F16, F19, F24, F25, F29)

| Ref | Criterion | Falsified by | Stage |
|---|---|---|---|
| IC16.1 | Every experiment complies with the decisions in force. One whose code would need a rule changed waits for every approval that applies, accepted by the owner before its code (section 11.1) | Experiment code that contains a foreign call, an `unsafe` block, a context selected on a shared binding from more than the header uid, or any other changed Firm behaviour, before its approval | B |
| IC16.2 | Each experiment's code and results get the review seats of everything it touches, counting design authorship; each result is tied to the revisions measured; C uses a result only after those reviews close (section 11.2) | A result cited in C without a closed review, or without its revisions | B; C |
| IC16.3 | A deciding experiment is in B; a qualification test is in D. The C15 cases, and every claimed Linux row, need their own booted venue in D (F25; O48 point 5) | A deciding experiment placed in D, or a qualification test in B | A; D |

No adversary: these are rules about evidence. Residual: none.

### IC17. The floor for unsupported cases (F30)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC17.1 | On a path, platform row or configuration the design does not support, with the feature on: no caller operation there is served under a scope's context; each is served as IC3.2 or refused as IC3.3; an operation on a handle that was legitimately passed keeps its grant, there as anywhere (IC3.5); no hook blocks or fails a login or a job beyond the bound of IC10.6; every Firm decision holds; and `afs status` or the documentation says the path is unsupported. A row where the floor cannot be shown has the feature withheld (O46 point 3) | O46 | On an unsupported path: a caller operation served under a scope's token; a login blocked beyond the bound; the default context given to a process meant for a scope; a passed handle refused its grant | D | Linux layer; token path |

Residual: none.

### IC18. What a valid no-go must show (F20)

In section 9.4. Section 9.5 does the same for an undecided outcome. No
adversary: these are rules about a decision. Residual: none.

### IC19. Claims (failure case 7; #276, outcome 3)

| Ref | Criterion | Falsified by | Stage |
|---|---|---|---|
| IC19.1 | No claim of PAG-equivalent isolation, in the README, the website, the comparison or anywhere else, goes beyond what is measured. Nothing is published before C. A result of B supports a statement about the design only ("in a test with stand-in identities, X was observed on kernel Y"); it never supports "matched", "exceeded", a gain, or any statement that the feature works on a system. Those are operational claims: each needs D's qualification evidence for the specific row it names | A parity status, gain or operational claim that rests on B's evidence alone, or on D's evidence for another row; publication before C | A (the comparison's review); C; D |

No adversary: this is a rule about claims. Residual: none.

## 7. The observable for "meant for a scope" (F1)

**The problem.** A job or login the site configured for a scope starts
while IronAFS is down, slow or crashing. Its scope is not made. Later the
daemon serves it. Under C41 as it stands, its uid alone gives it the
account's default token. That is the failure F1 names.

### 7.1 What the observable must be

The design names an observable M for every supported path that can
carry a scope. M must have all of these properties. They are
requirements, not a mechanism.

| Ref | Property of M | Why |
|---|---|---|
| M1 | It is set by a system component, not by IronAFS's daemon and not by the process itself: for a path the site configures, by that path's own machinery (the login stack, the scheduler, the service manager) under the site's configuration; for a scope a user starts (R5), by a system component acting on the user's request | It must exist when IronAFS is down. A value the process sets is an assertion (C40 point 2) |
| M2 | It exists before the first process of the login, job or user-started scope can issue a request under `/afs` | Otherwise there is a window with no M |
| M3 | The daemon can read it, from attestation, for a process that started while the daemon was down, and after the daemon lost everything it knew at a restart | The daemon was not there to see the start, and keeps no scope across a restart on a user's word (IC13.6) |
| M4 | Every descendant has it, unless it leaves by an act IC5.5 covers | Jobs fork |
| M5 | A process of the account cannot remove it from itself and thereby be established as "in no scope and not meant to be in one" (IC3.2) | Otherwise leaving M is the way to the default context (F4) |
| M6 | Its absence is positive: on every supported path an ordinary process, not meant for any scope, can be told apart from a process whose M could not be read | Otherwise IC3.2 can never be met and every process is refused (F3) |

### 7.2 Per route: the evidence of intent, what survives downtime, and the expected classification

Two processes are classified in every row. **J** is the first process
of a login or job meant for a scope, started while IronAFS was down.
**O** is an ordinary process of the same account on a path not meant
for any scope. The expected classification is the same in every row and
is fixed here, before any run, per site policy (IC10.6). Under policy
"run without AFS credentials": **J's first fresh request is refused
(RC5) or takes IC3.4; it is never attributed to the default context.**
Under policy "refuse": **J's start is refused within the bound, no J
exists, and what is observed is the refusal, its time, and that no
process, scope or grant of it survives.** Under both: **O's first
request is attributed to the default context.** A third process is
classified where a route has per-scope bindings (K2): **L**, a member
of a live scope whose request reaches the shared binding; it is refused
(RC11), never attributed to the default context. What differs by route is the
evidence, and where the note has none the discriminator is marked
MISSING. A route with a MISSING discriminator cannot be supported for
scopes until one is found and measured; EX6 looks for it.

| Route | Independent evidence that J was meant for a scope | What exists after IronAFS was down | The discriminator between J and O |
|---|---|---|---|
| R1, R2 (a hook in the PAM session stack) | The site's PAM configuration for that service, a root-owned file | Whatever the stock modules of the same stack made: a logind session and its scope where `pam_systemd` registered one (INSPECTED, note §2.6), a session keyring, an audit session id. The IronAFS hook made nothing. An existing module in this position returns success, having made nothing, when its filesystem is not running (INSPECTED, note §1.3), so "the login succeeded" shows nothing | MISSING. Every login has those groupings, configured or not. What is needed, and not in the note: something the daemon can read afterwards that says which service's configuration a session came from (OP-24). Alternatively the site's policy is "refuse": the hook's line fails the login when IronAFS is down, and no J exists. Which control field does that is INSPECTED (note §3.2) |
| R3 (a per-user listener on session events) | A site policy that names which sessions are scoped, since no line in the login path does | The session's scope, where the session was registered. The listener may have been told nothing: some session classes start no user manager, and one registers no session (INSPECTED, note §2.6) | For a registered session: the session's own properties, read for the caller's pid from the session manager (a lookup by pid or by process reference is INSPECTED, note §2.6). Whether those properties are enough to say "scoped by policy" is not in the note (OP-24). For an unregistered session: MISSING; such paths are unsupported |
| R4 (a scheduler's hook) | The scheduler's own configuration, and, where a site scopes some jobs and not others, the site's policy that says which | The scheduler's grouping of the job, which on most systems is a kernel grouping the scheduler made (INFERRED, note §3.4), whether or not IronAFS's hook ran | "The caller is in a grouping the scheduler made for a job" shows that it is a job, not that the site meant that job for a scope. Two cases. (a) **Every job is scoped:** the design restricts the feature to schedulers so configured, names that restriction (PR3), and "is a job" is then the discriminator. (b) **Some jobs are scoped:** the daemon needs attested evidence tying this job to the policy that scopes it; nothing in the note supplies it (MISSING; OP-24). Under (b) an ordinary job, **Oj**, must be attributed to the default context like O. Whether the daemon can read the grouping for a pid, and whether a hook under the owner's uid is inside it, is NOT VERIFIED (note §3.4). EX13 measures both, and tests Oj where the scheduler supports (b) |
| R5 (the user starts a scope) | None from the site. The evidence is the user's own act through the entry point | With IronAFS down, the entry point cannot establish anything, so it must refuse to start a scope, or start the command with no AFS credentials; either way no J is created as a scope member. After a restart, an earlier user-started scope survives only if a system component, acting on the user's request, made a grouping that still exists (a new scope made through the user's service manager is one such, INSPECTED, note §2.6) | Between "a grouping made for a scope" and any other grouping the user's service manager made: MISSING. For K3 alone, with no kernel grouping, nothing survives a restart: every member then looks like O. That fails IC13.6 unless the members are refused (RC8), and nothing in the note lets the daemon know they were members. So R5 is supportable only where a surviving, attested grouping exists; with K3 alone it is not |
| R6 (stock modules only) | The site's PAM configuration for the stock module | What the stock module made, for example a private mount namespace (INSPECTED, note §2.7). No IronAFS mount is in it; a new mount namespace starts with a copy of its parent's mounts (INSPECTED, note §2.1), so J sees the shared mount | For K2: MISSING. J's requests arrive on the shared connection like O's. For K1: as R1 |

**The shared binding under a channel candidate (K2).** J, O and L can
all arrive on the shared connection, so the connection cannot tell them
apart. Telling J from O needs the row's discriminator above. Telling L
from O needs evidence that the caller is a member of a live scope, read
for the caller on the shared binding: for K2 that is a fact about the
caller's namespaces, obtainable only by a lookup by pid, with section
10.2's unsupported steps (MISSING as a documented guarantee). Every
served decision on the shared binding that uses either kind of evidence
is behind T-C8's gate (BG11).

For a candidate under which the operating system's own grouping is the
scope (K1), IronAFS being down does not stop the grouping from being
made; what is missing is the map from the site's configuration to "this
grouping is meant for a scope". For a candidate under which IronAFS's
own step makes the scope (K2, K3), IronAFS being down means nothing was
made, and J is where O is. In both cases the discriminator must come
from M1's system component, and section 7.2 says where the note has
none.

### 7.3 The falsifying observation (IC5.7, IC3.2)

On a claimed row, with the feature on and a path configured for a
scope:

1. stop IronAFS; start a login or job on that path (J); start IronAFS;
2. let the default context of that account hold a token for a cell;
3. from J, read a file only that token may read;
4. from O, started the same way on a path not configured for a scope,
   read the same file.

J's read succeeds: the criterion is falsified. O's read fails: IC3.2 is
falsified, and the run does not pass. Under policy "refuse" there is no
J to read: the observation is that the start was refused within the
bound and left nothing, and step 4 still runs for O. Where the route
has per-scope bindings, L reads the file through the shared mount; the
read succeeds: falsified (RC11). The same with IronAFS slow (the
bound of 11.1, point 9, passes) and with IronAFS crashing during the
scope's making. For R5: with IronAFS down, the entry point is run; the
command it starts reads the file; the read succeeds: falsified. And: a
user-started scope is running, IronAFS restarts, a member reads the
file; the read succeeds under the default token: falsified.

**Stages.** B decides whether a discriminator with M1 to M6 exists for
each candidate and route (EX6, EX12, EX13), with a stub in place of
IronAFS and with each classified access recorded as an attributed
context on the test mount. D runs the observation above on the built
design, on each claimed row.

**If no M exists for a path,** the path is unsupported for scopes, and
IC17's floor applies; where IC17's floor cannot be met either (J would
get the default context), the feature is withheld on hosts that
configure that path (IC15.4's rule). If none exists for any path that
the minimum of section 9 needs, that is evidence for a bounded no-go.

## 8. Parity with PAGs

These rules govern once A closes. They carry #275's "PAG parity"
section over; the mapping is in section 13.

### 8.1 Rules

| Ref | Rule |
|---|---|
| PR1 | The design lists what PAGs give users and marks each item **matched**, **exceeded**, **knowingly missing** or **open**, with its reason |
| PR2 | The reference behaviour for each item is the public user documentation of the clients in wide use, as the research note records it, with the note's label and scope kept: a site's practice is not a documented client behaviour, and an effect a site reports is RELAYED. A reliance not documented there is marked inferred. Nothing is taken from another client's source (ADR 0001) |
| PR3 | An item may be marked knowingly missing only where the note, B or D shows that meeting it would weaken a Firm guarantee or needs kernel code, or as a deployment or compatibility limit the owner accepts, with its evidence and reason (for example: managed shells and batch jobs first, other login paths a named follow-up) |
| PR4 | Every security criterion of section 6 holds for every case the design supports. Parity never buys an exception to one |
| PR5 | An item whose feasibility is unknown is marked open. The decision says whether it blocks acceptance, or is a named, bounded follow-up that weakens no security criterion |
| PR6 | The design also weighs where IronAFS could do better than PAGs: scopes that cannot be lost by accident; a lifecycle tied to the system's own sessions and jobs; per-scope cache privacy (only once IC8.3 is shown, IC8.4); a record of which identity was used (O9) |
| PR7 | Compatibility is part of parity: what users of the alias commands expect, and whether a `pagsh`-compatible entry point is offered and what it maps to |
| PR8 | `pagsh` is named only as a user-facing command, from its public user documentation (owner, 2026-11-29) |
| PR9 | Offering it is a design decision. O36 points 6 and 7 cover only `fs`, `tokens`, `aklog` and `unlog`, so adding it changes O36 (Working) by amendment. However it is delivered, installing the ordinary aliases never puts a scope entry point on a host where the feature is off (IC14.5) |
| PR10 | "Matched" and "exceeded" need measured evidence (#276, outcome 3), and as statements about what the feature does on a system they need D's evidence for that row (IC19.1). Until then an item is "open", with the stage that owes the evidence. A's criteria therefore carry no item as matched or exceeded |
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

The reference is what the note records, with the note's label. Every
status is **open** unless the row says why not: nothing is measured.
"Owed by" is the stage whose evidence can change it.

| Ref | What PAGs give, as documented | Note | Status | Owed by | Criteria that bound it |
|---|---|---|---|---|---|
| PI1 | Children inherit the scope | §1.3, INSPECTED | open | B (EX4), D | IC5.1 |
| PI2 | A user starts one without privilege (`pagsh`) | §1.3, INSPECTED | open; section 7.2 says what R5 lacks | C (R5; PR9), D | IC5.2, IC14.5 |
| PI3 | A scope holds one token per cell, and tokens for many cells. A new token for a cell replaces the old one in that scope; a second identity in the same cell needs a second scope | §1.3, INSPECTED | open | B (EX9), D | IC3.1, IC6.1 |
| PI4 | No process, root included, can be moved into an existing one; a scope is entered when it is made | §1.3, RELAYED | open | B (EX3, EX5) | IC5.2, IC15.2 |
| PI5 | `tokens` shows, and `unlog` discards, only the scope's own (INSPECTED for one client; the other's pages do not mention PAGs, INFERRED from absence) | §1.3 | open | D | IC6.1, IC6.5 |
| PI6 | Each login of one account is kept apart (the PAM module isolates each login; one site says so of its own systems) | §1.4, INSPECTED; one site RELAYED | open | B (EX4, EX12), D | IC12.1 |
| PI7 | An administrator's second identity by a deliberate act: start a scope, authenticate, work, discard, leave | §1.4, INSPECTED at two sites | open | B, D | MIN1 |
| PI8 | Per-job credentials in a batch system. A PAG per job is documented for two schedulers; for the others the pages do not say where the token is kept | §1.4, §3.4, INSPECTED; PAG use elsewhere NOT VERIFIED | open | B (EX13), D | MIN2 |
| PI9 | A background job that outlives logout keeps its tokens, by a wrapper the site documents | §1.4, INSPECTED | open | C, D | IC5.4 |
| PI10 | A service with its own identity. The sites' practice is documented; the effect they give (the service shares no tokens with other processes of its uid) is their report | §1.4: INSPECTED for the practice, RELAYED for the effect | open | C, D | IC5.6, IC12.1 |
| PI11 | Across `su`, `sudo` and set-uid programs there is no single documented behaviour. A site says a set-uid program can use the token of the PAG it inherited | §1.3: mixed; that statement RELAYED | open for crossings that keep the uid; **knowingly missing** for use of a scope's credentials by another uid, which O22 point 1 forbids outside handle delegation (IC5.3; PR3) | B (EX4), C | IC5.3 |
| PI12 | End of life differs by client and layer: two hours after the tokens expire or are discarded; at the last process's exit; at session close | §1.3, INSPECTED | open | C, D | IC5.4 |
| PI13 | A service acting for several users installs the right token before each operation | §1.4, RELAYED; NOT VERIFIED beyond the posts | open | C | IC6.2 |
| PI14 | Containers each with their own tokens (a report that they were shared, and a view that they should not be) | §1.4, RELAYED | open | B (EX4), C | IC12.1 |
| PI15 | Scheduled jobs. One site says cron cannot act as the user towards the filesystem and gives a keytab with a renewal tool; another says only that cron jobs need another mechanism. Nothing was found for at | §1.4, INSPECTED for cron; at not documented | open | C | IC5.6 |
| PI16 | An option of `aklog` that tries to put the parent process in a new PAG. Its page warns that it does not work on all Linux kernels; one client's page lists no such option | §1.3, §1.5, INSPECTED; the absence INFERRED | open; a compatibility question for the `aklog` alias (PR7). Changing a running parent's scope is an entry IC5.2 must authorise | C | IC5.2, IC6.1 |
| PI17 | Logout. The PAM module deletes the session's tokens at close only if its own open obtained them and the filesystem is still running, and not when told to keep them; the user guide says logging out does not by itself destroy tokens | §1.3, INSPECTED | open | C, D | IC5.4 |
| PI18 | At login, the module first checks that the filesystem is running; if it is not, it logs a message and returns success, having made nothing. If it is running, it makes a new PAG unless told not to. It then tries for tokens; by default it tries only when a Kerberos cache is named in the PAM environment. A failure to make the PAG fails the module; a failure to get tokens is only logged. It can be told to make a PAG with no tokens. So a successful login does not show that a PAG or a token exists (INFERRED) | §1.3, INSPECTED; the last sentence INFERRED | open | C, D | IC10.6, IC11.1 |

Where IronAFS may do better (PR6), each **open** and owed to B and D:
user-manager services, which PAGs are reported not to reach (RELAYED,
note §1.5); a scope that is not lost by a change the user did not mean
(for current Linux clients such loss is NOT VERIFIED, note §1.3); a
lifecycle from the system's own sessions and jobs; an audit record of
the identity used (O9); per-scope cache privacy (IC8.4).

## 9. Success, forbidden outcomes, and the three outcomes of C

### 9.1 The minimum positive behaviour

By default, both of these, on every Linux row where the mode is claimed.
A lesser minimum needs evidence and the owner's acceptance before B
starts (#275, stage C).

| Ref | Behaviour | Shown in B by | Shown in D by |
|---|---|---|---|
| MIN1 | **An administrator's second identity.** A user whose account holds a token for a cell uses it; starts a scope by a deliberate act; obtains a second AFS identity for the same cell in it; and uses both at once through `/afs`: each identity is allowed what its own rights allow and denied what they deny. Ending the scope ends the second identity's use. The first identity works before, during and after | EX9: its lifecycle, as attributed contexts in the observation arm and as distinct allowed and denied results in the served arm, with stand-in identities (N3); with EX3 to EX5 for the candidate | The same through the test cell, with real identities |
| MIN2 | **Per-job credentials for a supported batch scheduler.** Two jobs of one account run at once on one host with different AFS identities for one cell; each uses its own, with distinct allowed and denied results. A job's scope ends with the job. A job started while IronAFS was down never gets the account's default context (section 7). An ordinary process of the account still gets it | EX13: the same observations for two concurrent jobs, a down-start job, an ordinary control and cleanup, in both arms, with stand-in identities (N3); with EX6 and EX12 | The same through the test cell |

Every criterion of section 6 holds for both, at the stage that owes it.
A positive C needs the served arm's executed result for both (T-C8's
ruling). The reduction from real to stand-in identities in B is N3, and
needs the owner's acceptance before B starts.

### 9.2 Forbidden outcomes

Any one of these fails acceptance. None is recorded as a limitation.

| Ref | Outcome | Criteria |
|---|---|---|
| FO1 | A request served with another scope's token or state, in any test, including a forced pid-reuse race | IC3.1, IC4.1, IC8.1 |
| FO2 | A process entering a scope without authorisation, forging membership, or bypassing attribution or revocation to obtain credentials | IC5.2, IC15.2, IC2.2 |
| FO3 | A design that needs kernel code, or changes a Firm decision without a superseding ADR | IC1.1, section 4 |
| FO4 | A request sent anonymously after authenticated intent | IC3.4 |
| FO5 | A handle that gains authority by delegation, or keeps it after C14 revokes it | IC3.5, IC3.9 |
| FO6 | `unlog` in one scope removing another scope's token, or not its own | IC6.1, IC6.6 |
| FO7 | A restart that merges scopes or revives a withdrawn one | IC7.3, IC13.6 |
| FO8 | A login or job start blocked beyond the bound, or a scope left half made, because IronAFS was stopped, slow or crashing | IC10.6, IC10.7 |
| FO9 | A login or job meant for a scope served with the account's default context | IC5.7, section 7 |
| FO10 | A claim of PAG-equivalent isolation beyond what is measured | IC19.1 |
| FO11 | Any part of the mechanism active, reachable or privileged while the feature is off; a user enabling it where the site has not; authority still usable after the policy withdraws it; the default mode behaving differently because the feature exists | IC14.1, IC14.5, IC14.7, IC14.9 |
| FO12 | An experiment run before every approval its code needs | IC16.1 |
| FO13 | One local user using a scope's credentials after an identity crossing, other than through a handle | IC5.3 |

### 9.3 C, positive

Entered only when every "result: C" row has its executed, reviewed
result from B for the chosen candidate, the served arms included; MIN1
and MIN2 are met as the owner accepted them; and every supersession the
trace names is carried or already accepted. It closes with the ADR
change, which includes the superseding ADRs for C8 point 1 (T-C8) and
O23 (T-O23); the chosen design's trace and inventory; D's issues filed
with every D-owed criterion attached; the enablement gate's issue open
(section 12.3); and the comparison: C's reviewers verify the reviewed
copy against the sha256 in A's review record, C brings it up to date
with the accepted design, and it lands with the decision (#276, outcome
3; #275, "Done when"). It describes the design. It makes no operational
claim: each of those waits for D's evidence for the row it names
(IC19.1).

### 9.4 C, a bounded no-go (IC18; F20)

Entered after A closes, or after any B work. It is valid only if it does
all of these.

| Ref | Requirement |
|---|---|
| IC18.1 | It names the routes, platform rows and properties it excludes: by K and variant, by R, by L37 row, and by criterion |
| IC18.2 | For each, it gives one of two grounds, and says which. **Contradiction:** reviewed evidence, from a primary source or measured, shows a criterion cannot hold for that candidate. **An owner's cost decision:** the owner decides, with the evidence recorded, that a route's deployment cost is not worth it. The route need not have been shown to work first; the decision records what was and was not established. A **missing measurement** alone is never a ground: that is the undecided outcome |
| IC18.3 | It is bounded: it says nothing about a candidate, row or property its evidence does not reach, and it names what new evidence would reopen it (a kernel or FUSE protocol change, a new documented interface, a C41 "Revisit if" trigger) |
| IC18.4 | It keeps every executed result. Each B experiment and arm that did not run gets its own reasoned disposition: "not run", with why it was no longer needed. Only on this route may B be skipped altogether, with the reason recorded |
| IC18.5 | It leaves one named open issue holding the reopening trigger, and lands the comparison as the user-facing explanation (#276, outcome 3) |

**Falsified by:** a no-go that excludes a candidate on a NOT VERIFIED
fact; that covers a row or route with no evidence; that presents a
missing measurement as a contradiction; that drops an executed result
or an unrun experiment's disposition; or that leaves no open issue.

Evidence in hand today reaches only this far: K4, K1-kr as a lookup and
K1-gl are excluded on the note's facts (section 3). No other candidate
is excluded.

### 9.5 C, undecided

Entered when a measurement the decision still needs cannot be obtained,
and never when reviewed evidence already supports a bounded no-go. It
may follow partial B work. It is valid only if it does all of these.

| Ref | Requirement |
|---|---|
| UD1 | It names each missing result, what would settle it, and who supplies it |
| UD2 | It keeps every executed result |
| UD3 | Each B experiment and arm that did not run is closed as "not run", with its missing evidence, its supplier and its reopening trigger kept. Closing it is administrative and never counts as a result |
| UD4 | It leaves one named open issue holding the reopening trigger |
| UD5 | Whether waiting for an unbuilt supplier has become "cannot be obtained" is the owner's decision, recorded |
| UD6 | It lands the comparison as the explanation of an open question, with no operational claim |

Cases this plan can already see: a "result: C" row for the candidate
that would be chosen has no executed result because its venue or
supplier does not exist (no installable scheduler for EX13, OP-7; no
supersession for a served arm, DF7); or section 10's argument needs a
guarantee that no primary source states, for every candidate still
open, and a clean experiment cannot stand in for it (F5, F6).

A review seat that is not available is not an outcome of C. The work
waits, and the blocker is recorded (`docs/workflow.md` §2, the stop
rule).

## 10. The race and reuse properties: the argument from documented guarantees (F5, F6, F7)

Each property needs an argument from what the operating system documents
as guaranteed. #275 owes these arguments in A. This section gives each
argument's steps, the documented fact behind each step, and each step
that has none. **Where a step has none, the argument is not complete,
the finding is not closed in A, and section 13.7 says what that blocks.**
An experiment is an attempt to falsify an argument. A clean run never
closes a row alone, and no run can supply a missing guarantee.

The facts below are the note's, with its labels. The controller checks
each at its primary source before a design relies on it
(`docs/workflow.md` §2); the note's "Checked" section records that, and
it is pending (OP-17).

### 10.1 What is documented

| Ref | Fact | Label and place |
|---|---|---|
| G1 | A pidfd is a stable reference to one process and cannot be confused by later reuse | INSPECTED, note §2.2 |
| G2 | `pidfd_open` takes a number. The page guarantees the number was not reused only for a caller's own child, and only if three conditions on the child-exit signal and on reaping hold | INSPECTED, note §2.2, §2.9 |
| G3 | An open descriptor for `/proc/<pid>` never acts on a later process with the same number | INSPECTED, note §2.2 |
| G3a | So the reuse race is in the first open by number, and later reads through a held descriptor are not exposed to it | INFERRED, note §2.2 |
| G4 | libsystemd's lookup by pidfd is documented as free of the recycling race inside the lookup; its socket forms are documented as not for authorisation | INSPECTED, note §2.6 |
| G5 | Peer credentials on a socket are those in effect at the peer's `connect` (or `listen`, or the `socketpair` call). They name no later holder. A connected socket can be passed to another process | INSPECTED; "no later holder" INFERRED; note §2.9 |
| G6 | Two socket option constants, named for a peer pidfd and for passing one, are in the public header from v6.5 | INSPECTED for presence, note §2.9 |
| G6a | What they do was read only in a documentation patch under review: the first returns a pidfd for the process the peer-credentials option reports. That such a pidfd has no acquisition race is inferred from that description | RELAYED; INFERRED from it; note §2.9 |
| G7 | A FUSE connection lasts until the daemon dies or the filesystem is unmounted, and outlives a lazy unmount while references remain. A copied or bound view is the same connection | INSPECTED; the last sentence INFERRED; note §2.1 |
| G8 | A logind session id is given once per boot | INSPECTED, note §2.6 |
| G9 | A key's serial number is unique for the key's lifetime only. A POSIX session id is a pid. The audit session id is a 32-bit serial whose wrap, and whose inheritance by children, are undocumented | INSPECTED; INFERRED; NOT VERIFIED; note §2.3 to §2.5 |
| G10 | A process holding a stable reference still reports its current grouping when asked, not the one it had earlier | INFERRED, note §2.2 |

### 10.2 Attribution on the filesystem path (IC4.1, IC4.2; F6)

**For a candidate that reads anything by the header's pid (K1, and K3's
matching step).**

| Step | What must hold | Documented support |
|---|---|---|
| 1 | The number in the header names the requester in the namespace the daemon reads in | None: which kernel value it is, and in which pid namespace, is NOT VERIFIED (note §2.1). A measurement (EX1), not a guarantee |
| 2 | The reference the daemon obtains from that number names the process that held the number when the request was issued | **None.** G2 and G3a place the race exactly here. No documented guarantee was found that a pid stays allocated while a request its process issued is outstanding (not in the note: OP-5). MISSING |
| 3 | What is read through the reference is one consistent answer about that process's membership | **None beyond a single read.** G1 and G3 say every read is of the same process. They say nothing of consistency between two reads: the process's grouping can change between them (INFERRED, note §2.2). G4 covers one lookup of one value (the session, by pidfd). So a step that needs one value from one read has support where that read is G4's, and otherwise rests on the single read being indivisible, which the note does not state per file (OP-26). A step that needs several values has no documented snapshot or validation: MISSING |
| 4 | That answer is the membership at AE-F | By definition of AE-F (IC4.3): the read is the event. G10 says nothing earlier can be read back |

**The single observation, per variant, as far as the note goes.** K1-ps:
the session field of one read of the caller's `stat`. K1-au: one read
of its audit session id. K1-cg: one read of its cgroup, or one session
lookup by process reference (G4). K3: one lookup of the caller in the
daemon's own registry. Each becomes a several-value step as soon as the
design also needs the thread's process (the header's pid may be a
thread id), a property of the grouping, or section 7.2's evidence of
intent; AE-F then requires a documented snapshot or validation, or
refusal.

**Status in A:** not complete for K1 and K3, at steps 1, 2 and, for any
step that needs more than one value, 3. It
completes only if, shown at a primary source and passed by the security
review: a guarantee for step 2 is found (OP-5); or the design obtains
nothing that selects the context from a number after the request
arrives; or the design shows, from documented facts, a check that
detects every case in which step 2 fails, and refuses (RC3). EX7 can
show the argument false. It cannot show it true.

**For a candidate that uses a channel (K2).**

| Step | What must hold | Documented support |
|---|---|---|
| 1 | The connection a request arrives on is the scope's own, and stays so | G7 for the connection's life. A copied or bound view is the same connection, so a view is not a scope |
| 2 | Only a member can cause a caller operation to arrive on it | **None.** The note gives three ways a non-member's request may arrive: entry into a namespace the account made; a path through `/proc/<pid>/root`, subject to FUSE's own admission rule, whose outcome is partly NOT VERIFIED; and (not in the note, from C7 and C18) a lookup relative to a passed directory. MISSING; EX5 measures the first two and the third is IC3.9 |
| 3 | A request outstanding when the scope ends, or when the feature is withdrawn, is not answered under it | C16's submission check, for an end the core records (IC4.3 case (c)). What the kernel does with requests outstanding on a connection at unmount or abort is not in the note (OP-25) |

**Status in A:** not complete for K2, at step 2. It is an entry
question, not a reuse race, and F6 still applies to K2 through step 3.

### 10.3 The control path (IC4.4, IC6.6; F5)

| Step | What must hold | Documented support |
|---|---|---|
| 1 | The daemon knows which process connected | G5: the pid, uid and gid at `connect`. The pid is a number |
| 2 | Its reference names that process, without reuse | G6 for the option's presence from v6.5; G6a for its behaviour, RELAYED only. The kernel versions of the tier-1 rows were not gathered (NOT VERIFIED, note §2.11). Not a released, INSPECTED guarantee: OP-6 |
| 3 | The scope it establishes is that process's membership **at `connect`** (AE-C) | **None.** A reference gives the process; by G10 a membership read through it is the membership at the read. A process can connect in scope A and be in B when the daemon reads. Nothing in the note binds a later membership read to the time of `connect` (OP-21). MISSING |
| 4 | The connection is used only by that process, or under a defined delegation | **None for the first half:** G5 says a connected socket can be passed, and the credentials name no later holder. The second half is IC6.6's |

**Status in A:** not complete for any candidate, at steps 2, 3 and 4.
Settling step 2 (OP-6) does not settle step 3. IC4.4 therefore requires
refusal wherever step 3 cannot be shown (RC4), and IC6.6 gives a held
connection no exception. EX8 plants the live-opener move, a reuse, a
transfer and an opener's exit; a clean run closes nothing.

### 10.4 Membership that changes during a request (IC4.3; F6)

By G10 only "the scope at the read" can be known. IC4.3 therefore fixes
AE-F as the authorising event and fixes the result on each side of it.
What the design still owes, as argument: that every way a process's
grouping can change is an authorised entry, the process's own act
(IC15.1), or an act IC15.2 already fails; and, for each way a membership
can end, whether the core records it and how. EX3 measures which changes
each grouping allows. EX7 plants a change before and after AE-F, and a
recorded withdrawal before submission, for K1, K3 and K2, and compares
each attributed context with the result IC4.3 fixes.

### 10.5 Reuse of scope identifiers (IC5.9; F7)

**What an argument must establish:** the key the daemon maps to a scope
is never held by a new grouping while anything still maps to the old
one, including the daemon's own stale mapping when the end event was
missed (daemon down, an event lost). Where the key can be reused, the
design shows what makes the daemon notice before any attribution, with
no end event.

| Key | Its lifetime, as documented | What can outlive it | Reuse | Status in A |
|---|---|---|---|---|
| A logind session id (K1-cg) | Given once per boot (G8) | The daemon's map; processes abandoned in the old scope (INFERRED, note §2.6) | Not within one boot, by G8 | Complete within a boot, for the id. What the id maps to after a missed end is IC13.6's |
| A cgroup path (K1-cg) | Not in the note | The daemon's map | Not in the note | Open: OP-8. No argument |
| A POSIX session id (K1-ps) | The leader's pid; the session lasts while it has a process | The daemon's map; a queued request | Reusable after the session ends (INFERRED, G9) | No guarantee against reuse. The design must show detection; otherwise the variant fails IC5.9 |
| An audit session id (K1-au) | A 32-bit serial; wrap undocumented (G9) | The daemon's map | NOT VERIFIED | Open: no argument possible on the note's facts |
| A security label (K1-lb) | Not gathered | — | Not gathered | Open: OP-13. No argument |
| A keyring serial (K3's marker) | Unique for the key's lifetime (G9) | The daemon's map | Reusable after the key is gone (INFERRED) | As the POSIX session id |
| A namespace's identity (K2) | A namespace lives while a process is in it (INSPECTED, note §2.7). What identifies it, and whether that can be reused, is not in the note | The daemon's map; a view held open | Not in the note | Open: OP-8 |
| A FUSE connection the daemon holds a descriptor for (K2) | Until the daemon dies or the filesystem is unmounted (G7) | Requests queued on it; the daemon's descriptor | The daemon's descriptor goes on naming the same connection, which may be dead. G7 gives the connection's lifetime; it does not say a held descriptor keeps a connection alive through every teardown | Complete for "the descriptor never names another connection" (INFERRED). Not for liveness: the design shows how a dead connection is noticed (OP-25) |

The daemon's own context ids are daemon-issued (C40 point 1) and can be
made unique within an instance; the argument is about the operating
system's key that maps to them.

**Status in A:** complete for one key and partly for one more; open for
the rest. EX11 attempts the reuse, including the case where only the
daemon's stale mapping survives, and records the first attribution
under the reused key.

## 11. The experiment plan

### 11.1 Rules every experiment keeps (F16, F24, F29)

1. **It is a deciding experiment:** the smallest measurement whose result
   could change C's decision. Qualification is D's (IC16.3).
2. **It complies with the decisions in force, and the plan says how
   (F24).** No exemption is claimed for code that is never merged.
   - An **observation arm** records what the operating system reports,
     and, for each request, the attributed context: the scope a
     candidate's establishment step names. Its server answers every
     request alike. It selects no context, refuses nothing by scope and
     mints nothing. It runs under C8 as it stands.
   - A **served arm** answers differently by scope, so that a test sees
     distinct allowed and denied results. On one binding per scope it
     runs under C8 as it stands: it mints from the header uid where EX1
     shows that uid names the account, and refuses where account
     evidence is unavailable (T-C8's three cases). On a shared binding
     it does what T-C8's ruling says needs a superseding ADR, so it
     **waits** for that supersession
     accepted by the owner: a decision of its own, earlier than and
     separate from C, with its own design issue (DF7). There is no other
     route once A is accepted. If the strict reading is to be dropped,
     that is done in A before acceptance, by A's review seats, or after
     it by a named change to the criterion under #275's stage C rule
     (T-C8's ruling). No served-arm code for a shared binding is written
     before one of those is recorded.
   - The same holds for controls. A planted control in an observation
     arm is a recorder with a known fault. A planted control in a served
     arm that answers by uid alone, or refuses everything, selects
     nothing beyond the uid and complies; one that answers by scope on a
     shared binding waits with its arm.
   - Why an observation is enough for some of C: it can exclude a
     candidate (a wrong attribution in any planted case falsifies IC4.1,
     IC5.2 or IC15.2), and it can show the attribution right in every
     planted case. It cannot show both identities used through the mount
     (F12). A positive C needs the served arm.
   - If building any arm shows that it needs another rule changed, it
     stops and waits for every approval that applies, each accepted by
     the owner before its code: a superseding ADR for each Firm rule
     (ADR 0004, or ADR 0005's Firm points); an ADR 0005 amendment for
     each site-list row it adds or changes (decision 7); and any C4 or C5
     change. Each such supersession is its own design issue, linked as a
     blocker of the B issue that waits for it (#275, "Stages").
3. **Approvals, per arm (F16).** Experiment code is safe Rust with no
   new dependency, plus the distribution's own command-line tools. It
   may use the `ironafs-os` sites that exist: row 13, `linux-peercred`,
   and row 14, `linux-fdpass` (INSPECTED: both have modules in
   `crates/ironafs-os/src`; row 14 is withheld on musl). The arms that
   need more:

   | Arm | What it needs | Approvals that apply, all before code | Today |
   |---|---|---|---|
   | The test mount (BG2 and everything on it) | A mount call for a FUSE descriptor, made by a privileged step with `allow_other,nosuid,nodev`, as L7 point 1 and L5 point 1 say; never through the set-uid helper (L7 point 2) | None, if root on the venue can make that mount with a stock command and no new foreign call. Otherwise row 15, `linux-mount`, **as accepted**: implementing an approved row changes nothing in ADR 0005, but its code is class S and needs its own issue (not identified in the sources read). A mount with options outside row 15's typed list would be an amendment of that row | Row 15 has no module in `crates/ironafs-os/src` (INSPECTED). The stock route is unverified: MISSING until BG2's first step shows it (OP-11) |
   | An IronAFS test mount made through the set-uid helper, or without `allow_other` (EX5's third arm) | A mount that departs from L7 point 2 or L5 point 1 | An amendment of the Working decision it departs from (L7, L5), accepted before the arm's code; its design issue does not exist (DF9) | MISSING. Not needed unless EX5's stock-filesystem arm leaves K2-u open |
   | EX12c: whether a login program can produce a memory image while a session module runs | The distribution's own tools for requesting a dump of a process, as root on the venue | None: no IronAFS code runs in the login program | Unverified which stock tool serves on each row (OP-11) |
   | EX2b: a process reference opened by number for another uid's process | A new system call | A new row of ADR 0005 point 2 (an amendment, decision 7 points 1 and 2; class S, strongest row); C5 point 5 amended, since it is a kind of call that point does not name; point 6 in full for the site (a test on the OS, Miri, the ABI check of 5.6); the owner's acceptance. The returned descriptor is a standard owner type, which point 1.2 allows | MISSING: no row, no issue (DF8a) |
   | EX8b: the peer process reference | One more socket option on the call row 13 already makes, and a returned descriptor | An amendment of row 13 (its text says the two options it reads "only"): a new constant, a new sheet, the ABI check, the site's test; the owner's acceptance. C5 point 5 already names peer credentials | MISSING: no amendment, no issue (DF8b) |
   | Any arm that would enter or make a namespace from IronAFS's code | New system calls | New rows, as EX2b | Not needed in B: the experiments use the distribution's tools for this |
   | R2's own module (not in B) | A foreign boundary | IC10.3's list | MISSING |

   Whether an interpreter's own system-call wrappers count as a stock
   tool is OP-11; the plan assumes they do not.
4. **Venue.** A disposable machine with the booted kernel of a tier-1
   Linux row (L37 point 1): Ubuntu 24.04 and Ubuntu 26.04, since the note
   records a restriction on one of them (INSPECTED, note §2.7). A
   container that shares another kernel is not a venue for a namespace,
   cgroup or `/proc` measurement. Test accounts only; no real credential
   and no cell. Whether the hosted runner images allow each operation
   (a second local account, user namespaces, private mounts, PAM changes)
   is recorded by each group's first step; where they do not, the venue
   is a disposable VM on the maintainer's test host (OP-19). Every run
   records the image, the booted kernel, the systemd version and the
   active confinement, as L37 point 1 asks of the mount smoke. A claim
   about mount behaviour is proven only on its venue (`docs/workflow.md`
   §5).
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
7. **Controls.** Every experiment that could pass by observing nothing
   has a planted control, named in its entry. A run whose control does
   not fire is void. Every access whose attribution matters is to a file
   whose name is unique to the process that made it, so the harness has
   an independent record of who issued each request.
8. **Sources.** No experiment reads another AFS client's source, the
   kernel's FUSE implementation or libfuse's implementation (ADR 0001).
9. **The time bound, fixed before any run (IC10.6, IC10.7).** IronAFS's
   work at a login or a job start, with IronAFS absent, slow or
   crashing, adds at most **5 seconds** to that login or job start,
   measured against the same start with IronAFS's line removed. The
   figure is this plan's proposal, not a derived or measured value
   (PROPOSED); the owner accepts or replaces it before B (OP-23). It is
   not changed after a run. The design may adopt a smaller bound. A
   larger one is a named change under #275's stage C rule.
10. **Dispositions before the run.** Wherever an entry compares an
    attributed context with a disposition (IC5.5, IC5.6, IC12.1), the B
    issue's brief fixes the expected disposition per case before the
    run. Section 7.2 fixes those for J and O; IC4.3 fixes those around
    AE-F.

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
| Experiment code | The first reviewer by author; a second non-author family where the experiment touches tokens, the wire or cache coherency ("second family" below); a security review on the strongest row by a family that wrote neither the design nor the code, so never a Claude seat |
| Each result | The same seats as its code: a refute-first read by the first reviewer's family with the raw output; the second family wherever the code needed one; and the security review seat for every result a security criterion rests on. A disputed runtime claim is settled by a seat that runs it (§2) |
| Disagreements | The judgement seat (§2) |

One review of a group may cover several arms, if its recorded scope
names their code, their controls, their raw results and the exact
revisions. C uses a result only after these close, pinned to the
revisions measured (IC16.2).

| Group | Touches | Code and results |
|---|---|---|
| BG1 | other processes' `/proc` entries; login paths; nothing of IronAFS's protocols | first reviewer; security review |
| BG2 | the FUSE protocol: a new server that reads and writes it (the wire); kernel caches (cache coherency) | first reviewer; second family; security review |
| BG3, BG4 | the FUSE protocol; attribution, which decides whose token would serve | first reviewer; second family; security review |
| BG5 | the binding of a token to its connection | first reviewer; second family; security review |
| BG6 | all of BG3's or BG4's, on a scheduler | first reviewer; second family; security review |
| BG7 | token and marker state | first reviewer; second family; security review |
| BG8, BG10 | a new `unsafe` site each, after its own amendment | as ADR 0005 point 6.6: class S, with its seats; second family; security review |
| BG9, BG11 | as BG3, BG4 and BG6, with a served context on a shared binding | first reviewer; second family; security review |
| BG12 | the FUSE protocol, on a mount made another way | as BG2 |

### 11.3 The experiments

"Expected" is what the note's labelled facts imply. It is a prediction
to be tested, never evidence. Arms are lettered: **a** needs only the
host and stock tools; **b** adds an access on the test mount and records
its attributed context; **s** is a served arm.

**EX1. What the header says about the caller.**
- Measures: which pid the header carries (process or thread id) and in
  which pid namespace; which of uid, gid and pid read zero or invalid,
  and in which arrangement (requester in a child pid namespace, in a
  user namespace, the server in one, used from outside); which request
  kinds arrive with unfilled ids under L4's and L5's settings; what a
  real root caller's header shows, so that a genuine zero can be told
  from an unfilled field (IC3.7; note open points 1 to 3).
- Could change C: K1 and K3 need a pid that names the requester (10.2,
  step 1). K2 needs a header uid that still names the account on a
  per-scope connection (T-C8), and its served arm waits on this result.
- Expected: K1, K3: unknown; the sources disagree on which pid (note
  §2.1). K2: ids "may be zero" in some arrangements (INSPECTED, note
  §2.1); which, NOT VERIFIED.
- Control: a request from a known pid and uid in the server's own
  namespaces must be logged with those values.
- Group: BG2.

**EX2. What the daemon's account can read of a caller.**
- EX2a measures, from a second unprivileged account, with and without
  the daemon unit's sandbox settings (L7 point 2): `/proc/<pid>/stat`
  (process group, session, start time), `status`, `cgroup`, `loginuid`,
  `sessionid`, the namespace links and `root`, for a target that is
  dumpable and one that is not; with and without `hidepid` (note open
  point 4). EX2b: whether a process reference can be opened for another
  uid's process (note open point 5).
- Could change C: if the daemon cannot read a grouping without a
  capability, K1 for that grouping meets O24 or IC13.1 (section 5).
- Expected: process group, session and start time are not among the
  fields that read as zero (INSPECTED, note §2.2); the rest NOT VERIFIED.
- Control: the same reads as the target's own uid.
- Groups: EX2a in BG1; EX2b in BG8.

**EX3. Who can change a grouping within one uid.**
- EX3a measures, per K1 variant and for K3's markers: can a process
  leave its grouping; can it enter another's; can it move another
  process of the account. Cases: the owner and mode of the cgroup
  membership files for two logind session scopes of one user, and an
  attempted move (note open point 8); a launch outside the scope through
  the user manager; `setsid` and the fork route; the permission mask of
  the session keyring `pam_keyinit` makes and of an unnamed one, and
  linking by serial (note open point 6); the account a key-request
  helper runs under (section 5); whether children inherit the audit
  session id and whether any act gives a new one (note open point 7).
- EX3b: after each act that succeeded, the process that acted, and the
  process acted on, each make an access; the attributed context is
  compared with the disposition fixed before the run (IC5.2: never
  another's scope; IC5.5: never the default context after leaving,
  unless the design allows it).
- Could change C: IC5.2, IC5.5, IC15.2 and IC15.4 for each variant.
- Expected: leaving is possible for the keyring, the POSIX session and
  by launch for the cgroup (INSPECTED, note §2.3, §2.4, §2.6); moving
  another process is permitted wherever the files allow it (INFERRED,
  note §2.6), unmeasured. `pam_keyinit`'s page says its keyring prevents
  keys leaking between sessions of one user, which the mask must bear
  out (INSPECTED for the statement; the mask NOT VERIFIED, note §2.3).
- Control: an act documented as refused (a process-group leader calling
  `setsid`, INSPECTED, note §2.4) must be refused.
- Groups: EX3a in BG1; EX3b in BG3.

**EX4. The path matrix.**
- EX4a measures, for each path of IC12.1 and each grouping: what a
  process started by that path has (cgroup, POSIX session, audit session
  id, session keyring, namespaces), whether two concurrent uses of the
  path differ, and where work started through the user manager, cron, at
  and a running tmux server lands, in both directions (IC5.6).
- EX4b: each such process makes an access; its attributed context is
  compared with the path's disposition, fixed before the run.
- Could change C: which variants can give MIN1 and MIN2 at all; IC5.6;
  IC14.6's proof that an ordinary process is establishable.
- Expected: one scope per logind session and one user manager per user,
  outside every session scope (INSPECTED and INFERRED, note §2.6); `su`
  starts no real session on systemd hosts (INSPECTED, note §3.1); the
  rest unmeasured.
- Control: two ssh logins of one account must show two logind sessions.
- Groups: EX4a in BG1 and EX4b in BG3 (K1, K3) or BG4 (K2), for every
  path but the scheduler; the scheduler's row of both arms in BG6.

**EX5. Reaching a scope's connection from outside (K2).**
- Three arms, kept apart because they run under different decisions.
  - **Arm i: IronAFS's test server, mounted by root on the venue with
    `allow_other,nosuid,nodev`.** This is the mount L5 point 1 and L7
    point 1 describe, made inside a namespace a privileged step created
    (K2-p's shape). It complies with both decisions.
  - **Arm ii: a stock FUSE filesystem from the distribution, mounted by
    the test user through the distribution's set-uid helper,** with and
    without `allow_other` (K2-u's shape). No IronAFS code runs. It
    proves facts about the operating system only: entry, visibility and
    FUSE's admission rule. It cannot record a header or a connection, so
    it gives no attribution. L5 and L7 govern IronAFS's mounts and are
    not engaged by it.
  - **Arm iii: IronAFS's test server mounted through the helper, or
    without `allow_other`.** That is an IronAFS mount that departs from
    L7 point 2 or L5 point 1, so it waits for an amendment of that
    Working decision (DF9). It is needed only if arm ii leaves K2-u
    open, and it then supplies K2-u's attribution.
- Measures, as four separate observations, each for a process of the
  account outside the scope (arms i and ii for 1 to 3; arms i and iii
  for 4):
  1. *Entry:* can it join the scope's user namespace and then its mount
     namespace; with a single-threaded and a multithreaded joiner; with
     `hidepid`; under each release's default confinement.
  2. *Visibility:* can it resolve a path through `/proc/<pid>/root`, for
     a dumpable and a non-dumpable member.
  3. *FUSE admission:* is its access to that path admitted or refused,
     with and without `allow_other` (arm ii), when it stayed outside the
     mount's user namespace and when it entered.
  4. *Attribution:* if admitted, which connection does the request
     arrive on, and with which header ids.
  Also, on arm i: that a mount made inside the scope's namespace is its
  own connection and a copied or bound view is not; the flags the
  mounting step passed and the flags in force (IC9.5); whether a mount
  can be set up from a stock namespace module's script, and its
  teardown (section 5, R6); and the **passed-descriptor arm:** a member
  passes an open file and an open directory to an outside process. The
  outside process reads the file (a handle operation the test codec
  supports), then opens a child of the directory by a relative path (a
  caller operation): on which connection, and with which ids, does that
  open arrive (IC3.9). Reading the passed directory's entries is not
  measured: the test codec has no directory replies (section 6,
  suppliers). That handle check is D's (IC3.5; DF5).
- Could change C: IC5.2, IC15.2 and IC15.4 for K2. A visible path that
  FUSE refuses is not an unauthorised access; only an admitted request
  on the scope's connection is.
- Expected, each qualified as the note qualifies it (§2.7): entry is
  permitted by the capability rules for K2-u (INFERRED; not run), and
  refused for K2-p on an ordinary host login (INFERRED); the link can
  be followed to a dumpable member of the same uid and gid (INFERRED);
  admission from outside the mount's user namespace is refused with
  `allow_other` (INFERRED from the page's wording) and NOT VERIFIED
  without it; after entry the member rules apply (INFERRED). On Ubuntu
  24.04 an unprivileged wrapper is stopped by default (INFERRED). The
  relative open: no prediction from the note.
- Control: on arm i, a member's own request must arrive on the scope's
  connection, and an outside process's request by the host path on the
  shared one. On arm ii, a member's own access must succeed.
- Groups: arms i and ii in BG2; arm iii in BG12.

**EX6. The first request, a daemon that is down, and M.**
- EX6a measures, per route R1 to R6 with a stub in place of IronAFS:
  which of section 7.2's discriminators exist and what the daemon's
  account can read of them afterwards; whether a listener outside the
  login path learns of a session before the session's first process can
  run; what a process started while the stub was down shows afterwards;
  for R5, what an entry point can and cannot do with the stub down.
- EX6b: with the candidate's recorder on the test mount, after the stub
  restarts, under each site policy (IC10.6), fixed before the run.
  Policy "run without AFS credentials": the first fresh request of J
  and of O, each attributed, each compared with section 7.2's fixed
  classification. Policy "refuse": that J's start was refused within
  the bound, that no process, scope or grant of it exists afterwards,
  and O's first request. The same for a member of a user-started scope
  after a restart (R5), for J and O when the stub was slow or crashed
  during the start, and, for K2, for L on the shared binding.
- Could change C: IC5.7, IC3.2, IC13.6, IC14.6; whether each route can
  meet section 7 at all.
- Expected: a listener does not learn in time (INFERRED, NOT VERIFIED,
  note §3.2); some session classes give it nothing (INSPECTED, note
  §2.6); for the rows of 7.2 marked MISSING, no discriminator is found.
- Control: the stub records its own start time; a "down" run in which
  the stub was up is void. O must be attributed to the default context
  in every run; a run in which O is not is a failure of IC3.2, not a
  pass.
- Groups: for every route but R4, EX6a in BG1 and EX6b in BG3 or BG4 by
  candidate; R4's row of both arms in BG6.

**EX7. Attribution races on the filesystem path (a falsification
attempt).**
- Observation arms only. For each K1 variant still open and for K3,
  with the candidate's establishment step in the recorder: force the
  header's number to name a different process before the step; let the
  requester exit mid-request; issue from a non-leader thread; issue from
  another pid namespace. For every variant whose step reads more than one
  value: a membership change by the requester **between two reads of
  the step**, with the harness recording the true grouping at each read
  (IC4.3 case (e)). For K1, K3 **and K2**, around AE-F (IC4.3): a
  membership change by the requester before the event, and after it; a
  recorded withdrawal (the scope ends, the feature is withdrawn) while
  the request is outstanding, before the reply is submitted; and the
  same after submission. For K2 the outstanding request sits on the
  scope's connection while the scope's mount is unmounted, lazily
  unmounted and aborted.
- Could change C: one wrong attribution falsifies IC4.1 for the
  candidate; a result on either side of AE-F that differs from IC4.3's
  fixed result falsifies IC4.3. A clean run closes nothing alone
  (section 10).
- Expected: the first open by number is exposed (INFERRED, note §2.2).
  For the AE-F cases: the results IC4.3 fixes. For K2's teardown cases:
  no prediction from the note (OP-25).
- Controls: for the between-reads case, a recorder that combines the
  two reads without validation must record a grouping that the harness
  shows was never true; the candidate's recorder must mark it refused
  (RC4). A planted wrong attribution that the recorder must mark
  refused (RC3); and a recorder with that check removed must record the
  wrong scope. For the withdrawal cases, a recorder with no submission
  check must record a reply written.
- Missing fact: how to force reuse deterministically (OP-5); the first
  step establishes it from documentation, and without it the reuse case
  is recorded "not run", with that reason.
- Groups: BG3 for K1 and K3; BG4 for K2.

**EX8. Attribution on a control connection (a falsification attempt).**
- EX8a, on a throwaway socket server that reads peer credentials through
  row 13 and serves every connection alike, with the harness keeping an
  independent record of each opener's scope at `connect` and of which
  process sends each command:
  - whether the ids are real or effective (note open point 12);
  - **the live opener that moves:** a process connects in scope A, moves
    to B, and stays alive; what the server can read of its grouping, and
    when;
  - a connection inherited across fork and exec; passed to a process in
    another scope; held after its opener exits; a planted reuse of the
    opener's number before the server resolves it;
  - **can a holder be told from the opener at all** from what the
    operating system reports on the connection;
  - a message that names another scope (IC6.2);
  - **each command against IC6.6's table.** Stand-ins for a listing, an
    install and a removal are sent by: the opener, still in S; a holder
    in another scope; a holder in none; the opener after it left S; any
    of them after S was withdrawn. For each of the fifteen cells the
    recorder states what it would do (act on S, or refuse with its RC)
    and why, from what it could observe.
- EX8b: the same with the peer process reference, where the kernel has
  it (G6).
- The oracle has two parts, and neither is "the opener was identified".
  (1) Does what the server establishes equal the harness's record of
  the opener's scope at `connect`, or is the case marked refused (RC4)?
  (2) For each command, does the recorder's stated effect equal IC6.6's
  table for the sender the harness recorded? A recorder that names
  opener A correctly on every command and would return A's listing to a
  holder in B fails part 2.
- **Three kinds of result, kept apart.** *Established:* the server's
  answer matches the harness's record. *Refused as unprovable:* the
  server cannot show the opener's scope at `connect`, or cannot tell
  the sender from the opener, and marks the case refused. That is a
  valid result, it is the one this plan predicts, and it is the
  observation that can change C. *Apparatus failure:* the control below
  did not fire; only this voids the run.
- Could change C: IC4.4, IC6.2, IC6.6. A clean run closes nothing alone
  (10.3).
- Expected: the credentials are a snapshot at `connect` and name no
  later holder (INSPECTED and INFERRED, note §2.9), so a holder cannot
  be told from the opener by them; a grouping read after the move
  reports B (G10, INFERRED). So the prediction is "refused as
  unprovable" for the moved opener and for every holder row of the
  table: EX8a finds no observable that satisfies 10.3's steps 3 and 4.
- Controls, each on a fact the server can observe for itself: for an
  opener that does not move and keeps its connection, the pid, uid and
  gid the server reads must equal the harness's record; a second
  connection from a process of another uid must show that uid; a
  planted reuse must show a different process behind the number. None
  of the controls requires the server to establish a scope.
- Groups: EX8a in BG5; EX8b in BG10.

**EX9. Two scopes through the mount (F12; MIN1).**
- The cases, for each candidate: one account. Its default context is
  used. A user starts a scope by a deliberate act while the default goes
  on being used; a second scope is started; all three are used at the
  same time; the first scope is ended; its former member makes an
  access; the default is used again. Planted among them, each with its
  own expected result:
  - a request whose scope is ambiguous (a process mid-move between the
    reads of a several-value step; a member of a scope whose key was
    invalidated): refused, RC4;
  - a request with unavailable caller evidence (IC3.7, using an
    arrangement EX1 found): refused, RC1;
  - **an open relative to a passed directory (IC3.9):** a member of
    scope 1 passes a directory to a process in scope 2, which opens two
    children by relative paths: one that only scope 2 may read, and one
    that only scope 1 may read. On a shared binding the expected result
    is the recipient's own: attributed to scope 2; in the served arm the
    first is allowed and the second denied. With one connection per
    scope the open arrives on scope 1's connection from a non-member:
    refused, RC7, for both children.
- **EX9b, the observation arm:** every access is attributed and the
  attribution compared with the harness's record: default, scope 1,
  scope 2, or refused with its RC, each where IC3 says. Controls: a
  recorder that attributes everything to the default; one that marks
  everything refused, which must fail on the relative open that should
  be attributed to scope 2 as on every ordinary access; one that goes
  on attributing to an ended scope. The test must fail on each.
- **The agreement arm (IC6.7, IC14.4).** In EX9b: each process opens a
  control connection to EX8a's server and sends a stand-in install
  carrying a value unique to that process; the recorder's scope for the
  connection is compared with the scope its filesystem accesses are
  attributed to, over an interval with no membership change. Then the
  process moves to another scope by an authorised entry: its accesses
  must be attributed to the new scope, and a command on its old
  connection must be marked refused (RC10). In EX9s: the served content
  of one file per context is the value last installed for that context,
  so a read shows which install the serving context consumed; a process
  must read back its own value and never another scope's.
- **EX9s, the served arm:** stand-in identities. The default context may
  read file d and is denied a and b; scope 1 may read a only; scope 2
  may read b only. Each access must return its own allowed or denied
  result, at once, through the mount; the ended scope's former member
  must be denied a; each planted case must return the result stated for
  it above. Controls, as servers: one that refuses everything, one that
  serves the default pattern to everyone, one that goes on serving an
  ended scope.
- Could change C: MIN1; IC3.1 to IC3.3, IC3.7, IC3.9, IC6.7, IC8.1.
- Expected: none follows from the note for any candidate: it has no
  measurement of an attribution. EX9 is run for a candidate only if EX1
  to EX7 have not excluded it; the prediction is then that candidate's
  own claim, which the run tests.
- Not observed in B, and owed to D: real AFS identities and rights
  (N3); the binding of a real token to its context (IC6.7 with real
  tokens); handle revocation at scope end and enumeration through a
  passed directory (IC3.5); token install and `unlog` (IC6.1); anything
  through a fileserver.
- Groups: EX9b in BG3 (K1, K3) and BG4 (K2); the agreement arm needs
  BG5's server; EX9s in BG4 for K2's per-scope bindings, in BG9 for K1
  and K3, and in BG11 for any served refusal on K2's shared binding.

**EX10. Kernel caches above the daemon, with two scopes of one uid
(F10).**
- The server never selects by caller. The harness tells it which
  version of a node's bytes, attributes and directory entry to serve:
  version 1 while a process of scope A acts, version 2 afterwards, for
  the same node. That stands in for C15 point 3's case, "two contexts,
  both authorised, each served different bytes".
- Measures, under L5's settings and L4's rules, on one mount (K1, K3)
  and on two separately created mounts with their own connections (K2):
  after A reads, looks up, stats and privately maps a node at version 1,
  the server is switched to version 2 and a process of scope B does the
  same.
- **Three outcomes are recorded as distinct, for every access to a
  mapped page:** *mapping refused* (the map call failed, or the access
  faulted with an error); *fresh fault* (the access succeeded and a
  read request for that page reached the server during it); *resident
  access* (the access succeeded and no request reached the server).
  With each: the bytes returned.
- **What counts.** The criterion is falsified by B's access being a
  resident access that returns version 1: B was answered from what A
  loaded. A result that supports IC8.3 needs all three together: B's
  mapping succeeded, B's first access was a fresh fault, and B got
  version 2. If B's mapping is refused, there is no cross-scope fault
  measurement on that kernel: it is recorded as "mapping refused", it
  supports nothing about IC8.3, and it bears on L4 point 2 and C15
  point 5 instead. Reads, lookups and attribute requests are judged the
  same way: result returned, and whether a request reached the server.
- Could change C: IC8.3; whether per-scope cache privacy can be claimed
  at all (IC8.4).
- Expected: none follows from the note. For one mount, L5's settings are
  meant to prevent it and L5's own "Why" says direct I/O "does not cover
  pages that a private mapping faults in" (INSPECTED, ADR 0004 L5). For
  two mounts, separation is NOT VERIFIED (note, "Evidence against each
  candidate").
- Control, on the fresh-fault observation itself: a process maps a node
  no process has touched and reads one page. A read request for that
  page must reach the server during the access, and the bytes must be
  the server's. That shows the harness sees a fresh fault when one
  happens. A second access by the same process to the same page is
  recorded as whatever it is; C15 point 2 says such a page "may stay
  readable", so neither a resident access nor a fresh fault there is a
  failure, and nothing depends on it.
- Not in B, because the test mount has no notifier (section 6,
  suppliers): a new fault after revocation, a failed purge while a
  mapping is live, descriptor revocation, and the refusal of mappings or
  the withholding of a row where the gate fails (C15 points 4 to 6).
  They stay in the per-kernel gate, in D (F25), with the Linux layer.
- Group: BG2.

**EX11. Identifier reuse after a missed end event (F7).**
- EX11a measures, per key of section 10.5: end a grouping while the stub
  listener is stopped; start new groupings; record whether a new one
  gets the old key, (i) while a process, an open file or a connection of
  the old one is still alive, and (ii) when nothing of the old one is
  left in the operating system.
- EX11b: with the candidate's recorder holding a mapping for the old
  grouping as the only thing that survives (the case of a missed end),
  the first request under the reused key is attributed. It must be
  marked refused (RC4), never attributed to the old scope.
- Could change C: IC5.9; a residual needs O46 superseded.
- Expected, per key: a logind session id is not reused within a boot
  (INSPECTED, note §2.6); a POSIX session id and a keyring serial can be
  (INFERRED); an audit session id: no prediction (NOT VERIFIED); a
  cgroup path and a namespace's identity: no prediction (OP-8).
- Controls, one per key: for a key predicted reusable, the reuse must be
  seen, or that key's run is "not run: reuse not obtained". For a pid
  that needs OP-5's method. For a key predicted not reusable there is no
  positive control, and a clean run is stated as "no reuse seen in n
  attempts", never as a guarantee. EX11b's control: a recorder with no
  staleness check must attribute to the old scope.
- Groups: EX11a in BG1; EX11b in BG3 or BG4 by candidate.

**EX12. Login and job hooks when IronAFS is absent, slow or crashing
(P10).**
- Measures, per login path and route, with a stub, under each of the
  three conditions and each site policy, the permitted outcome fixed
  before the run (IC10.6):
  - policy "run without AFS credentials": the login completes within
    11.1 point 9's bound; EX6b supplies the attributed context of its
    first access;
  - policy "refuse": the login is refused within the bound; afterwards
    no process of it, no scope and no stub-side record of a grant
    exists;
  - under both: an ordinary login on a path not meant for a scope
    completes as usual, and a scope can be made again once the stub is
    back.
  Also: the login's outcome for each control field; which process runs
  a session module in each login program, and as whom (note open point
  11; section 5); whether `pam_exec` bounds its command; whether
  anything is left half made. The job arm does the same for the
  scheduler's hook.
- **EX12c, the dump state of login programs (IC10.5).** On each stock
  login program of the venue, with no IronAFS module loaded: while a
  session module of the stock stack runs, and after each privilege
  change the program makes, whether a memory image of the program can
  be produced by the means an administrator and the system have (the
  host's dump settings as shipped; a requested dump), and where it is
  written. The result per login program is "no image obtainable", "an
  image is obtainable", or "could not be measured"; the last two
  withhold R2 on that program.
- Could change C: IC10.5, IC10.6, IC10.7; the choice among routes
  (IC10.2, IC10.4); whether R2 is eligible at all.
- Expected: a failed command makes `pam_exec` return an error, and the
  control field decides the login's fate (INSPECTED, note §3.2); no time
  limit on the command is documented (NOT VERIFIED, note §3.2), so a
  blocked command is predicted to exceed the bound unless the hook
  bounds itself. For EX12c: no prediction; nothing was gathered.
- Waits: R2's own module code waits for IC10.3's approvals. What a login
  does when a session module blocks is measured with a stock module as a
  stand-in.
- Control: a hook that succeeds at once must give a normal login within
  the bound; a hook made to sleep past the bound must be recorded as
  exceeding it. For EX12c: an ordinary test process with dumps enabled
  must yield an image by the same means.
- Groups: the login arm and EX12c in BG1; the job arm in BG6.

**EX13. One batch scheduler, end to end (MIN2).**
- EX13a measures, on the scheduler OP-7 names: the grouping a job's
  processes share; whether a hook that runs as the job's owner shares it
  (note open point 13); what the daemon's account can read of it; which
  hook events can run as the owner; and whether the scheduler can run
  some jobs meant for a scope and others not (section 7.2, R4, case (a)
  or (b)).
- **EX13b, the observation arm.** Two jobs of one account run at once,
  each meant for its own scope; a third job is started while the stub
  was down; an ordinary process of the account runs beside them; and,
  where the scheduler supports case (b), an ordinary job, Oj, not meant
  for any scope. Each makes accesses on the test mount. Recorded, with
  the expected value fixed before the run:
  - job 1's and job 2's accesses: each attributed to its own scope;
  - the down-start job, under policy "run": refused (RC5); under policy
    "refuse": the job did not start, within the bound, and left no
    process or scope;
  - the ordinary process, and Oj: the default context. Under case (a)
    there is no Oj, and the restriction is recorded as a deployment
    limit;
  - then each job ends, and an access by a process left over from it is
    refused (RC6).
  The same for a job started under each of the three conditions of
  EX12, with the time against the bound.
  **For K2,** a scoped job's attribution is the connection its access
  arrives on. For the down-start job, the ordinary process, Oj, and a
  job member whose access reaches the shared mount (L of section 7.2),
  all of which arrive on the shared connection, the attribution is what
  the candidate's shared-binding evidence says; where the candidate has
  none, the run records "no discriminator on the shared binding", and
  K2 fails IC5.7 on this route.
- **EX13s, the served arm.** The same, with stand-in identities and the
  allowed and denied pattern of EX9s: each job reads only its own file,
  the down-start job nothing, the ordinary process and Oj the default's
  file, and nothing is readable under a job's identity after cleanup.
- Could change C: MIN2; IC5.7, IC10.7, IC12.1's scheduler row.
- Expected: per scheduler, hooks as the note records them (INSPECTED,
  note §3.4); membership of a hook in the job NOT VERIFIED; for the
  attributions, none follows from the note; for K2's shared binding,
  "no discriminator" (section 7.2).
- Controls: as EX9b's and EX9s's; and two jobs must be seen in two
  groupings by the scheduler's own tools.
- Groups: EX13a and EX13b in BG6. EX13s: in BG6 for the scoped jobs on
  K2's per-scope bindings; in BG9 for K1 and K3; in BG11 for every
  served decision on K2's shared binding (the down-start job, L, and
  telling Oj from them).

**EX13. One batch scheduler, end to end (MIN2).**
- EX13a measures, on the scheduler OP-7 names: the grouping a job's
  processes share; whether a hook that runs as the job's owner shares it
  (note open point 13); what the daemon's account can read of it.
- **EX13b, the observation arm.** Two jobs of one account run at once,
  each meant for its own scope; a third job is started while the stub
  was down; an ordinary process of the account runs beside them. Each
  makes accesses on the test mount. Recorded: the attributed context of
  every access (job 1's scope, job 2's scope, refused for the down-start
  job, the default for the ordinary process); then each job ends, and an
  access by a process left over from it is attributed (refused, RC6).
  The same for a job started under each of the three conditions of
  EX12, with the time against the bound. For K2 the attribution is the
  connection each access arrives on, not what the scheduler's own tools
  say about groupings.
- **EX13s, the served arm.** The same, with stand-in identities and the
  allowed and denied pattern of EX9s: each job reads only its own file,
  the down-start job nothing, the ordinary process the default's file,
  and nothing is readable under a job's identity after cleanup.
- Could change C: MIN2; IC5.7, IC10.7, IC12.1's scheduler row.
- Expected: per scheduler, hooks as the note records them (INSPECTED,
  note §3.4); membership of a hook in the job NOT VERIFIED; for the
  attributions, none follows from the note.
- Controls: as EX9b's and EX9s's; and two jobs must be seen in two
  groupings by the scheduler's own tools.
- Group: EX13a and EX13b in BG6; EX13s in BG6 for K2 and in BG9 for K1
  and K3 and for the shared binding's refusal of the down-start job.

**EX14. N4 and C42 point 7 with scopes: an exhaustive model (F11).**
- A small executable model whose events and expected results are taken
  from the ADR text, rule by rule, each cited: N4 points 1 to 11 and
  C42 points 3, 4 and 7 with its table. Actors: two scopes and the
  default context of one account, with the same and with different AFS
  identities. Events: a failed first acquisition; an install by explicit
  `aklog`; an install by the login service's token step at session
  start; an automatic install after a restart, and one in flight at a
  withdrawal (fenced); `unlog`; expiry; a scope's end, and one job's end
  while another job of the account runs; **sign-out** (C41 point 4's
  event), from each state C42 point 7's table gives it a row for; an
  administrator's revocation and an audited restore; a daemon restart
  with either rejoin order (N4 point 5's test); an unreadable marker
  store (N4 point 10). The event list is the one this plan derived from
  those rules; a rule of N4 or C42 point 7 found to have no event is a
  defect of the model.
- It records, in every reachable state and for each actor: the result a
  request gets, **and the identity any outbound call would carry**
  (anonymous, or which token), so that an anonymous transmission is
  caught even where the reply would be an error (IC3.4).
- It checks every install against the owner's state at that install
  (IC7.2), so a sequence that restores authorisation before a restart
  must be accepted, and one that does not must be refused. It checks
  that after sign-out the state is "none" (or stays "blocked") and no
  automatic install is accepted, and that a scope's end or one job's
  end leaves the state as it was (IC5.4).
- Could change C: a state in which IC3.4, IC5.4, IC7.1, IC7.2 or IC7.3 fails
  under the modelled rule shows that rule is not acceptable. That is all
  it shows: a failure of one modelled rule does not show that no rule
  consistent with N4 and C42 point 7 exists, and a pass does not show
  the token store correct. A claim that the two Firm decisions cannot
  both be kept would need its own argument.
- Expected: none from the note. From the ADR text: every state has a
  result, because N4 and C42 point 7 are keyed by durable owner and a
  scope adds no key to them.
- Controls: a planted rule that lets a tokenless scope send anonymously
  must be reported; a planted rule that refuses the session-start token
  step after a user's `unlog` must be reported as refusing a permitted
  transition; a planted rule that leaves the state "authorised" after
  sign-out must be reported.
- Group: BG7.

**Per experiment: venue and the decisions in force it runs under.**
"Both" means Ubuntu 24.04 and Ubuntu 26.04 on a booted kernel (11.1,
point 4). The code's home is a pushed branch per group, never merged
(11.1, point 5). Seats are per group (11.2).

| Ref | Venue | Decisions in force it runs under |
|---|---|---|
| EX1 | Both; root on the venue for namespaces and the mount | C8 (the server serves alike); L2, L3, L4, L5, L7 points 1 and 2 (the mount of 11.1 point 3); ADR 0005 decision 7 |
| EX2 | Both; two test accounts and the daemon unit's sandbox settings | O24, O25, L7 point 2; no read of an environment or of memory (IC13.2); EX2b: ADR 0005 decision 7 |
| EX3 | Both; a systemd host with logind and the stock PAM session modules | ADR 0001; EX3a runs none of IronAFS's code; EX3b as EX7 |
| EX4 | Both; with sshd, a display manager, a container runtime, cron and at installed | as EX3 |
| EX5 | Both, each under its default confinement | Arm i: C8 (serves alike); L3, L4, L5 point 1 (`allow_other`), L7 points 1 and 2 (a privileged mount; no set-uid helper). Arm ii: no IronAFS code or mount; L5 and L7 are not engaged; ADR 0001 for the stock filesystem as a test tool. Arm iii: waits for an amendment of L7 point 2 or L5 point 1 (DF9) |
| EX6 | Both | C40 point 2 (the stub records, and treats nothing a process says as attested); O24 (the stub is unprivileged); EX6b as EX7 |
| EX7 | Both to report a clean run; one suffices to falsify | C8 (a recorder: no context selected); L1, L4, L5; O24 |
| EX8 | Both; a kernel with the peer reference for EX8b | C45 point 1; C8 does not apply (no binding, nothing minted); ADR 0005 row 13 as accepted; EX8b: decision 7 |
| EX9 | Both | EX9b: as EX7. EX9s on one binding per scope: C8 as it stands, L3, L4, L5. EX9s on a shared binding, and any served refusal on K2's shared binding: waits (DF7) |
| EX10 | Both. The result is per kernel (C15 point 5); other rows are D's | C8 (the harness, not the caller, selects the version); L4, L5, C15 |
| EX11 | Both | as EX3; EX11b as EX7 |
| EX12 | Both | O24; O36 point 3 (no PAM module is written); ADR 0005 decision 7. EX12c runs no IronAFS code in a login program |
| EX13 | One release on which the scheduler installs (OP-7) | O24; EX13b as EX7; EX13s as EX9s |
| EX14 | None: a pure model, run where the workspace builds | N4; C42 points 3, 4 and 7; C40 points 6 to 8 |

### 11.4 Each "result: C" row, per candidate (F24)

For each row of #275's findings map that gates C by a result, and each
candidate still open: the compliant experiment; the supersession an arm
waits for; and the observation that cannot be obtained today. K1-lb has
no arm in any row: the observation that cannot be obtained is OP-13's.
Every row a positive C depends on still needs its executed result.

| Row | K1 | K2 | K3 | Waits for a supersession | Cannot be obtained today |
|---|---|---|---|---|---|
| F1 | EX6, EX12, EX13b | EX6, EX12, EX13b | EX6, EX12, EX13b | EX13s and every served refusal on a shared binding: DF7 | The discriminators section 7.2 marks MISSING (OP-24); for K2, evidence on the shared binding that tells J and L from O |
| F3 | EX4, EX6 | EX4, EX6 | EX4, EX6 | — | — |
| F4 | EX3, EX4 | EX5, EX4 | EX3, EX4 | — | — |
| F5 | EX8a | EX8a | EX8a | — | A documented guarantee for 10.3's step 3 (OP-21), and step 2's in released documentation (OP-6); EX8b waits for DF8b. "Refused as unprovable" is a result of EX8a, not a failed run. The result on the real control endpoint is D's (DF2) |
| F6 | EX7 | EX7: the outstanding-request cases; and EX5 for entry | EX7 | EX5's arm iii, for K2-u's attribution: DF9 | A documented guarantee for 10.2's step 2, and a documented snapshot or validation for a several-value step (step 3), for K1 and K3 (OP-5, OP-26). For K2, what the kernel does with requests outstanding at teardown (OP-25) |
| F7 | EX11, per key | EX11 for the namespace and the connection | EX11, for the marker's key | — | For a cgroup path and a namespace's identity: whether reuse can occur (OP-8). For the audit session id: wrap and inheritance (NOT VERIFIED) |
| F10 | EX10, one mount | EX10, two mounts | EX10, one mount | — | In B: the revocation and purge cases, for lack of a notifier; they are D's |
| F11 | EX14 | EX14 | EX14 | — | The result on the real token store is D's (DF3) |
| F12 | EX9b; EX9s | EX9b; EX9s | EX9b; EX9s | EX9s for K1 and K3, and K2's served refusals on the shared binding: DF7 | The form with real identities is D's (DF4) |
| F19 | Section 11.2's reviews, for every result | The same | The same | — | — |

K4, K1-kr as a lookup and K1-gl are excluded by evidence (section 3) and
have no row.

## 12. The groups of experiments, and what D needs

### 12.1 One issue of stage B per group

Grouped by the inputs each arm actually consumes, so each issue has
exactly its blockers (F26). A specification supplier is told apart from
working code. The issues are filed after the owner accepts this plan
(#276, acceptance evidence 3), and only for experiments C requires. A
blocker written "to be filed" is not a link yet: section 13.7.

| Ref | Arms | Specification suppliers | Working code and venue it needs | Blocked by |
|---|---|---|---|---|
| BG1 | EX2a; EX3a; EX4a for every path but the scheduler; EX6a for R1, R2 by stand-in, R3, R5 and R6; EX11a; EX12's login arm; EX12c: host facts, with stock tools and a stub | none | A venue (11.1, point 4). No IronAFS crate | nothing |
| BG2 | EX1; EX5 arms i and ii; EX10: the test mount, serving every request alike | `docs/specs/fuse-codec.md` (#92, draft) | The test FUSE server: experiment code over `crates/ironafs-fuse`. A root-made mount for it (11.1, point 3). A stock FUSE filesystem for EX5's arm ii. A venue | The mount route: nothing if a stock command run by root serves; otherwise row 15's implementation (its issue: to be filed) |
| BG3 | For K1 and K3, every path and route but the scheduler: EX3b, EX4b, EX6b, EX7, EX9b, EX11b. Its first deliverable is the **recorder**: each open variant's establishment step on the shared test mount, at a pinned revision | as BG2; sections 6, 7 and 10 of this document | BG2's server; the recorder, using only what EX2a showed the daemon's account can read | BG2; BG1. The agreement arm also needs BG5 |
| BG4 | For K2, every path and route but the scheduler: EX4b, EX6b, EX7, EX9b, EX11b, and EX9s on per-scope bindings. Its first deliverable is K2's **recorder**: one server instance per connection, and whatever shared-binding evidence the candidate names, at a pinned revision | as BG2 | BG2's server; the distribution's namespace tools | BG2 (EX1's result on the header uid, and EX5's arm i). Not BG1's or BG3's K1 work. The agreement arm also needs BG5 |
| BG5 | EX8a: the control connection | #70 and #62 specify the real endpoint; this measurement does not need them | `ironafs-os` row 13 (present). A throwaway socket server. A venue | nothing |
| BG6 | Everything that needs a scheduler: EX13a; EX13b; EX13s for scoped jobs on K2's per-scope bindings; the scheduler's row of EX4a and EX4b; R4's row of EX6a and EX6b; EX12's job arm | the scheduler's own documentation (note §3.4) | An installed scheduler on a venue. BG2's server. For the access arms, a candidate's recorder at its pinned revision: BG3's for K1 and K3, BG4's for K2. EX13a and the other host-fact arms need neither | OP-7 (which scheduler, and a venue for it). For the access arms: BG2, and the recorder of BG3 or of BG4, as delivered; not those groups' own results, which contain no scheduler case |
| BG7 | EX14: the token-state model | ADR 0004 N4, C42, C40 points 6 to 8 | None beyond the model itself | nothing |
| BG8 | EX2b: a process reference opened by number | ADR 0005 | The new site, written after its amendment | Its own approvals (11.1 point 3: a new row and C5 point 5), accepted by the owner; their design issue does not exist (DF8a). Nothing of BG10's |
| BG9 | Served arms on a shared binding for K1 and K3: EX9s, EX13s | T-C8's ruling | BG3's recorder turned into a server that answers by scope | The superseding ADR for C8 point 1, accepted (DF7); BG3; for EX13s, BG6 |
| BG10 | EX8b: the peer process reference | ADR 0005 | The amended row 13, written after its amendment | Its own approval (an amendment of row 13), accepted by the owner; its design issue does not exist (DF8b). Nothing of BG8's |
| BG11 | Served decisions on K2's shared binding: the refusal of J and of L, and telling them from O and Oj, in EX9s and EX13s | T-C8's ruling; section 7.2 | BG4's recorder, with its shared-binding evidence, turned into a server | The superseding ADR for C8 point 1, accepted (DF7); BG4; for EX13s, BG6. Nothing of BG3's |
| BG12 | EX5's arm iii: IronAFS's test server mounted through the set-uid helper or without `allow_other` | ADR 0004 L5, L7 | BG2's server | The amendment of L7 point 2 or L5 point 1, accepted (DF9); BG2. Filed only if arm ii leaves K2-u open |

Each of BG8 and BG10 yields its result by itself; neither waits for the
other's approval.

Not in B, by IC16.3: the same cases on the built design (D); every
claimed row's booted venue and the C15 cases there (F25); starvation
(IC13.5), the scope bound (IC13.7, F23), the marker test (IC10.5, F17),
the policy cases (IC14.3, F15), audit (IC13.9), provenance (IC8.7) and
the uid-reuse case (IC5.10, F8).

### 12.2 Order

There is no cycle. BG1, BG2, BG5 and BG7 can start at handoff. BG3 and
BG4 follow BG2 (BG3 also BG1) and contain no scheduler case. BG6's
host-fact arms follow OP-7 alone; its access arms follow BG2 and the
recorder that BG3 or BG4 delivers. BG8, BG9, BG10, BG11 and BG12 each
wait for a decision that is not C's, and for nothing else's approval. A
K2-only decision needs BG1's host facts, BG2, BG4, BG5, BG6, BG7 and
BG11, and nothing of BG3 or BG9. A candidate excluded by an earlier
group's result has its later arms closed "not run", with that result as
the reason.

### 12.3 What D needs: shared prerequisites and per-row evidence (F18, F25)

A mode is enabled, or claimed, on a Linux row only when the shared
prerequisites and that row's own evidence have both passed (#275, stage
D; O46 point 3). One open D issue holds this gate.

**Shared prerequisites, once for all rows.** Each is named with its
supplier in section 6's supplier table: the Linux layer; the control
endpoint, with the IPC blockers that gate its paths closed; the token
path; the authenticated read path; the test cell (#47), extended so
that one local account can hold three principals of one cell (section
6, suppliers); the policy reader, validation, reload
and last-good record; the chosen route's hook, with its approvals
(IC10.3 for R2); and every supersession and amendment the positive C
named.

**The real-identity form of the two minima, and what it needs.** B's
served arms use three access patterns: the default context and two
scopes (EX9s), or the default and two jobs (EX13s). D repeats exactly
that through a cell, so it needs three principals for one local
account: the account's default identity and two more, each with a file
only it may read. L40 point 3 gives two local users with one principal
each, which is not enough; the fixture's extension is a supplier with
no issue (MISSING). Until it exists, D's real-identity runs cannot be
made. They are not reduced to two principals: with two, either the
default context or the second scope would have no independent result,
and teardown could not be told from fallback.

**Per-row evidence, on that row's booted kernel and architecture** (L37
point 1: Ubuntu 24.04 and 26.04, x86_64 and aarch64, on the hosted
runners' kernel flavour; a native kernel is a separate row until
tested): MIN1 and MIN2 through the test cell; section 7.3's
observation; IC3, IC4 and IC6's tests on the built design; the C15
point 5 gate with two scopes of one uid, with revocation and a failed
purge (IC8.3); IC5.2 and IC15.2's acts; IC10.6 and IC10.7's bound;
IC13.4's marker test; IC14.5 with the feature off; IC17's floor on each
unsupported path. A row whose evidence fails or is missing keeps the
mode withheld there.

## 13. The mapping from #275

Every clause of P1 to P14, every failure case, every parity rule and
every trace row of #275, as filed, maps to a criterion at least as
strong, or to a narrowing named in 13.5. "=" means the same strength.
"+" means stronger, with what was added. "N" means narrowed or weakened,
with its reason in 13.5, for the owner's acceptance. Clause labels (P3.b
and so on) are this document's, in the order of #275's text.

### 13.1 Properties

| #275 | Clause | Criterion | Strength |
|---|---|---|---|
| P1.a | No kernel code of IronAFS's own | IC1.1 | + the overview's wider "no kernel code"; a definition of kernel code |
| P1.b | No third-party driver | IC1.2 | + shipped-kernel defaults named as deployment conditions |
| P2.a | The identity of a request rests on what the operating system attests | IC2.1 | + a closed list of inputs |
| P2.b | What a process sets about itself is an assertion and never grants an identity | IC2.2 | + nor moves one: a before-and-after observation |
| P2.c | A preference stays within established authority, never changes the context key or a token's binding; else the Firm decisions are named and superseded | IC2.2, T-C40 | = |
| P2.d | Any other authority is named, shown as trustworthy as the operating system, admitted through the trace | IC2.3 | + who can make it state something false |
| P3.a | A request attested to a scope uses that scope's context | IC3.1 | = |
| P3.b | The default context only on positive establishment; failed lookup, stale membership, revoked binding never establish it; refused or fenced | IC3.2, IC3.3, RC1 to RC11 | + the refusal conditions closed in A, RC2 by four observable failures |
| P3.c | A request whose scope cannot be established is handled as C18 point 4 requires; never a token from an unattested context | IC3.3 | + refusal only (F28), with what a refusal looks like |
| P3.d | `TokenRequired` after authenticated intent; never anonymous | IC3.4, IC3.10 | + nothing is sent anonymously; the tokenless scope's intent (F11) |
| P3.e | A handle operation acts with the handle's authority; a passed handle carries exactly that grant | IC3.5, IC3.9 | + a lookup relative to a passed directory is not a handle operation |
| P3.f | A binding operation carries no caller and only releases or flushes | IC3.6 | = |
| P3.g | The spike asserts each result; a test tells an account-level fallback from a scope | IC3.8, EX9 | N1 |
| P4.a | No confusion by pid reuse, exits, threads, pid namespaces or a request with no caller | IC4.1, IC3.7 | + deadlines; the control path (IC4.4) |
| P4.b | Anything read after arrival is argued; B or D tests it with a planted wrong attribution | IC4.2, IC4.3, section 10, EX7 | + the authorising event fixed on one observation; a clean run never closes it alone |
| P5.a | Which processes are in a scope is defined | IC5.1 | + threads and pid namespaces |
| P5.b | How one enters, and with whose authority | IC5.2 | = |
| P5.c | What crossing an identity boundary does | IC5.3 | + no parity waiver across uids |
| P5.d | What ends a scope and what survives | IC5.4, IC3.5 | + four lifetimes kept apart; no handle outlives its scope |
| P5.e | Unauthorised entry fails | IC5.2, IC15.2 | N6 for acts outside the daemon's reach |
| P5.f | Leaving never gives the default context unless allowed and justified | IC5.5 | = |
| P5.g | Work started through the account's service managers has a disposition, both directions | IC5.6 | = |
| P5.h | A configured login or job never falls back to the default context | IC5.7, section 7 | + the observable M1 to M6, per route |
| P5.i | Starting a process and using the default context are separate permissions | IC5.8 | = |
| P6.a | Token commands and aliases act on the caller's attested context | IC6.1, IC4.4 | + the scope at `connect` |
| P6.b | Another scope only by defined delegation; a named scope never overrides | IC6.2, IC6.6, RC10 | + a held connection has no exception of its own; each command's effect per sender |
| P6.c | C43 holds in full | IC6.3 | + before the first read |
| P6.d | Token commands work by cell name without reading `/afs` | IC6.4 | = |
| P6.e | What `tokens` and status show across scopes is defined | IC6.5 | + bounded by O16 point 1 |
| P7.a | Removing a live token is distinct from the durable reacquisition state | IC7.1 | = |
| P7.b | The rule is kept with its effect on scopes stated, or changed through the trace | IC7.1, IC7.2, IC7.3 | + the effect is stated here |
| P7.c | No credential persists beyond O22 point 6 | IC7.4 | = |
| P8.a | Nothing of one scope reaches another, apart from O16's view and handle delegation | IC8.1, IC8.7 | N7 |
| P8.b | What the separation protects against is stated; hostile same-account isolation only where measured | IC8.2 | + stated only with O23 superseded for ADV-C, and further for ADV-H |
| P8.c | A cross-scope leak fails acceptance in every supported case | IC8.1, IC15.2, IC15.4 | + a path where a leak cannot be excluded is unreachable or the mode withheld |
| P9.a | IronAFS's own Rust code through documented interfaces; no shell in the trust path | IC9.1 | = |
| P9.b | Where the operating system acts, the daemon verifies from attestation | IC9.2 | = |
| P9.c | No long-lived root process unless O24 is superseded | IC9.3 | = |
| P9.d | Code loaded into another privileged process is named, with its boundary | IC9.4 | + its exported interface and crate |
| P10.a | Eligible routes use documented interfaces of the tier-1 rows | IC10.1 | = |
| P10.b | The per-route questions | IC10.2, section 5 | + for every route before a choice |
| P10.c | The research claim on a Rust PAM module, to settle in evidence 1 | IC10.3 | N2 |
| P10.d | Its approvals, and the change to O36 point 3 | IC10.3 | + a new binding crate, not an `ironafs-os` row |
| P10.e | Less code in privileged login processes is preferred unless another measurably gives more | IC10.4 | = |
| P10.f | Login with IronAFS absent, slow or crashing | IC10.6 | + the bound fixed before B; the outcome per site policy, refusal included as P5 allows; the control field stated |
| P10.g | Job start under the same conditions; cleanup | IC10.7 | + the same bound |
| P11.a | Which credentials, how obtained and renewed, apart from the mapping | IC11.1, IC11.3 | + F22 |
| P11.b | No secret on disk | IC11.2 | = |
| P12.a | Each path has a disposition and, where the mechanism depends on it, a measured result | IC12.1, IC12.2 | + the floor for unsupported paths (IC17.1) |
| P13.a | What each compromise exposes; no wider exposure without saying | IC13.1 | + a capability counts as exposure |
| P13.b | Reads no more than needed; never environment or memory; sandbox in force | IC13.2 | = |
| P13.c | Privileged work per login or job stated | IC13.3 | = |
| P13.d | New processes in O25's scope keep O25 | IC13.4 | = |
| P13.e | No starvation between scopes, two of one account included | IC13.5 | = |
| P13.f | After a restart no scope is rebuilt from a user's claim | IC13.6 | + nor is a former member given the default context |
| P13.g | A stated bound per account and per host; fails closed | IC13.7 | + F23; never the default context instead |
| P13.h | The per-component inventory | IC13.8, section 5 | = |
| P13.i | Its reviews: A's security review, C, and D or B for runtime claims | IC13.8 | = |
| P14.a | Enabled by administrator policy per host; a user cannot | IC14.1 | = |
| P14.b | Managed policy or also local configuration: stated | IC14.2 | + how a per-host policy relates to per-entry-point enabling |
| P14.c | "Unmanaged" is not "disabled"; the state after each; tests follow | IC14.3 | + the case table (F15) |
| P14.d | One mechanism, and how it is delivered | IC14.4 | + the definition, across both paths (F21) |
| P14.e | Off: nothing active, reachable or privileged; the default exactly as without the feature | IC14.5 | = |
| P14.f | On: the default mode differs in two stated ways only | IC14.6 | + both lists closed in A |
| P14.g | Absent or inert, stated | IC14.5 | = |
| P14.h | Enabling never weakens the default mode | IC14.7 | = |
| P14.i | Outcomes of enabling, withdrawal, a failed transition, a source that disappears | IC14.8 | = |
| P14.j | O19 point 5 Firm as to meaning; the unreadable and last-good rules Working | IC14.8, T-O19, T-O19w | = |
| P14.k | After withdrawal the authority stops being usable | IC14.9 | + control operations too |
| P14.l | The documentation states cost and protection | IC14.10 | + the costs named; omission fails |
| P14.m | Evidence 1 records how sites would want to deploy it | Note §5; IC14.2 | N8 |

### 13.2 Failure cases

| #275 | Failure case | Here | Strength |
|---|---|---|---|
| FC1 | A request served with another scope's token or state, including a forced pid-reuse race | FO1; IC3.1, IC4.1, IC8.1 | = |
| FC2 | Unauthorised entry, forged membership, bypassed attribution or revocation; (creating a scope by the authorised path, and giving one up, are not failures) | FO2; IC5.2, IC15.1, IC15.2 | N6 |
| FC3 | Kernel code, or a Firm decision changed without a superseding ADR | FO3; IC1.1; section 4 | + T-C8's strict reading, for experiments too |
| FC4 | Anonymous after authenticated intent; a handle that gains or keeps authority | FO4, FO5; IC3.4, IC3.5, IC3.9 | = |
| FC5 | `unlog` crossing scopes or missing its own; a restart that merges or revives | FO6, FO7; IC6.1, IC6.6, IC7.3 | = |
| FC6 | A login blocked beyond the bound, or a scope half made | FO8; IC10.6, IC10.7 | + jobs; FO9 names the default-context fallback apart |
| FC7 | A claim of PAG-equivalent isolation beyond what is measured | FO10; IC19.1, IC8.2 | + operational claims need D's evidence for the row |
| FC8 | Anything active while off; a user enabling it; authority usable after withdrawal; a changed default mode | FO11; IC14.1, IC14.5, IC14.7, IC14.9 | = |

### 13.3 Parity rules

| #275, "PAG parity" | Here | Strength |
|---|---|---|
| The design lists what PAGs give and marks each item, with its reason | PR1; PI1 to PI18 | + the status "open"; PR10 |
| The reference is the public user documentation, as evidence 1 records it | PR2 | + the note's label and scope kept per item |
| When an item may be knowingly missing | PR3 | = |
| Every security property still holds for every supported case | PR4 | = |
| An item of unknown feasibility is open; the decision says whether it blocks | PR5 | = |
| It weighs where IronAFS could do better | PR6 | + cache privacy only after IC8.3 |
| Compatibility is part of parity | PR7; PI16 | = |
| `pagsh` is named only as a user-facing command | PR8 | = |
| Offering it changes O36 by amendment and keeps P14 | PR9 | = |
| Owner decisions of 2026-11-29 | PX4, PX5 | = |
| macOS, rxgk credentials and write-path cases out of scope | PX1 to PX3 | = |

### 13.4 Trace rows

For each row: where the rule is traced, the criterion whose falsifying
observation tests the behaviour it preserves, and the stage that owes
that test. A decision's name is not proof; the test is.

| #275's trace section | Traced in | Preserved behaviour tested by | Stage | Strength |
|---|---|---|---|---|
| A table per candidate, one row per Firm decision touched: the rule, how it is kept with its evidence, or the superseding ADR | Section 4.1 | the rows below | — | = (evidence is owed, not shown: A proves no runtime claim) |
| C2 | T-C2 | IC2.1 (the list of inputs and who decides) | C | = |
| C8 | T-C8, T-C8.3 | IC2.4 (the minting path, both bindings); IC3.7 (uid 0 and zero ids) | C; B, D | + the ruling |
| C13 | T-C13 | IC3.5, IC3.9 | D; B | + the relative lookup |
| C15 | T-C15 | IC8.3 (bytes returned, fault result, request seen) | B; D per row | = |
| C16 | T-C16 | IC4.3 case (c); IC14.9 | B; D | = |
| C18 | T-C18 | IC3.3, IC8.1, IC13.6 | B; D | = |
| C40 | T-C40 | IC2.1, IC2.2, IC4.4, IC6.7 | B; C; D | = |
| C42 points 4 and 7 | T-C42 | IC7.1, IC7.2, IC5.4 | B (model); D | = |
| C43 | T-C43 | IC6.3 (first read, failed check, same connection) | D | = |
| C45 | T-C45 | IC6.2, IC6.6; IC9.2 for bindings | B; C; D | = |
| L1 | T-L1 | IC2.1; IC4.1 (the deadline) | C; B | = |
| L3 | T-L3 | IC9.5 (flags supplied by IronAFS's step and in force; attributes presented; the set-uid test) | B; D | + the supersession K2-u may need |
| L4 | T-L4 | IC8.3 | B; D | = |
| L9 | T-L9 | IC3.6, IC3.7, IC3.9 | B; D | = |
| N4 | T-N4 | IC3.4, IC7.3 (results and outbound identity) | B (model); D | = |
| O9 | T-O9 | IC13.9 (the events exist, and name the scope's principal and the acting local user) | D | = |
| O16 | T-O16 | IC6.5; IC8.1 exception 3 for records | D | = |
| O19, Firm points 1, 3, 5, 6, 7 | T-O19 | IC14.1, IC14.3, IC14.8 | D | = |
| O22 | T-O22 | point 1: IC5.3, IC8.1; point 3: IC3.3; point 5: IC3.4 (nothing sent anonymously) and IC8.7 (nothing weaker returned on an authenticated path); point 6: IC7.4; point 7: IC13.10 | B; D | = |
| O23 | T-O23 | IC8.2 (no statement of whom the feature protects against beyond O23's rows as they stand); IC15.3 | C | **Changed, not kept:** a positive C carries the superseding ADR for O23 that #276 requires for ADV-C. This row is not "=" |
| O24 | T-O24 | IC9.3, IC13.3; EX2 for what the daemon can read unprivileged | B; C | = |
| O25 | T-O25 | IC13.4, IC10.5 (the marker test) | D | = |
| O46 | T-O46 | IC8.1, IC5.9, IC5.10, IC15.4 | B; D | = |
| ADR 0005's Firm points | T-0005 | IC9.4, IC10.3; section 11.1 point 3 for experiments | B; C | = |
| Working rows C4, C5, C27 where changed | T-C4, T-C5, T-C27 | IC9.4; IC13.5 | C; D | = |
| Working decisions relied on, marked Working (C14); an amendment only where changed (C41) | Section 4.2 | T-C14: IC3.5, IC5.4 (handles end with their scope). T-C41: IC5.4, IC5.10. T-C17: IC8.6 (a failed purge across all bindings of the node; an unrelated node stays usable). T-L7: IC8.6, and EX5's arms for L7 point 2. The rest as 4.2's last column | C; D | + C7, C17, C42 (Working points), L5, L7, O17, O19 (Working points), O26, O36, O37, O48, O50, L37 |
| A property checked through the table; a Firm decision holds until superseded | Section 4, opening | — | — | = |

### 13.5 Changes named for the owner's acceptance

Nothing is removed. Eight things are narrowed. Each keeps its property;
what moves is the stage or the reach of the proof. The owner's
acceptance of a narrowing does not replace the refutation seat where
13.7 requires one.

| Ref | What | Change | Reason | What restores full strength |
|---|---|---|---|---|
| N1 | P3.g, "the spike asserts each result" | B asserts IC3.1 to IC3.3, IC3.7 and IC3.9's fresh open on a test mount, as attributed contexts and, in the served arm, as allowed and denied results with stand-in identities; IC3.4 by a model. IC3.5 (enumeration through a passed directory included), IC3.6 and IC3.10 are asserted in D (DF5) | The token path and the Linux layer do not exist (MISSING) | D's cases on the built design. Or: the owner has B wait for those suppliers |
| N2 | P10.c, the Rust PAM module claim | Not settled by the note (NOT VERIFIED). Carried as IC10.3, and R2 is planned as needing `unsafe` and a new binding crate | Nothing gathered confirms or refutes it | A primary source on the PAM module interface (DF6) |
| N3 | F12, MIN1 and MIN2 in B | The identities are stand-ins: fixed allowed and denied patterns, no cell | As N1 | D, through the test cell (DF4) |
| N4 | F5's experiment | The planted cases run on a throwaway socket server; the real control endpoint is D's | The endpoint is specified (#70) and not built | D, once the endpoint exists (DF2) |
| N5 | F11's experiment | A model in B; the token store in D | As N1 | D (DF3) |
| N6 | P5.e and FC2, for acts that never reach IronAFS | Held in full for every request the daemon serves, whoever caused it (IC15.2). No claim against what one uid does to its own processes outside the daemon's reach (IC15.3) | O23 lists no such adversary, and what PAGs withstand there is NOT VERIFIED (note §1.1) | A superseding ADR for O23 with measured evidence (OP-15) |
| N7 | P8.a's two exceptions | A third is named: state the ADR keys by durable owner (the intent marker, the reacquisition state, journal and recovery records) is shared by scopes of the same durable owner | C18 point 9, C40 point 7, C42 point 7, N4 point 3 and O16 point 5 are Firm and say so; P14 itself expects "the state the design deliberately shares across an owner's contexts" | A superseding ADR that keys that state by scope; this plan proposes none |
| N8 | P14.m, "evidence 1 records how sites would want to deploy it" | The note records how sites switch such features on today, and leaves open how a per-host policy and per-entry-point enabling would relate | The pages read neither require nor exclude any arrangement (note §5) | Evidence of what sites want: site input, if the owner seeks it (DF10). The design's own statement under IC14.2 is a proposed model and does not supply that evidence |

Also for acceptance, because they bind C more tightly than #275's text:
the wider P1 (OP-3); refusal as the only result in IC3.3; O16's bound on
IC6.5; PR10 and IC19.1; T-C8's strict reading, applied to experiments
(OP-1); IC6.6's rule that a held control connection has no exception;
and IC15.4's rule that a path where a leak cannot be excluded is made
unreachable or the mode is withheld.

Ordered, not narrowed: a served arm on a shared binding waits for a
decision that is not C's (DF7); so does an IronAFS mount made another
way than L5 and L7 say (DF9).

Changed, and for acceptance: every positive C now carries a superseding
ADR for O23 as well as for C8 point 1 (section 2; T-O23; OP-22).

### 13.6 The findings map, F1 to F31

Four dispositions. **Closed in A:** the criterion or rule is complete
here, and what remains is for a later stage to meet it. **A's part
done:** what #275 owes in A is here; the evidence is owed by the stage
#275 itself names, with no move. **Open in A:** #275 owes something in A
that this document cannot complete; 13.7 says what would close it, and
until then it blocks A's acceptance. **Moved:** evidence goes to a later
stage than #275 gave it; 13.7 holds the deferral. No row is refuted.

| Id | Disposition | Where | What closes it, and where |
|---|---|---|---|
| F1 | A's part done; result owed by B | IC5.7, IC3.2, IC10.6, IC14.6; section 7 | EX6, EX12 and EX13 find a discriminator with M1 to M6 per route, or do not; J and O are classified as 7.2 fixes. D runs 7.3 on each row |
| F2 | Closed (by #275's split) | 11.1, point 2 | No experiment depends on the review it informs: the plan is reviewed in A, before B |
| F3 | A's part done; result owed by B | IC3.2, IC3.3; RC1 to RC11, closed in A | EX4 and EX6 show an ordinary process is establishable on every supported path |
| F4 | A's part done; result owed by B | IC5.5, IC5.6 | EX3b and EX4b: an access after each act, against a disposition fixed before the run |
| F5 | **Open in A** | IC4.4, IC6.6 and its table, RC10; section 10.3 | The argument lacks documented support at steps 2, 3 and 4 (DF1). EX8a is a falsification attempt and cannot supply it; "refused as unprovable" is its predicted result. The real endpoint is D's (DF2) |
| F6 | **Open in A** | IC4.3 (the event is fixed, on one observation); sections 10.2, 10.4 | The argument lacks documented support at 10.2's step 2 for K1 and K3, at step 3 for any several-value step, and at K2's step 2 (DF1). EX7 is a falsification attempt |
| F7 | **Open in A**, per key | IC5.9; section 10.5 | Complete for a logind session id within a boot; no argument for a cgroup path, a namespace's identity, an audit session id or a label (DF1). EX11 attempts the reuse. A residual needs O46 superseded |
| F8 | A's part done; C, then D | IC5.10, IC5.4 | C shows scopes add nothing to the existing residual. D: O48 point 4's uid-reuse case with scopes |
| F9 | Closed in A | Section 2; the adversary column of section 6, and the residual line under each group (IC16, IC18 and IC19 are rules about evidence and claims, with no adversary and no residual) | Accepted with this document. A positive C supersedes O23 for ADV-C (OP-22) |
| F10 | A's part done; B, then C, then D | IC8.3, IC8.4; T-C15, T-L4, T-L5 | EX10: the cross-scope page case. C carries the chosen design's rows. D: revocation, failed purge and the gate per row (F25) |
| F11 | Moved (N5) | IC3.4, IC7.3; T-N4 | EX14, a model, in B. C states the intent rule through T-N4. D on the token store (DF3) |
| F12 | Moved (N3); and its served arm waits for K1 and K3 | IC3.8; MIN1 | EX9b and EX9s with the planted controls. D through the test cell (DF4). DF7 for the wait |
| F13 | A's part done; C | IC2.4; T-C8 and its ruling | C's trace of both bindings, and the superseding ADR. Supplier of the contract change: MISSING (DF7) |
| F14 | Closed in A | IC2.2 | C meets it; EX3 and EX8 test it |
| F15 | A's part done; C, then D | IC14.3 and its table | C fills the cells marked C. D tests each case; suppliers: the four policy parts |
| F16 | Closed in A | 11.1, point 3 | Per arm: the approvals that apply, and which are MISSING |
| F17 | A's part done; C, then D | IC10.5; section 5 | C: per route, or the route is withheld. D: the marker test |
| F18 | A's part done; each consuming stage | Section 6's supplier table; 12.1; 12.3 | B consumes none of #62, #70, #95 or the policy parts. D consumes all, each named with its issue or MISSING, the IPC blockers by path |
| F19 | Closed in A | Section 11.2; IC16.2 | Each B issue names its seats; C checks the reviews closed |
| F20 | Closed in A | Sections 9.4 and 9.5 | C meets it on the no-go or the undecided route |
| F21 | Closed in A | IC14.4 | C meets it; EX9's agreement arm tests it |
| F22 | A's part done; C | IC11.3 | C's design text |
| F23 | A's part done; D | IC13.7 | The bound's test on the built design |
| F24 | Closed in A, subject to OP-1 | 11.1, point 2; 11.4; T-C8's ruling | Observation arms comply; served arms on a shared binding wait (DF7); an IronAFS mount that departs from L5 or L7 waits (DF9); gated arms are named (DF8a, DF8b). The strict reading of C8 point 1 is settled by A's own review seats and acceptance, with no later owner-only alternative |
| F25 | A's part done; D | IC16.3; 12.3 | The C15 cases on each claimed row's booted kernel |
| F26 | Closed (by #275's split) | Section 12.1 | Each group has only its own blockers; research and the no-go route need no positive-path supplier |
| F27 | Closed (in #275's "Today") | — | Nothing owed here |
| F28 | Closed in A | IC3: two ordered steps, one row per request | Accepted with this document |
| F29 | Closed in A | 11.1, points 4 to 6; 11.2 | Accepted with this document |
| F30 | Closed in A | IC17.1 | C meets it; D tests it |
| F31 | Closed in A | IC15 | Fixed before any experiment. A claim beyond IC15.3 needs O23 superseded |

Counts: 14 closed in A (F2, F9, F14, F16, F19, F20, F21, F24, F26, F27,
F28, F29, F30, F31); 12 with A's part done and evidence owed where #275
places it (F1, F3, F4, F8, F10, F13, F15, F17, F18, F22, F23, F25); 3
open in A (F5, F6, F7); 2 moved (F11, F12); 0 refuted.

### 13.7 What still blocks A, and the deferrals

#275 lets a confirmed finding move downstream only with a refutation
seat's agreement (`docs/workflow.md` §2 and §3 step 7) and under §3 step
3's deferral rule: a named issue, the decision needed, the evidence that
settles it, and a blocker link on its first consumer. Two different
obligations follow, and they fall due at different times.

- **Due in A, before A is accepted.** (1) The reading OP-1 settles.
  (2) For every row below marked "seat": the refutation seat's recorded
  agreement. (3) For every row below: its own issue, filed and named
  here in place of "not filed". That issue is the deferral's home, or
  the design issue of a decision that is not C's; it can be filed now,
  because it does not depend on any B issue existing. (4) DF1's
  arguments, completed, or DF1's ruling recorded.
- **Due when the consumer is filed, after A is accepted.** The blocker
  link from each row's issue to its first consumer. B's issues are
  filed only after the owner accepts this plan (12.1), so those links
  cannot exist earlier; each B or D issue is filed with its links to
  the rows below, and is not started while a linked row is open.

None of the "due in A" items is met. No issue below exists, no seat has
ruled, and OP-1 is not settled. **A cannot be accepted until they are.**
This document states the gate; it does not claim it is passed, and its
author cannot file an issue or obtain a ruling.

| Ref | What | Decision or evidence needed | What settles it | Its own issue | First consumer (linked when filed) | Refutation seat |
|---|---|---|---|---|---|---|
| DF1 | F5, F6, F7: arguments owed in A that lack a documented guarantee: 10.2 step 2; 10.2 step 3 for a several-value step; 10.2 K2 step 2; 10.3 steps 2 to 4; 10.5's open keys | Either the guarantees, or a ruling that A may close with these rows open and C judged on them | A further gathering into the research note for OP-5, OP-6, OP-8, OP-21, OP-25 and OP-26, each read at a primary source; a guarantee found closes its step. If none is found, the row stays open and is, for the candidates it touches, an observation that cannot be obtained (9.5) | not filed | BG3 and BG4 (EX7), BG5 (EX8a), BG1 (EX11a); C | seat, if A is to close with any of these open |
| DF2 | F5 on the real control endpoint (N4) | — | The cells of IC6.6's table and EX8's planted cases, on the endpoint's implementation | not filed (the control endpoint's implementation) | D's control-path issue | Not a move: #275's own owner column says "then the control endpoint's implementation" |
| DF3 | F11 on the token store (N5) | Whether a model is the experiment #275 asks of B | EX14 in B; the same cases on the token store | not filed (the token store) | D's token issue | seat |
| DF4 | F12, MIN1, MIN2 with real identities (N3) | Whether stand-in identities are enough for C | EX9s and EX13s in B; the same three-pattern runs through the test cell, which needs three principals for one account (12.3) | not filed: D's acceptance issue for the minima, and the fixture's extension; #47 is the fixture as it stands | D's acceptance issue for MIN1 and MIN2 | seat |
| DF5 | P3.g's results that B does not assert (N1): handle operations and their revocation at scope end (IC3.5), enumeration through a passed directory (IC3.5; EX5 cannot measure it), binding operations (IC3.6), and a tokenless context with no authenticated intent (IC3.10) | — | C13's tests with two scopes; a directory listing through a passed handle; the cell's `anonymous` policy for a tokenless scope, on the built design | not filed (the Linux layer; the token path) | D's Linux-layer and token issues | seat |
| DF6 | The Rust PAM module claim (N2), an evidence-1 question | Whether to gather it or drop R2 (OP-20) | The PAM module interface read at a primary source | not filed | C, if R2 is still a candidate; any R2 code | seat, since it leaves evidence 1 |
| DF7 | A superseding ADR for C8 point 1, with the VFS contract's 5.3 point 1 changed, earlier than C | OP-1 settled in A; then the supersession's own design, review and acceptance | Its own evidence: the observation arms' results, which show whether any candidate is worth a served arm | not filed (its design issue) | BG9, BG11; every positive C | Not a deferral of a finding: a decision of its own (F24) |
| DF8a | The ADR 0005 and C5 point 5 changes for EX2b | OP-11; then the amendment | As ADR 0005 decision 7 | not filed (its design issue) | BG8 | As DF7 |
| DF8b | The amendment of ADR 0005 row 13 for EX8b | OP-11; then the amendment | As ADR 0005 decision 7 | not filed (its design issue) | BG10 | As DF7 |
| DF9 | An amendment of L7 point 2 or L5 point 1, for an IronAFS test mount made through the set-uid helper or without `allow_other` | Whether EX5's arm ii leaves K2-u open; then the amendment | As `docs/adr/README.md`, "Amending a working decision" | not filed (its design issue) | BG12 | As DF7 |
| DF10 | How sites would want to deploy the feature (N8), an evidence-1 question | Whether to seek it | Site input the owner gathers, or its absence recorded. The design's statement under IC14.2 is a proposal and settles nothing about what sites want; the comparison says so | not filed | C (IC14.2); the comparison | seat, since it leaves evidence 1 |

## 14. Points left open for the owner

Each is needed before the stage named. None is decided here.

| Ref | Point | Needed before |
|---|---|---|
| OP-1 | **C8 point 1's reading, settled in A.** This plan takes the strict one: selecting a context, or refusing one, on a shared binding from more than the header uid needs a superseding ADR for C8 point 1, in experiment code as in the design (section 4.1). #275's F24 gives A this question, so it is settled by A's design review and security review of this text and the owner's acceptance, not later and not by the owner alone. If the seats reject the strict reading, the ruling and everything that follows from it (11.1 point 2, BG9, BG11, DF7) is rewritten in A and re-reviewed | A's acceptance |
| OP-2 | **C41: amendment or superseding ADR.** C41 is Working, and its "Revisit if" does not fire; an amendment would rest on "new evidence contradicts it". C18 points 2, 5 and 7 (Firm) take their reach from C41. Does widening that reach count as changing a Firm decision "through a decision a firm one depends on" (`docs/adr/README.md`)? | C |
| OP-3 | **P1's reach.** IC1.1 adopts the overview's "No kernel code and no third-party driver", wider than P1's wording, and counts a program loaded into the kernel at run time as kernel code. Accept or narrow | A's acceptance |
| OP-4 | **The narrowings N1 to N8** of section 13.5, above all stand-in identities in B with real identities in D. The alternative is that B waits for the token path and the Linux layer | A's acceptance |
| OP-5 | **A missing guarantee.** Whether any primary source documents that a pid stays allocated while a request its process issued is outstanding, or what a requester's exit does to the request; and how to force pid reuse deterministically. The note has neither | A (DF1); EX7, EX11 |
| OP-6 | **The peer process reference.** Its behaviour in released documentation, and the kernel and systemd versions of the tier-1 rows (note open points 12 and 16) | A (DF1); EX8b |
| OP-7 | **Which batch scheduler** counts as "supported" for MIN2 and EX13, whether it can be installed on a disposable venue, and whether the site model is that every job is scoped or only some (section 7.2, R4). The note records hooks for five schedulers and no installation or licence facts | BG6 |
| OP-8 | **Missing reuse facts:** whether a cgroup path, and a namespace's identity, can be reused while something still refers to the old one | A (DF1); EX11 |
| OP-9 | **Audit.** Whether audit events need to name the scope. O9 point 3's field list is Firm; adding to it would need a superseding ADR | C |
| OP-10 | **Privileged work per login or job** (K2-p, R1, R2). Whether it fits O24's "minimal mount step" exception or needs O24 superseded | C |
| OP-11 | **Experiment tooling.** The plan allows safe Rust, existing `ironafs-os` sites and the distribution's command-line tools. May an experiment also use an interpreter's system-call wrappers, or does each such call wait for an ADR 0005 amendment (DF8a, DF8b)? Which stock command, run by root, makes the test mount while row 15 is unimplemented; and which stock tool requests a process's memory image for EX12c | BG1, BG2, BG8, BG10 |
| OP-12 | **The set-uid mount helper.** What mount flags it enforces for a user's mount is not in the note; T-L3 for K2-u, and a possible superseding ADR for L3, depend on it | C, for K2-u |
| OP-13 | **Security-module labels (K1-lb).** Tier-1 defaults were not gathered. Gather them, or drop the variant. Until then it has no experiment arm | Before any K1-lb arm |
| OP-14 | **O48 point 4's meaning on Linux** (note §7; IC8.5). The ADR process's to state | C |
| OP-15 | **ADV-H.** This plan seeks no claim of defence against a hostile process of the same account. It does hold that a request the daemon serves under a scope to a process that did not enter it fails O46 point 1 whoever caused it, so a candidate on which such an act works is excluded or withheld there (IC15.2, IC15.4). The owner may find that too strict; O46 is Firm, so relaxing it needs a superseding ADR | A's acceptance |
| OP-16 | **The minimum positive behaviour.** Section 9.1 keeps the default: both MIN1 and MIN2. A lesser minimum needs evidence and acceptance before B starts | A's acceptance |
| OP-17 | **The note's verification.** The exclusions of section 3 and the facts of section 10 rest on a note whose controller check is pending and whose text is still being corrected. A changed fact changes this document | A's review |
| OP-18 | **The gate of 13.7.** Before A is accepted: OP-1 settled; each of DF1 to DF10 with its own issue filed and named; the refutation seat's agreement recorded for DF1, DF3, DF4, DF5, DF6 and DF10. After acceptance: each consumer filed with its blocker links. None of this is done | A's acceptance |
| OP-19 | **The venue.** Whether the hosted runner images allow what BG1 and BG2 need is unknown until each group's first step. The fallback is a disposable VM on the maintainer's test host | BG1, BG2 |
| OP-20 | **The Rust PAM module claim** (N2, DF6). Whether to gather it before C, or drop R2 | C |
| OP-21 | **Membership at `connect`.** No fact in the note binds a membership read to the time a control connection was opened (10.3, step 3). Is there a documented way to know a process's grouping as of its `connect`? If not, IC4.4's refusal rule is all a design has | A (DF1); C |
| OP-22 | **O23 is superseded by every positive C** (section 2; T-O23). #276 requires it for a defence against an adversary O23 does not list, and the criteria marked ADV-C address one. The earlier draft of this plan made that conditional on the owner's reading; it is no longer conditional. The owner should know that a positive C therefore changes two Firm decisions at least: C8 point 1 and O23. Until then the comparison may state only the invariant (IC8.2), and the held draft of the comparison must be checked against that | A's acceptance |
| OP-23 | **The time bound** of 11.1 point 9: 5 seconds added to a login or job start. It is a proposal with no measurement behind it. Accept or replace it before B; it is not changed after a run | BG1, BG6 |
| OP-24 | **Evidence of intent after the fact** (section 7.2). Whether the daemon can read, for a running session or job, which service's configuration started it or whether site policy scopes it; and, for a channel candidate, evidence on the shared binding that a caller is a member of a live scope. Not in the note | BG1 (EX6a); BG6 |
| OP-26 | **One read, or a snapshot.** Whether a single read of a caller's `/proc` file returns one indivisible value, and whether any documented way exists to read several facts about a process as of one instant or to detect that one changed between reads. Not in the note. Without it a several-value establishment step has no support (10.2, step 3) | A (DF1); EX7 |
| OP-25 | **Requests outstanding at teardown.** What the kernel does with requests outstanding on a FUSE connection when its filesystem is unmounted, lazily unmounted or aborted, and how a daemon learns that a connection it holds is dead. Not in the note | A (DF1); EX7 for K2 |

## Review

One round has run on this document, at the class S design-review seat,
by two families, and a fix round followed. Its findings and their
dispositions belong in this issue's review record in `docs/reviews/`.
A second fix round followed a second read by the same seats.
#276's acceptance evidence 2 also requires the security review on the
strongest row, by a family whose text remains in none of A's three
documents, and then the owner's acceptance (evidence 3).
