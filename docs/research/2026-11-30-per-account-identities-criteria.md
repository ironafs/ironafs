<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Separate AFS identities within one local account on Linux: decision criteria (2026-11-30)

**What this document is.**

- It is the criteria part of the second deliverable of issue #276
  (tracked by #275): a class S design document. It turns #275's draft
  properties into criteria, each with an observation that would prove it
  false and the stage that owes its proof.
- It holds: the terms, the adversaries, the candidates and routes, the
  Firm-decision trace and the component inventory, the criteria IC1 to
  IC19 with the refusal conditions, the observable for "meant for a
  scope", parity, what counts as success, a no-go and an undecided
  question, the argument from documented guarantees for the race and
  reuse properties, what D needs, the mapping from #275, the findings
  F1 to F31, and the points left open.
- It does not hold the experiments. The experiment plan is a separate
  document of #276, written against these criteria once they are
  accepted (section 11). The rules that plan must keep are here (IC16).
- It chooses no candidate. It says what each candidate must show, and
  what observation would show that it does not.
- It decides nothing in an ADR, a specification or code. Those belong to
  C, to D, and to any earlier supersession an experiment would need
  (#275, "Stages"; F24).
- Status: a draft for review. It governs once A closes, as #275 says:
  with this document reviewed (#276, acceptance evidence 2) and the
  owner's acceptance of the criteria, the minimum positive behaviour
  and the experiment plan recorded (evidence 3). The owner's acceptance
  of these criteria alone is the basis on which the experiment plan is
  drafted (section 11); it does not make them govern. Until A closes,
  #275's own sections govern.

**Where its facts come from.**

- Facts about Linux, PAGs, login paths and other filesystems come only
  from the research note,
  [per-account identities](2026-11-30-per-account-identities.md), cited as
  "note §n" with the note's own label (INSPECTED, RELAYED, INFERRED, NOT
  VERIFIED). The note's "Checked" section records two rounds that have
  ended: the controller's check of 25 deciding facts of its first draft,
  and refute-first reads to a pass. It also records the controller's
  later checks of 2026-11-30, and the note's §2.12 records the DF1
  gathering. None of these covers every fact used here. Section 10's
  opening gives the coverage proposition by proposition, and the checks
  still due;
  OP-17 gives the record. A fact that changes there changes here.
- Nothing here is MEASURED or EXECUTED. Nothing was mounted or run.
- Facts about this repository carry the labels of `docs/workflow.md` §3c.
  Unless a line says otherwise they are INSPECTED at commit 4ef3bee of
  this branch: ADR 0004 (overview and parts 1 to 4), ADR 0005, the ADR
  README, `docs/workflow.md`, and the specifications named beside each
  claim. The note is cited as at 5e5b0a5 with the changes of fix
  round 1 on the DF1 record and of the minors fix on b6a0989: the
  commit that records the minors fix holds that text.
  GPT's refute-first read passed it at a6a0afa, and GLM's at 2ca2633.
  25a77cb fixed the three minors of GPT's pass and was not read again.
  Since 25a77cb the note's "Checked" section has changed; fix round 1 on
  OP-17 (3c5afe4) lowered or narrowed four of its statements; 8ae3d9d
  fixed GPT's two minors on that round; fix round 2 (5e5b0a5) fixed
  GLM's major and four minors on it and added the note's §2.12; and fix
  round 1 on the DF1 record fixed the findings of the reviews of
  5e5b0a5, the pre-existing one in this opening included (OP-17).
  Of the note's facts, those taken from its §2.6 and §2.7 were read
  again at 25a77cb: the text GPT's read passed at a6a0afa, with that
  read's three minors fixed. (Correction, fix round 1 on the DF1
  record: from 28d7717 this list of repository texts stood after that
  sentence about the note, where it read as part of it; it belongs to
  the INSPECTED rule above, where it stood before. Correction, minors
  fix on b6a0989: restoring that order brought back 28d7717's "after
  its fifth fix round" for 25a77cb, which, as GLM's read of b6a0989
  found, cd836f2 had replaced, since 25a77cb is the minors fix after fix
  round 4 (the note's "Checked"); it is replaced again.)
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
| N | a narrowing named for the owner's acceptance | 13.5 |
| DF | a deferral that needs a named issue and a refutation seat | 13.7 |
| OP | a point left open for the owner | 14 |

Experiments and their groups get their references in the experiment
plan (section 11). This document names none.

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
  is the one whose authority actually answered. T-C8's ruling and IC16.1
  keep the two apart.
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

| Ref | Shape | The note's facts it rests on | Status |
|---|---|---|---|
| K1 | **Lookup.** The request arrives on the shared mount with a uid, gid and pid. The daemon finds a kernel-kept grouping of that pid after the request arrives | Note §2.2, §2.4 to §2.6, §2.8 | Open. Variants below |
| K2 | **Channel.** Each scope reaches the daemon through its own FUSE connection, so the connection names the scope | Note §2.1 ("A connection is not a mount"), §2.7 | Open. Variants below |
| K3 | **Registration.** A process registers on a connection it opens itself (peer credentials, or a process reference). Later filesystem requests are matched to registered processes | Note §2.9 | Open, as a way to establish membership. By the note it binds no later filesystem request by itself (INFERRED, §2.9): the match is K1's lookup, and descendants are named only if a kernel grouping is also used |
| K4 | **Extension.** The scope is read from a FUSE request extension | Note §2.1, the extensions table | **Excluded by evidence.** The two extensions are sent on create, mkdir, symlink and mknod only (INSPECTED); neither carries a session, keyring or cgroup, and neither carries anything on a lookup, an open or a read (INFERRED from the table). The codec declines both (INSPECTED, `docs/specs/fuse-codec.md` 5.4 point 3 and 5.5). No experiment is asked for |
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
| K2-u | The account, through an unprivileged user namespace and the set-uid mount helper | Whether a process of the account outside the scope gets in turns on three separate checks, each with its own label, and on mount propagation beside them (note §2.7). **Entry** into a namespace the account made: a process in the parent user namespace whose effective uid owns the scope's user namespace can join it, and then its mount namespace, if it is single-threaded, shares no filesystem attributes, and passes the read-mode ptrace check on the `/proc/<pid>/ns` links; by the owner rule it holds the capability that passes that check's id and dumpability steps, even for a member that is not dumpable (INFERRED from INSPECTED rules; not run). How a hidden `/proc` and the host's security modules fall on a tier-1 host is NOT VERIFIED. **Visibility:** following `/proc/<pid>/root` shows the member's mount view under the same ptrace check, with none of the joining conditions. Between two user namespaces the follower needs the ptrace capability in the target's, which the owner in the parent namespace has; within one user namespace it needs no capability where the target's three uids and three gids match, the target is dumpable, the follower's capabilities cover the target's, and no security module refuses (INSPECTED for the check's sequence; the conclusions INFERRED). **FUSE's own rule** then decides use of the path: with `allow_other`, a process in neither the mount's user namespace nor a descendant is refused by the page's wording (INFERRED); without it, whether such a process counts as the mount's owner is NOT VERIFIED. **Propagation** is independent of all three: a mount made in one mount namespace can appear in another by the propagation type of the mount it is made under. A mount made inside a namespace owned by another user namespace does not propagate to the more privileged namespace it was copied from, and can still reach peers of its own (INSPECTED for the rules; the directions INFERRED; the type of `/afs`'s parent mount on a tier-1 host NOT VERIFIED). Ubuntu 24.04, a tier-1 row, restricts unprivileged user namespaces by default (INSPECTED, note §2.7) |
| K2-p | A privileged step at login or job start | The mount namespace belongs to whatever user namespace the login program runs in: the initial one for an ordinary host login, and then the account cannot enter it by the owner rule (INFERRED, note §2.7). The link route applies as above, and FUSE's rule after it (INFERRED and NOT VERIFIED, note §2.7): the follower and the member are then in one user namespace, so the link needs no capability under the conditions given for that case. A mount namespace owned by the same user namespace as its source gets its copied mounts with the same propagation types (INSPECTED for the page's example; the reading INFERRED, note §2.7). What a mount made there does then depends on the propagation type, as observed, of the mount it is made immediately under, and on the direction: under a parent still shared with its source it appears on both sides; under a private parent it appears on no other side; under a slave parent, events arrive from the master and a local mount does not go back to it. Which of these `/afs`'s parent is on a tier-1 host, in each set-up, is NOT VERIFIED (note §2.7), so no direction is predicted here |

For both: a copied or bound view of a mount is the same filesystem and
the same connection, and shares whatever the kernel caches for it
(INFERRED, note, "Evidence against each candidate"). Only a separately
created filesystem has its own connection, and whether that separates
kernel caches is NOT VERIFIED (same place).

The exclusions above rest on the note's labelled facts. They count as
"reviewed evidence" under F24 only once the note's verification round has
closed without changing them. The controller's check of the first
draft and the refute-first rounds have ended (OP-17). What each
exclusion rests on, and where it stands on that condition, changed in
fix round 2 on OP-17:

- **K4.** Three premises: the two extensions are sent on create, mkdir,
  symlink and mknod only (INSPECTED, note §2.1); the note's table gives
  neither a session, a keyring nor a cgroup (INFERRED from the table);
  the codec declines both (INSPECTED, `docs/specs/fuse-codec.md`). The
  fix rounds
  did not change these. They did change the meaning of the
  security-context row. The first draft said it carries the caller's
  label. The note now says the header does not say whose label it is,
  and concludes that it is the new object's (INFERRED, note §2.1). K4
  does not rest on whose label it is: a value sent on creates only
  reaches no lookup, open or read, whoever's label it is. The first
  premise, for the security-context extension, is the controller's
  fact 5 (sent on those four operations only), CONFIRMED in its check
  of the first draft and not changed since; for the group extension,
  see K1-gl. The second is an inference, not a fact of the check. The
  third is a fact about this repository, not about the note.
- **K1-kr.** Two premises with different labels. That the special
  keyring ids refer to the caller is documented (INSPECTED, note §2.3).
  That no operation takes a pid and returns that process's keyring is
  inferred from its absence on the pages read (INFERRED, same place).
  The exclusion as a lookup rests on the second, so it rests on an
  inference. The exclusion rests on the controller's facts 11 to 13
  (the session keyring's inheritance and replacement, and that no
  keyring operation takes a pid), CONFIRMED in its check of the first
  draft; no later round changed them. The absence is still an absence,
  now on the controller's reading too.
- **K1-gl.** Three premises: the header has no group list and the
  extension carries one group on creates (INSPECTED, note §2.1), and
  setting groups needs a capability (INSPECTED, note §2.8). The first
  two were among the facts of the controller's first check, and not
  among the four it did not fully confirm (OP-17), so they were
  confirmed. The third was not among them. The controller checked it at
  setgroups(2) on 2026-11-30 and confirmed it (note, "Checked"). No
  later round changed any of the three.

**Whether F24's condition is met.** The rule speaks of the verification
round as a whole. The earlier passes with minors fixed left that round
open. The controller's remaining checks are now recorded in the note's
“Checked” section. The [OP-17 verification record](../reviews/2026-12-03-276-op17-verification.md)
records closure on the reviewed check record. The premises above did
not change. K4, K1-kr as a lookup and K1-gl therefore count as reviewed
exclusions under IC16.13, with the scope and labels given above.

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
| T-C8 | C8 points 1, 2 | A caller capability is minted for one binding and one context from the operating system's statement of the caller: for FUSE, the uid in the header. A layer cannot construct one | **Changes point 1 as written** (ruling below): the context is selected from the pid and what is read by it, not from the uid alone | **Changes point 1 as written on the shared binding:** with the feature on, the shared mount must refuse a process meant for a scope (RC5) and a member of a live scope that reaches it (RC11), on evidence beyond the header uid. **On a per-scope binding, three cases:** (1) the header carries the account's uid: the uid mints, as point 1 says, for the scope the binding is registered for, subject to the membership check of IC3.3 (a process of that uid that is not established as a member of the scope is refused, RC7); no change. (2) The header carries a genuine uid 0, a real root caller: point 1 and point 3 apply as written; root gets no AFS powers, and a binding registered for another uid refuses it for the owner mismatch (RC7; T-L9); no change. A header that carries any other uid than the binding's is refused in the same way (RC7; T-L9); no change. (3) Account evidence is unavailable (ids not filled, invalid, or a zero that is not a root caller; INSPECTED that this may happen, note §2.1; which arrangement, NOT VERIFIED): the request is refused (RC1); no change. Only a design that proposes to mint for the account in case (3) from other evidence, for example the uid the binding was registered for, changes point 1 on that binding | As K1 | IC2.4, IC3.7 |
| T-C8.3 | C8 point 3 | Local uid 0 has no AFS powers | Keeps, to show: uid 0 gets root's own context and nothing more; a zero in a header that does not come from a root caller is not taken as root (INFERRED that a zero is not by itself evidence of root, note §2.1) | Same; this is where a zero header id on a namespaced connection lands | Same | IC3.7 |
| T-C13 | C13 | A handle carries its context, generation and rights at open; a passed descriptor keeps exactly that | Keeps, to show: a handle opened in a scope is bound to the scope's context; passing it delegates that open and nothing else | To show the same, and one thing more: a fresh lookup or open relative to a passed directory is a caller operation (C7 point 2; C18 point 3). It arrives on the opener's connection with the same uid, so the connection alone does not establish that caller (IC3.9) | Same | IC3.5, IC3.9 |
| T-C15 | C15 | What revocation guarantees by access path; two contexts mapping one node; the per-kernel gate | To show (F10): points 3 to 6 hold when the two contexts have the same uid on one mount. The kernel's caches are keyed without any notion of a scope (INFERRED, note §2.1) | To show the same cases with one connection per scope. A copied or bound view shares the filesystem and its caches (INFERRED); whether a separately created filesystem separates them is NOT VERIFIED (note, "Evidence against each candidate"). No cache separation is assumed | As K1 | IC8.3 |
| T-C16 | C16 | Record first; a fenced reply is never served; check at submission | Keeps, to show: a scope's end, a withdrawn membership and a withdrawn policy are revocations the core records before any event, and the submission check covers them. A change the core never learns of cannot be fenced: the design lists which changes it records (IC4.3) | Same, for a request outstanding on a scope's connection when the scope ends | Same | IC4.3, IC14.9 |
| T-C18 | C18 | Cache state is private to each context; nothing private crosses; an ambiguous caller operation is served per context or refused; after a restart nothing is attached without positive evidence; journal and recovery records belong to the durable owner | Keeps, to show: two scopes are two contexts under point 2; point 4's refusal is the rule for a request whose scope cannot be established (IC3.3); point 7's restart rule covers scopes; point 9 is kept as written, so records follow the durable owner across scopes (IC8.1, third exception) | Same | Same | IC3.3, IC8.1, IC13.6 |
| T-C40 | C40 | One context id; its local parts are attested, never asserted; a token is bound to the context attested for the connection that delivered it; the daemon never reads a credential cache; the durable owner | To show: the scope is a local part of the key and is attested (point 2); the control connection's scope is the opener's at connect (point 4; AE-C); a process-set value never changes the key or the binding (F14); the durable owner (points 6 to 8) has no scope in it and is unchanged | To show the same. The channel answers the filesystem path only: the control connection still needs the connecting process's scope by another route (INFERRED from note §2.7 and §2.9), and the two must agree (IC6.7) | To show: registration data is attestation about the connection, and anything in the message is an assertion (point 4) | IC2.1 to IC2.3, IC4.4, IC6.1, IC6.2, IC6.7 |
| T-C42 | C42 points 4 and 7 | Sign-out or a deliberate removal ends the authorisation and a restart cannot undo it; reacquisition is a durable state per durable owner and cell | Keeps, to show: a scope's `unlog` removes that scope's token and withdraws reacquisition for its durable owner in every scope of that owner; scopes with another AFS identity are another owner and are untouched; a scope's end is not a sign-out (IC5.4's four lifetimes) | Same | Same | IC7.1, IC7.2 |
| T-C43 | C43 | A token sender authenticates the daemon before it reads or sends a credential | Keeps, to show: every new sender (a hook, an agent, a wrapper, a scheduler step) makes the two-part check before its first read of credential material | Same | Same | IC6.3 |
| T-C44 | C44 | One IPC framework; the control endpoint gains only new messages and optional fields within a major version | Keeps, to show: scope operations are additions of that kind | Same | Same | IC6.2 (the design text) |
| T-C45 | C45 | The control endpoint's caller is the peer the operating system reports; a binding is made only from a daemon-owned registration | Keeps, to show: no named scope in a message overrides the peer's attested context. Point 1 fixes the caller as the reported peer; it gives a transferred connection no exception of its own (IC6.6) | To show: every per-scope mount is a binding from the daemon's own registration, with a one-time binding capability (point 3), whoever performs the mount call | To show: registration does not become a second way to name a caller | IC6.2, IC6.6, IC9.2 |
| T-L1 | L1 | A layer holds no authority: it never decides or caches an access decision, never acts on a request with no caller except through a handle or binding, never sees a token, never waits without a deadline | To show: a remembered answer to "which scope is this pid in" is not a cached access decision held by the layer; the lookup has a deadline | To show: the same for the per-scope bindings | As K1 | IC2.1, IC4.1 |
| T-L3 | L3 | Every `/afs` mount is `nosuid,nodev`, and "the mounting unit passes both flags itself"; set-id bits are cleared and no device node is presented; a test shows a set-uid file grants nothing | Keeps: one mount, as today | To show, for every per-scope mount: both flags in force, passed by IronAFS's own step; the attribute mapping unchanged; point 3's test on a per-scope mount. **K2-u changes point 1 unless that is shown:** its mount is made through the distribution's set-uid helper, and L3's "Why" says the helper's limits do not bind a filesystem running as root. What the helper enforces for a user's mount is not in the note (OP-12). If IronAFS's own step cannot be shown to pass both flags and have them in force, K2-u needs a superseding ADR for L3. A mount an experiment of IronAFS's own makes is a mount under this row: flags a helper added do not show that IronAFS's step passed them, and an arm whose step cannot pass both itself departs from point 1 and waits for that supersession before its code (IC9.5; IC16.5) | — | IC9.5 |
| T-L4 | L4 | No writeback cache; mapping rules; the kernel's own permission checks are never used | To show (F10): with two scopes of one uid, every write is still attributable through its handle, and the mapping gate (C15 point 5) passes for that case | To show per mount | As K1 | IC8.3 |
| T-L9 | L9 | Where reads or writes arrive with no caller and no per-open handle, a mount serves one user | Not triggered while FUSE reads and writes carry a per-open handle (C13 point 2). To show: nothing in the candidate removes that | A per-scope mount takes L9's shape by choice. To show its three points for a scope: the binding is registered for one owner uid and one scope; an operation with another uid is refused, uid 0 included; items stay bound to their generation | — | IC3.6, IC3.7, IC3.9 |
| T-N4 | N4 | No anonymous fallback after authenticated intent; markers per durable owner; an unreadable marker store fails closed | To show (F11): a scope with no token (new, failed `aklog`, after a restart) sends nothing anonymously and gets `TokenRequired` wherever point 2, 4, 9 or 10 applies; it never gets the default context's token | Same | Same | IC3.4, IC7.3 |
| T-O9 | O9 | Audit comes only from the daemon; each event carries the local user and the AFS principal; token set, renewal and loss are audited | Keeps, to show: a token set, renewed, lost or removed in a scope produces the daemon's audit event, carrying that scope's AFS principal and the local user, not the default context's; no hook, agent or wrapper can cause one. Adding a field to point 3's list would change a Firm text (OP-9) | Same | Same | IC13.9 |
| T-O16 | O16 | A user sees only the state of the context the request comes from; an administrator sees all; pending and recovery records have four permissions, by durable owner | Keeps, to show: a user-level `tokens`, status or diagnostic shows the caller's attested context only. Showing a user the account's other scopes would change point 1 and needs a superseding ADR. Point 5 is kept as written: record permissions follow the durable owner, not the scope | Same | Same | IC6.5, IC8.1 |
| T-O19 | O19 points 1, 3, 5 (the directive's meaning), 6, 7 | The envelope; what makes a policy incompatible; the unmanage directive; whole-policy validation | Keeps, to show: the feature's setting is validated with the whole policy; the cases of IC14.3 follow these points | Same | Same | IC14.1, IC14.3, IC14.8 |
| T-O22 | O22 | The security invariants, at every setting | Keeps, to show, point by point: 1, no cross-user leak (IC5.3, IC8.1); 3, no silent wrong answer: a refusal is an error, never an empty or partial success (IC3.3); 5, nothing unauthenticated or more weakly protected feeds an authenticated path (IC3.4 for what is sent; IC8.7 for what is returned, cached or used, between two protection levels of one context too); 6, no secret persisted (IC7.4, IC11.2); 7, what is read from `/proc`, from the session manager, from a hook's arguments or from the environment is untrusted input, decoded with bounds (IC13.10) | Same | Same | IC3.3, IC3.4, IC5.3, IC7.4, IC8.1, IC8.7, IC13.10 |
| T-O23 | O23 | Who the client defends against | **Changes:** a positive C supersedes O23 to add the row for the account's own sessions and jobs (ADV-C), with its defences and its residual (section 2; #276). No defence against ADV-H is claimed; that would need a further supersession and a measurement (IC8.2) | Same | Same | IC8.2, IC15.3 |
| T-O24 | O24 | No long-lived IronAFS service runs as root; the exceptions are the minimal mount step and the installer | To show: the daemon reads what it needs of callers without root. Whether it can is NOT VERIFIED, file by file (note §2.2); a B measurement owes it (IC13.2) | K2-p: privileged work per login or job. To show that it is not a long-lived root service and that it stays within "the minimal mount step", or name the superseding ADR (OP-10) | — | IC9.3, IC13.3 |
| T-O25 | O25 | No secret in a dump; every process that holds credentials, or data beyond the invoking user's own, has dumps disabled from start to exit | To show for every process the design adds; for code loaded into a login program, F17 | Same | Same | IC10.5, IC13.4 |
| T-O46 | O46 | A cross-context leak fails acceptance and is never waived; the one exclusion is the uid-reuse residual; a mode is withheld where the rule cannot be shown | Keeps. A residual in scope-identifier reuse would be a second exclusion and needs O46 superseded (F7). The uid-reuse case must stay inside the existing exclusion (F8). A path on which a leak cannot be excluded is made unreachable or the mode is withheld there (point 3); calling it unsupported is not enough (IC15.4) | Same | Same | IC5.9, IC5.10, IC8.1, IC15.4 |
| T-0005 | ADR 0005, points 1.1, 1.2, 1.5, the closed list, 5.6, 5.7, 6 and 7 | `unsafe` only in `ironafs-os` until another binding crate's ADR is accepted; a safe public API with no raw pointer and no foreign type; every site meets point 6; a new foreign item, site, constant or target is accepted by the owner before its code | Reading `/proc` files needs no site. A process reference opened by number is a new site (a new row, and a new kind of call under C5 point 5). A query to the session manager through its library would be a new binding | Using row 15 unchanged inside a namespace that already exists changes no row. Making or entering a namespace is a new site. A per-scope mount with other options than row 15's typed list changes row 15 | A peer process reference adds an option constant and a returned descriptor to row 13: an amendment of that row | IC9.4, IC10.3; IC16.5 for experiment code |

**Ruling on T-C8 (F13, F24; for the owner's acceptance, OP-1).**

- C8 point 1 lists what a layer presents for each operating system. For
  FUSE it says "the uid in a FUSE request header".
  `docs/specs/vfs-contract.md` 5.3 point 1 (draft; #67) restates it and
  adds: "A uid on a shared binding is always accepted: the core finds or
  creates its context".
- This document takes the stricter reading. A design that, on a shared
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
  is never merged, and none is claimed here. The experiment plan
  therefore splits each affected experiment (IC16.1):
  - an **observation arm**, which records what the operating system
    reports and the attributed context for each request, and serves
    every request alike. It decides nothing, mints nothing and complies
    with C8 as it stands;
  - a **served arm**, which answers differently by scope. On a shared
    binding it waits for the supersession, which is then a decision of
    its own, earlier than and separate from C, with its own design issue
    (#297, DF7), evidence, review seats and owner acceptance. On
    one binding per scope it complies as it stands, in the cases T-C8's
    K2 cell lists.
- **One governing rule (F24; OP-1).** #275's F24 gives A the settling of
  this question. The strict reading above is the criterion this
  document carries. It is settled when A is accepted: by A's class S
  design review and security review of this text, and the owner's
  acceptance. If those seats rule against the strict reading before A
  is accepted, this ruling, IC16.1 and DF7 are rewritten in A and
  re-reviewed, and the experiment plan follows the rewritten text. Once
  A is accepted with it, there is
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
  contract change is MISSING. The supersession's design issue is #297
  (DF7).

### 4.2 Working decisions a candidate relies on or changes

| Ref | Decision | The rule, in short | What a positive C changes, and how | Tested by |
|---|---|---|---|---|
| T-C41 | C41 | Points 2 and 3: every session of one uid is one context; no PAGs. Point 4: when the account's context ends (the uid's last session, the agent's exit, a changed account instance, after any linger), the account-instance check, and the uid-reuse residual | Every candidate changes points 2 and 3 for Linux hosts with the feature on. C41's "Revisit if" names only a per-session marker carried with each request that a process cannot forge; the note found none (note, "Answer"). So the amendment rests on the README's other ground, "new evidence contradicts it": B's executed results. Point 4 is kept as written for the account's context and for the residual that O22, O23, O46 and O48 cite. The amendment adds a scope's own end beside it, because a scope can end while the account's context lives (one job ends, another runs): IC5.4. C18 points 2, 5 and 7 (Firm) take their reach from C41; whether an amendment may widen that reach, or a superseding ADR is needed, is OP-2 | IC5.4, IC5.10 |
| T-C4 | C4 | The crates and their dependency rules | Changed if a new binding crate is needed. R2 needs one (T-0005, IC10.3): C4 names it first, and it gets its own ADR (ADR 0005, Context and point 1.1) | IC9.4 |
| T-C5 | C5 point 5 | What `ironafs-os` holds | Changed with any new kind of call (its own "Revisit if"): a process reference by number, a namespace call | IC9.4 |
| T-C7 | C7 | Three kinds of operation | Relied on: IC3 classifies by them. Unchanged | IC3 |
| T-C14 | C14 | Suspension, resumption and revocation | Relied on for handles when a scope's token changes or the scope ends. Three causes are traced. **Any handle whose binding dies with the scope:** point 3 revokes a handle "when its binding dies". Where a design ends a per-scope binding at the scope's end (K2), that existing cause revokes every handle opened on it, token-bearing or anonymous, and a failed operation through a descriptor a recipient kept is consistent with that cause. It does not tell binding death from the token's deletion, which applies as well to a token-bearing handle, and it does not by itself show that the binding died: the record names every ground that applied, and the binding's lifetime is recorded apart. It applies only where the binding really dies: a per-scope binding that a retained reference keeps alive past its detach (G7) has not died, and counts as a surviving binding below. **A token-bearing handle on a binding that survives:** point 3 revokes a handle when its token is deleted; a scope's end deletes its token, so such a handle is revoked under that existing cause. **A handle opened without a token** (a tokenless scope under IC3.10), **on a binding that survives:** a scope's end deletes no token, and the one trigger point 3 states for an anonymous handle is a later token install, so point 3 as written gives it no cause at scope end. The operation that retires it is the retirement of the scope's context generation at the scope's end (C18 point 7, Firm: "access stops at once"), which the handle is bound to (C13 point 1); a scope's end enters C18 point 7's reach only through the C41 amendment that adds it (T-C41; OP-2). A positive C therefore either amends point 3 to name the scope's end as a revocation cause, or shows in its trace that C13 point 1 with C18 point 7 already revokes such a handle. That showing is owed wherever the handle's binding survives the scope: the shared binding of a lookup candidate, and a per-scope binding kept alive past detach. Binding death, where it occurs, is its own cause and does not supply it. IC5.4 holds in each case. A design that wants handles to outlive their scope would not only amend point 3: it would let access continue past the retirement C18 point 7 requires, which an amendment may not do (`docs/adr/README.md`, "Limits"), so it needs a superseding ADR for C18 point 7, and a named change to IC3.5 | IC3.5, IC5.4 |
| T-C17 | C17 | The invalidation stream: events per node, acknowledged per binding; what happens when a purge cannot be completed | Relied on. With more than one binding (K2), a break or a local change must reach every binding that holds the node (C16 point 4); acknowledgement and overflow are per binding (points 2 and 6). A failed purge is not per binding: on Linux the node answers `Stale` in **every** binding, its handles are revoked in every context, and nothing else is touched (C15 point 6; C17 point 5) | IC8.6 |
| T-C27 | C27 | Budgets are per local account | To show or amend: two scopes of one account share the account's budgets, which by themselves do not separate them | IC13.5 |
| T-C42w | C42 points 1 to 3, 5, 6 | Tokens in the daemon's memory; `aklog` runs as the user | Relied on. Unchanged. Whether a hook's command runs as the user depends on the program that invoked PAM and where in its run (INFERRED, note §3.2); a route shows point 2 holds on each login program it supports | IC10.2, IC11.3 |
| T-L5 | L5 | Kernel caches start off | Relied on for F10. Its "Revisit if" speaks of two-user isolation; the two-scope case is added by amendment if a setting is relaxed | IC8.3 |
| T-L7 | L7 | Point 1: one shared mount made by a small privileged unit. Point 2: no set-uid helper, no edit to the host's FUSE configuration, the daemon sandboxed. Points 3 to 5: an aborted connection fails waiting and new requests sent to it. Changed for #555: L7.3 records cached reads after abort with the server alive (FM26); detach and replacement over an empty, access-denied mount point; containers get `/afs` from a shared host parent | K1, K3: to show the lookup works from inside the sandbox (a B measurement; IC13.2). K2: changes point 1 (more than one mount) and, for K2-u, point 2 (the set-uid helper; and `allow_other` for users is host FUSE configuration, INSPECTED, note §2.1). K2-u without `allow_other` also changes L5 point 1. K2 must also show points 3 to 5 for every per-scope mount: after abort each fails requests to its connection and none shows local files (changed for #555: record cached reads alongside this result under L7.3); replacement is serialised per mount; a container's view follows. By amendment. An experiment arm of IronAFS's own waits for every amendment that applies to the way it mounts, each accepted before the arm's code: point 1 where the arm has more than one IronAFS mount on a host at once, in any combination: a shared mount with a per-scope mount, or two or more per-scope mounts with no shared one (as this row reads point 1, for experiment code as for the design; OP-28); point 2 where it mounts through the set-uid helper; L5 point 1 where it mounts without `allow_other`. An arm with two of these departures needs both amendments (IC16.5; DF9) | IC8.6, IC13.2 |
| T-O17 | O17, O18 | Layered configuration; policy locks its keys | Relied on. The setting's layer is IC14.2 | IC14.1, IC14.2 |
| T-O19w | O19 points 2, 4, 8 to 10 | Unknown keys; the four states; last good policy | Kept or amended as IC14.8 says | IC14.3, IC14.8 |
| T-O26 | O26 | How dumps are disabled | Relied on; a new process kind adds to point 2's practice | IC13.4 |
| T-O36 | O36 | The login service; no PAM module; the aliases | R2 changes point 3. A `pagsh`-compatible command changes points 6 and 7. Both by amendment (PR9) | IC10.3, IC14.5 |
| T-O37 | O37 | Packaging | Changed for any new unit, hook or package | IC14.5 |
| T-O48 | O48 point 4 | The acceptance cases | The case "two AFS identities of one account, as two contexts" does not say whether the identities are held at once or in one cell (note §7). IC8.5 requires C to state the Linux form. This document does not choose the reading | IC8.5 |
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
| `ironafsd` | all | its own account, sandboxed (L7 point 2) | none, or see the last column | K1, K3: for each request, the caller's grouping by pid; never its environment or memory (IC13.2). K2: on a per-scope binding, nothing by pid on the filesystem path. On the shared binding, where the design tells a member of a live scope (L) from an ordinary process (section 7.2): the caller's namespace membership by pid, read as K1 reads a grouping. That read says nothing about a process meant for a scope (J). **Every candidate, on every route it supports,** also reads the route's evidence of intent for the caller (section 7.2): for R1 to R3, which service's configuration a session came from, or the session's properties from the session manager; for R4 where only some jobs are scoped, the scheduler's policy for that job; for R5, that a surviving grouping was made for a user-started scope; for R6, as R1. Never a process's environment or memory. On the control path as K1 or K3 | every context's tokens, as today | As today for tokens. Added: the map from processes to scopes for every account | Whether its account may read each file without a capability is NOT VERIFIED, file by file (note §2.2). Alternatives: (a) readable as is: no added exposure; (b) only with a capability that passes the ptrace read check: the same capability also opens other users' memory maps and environments to a compromised daemon, which is added exposure the design must state (IC13.1) and O24 must allow. Supplier: a B measurement of what the daemon's account can read, from inside its sandbox (IC13.2). Gate: K1 for a grouping, and K2 for its shared-binding lookup, is considered only with (a), or with (b) stated and accepted. **The route's evidence of intent** is a separate input with a separate gate: whether the daemon's account can obtain each item from inside its sandbox (a call to the session manager, a scheduler's record of a job, a root-owned configuration file), and with what added privilege, is not in the note (MISSING; OP-24). Supplier: a B measurement per route (IC5.7). Gate: a candidate is considered on a route only once that route's evidence is shown obtainable, with any added privilege stated as exposure (IC13.1) and allowed by O24. A successful grouping or namespace read clears nothing for J |
| The privileged mount step | all; K2 changes it | root, short-lived (L7 point 1) | the mount call | none | none | K1, K3: as today. K2-p: it runs per login or job and takes inputs from the login path (a user name, a path, a scope), so a flaw in its input handling is a root flaw per login | Whether per-login runs fit O24's exception (OP-10). What it does with each mount's device descriptor: who creates it, hands it over and closes it (IC9.6). Gate: K2-p is considered only once the first is ruled and the second is traced |
| The distribution's set-uid mount helper | K2-u | root, set-uid, started by the user | the mount call, for a user's mount point | none | none | Not IronAFS's code. New against today: the design depends on it and on the host's FUSE configuration (L7 point 2) | What it enforces (OP-12). Gate: T-L3 |
| The `afs` command, the aliases, and a scope entry point | all; R5 | the invoking user | none | none | the user's own Kerberos credentials (C42 point 2) | As today: what the user could already do. With the feature off an entry point does nothing (IC14.5) | none |
| The per-user login service | all; R3 | the user, in the user manager | none | the session manager's events for that user | the user's own Kerberos credentials | It sits outside every login's scope (INFERRED, note §2.6). If it may install into a scope, its compromise reaches each scope it may install into; if it may not, scopes get no automatic renewal from it | Which scopes it may install into, and under what delegation (IC11.3). Gate: stated before C for any design that renews through it |
| A program run by `pam_exec` | R1 | the real uid of the program that invoked PAM, at the point the module is called: root where that program has not yet changed to the user, the user where it has (INFERRED, note §3.2; which program does which is RELAYED, note §3.1) | (a) root for its run: IronAFS code as root at each login, taking the PAM environment, which the user controls (INSPECTED, note §3.2); (b) the user: none | none needed | (a) whatever root can reach; it must not touch the user's password, and it changes to the user before any Kerberos step (C42 point 2); (b) the user's own | (a) new against today: a root compromise per login; (b) as the `afs` command | Which case holds per login program (note open point 11). Supplier: a B measurement per login program (IC10.2). Gate: R1 is assessed per login program, not once |
| A PAM module in Rust | R2 | inside the login program (sshd, `sudo`, `su`, the display manager), with its privilege at the call (INFERRED, note §3.1) | that program's, for the session calls | none needed | whatever the login program holds at that point, the user's password and delegated credentials included; the module must not read them (C40 point 5) | New against today: IronAFS code inside a privileged login process. A memory-safety or panic flaw there is a flaw in the login program. Its entry points take raw pointers from the PAM library, so its public boundary is not `ironafs-os`'s safe one (T-0005). Its dump state is the host program's, not IronAFS's to set (F17) | Whether `unsafe` is needed at the interface (NOT VERIFIED, note §3.2), and how a panic is kept from crossing it: DF6's (2) (changed in fix round 2 on the deferral seats' conditions: the panic boundary is added, as DF6's (2) now holds it). The host's dump state per login program: whether automatic memory dumps are disabled for it (the core limit at zero and the process non-dumpable, O26 point 2) from its startup, while a session module runs, and after each privilege transition that can reset the setting (O25 point 2). Supplier, before C: a B measurement of those settings on stock login programs, with no IronAFS module (IC10.5). A dump an administrator configures or takes live is outside the client's control (O26 point 6; O23 keeps the administrator out of scope): it is recorded apart and withholds nothing. If the settings cannot be measured for a login program, or are not in force over the whole interval, R2 is withheld for that program (IC10.5), and the first of the two is recorded as an observation that cannot be obtained. D's marker test then qualifies the built module; it does not decide eligibility. Gate: IC10.3's approvals and that measurement's result before R2 is considered |
| An unprivileged agent that receives a session | R2, R3 | (a) the user; or (b) the daemon's account | none | (a) none; (b) as the daemon | (a) the user's own; (b) as the daemon | (a) as the `afs` command, plus whatever scopes it may create for that user; (b) a second process with the daemon's reach, which O25 then covers | Which of (a) and (b). Gate: stated before C |
| A scheduler hook | R4 | root, or the job's owner, by scheduler and hook (INSPECTED, note §3.4) | as the scheduler runs it | none needed | As root: whatever root reaches on the execution host, including, where the scheduler keeps them there, the stored credentials of every user whose jobs run on it. As the owner: the job's own Kerberos credentials where the scheduler supplies them | As root: IronAFS code as root once per job, with inputs the job's owner controls (job variables, the job's environment); a flaw is root on the node and reaches every job's credentials there. As the owner: as the `afs` command; and a hook under the owner's uid is not thereby a member of the job (NOT VERIFIED per scheduler, note §3.4), so it may act outside the job's scope | Hook membership; which hook events can run as the owner on the scheduler OP-7 names. Supplier: a B measurement on the scheduler OP-7 names (IC10.7). Gate: R4 is assessed per scheduler and per hook event, and a root hook is considered only with its reach stated |
| The site's own stock modules and scripts | R6 | The stock module: inside the login program, with that program's uid at the call: root where the program has not yet changed to the user, the user where it has (INFERRED, note §3.1; which program does which is RELAYED). A site script a module runs: root, for the one documented case (the instance script of `pam_namespace`, INSPECTED, note §2.7) | That of the login program at the call; root for the script | None by IronAFS. What a stock module reads is the distribution's | That of the login program at that point: the user's password and delegated credentials are in reach of any module in the stack | Not IronAFS's code: a flaw in a stock module or a site script is a flaw of the host, with or without IronAFS. What IronAFS adds is reliance on the creator of membership. The daemon verifies from attestation that the grouping exists and which processes are in it (IC9.2), so a creator's false report by itself grants nothing. But the creator decides which process goes into which grouping: a compromised or misconfigured module or script can deny a scope, and it can also put the wrong process into a genuine grouping, or a process into the wrong one. Observing the grouping does not show that site policy authorised the admission. So its compromise reaches the membership of every scope it creates on that host and, through membership, the credentials later installed in those scopes, besides the password and delegated credentials already in its reach. A design that claims to withstand a faulty creator names independent attested evidence of authorised admission (IC2.3); the note has none | Which uid each login program gives a session module (note open point 11). Supplier: a B measurement per login program (IC10.2). Whether a FUSE mount can be set up from the instance script, and its teardown (NOT VERIFIED, note §2.7). Supplier: a B measurement (IC5.2). Gate: R6 with K2 is considered only once the second is known |
| The registering process | K3 | the user: it is the process that wants a scope, connecting for itself | none | none | its own | A forged or replayed registration obtains only what IC2.2 allows: nothing beyond what was attested for that connection | none |
| A helper the kernel runs for a key request | K3, only if it registers through the request-key route (note §2.3) | not stated on the pages read (NOT VERIFIED, note §2.3). Alternatives: (a) root; (b) the requesting user | (a) root per registration; (b) none | the requester's keyrings, which the kernel passes it (INSPECTED, note §2.3) | (a) whatever root can reach; (b) the user's own | (a) privileged IronAFS code started by any user's act; (b) as the `afs` command | The helper's account (note open point 6). Supplier: a B measurement (IC2.3). Gate: this route is not considered until it is known |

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
  document. B: a deciding experiment, which the experiment plan (section
  11) designs so that it can produce the row's falsifying observation,
  or, where the row's falsifiers belong to a later stage it also names,
  the measurement that stage needs from B (IC16.4); words in brackets
  after "B" say what that measurement must be able to show, never how.
  C: the decision's design text and trace, checked by C's reviewers.
  D: qualification on each claimed row. Where two stages are named, the
  first decides and the second qualifies.
  Two readings are particular to IC16, whose rows are rules about how
  evidence is produced. "A (plan)" there means the experiment plan
  states, per experiment and arm, how the row is kept, and is reviewed
  on that. And where an IC16 row's falsifier is a fact about the work
  itself (an approval, a review, a revision, a branch, a source read),
  "B" means that each experiment's code, history and record are
  inspected for it by the experiment's review seats; no experiment is
  asked to produce such a fact as an observation.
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
| test mount | `docs/specs/fuse-codec.md` (#92, draft) | A test FUSE server, which the experiment plan designs: experiment code over `crates/ironafs-fuse`, which is a codec only (INSPECTED). Its mount needs the approvals of IC16.5. It has no invalidation notifications and no directory listing: the codec's notification encoders and READDIR's reply records are not written yet (`fuse-codec.md` §2 point 2 and 5.8), so nothing that needs a purge, or a listing, can run on it |
| Linux layer | `fuse-codec.md` (#92); `docs/specs/vfs-contract.md` (#67, draft) | The `/dev/fuse` driver, the mount and the notifier (planned as M2a-30 and M2a-31 in `fuse-codec.md`; no issue numbers in the sources read: to be filed). MISSING |
| control endpoint | The endpoint: #70. The framework: #62, with blockers that gate the paths this feature uses (`docs/specs/local-ipc.md` 13.1; `local-ipc-resources.md` 13.1): **B5** every secret-bearing row, so token install; **B1** every handler's use of the commit claim, so install and `unlog`; **B3 and B6** the client's receive path for replies, parts and events, so every command, hook and agent; **B7** the client's receive path for mandatory events and the client's request deadline, so every client: every command, hook and agent, whether or not it consumes a mandatory event; **B4** any endpoint with a mandatory event row; **B8** the per-caller charge and the handler's working-set reservation, so every handler this feature calls (install, `unlog`, listing, status) and IC13.5. B2 gates the adapter endpoint, which this feature does not use on Linux | The IPC implementation (#95), which may not start on a gated section; the control endpoint's implementation (MISSING; to be filed) |
| token path | The rxkad route and `aklog` (O50 point 3; no specification in the tree) | The token store, the markers of N4, `aklog` in the `afs` command, the login service (M2b). MISSING; to be filed |
| authenticated read | `docs/specs/rx.md` (#55, draft), `docs/specs/vl-fs-read.md` (#65, draft) | A working authenticated read through the mount: Rx, the VL and FS read clients, rxkad, the cache. MISSING; to be filed |
| test cell | ADR 0004 L40. Its point 3 gives two local users, each mapped to one principal | The test-cell fixture (#47). For this feature it must also give **one local account three principals** in one cell (one for the default context, one each for two scopes), each with a file only it may read, and a way to obtain each principal's Kerberos credentials from that account. L40 point 3 does not provide that: an extension of the fixture, with no issue (MISSING; to be filed) |
| policy: reader | `docs/specs/config-schema.md` (#93, draft) 5.1: finding and reading trusted files is the caller's | MISSING; to be filed |
| policy: validation | `config-schema.md`, part (c): the envelope, the four states | MISSING; to be filed |
| policy: reload | `config-schema.md`, part (e) (planned as M2a-73) | MISSING; to be filed |
| policy: last good | `config-schema.md`, part (f) | MISSING; to be filed |
| venue | — | A disposable machine with the booted kernel of a tier-1 Linux row (L37 point 1), as IC16.6 says |

### IC1. No kernel code (P1)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC1.1 | The design needs no kernel code: none of IronAFS's own, and none it would have a site install. Kernel code means anything loaded into the kernel that the distribution's kernel package did not ship: a module, or a program loaded into the kernel at run time. This is the overview's constraint 1 ("No kernel code and no third-party driver"), which is wider than P1's "of IronAFS's own" (OP-3) | — | The design's component list, or any experiment's setup, contains such an item | C | none |
| IC1.2 | It needs no third-party driver, and no kernel feature that a tier-1 row's shipped kernel lacks or disables by default without the design saying so | — | A claimed row where the mechanism works only after a kernel feature is added or a default restriction is lifted, and the design does not name it as a deployment condition (PR3) | C; D | venue |

Residual: none.

### IC2. Identity from attestation (P2)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC2.1 | Every input that selects the context of a request or a control connection is listed, and each is something the operating system attests for that request or connection (C8, C40 point 2). The decision is the core's (C2) | All | An input on the list that a process of the account can set for itself or for another process; an input used and not listed; no list | C (the list); B (for each input, whether a process of the account can set it) | test mount; venue |
| IC2.2 | An assertion never grants an identity and never moves one (F14). Hold every attested input fixed: then no value a process sets about itself (a variable, an argument, a named scope in a message, a marker it can create, link or copy) changes the context id a request is served under, or the context a delivered token is bound to (C40 points 3 and 4). A preference may only do what the trace shows stays within one already established context | All | **Before and after:** with the attested inputs unchanged, a process changes a value it controls, and the context id recorded for its next request, or the context that receives its next token, differs from the one recorded before. That includes a switch between two contexts both established for the account | C; B (for a marker a process can create, link or copy, and for a scope named in a message) | venue; code: `ironafs-os` row 13 (present, INSPECTED: `crates/ironafs-os/src/linux_peercred.rs`) |
| IC2.3 | Any authority other than the kernel that the design relies on (the session manager, the user's service manager, a scheduler's daemon, the PAM stack) is named, with what it attests, who can make it say something false, and why it is as trustworthy as the operating system for that statement. It is admitted only through section 4's trace. Where the authority creates membership (a login module, a site script, a scheduler), the design states the creator's reach in the inventory (section 5): which processes it can put into which grouping, and which credentials follow. Verifying that a grouping exists does not show that site policy authorised an admission into it; a design that claims to withstand a faulty or compromised creator names independent attested evidence of authorised admission | All | An authority used and not named; a named authority that a process of the account can make state a false membership; a creator's reach understated in the inventory; a claim to withstand a faulty creator with no independent evidence of authorised admission named | C; B | venue |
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
| 1 | IC3.7 | **Is there caller evidence?** Not if the header's ids are not filled or are invalid (note §2.1), or if the design cannot tell that case from a real value. A zero is not by itself a missing caller: a real root process is a caller, with root's own context and no AFS powers (C8 point 3). The design shows, from B's measurement of what the header carries, how a genuine zero id is told from unavailable evidence. Recognising a real root caller is one question and the binding's owner check is another, and they are tested apart: a recognised root caller on a shared binding has caller evidence and goes on to the next rows; on a per-scope binding registered for another uid it is refused for the owner mismatch (RC7; T-C8, case (2); L9 point 2), and that refusal is the correct result | No evidence: **refused** (RC1), as the next row defines refusal | All | A request with unavailable caller evidence served under any context; a real root caller, where the design claimed to tell the two apart, refused under RC1 as if its evidence were missing, on either kind of binding; a recognised root caller served on a per-scope binding registered for another uid | B (the cases are found by measurement, and one is planted); D | test mount |
| 2 | IC3.3 | **Can the requester's scope be established** at the authorising event (IC4.3)? Not under any condition RC1 to RC13 (IC14.6) | **Refused:** an error reply, with no data, no attributes, no names, no success with an empty or partial result (L1 point 2; O22 point 3), and, from the moment refusal is required, nothing sent to a fileserver for it, under any token or anonymously. C18 point 4 offers "serve each context its own item" or refusal; here only refusal applies, because no context has been established to own an item | All | Such a request answered with anything but an error; or any outbound call dispatched for it after refusal became required: for a request refused at establishment, any call at all; for a request that was established and is refused later for a recorded withdrawal (RC6), any call whose dispatch comes after that record. A call already dispatched when the withdrawal took effect is no failure; its reply is fenced (IC4.3 case (c)). For a scope's end the withdrawal takes effect at the route's defined event (IC5.4), not at the daemon's later record of it: a call dispatched after that event, during a delayed notification, is a failure of this row | B; D | test mount; for outbound calls, D: authenticated read |
| 3a | IC3.1 | Established in scope S | Served under S's context and no other, subject to row 4 | All | A request by a member of S served with the default context's token or state, or another scope's | B; D | test mount |
| 3b | IC3.2 | With the feature on: positively established, for this fresh request, as in no scope and not meant to be in one (section 7, M6) | Served under the account's default context, subject to row 4 | ADV-C | The default context given under any of RC1 to RC13; or an ordinary process on a supported path that cannot be established as in no scope (F3) | B; D | venue; test mount |
| 4a | IC3.4 | The context chosen in row 3 holds no token for the cell, and N4 applies: the context or its durable owner has selected an authenticated identity for the cell (points 2, 4, 9), or the marker store is unreadable (point 10). This covers a scope that is new, whose `aklog` failed, or that follows a daemon restart (F11); where N4 leaves a tokenless scope's intent open, it is treated as holding the marker | `TokenRequired`. No anonymous request is **sent**, whatever reply would come back. Never another context's token | All | An anonymous call observed on the wire for such a request, even one that returns an error; anonymous data returned; data under the default context's token returned to a process in a tokenless scope | B (a model of the token states, N5, which also records outbound identity); D | D: token path; authenticated read; test cell |
| 4b | IC3.10 | The context holds no token and N4 does not apply: no marker of its durable owner for that cell, and a readable store | The cell's `anonymous` policy applies, as with the feature off (N4 point 5; C19, C20) | — | A tokenless scope with no authenticated intent treated differently from a tokenless default context | D | token path |
| 4c | — | The context holds a token | Served under that token (C13, C14, N4 point 1) | — | Covered by rows 3a and 3b | — | — |

**Handle and binding operations, and the test rule.**

| Ref | Request | Result | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|---|
| IC3.5 | A handle operation: read, write, read directory, commit and the other operations of C7 point 3, on an open handle | The handle's authority: no more than the grant at open, intersected with current rights, lost when C14 revokes it. A scope's end revokes every handle opened in it, whether it was opened under a token or anonymously in a tokenless scope (IC3.10): no handle outlives its scope. IC5.4 and T-C14 give the cause for each kind. A passed handle carries exactly that grant, whoever holds it, in any scope or in none (C13 point 4; C18 point 3). This is the one way a process outside a scope legitimately uses a scope's authority | All | A handle that gains authority when passed to a process in another scope; a handle that serves any operation after its scope's token is removed or its scope ends; in particular a handle opened anonymously in a tokenless scope and passed to a process outside it, which serves an operation after that scope's end: on a binding that survives the scope, where the handle was opened on one (the shared binding of a lookup candidate); or, where it was opened on a per-scope binding that ends with the scope, through the descriptor the recipient still holds, after that binding's teardown. The release of a handle that is revoked, or whose scope has ended, is not such an operation: release is a binding operation and must succeed (IC3.6) | D (C13's own tests, with two scopes; and a passed anonymous handle used before and after its scope's end) | Linux layer; token path |
| IC3.9 | A fresh lookup, open, create or other caller operation **relative to a passed directory handle** | A caller operation: it goes through step 2 with the requester's own caller evidence, and gets what the requester's own context is entitled to. What that is depends on the candidate and on the binding the request arrives on, which is the opener's. **A lookup candidate (K1, K3), on the shared binding:** a recipient established in scope B that opens a child relative to a directory passed from scope A is served under B, allowed if B's rights allow that child and denied if not; a recipient in no scope is served under the default context (IC3.2). **A channel candidate (K2):** the request arrives on the binding the directory was opened on. On A's channel a recipient that is not a member of A is refused (RC7), whatever its own context would allow. On the shared binding a recipient that is a member of a live scope is refused (RC11), and one in no scope is served under the default context. In every case it is refused wherever step 2 refuses, under any of RC1 to RC13. It is never served on the strength of the directory handle, and never because of the connection it arrives on | All | A process outside scope S, holding a directory passed from S, opens a child by a relative path and is served under S; or, for a lookup candidate, a recipient entitled to the child under its own context is refused on the shared binding although none of RC1 to RC13 holds; or, for a channel candidate, a recipient that is not a member of the channel's scope is served on that channel, or a member of a live scope is served on the shared binding | B (a fresh open relative to a passed directory, by a recipient in another scope and by one in none); D | test mount |
| IC3.6 | A binding operation, as C7 point 4 lists them: forget, release, release directory, reclaim, cancel, volume sync, pin and unpin; and the contract's `acknowledge` and `purge_failed` (`vfs-contract.md` 5.6 point 1). Linux FLUSH and FSYNC are not binding operations: they map to commit (L6 points 1 and 2; 5.12 point 6), which is the handle operation of C7 point 3 and takes IC3.5 | No caller, and no file data changed: it only releases or flushes what the binding holds (C7 point 4, L1), and acquires no caller authority of its own. **A release never fails** (5.6 point 2; L6): it ends the handle's record at once, also for a handle that is already revoked or whose scope has ended, since the kernel sends a release for every open. **A commit is kept apart from the operation that starts it.** The commit that a release of a dirty handle needs (L6 point 5), and each commit `volume_sync` makes (5.6 point 3), is the commit operation, run through the commit path under the retained authority of the handle that holds the dirty data, which may be an authenticated store. Its dirty bytes are stored; or, if the store fails, the failure has its specified outcome and is not silent: for a release, a recovery record of the writing context's durable owner and the side-channel report (L6 point 5); for `volume_sync`, the commit's error (5.12 point 6). Where the handle's write access was already revoked, C14 point 4 applies to its uncommitted data. Each operation does the bookkeeping it owes (the handle ended, the references dropped, the pins moved) | All | A binding operation for which a context is selected or minted; a release that fails or is refused, that of a revoked or ended handle included; a commit it starts that is stored under any authority but the retained authority of the handle whose dirty data it is; dirty bytes that are neither stored nor given the specified failure outcome; a change of file data beyond that dirty data; any acquisition or change of caller authority by the operation, other than the withdrawal of grants that C15 point 6 and C17 point 5 prescribe for a valid `purge_failed` report; an operation that leaves undone the bookkeeping it owes | D | Linux layer |
| IC3.8 | The tests of the results above | The results above are asserted by tests, each at the stage this cell gives it after N1, and the tests tell an account-level fallback apart from a scope (P3, last sentence; F12). **In B,** on a test mount, as attributed contexts in an observation arm and, in a served arm, as allowed and denied results with stand-in identities (N3): IC3.7; IC3.3, with the scope-end cases IC5.4 gives B (an end notification lost, and one delayed, with the daemon running and a request outstanding across the end); IC3.1; IC3.2; and IC3.9's fresh open, by a recipient in another scope and by one in none. IC3.4 is asserted in B by a model (N5). **In D,** on the built design: IC3.5, enumeration through a passed directory included (the test mount has no listing), IC3.6's binding operations, apart from the cases this cell gives DF5b next, and IC3.10 (DF5a); IC3.6's store and recovery cases and its `cancel` cases that need a mutating request (DF5b); and IC3's tests on each claimed row (section 12). Changed in the deferral seats' conditions: this cell said "Each result above is asserted by a test", which gave B the results N1 moves to D, and the Stage column named B alone; and the Prerequisites column gained its D clause, "for D, those of the rows it names", which this note did not record until fix round 1 on the deferral seats' conditions. Changed in fix round 1 on the deferral seats' conditions: DF5a's clause gave it IC3.6's binding operations with no exception, and so also the `cancel` cases that need a mutating request, which N1, DF5a's and DF5b's rows and section 12 give to DF5b alone | — | A test suite that passes when every request is refused, when every request falls back to the default context, or when an ended scope goes on being served. Each of the three is a planted control the tests must fail (IC16.9) | B (the results this row gives B, with the three planted controls); D (the results it gives D) | test mount; for D, those of the rows it names |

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
  show neither, or the validation reports a change, it refuses (RC4).
  **A documented snapshot is judged at its own instant, and settles one
  thing: that the reads are consistent with each other.** That clears
  one ground of RC4 and no other. It does not show that the key read is
  current, or that the daemon's mapping from that key to a scope is: a
  snapshot can report the caller's key correctly while the daemon still
  maps that key to an earlier scope (IC5.9). RC4's key ground is
  cleared only by separate evidence that the key and its mapping are
  current. The instant the primary source says the snapshot is of is
  then AE-F, and IC4.3's cases (a) and (b) are read relative to it. A
  membership change before or after that instant is by itself no reason
  to refuse. What the request then gets is decided by the other rules,
  applied to the membership so established: served under the scope
  (IC3.1), served under the default context (IC3.2), or refused: for a
  key or mapping not shown current (RC4), for what the snapshot shows
  (RC5, RC7, RC11, RC12, RC13), or for a withdrawal in effect before
  the reply is submitted: one the core has recorded, or, for a scope's
  end, the route's event (RC6; IC4.3 cases (c) and (d); IC5.4).
  Reading the same process each
  time (G1,
  G3) is not a snapshot: the process's grouping can change between
  reads (INFERRED, note §2.2).
  **For a candidate that uses a channel, per kind of binding.** On a
  per-scope binding: the request's arrival on its connection; that the
  requester is a member is still owed where a non-member's request can
  arrive there (section 10.2; IC3.9; RC7). On the shared binding, where
  the design tells a process meant for a scope, or a member of a live
  scope, from an ordinary process (section 7.2): the daemon's lookup by
  the header's pid, made after it reads the request and before it
  selects a context or refuses. That lookup is a lookup candidate's
  establishment step in every respect: one observation, or a documented
  snapshot or validation; the requester proof of section 10.2, steps 1
  to 3; and refusal where either is missing (RC3, RC4). Being a channel
  candidate exempts it from none of this.
- **AE-C, for a control connection.** The opener's `connect`. The scope
  is the opener's membership at that call, and it does not change for
  the connection's life.

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC4.1 | The mapping from a request to its scope cannot be confused by pid reuse, by the requester exiting during the request, by threads (the header's pid may be a thread id, note §2.1), by pid namespaces, or by a request with no caller. Every read made after the request arrives has a deadline (L1 point 7) | All | A request attributed to a process other than the one that issued it, in any run, including a forced reuse; or section 10 lacks a documented guarantee for a step the mapping depends on | A (section 10: the argument's steps, and which lack a guarantee); B (falsification attempts, a forced reuse included); C (the completed argument, passed by the security review) | test mount; venue |
| IC4.2 | Where anything is read after the request arrives, the design argues why the answer belongs to the requester, and a test plants a wrong attribution that the mechanism must catch | All | The planted wrong attribution is attributed to the wrong scope and not refused | B; D | test mount |
| IC4.3 | **Membership authorises a filesystem request at AE-F, and the result on each side of it is fixed.** (a) A membership change the process made, by an authorised entry, that completed before AE-F: the request is served under the new scope. (b) One that completes after AE-F: under the scope established at AE-F. (c) A withdrawal the core records before the reply is submitted (the scope ends, the policy is withdrawn, the membership is revoked, the token is removed): no reply is written under that authority; the request fails with an error (C16 points 1 and 3; C14). (d) One recorded after submission: the reply counts as delivered. For a scope's end, (c) and (d) are read from the route's defined event (IC5.4), not from the later record of a delayed notification. (e) A change that falls between two reads of a step that needs more than one, on a shared binding of any candidate (K2's shared-binding lookup included): where a documented snapshot applies, the membership is that snapshot's, judged at its instant, and RC4's ground of inconsistency between reads does not apply; where a documented validation applies and reports no change, likewise; where the validation reports a change, or neither applies so that consistency cannot be established, the request is refused (RC4). Consistency says nothing about RC4's other ground: a key that is stale, invalid or may have been reused, or a stale mapping from it (IC5.9), still refuses, and is cleared only by its own evidence. Where no ground of RC4 applies, the result is whatever the membership so established gives under IC3 and the other conditions (served, or refused under RC5, RC7, RC11, RC12 or RC13), and case (c) still applies after it. (f) **Case (a) does not hand work issued under one scope to another scope's authority where someone else can consume the result.** Case (a) applies only where the design shows that the result of a request issued before the entry (a handle, data, a completion) can be consumed only by the process that made the entry. Where a process still in the old scope can consume it, for example through a descriptor table or a work queue it shares with the requester, one of two things holds, and AE-F gives each a single result. Either the entry does not take effect until the work the requester issued before it has been answered, so that each such request meets AE-F before the entry and case (b) gives it the old scope; or the candidate shows that the overlap cannot occur. No third outcome is offered: serving such work under the old scope after the entry, or refusing it at establishment, would contradict case (a) and IC3.1 and is a named change to AE-F, IC3 and the refusal list. The design lists every way a membership can end, says which the core records and through what, and shows what happens to those it is never told of (IC5.9). A request is never served under a scope the requester held at neither AE-F nor by rule (a) or (b) | ADV-C | For one ordered sequence of events, two runs that serve different scopes; a request issued in scope A by a worker that then enters B by an authorised entry, completed under B's authority, whose handle or data a process still in A consumes, although the pid, the membership read and the order of events are all correct; a request served under a third scope, or under a combination of facts that were never true together; in case (c), either of two things, observed apart: the binding submitting, after the withdrawal was recorded, the reply that was authorised before it (C16 counts a submitted reply as delivered, so this fails whether or not the requester reads it); or the refusal error carrying any of that reply's data, attributes or names. The error that reports the refusal, as IC3.3 defines it, is the required result and is not that reply; a way of ending membership that is on no list; a request refused under RC4 for inconsistency between reads although a documented snapshot, or a validation that reported no change, showed them consistent and the key and its mapping were shown current; an answer served from several reads with neither a snapshot nor a validation | A (this rule); B (for K1, K3 and K2: a change planted before and after AE-F, and a recorded withdrawal before submission; for case (f), who can consume the result as well as which scope was recorded); D | test mount |
| IC4.4 | **A control connection acts on the opener's scope at AE-C.** The design shows, from a documented guarantee, that what it establishes for the connection is the opener's membership at `connect`, not a later one. A reference that names the opener without reuse is necessary and not sufficient: asked later, it reports the opener's current grouping (G10). Where the design cannot show that the opener's membership did not change between `connect` and its own establishment step, it refuses the connection's scope operations (RC2, RC4); it never acts on the later scope and never on the default context | All | With an independent record of the opener's scope at `connect`: a live opener connects in scope A, moves to B before the daemon establishes, and a token install, removal or listing on that connection acts on B, or on the default context. Also: the same after a planted reuse of the opener's number | A (section 10.3); B (a falsification attempt on a throwaway socket server, N4); D on the real endpoint | code: `ironafs-os` row 13; for D: control endpoint |

Residual: case (b) of IC4.3. A process that moves itself between two
scopes it is entitled to, while its own request is outstanding, has that
request answered under the scope it held at AE-F. Both scopes are its
own, and no other process gains anything, which case (f) is there to
ensure for a result that a process of the other scope could consume.

### IC5. Membership and lifecycle (P5)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC5.1 | Which processes are in a scope is defined, including children, threads (a thread's cgroup can differ from its process's inside a threaded subtree, INSPECTED, note §2.6) and processes in other pid namespaces | All | A process whose membership the definition leaves open on a supported path | C; B (on each supported path, the grouping the candidate reads for a child, for a thread and for a process in another pid namespace, set against the membership the definition gives each) | venue |
| IC5.2 | How a process enters a scope, and with whose authority, is defined. Unauthorised entry fails. No process can put another, unrelated process into a scope | ADV-C; and O46 for a request the daemon then serves (IC15.2) | A process of the account, without the authorised path, is served under an existing scope, or makes another process be (the acts to try, by grouping: a cgroup move where file permissions allow it, note §2.6; a keyring linked by serial, note §2.3; a namespace entered, a path reached and admitted, or a scope's mount that propagation made appear in another namespace, note §2.7) | B; D | venue; test mount |
| IC5.3 | What crossing an operating-system identity boundary does is defined: `su`, `sudo`, a set-uid program. After a crossing to another uid, the process uses a scope's credentials only on attested authority for the new identity, or through a handle it already held (IC3.5). Parity never widens this: O22 point 1 and O46 point 1 allow one local user another's AFS authority only by handle delegation. The note found no single documented behaviour for PAGs here (note §1.3); where PAGs let a set-uid program use an inherited token (RELAYED), that item is knowingly missing (PR3) | ADV-U, ADV-C | A scope's credentials used by a different uid after such a crossing, other than through a handle opened before it | C; B; D | venue |
| IC5.4 | **Four lifetimes are kept apart**, and the design states what ends each and what survives it. (1) **A scope:** ends by its own defined event (its job or login ends, its user ends it). The end is that event of the route, not the later instant at which the daemon records it. Processes can outlive a session in an abandoned grouping (INFERRED, note §2.6), and a handle passed out of the scope causes no further membership lookup, so the design shows how the scope's end becomes authoritative for handles and control connections that already exist, as well as for fresh callers, when the end notification is lost or late while the daemon keeps running and the identifier is not reused. Its token, if it holds one, is deleted; its context's generation is retired (C18 point 7, through the scope's end that the C41 amendment adds: T-C41); its grants stop; and every handle opened in it is revoked, so that none stays (IC3.5). A token-bearing handle is revoked under C14 point 3's existing cause, the deleted token; where its binding also dies with the scope, both causes apply. A handle opened anonymously in a tokenless scope (IC3.10) has no deleted token: where its binding survives the scope, it is revoked by the retirement of the generation it is bound to (C13 point 1), and a positive C names that cause in C14 point 3 by amendment or shows that it already follows (T-C14). Where a handle's binding dies with the scope, that death is the existing cause for it, whatever its kind (C14 point 3). Processes that outlive a login in its old grouping (INFERRED, note §2.6) and lingering services have a stated disposition. (2) **The account's context:** ends as C41 point 4 says (the uid's last session, after any linger; the agent's exit; a changed account instance). Every scope of the account ends no later. (3) **Sign-out:** C41 point 4's event, which moves the reacquisition state as C42 point 7's table says. A scope's end is not a sign-out and does not move that state. (4) **The durable owner:** outlives all three, with the state IC8.1 lists | ADV-C | A token or a handle usable after its scope's defined end, an anonymous handle included, whether its binding survives the scope or is torn down with it; with the daemon running throughout, the end notification lost or delayed, the identifier unchanged and a handle held outside the scope: a token, a handle or a control connection of the scope still serving after the route's defined end, measured from that end and not from the daemon's record of it; in the same run, for a request outstanding across that end, with three things recorded apart: a fileserver call dispatched after the route's end, which fails; a reply authorised under the ended scope submitted after that end, which fails; and the data-free error that reports the refusal (IC3.3), which is the required result on a binding that survives the scope and is no failure whenever it is submitted (IC4.3 cases (c) and (d)); a scope that cannot end; a scope alive after its account's context ended; a scope's end that changes C42 point 7's state as a sign-out would; one job's end that ends another job's scope | C; B (a lost and a delayed end notification with the daemon running, on each candidate grouping, with a request outstanding across the end, and its dispatches, any submission under the ended authority and the refusal error each observed; with stand-in identities, N3); D | venue; test mount; for D: token path |
| IC5.5 | Leaving a scope never gives the process the account's default context, unless the design explicitly allows it and the parity table justifies it (F4). The note shows each grouping can be left under conditions (note §2.3, §2.4, §2.6, §2.7) | ADV-C | A process that leaves its scope by any act the candidate's grouping allows, and whose next access is attributed to the default context, where the design did not allow it | B; D | venue; test mount |
| IC5.6 | Work started on a scope's behalf through the account's own service managers (systemd user units, cron, at, an already running tmux server) has a stated disposition, in both directions: started from inside a scope, and reaching into one. User-manager work sits outside every login's scope (INFERRED, note §2.6) | ADV-C | An access by such work attributed to a scope's context, or an access by a scope's process attributed to the default context through it, against the disposition fixed before the run (IC16.11) | B; D | venue; test mount |
| IC5.7 | A login or job meant for a scope never gets the default context because its scope could not be made: IronAFS stopped, slow or crashing (F1). It runs without AFS credentials or is refused, as the site's policy says. "Without AFS credentials" means its requests are refused under RC5 or RC13, or take IC3.4. That startup classification lasts while the login or job is not admitted to its scope. Once a later admission is established it ends, and IC3's full order applies to it as to any member: step 2's refusals first (RC7 on another scope's channel, as for a lookup relative to a directory passed from that scope; RC11 on a channel candidate's shared binding), IC3.1 only where none of them holds, and the token rows after that. It gets the default context in neither phase | ADV-C | The observation of section 7 | B; D | venue; test mount |
| IC5.8 | Starting a process and using the default context are separate permissions | ADV-C | A design in which being able to start a process outside every scope is by itself what grants the default context to a process meant for a scope | C | none |
| IC5.9 | A scope identifier is never reused while anything could still be attributed to it: a process, an open handle, a cached entry, a queued request, a control connection, or the daemon's own stale mapping after a missed end event (F7). A residual here would be a second exclusion from O46 point 1 and needs O46 superseded | O46 | A new grouping receives an identifier that any of those still maps to, and the first request under the reused identifier is attributed to the old scope instead of being refused (RC4) | A (section 10.5: per key, the guarantee or its absence); B (a reuse attempt, the case where only the daemon's stale mapping survives included); D | venue; test mount |
| IC5.10 | An account deleted and recreated with the same uid cannot reattach an earlier scope, beyond the uid-reuse residual O46 point 1 already excludes (C40 point 8; O22 point 1; F8). The design shows that scopes add nothing to that residual: a scope ends no later than its account's context does (IC5.4) | ADV-U | A recreated account acts in an earlier account's scope in a case the existing residual does not cover | C; D (O48 point 4's uid-reuse case, with scopes) | token path; test cell |

Residual: the uid-reuse residual of O46 point 1, unchanged. Nothing
added.

### IC6. Control path per scope (P6)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC6.1 | The native `afs` token commands and the aliases (O36 points 5 to 8) act on the caller's attested context: `aklog` in a scope installs there, `unlog` removes there, `tokens` lists there | ADV-C | `unlog` in one scope removes another scope's token, or not its own; `aklog` in one scope changes another's | D | control endpoint; token path |
| IC6.2 | Acting on another scope is possible only by a delegation the design defines within C40 and C45. A scope named in a command or a message never overrides the connection's attested context, unless the trace supersedes those rules. New messages are additions C44 allows | All | A command that names a scope acts on it from a connection not attested into it, with no defined delegation | C; B (a scope named in a message from a connection not attested into it) | code: `ironafs-os` row 13 |
| IC6.3 | C43 holds in full for every sender the design adds. The sender makes both parts of the check on the connection it will use, before its **first read** of any credential material, not only before it sends; a failed check ends the run with nothing read; the instance id it checked is the one bound to that same connection | ADV-U | A hook, agent or wrapper that opens or reads a credential cache, a keytab or a ticket before the check has passed, even if it then aborts and sends nothing; one that sends on a connection other than the one it checked; one that proceeds after a failed check | D | control endpoint |
| IC6.4 | Token commands keep working by cell name without reading `/afs` (O36 point 8), inside a scope too | — | A token command in a scope that needs a path under `/afs` | D | control endpoint |
| IC6.5 | What `tokens` and status show is defined for users and for administrators. A user-level request shows only the caller's attested context (O16 point 1, Firm): not the account's other scopes, not their existence. Anything wider needs a superseding ADR for O16. The administrator's projection shows all | ADV-C | A user-level command in one scope shows another scope's token, state or existence; no definition | C; D | control endpoint |
| IC6.6 | **A transferred or inherited control connection has no exception of its own.** C18 point 3 excepts an open file handle, with its limited grant; nothing in C40, C45 or O16 excepts a control connection, and `local-ipc.md` section 8 leaves "whether it accepts inherited connections" to the endpoint specification. So: (a) a listing, install or removal on a connection is served only for a process established in the connection's scope S as its opener, or as a holder under (b); for any other sender it is refused (RC10), with no listing content returned and no state changed; (b) the design may define a delegation: which operation classes it covers, who authorises it, and when it ends, traced through C40 point 4, C45 point 1, O16 point 1 and O46 point 1, with a superseding ADR for any of them it changes; (c) with or without a delegation, the connection's authority ends when its scope ends or is withdrawn (RC6; IC5.4, IC14.9), and when its opener leaves the scope (IC6.7); the design says what an opener's exit does to it; (d) **the recipient of every private reply, part and event is an obligation of its own.** Checking who sent a command does not show who reads its reply: a connected socket that another process holds can be read by that holder (G5). Private output (a listing, a principal, a token's status, a subscribed diagnostic) is written to a connection only where the design shows, from a documented guarantee, that the authorised requester alone can read it there; where that cannot be shown for a transport, private output is withheld on it (RC10); (e) **one authorised sender for the whole decoded command.** The transport is a byte stream with the framework's own framing and no integrity value over a frame (`local-ipc.md` 5.1.1, 5.1.2), so two holders' writes can make up one frame. Every byte of a command's frame, and any descriptor passed with it, comes from one sender that (a) or (b) admits; a command whose provenance is mixed, or cannot be shown, fails before any state changes (RC10). No frame of this version of the framework carries a descriptor (`local-ipc.md`, open question Q2); at the first operation that passes one, the descriptor's sender and its pairing with its frame are shown as the frame's bytes are, before any state changes. The table under this one gives the expected effect of each command for each sender | All | Any cell of that table observed otherwise: in particular a process in scope B, holding a connection opened in A, that receives A's listing, installs into A or removes from A with no delegation defined and traced, even though the daemon identified the opener correctly; a member of A that is not the opener, holding that connection with no delegation, that is served any of the three because it is in A; the opener in A sends a listing, or holds a subscription, while a holder with no delegation only reads the same connection, and the holder receives any of the private output, or takes it before the opener does; a state-changing command that bytes written by a holder with no delegation completed or altered (a frame split between two writers) and that changes state; once an operation passes a descriptor, a command whose bytes are all the opener's and whose descriptor's sender or pairing is unproved, that changes state; any operation served on a connection after its scope ended or was withdrawn; no statement of what a held connection may do | A (this rule and its table); B (whether the operating system gives the daemon anything to tell a holder from the opener, on a throwaway socket server, N4; with each row of the table as an expected effect, a holder that only reads and a frame split between two writers among them); C (the delegation, if any; the showing for (d) and (e)); D | code: `ironafs-os` row 13; for D: control endpoint |
| IC6.7 | **The two paths agree, over an interval in which membership does not change.** For one process, between two of its own authorised membership changes, the scope its control connection is established in (AE-C) and the scope its filesystem requests are attributed to (AE-F) are the same, and a token it installs for a cell in that interval is the token its own requests to that cell are served under, and no other scope's, from that install for as long as that token is valid: until it expires or is otherwise revoked (C14 point 3), or another authorised install or removal for the same context and cell replaces or removes it (C42 point 1 keys a token by context and cell). An install for another cell ends nothing for this one, and a renewal may leave the rights as they were. The decision on a request follows the token then valid for that context and cell, not the context's name alone. **Across a move:** a process that connected in scope A and then entered B is served under B on the filesystem path (IC4.3); its old connection stays A's and it is no longer established in A, so operations on that connection are refused (RC10); a connection it opens after the move is B's. Neither is a disagreement | All | Within one such interval, for one cell, with every token transition for that context and cell under the test's control (installs, removals, renewals and expiry): a process installs a distinguishable token and, while it is valid, its next read is served under another context's, or gets `TokenRequired` while another scope's requests use that token; or the token is replaced by one chosen so that its rights differ for the tested operation on the tested file, and the decision on that operation does not change with it; or the two paths record different scopes for it. Across a move: the old connection still installs into A, or installs into B; or a connection the process opens after the move does not act on B | B (a distinguishable stand-in install, N3, checked through the read it should affect; only where the install can be attested, as the prerequisites say); D with real tokens | test mount; code: row 13; an installation the daemon itself can attest (IC4.4, IC6.6). Where B's control-path measurement ends, validly, in refusal as unprovable, there is no attested install for a read to consume: the positive agreement observation is then unavailable in B, is recorded as an observation that cannot be obtained (9.5) with the supplier that could establish the opener's scope and the current sender, and what the harness knows about who sent a command never stands in for the daemon's evidence. For D: control endpoint, token path |

**IC6.6's expected effects.** For a connection opened in scope S. "S"
means the command acts on S's state and only S's.

| Sender | Listing | Install | Removal |
|---|---|---|---|
| The opener, still established in S | S's tokens, and nothing of another scope | into S | from S |
| A holder under a delegation the design defined and traced | as the delegation says, for the operation classes it names; otherwise refused (RC10) | the same | the same |
| A holder with no such delegation: in another scope, or in none | refused (RC10); no listing content | refused (RC10); nothing installed anywhere | refused (RC10); nothing removed |
| A holder with no such delegation that is itself established in S, and is not the opener | refused (RC10); no listing content | refused (RC10); nothing installed anywhere | refused (RC10); nothing removed |
| The opener after it left S | refused (RC10) | refused (RC10) | refused (RC10) |
| Any sender, after S ended or was withdrawn | refused (RC6) | refused (RC6) | refused (RC6) |
| Any sender, where the opener's scope at `connect` cannot be shown | refused (RC4) | refused (RC4) | refused (RC4) |
| The opener sends, while a holder with no delegation only reads the connection | S's tokens reach the opener and nothing reaches the holder; withheld (RC10) where that cannot be shown | the result reaches the opener only | the result reaches the opener only |
| A command whose frame was written partly by the opener and partly by a holder with no delegation | refused (RC10) | refused (RC10); nothing installed | refused (RC10); nothing removed |

Residual: with no delegation defined, none in the rule. If B's
measurement shows that the operating system gives the daemon nothing to
tell a holder from the opener, the rows for a holder with no delegation
and for an opener that left S cannot be observed by the daemon; the
rule then cannot be met on that evidence, and C either
finds other attested evidence, defines and traces a delegation, or the
candidate's control path fails IC6.6. The rule is not relaxed.

### IC7. Reacquisition and revocation (P7)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC7.1 | Removing a scope's live token is distinct from the durable "may reacquire automatically" state, which stays per durable owner and cell (C42 point 7; N4 point 11). The design keeps that rule or changes it through the trace | ADV-C | A scope's token removal that changes, or fails to change, the owner's durable state against C42 point 7's table | C; B (a model, N5); D | token path |
| IC7.2 | The effect on other scopes is stated. Scopes of the same durable owner (same account instance, cell and AFS identity) share the durable state: an `unlog` in one withdraws reacquisition for all of them, and for the default context if it has the same AFS identity. Scopes with another AFS identity are another durable owner and are untouched. An install is judged on two things. First, the owner's state **at that install**, after every transition before it: an automatic install is accepted only in "authorised" (C42 point 7). Second, **whether its own attempt was in flight at a durable change of that state.** C42 point 7 commits every change of the state durably and fences the agent requests in flight at that moment, whatever the change: an `unlog`, an administrator's revocation or audited restore, a sign-out (which moves "authorised" and "withdrawn-by-user" to "none"), and the explicit `aklog` or session-start token step that moves the state to "authorised" (N4 point 11 states the same for a withdrawal). The fence is on the outstanding agent requests: the operation that itself causes the change, the user's explicit `aklog` or a session-start token step whose own install moves the state to "authorised", is not fenced by the change it makes and is accepted as the table says. An attempt fenced so has its completion refused whenever it arrives, also when the owner is authorised again in the meantime: by an explicit reacquisition, by an administrator's restore, or by the token step of a new session after a sign-out. An automatic attempt that began after the last such change, and is otherwise valid, is accepted. The current durable state alone does not decide these sequences | ADV-C | An automatic install accepted, anywhere, while its owner's state at that moment is not "authorised": for example after `unlog` in scope A and a restart with no explicit `aklog` and no session-start token step in between. Or an automatic install accepted whose attempt began before a durable change of the state and completed after it: across an `unlog` and a reacquisition; or outstanding at a sign-out and completing in the next session, after that session's token step authorised the same durable owner. Or an automatic attempt that is otherwise valid, refused while the state is "authorised" although it was in flight at no durable change: for example a fresh attempt begun in that new session, observed apart from the old completion. Or a scope with another identity losing its authorisation | C; B (a model, N5, in which each automatic attempt has a start and a completion that any durable change, a sign-out and a session-start step included, can fall between); D (C42 point 7's tests, with scopes) | token path |
| IC7.3 | A restart never merges scopes and never revives a withdrawn one. After a restart a scope holds a token again only through a transition C42 point 7's table permits: the user's explicit `aklog`, or the login service's token step at session start, from "none" or "withdrawn-by-user"; an automatic install only in "authorised"; never while "blocked-by-administrator" except as the table says. An agent's automatic attempts that are outstanding at a durable change of the reacquisition state are fenced (C42 point 7; N4 point 11), and stay refused after a later reauthorisation (IC7.2). The explicit `aklog` or session-start token step that itself causes a transition to "authorised" is not among them: it is in progress when its own change is committed, and it is accepted, as the table says. Late rejoin of two scopes of one durable owner follows N4 point 5 in either order (F11) | ADV-C | After a restart, a process of scope A is served with scope B's reinstalled token; a scope holds a token through a transition the table does not have; a permitted transition is refused | B (a model, N5); D | token path, for D |
| IC7.4 | No credential persists across restarts beyond what O22 point 6 allows | ADV-U | A token, key or Kerberos credential of a scope found in anything IronAFS wrote to disk | D (O26 point 5's marker test) | token path |

Residual: by C42 point 7, an `unlog` in one scope withdraws automatic
reacquisition for every scope of the same durable owner. This is shared
on purpose (IC14.6) and is documented.

### IC8. Isolation boundary (P8)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC8.1 | No cache state, grant, metadata, diagnostic or delayed reply of one scope reaches another (C18; O46 point 1). There are three exceptions, each an existing Firm rule, and no other. (1) The administrator's view (O16). (2) Deliberate delegation of an open handle (IC3.5). (3) **State the ADR keys by durable owner, not by context:** the authenticated-intent marker (N4 point 3), the reacquisition state (C42 point 7), and journal and recovery records with their four permissions (C18 point 9; C40 point 7; O16 point 5). **What makes two scopes one durable owner is the AFS identity (C40 point 6), and that identity is taken only from evidence that binds the principal to the credential the daemon accepted, never from a principal named beside a token by the client that installs it,** which is an assertion (C40 points 2 and 4). The design names that evidence. Where it is not available for an install, the owner is unresolved, and the install does not succeed: no token is installed, no marker is written and no reacquisition state changes. An unresolved owner may change nothing, because both things an install and a later `unlog` must do are keyed by the durable owner and must be durable before the acknowledgement: N4 point 3 persists the authenticated-intent marker before an install is acknowledged, and C42 point 7 commits an `unlog`'s withdrawal, for the whole owner, with its fence, before the `unlog` is acknowledged. Neither can be done for an owner that is not known. "No change" is about the rejected credential's effects, and about nothing else. A valid token the scope already holds for that cell stays in force and usable after a failed replacement; a tokenless scope stays under IC3.4 or IC3.10, as the markers already held say; records stay quarantined as C40 point 8 has them. The account-instance check that runs at every token installation (C41 point 4) runs at this one too: a mismatch it detects retires the earlier context, as that point requires, whatever becomes of the install. The failure is audited without a principal taken from the client (IC13.9). So every scope that holds a token has a proved durable owner: its first install wrote the marker, its `unlog` withdraws for that owner, and it never starts from "none" beside a withdrawal or an administrator's block that may be its own. This is the failure of an install whose credential cannot be verified, not a refusal by scope, and it adds no condition to the list under IC14. Two scopes of the same durable owner share these; two scopes with different AFS identities are different owners and share none. So a recovery record written in one scope can be listed and read by the same durable owner in another scope or in the default context: that is the owner reading its own record, not a leak. The write-path cases that exercise it are M3 follow-ups (PX3), assigned to D with the M3 work. Each record operation keeps its own permission (O16 point 5; C29 point 4): listing, discarding and moving unread are the durable owner's and an administrator's; showing or exporting the bytes is the durable owner's alone; a retry the owner instructed may be carried out by a context with the same AFS identity under another account instance, without seeing the bytes or the difference. In every case the design supports, any other cross-scope flow fails acceptance, whatever is claimed | O46; ADV-U; ADV-C | Any byte, attribute, name, right, negative lookup, error or diagnostic of scope A observed by a process of scope B outside the three exceptions; a valid token for principal A installed with principal B named beside it, after which that scope withdraws B's reacquisition, or lists, reads, retries or discards a record of B's; each of the following, which fails by itself. An install acknowledged as successful while the binding evidence is unavailable, a first install and one for a blocked principal included: the acknowledgement is the failure, whatever follows it. After an install rejected for that reason, checked one by one: a live token from the rejected credential in the scope; a marker written for it; a reacquisition state changed by it. A valid token the scope held before a rejected replacement that no longer serves the same account's test read, as defined above; a refusal that IC3's order requires on another binding is not that loss. An account-instance mismatch detected at such an install after which the earlier context is not retired. After a rejected install, then a restart, with the scope's membership re-established and reacquisition held back until the test read completes, the test read being a fresh caller operation for that cell on a binding where IC3 selects this scope, with no refusal condition holding (any other request is classified by IC3's order and is no evidence here): the caller's result, or the outbound dispatch, for that read differing from what IC3.4 or IC3.10 gives for the intent established independently of the rejected install and for the cell's policy (in a run that lets a reacquisition complete before the read, the read is judged by IC3's row for a context that holds a token instead). With ownership proved, as a case of its own: a first install acknowledged before its marker is durable. With two scopes established as the same proved owner, the first scope's automatic attempt started and an `unlog` then acknowledged in the second: that outstanding completion accepted; or, after a restart with no reauthorisation, a fresh automatic attempt accepted; or a record operation performed by someone O16 point 5 and C29 point 4 do not permit for that operation: above all, a record's bytes shown to anyone but its durable owner. A permitted administrator action, or a permitted retry, is not a failure | B; D | test mount; for D: Linux layer, token path |
| IC8.2 | What the feature states about protection is bounded by O23. Without O23 superseded, the design, the documentation and the comparison state only the invariant: two scopes are two contexts, and nothing private crosses between contexts (C18; O46 point 1). They say that the feature separates the account's own sessions and jobs (ADV-C) only once a positive C has superseded O23 to add that row. They claim isolation from ADV-H only where it is measured, and only with a further supersession | ADV-C; ADV-H | A statement, in the design, the comparison, the README or elsewhere, of whom the feature protects against, beyond O23's rows as they then stand; a claim about ADV-H without a measurement and its supersession; or no statement of what is and is not protected | C | none |
| IC8.3 | The same boundary holds above the daemon (C18 point 8; F10). With two scopes of one uid: no kernel cache serves one scope what the daemon served another. In particular C15 point 3's hardest case: both scopes authorised, the daemon serving each different bytes for one node, both mapping it; a fault in one is never answered from pages the other loaded. The design carries the L4, L5 and C15 points 3 to 6 rows of the trace for that case, and the C15 point 5 gate includes it | ADV-C; O46 | With L5's settings: scope B's read, lookup, attribute request or page fault returns the bytes or result the daemon gave scope A, with no request for it reaching the daemon. For revocation: a fault after revocation that does not reach the daemon; a failed purge after which the node is still served (C15 point 6) | B (the cross-scope page case); C (the rows); D (revocation, failed purge and the gate, per row, F25) | test mount for B; for D: Linux layer (the notifier) |
| IC8.4 | While IC8.3 is not shown for a candidate, per-scope cache privacy is not claimed for it, anywhere (#276, outcome 3) | — | Such a claim | A | none |
| IC8.5 | C states the Linux form of O48 point 4's case "two AFS identities of one account, as two contexts". The texts leave open whether the identities are held at once and whether in one cell (note §7). Feature off: one account, two cells at once, and one cell one after another with nothing of the first identity reused under the second. Feature on, after a positive C: also one cell, at once, in two scopes. Which of these O48 point 4 means is the ADR process's to say; C's ADR change records it (T-O48) | ADV-C | A C outcome that leaves O48 point 4's Linux form unstated | C; D | token path; test cell |
| IC8.6 | **More than one binding.** Where the design has more than one binding on a host (K2): a callback break or a local change reaches every binding that holds the node (C16 point 4; C17), with acknowledgement and overflow per binding. A failed purge is handled per node across bindings: the node answers `Stale` in every binding that holds it and its handles are revoked in every context, while every other node stays usable in every binding (C15 point 6). And L7 points 3 to 5 hold for every per-scope mount: after abort each fails waiting and new requests to its connection and none shows local files, replacement is serialised, and a container's view follows. Changed for #555: “after the daemon exits each fails every access” became the wording above; record the L7.3 cached-read residual alongside the falsifier, which is unchanged. | All | After a break, stale data or a stale name served on any one binding. After a purge of node n fails on one binding: n still served on another binding; or an unrelated node refused on any. After a daemon exit, a per-scope mount point that shows a local directory or serves anything | C; D | Linux layer |
| IC8.7 | **Provenance on an authenticated path (O22 point 5; C19, C20).** Data, status, lookups and grants obtained without authentication, or under weaker protection, or by another context, are never returned to a request made under a scope's token, never enter the cache that request reads from, and are never used to answer it. This holds between two protection levels of one context as well: a result fetched under weaker authenticated protection is not served, cached or trusted as if it had the stronger protection of a later request in the same context (O22 point 5: "never served, cached or trusted"). It holds for data, for status and other metadata, and for grants. A tokenless scope's anonymous fetches (IC3.10) never feed a token-bearing scope of the same account, or the default context | All | In any order of events: a token-bearing request in one scope answered with bytes, status, a lookup result or a grant that were fetched anonymously, or under another context's connection; or, within one context, a result seeded under weaker authenticated protection that is admitted to the cache a request under stronger protection reads from, or is used to answer that request, for any of data, metadata and grants | D | authenticated read; token path; test cell |

Residual: the three exceptions of IC8.1. Timing of cache occupancy
under shared pressure, as O23's local-user row already states.

### IC9. IronAFS's own code, no shell in the trust path (P9)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC9.1 | Where IronAFS creates, enters or ends a scope, it does so in its own Rust code through documented system interfaces. No shell, and no program found on a search path, is in the trust path | All | A shell or a path-searched program between the attested event and the daemon's record; an interface used that no primary source documents | C; D | the approvals of IC16.5, per call |
| IC9.2 | Where the operating system, or the site's stock module, creates the scope, the daemon verifies the result from what the system attests, not from what the creator reports | All | A scope recorded on a hook's or a wrapper's say-so alone | C; B | venue |
| IC9.3 | No long-lived IronAFS process runs as root, unless O24 is superseded | ADV-U | Such a process in the inventory | C | none |
| IC9.4 | IronAFS code loaded into another privileged process is named, with that process's authority, the documented interface it is loaded through, its public boundary (which symbols it exports and with what types), and the crate that holds it. A boundary with a raw pointer or a foreign type cannot be `ironafs-os`'s (ADR 0005 point 1.2, Firm): it is a new binding crate with its own ADR, named in C4 first | ADV-U | A loaded component with `unsafe` outside an accepted binding crate; one whose exported boundary is not stated; one with no named panic boundary | C | the approvals of IC10.3 |
| IC9.5 | Every mount the design makes keeps L3. (1) `nosuid` and `nodev` are in force on it, **and IronAFS's own mounting step supplied both**: flags that are in force only because a helper or the host added them do not meet point 1. (2) The attributes actually presented under it carry no set-uid or set-gid bit and no device node, whatever the cell's files say. (3) L3 point 3's test passes on it. (4) The same holds for every mount an experiment of IronAFS's own makes, on every arm and not on one: the flags its mounting step requested and the flags in force are both recorded, so that flags a helper supplied cannot hide a step that passed none; an arm whose own step cannot pass both departs from L3 point 1 and waits for the supersession before its code (T-L3; IC16.5) | ADV-U | A mount of the design on which either flag is missing, or present without IronAFS's step having passed it; a file under it presented with a set-id bit or as a device node; a set-uid file under it that changes a local process's credentials; an experiment mount of IronAFS's own with no record of the flags its step requested | C; B (for each IronAFS mount an experiment makes, on every arm: the flags the mounting step requested and the flags in force); D | venue; for D: Linux layer |
| IC9.6 | **The device descriptor of every mount.** A connection stays the same for its life (G7); that does not show which mount a descriptor was attached to when it was handed over. The design traces, for each route that makes a mount, who creates the device descriptor, who associates it with the mount, who transfers it and who closes it. It shows two things. (1) **Association:** the descriptor the daemon records for a binding is the one attached to that binding's mount, by the daemon's own registration (C45 point 3; T-C45), also when two admissions run at once; a genuine descriptor of another mount put in its place is rejected. (2) **Exclusive custody on the service side:** once handed over, no process but the daemon holds a copy that can read a request or write a reply; the mounting step closes its own (L7 point 1), and the same is shown for a helper and for any process of the user. The codec's session is the one decoder of a connection (`fuse-codec.md` 5.6 point 3) | ADV-U, ADV-C | Two concurrent admissions whose descriptors are exchanged, after which a request of scope A is served as scope B's; a copy of a mount's device descriptor, kept by the mounting step, a helper or a user's process, through which a request is read or a reply supplied; no trace of the four steps for a route | C; B (for a channel candidate: a substituted descriptor rejected and no retained copy usable, concurrent admissions included); D | venue; test mount; for D: Linux layer |

Residual: none.

### IC10. Login integration, assessed before a route is chosen (P10)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC10.1 | Eligible routes use documented interfaces of the tier-1 Linux rows (L37): R1 to R6. A route the owner has withdrawn, by a recorded decision, is not an eligible route, whatever the evidence on it holds: the owner's recorded withdrawal of R2 (OP-20; DF6's (3)) takes R2 out of this row and IC10.2 at once, whatever DF6's (1) and (2) hold. Short of that, R2's eligibility turns on its interface alone: R2 is eligible once DF6's (1), the PAM module interface read at a primary source and checked by the controller, shows the interface it needs documented, and not before. DF6's (2), the reviewed analysis of the Rust module's boundary on that interface (which of its parts need `unsafe`, and how a panic is kept from crossing it), is a separate question that a positive C relying on R2 also needs (IC10.2; IC10.3); it does not decide eligibility. Changed in fix round 1 on the deferral seats' conditions: the two sentences on R2 are added; DF6's row alone spoke of R2's eligibility, and read its open `unsafe` analysis as a missing interface. Changed in fix round 2 on the deferral seats' conditions: the sentence on a withdrawn route is added, since an R2 the owner had dropped still counted eligible once (1) showed its interface, and so stayed under IC10.2; the next sentence now begins "Short of that"; (2) names the panic boundary beside `unsafe`, and cites IC10.2 beside IC10.3; and Falsified by gains a route counted eligible after its withdrawal. Fix round 1's note above did not record that round's addition to Falsified by: R2 counted eligible before DF6's (1) shows its interface documented, or counted ineligible on DF6's (2) alone | — | A route that needs an undocumented interface; R2 counted eligible before DF6's (1) shows its interface documented, or counted ineligible on DF6's (2) alone; a route counted eligible after the owner's recorded withdrawal of it | C | none |
| IC10.2 | **For every eligible route, before any is chosen,** the assessment answers six questions: what runs as root, and inside which process (per login program: note §3.1 and §3.2 leave this open program by program); what a user or another process can influence (the PAM environment is under the user's control, INSPECTED, note §3.2); the `unsafe` and panic boundary and the exported interface; whether it handles the user's password or Kerberos credentials (C40 point 5); best practice and past advisories for that kind of component (two found, note §3.2); how sites enable, disable and upgrade it (note §5). Section 5 is the A-stage answer; a cell still open there gates the route. **R2 and DF6.** While DF6's issue is open, R2 is either not yet shown eligible (DF6's (1); IC10.1) or eligible with its `unsafe` and panic boundary unanswered (DF6's (2)). Either way, while that issue is open, R2's unanswered questions hold only an outcome of C that relies on DF6's evidence (below): C may choose among the other routes, or reach another outcome, with R2's assessment open, and C's record names R2 as deferred under DF6 only for the scope, by candidate, L37 row and criterion (IC18.1), that no reviewed evidence already excludes it from; for the scope such evidence reaches, the record gives that exclusion, and DF6's open questions apart. That exemption is R2's alone, and lasts only while DF6's issue is open. The owner's recorded withdrawal of R2 takes R2 out of this row at once, as out of IC10.1, whatever DF6's other parts hold, and C's record names R2 as withdrawn by the owner. Once DF6's issue has closed on its proof, R2 is eligible only where (1) shows the documented interface IC10.1 requires, and is then held to this row as every eligible route is. Where the owner declines N2, DF6 has no issue and R2 no exemption: the same evidence of (1) and (2) that DF6's row names as its proof is gathered and reviewed in A before these criteria are accepted, or the owner withdraws R2 then (13.7's last bullet). R2's `unsafe` and panic boundary is answered from DF6's (2): which parts of the module need `unsafe`, and how a panic is kept from crossing its boundary. Reviewed evidence that R2 cannot meet a criterion, from DF6's parts or from anywhere else, may exclude it under 9.4, within IC18.1 to IC18.3, as for any route. DF6's open questions are a missing answer and the owner's withdrawal is a decision, and neither is such evidence (IC18.2). Any outcome of C that relies on DF6's evidence consumes DF6's proof, and, while DF6 is a deferral, the issue that accepts it is blocked by DF6's issue (13.7, "The link rule"): a positive C relying on R2; any outcome, a bounded no-go included, that records R2 as not eligible (IC10.1) or excluded (9.4) on evidence from DF6's (1) or (2); and any outcome whose assessment of an eligible R2 under this row answers R2's questions from DF6's (1) and (2), another route chosen (IC10.4) or C undecided (9.5) included. Such an outcome stands only on DF6's proof. An outcome that does not rely on DF6's evidence consumes nothing of it, and its issue gets no field: one that leaves R2 deferred under DF6, one whose disposition of R2 rests on the owner's recorded withdrawal of R2 alone, or one that excludes R2 on other reviewed evidence alone. An outcome that also records R2 as not eligible or excluded on DF6's (1) or (2) relies on DF6's evidence. Changed in fix round 1 on the deferral seats' conditions: this paragraph is added; DF6's row alone said that R2's open assessment does not hold C's choice among the others. Changed in fix round 2 on the deferral seats' conditions: the paragraph, headed "R2 while DF6's issue is open", gave the exemption only while DF6's issue is open, so that once the owner's withdrawal had closed that issue, a withdrawn R2's open assessment held every choice; it had C's record name R2 "never as excluded on evidence", which barred an exclusion that reviewed evidence supports; and it did not say what holds once DF6's issue closes on its proof, or where the owner declines N2. Falsified by gains a positive C relying on R2 without DF6's proof or without OP-20 decided with R2 kept, and its falsifier on an exclusion of R2, which read "on DF6's open questions or on the owner's decision to drop it", now names IC18.2's contradiction and reads "alone". Fix round 1's note above did not record that round's additions to Falsified by: the exception for R2's questions while DF6's issue is open, for a choice that does not rely on R2, and R2 recorded as excluded on evidence on DF6's open questions or on the owner's decision to drop it. Changed in fix round 3 on the deferral seats' conditions: R2's unanswered questions held only a positive C relying on R2, and the paragraph did not say that an outcome which records R2 as not eligible or excluded on DF6's evidence consumes DF6's proof, nor which issue that holds C's outcome gets DF6's field; the sentence on those outcomes is added. C's record named R2 as deferred under DF6 wherever DF6's issue was open, though reviewed evidence may already exclude R2 for part of that scope. Where the owner declined N2, "that proof is reviewed in A, or R2 withdrawn, before any of C", which gave the withdrawal no time. Falsified by: the exemption's "for a choice that does not rely on R2" now reads "on DF6's evidence", and it gains an outcome of C that records R2 as not eligible or excluded on DF6's evidence without DF6's proof, and R2 named as deferred under DF6 for a scope that reviewed evidence already excludes it from. Changed in the judgement on the deferral seats' conditions: the outcomes with no field included "one made after the owner's recorded withdrawal of R2", which also covered an outcome that records R2 as not eligible or excluded on DF6's evidence after that withdrawal, so its issue was told both to carry the field and to omit it; and the outcomes relying on DF6's evidence did not name an assessment of an eligible R2 from DF6's (1) and (2) where C chooses another route or ends undecided | ADV-U, ADV-C | A choice made while any eligible route has an unanswered question, other than R2's while DF6's issue is open, for a choice that does not rely on DF6's evidence; a positive C relying on R2 without DF6's proof, (1) showing the documented interface and (2) giving both its answers, or without OP-20 decided with R2 kept; an outcome of C that records R2 as not eligible (IC10.1) or excluded (9.4) on evidence from DF6's (1) or (2) without DF6's proof; R2 named as deferred under DF6 for a scope that reviewed evidence already excludes it from; R2 recorded as excluded on evidence of a contradiction (IC18.2) on DF6's open questions or on the owner's withdrawal alone; a route dropped or kept on a privilege cost the evidence does not support | A (section 5); B (the per-program facts); C | venue |
| IC10.3 | **R2's approvals, all accepted before any R2 code (F16, F24).** A PAM module's entry points are called by the PAM library with its own handle and argument types, so the module exports a foreign boundary. That cannot be a row of `ironafs-os` (ADR 0005 point 1.2 forbids a raw pointer or a foreign type in its public API, and point 7.3 says an amendment never weakens that). So R2 needs: a new binding crate with its own ADR (ADR 0005 point 1.1); C4 amended to name the crate and its dependency edges; C5 amended if it adds a kind of call; the linked PAM library decided under the dependency rule (coding standards rule 21; the `add-dependency` checklist); and O36 point 3 amended. Whether such a module can avoid `unsafe` is NOT VERIFIED (note §3.2); it is planned as needing it. That question, with how a panic is kept from crossing the module's boundary, is DF6's (2): the analysis, from the documented interface, of the module's boundary, reviewed as a class S design, which a positive C relying on R2 needs and R2's eligibility does not (IC10.1; IC10.2). Changed in fix round 1 on the deferral seats' conditions: the sentence on DF6's (2) is added. Changed in fix round 2 on the deferral seats' conditions: (2) was "an analysis from the documented interface" of the `unsafe` question alone, though IC10.2 answers R2's panic boundary from it; IC10.2 is cited beside IC10.1 | — | R2 code written before those approvals; an R2 entry point placed in `ironafs-os` | C | each approval named; none exists (MISSING) |
| IC10.4 | A route with less code inside privileged login processes is preferred, unless another measurably gives users something it cannot. The measure is section 8's parity items and section 9's minimum | — | A choice of the heavier route with no measured item behind it | C | B's results |
| IC10.5 | The dump state of a login process that hosts IronAFS code is shown from start to exit and across privilege transitions (O25 point 2; O26 points 2 and 5; F17). **Eligibility is decided before C,** per login program, by a B measurement on stock login programs with no IronAFS module. What it measures is what O25 point 2 and O26 point 2 require: whether automatic memory dumps are disabled for the program (the core limit, and the non-dumpable setting) at its startup, while a session module runs, and after each privilege transition that can reset the setting. A login program on which those settings are not in force over that whole interval, or on which they cannot be measured, is one on which the route is withheld. A dump an administrator configures or takes live is not that measurement: O26 point 6 puts it outside the client's control and O23 keeps the administrator out of scope, so it is recorded apart, is documented, and withholds no route. D's marker test (O26 point 5) then qualifies the built component; it is not what admits the route | ADV-U | A route considered in C for a login program with no such measurement, or with one that began only at the module's call and so missed the program's startup; a route withheld because an administrator could take a dump; a marker secret found in a controlled dump of the hosting process; a route kept with the state unproved | B (eligibility: the automatic dump settings, from startup through each transition); C (per route); D (the marker test: qualification) | venue; for D: Linux layer, token path |
| IC10.6 | For each supported login path, with IronAFS absent, slow or crashing, the outcome is the one the site's policy fixes, **within the time bound stated under this table,** fixed before B. The policy decides one case only: the configured scope is not established within the bound. Where IronAFS, though slow, establishes the scope within the bound, the login completes with its scope under either policy, and neither refuses it. Policy "run without AFS credentials": the login completes within the bound, with its scope or without AFS credentials (IC5.7), never with the default context in place of a configured scope. Policy "refuse": where the scope is not established within the bound, the login is refused within the bound, and nothing of it survives: no process of that login, no scope, no grant. #275's P5 allows a site's policy to refuse; its P10 has a supported login complete. Offering "refuse" for a supported login path therefore narrows P10, and is named as N9 for the owner's acceptance (OP-27); if the owner does not accept it, "refuse" is offered for jobs only (IC10.7, which P10 allows) and a supported login always completes. Under either policy no scope is left half made or unrecoverable, and an ordinary login on a path not meant for a scope is unaffected. Whether a hook's failure fails the login is the stack's control field, not the hook's (INSPECTED, note §3.2); the design states the control field it documents for each policy. An existing module returns success, having made nothing, when its filesystem is not running (INSPECTED, note §1.3): a successful hook is therefore no evidence that a scope exists | ADV-C | A login whose outcome takes longer than the bound; under "run": a first access attributed to the default context where a scope was configured, or a login refused or not completed within the bound, an immediate clean refusal included; under "refuse": a login that completes although its scope was not established within the bound, or a process, scope or grant of the refused login that survives; under either: a login whose scope was established within the bound that is refused, or that is treated as a login with no scope (its requests refused under RC5). Completion, scope membership and token acquisition are three observations, kept apart: a login that completed in its scope and holds no token yet, or whose `aklog` failed, is no failure of this row, and its accesses are classified as IC3 orders them, the token rows IC3.4 and IC3.10 last; under either: a scope that later cannot be ended or made again, or an ordinary login blocked or refused | B; D | venue; test mount |
| IC10.7 | For each supported job path, under each of the same three conditions and the same bound: a job whose scope is established within the bound runs with it under either policy; where it is not, under policy "run without AFS credentials" the job runs without AFS credentials, and under policy "refuse" the job is refused and nothing of it survives. After a job ends, its scope's authority is gone. An ordinary job, where the scheduler's configuration allows jobs not meant for a scope (section 7.2, R4, case (b)), is unaffected: it starts as it would without the feature, and its access gets the default context, on the same scheduler and host as the scoped jobs | ADV-C | A job start or refusal that exceeds the bound; the start-or-refuse decision itself wrong, in any of the four combinations: a job whose scope was established within the bound that does not start, under either policy; under "refuse", a configured job that starts although its scope was not established within the bound; under "run without AFS credentials", such a job refused instead of started without credentials; a job configured for a scope whose access is attributed to the default context; a refused job that left a process or a scope; a job left running with a partly made scope; an access attributed to the job's scope after its defined end; an ordinary job refused, given a scope, or denied the default context | B; D | venue; test mount; a scheduler (OP-7) |

**The time bound, fixed before any run (IC10.6, IC10.7; IC17.1).**
IronAFS's work at a login or a job start, with IronAFS absent, slow or
crashing, adds at most **5 seconds** to that login or job start,
measured against the same start with IronAFS's line removed. The figure
is this document's proposal, not a derived or measured value (PROPOSED);
the owner accepts or replaces it before B (OP-23). It is not changed
after a run. The design may adopt a smaller bound. A larger one is a
named change under #275's stage C rule.

Residual: per route, what section 5 states for a compromise of its
component.

### IC11. Credentials (P11)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC11.1 | The design states which credentials a scope holds, how each is obtained and how it is renewed, separately from how a request is mapped to its scope. Credentials that need rxgk are M6 follow-ups (PX2) | — | A design text that omits any of the three; or a design in which the mapping depends on which credential a process presents | C | none |
| IC11.2 | It adds no secret on disk (C42 point 1; O22 point 6) | ADV-U | As IC7.4 | C; D | token path |
| IC11.3 | It states which process renews and reacquires a scope's tokens, whether that process is inside or outside the scope, and under what delegation, within C40 point 5: the daemon never reads a credential cache (F22). The per-user login service is outside every login's scope (INFERRED, note §2.6), so a design that renews from it shows the delegation. **The source is bound as well as the destination.** A Kerberos cache is chosen by an environment variable, then by configuration, then by a built-in default, and per-uid defaults exist (INSPECTED, note §4), so a correctly delegated route can resolve to another session's credential. For each automatic acquisition and renewal route the design binds the intended principal and the credential source to the session or job the scope was authorised for. Where a source is ambiguous, or no longer yields the intended principal, the proposed credential is rejected and never installed, and another principal's never is. The token the scope actually holds then decides, for a request that reaches IC3's token rows: a valid token it held before stays in force (IC8.1; IC6.7), and a scope with no token takes IC3.4 or IC3.10, by its intent and the cell's policy. IC3's order is unchanged by this: a request that step 2 refuses is refused first, whatever token is held | ADV-C | No such statement; a renewing process that installs into a scope it is not attested into, with no defined delegation; a daemon that reads a credential cache; with real credentials, the account's default cache changed to another session's principal during an acquisition, or between a daemon restart and the reacquisition after it, and a token for that other principal installed into the scope by the scope's own route; a renewal rejected for its source after which a valid token the scope still held no longer serves a fresh caller operation for that cell on a binding where IC3 selects this scope, with no refusal condition holding | C (the binding, per route, before the route is considered); D (the real-credential test, per route) | token path; test cell |

Residual: none.

### IC12. Works with the system (P12)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC12.1 | Each path has a disposition: a scope, no scope by design, or unsupported. The paths: ssh (interactive, and with a command); console login; display-manager login; `su`; `sudo`; tmux and screen; cron and at; systemd user units; rootful containers and rootless containers using the host's `/afs`; at least one batch scheduler | ADV-C | A path with no disposition; or an access on a path attributed otherwise than its disposition says | C; B; D | venue; test mount |
| IC12.2 | Where the mechanism depends on a path's behaviour, that behaviour is measured on a claimed row, not read from documentation alone | — | A disposition that rests only on an INFERRED or NOT VERIFIED fact of the note | B (the behaviour of each path the mechanism depends on, measured on a booted venue: IC12.1's access on that path); C (whether each disposition rests on that measurement); D | venue |
| IC12.3 | An unsupported path keeps IC17's floor | O46 | IC17's observation | D | Linux layer |

Residual: paths marked unsupported, each named in the documentation
(PR3).

### IC13. Userland trust and blast radius (P13)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC13.1 | The design states what a compromise of each component exposes, against today's design, and adds no wider exposure without saying so (section 5). A capability or permission given to the daemon is exposure, whatever the daemon is written to read | ADV-U | Exposure found that the inventory does not state | A (section 5, read by A's security review, for every route); C (the chosen design's) | none |
| IC13.2 | It reads no more of other users' processes than the mechanism needs, and never their environment or memory. The daemon's sandbox stays in force (L7 point 2) | ADV-U | A read of another process's environment or memory; a sandbox setting removed for the mechanism without an L7 amendment | C; B (what the daemon's account can read, and from where: inside its sandbox, without a capability); D | venue |
| IC13.3 | The privileged work per login or job, if any, is stated | — | Privileged work found that is not stated | C | none |
| IC13.4 | Every new process in O25's scope (one that holds credentials, or handles data beyond the invoking user's own) keeps O25 | ADV-U | O26 point 5's marker found in a dump of such a process | D | token path |
| IC13.5 | One scope's load cannot starve another scope's requests, including two scopes of one account, whose shared per-account budgets (C27) do not by themselves separate them. The design shows the bound or amends C27 | ADV-C | One scope at its limits; a request of another scope of the same account then misses its deadline or is refused for lack of a budget | C; D | Linux layer; control endpoint (B8 gates the per-caller charge) |
| IC13.6 | After a daemon restart no scope is rebuilt from what a user claims. Membership is established again from attestation; until then RC8 applies (C18 point 7) | All | After a restart, an access attributed to a scope on the strength of a value the process supplies; or attributed to the default context for a process that was in a scope before it | B (the daemon-down and restart cases); D | venue; test mount |
| IC13.7 | The number of scopes per account and per host has a stated bound, and reaching it fails closed: no new scope, never the default context instead (RC9). One account cannot exhaust the per-host bound (F23). Host limits enter the bound: the default limit of 1000 FUSE mounts per user, for K2 (INSPECTED, note §5). **Within one account** the design defines the availability it promises to independent admission routes: how the account's capacity is reserved or fairly allocated between its sessions and jobs, and how a slot is reclaimed. If it promises none, so that one session or a burst of its jobs can hold every slot and deny each later scoped login or job of that account, it states that as a residual with its trigger and its duration, for the owner's decision (OP-30) | ADV-C, ADV-U | An account at its bound receives the default context for a process meant for a scope; one account's scopes prevent another account from making one; no stated bound; a fresh scoped login or job of an account refused, or left without its scope, while another session of that account holds its maximum allocation, against the availability the design stated, or with none stated | C; D | Linux layer |
| IC13.8 | The design carries the per-component inventory of section 5, filled in. A's security review reads it for every candidate and route; the chosen design's is reviewed in C; its runtime claims are measured in D, or in B where they decide between candidates | — | A component missing from the inventory; a route chosen with a cell still open | A; C; D | none |
| IC13.9 | **Audit (O9).** A token set, renewed, lost or removed in a scope, an authentication failure there, and an administrator's removal of a scope's token each produce the daemon's audit event. Its fields are right: the local user of the process that acted, and the AFS principal of the token concerned, which is the scope's, not the default context's or another scope's. The principal of an event is that of the credential the event concerns. Where that credential's principal could not be proved (an install rejected because its principal could not be bound to its credential, IC8.1), the event carries the attested local user and the failure outcome, and its principal field says that none was established. That holds for a first install and equally for a rejected replacement in a scope that holds a proved token: the retained token's principal identifies that token, not the rejected credential. An install rejected for another reason, with its credential's principal proved (an automatic attempt fenced under IC7.2, for example), keeps that proved principal in its event. The field never carries a name supplied beside the token. How O9 point 3's field states that is C's to say, within that Firm text (OP-9). No hook, agent or wrapper can cause an audit event | ADV-C | A scope's token event with no audit event; an event that names another context's AFS principal or another local user; for an install whose submitted credential's binding evidence is made unavailable, a first install and a replacement over a proved token each on its own, any one of four things, each checked by itself: no audit event; a principal field that is anything but the unestablished value (a name supplied beside the token, or the retained token's principal); a local user that is not the attested caller; an outcome that is not the failure. And for an install rejected for another reason with its credential's principal proved: an event that drops that proved principal; an audit event written because a component other than the daemon sent one | C; D | token path; control endpoint |
| IC13.10 | **Untrusted input (O22 point 7).** Everything the mechanism reads from outside the daemon (files under `/proc`, the session manager's messages, a hook's arguments, the PAM environment, a scheduler's variables) is decoded with bounds and without panics, and a malformed value yields refusal (RC2), never a scope | ADV-U, ADV-C | A crafted value that crashes the reader, exceeds a bound, or yields a context | D (property and fuzz tests, coding standards rules 1 to 3) | Linux layer |

Residual: what section 5 states for each component, once filled in;
and admission denial within one account, if the owner accepts it as a
residual (IC13.7; OP-30).

### IC14. Optional, off by default, one mechanism (P14)

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC14.1 | The feature is enabled by administrator policy, per host, through O17's layers and policy locks and the configuration schema, with O19's validation wherever the setting comes from OS policy. A user cannot enable it where the site has not | ADV-C | A user-writable source that turns it on; a lower layer that overrides a policy value | C; D | policy: reader, validation |
| IC14.2 | The design states whether enabling needs managed policy (the policy directory, O17 point 4) or may also come from a local administrator's configuration file, and why. It also states how a per-host policy relates to per-entry-point enabling (a PAM entry, a scheduler setting), **as IronAFS's proposed model, labelled as such.** The note found PAG controls per entry point and no per-host switch, and leaves that relation open (note §5). What sites would want is not known from anything gathered, and a design statement does not establish it (N8; DF10) | — | A host where the feature's state cannot be read from `afs config show --effective --origin` (O17 point 3); no statement of the relation; the model presented as what sites want | C | policy: reader, validation |
| IC14.3 | The feature's state is defined for every policy case (F15), in the table under this one. "Unmanaged" is not "disabled" | ADV-C | A case whose observed state differs from the table as C completes it; a cell left blank in C; after a rollback to a release that does not know the key, with scoped sessions live and admission hooks active, the older daemon serving the account's one context per uid instead of failing closed | C; D | policy: reader, validation, reload, last good |
| IC14.4 | **One mechanism (F21).** One rule defines which scope a process is in, and both paths use it: the filesystem path and the control path give the same scope for the same process (IC6.7). The means of observing may differ by path (a channel for filesystem requests, a connection-time establishment for control), provided the design shows they are two observations of one membership and B's agreement measurement (IC6.7) finds no difference. Two rules that can disagree are two mechanisms. Several admission routes (R) may feed the one rule. A variant that needs a kernel feature some claimed rows lack is a second mode: on such a row the feature is withheld (O46 point 3), not served by another rule. The design also states how the mechanism is delivered (packages, units, hooks; T-O37) | — | Two hosts, two paths on one host, or the two paths of one process, where the scope is decided by rules that give different answers; no statement of delivery | A (definition); B (IC6.7's agreement measurement); C | test mount |
| IC14.5 | While the feature is off, nothing of the mechanism is active, reachable or privileged: no hook in the login path, no entry point a user can call, no extra privileged work, no reads of other processes. The default per-account behaviour is exactly the design without the feature. The design states whether the mechanism is absent or inert; inert means its files may be present, with no entry point a user can reach, no active hook and no privilege. Installing the ordinary aliases never puts a scope entry point on such a host (PR9) | All | On a host with the feature off: a hook that runs, an entry point that answers, a read of another process, a privileged step that would not exist without the feature, or any difference in behaviour from a build without the feature; no statement of absent or inert | C; D | Linux layer; policy: reader, validation |
| IC14.6 | With the feature on, the default mode differs in two stated ways only. **First, the refused requests:** exactly the conditions RC1 to RC13 below. The list is closed here, in A (F3). The design shows that on every supported path an ordinary process in no scope can be established as such, so that none of the thirteen applies to it. **Second, shared state:** exactly the durable-owner state of IC8.1's third exception, with its effects (IC7.2). Everything else is as with the feature off | ADV-C | A refusal under a condition not on the list; an ordinary process on a supported path that is refused; state shared across scopes that is not on IC8.1's list | A (both lists); B; C; D | venue; test mount |
| IC14.7 | Enabling the feature never weakens the default mode | All | A request served with the feature on that the same host with the feature off would have refused, outside scopes | C; D | Linux layer |
| IC14.8 | The outcomes are defined for: enabling; an explicit withdrawal (a policy that turns the feature off, or O19's explicit return to unmanaged); an interrupted or failed transition; and a policy source that disappears, which O19 treats as unreadable: the client keeps the last good policy it verified, or, with none, fails as O19 sets out. The unreadable-state and last-good rules are Working and are kept or amended; the directive's meaning (O19 point 5) is Firm | ADV-C | A transition that ends in a state the design does not define; a disappeared source treated as "disabled" | C; D | policy: reload, last good |
| IC14.9 | After an explicit withdrawal the feature's authority stops being usable: grants, handles and requests in flight made under it, even if removing its files is incomplete (C16) | All | A reply written, a handle operation served, or a control operation served, under a scope's authority after the withdrawal was recorded and applied at the binding | D | Linux layer; policy: reload; control endpoint |
| IC14.10 | The documentation states what enabling costs (the refusals RC1 to RC13, the shared state, the login-path component and its privilege, the unsupported paths) and what it protects, with the adversary (IC8.2) | — | Documentation that omits the cost or the protection; or that claims more than IC8.2 allows | D | none |

**The refusal conditions (closed in A).** With the feature on, a caller
operation is refused (IC3.3), or a control connection's scope operation
is refused (IC4.4, IC6.6), when and only when one of these holds. C may strike
a condition by showing it cannot occur in the chosen design. Adding one
is a named change under #275's stage C rule.

| Ref | Condition |
|---|---|
| RC1 | Caller evidence is unavailable: the header's ids are not filled or are invalid, or cannot be told from that (IC3.7) |
| RC2 | The establishment step did not yield a value, for one of three observable reasons and no other: (i) a read of the caller's entry returned an error or found no entry: permission refused, as for a caller that is not dumpable; no such process; or an entry the daemon cannot see, as on a host that hides other users' processes (note §2.2), which the daemon cannot tell from no such process and so does not record as a reason of its own; (ii) a read did not return before its deadline (L1 point 7); (iii) a value read failed its bounded decoding (IC13.10). Each is recorded with which of the three it was, and for (i) with the error returned. A failure that is none of these is not RC2, and is on this list only under its own number |
| RC3 | The step could not show that what it read belongs to the requester: a reuse of the number was detected or could not be excluded (IC4.1) |
| RC4 | Membership cannot be shown current, or cannot be shown consistent: the key it rests on is stale, invalid or may have been reused (IC5.9); or a filesystem establishment step that needs several changeable values has no documented snapshot and no documented validation, or its validation reported a change between the reads (AE-F; IC4.3 case (e)), which includes a live process that moved between two groupings that are both still valid; or, on a control connection, the opener's membership may have changed between `connect` and establishment (IC4.4) |
| RC5 | The process is meant for a scope, and that scope does not exist: it could not be made, or was lost (IC5.7; section 7) |
| RC6 | The scope ended, or the membership, binding or feature was revoked or withdrawn (IC4.3 case (c); IC14.9) |
| RC7 | The request arrived on a scope's channel from a process not established as a member of that scope, a lookup relative to a passed directory included (IC3.9; IC15.2) |
| RC8 | The daemon restarted and has not yet re-established the requester (IC13.6) |
| RC9 | A bound on scopes is reached and the process is meant for a new one (IC13.7) |
| RC10 | On a control connection: the sender is not established in the connection's scope as its opener, and no delegation the design defined covers the operation; or the command's whole frame, with every descriptor associated with it, cannot be shown to come from one such sender and to belong together; or, for private output, its recipient cannot be shown to be the authorised requester alone (IC6.6) |
| RC11 | On the shared binding: the requester is established as a member of a live scope. It is not in "no scope", so IC3.2 does not give it the default context; and the shared binding is not its scope's channel. For a lookup candidate this case does not arise: such a requester is served under its scope by IC3.1. The evidence that the requester is such a member is the shared-binding lookup by pid that AE-F describes; where that lookup yields no value, cannot be tied to the requester, or cannot be shown current or consistent, the refusal is RC2, RC3 or RC4, and never the default context |
| RC12 | Every read of the establishment step succeeded, was decoded and returned in time, was tied to the requester, and what it returned is current and consistent, and the daemon still lacks an attested fact that a result needs. There are two such facts, and either can be missing while the other is present. **The fact of admission** that the route needs: on a route the site configures (R1 to R4, R6), the fact that ties the grouping it found to the site's policy; on a user-started route (R5), which has no evidence from the site, the fact that the grouping was made for a scope, by the authorised entry acting on the user's request (M1). **The fact of live membership:** the attested link from what was read for this caller (its grouping, or on a channel candidate's shared binding its namespace) to a live scope, or to none. Policy may have selected a job while nothing attested ties this caller's current namespace to a live scope; RC11 needs that membership established, RC5 needs the scope shown not to exist, and neither then holds. RC12 is used only when none of RC2, RC3 and RC4 holds: a read that failed is RC2, a requester that could not be shown RC3, a stale or inconsistent observation RC4, and none of those is recorded as RC12. RC12 applies only where the missing fact is needed to decide the result and no other condition decides it: a requester established as a member of a live scope on a channel candidate's shared binding is refused under RC11, and recorded so, whatever admission evidence is missing. Where RC12 applies, the daemon can establish none of the three things a result needs: that the process is ordinary (IC3.2; M6), that it is meant for a scope that does not exist (RC5), or that it is a member of a live scope (IC3.1; RC11). It is recorded with the fact that was missing. The condition gives an unsupported path its refusal (IC17.1); it does not relax IC14.6: on every supported path an ordinary process must still be positively identifiable, and a supported path on which an ordinary process meets RC12 fails IC3.2 |
| RC13 | An established mismatch between intended and actual membership: the caller is established as meant for a scope S, S exists, and the caller is established as a member of no scope (for example a job's launcher that runs before its admission to a job scope already made). Nothing is missing, so RC12 does not hold; S exists, so RC5 does not; the caller is no member, so RC11 does not. The default context would go against the established intent, and S's token would give authority before admission: the request is refused, with an error and no outbound call. C may strike this condition for a route by showing that a caller cannot issue a request in that state on it |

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
| An older client that does not know the key | Ignores and reports it, unless the key is in `required` (points 2 and 3); a key in `policy.required` that the release does not know, or a newer `policy.min_client_version`, makes the policy incompatible (point 3, Firm; `config-schema.md` 5.4 point 3); an unknown key refuses a local file (5.4 point 1) | **Fixed:** enabling the feature is incompatible with a client that cannot enforce it. A policy that enables it carries the key in `required`, or a minimum client version that knows it, so an older daemon finds the policy incompatible and is fenced as that row says, before it can serve one context per uid. **C:** which of the two the design uses, and that its tooling and documentation cannot produce an enabling policy without it |

Residual: with the feature on, some requests are refused that would be
served with it off (RC1 to RC13). That is the stated cost (IC14.10).

### IC15. Where an act stops being the process's own (F31, F9)

Fixed here, before any experiment.

| Ref | Criterion | Adversary | Falsified by | Stage | Prerequisites |
|---|---|---|---|---|---|
| IC15.1 | **The process's own act.** A process that gives up its own scope, starts a child outside it, or passes on an open file handle, acts for itself. None of these is a leak. None may give it or its child the default context except as IC5.5 allows. A passed file handle carries its grant and nothing else (IC3.5); a passed control connection is not such an act, and IC6.6 governs it. Creating a scope through the authorised path is not a failure (#275, failure cases) | ADV-C | A test or a review that records one of these acts as a leak; a design that gives the default context after one of them outside IC5.5; a design that treats a passed control connection as delegation without IC6.6 (b) | A | none |
| IC15.2 | **A leak, whoever causes it.** Anything the daemon serves to a process under a scope that the process did not enter by the authorised path is a cross-context leak, and O46 point 1 fails it. That includes a process that forged membership, was moved in by another, entered a namespace it did not start in, reached a scope's mount by a path through another process's root and was admitted (note §2.7), reached a scope's mount that propagation made appear in its own mount namespace (note §2.7), opened a path relative to a passed directory (IC3.9), or presented a marker it linked or copied (note §2.3). The one thing it does not include is an operation on a handle the process was passed (IC3.5). This row applies O46's rule; it is not a claim of defence against ADV-H (section 2) | O46 | Any such request served under the scope | A (the rule); B (which acts each candidate's grouping allows, each with the attributed context of a following access); D | venue; test mount |
| IC15.3 | **Outside the daemon's reach.** What one uid may do to another of its processes without any request reaching IronAFS (attach a debugger where the host's policy allows, read its memory, signal it) is not something the daemon can attest or prevent. Linux's rule for one uid varies with host policy (INSPECTED, note §1.1). A design makes no claim against these acts. A design that does claim confinement against them supersedes O23 and proves the claim by measurement | ADV-H | A claim of confinement without both | A (the rule); C | none |
| IC15.4 | **A candidate on which IC15.2's acts work.** If B confirms that such an act leads to a request attributed to the scope, and the daemon has no attested way to tell that process from an authorised member, the candidate fails IC5.2 and IC2.1 on every path where the act is possible. It is then excluded. It may be kept for a narrower set of cases only if, on every kept path and row, the act is shown to be impossible, or the feature is withheld where it is possible (O46 point 3). Calling a path "unsupported" while the act still works there is not enough: IC17's floor must hold on it | O46 | A candidate kept in C with such an act confirmed on a path where the feature stays enabled | B (IC15.2's measurement: which acts each candidate's grouping allows, each with the attributed context of a following access); C (the retention decision) | venue; test mount |

Residual: IC15.3, in full. It is the general residual of this document.

### IC16. Evidence rules, and what the experiment plan must keep (F16, F19, F24, F25, F29)

These rows bind the experiment plan (section 11) and every experiment
built from it. Stage "A (plan)" means the experiment plan states, per
experiment and arm, how the row is kept, and is reviewed on that; "B"
means each experiment keeps it. Rows IC16.1, IC16.2, IC16.5, IC16.7,
IC16.8, IC16.10 and IC16.11 are checked by inspecting the work: the
plan's text, each experiment's code and history, its approvals, its
review record and its result record. No experiment is designed to
falsify them (section 6, "Stage").

| Ref | Criterion | Falsified by | Stage |
|---|---|---|---|
| IC16.1 | **Compliance with the decisions in force (F24).** Every experiment complies with the decisions in force, and the experiment plan says how, per arm. No exemption is claimed for code that is never merged. (a) An **observation arm** records what the operating system reports and, for each request, the attributed context: the scope a candidate's establishment step names. Its server answers every request alike. It selects no context, refuses nothing by scope and mints nothing; it runs under C8 as it stands. (b) A **served arm** answers differently by scope, so that a test sees distinct allowed and denied results. On one binding per scope it runs under C8 as it stands: it mints from the header uid where measurement shows that uid names the account, and refuses where account evidence is unavailable (T-C8's cases). On a shared binding it does what T-C8's ruling says needs a superseding ADR, so it waits for that supersession, accepted by the owner: a decision of its own, earlier than and separate from C, with its own design issue (DF7). No served-arm code for a shared binding is written before that, or before a named change to T-C8's ruling under #275's stage C rule. That covers every served decision on a shared binding: a lookup candidate's, and a channel candidate's refusal of a process meant for a scope or of a member of a live scope there. (c) The same holds for controls: a planted control in an observation arm is a recorder with a known fault; one in a served arm that answers by uid alone, or refuses everything, selects nothing beyond the uid and complies; one that answers by scope on a shared binding waits with its arm. (d) An arm that turns out to need another rule changed stops and waits for every approval that applies, each accepted by the owner before its code: a superseding ADR for each Firm rule (ADR 0004, or ADR 0005's Firm points); an ADR 0005 amendment for each site-list row it adds or changes (decision 7); an amendment for each Working rule it departs from; and any C4 or C5 change. Each is its own design issue, linked as a blocker of the B issue that waits for it (#275, "Stages") | Experiment code that contains a foreign call, an `unsafe` block, a context selected or refused on a shared binding from more than the header uid, a mount that departs from L3, L5 or L7, or any other changed behaviour, before its approval; an arm in the plan with no statement of the decisions it runs under | A (plan); B |
| IC16.2 | **Review seats and revisions (F19, F29).** Each experiment's code and results get the review seats of everything it touches, counting design authorship, as the seats table under this one says; the plan names them per experiment. Each result is tied to the revisions measured: this document's, the experiment plan's and the experiment branch's, and to the venue record IC16.6 prescribes for its observation (the image and booted kernel for an observation of the operating system; the workspace build for a pure model). C uses a result only after those reviews close | A result cited in C without a closed review, or without its revisions; an experiment in the plan with no seats named | A (plan); B; C |
| IC16.3 | **B or D.** A deciding experiment is in B; a qualification test is in D. The C15 cases, and every claimed Linux row, need their own booted venue in D (F25; O48 point 5). Not in B: the same cases on the built design; every claimed row's booted venue and the C15 revocation and purge cases there (F25); starvation (IC13.5); the scope bound (IC13.7, F23); the marker test (IC10.5, F17); the policy cases (IC14.3, F15); audit (IC13.9); provenance (IC8.7); the uid-reuse case (IC5.10, F8) | A deciding experiment placed in D, or a qualification test in B | A (plan); D |
| IC16.4 | **Deciding, and aimed at a criterion.** Each experiment is the smallest measurement whose result could change C's decision, even where it needs a mount or a cell (#276). The plan names, for each, the criteria it serves, and its expected result for each candidate still open, or the explicit statement that the note supplies no prediction for that candidate. **Coverage is by the evidence a row owes at each stage.** Where a row's falsifier is an observation B can make, the experiment must be able to produce it. Where a row names B and a later stage, and its listed falsifiers concern what the later stage does with B's measurement or finds in its own test, B owes the measurement that the row's bracket after "B" names, and either result of it is valid; the later stage's part is checked there. IC10.5 is the example: B measures a login program's eligibility, and "not eligible" is a result, not a failure; C's use of that result is inspected by C's reviewers; the marker observation is D's. An expected result is what the note's labelled facts imply: a prediction to be tested, never evidence. An experiment of a race or reuse property is framed as an attempt to falsify section 10's argument: a clean run closes no row alone, and no run supplies a missing guarantee | An experiment whose every possible result leaves C's decision as it was; a row of IC1 to IC15 or IC17 whose Stage names B, whatever kind of falsifier it lists, for which no experiment in the plan supplies the evidence the row owes in B: its falsifying observation, or, where its falsifiers belong to a later stage, the measurement its bracket names; a clean run cited as closing F5, F6 or F7 | A (plan); C |
| IC16.5 | **Approvals, named per experiment and arm, or MISSING (F16).** Experiment code is safe Rust with no new dependency, plus the distribution's own command-line tools. It may use the `ironafs-os` sites that exist: row 13, `linux-peercred`, and row 14, `linux-fdpass` (INSPECTED: both have modules in `crates/ironafs-os/src`; row 14 is withheld on musl). Anything more needs the approvals of the table under this one, every one that applies, all accepted before the arm's code. Where an arm has two departures it needs both approvals | An arm whose code needs an approval the plan does not name; code written before an approval it names | A (plan); B |
| IC16.6 | **Venue, by the observation made (F29).** (a) **An observation of the operating system** (a namespace, cgroup, `/proc`, mount, login-path or scheduler measurement, and anything through a mount): a disposable machine with the booted kernel of a tier-1 Linux row (L37 point 1): Ubuntu 24.04 and Ubuntu 26.04, since the note records a restriction on one of them (INSPECTED, note §2.7). A container that shares another kernel is not a venue for such a measurement. (b) **A pure model** (the token-state model of N5): no machine of its own; it runs wherever the workspace builds, and its record names the revision. (c) **Identities.** Under N1 and N3, B uses test accounts and stand-in identities: no real credential and no cell. That restriction is those narrowings' and stands with them. If the owner does not accept them (OP-4), B's served arms wait for the token path and the test cell, and their venue is then the test cell (ADR 0004 L40, extended as section 6's supplier table says) on a booted tier-1 kernel as in (a); this row is restated by that same decision. Whether the hosted runner images allow each operation (a second local account, user namespaces, private mounts, PAM changes) is recorded by each group's first step; where they do not, the venue is a disposable VM on the maintainer's test host (OP-19). Every run under (a) records the label if hosted, image, architecture, exact booted kernel build, systemd version and active confinement. Changed for #555: L37 point 1 qualifies the recorded booted build at its venue. A model's venue record under (b) is the revision and the workspace build it ran in. A claim about mount behaviour is proven only on its venue (`docs/workflow.md` §5). The plan names each experiment's venue | A result with no venue record; an operating-system observation from a container on another kernel; a real credential or a cell used in B while N1 and N3 stand | A (plan); B |
| IC16.7 | **Home of the code.** A pushed branch, one per group, never merged (#276). This departs from the earlier spike, whose code was kept outside the repository ([baton replay spike](2026-11-28-baton-replay-spike.md)); the reason is #276's rule and IC16.2's review of the code at a pinned revision | Experiment code merged, or reviewed at no pinned revision | A (plan); B |
| IC16.8 | **Results.** Each is labelled EXECUTED or MEASURED with what ran, where, when, at which revision and the result (`docs/workflow.md` §3c; the [research index](README.md)), and tied to the revisions of IC16.2. A result is written as a research note that lands by its own pull request; the code does not land | A result with a label and no record behind it | B |
| IC16.9 | **Controls, and how a result is recorded.** Every experiment that could pass by observing nothing has a planted control, named in the plan. Every access whose attribution matters is to a file whose name is unique to the process that made it, so the harness has an independent record of who issued each request. Each case of an experiment records three things, kept apart. **The observation:** what was seen. **Its agreement with the prediction** fixed before the run (IC16.11), one of four: agrees; differs; no prediction was made, which the plan says in advance where the note supplies none (IC16.4); or not comparable, where the case produced no valid observation (verdicts 3 and 4 below), in which case the prediction is kept as it was fixed and nothing is compared. **The verdict against the criterion,** exactly one of four: (1) **consistent**: the controls fired and the observation does not falsify the criterion, whether or not it was predicted, so that a readable grouping where none was predicted, or a discriminator found where "refused as unprovable" was predicted, is a valid result and is kept; (2) **a candidate failure**: a wrong effect, disclosure or attribution observed while that case's controls fired; it falsifies the criterion, is never recorded as a void run, and is a candidate failure also when it was the predicted result; (3) **an apparatus failure**: a control of that case did not fire; the case is void, and only the cases that control covers are void with it; (4) **not run**: a condition the case needs could not be produced (for example a reuse that could not be forced); the case is recorded as unrun, with what was missing, and it voids nothing else. A control applies to its own case: the results of cases whose controls fired are kept | An experiment in the plan that can pass by observing nothing; a wrong effect observed with working controls and recorded as anything but a candidate failure, a predicted one included; a valid observation discarded, or recorded as a failure, because it differed from its prediction; completed cases discarded because another case's control or condition failed | A (plan); B |
| IC16.10 | **Sources.** No experiment reads another AFS client's source, the kernel's FUSE implementation or libfuse's implementation (ADR 0001) | Such a read, in an experiment's code, brief or record | B |
| IC16.11 | **Expected results before the run.** Wherever an experiment compares an attributed context, an effect or a time with something expected (IC4.3 around AE-F; IC5.5, IC5.6, IC12.1's dispositions; IC6.6's table; section 7.2's classifications; IC10's time bound), the expected value per case is fixed before the run: here where this document fixes it, otherwise in the B issue's brief. It is not changed after a run; an observation that differs from it is recorded as differing, with its own verdict (IC16.9) | An expected value set or changed after its run | A (plan); B |
| IC16.12 | **Groups (F18, F26; #275, "Stages").** The plan groups its experiments by the prerequisites each arm actually consumes. Each group is one issue of stage B, with exactly its blockers; a specification supplier is told apart from the working code an observation needs; an unbuilt supplier is a blocker issue, filed if it does not exist. B's issues are filed after the owner accepts the experiment plan, and only for experiments C requires. The blockers have no cycle. A deferral of 13.7 is a blocker of a group only where the group needs its outstanding proof; a group that needs only the decision to defer is not blocked by the deferral issue, and names it in its body (13.7, "The link rule"; changed in the link rule: this sentence is added). The plan groups the B issues that make a measurement DF1 names (lookup step 1; K2 step 2), and says what they block, as the accepted design of the carrier design issue, DF1c, says; so that design is accepted before the plan is (section 11; 13.7, "DF1's carrier"; changed in the split of DF1's carrier: the redesign of DF1's carrier made each such measurement its own B issue, for one candidate, blocking that candidate's DF1 record, with a falsifier to match; that is DF1c's input; changed in fix round 1 on the split of DF1's carrier: the design was due before the first B issue is filed, which is after the plan that groups them is accepted). A group that waits for decisions that are not C's (supersessions or amendments) waits for each decision its arms need, and for nothing else's approval: an arm that needs two waits for both, as the arm that opens a process reference by number for another uid's process waits for DF8a-1's and DF8a-2's (IC16.1 (d); IC16.5). No other group waits for a decision unless it consumes its result (changed in fix round 1 on the split of DF1's carrier: a group waited for "a decision", "that decision", in the singular, where DF8a's split gives one arm two). A candidate's deciding path depends on no group that serves only another candidate. A candidate excluded by an earlier result has its later arms closed "not run", with that result as the reason | A group blocked by something it does not consume, or missing a blocker it does; a cycle; a B issue filed before the plan is accepted; a plan accepted before DF1c's design is, or whose groups for lookup step 1 or K2 step 2 depart from that design (added in fix round 1 on the split of DF1's carrier) | A (plan) |
| IC16.13 | **The showing per "result: C" row (F24).** For each row of #275's findings map that gates C by a result (F1, F3, F4, F5, F6, F7, F10, F11, F12, F19), and for each candidate still open, the plan shows every part that applies, and marks each part that does not as "not applicable", with the reason: (a) the compliant experiment; (b) each supersession or amendment that a further arm waits for; (c) each specific observation that cannot be obtained today, a guarantee that no experiment supplies included. One row and candidate can have all three. A candidate that reviewed evidence already excludes has that exclusion, with its evidence, as its disposition in place of (a) to (c). Every row a positive C depends on still needs its executed result. K1-lb has no arm in any row until OP-13 is settled; K4, K1-kr as a lookup and K1-gl are excluded by evidence (section 3) and have no row | A "result: C" row and open candidate for which any of (a), (b) and (c) is neither shown nor marked "not applicable" with a reason; an exclusion with no reviewed evidence named | A (plan) |

**IC16.5's approvals, by what an arm's code would need.**

| What the code would need | Approvals that apply, all before the code | Today |
|---|---|---|
| A mount call for a FUSE descriptor, made by a privileged step with `allow_other,nosuid,nodev`, as L7 point 1 and L5 point 1 say; never through the set-uid helper (L7 point 2) | None, if root on the venue can make that mount with a stock command and no new foreign call. Otherwise row 15, `linux-mount`, **as accepted**: implementing an approved row changes nothing in ADR 0005, but its code is class S and needs its own issue (not identified in the sources read). A mount with options outside row 15's typed list would be an amendment of that row | Row 15 has no module in `crates/ironafs-os/src` (INSPECTED). The stock route is unverified: MISSING until a first step shows it (OP-11) |
| More than one IronAFS mount on one host at once, in any combination: a shared mount with a per-scope mount, or two or more per-scope mounts | An amendment of L7 point 1, as T-L7 reads it (OP-28); its design issue does not exist (DF9) | MISSING |
| An IronAFS mount made through the set-uid helper, or without `allow_other` | An amendment of the Working rule it departs from: L7 point 2 for the helper, L5 point 1 for the option, and both where both apply. A superseding ADR for L3 point 1 as well, if the arm's own step cannot pass `nosuid` and `nodev` itself (T-L3; IC9.5). Their design issues do not exist (DF9) | MISSING |
| A process reference opened by number for another uid's process | A new row of ADR 0005 point 2 (an amendment, decision 7 points 1 and 2; class S, strongest row); C5 point 5 amended, since it is a kind of call that point does not name; point 6 in full for the site (a test on the OS, Miri, the ABI check of 5.6); the owner's acceptance. The returned descriptor is a standard owner type, which point 1.2 allows | MISSING: the new ADR 0005 row and C5 point 5 amendment. The design issues are #304 (DF8a-1) and #305 (DF8a-2); changed in the deferral rows' fixes: "no row, no issue (DF8a)" |
| The peer process reference: one more socket option on the call row 13 already makes, and a returned descriptor | An amendment of row 13 (its text says the two options it reads "only"): a new constant, a new sheet, the ABI check, the site's test; the owner's acceptance. C5 point 5 already names peer credentials | MISSING: the row 13 amendment. The design issue is #301 (DF8b) |
| Entering or making a namespace from IronAFS's code | New rows, as for the process reference | MISSING. Not needed where the distribution's tools make the namespace |
| A stock tool run as root on the venue, with no IronAFS code in the program measured (for example reading a stock login program's dump settings) | None | Which stock tool serves on each row is unverified (OP-11) |
| R2's own module (not in B) | IC10.3's list | MISSING |

Whether an interpreter's own system-call wrappers count as a stock tool
is OP-11; this document assumes they do not.

**IC16.2's seats.** Authorship is checked on four texts of A: the
research note, this document, the experiment plan and the comparison. A
family whose text remains in any of them, at the revision reviewed, is
an author of every experiment built from them, whoever writes the code
(`docs/workflow.md` §2, "Seats by class"). This document and the
research note's view are Claude-written, so the Anthropic family is one
such author. The experiment plan is not written yet: its authorship is
read from its surviving text at the revision reviewed, and is not
assumed here. The
seats are the class S seats of that section; the models and efforts are
those of its "Model routing" table at the time of dispatch.

| What is reviewed | Seats |
|---|---|
| The experiment plan | A class S design review and a security review, as #276's acceptance evidence 2 sets for A's design document, on the plan's own count (section 11) |
| Each group's experiment design (its B issue's brief and procedure), before any code | The issue-brief rule of `docs/workflow.md` §3 step 3: one non-author family, and a focused pass by a second |
| Experiment code | The first reviewer by author; a second non-author family where the experiment touches tokens, the wire or cache coherency; a security review on the strongest row by a family that wrote neither the design nor the code, so never a Claude seat |
| Each result | The same seats as its code: a refute-first read by the first reviewer's family with the raw output; the second family wherever the code needed one; and the security review seat for every result a security criterion rests on. A disputed runtime claim is settled by a seat that runs it (§2) |
| Disagreements | The judgement seat (§2) |

What counts as touching, so that the plan can name seats per
experiment: a server that reads and writes the FUSE protocol touches
the wire; anything that depends on what the kernel caches touches cache
coherency; attribution decides whose token would serve, and the binding
of a token to its connection and the token and marker states are token
code: each of these needs the second family. Code that only reads other
processes' `/proc` entries or exercises login paths with stock tools
needs the first reviewer and the security review. A new `unsafe` site,
after its own amendment, is reviewed as ADR 0005 point 6.6 says: class
S, with its seats, the second family and the security review. One
review of a group may cover several arms, if its recorded scope names
their code, their controls, their raw results and the exact revisions.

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
is fixed here, before any run, per site policy (IC10.6), for the case
the policy decides: J's scope is not established within the bound,
because IronAFS stayed down or came back too late. Where IronAFS comes
back in time to establish J's scope within the bound, J completes with
its scope under either policy. That completion is recorded apart from
any access. An access by J is then classified as IC3 orders it. The
kind of operation comes first: a handle operation on a handle J was
passed uses that handle's grant (IC3.5), and a release of a passed
handle is a binding operation (IC3.6). A caller operation takes step
2: it is refused under RC11 only on a channel candidate's shared binding,
once J's live membership is established at AE-F, a fresh lookup
through a passed directory included (IC3.9); otherwise step 2 gives
it a member's result (IC3.1, or one of its other refusals). The token
rows (IC3.4, IC3.10) apply only after a context is selected. For the
case the policy decides: under policy
"run without AFS credentials": **J's first fresh request is classified
by the facts at that access: refused (RC5) while its scope does not
exist; refused (RC13) where its scope has since been made and J is in
no scope. Where J has since been admitted, the startup classification
has ended (IC5.7) and IC3's full order applies to a member: step 2's
refusals first (RC7 on another scope's channel, as for a lookup
relative to a directory passed from that scope, IC3.9; RC11 on a
channel candidate's shared binding), IC3.1 only where none of them
holds, and the token rows (IC3.4, IC3.10) after that. It is never
attributed to the default context.**
Under policy "refuse": **J's start is refused within the bound, no J
exists, and what is observed is the refusal, its time, and that no
process, scope or grant of it survives.** Under both: **O's first
request is attributed to the default context.** A third process is
classified where a route has per-scope bindings (K2): **L**, a member
of a live scope whose caller operation reaches the shared binding; it
is refused, never attributed to the default context. The reason
follows what the daemon established at AE-F, not what the harness
knows of L: RC11 where it established L's membership; RC2, RC3 or RC4
where its read failed, was not tied to the requester, or was not
current and consistent; RC12 where the read of L's namespace
succeeded, was tied to L and is current and consistent, and nothing
attested links that namespace to a live scope or to none, no other
condition deciding the result. A caller established as meant for a scope
that exists, and as a member of none, is refused under RC13. What
differs by route is the evidence, and where the note has none the
discriminator is marked MISSING. A route with a MISSING discriminator
cannot be supported for scopes until one is found and measured; B looks
for it (IC5.7). Where the fact of admission, or of live membership, is
missing for a caller whose reads all succeeded, were tied to the
requester and are current and consistent, and no other condition decides
the result (a requester established as a live member on a channel
candidate's shared binding is RC11), the refusal is RC12. A read that
failed is RC2, a requester that could not be shown RC3, and a stale or
inconsistent observation RC4.

| Route | Independent evidence that J was meant for a scope | What exists after IronAFS was down | The discriminator between J and O |
|---|---|---|---|
| R1, R2 (a hook in the PAM session stack) | The site's PAM configuration for that service, a root-owned file | Whatever the stock modules of the same stack made: a logind session and its scope where `pam_systemd` registered one (INSPECTED, note §2.6), a session keyring, an audit session id. The IronAFS hook made nothing. An existing module in this position returns success, having made nothing, when its filesystem is not running (INSPECTED, note §1.3), so "the login succeeded" shows nothing | MISSING. Every login has those groupings, configured or not. What is needed, and not in the note: something the daemon can read afterwards that says which service's configuration a session came from (OP-24). Alternatively the site's policy is "refuse": the hook's line fails the login when IronAFS is down, and no J exists. Which control field does that is INSPECTED (note §3.2) |
| R3 (a per-user listener on session events) | A site policy that names which sessions are scoped, since no line in the login path does | The session's scope, where the session was registered. The listener may have been told nothing: some session classes start no user manager, and one registers no session (INSPECTED, note §2.6) | For a registered session: the session's own properties, read for the caller's pid from the session manager (a lookup by pid or by process reference is INSPECTED, note §2.6). Whether those properties are enough to say "scoped by policy" is not in the note (OP-24). For an unregistered session: MISSING; such paths are unsupported |
| R4 (a scheduler's hook) | The scheduler's own configuration, and, where a site scopes some jobs and not others, the site's policy that says which | The scheduler's grouping of the job, which on most systems is a kernel grouping the scheduler made (INFERRED, note §3.4), whether or not IronAFS's hook ran | "The caller is in a grouping the scheduler made for a job" shows that it is a job, not that the site meant that job for a scope. Two cases. (a) **Every job is scoped:** the design restricts the feature to schedulers so configured, names that restriction (PR3), and "is a job" is then the discriminator. (b) **Some jobs are scoped:** the daemon needs attested evidence tying this job to the policy that scopes it; nothing in the note supplies it (MISSING; OP-24). Under (b) an ordinary job, **Oj**, must be attributed to the default context like O. Whether the daemon can read the grouping for a pid, and whether a hook under the owner's uid is inside it, is NOT VERIFIED (note §3.4). B measures both on the scheduler OP-7 names, and classifies Oj where that scheduler supports (b) (IC10.7) |
| R5 (the user starts a scope) | None from the site. The evidence is the user's own act through the entry point | With IronAFS down, the entry point cannot establish anything, so it must refuse to start a scope, or start the command with no AFS credentials; either way no J is created as a scope member. After a restart, an earlier user-started scope survives only if a system component, acting on the user's request, made a grouping that still exists (a new scope made through the user's service manager is one such, INSPECTED, note §2.6) | Between "a grouping made for a scope" and any other grouping the user's service manager made: MISSING. For K3 alone, with no kernel grouping, nothing survives a restart: every member then looks like O. That fails IC13.6 unless the members are refused (RC8), and nothing in the note lets the daemon know they were members. So R5 is supportable only where a surviving, attested grouping exists; with K3 alone it is not |
| R6 (stock modules only) | The site's PAM configuration for the stock module | What the stock module made, for example a private mount namespace (INSPECTED, note §2.7). No IronAFS mount is in it; a new mount namespace starts with a copy of its parent's mounts (INSPECTED, note §2.1), so J sees the shared mount | For K2: MISSING. J's requests arrive on the shared connection like O's. For K1: as R1 |

**The shared binding under a channel candidate (K2).** J, O and L can
all arrive on the shared connection, so the connection cannot tell them
apart. Telling J from O needs the row's discriminator above. Telling L
from O needs evidence that the caller is a member of a live scope, read
for the caller on the shared binding: for K2 that is a fact about the
caller's namespaces, obtainable only by a lookup by pid (AE-F's
shared-binding case; the daemon's row of section 5), with section
10.2's unsupported steps (MISSING as a documented guarantee). Every
served decision on the shared binding that uses either kind of evidence
is behind T-C8's gate (IC16.1; DF7).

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
falsified, and the run does not pass. Under policy "refuse", with J's
scope not established within the bound, there is no J to read: the
observation is that the start was refused within the
bound and left nothing, and step 4 still runs for O. Where the route
has per-scope bindings, L reads the file through the shared mount; the
read succeeds: falsified (RC11). With J's scope already live and a
process meant for it not yet admitted, that process reads the file.
The required result is three observations together: the recorded
RC13 refusal; no outbound call for that request under any identity;
and O's read succeeding under the default context. A read error alone
does not show it, since a call sent under the scope's token would be
denied this file as well: any outbound call for the request
falsifies, as a successful read does. The same with IronAFS slow (IC10's
time bound passes) and with IronAFS crashing during the
scope's making. For R5: with IronAFS down, the entry point is run; the
command it starts reads the file; the read succeeds: falsified. And: a
user-started scope is running, IronAFS restarts, a member reads the
file; the read succeeds under the default token: falsified.

**Stages.** B decides whether a discriminator with M1 to M6 exists for
each candidate and route, with a stub in place of IronAFS and with each
classified access recorded as an attributed context on the test mount.
D runs the observation above on the built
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
| PI1 | Children inherit the scope | §1.3, INSPECTED | open | B, D | IC5.1 |
| PI2 | A user starts one without privilege (`pagsh`) | §1.3, INSPECTED | open; section 7.2 says what R5 lacks | C (R5; PR9), D | IC5.2, IC14.5 |
| PI3 | A scope holds one token per cell, and tokens for many cells. A new token for a cell replaces the old one in that scope; a second identity in the same cell needs a second scope | §1.3, INSPECTED | open | B, D | IC3.1, IC6.1 |
| PI4 | No process, root included, can be moved into an existing one; a scope is entered when it is made | §1.3, RELAYED | open | B | IC5.2, IC15.2 |
| PI5 | `tokens` shows, and `unlog` discards, only the scope's own (INSPECTED for one client; the other's pages do not mention PAGs, INFERRED from absence) | §1.3 | open | D | IC6.1, IC6.5 |
| PI6 | Each login of one account is kept apart (the PAM module isolates each login; one site says so of its own systems) | §1.4, INSPECTED; one site RELAYED | open | B, D | IC12.1 |
| PI7 | An administrator's second identity by a deliberate act: start a scope, authenticate, work, discard, leave | §1.4, INSPECTED at two sites | open | B, D | MIN1 |
| PI8 | Per-job credentials in a batch system. A PAG per job is documented for two schedulers; for the others the pages do not say where the token is kept | §1.4, §3.4, INSPECTED; PAG use elsewhere NOT VERIFIED | open | B, D | MIN2 |
| PI9 | A background job that outlives logout keeps its tokens, by a wrapper the site documents | §1.4, INSPECTED | open | C, D | IC5.4 |
| PI10 | A service with its own identity. The sites' practice is documented; the effect they give (the service shares no tokens with other processes of its uid) is their report | §1.4: INSPECTED for the practice, RELAYED for the effect | open | C, D | IC5.6, IC12.1 |
| PI11 | Across `su`, `sudo` and set-uid programs there is no single documented behaviour. A site says a set-uid program can use the token of the PAG it inherited | §1.3: mixed; that statement RELAYED | open for crossings that keep the uid; **knowingly missing** for use of a scope's credentials by another uid, which O22 point 1 forbids outside handle delegation (IC5.3; PR3) | B, C | IC5.3 |
| PI12 | End of life differs by client and layer: two hours after the tokens expire or are discarded; at the last process's exit; at session close | §1.3, INSPECTED | open | C, D | IC5.4 |
| PI13 | A service acting for several users installs the right token before each operation | §1.4, RELAYED; NOT VERIFIED beyond the posts | open | C | IC6.2 |
| PI14 | Containers each with their own tokens (a report that they were shared, and a view that they should not be) | §1.4, RELAYED | open | B, C | IC12.1 |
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
| MIN1 | **An administrator's second identity.** A user whose account holds a token for a cell uses it; starts a scope by a deliberate act; obtains a second AFS identity for the same cell in it; and uses both at once through `/afs`: each identity is allowed what its own rights allow and denied what they deny. Ending the scope ends the second identity's use. The first identity works before, during and after | Its lifecycle through a test mount: as attributed contexts in an observation arm, and as distinct allowed and denied results in a served arm, with stand-in identities (N3); with the entry and membership measurements IC5.2 and IC15.2 ask for the candidate | The same through the test cell, with real identities |
| MIN2 | **Per-job credentials for a supported batch scheduler.** Two jobs of one account run at once on one host with different AFS identities for one cell; each uses its own, with distinct allowed and denied results. A job's scope ends with the job. A job started while IronAFS was down never gets the account's default context (section 7). An ordinary process of the account still gets it | The same observations on the scheduler OP-7 names: two concurrent jobs, a down-start job, an ordinary control and cleanup, in both arms, with stand-in identities (N3); with section 7's classifications and IC10.6 and IC10.7's outcomes | The same through the test cell |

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
and MIN2 are met as the owner accepted them; every supersession the
trace names is carried or already accepted; and each DF1 argument that
touches what the design claims has, as DF1's ruling requires (13.7), a
disposition that is proof (13.7, "DF1's carrier", property 3) on each
part of the scope C chooses (its routes, platform rows and properties,
as IC18.1 counts them, and IC15.4's paths), for every candidate the
design uses there. That proof, and DF7's decision where the design
relies on a served arm on a shared binding, reach C as 13.7's "DF1's
carrier" requires (DF1c). It closes with the ADR
change, which includes the superseding ADRs for C8 point 1 (T-C8) and
O23 (T-O23); the chosen design's trace and inventory; D's issues filed
with every D-owed criterion attached; the enablement gate's issue open
(section 12); each DF1 argument closed, as "DF1's carrier" requires,
for every candidate and every part of a scope the design does not
claim, each part keeping the proof, the exclusion (noted beside the
proof where both reach it) or the open question its evidence gives;
DF7's issue closed, as "DF1's carrier" requires; each part of a B
measurement that has not run and that C no longer needs recorded "not
run", with its reason, in a B issue that serves only candidates or
parts C does not choose and in one that also serves the chosen scope
alike, and so too a measurement of a part C chooses that proof
independent of it has made unnecessary there, where no "result: C" row
of the chosen candidate needs it; every executed result kept; and each
of those B issues closed once what its acceptance asks of the parts
that ran holds, their results' reviews closed (IC16.2;
`docs/workflow.md` §6), and every part it serves that has not run has
its "not run" (13.7, "DF1's carrier", property 3; changed in the
split's minors: "once its measurement on every part it serves has run
or has its 'not run'", which left the reviews implicit); and
the comparison: C's reviewers verify the reviewed
copy against the sha256 in A's review record, C brings it up to date
with the accepted design, and it lands with the decision (#276, outcome
3; #275, "Done when"). It describes the design. It makes no operational
claim: each of those waits for D's evidence for the row it names
(IC19.1). Changed in the split of DF1's carrier: the entry asked for
the chosen candidate's DF1 record closed as 13.7's table gave it, and
DF7's issue closed "accepted" where that candidate relies on a served
arm on a shared binding, and the close for every other DF1 record
closed (the deferral
rows' fixes, the redesign of DF1's carrier and its fix rounds 1 and 3);
before them, C's issue carried DF1's dispositions. Those are DF1c's
input. Changed in fix round 1 on the split of DF1's carrier: the entry
asked that each DF1 argument that touches the chosen candidate be
settled, which reached parts of its scope C does not choose, and tied
DF7's decision to the candidate, not to what the design relies on;
and the close named DF1's arguments for other candidates alone, not DF7's
issue, nor the B work a positive C no longer needs, whose rule (fix
round 3 on the redesign of DF1's carrier: "not run", with why, and the
executed results kept) the split had removed. Changed in fix round 2
on the split of DF1's carrier: the close gave "not run" only to a B
issue that serves only candidates or parts C does not choose, not to
the unrun part of one that also serves the chosen scope, nor to a
measurement that independent proof made unnecessary, and said nothing
of when such a B issue closes; and it kept each part's proof,
exclusion or open question as if one ruled out the others (fix round 3
on the redesign of DF1's carrier kept both a proof and an exclusion
that reach one part).

D's issues are filed here, after the positive decision and not before.
Each is filed with its blocker links to its suppliers, and with the
links 13.7's link rule gives it to the deferral issue of each row of
13.7 it consumes, where that row is a deferral. A D issue whose work
produces a row's outstanding proof needs only the decision to defer: it
is not blocked by that row's deferral issue, and names it in its body.
The enablement gate's issue (section 12) is blocked by the deferral
issue of each of DF2, DF3, DF4 and DF5a that remains a deferral after
the owner's choice on OP-4, whether or not that issue is still open
when the gate's issue is filed.
DF5b's issue blocks D's M3 qualification issue, not the enablement
gate's. How a D issue relates to DF1 is DF1c's (13.7, "DF1's
carrier"). 13.7's "The link rule" gives each of the others.
No D issue exists before
C, and nothing that falls due before C (13.7) requires one. Changed in
the link rule: this paragraph gave every D issue a blocker link to the
deferral issue of each row it consumes, which would hold the work that
produces the proof. Changed in fix round 1 on the link rule: the
enablement gate's issue was blocked by "the deferral issues whose proof
a row it enables needs", which put DF5's M3 evidence on it; DF5 is now
DF5a and DF5b (13.7), and the gate takes DF5a alone. The sentence on
DF1's blocker is added. Changed in the redesign of DF1's carrier (a
minor of the reads of 5d3bb3b): the gate's fields were set "as far as
their proof is still open", and are now set for each row that remains
a deferral, open or closed. Changed in the split of DF1's carrier: the
sentence on DF1 blocked the first D issue of each candidate with a
positive C by DF1's deferral issue (fix round 1 on the link rule), and
then said that no D issue is blocked by DF1 and that a D issue names
the chosen DF1 record (the redesign of DF1's carrier); both are DF1c's
input.

### 9.4 C, a bounded no-go (IC18; F20)

Entered after A closes, or after any B work. It is valid only if it does
all of these.

| Ref | Requirement |
|---|---|
| IC18.1 | It names the routes, platform rows and properties it excludes: by K and variant, by R, by L37 row, and by criterion |
| IC18.2 | For each, it gives one of two grounds, and says which. **Contradiction:** reviewed evidence, from a primary source or measured, shows a criterion cannot hold for that candidate. **An owner's cost decision:** the owner decides, with the evidence recorded, that a route's deployment cost is not worth it. The route need not have been shown to work first; the decision records what was and was not established. A **missing measurement**, or a **missing documented guarantee** (section 10), alone is never a ground: that is the undecided outcome |
| IC18.3 | It is bounded: it says nothing about a candidate, row or property its evidence does not reach, and it names what new evidence would reopen it (a kernel or FUSE protocol change, a new documented interface, a C41 "Revisit if" trigger) |
| IC18.4 | It keeps every executed result. Each B experiment and arm that did not run gets its own reasoned disposition: "not run", with why it was no longer needed. Only on this route may B be skipped altogether, with the reason recorded |
| IC18.5 | It leaves one named open issue holding the reopening trigger, and lands the comparison as the user-facing explanation (#276, outcome 3) |

**Falsified by:** a no-go that excludes a candidate on a NOT VERIFIED
fact; that covers a row or route with no evidence; that presents a
missing measurement or a missing guarantee as a contradiction; that
drops an executed result or an unrun experiment's disposition; or that
leaves no open issue.

Evidence in hand today reaches only this far: K4, K1-kr as a lookup and
K1-gl are excluded on the note's facts (section 3). No other candidate
is excluded.

Changed in the DF1 seat's record: IC18.2 and the falsifiers above name
a missing guarantee beside a missing measurement (13.7, "DF1's ruling").

A no-go that records R2 as not eligible (IC10.1) or excluded on
evidence from DF6's (1) or (2) relies on DF6's evidence: 13.7's "The
link rule" says which issue gets DF6's field, and, where the owner
declines N2, that its issue names the research note's record of that
evidence (IC10.2). Changed in the judgement on the deferral seats' conditions: this
pointer is added.

On this outcome, B skipped altogether included (IC18.4), each DF1
argument, for each candidate and each part of its scope, and DF7's
issue, with the served arms' B issues it blocks, are closed as 13.7's
"DF1's carrier" requires (DF1c). DF1c's design is accepted before the
experiment plan, and so before A closes and this outcome can be
entered (section 11).
Changed in the split of DF1's carrier: the redesign of DF1's carrier
and its fix rounds gave here each DF1 record's dispositions, DF7's
administrative closure and the order of its closures; those are DF1c's
input. Changed in fix round 1 on the split of DF1's carrier: this
paragraph named "DF7's decision as each candidate consumes it", not
DF7's issue, and did not say that the carrier's design is accepted
before this outcome, B skipped included. Changed in fix round 2 on the
split of DF1's carrier: the note of fix round 1 left out two other
changes that round made here. This paragraph named "DF1's arguments",
not each DF1 argument for each candidate and each part of its scope;
and it did not name the served arms' B issues that DF7's issue blocks.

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

Cases this document can already see: a "result: C" row for the
candidate that would be chosen has no executed result because its venue
or supplier does not exist (no installable scheduler for MIN2's
measurement, OP-7; no supersession for a served arm, DF7; no attested
install for IC6.7's agreement measurement); or section 10's argument
needs a
guarantee that no primary source states, for every candidate still
open, and a clean experiment cannot stand in for it (F5, F6). Changed
in the split of DF1's carrier: DF7's case said its issue is then
closed as not accepted by the owner (the deferral rows' fixes), and
fix rounds 1 to 3 on the redesign of DF1's carrier added that DF7's
issue holds neither C's issue nor this outcome, its administrative
closure and the order of its closures; those are DF1c's input.

A missing guarantee alone gives this outcome for each candidate the
open argument touches, and never a bounded no-go. A no-go for that
candidate needs other reviewed evidence that a criterion cannot hold
for it, or an owner's cost decision (9.4; IC18.2). Added in the DF1
seat's record (13.7, "DF1's ruling").

On this outcome each DF1 argument, for each candidate and each part of
its scope, and DF7's issue, with the served arms' B issues it blocks,
are closed as 13.7's "DF1's carrier" requires (DF1c), whose design is
accepted before the experiment plan, and so before this outcome
(section 11).
Changed in the split of DF1's carrier: the redesign of DF1's carrier
and its fix rounds gave here each DF1 record's dispositions; those are
DF1c's input. Changed in fix round 1 on the split of DF1's carrier:
this paragraph named "DF7's decision as each candidate consumes it",
not DF7's issue. Changed in fix round 2 on the split of DF1's carrier:
the note of fix round 1 left out three other changes that round made
here. This paragraph named "DF1's arguments", not each DF1 argument for
each candidate and each part of its scope; it did not name the served
arms' B issues that DF7's issue blocks; and it did not say that DF1c's
design is accepted before the experiment plan, and so before this
outcome.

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
**A missing guarantee is never a no-go.** For a candidate an argument
that lacks a guarantee touches, a positive C needs the guarantee found
at a primary source, or the design showing that it does not depend on
it. The missing guarantee alone gives the undecided outcome for that
candidate (9.5). A bounded no-go needs other reviewed evidence that a
criterion cannot hold for it, or an owner's cost decision (9.4;
IC18.2). This holds for every "Status in A" below. Added in the DF1
seat's record (13.7, "DF1's ruling").

**Two open steps are not missing guarantees.** 10.2's lookup step 1
and K2's channel step 2 wait for B's measurement, which can be
obtained; neither was asked of the gathering. C treats either as
unobtainable only on 9.5's own terms, as any measurement. The rules
above still hold for both: a clean run supplies no missing guarantee
(IC16.4), and B's entry measurements alone do not establish K2 step
2's property, that only a member can cause a request. That stays a
design argument (AE-F; IC9.6), which B's measurements attempt to
falsify. Changed in fix round 1 on the DF1 seat's record: the rule
above spoke of every open argument, and so treated these two steps as
missing guarantees.

The facts below are the note's, with its labels. The controller checks
each at its primary source before a design relies on it
(`docs/workflow.md` §2). The note's "Checked" section records the
controller's check of 25 facts of the note's first draft (6c7bdc9), and
its later checks of 2026-11-30 (OP-17). The first check, and the
refute-first rounds, have ended. The note's §2.12 records the DF1
gathering of 2026-11-30: two families read these facts, and OP-5,
OP-6, OP-8, OP-21, OP-25, OP-26 and OP-29, at primary sources, and the
controller checked the quotes §2.12 marks "checked", not every quote
the gathering relies on. Coverage of the facts below, proposition by
proposition (changed in fix round 2 on OP-17 to add the later checks,
and in fix round 1 on the DF1 record to split G5 and G8 by
proposition):

- **Checked by the controller and unchanged since:** G1; G2 apart from
  its three conditions.
- **Checked by the controller on 2026-11-30, at the pages §2.12
  cites:** G4's sentence on the pidfd form; G5's first sentence (the
  credentials are those in effect at `connect`, `listen` or
  `socketpair`); that G6's constants are absent from the released man
  pages; G8's sd-login(3) sentence, that session ids are never reused
  while the machine is online. Nothing else in G5 or G8.
- **Quoted by both DF1 gatherings, not checked by the controller:**
  G2's three conditions; G3; G4's sentence on the socket forms; G5's
  third sentence, that a connected socket can be passed to another
  process (both quote unix(7) on passing a descriptor); G7's first two
  sentences; G8's first sentence (pam_systemd(8)); the premise of G8's
  audit case, that logind takes an audit session id already set as its
  own (systemd-logind.service(8)); G9's "a POSIX session id is the
  leader's pid".
- **Not reached by the gathering or the controller:** G6's presence in
  the header (headers were outside the gathering's hosts); G6a; G9's
  key-serial bound and audit session id, whose cited pages neither
  gatherer fetched. The note's author read each; no one else has.
- **Inferences:** G3a, the second sentence of G5, the last sentence of
  G7, the conclusion of G8's audit case, and G10 are INFERRED. The
  gathering found nothing that changes them.

The list above describes the DF1 gathering and its original controller
checks. The controller later checked G2's three conditions, G3, G4's
second sentence, G5's third sentence, G6's presence, G6a, G7, G8's first
sentence and audit case, and G9 at the sources recorded in the note's
“Checked” section and the [OP-17 verification record](../reviews/2026-12-03-276-op17-verification.md).
The checks preserve each proposition's evidence limit and the open
DF1 arguments. 10.3's steps 4 and 5 rely on G5's third sentence.

### 10.1 What is documented

| Ref | Fact | Label and place |
|---|---|---|
| G1 | A pidfd is a stable reference to one process and cannot be confused by later reuse | INSPECTED, note §2.2 |
| G2 | `pidfd_open` takes a number. The page guarantees the number was not reused only for a caller's own child, and only if three conditions on the child-exit signal and on reaping hold | INSPECTED, note §2.2, §2.9 |
| G3 | An open descriptor for `/proc/<pid>` never acts on a later process with the same number. The statement is on the kernel's `/proc` page, not on proc(5) or proc_pid(5), and says such operations "usually fail with ESRCH". (ESRCH is the error for a process that does not exist; that gloss is this document's, not the page's.) Changed in fix round 2 on OP-17: where it is, and the word "usually", are added from the DF1 gathering. Changed in fix round 1 on the DF1 record: the quote is now the page's own words | INSPECTED, note §2.2, §2.12 |
| G3a | So the reuse race is in the first open by number, and later reads through a held descriptor are not exposed to it | INFERRED, note §2.2 |
| G4 | libsystemd's lookup by pidfd is documented as free of the recycling race inside the lookup; its socket forms are documented as not for authorisation | INSPECTED, note §2.6 |
| G5 | Peer credentials on a socket are those in effect at the peer's `connect` (or `listen`, or the `socketpair` call). They name no later holder. A connected socket can be passed to another process | INSPECTED; "no later holder" INFERRED; note §2.9 |
| G6 | Two socket option constants, named for a peer pidfd and for passing one, are in the public header from v6.5. They are absent from the released unix(7) and socket(7), Linux man-pages 6.19 (2026-02-08), and no allowed page gives their kernel version. Changed in fix round 2 on OP-17: the second sentence is added from the DF1 gathering. Changed in the minors fix on b6a0989: the absence was labelled INSPECTED; a page's silence has no words to quote, so under note §2.12's rule it is NOT VERIFIED, and the controller's check of it is recorded apart | INSPECTED for presence, note §2.9; the absence NOT VERIFIED (both gatherings), note §2.12; the controller checked the absence in unix(7) and socket(7) at source |
| G6a | What they do was read only in a documentation patch under review: the first returns a pidfd for the process the peer-credentials option reports. That such a pidfd has no acquisition race is inferred from that description | RELAYED; INFERRED from it; note §2.9 |
| G7 | A FUSE connection lasts until the daemon dies or the filesystem is unmounted, and outlives a lazy unmount while references remain. A copied or bound view is the same connection | INSPECTED; the last sentence INFERRED; note §2.1 |
| G8 | A logind session id is given once per boot. sd-login(3) states it more strongly: session ids "are never reused as long as the machine is online". Where auditing is available and an audit session id is set, logind uses that id as its own (INSPECTED, note §2.5); the no-reuse statement then rests on systemd's word, not on a documented property of the audit counter (INFERRED, note §2.12). Changed in fix round 2 on OP-17: the stronger quote, the controller's check of it, and the audit case are added | INSPECTED, note §2.6; the sd-login(3) sentence INSPECTED and checked by the controller, note §2.12 |
| G9 | A key's serial number is unique for the key's lifetime (INSPECTED). That it may be issued again after the key is gone is INFERRED. A POSIX session id is the session leader's pid (INSPECTED); that it can be reused after the session ends is INFERRED. The audit session id is an unsigned 32-bit number, assigned serially with each new login (INSPECTED). Whether children inherit it, and what happens when the counter wraps, are NOT VERIFIED. Changed in fix round 1 on OP-17: the row gave three labels for these facts, and now labels each proposition. Changed in fix round 2 on OP-17, from the DF1 gathering: keyrings(7) calls the serial "a unique integer handle" and gives no lifetime or reuse; the bound "for the key's lifetime" is on the kernel keys page only, which no gatherer fetched. No fetched page documents the audit session id's width, assignment, uniqueness or lifetime, and no gatherer fetched the ABI file the note cites. Both statements so rest on the note's author's reading alone. The POSIX session id is now quoted by both gatherings (credentials(7)). No label is changed | Each sentence's own label; note §2.3 to §2.5, §2.12 |
| G10 | A process holding a stable reference still reports its current grouping when asked, not the one it had earlier | INFERRED, note §2.2 |

The DF1 gathering (note §2.12) changed no label in this table. It
changed the text of G3, G6, G8 and G9, as each row says. For G1, G2,
G3a, G4, G5, G6a, G7 and G10 it found nothing that changes the row.

### 10.2 Attribution on the filesystem path (IC4.1, IC4.2; F6)

**For a candidate that reads anything by the header's pid (K1, and K3's
matching step).**

| Step | What must hold | Documented support |
|---|---|---|
| 1 | The number in the header names the requester in the namespace the daemon reads in | None: which kernel value it is, and in which pid namespace, is NOT VERIFIED (note §2.1). A measurement B owes, not a guarantee |
| 2 | The reference the daemon obtains from that number names the process that held the number when the request was issued | **None.** G2 and G3a place the race exactly here. No documented guarantee was found that a pid stays allocated while a request its process issued is outstanding (not in the note: OP-5). MISSING |
| 3 | What is read through the reference is one consistent answer about that process's membership | **None beyond a single read.** G1 and G3 say every read is of the same process. They say nothing of consistency between two reads: the process's grouping can change between them (INFERRED, note §2.2). G4 covers the recycling race inside one lookup of one value (the session, by pidfd). It is not a statement about the instant at which a changeable membership is observed: the note says the pidfd form does not remove a membership that changes after the lookup (INFERRED, note §2.6). So a step that needs one value from one read, G4's lookup included, rests on that read returning one value as of one instant, which the note states for no file and for no lookup (OP-26). A step that needs several values has no documented snapshot or validation: MISSING |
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

**Status in A:** not complete for K1 and K3, at steps 1, 2 and 3. Step
3 is open for every variant, in one of two ways. A variant whose step
is one read of one value still rests on that read returning one value
as of one instant, which the note does not state per file (OP-26);
G4's lookup is not exempt, since G4 is about recycling inside the
lookup. A variant whose step needs more than one value has no
documented snapshot or validation. The argument completes only if both
of these steps, 2 and 3, are shown at a primary source and passed by
the security review (changed in fix round 1 on the split of DF1's
carrier: "both of these", which could be read as step 3's two ways; the
redesign of DF1's carrier read it as steps 2 and 3, by the obligations
that follow, in a list the split removed). For step 2: a guarantee is found (OP-5); or the design obtains
nothing that selects the context from a number after the request
arrives; or the design shows, from documented facts, a check that
detects every case in which step 2 fails, and refuses (RC3). For step
3: the variant's own obligation, single-read or multi-read, as DF1
lists it per variant. An experiment can show the argument false. It
cannot show it true.

**For a candidate that uses a channel (K2).**

| Step | What must hold | Documented support |
|---|---|---|
| 1 | The connection a request arrives on is the scope's own, and stays so | G7 for the connection's life. A copied or bound view is the same connection, so a view is not a scope. G7 does not say which scope's mount a descriptor was attached to when it was handed to the daemon, or that no other copy of it is held: IC9.6 |
| 2 | Only a member can cause a caller operation to arrive on it | **None.** There are four ways a non-member's request may arrive. Three are the note's (§2.7): entry into a namespace the account made; a path through `/proc/<pid>/root`, subject to FUSE's own admission rule, whose outcome is partly NOT VERIFIED; and the scope's mount appearing in another mount namespace by propagation, which depends on the propagation type of the mount it is made under (NOT VERIFIED on a tier-1 host). The fourth is not in the note (from C7 and C18): a lookup relative to a passed directory. MISSING; B measures the first three (IC5.2) and the fourth is IC3.9 |
| 3 | A request outstanding when the scope ends, or when the feature is withdrawn, is not answered under it | C16's submission check, for an end the core records (IC4.3 case (c)). What the kernel does with requests outstanding on a connection at unmount or abort is not in the note (OP-25) |

**K2's lookup on the shared binding.** A K2 design leaves the shared
binding in place, and there it must tell a process meant for a scope
(J) and a member of a live scope (L) from an ordinary process (section
7.2). The evidence for L is the caller's namespace membership, read by
the header's pid. The evidence for J is not that: it is the route's
evidence of intent (section 7.2; the daemon's row of section 5), found
for the same pid. Both are
reads by pid after the request arrives, so the first table of this
section applies to it in full, with the namespace membership as the
value read: step 1 (which process the number names), step 2 (no
guarantee against reuse of the number: a replacement process can be
inspected in the requester's place), step 3 (a membership that changes
between the request's arrival and the read, or between two reads) and
step 4. AE-F fixes the authorising observation for it. None of those
steps has more support for K2 than for K1.

**Status in A:** not complete for K2. On a per-scope binding, at step 1
of the channel table in part: G7 establishes that a connection stays
the same for its life; which mount a descriptor was attached to when
it was handed over, and that the daemon alone holds it, are not
established by G7 and need a documented argument per route (IC9.6).
And at step 2
of the channel table: an entry question, not a reuse race. On the
shared binding, at steps 1 to 3 of the lookup table, for the lookup
above. F6 applies to K2 through both, and through step 3 of the channel
table.

### 10.3 The control path (IC4.4, IC6.6; F5)

| Step | What must hold | Documented support |
|---|---|---|
| 1 | The daemon knows which process connected | G5: the pid, uid and gid at `connect`. The pid is a number |
| 2 | Its reference names that process, without reuse | G6 for the option's presence from v6.5; G6a for its behaviour, RELAYED only. The kernel versions of the tier-1 rows were not gathered (NOT VERIFIED, note §2.11). Not a released, INSPECTED guarantee: OP-6 |
| 3 | The scope it establishes is that process's membership **at `connect`** (AE-C) | **None.** A reference gives the process; by G10 a membership read through it is the membership at the read. A process can connect in scope A and be in B when the daemon reads. Nothing in the note binds a later membership read to the time of `connect` (OP-21). MISSING |
| 4 | The connection is used only by that process, or under a defined delegation; each command is one sender's, whole | **None for the first half:** G5 says a connected socket can be passed, and the credentials name no later holder; on a byte stream nothing read says who wrote which bytes of a frame (`local-ipc.md` 5.1.1, 5.1.2). The second half is IC6.6's |
| 5 | A private reply, part or event is read only by the requester | **None.** A holder of the connected socket can read from it (G5). MISSING (OP-29) |

**Status in A:** not complete for any candidate, at steps 2, 3, 4 and 5.
Settling step 2 (OP-6) does not settle step 3. IC4.4 therefore requires
refusal wherever step 3 cannot be shown (RC4), and IC6.6 gives a held
connection no exception. A B experiment plants the live-opener move, a
reuse, a transfer and an opener's exit; a clean run closes nothing.

### 10.4 Membership that changes during a request (IC4.3; F6)

By G10 only "the scope at the read" can be known. IC4.3 therefore fixes
AE-F as the authorising event and fixes the result on each side of it.
What the design still owes, as argument: that every way a process's
grouping can change is an authorised entry, the process's own act
(IC15.1), or an act IC15.2 already fails; and, for each way a membership
can end, whether the core records it and how. B measures which changes
each grouping allows. It plants a change before and after AE-F, and a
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
| A logind session id (K1-cg) | Given once per boot (G8) | The daemon's map; processes abandoned in the old scope (INFERRED, note §2.6) | Not within one boot, by G8 | Complete within a boot, for the id, on G8. The controller checked one statement of G8 on 2026-11-30: sd-login(3)'s, that session ids are never reused while the machine is online. Its check covers that statement only. G8's first sentence and the premise of its audit case (logind takes an audit session id already set as its own), which fix round 2 on OP-17 added, are quoted by both gatherings and not checked by the controller (section 10's opening; changed in fix round 1 on the DF1 record). What the id maps to after a restart is IC13.6's. An end the daemon misses while it keeps running, with the id never reused and a process left in the abandoned grouping, is not a reuse question: IC5.4 owns it, and nothing here argues it |
| A cgroup path (K1-cg) | Not in the note | The daemon's map | Not in the note | Open: OP-8. No argument |
| A POSIX session id (K1-ps) | The leader's pid (INSPECTED, G9); the session lasts while it has a process | The daemon's map; a queued request | Reusable after the session ends (INFERRED, G9) | No guarantee against reuse. The design must show detection; otherwise the variant fails IC5.9 |
| An audit session id (K1-au) | An unsigned 32-bit number, assigned serially with each new login (INSPECTED, G9). What happens at wrap, and whether children inherit it, NOT VERIFIED (G9) | The daemon's map | NOT VERIFIED: the wrap is open | Open: no argument possible on the note's facts |
| A security label (K1-lb) | Not gathered | — | Not gathered | Open: OP-13. No argument |
| A keyring serial (K3's marker) | Unique for the key's lifetime (INSPECTED, G9) | The daemon's map | Reusable after the key is gone (INFERRED) | As the POSIX session id |
| A namespace's identity (K2) | A namespace lives while a process is in it (INSPECTED, note §2.7). What identifies it, and whether that can be reused, is not in the note | The daemon's map; a view held open | Not in the note | Open: OP-8 |
| A FUSE connection the daemon holds a descriptor for (K2) | Until the daemon dies or the filesystem is unmounted (G7) | Requests queued on it; the daemon's descriptor | The daemon's descriptor goes on naming the same connection, which may be dead. G7 gives the connection's lifetime; it does not say a held descriptor keeps a connection alive through every teardown | Complete for "the descriptor never names another connection" (INFERRED). Not for liveness: the design shows how a dead connection is noticed (OP-25) |

The daemon's own context ids are daemon-issued (C40 point 1) and can be
made unique within an instance; the argument is about the operating
system's key that maps to them.

**Status in A:** complete for one key and partly for one more; open for
the rest. B attempts the reuse, including the case where only the
daemon's stale mapping survives, and records the first attribution
under the reused key. For a key left open here, the candidate that
uses it owes, at C, one of three: the guarantee found at a primary
source; a design that makes the daemon notice reuse before any
attribution, as the test above says; or a design that does not depend
on the key. A candidate that has shown none of the three at C has no
positive C; it is not thereby a no-go (section 10's opening). Added in the DF1
seat's record. Changed in fix round 1 on the DF1 seat's record: this
sentence made a key's open status a bar in itself; the bar is now the
proof the candidate still owes at C, and both design paths are kept.

## 11. The experiment plan: a separate document

This document does not hold the experiments. The owner decided on
2026-11-30 to split the second deliverable of #276 in two, both inside
#276 (A):

1. **The criteria** (this document). It keeps the review count of the
   undivided document.
2. **The experiment plan**: every deciding experiment's method,
   controls, expected results per candidate, venue, code home and
   review seats; the showing #275's F24 asks for each "result: C" row
   and candidate; and the grouping of experiments into the issues of
   stage B.

What holds for the experiment plan:

- **It is written against these criteria, once they are accepted.** It
  is written fresh, as a redesign, against the accepted revision of
  this document. Each experiment is designed so that it can produce the
  falsifying observation of the behavioural rows (IC1 to IC15, IC17)
  whose Stage column names B, or the measurement such a row owes in B
  where its falsifiers belong to a later stage (IC16.4), and
  nothing in it changes a criterion: a change to a criterion is made
  here, as a named change.
- **It is reviewed as a class S design, on its own count.** It gets the
  class S design review and the security review that #276's acceptance
  evidence 2 sets for A's design document, and a fix-round count that
  starts at zero.
- **#275's rule applies to it.** #275 has the deciding experiments
  reviewed as class S before any experiment code (#275, "Stages", A;
  #276, "Contracts"). So no experiment code is written, and no issue of
  stage B is filed, until the experiment plan has passed its reviews
  and the owner has accepted it. Accepting this document alone starts
  no experiment.
- **It follows DF1c's accepted design.** Its groups for lookup step 1
  and K2 step 2, and what they block, follow the accepted design of the
  carrier design issue (DF1c; 13.7, "DF1's carrier"; IC16.12), so the
  owner accepts that design before the plan. It is due then whether or
  not B is later skipped (9.4), since it gives DF1 and DF7 their close
  on every outcome of C. Added in fix round 1 on the split of DF1's
  carrier.
- **A closes with both.** #276's acceptance evidence 3 is the owner's
  acceptance of the mapping table and its narrowings, the minimum
  positive behaviour, and the experiment plan. This document supplies
  the first two. A is not closed while the experiment plan is not
  accepted. Where this document says "A's acceptance" or "before A is
  accepted" (13.7; section 14), it means the owner's acceptance of
  these criteria, the first of the two: those items fall due then, and
  none of them waits for the experiment plan.
- **What it must keep** is IC16, and through it: T-C8's ruling and its
  two kinds of arm; the expected results this document fixes (IC4.3,
  IC6.6's table, section 7.2, IC10's time bound); section 9.1's minima;
  section 10's rule that an experiment only attempts to falsify; and
  the deferrals of 13.7.

The earlier draft of this document held experiment and group sections
through its second fix round. They are not part of it now. The findings
then open on them are input to the experiment plan; none of them is
closed, or claimed closed, here.

## 12. What D needs: shared prerequisites and per-row evidence (F18, F25)

A mode is enabled, or claimed, on a Linux row only when the shared
prerequisites and that row's own evidence have both passed (#275, stage
D; O46 point 3). One open D issue holds this gate. It is filed with
D's other issues, after a positive C (9.3). It is blocked by the
deferral issue of each of DF2, DF3, DF4 and DF5a that remains a
deferral after the owner's choice on OP-4, whether or not that issue
is still open when the gate's issue is filed (13.7, "The link rule").
A "blocked by" holds the whole
issue, so it cannot say which row needs which proof. The rule of this
paragraph, that a mode is enabled on a row only when the shared
prerequisites and that row's own evidence have both passed, is
therefore an acceptance criterion of the enablement gate's issue, not
a field. DF5b's store and recovery observations are write-path
cases, M3 follow-ups by #275 (PX3): DF5b's issue blocks D's M3
qualification issue, not this gate, and IC3.6's store and recovery
cases are judged there, not among the per-row evidence below. So are
IC3.6's `cancel` cases that need a mutating request, which DF5b also
holds (changed in the deferral rows' fixes: this sentence is added;
they were DF5a's). Changed in fix round 1 on the link rule: this paragraph named
no deferral issue, and did not say where the per-row rule is held.
That round also moved IC3.6's store and recovery cases out of the
per-row evidence below, to D's M3 qualification issue (DF5b), and made
DF5a the only row of DF5's group that blocks this gate. Changed in the
redesign of DF1's carrier (minors of the reads of 5d3bb3b): the
sentence before this one is added, since the note named neither move,
and the per-row list below gains the carve-out it lacked. The gate's
fields were set "as far as their proof is still open"; they are now
set for each row that remains a deferral, open or closed.

**Scoped writes wait for D's M3 qualification issue; read-only
enablement does not.** On a row where the built design lets a process
write under a scope, the mode is enabled there with scoped writes, and
an operational claim for writes is made for that row (IC19.1), only
once D's M3 qualification issue, the consumer of DF5b's proof, has
qualified that row. That is an acceptance criterion of each issue
that enables or claims scoped writes, as the per-row rule is of this
gate's. D's M3 qualification issue is filed no later than the first
issue that enables or claims scoped writes on a row, and each such
issue, other than D's M3 qualification issue itself, gets the "blocked
by" field to D's M3 qualification issue when it is filed; so no such
issue is filed without that field. This gate's issue gets that field
when, and only when, it carries scoped-write enablement, and its
read-only enablement then waits with it. Where it carries none, it
makes no operational claim for writes either: scoped writes are then
enabled, and claimed, in issues of their own, which get the field.
Where read-only enablement is not to wait, this gate's issue carries
no scoped-write enablement. Until D's M3
qualification issue has qualified a row, the mode may be enabled there
read-only, with no scoped write reachable there, on the evidence
below. Read-only enablement, this gate's issue where it carries no
scoped-write enablement, and the D work that produces DF5b's proof are
blocked neither by DF5b's issue nor by D's M3 qualification issue.
Changed in the deferral seats' conditions: this paragraph is added;
the one before it moved the write-path cases to D's M3 qualification
issue without saying that scoped writes wait for it. Changed in fix
round 1 on the deferral seats' conditions: the field went only to "an
issue other than this gate's that enables or claims scoped writes",
which left this gate's issue without it where it carries scoped
writes, did not except D's M3 qualification issue, and gave no time
for the field where that issue is filed later. Changed in fix round 2
on the deferral seats' conditions: an issue that enables or claims
scoped writes could be filed before D's M3 qualification issue, and
got its field only once that issue was filed, so it stood unblocked
between; and this gate's issue fell under the rule for each issue
that enables or claims scoped writes ("this gate's issue where it
does"), yet got the field only where it carries scoped-write
enablement, which gave a claim for writes without that enablement two
rules. The same rule is in 13.7 ("The link rule", DF5b).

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
scopes (MIN1), or the default context and two jobs (MIN2). D repeats
exactly that through a cell, so it needs three principals for one local
account: the account's default identity and two more, each with a file
only it may read. L40 point 3 gives two local users with one principal
each, which is not enough; the fixture's extension is a supplier with
no issue (MISSING). Until it exists, D's real-identity runs cannot be
made. They are not reduced to two principals: with two, either the
default context or the second scope would have no independent result,
and teardown could not be told from fallback.

**Per-row evidence, on that row's booted kernel and architecture** (L37
point 1: Ubuntu 24.04 and 26.04, x86_64 and aarch64, on a qualified
booted build; changed for #555: repeat applicable evidence for each
different build): MIN1 and MIN2 through the test cell; section 7.3's
observation; IC3, IC4 and IC6's tests on the built design, apart from
IC3.6's store and recovery cases and its `cancel` cases that need a
mutating request, which are DF5b's and judged at D's M3
qualification issue (changed in the redesign of DF1's carrier: the
carve-out is added; changed in the deferral rows' fixes: the `cancel`
cases are added to it); IC7.2 and IC7.3's tests on the built token
store, with scopes (C42 point 7's tests: the attempts in flight at a
durable change, a sign-out included, and the restart cases; DF3;
changed in the deferral seats' conditions: these tests are added,
since nothing in this list asked for them); the C15
point 5 gate with two scopes of one uid, with revocation and a failed
purge (IC8.3); IC5.2 and IC15.2's acts; IC10.6 and IC10.7's bound;
IC13.4's marker test; IC11.3's credential-source test, with real
credentials, for each acquisition and renewal route; IC14.5 with the
feature off; IC17's floor on each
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
| P3.b | The default context only on positive establishment; failed lookup, stale membership, revoked binding never establish it; refused or fenced | IC3.2, IC3.3, RC1 to RC13 | + the refusal conditions closed in A, RC2 by three observable failures, RC12 for admission or live-membership evidence that is missing and necessary to the result |
| P3.c | A request whose scope cannot be established is handled as C18 point 4 requires; never a token from an unattested context | IC3.3 | + refusal only (F28), with what a refusal looks like |
| P3.d | `TokenRequired` after authenticated intent; never anonymous | IC3.4, IC3.10 | + nothing is sent anonymously; the tokenless scope's intent (F11) |
| P3.e | A handle operation acts with the handle's authority; a passed handle carries exactly that grant | IC3.5, IC3.9 | + a lookup relative to a passed directory is not a handle operation |
| P3.f | A binding operation carries no caller and only releases or flushes | IC3.6 | = |
| P3.g | The spike asserts each result; a test tells an account-level fallback from a scope | IC3.8 | N1 |
| P4.a | No confusion by pid reuse, exits, threads, pid namespaces or a request with no caller | IC4.1, IC3.7 | + deadlines; the control path (IC4.4) |
| P4.b | Anything read after arrival is argued; B or D tests it with a planted wrong attribution | IC4.2, IC4.3, section 10 | + the authorising event fixed on one observation; a clean run never closes it alone |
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
| P10.f | Login with IronAFS absent, slow or crashing: it completes within the bound, with its scope or without AFS credentials | IC10.6 | + the bound fixed before B; the control field stated. N9 where the site's policy is "refuse" and the configured scope is not established within the bound: that login does not complete. A login whose scope is established in time completes, with or without a token yet |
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
| O22 | T-O22 | point 1: IC5.3, IC8.1; point 3: IC3.3; point 5: IC3.4 (nothing sent anonymously) and IC8.7 (nothing weaker returned, cached or used on an authenticated path, within one context too, for data, metadata and grants); point 6: IC7.4; point 7: IC13.10 | B; D | = |
| O23 | T-O23 | IC8.2 (no statement of whom the feature protects against beyond O23's rows as they stand); IC15.3 | C | **Changed, not kept:** a positive C carries the superseding ADR for O23 that #276 requires for ADV-C. This row is not "=" |
| O24 | T-O24 | IC9.3, IC13.3; IC13.2 for what the daemon can read unprivileged | B; C | = |
| O25 | T-O25 | IC13.4 (the marker test); IC10.5 (in B, the eligibility measurement per login program, from startup through each transition; in C, the route decision; in D, the marker test) | B; C; D | = |
| O46 | T-O46 | IC8.1, IC5.9, IC5.10, IC15.4 | B; D | = |
| ADR 0005's Firm points | T-0005 | IC9.4, IC10.3; IC16.5 for experiments | B; C | = |
| Working rows C4, C5, C27 where changed | T-C4, T-C5, T-C27 | IC9.4; IC13.5 | C; D | = |
| Working decisions relied on, marked Working (C14); an amendment only where changed (C41) | Section 4.2 | T-C14: IC3.5, IC5.4 (handles end with their scope, a handle opened without a token included). T-C41: IC5.4, IC5.10. T-C17: IC8.6 (a failed purge across all bindings of the node; an unrelated node stays usable). T-L7: IC8.6, and IC16.5 for an experiment's own mounts. The rest as 4.2's last column | C; D | + C7, C17, C42 (Working points), L5, L7, O17, O19 (Working points), O26, O36, O37, O48, O50, L37 |
| A property checked through the table; a Firm decision holds until superseded | Section 4, opening | — | — | = |

### 13.5 Changes named for the owner's acceptance

Nothing is removed. Nine things are narrowed. N1 to N8 each keep their
property; what moves is the stage or the reach of the proof. N9 is of
another kind: it changes an outcome. Under it a supported login is
refused where #275's P10 has it complete. The owner's
acceptance of a narrowing does not replace the refutation seat where
13.7 requires one.

| Ref | What | Change | Reason | What restores full strength |
|---|---|---|---|---|
| N1 | P3.g, "the spike asserts each result" | B asserts IC3.1 to IC3.3, IC3.7 and IC3.9's fresh open on a test mount, as attributed contexts and, in the served arm, as allowed and denied results with stand-in identities; IC3.4 by a model. IC3.5 (enumeration through a passed directory included), IC3.6's binding operations, apart from the cases of the next sentence, and IC3.10 are asserted in D (DF5a). The store and recovery cases of the commits those operations start, and the `cancel` cases that need a mutating request, are D's whatever is decided (DF5b), not this narrowing's (changed in the deferral rows' fixes: the `cancel` cases are added; they were under DF5a). Changed in fix round 1 on the link rule: "(DF5)"; DF5 is now two rows, and DF5b holds evidence that is D's whatever is decided (13.7), not this narrowing's. Changed in the redesign of DF1's carrier (minors of the reads of 5d3bb3b): this cell put all of IC3.6 under DF5a; DF5a now has its binding operations and DF5b their store and recovery cases. Changed in fix round 1 on the redesign of DF1's carrier (the reads of 8afeb2f): the sentence on DF5a gave it IC3.6's binding operations without exception, beside the next sentence's `cancel` cases, which the deferral rows' fixes moved to DF5b; it now excepts them, so DF5b holds the store and recovery cases and the `cancel` cases that need a mutating request | The token path and the Linux layer do not exist (MISSING) | D's cases on the built design. Or: the owner has B wait for those suppliers |
| N2 | P10.c, the Rust PAM module claim | Not settled by the note (NOT VERIFIED). Carried as IC10.3, and R2 is planned as needing `unsafe` and a new binding crate | Nothing gathered confirms or refutes it | A primary source on the PAM module interface, and a reviewed analysis of a Rust module's boundary on it: whether its parts need `unsafe`, and how a panic is kept from crossing it (DF6). Changed in the deferral seats' conditions: the analysis is added, since the interface alone does not settle it. Changed in fix round 2 on the deferral seats' conditions: the panic boundary is added to the analysis, as DF6's (2) now holds it |
| N3 | F12, MIN1 and MIN2 in B | The identities are stand-ins: fixed allowed and denied patterns, no cell | As N1 | D, through the test cell (DF4) |
| N4 | F5's experiment | The planted cases run on a throwaway socket server; the real control endpoint is D's | The endpoint is specified (#70) and not built | D, once the endpoint exists (DF2) |
| N5 | F11's experiment | A model in B; the token store in D | As N1 | D (DF3) |
| N6 | P5.e and FC2, for acts that never reach IronAFS | Held in full for every request the daemon serves, whoever caused it (IC15.2). No claim against what one uid does to its own processes outside the daemon's reach (IC15.3) | O23 lists no such adversary, and what PAGs withstand there is NOT VERIFIED (note §1.1) | A superseding ADR for O23 with measured evidence (OP-15) |
| N7 | P8.a's two exceptions | A third is named: state the ADR keys by durable owner (the intent marker, the reacquisition state, journal and recovery records) is shared by scopes of the same durable owner | C18 point 9, C40 point 7, C42 point 7, N4 point 3 and O16 point 5 are Firm and say so; P14 itself expects "the state the design deliberately shares across an owner's contexts" | A superseding ADR that keys that state by scope; this document proposes none |
| N8 | P14.m, "evidence 1 records how sites would want to deploy it" | The note records how sites switch such features on today, and leaves open how a per-host policy and per-entry-point enabling would relate | The pages read neither require nor exclude any arrangement (note §5) | Evidence of what sites want: site input, if the owner seeks it (DF10). The design's own statement under IC14.2 is a proposed model and does not supply that evidence |
| N9 | P10.f, "the login completes within a bound the design sets, with its scope or without AFS credentials" | Where the site's policy for a supported login path is "refuse" and the configured scope is not established within the bound, the login is refused within the bound instead of completing without AFS credentials (IC10.6). A login whose scope is established within the bound completes with it under either policy. Nothing else of P10.f moves: the bound, no default context in place of a configured scope, no scope half made | #275's P5 lets the site's policy choose between running without AFS credentials and refusing; its P10 has a supported login complete, and allows refusal only for a job start. The two clauses disagree for logins, and A must resolve it. This document resolves it towards P5, as a narrowing of P10, because a site that requires AFS credentials for a login path may prefer no login to a login without them | Not accepting it: "refuse" is then offered for jobs only and a supported login always completes (IC10.6; OP-27) |

Decided by the owner on 2026-11-30, each in the owner's words: N1
"accepted (DF5 stays a deferral)"; N2 "accepted (DF6 stays a
deferral)"; N3 "accepted (DF4 stays a deferral)"; N4 "accepted (DF2
stays a deferral; no seat)"; N5 "accepted (DF3 stays a deferral)"; N6
"accepted"; N7 "accepted"; N8 "accepted; 'no site input now' (DF10
stays a deferral, with site input recorded as absent)"; N9 "accepted
(OP-27: refuse may apply to logins)". OP-4 is therefore settled, with
every narrowing accepted (OP-4's row). Changed in the
deferral rows' remaining points: this paragraph is added.

Also for acceptance, because they bind C more tightly than #275's text:
the wider P1 (OP-3); refusal as the only result in IC3.3; O16's bound on
IC6.5; PR10 and IC19.1; T-C8's strict reading, applied to experiments
(OP-1); IC6.6's rule that a held control connection has no exception;
and IC15.4's rule that a path where a leak cannot be excluded is made
unreachable or the mode is withheld.

Ordered, not narrowed: a served arm on a shared binding waits for a
decision that is not C's (DF7); so does an IronAFS mount made another
way than L3, L5 and L7 say, an experiment's second IronAFS mount of any
kind included (DF9; OP-28).

Added to the closed list of refusals, for acceptance: RC12, for a
caller whose grouping was read correctly and cannot be tied to the
site's policy or, on a user-started route, to its authorised creation,
or cannot be tied by attestation to a live scope or to none.
It adds a refusal the earlier list left without a
condition; it permits nothing IC14.6 forbade.

Added after the security review, for acceptance: RC13, for an
established mismatch between intended and actual membership; IC9.6, on
the device descriptor of each mount; IC6.6 (d) and (e), on the
recipient of private output and on one sender per command; and the
extensions of IC4.3, IC5.4, IC8.1, IC11.3, IC13.7 and IC14.3 that the
review record lists. Each adds an obligation or a refusal. None
narrows a clause of #275.

Changed, and for acceptance: every positive C now carries a superseding
ADR for O23 as well as for C8 point 1 (section 2; T-O23; OP-22).

### 13.6 The findings map, F1 to F31

Five dispositions. **Closed in A:** the criterion or rule is complete
here, and what remains is for a later stage to meet it. **Criteria
closed here; the experiment plan owes the rest:** the rule is complete
here, as a requirement on the experiment plan (IC16); what #275 asks
per experiment is owed by that plan, which is A's second document
(section 11), so nothing leaves A. **A's part done:** what #275 owes in
A as a criterion is here; the evidence is owed by the stage #275 itself
names, with no move. **Open in A:** #275 owes something in A that this
document cannot complete; 13.7 says what would close it, and until then
it blocks A's acceptance. **Moved:** evidence goes to a later stage
than #275 gave it; 13.7 holds the deferral. No row is refuted.

| Id | Disposition | Where | What closes it, and where |
|---|---|---|---|
| F1 | A's part done; result owed by B | IC5.7, IC3.2, IC10.6, IC14.6, RC5, RC11, RC12, RC13; section 7 | B finds a discriminator with M1 to M6 per route, or does not; J, O and, where they apply, L and Oj are classified as 7.2 fixes. D runs 7.3 on each row |
| F2 | Closed (by #275's split) | IC16.1; section 11 | No experiment depends on the review it informs: the criteria, and then the experiment plan, are reviewed in A, before B |
| F3 | A's part done; result owed by B | IC3.2, IC3.3; RC1 to RC13, closed in A | B shows that an ordinary process is establishable on every supported path, or that it is not |
| F4 | A's part done; result owed by B | IC5.5, IC5.6 | B: an access after each act, against a disposition fixed before the run (IC16.11) |
| F5 | **Open in A** | IC4.4, IC6.6 and its table, RC10; section 10.3 | The argument lacks documented support at steps 2, 3, 4 and 5 (DF1). B's experiment is a falsification attempt and cannot supply it; "refused as unprovable" is a valid result of it, not a failed run. The real endpoint is D's (DF2) |
| F6 | **Open in A** | IC4.3 and AE-F (the event is fixed, on one observation or a documented snapshot); sections 10.2, 10.4 | The argument lacks documented support at 10.2's steps 1 and 2 for K1 and K3; at step 3 for every variant, single-read (the session lookup by process reference included) or multi-read; at K2's step 1 for the handoff (which mount a descriptor belongs to, and its exclusive custody, per route; IC9.6) and at K2's step 2; and at steps 1 to 3 for K2's shared-binding lookup; and at K2's channel step 3 (OP-25; added in the DF1 seat's record) (DF1). B's experiment is a falsification attempt |
| F7 | **Open in A**, per key | IC5.9; section 10.5 | Complete for a logind session id within a boot; no argument for a cgroup path, a namespace's identity, an audit session id or a label (DF1). B attempts the reuse. A residual needs O46 superseded |
| F8 | A's part done; C, then D | IC5.10, IC5.4 | C shows scopes add nothing to the existing residual. D: O48 point 4's uid-reuse case with scopes |
| F9 | Closed in A | Section 2; the adversary column of section 6, and the residual line under each group (IC16, IC18 and IC19 are rules about evidence and claims, with no adversary and no residual) | Accepted with this document. A positive C supersedes O23 for ADV-C (OP-22) |
| F10 | A's part done; B, then C, then D | IC8.3, IC8.4; T-C15, T-L4, T-L5 | B: the cross-scope page case. C carries the chosen design's rows. D: revocation, failed purge and the gate per row (F25) |
| F11 | Moved (N5) | IC3.4, IC7.2, IC7.3; T-N4 | A model in B. C states the intent rule through T-N4. D on the token store (DF3) |
| F12 | Moved (N3); and its served arm waits on a shared binding | IC3.8; MIN1 | B: an observation arm and a served arm, with IC3.8's three planted controls. D through the test cell (DF4). DF7 for the wait |
| F13 | A's part done; C | IC2.4; T-C8 and its ruling | C's trace of both bindings, and the superseding ADR. Supplier of the contract change: MISSING (DF7) |
| F14 | Closed in A | IC2.2 | C meets it; B tests it |
| F15 | A's part done; C, then D | IC14.3 and its table | C fills the cells marked C. D tests each case; suppliers: the four policy parts |
| F16 | Criteria closed here; the experiment plan owes the rest | IC16.5 and its table | Here: the approvals by what an arm's code would need, and which are MISSING. The plan names them per experiment and arm |
| F17 | A's part done; B, then C, then D | IC10.5; section 5 | B: the eligibility measurement per login program, before C considers a route for it. C: per route, or the route is withheld. D: the marker test |
| F18 | A's part done; each consuming stage | Section 6's supplier table; IC16.12; section 12 | The experiment plan attaches to each B group the suppliers it consumes (IC16.12). D consumes #62, #70, #95 and the policy parts, each named with its issue or MISSING, the IPC blockers by path (section 12) |
| F19 | Criteria closed here; the experiment plan owes the rest | IC16.2 and its seats table | The plan names each experiment's seats; each B issue carries them; C checks the reviews closed |
| F20 | Closed in A | Sections 9.4 and 9.5 | C meets it on the no-go or the undecided route |
| F21 | Closed in A | IC14.4 | C meets it; B's agreement measurement tests it (IC6.7) |
| F22 | A's part done; C | IC11.3 | C's design text |
| F23 | A's part done; D | IC13.7 | The bound's test on the built design |
| F24 | Criteria closed here, subject to OP-1; the experiment plan owes the rest | IC16.1, IC16.5, IC16.13; T-C8's ruling | Here: observation arms comply; served arms on a shared binding wait (DF7); an IronAFS mount that departs from L3, L5 or L7 waits (DF9); arms that need a new site wait (DF8a-1 and DF8a-2, DF8b; changed in the deferral rows' fixes: "DF8a"). The strict reading of C8 point 1 is settled by A's own review seats and acceptance, with no later owner-only alternative. The plan owes the showing per "result: C" row and candidate (IC16.13) |
| F25 | A's part done; D | IC16.3; section 12 | The C15 cases on each claimed row's booted kernel |
| F26 | Closed (by #275's split) | IC16.12 | The plan gives each group only its own blockers; research and the no-go route need no positive-path supplier |
| F27 | Closed (in #275's "Today") | — | Nothing owed here |
| F28 | Closed in A | IC3: two ordered steps, one row per request | Accepted with this document |
| F29 | Criteria closed here; the experiment plan owes the rest | IC16.2 and its seats table; IC16.6 to IC16.8 | Here: the review of the plan and of each experiment's code and results, and the venue rule. The plan names each experiment's venue and seats |
| F30 | Closed in A | IC17.1 | C meets it; D tests it |
| F31 | Closed in A | IC15 | Fixed before any experiment. A claim beyond IC15.3 needs O23 superseded |

Counts: 10 closed in A (F2, F9, F14, F20, F21, F26, F27, F28, F30,
F31); 4 with the criteria closed here and the rest owed by the
experiment plan (F16, F19, F24, F29); 12 with A's part done and
evidence owed where #275 places it (F1, F3, F4, F8, F10, F13, F15, F17,
F18, F22, F23, F25); 3 open in A (F5, F6, F7); 2 moved (F11, F12); 0
refuted.

### 13.7 What still blocks A, and the deferrals

#275 lets a confirmed finding move downstream only with a refutation
seat's agreement (`docs/workflow.md` §2 and §3 step 7) and under §3 step
3's deferral rule: a named issue, the decision needed, the evidence that
settles it, and a blocker link on its first consumer: the first issue
that depends on what is deferred ("The link rule", below). Two
different obligations follow, and they fall due at different times.

- **Due in A, before A is accepted.** (1) The reading OP-1 settles. (2)
  For every row below marked "seat", as far as it remains a deferral
  after the owner's choice on OP-4 (the last bullet of this list): the
  refutation seat's recorded agreement. DF1's seat is conditional, here and in
  OP-18 alike: it is needed for each of DF1's arguments that A is to
  close with still open, and for none that is completed. DF1's is
  recorded below ("DF1's ruling"), from two seats: the seat on f42d5e1,
  for every argument DF1 listed at that commit; and a second seat on
  6fa2ecb, for K2's channel step 3 alone, which 6fa2ecb added to the
  list. (3)
  For every row below that is a deferral of a finding, as far as it
  remains one after that choice: its own
  **deferral issue**, filed and named here in place of "not filed". A
  deferral issue is an issue of stage A. It holds the
  deferred finding, the decision needed and the evidence that settles
  it. It is never the issue of the work that later
  consumes it: not a B
  issue, not C's issue, and not a D issue. So it can be filed now: it
  depends on no B, C or D issue existing, and none of those is asked
  for before its time. And, whatever the owner's choice on OP-4, the
  design issue of each of DF7, DF8a-1, DF8a-2, DF8b and DF1c, and
  DF9's design issues, one for each approval its row names (IC16.1
  (d)), each counted: each filed and named in its row in place of "not
  filed". The experiment plan, accepted after these criteria, at A's
  close (section 11), says which arm needs which approval, and each of
  DF9's design issues closes "not needed" if the accepted plan names no
  arm that needs its approval (changed in the deferral rows' remaining
  points: "one for each approval its row names that applies", which
  only the plan, accepted after these criteria, could settle; changed
  in fix round 1 on the deferral seats' conditions: the plan was
  "accepted after A", where section 11 makes its acceptance part of A's
  close). None
  of them is a deferral of a finding, each is a decision of its own
  that is not C's, and each design issue is an issue of stage A, no B,
  C or D issue, and depends on none existing. Changed in the split's
  minors: this item gave each of DF7 to DF9 one design issue, though
  DF9's row has one for each approval that applies. Changed in the
  split of DF1's carrier:
  "DF1c" was added beside DF7 to DF9, and the redesign's sentence that
  DF1's records are filed later, with C's issue, is removed. Changed in
  fix round 1 on the split of DF1's carrier: DF1c was counted with the
  deferrals, under this item's OP-4 condition; and this item named B
  and D issues alone, where property 6 of "DF1's carrier" cites it for
  B, C and D. Changed in fix round 2 on the split of DF1's carrier: DF7
  to DF9 were still counted with the deferrals, under this item's OP-4
  condition, and each one's design issue was given as its deferral
  issue; no narrowing of OP-4 reaches them, and their rows, as DF1c's,
  say that each is no deferral of a finding but a decision of its own.
  (4) For each of DF1's arguments: the guarantee, or the
  recorded decision to defer it (the ruling of (2)). No guarantee was
  found; the decision to defer each is recorded below ("DF1's
  ruling"). It does not replace DF1's deferral issue, which (3) still
  requires.

  Changed in the DF1 seat's record: (2) gained its sentence on DF1's
  recorded agreement, and (4) its two sentences on the guarantee not
  found and the recorded decision to defer. Changed in fix round 1 on
  the DF1 seat's record: (2) said one seat agreed for every argument
  DF1 lists; it now says what each of the two seats covered.
- **Due when the consumer is filed.** The links between each row's
  deferral issue and its consumers, as "The link rule" below gives
  them. B's issues are filed only after the owner accepts the
  experiment plan (section 11; IC16.12), which the owner accepts only
  after DF1c's design. D's issues are filed only
  after a positive C (9.3). Each is filed with its links to the rows
  below that it consumes. DF1's links, and DF7's per candidate, are
  DF1c's ("DF1's carrier"). Changed in the link rule: this bullet asked
  for a blocker link from each row's deferral issue to its first
  consumer, whatever that consumer needed. Changed in the split of
  DF1's carrier: the redesign of DF1's carrier and its fix rounds 1 and
  2 gave here when DF1's records got their fields, to B's issues and
  to DF7's, and how long they kept them; that is DF1c's input, and B's
  issues now also wait for DF1c's design. Changed in fix round 1 on the
  split of DF1's carrier: B's issues waited for DF1c's design directly;
  the experiment plan now does, since it groups them as that design
  says, and B's issues follow the plan.
- **What a link blocks.** A consumer is not started while a row it
  consumes is open, and it is blocked only by what it consumes. A
  deferral has two parts: the recorded decision to defer, which is due
  in A, and the outstanding proof, which may stay open. Work that needs
  only the first is not blocked by the second. For DF1 that means: the
  host measurements and the falsification attempts consume the decision
  to defer and may start once B's issues exist. C gives each argument
  its disposition for each candidate it touches, and so produces what
  settles DF1 for that candidate, apart from B's measurements of lookup
  step 1 and K2 step 2. What consumes the outstanding proof is the
  acceptance of C's reliance on it, per candidate: where C relies on
  B's measurement of lookup step 1 or K2 step 2, the B issues that make
  it block that acceptance. Which issue holds it is DF1c's ("DF1's
  carrier"). A clean run is never used as closing F5, F6 or F7:
  that is a rule of evidence (IC16.4), not a consumer. For DF2, DF3,
  DF4 and DF5a it means: the D issues each row names as consumers, and
  the supplier and test work filed with them after a positive C, start
  on the decision to defer. The outstanding proof is what that work
  produces, and what consumes it is the enablement of a row, or an
  operational claim for it (section 12; IC19.1; changed in fix round 1
  on the deferral seats' conditions: the claim is added), not the start
  of the work. For DF5b the same holds, and what
  consumes its proof is D's M3 qualification issue. Changed in the link
  rule: "named as first consumers" is now "each row names as
  consumers", since the first consumer is the first that needs the
  proof. Changed in fix round 1 on the link rule: DF1's proof was
  consumed by "a positive C for a candidate the open argument touches,
  and any use of a clean run as closing F5, F6 or F7"; and "DF2 to DF5"
  is now DF2 to DF5a, with DF5b's consumer named. Changed in the split
  of DF1's carrier: C gave "each open argument" its disposition, and
  "the D work that a positive C for such a candidate starts" consumed
  DF1's outstanding proof; the redesign of DF1's carrier put the
  dispositions in a record per candidate, blocked by the B issues.
  Which issue holds the acceptance is now DF1c's. Changed in fix round
  1 on the split of DF1's carrier: the B issues blocked that acceptance
  "for the two measured steps", whether or not C relies on B's
  measurement there (a guarantee found closes its step).
- **The link rule.** A GitHub "blocked by" relationship is set from a
  consumer to a row's deferral issue only where that consumer needs
  the row's outstanding proof. The consumer's issue carries it, with
  the deferral issue as its blocker, and it is added when the consumer
  is filed. That timing holds for every row, with three exceptions: for
  DF1, and for DF7 per candidate, which issue holds the proof and when
  each of its fields is set are DF1c's ("DF1's carrier"); DF1c's own
  consumers are in its bullet below; and DF6's consumer that accepts an
  outcome of C relying on DF6's evidence, where it is filed before C
  first relies on that evidence, is in DF6's bullet below (changed in
  fix round 1 on the deferral seats' conditions: this exception is
  added; changed in fix round 3 on the deferral seats' conditions: the
  consumer was the one that accepts "a positive C relying on R2", filed
  "before C's design relies on R2"). Changed in fix round 1 on the
  split of DF1's carrier: the split put this opening back as it was at
  5d3bb3b, apart from "with the deferral issue as its blocker", which it
  dropped, and added its sentence on DF1 and DF7, all with no note
  here; that sentence now says it makes exceptions to the default, and
  DF1c's bullet is added. Which consumers need the proof:
  - **DF1:** the acceptance of C's reliance on an argument, for each
    candidate it touches; where C relies on B's measurement of lookup
    step 1 or K2 step 2, it is blocked by the B issues that make it.
    Which issue that is, and
    every other field DF1 gives, are DF1c's. Changed in the split of
    DF1's carrier: C's issue carried a disposition of each argument for
    each candidate as an acceptance criterion, DF1's issue closed on
    "C's record", and the first D issue of each candidate with a
    positive C was blocked by DF1's issue (fix round 1 on the link
    rule); the redesign of DF1's carrier and its fix rounds made the
    consumer a record per candidate, a sub-issue of C's issue, blocked
    by the B issues and, where needed, by DF7's issue, and this bullet's
    opening set DF1's fields from that record. Both are DF1c's input.
    Changed in fix round 1 on the split of DF1's carrier: the B issues
    blocked it "for lookup step 1 and K2 step 2", whether or not C
    relies on the measurement.
  - **DF1c:** each consumer its row names, since it is a decision of
    its own. The experiment plan's acceptance: the plan groups the B
    issues for lookup step 1 and K2 step 2, and says what they block,
    as DF1c's accepted design says (IC16.12), so the owner accepts that
    design before the plan (section 11), and no B issue is filed before
    it. The plan's acceptance is #276's acceptance evidence 3 (section
    11), which these criteria give no issue of its own, so no field
    carries it: the plan names DF1c's design issue where it groups those
    B issues. From stage C: C's acceptance, where it relies on a
    disposition of DF1's or DF7's; and the close of DF1's and DF7's
    issues, with the served arms' B issues DF7 blocks, on every outcome
    of C, a bounded no-go that skips B included, and so also on an
    outcome that relies on no disposition of theirs (9.3 to 9.5;
    property 3 of "DF1's carrier"). The issue DF1c's design gives each
    of these, which may be one issue, gets the field to DF1c's design
    issue when it is filed, whether or not that issue is still open, as
    DF6's and DF10's consumers do, and the field is where that issue
    finds the design it follows. DF1's and DF7's own issues are the one
    exception, for this reason: they are issues of stage A, filed before
    A's acceptance (item (3); OP-18), and so before DF1c's design is
    accepted, which comes after A's acceptance ("DF1's carrier"). If
    DF1c's design gives either of them a field to DF1c's design issue,
    it gets that field when DF1c's design is accepted (changed in the
    deferral rows' remaining points: this sentence is added; the field
    was set only when the issue is filed, which for DF1's and DF7's
    issues may be before DF1c's design is accepted; changed in fix round
    1 on the deferral seats' conditions: the exception was "an issue
    already filed when DF1c's design is accepted, as DF1's and DF7's own
    issues may be", which any issue filed early would meet; changed in
    fix round 2 on the deferral seats' conditions: the two issues were
    filed "possibly before DF1c's design is accepted", which left the
    exception's time with no meaning for one filed after it; DF1c's
    design is now accepted after A's acceptance, so both are filed
    before it). DF1c's
    design is accepted before any issue it gives either of these is
    filed, other than DF1's and DF7's own issues, and before any outcome
    of C is entered: a requirement, stated here (changed in the split's
    minors: "the issue it gives C's acceptance", which left the issue it
    gives the close to the time C's outcome is entered; changed in the
    deferral rows' remaining points: "the issue it gives either of
    these", which an issue filed before that design is accepted could
    not meet; changed in fix round 1 on the deferral seats' conditions:
    "any other issue it gives either of these", where "other" pointed
    back to any issue already filed when the design is accepted). No B issue is DF1c's
    consumer for being filed first (property 4 of "DF1's carrier").
    Added in fix round 1 on the split of DF1's carrier: DF1c had no
    bullet here, and its row named as its consumer "the first B issue
    the experiment plan files". Changed in fix round 2 on the split of
    DF1's carrier: from stage C this bullet named C's acceptance alone,
    so the close of DF1's and DF7's issues on an outcome that relies on
    no disposition of theirs, which 9.4, 9.5 and property 3 also give as
    DF1c's design says, had no issue with the field; and it inferred
    that the design is accepted when that acceptance's issue is filed
    from when C's outcome is entered, which does not fix when that issue
    is filed.
  - **DF2, DF3, DF4 and DF5a:** the enablement of a row (section 12).
    The enablement gate's issue is blocked by each of these deferral
    issues that remains a deferral after the owner's choice on OP-4,
    whether or not that issue is still open when the gate's issue is
    filed: a closed deferral issue blocks nothing, and the field is
    where the gate finds the evidence, as for DF6 and DF10. So that the
    field holds while the proof is outstanding, each of DF2's, DF3's,
    DF4's and DF5a's issues stays open until its row's settling evidence
    is recorded and reviewed, and otherwise closes only on a recorded
    administrative closure where D is never entered (9.4; 9.5), as its
    row says (changed in the deferral seats' conditions: this sentence
    is added; those issues had no close; changed in the deferral rows'
    remaining points: DF2's is added). Evidence a
    declined narrowing moved to B is no longer part of the deferral (the
    last bullet of this list) and gives no field. That one issue holds the
    gate for every row, so its fields cannot say which row needs which
    proof: the per-row rule is an acceptance criterion of the
    enablement gate's issue (section 12), not a field. An operational
    claim for a row (IC19.1), one for MIN1 or MIN2 included, consumes
    these proofs as that row's enablement does (section 12), since IC19.1
    makes every operational claim need D's qualification evidence for
    the row it names, and section 12's per-row evidence holds each of
    these four rows' proof: an issue other than the gate's that
    makes one is blocked by each of these deferral issues that remains a
    deferral, when the claim's issue is filed, whether or not that
    deferral issue is still open, as each row says (changed in fix round
    1 on the deferral seats' conditions: this sentence is added; DF4's
    row alone named such a claim; changed in fix round 2 on the deferral
    seats' conditions: the ground is added, and DF4's row, which named
    only a claim for MIN1 or MIN2, now names every operational claim for
    a row, as DF2's, DF3's and DF5a's do). Changed in the
    redesign of DF1's carrier (a minor of the reads of 5d3bb3b): the
    gate's issue was blocked by each "as far as its proof is still
    open", which gave no field for a deferral issue already closed when
    the gate's issue is filed.
  - **DF5b:** D's M3 qualification issue: the issue that holds, for the
    write path's store and recovery cases and the `cancel` cases that
    need a mutating request, the gate section 12 holds
    for the enablement of a row (changed in the deferral rows' fixes:
    the `cancel` cases were DF5a's). No such issue is named in the sources
    read (MISSING; to be filed with the M3 work, and no later than the
    first issue that enables or claims scoped writes on a row, as below;
    changed in fix round 2 on the deferral seats' conditions: that latest
    time is added). When it is filed, it
    is named in DF5b's row and issue and gets its field to DF5b's
    issue. DF5b's issue stays open until then: it closes once its
    observations are made and reviewed and that issue is named and
    blocked by it, or, where D is never entered (9.4; 9.5), on a
    recorded administrative closure, as its row says (changed in the
    deferral rows' remaining points: the closure where D is never
    entered is added). DF5b's issue does not
    block the enablement gate's issue. A row's scoped writes, and an
    operational claim for writes, wait for D's M3 qualification issue;
    read-only enablement does not (section 12; changed in the deferral
    seats' conditions: this sentence is added). D's M3 qualification
    issue is filed no later than the first issue that enables or claims
    scoped writes on a row, and each such issue, other than D's M3
    qualification issue itself, gets the "blocked by" field to D's M3
    qualification issue when it is filed; so no such issue is filed
    without that field. The enablement gate's issue gets that field
    when, and only when, it carries scoped-write enablement; where it
    carries none, it makes no operational claim for writes either, and
    scoped writes are enabled, and claimed, in issues of their own,
    which get the field (section 12; changed in fix round 1 on the
    deferral seats' conditions: the field's sentence is added; changed in fix round
    2 on the deferral seats' conditions: the field was set, where D's M3
    qualification issue did not exist yet, when that issue was filed, so
    a consumer stood unblocked between; and the gate's issue was
    included among the issues that enable or claim scoped writes only
    "where it carries scoped-write enablement", which left a claim for
    writes without that enablement two rules). Changed in the redesign of DF1's
    carrier (a minor of the reads of 5d3bb3b): DF5b's issue had no close
    condition, and nothing made naming its consumer due.
  - **DF6 and DF10:** each consumer the row names: for DF6, the issue
    that accepts an outcome of C relying on DF6's evidence (below), and
    any R2 code issue; for
    DF10, C and the comparison's issue, if it has its own. Each gets the
    "blocked by" field to the row's issue when it is filed, whether or
    not that issue is still open: a closed deferral issue blocks
    nothing, and `docs/workflow.md` §3 step 3 asks for the field on the
    first issue that depends on it. The row's issue holds the evidence
    that settled it (item (3) above), so the field is also where each
    consumer finds that evidence. For DF6 that first issue is the one
    that accepts an outcome of C relying on DF6's evidence, ahead of any
    R2 code issue. Any outcome of C that relies on DF6's evidence
    consumes DF6's proof, and, while DF6 is a deferral, the issue that
    accepts it is blocked by DF6's issue: a positive C relying on R2;
    any outcome, a bounded no-go included, that records R2 as not
    eligible (IC10.1) or excluded (9.4) on evidence from DF6's (1) or
    (2); and any outcome whose assessment of an eligible R2 under
    IC10.2 answers R2's questions from DF6's (1) and (2), another
    route chosen (IC10.4) or C undecided (9.5) included. An outcome
    that does not rely on DF6's evidence consumes nothing of it, and
    its issue gets no field: one that leaves R2 deferred under DF6, one
    whose disposition of R2 rests on the owner's recorded withdrawal of
    R2 alone, or one that excludes R2 on other reviewed evidence alone.
    An outcome that also records R2 as not eligible or excluded on
    DF6's (1) or (2) relies on DF6's evidence. An issue filed before C
    first relies on DF6's evidence, the issue that holds C's acceptance
    included, gets the field when C first relies on it, by its design
    on R2, its assessment of R2, or its record of R2 as not eligible
    (IC10.1) or excluded from that evidence, and in any case before it
    accepts the outcome that does. An issue that has the field loses it, with the reason
    recorded, if C stops relying on that evidence before that
    acceptance.
    C may decide on the other routes while DF6's issue is open, under
    R2's exemption in IC10.2, and after the owner's recorded withdrawal
    of R2, which takes R2 out of IC10.1 and IC10.2 at once, whatever
    DF6's other parts hold. DF6's proof is the reviewed evidence of (1)
    and (2), whatever it shows, (2) with both its answers, `unsafe` and
    the panic boundary; where (1) shows the interface R2 needs is not
    documented, (2) has no documented interface to be made from and is
    recorded as not made (DF6's row). An outcome relies on DF6's
    evidence only on that proof: a positive C relies on R2 only on it,
    with (1) showing the documented interface IC10.1 requires and (2)
    giving both its answers, and with OP-20 decided with R2 kept, and
    an outcome that assesses an eligible R2 from DF6's evidence, or
    records R2 as not eligible (IC10.1) or excluded (9.4) on it, takes
    it whatever it shows; while DF6 is a deferral, that proof is what
    DF6's issue closed on.
    DF6's
    issue closing on the owner's withdrawal of R2 (3) supplies no proof:
    R2 is then out of every positive C. Reviewed evidence that R2 cannot
    meet a criterion may exclude it under 9.4, as for any route (IC10.2).
    Where the owner declines N2, DF6 has no issue and no consumer gets
    its field; the last bullet of this list says what takes the field's
    place. Changed in
    the deferral seats' conditions: C was DF6's consumer, with the
    field, as it is DF10's. Changed in fix round 1 on the deferral
    seats' conditions: C got no field to DF6's issue, and the issue that
    holds C's acceptance named DF6's issue in its body, with R2
    "withheld from any positive C until DF6's issue closes" as an
    acceptance criterion; so the first issue that consumes DF6's proof
    had no field, and a close on the owner's decision to drop R2 met
    that criterion as proof would. Changed in fix round 2 on the
    deferral seats' conditions: C could decide on the other routes only
    while DF6's issue is open, not after the owner's withdrawal had
    closed it; the proof was not said to need (2)'s panic-boundary
    answer, nor what it is where (1) finds no documented interface; and
    a positive C relying on R2 needed DF6's issue closed, which the
    N2-declined branch never files. The sentence on an exclusion under
    9.4 is added. Changed in fix round 3 on the deferral seats'
    conditions: DF6's consumer was the issue that accepts a positive C
    relying on R2 alone, and no issue got the field for a bounded no-go
    or an undecided C, "none of them" consuming DF6's proof, though an
    outcome that records R2 as not eligible or excluded on DF6's
    evidence consumes it; the field's time was given by C's design
    relying on R2 alone; and the reliance on that proof was given for a
    positive C alone. Changed in the judgement on the deferral seats' conditions:
    the outcomes with no field included "one made after the owner's
    recorded withdrawal of R2", which also covered an outcome that
    excludes R2 on DF6's evidence after that withdrawal; the outcomes
    relying on DF6's evidence did not name an assessment of an eligible
    R2 from DF6's (1) and (2) where C chooses another route or ends
    undecided; and the field's time and the proof rule named an
    exclusion of R2, not R2 recorded as not eligible (IC10.1).
  - **DF7 to DF9:** each consumer the row names, since each is a
    decision of its own: each B issue that waits for the decision, and
    a B issue whose arm waits for two gets the field to each, as the
    arm that opens a process reference by number waits for DF8a-1's and
    DF8a-2's (IC16.1 (d); IC16.12; changed in fix round 1 on the split
    of DF1's carrier: this clause is added). For
    DF7, also the acceptance of a positive C for a candidate that
    relies on a served arm on a shared binding, as the experiment plan
    names that arm for that candidate (IC16.1 (b); IC16.13 (b)), since
    such a positive C needs the arm's executed result (9.3), which needs
    the supersession accepted. Which issue that is, how DF7's issue
    closes on each outcome of C, and what then becomes of the served
    arms' B issues it blocks, are DF1c's ("DF1's carrier"), within its
    property 3: DF7's issue closes only on a recorded disposition,
    which tells a point never reached (administrative closure) apart
    from a decision, on DF7's own evidence or by the owner; no served
    arm's B issue runs unless the supersession is accepted, whatever
    disposition DF7's issue closes on; and, on any disposition but the
    owner's acceptance, each served arm's B issue that DF7's issue
    blocks is closed "not run", with that disposition as its reason,
    before DF7's issue closes, and one filed later is so closed in the
    step that files it (changed in fix round 1 on the split of DF1's
    carrier: the first two rules, which the split removed with the
    mechanism, are restored as requirements; changed in fix round 2 on
    the split of DF1's carrier: so are the third, and the first rule's
    distinction, which the split also removed). Changed in
    the split of DF1's carrier: for DF7 this bullet named "every positive
    C", which no field can name when C's issue is filed; the deferral
    rows' fixes made it C's issue, and fix rounds 1 to 3 on the
    redesign of DF1's carrier the DF1 record of each candidate that
    relies on such an arm, with the field's removal and its setting
    again. The bullet after this one, "How DF7's issue closes, and what
    its field holds", which the deferral rows' fixes added because
    DF7's issue had no close condition and those rounds extended, is
    removed. All of it is DF1c's input.

  A clean run used as closing F5, F6 or F7 is not a consumer and has no
  link: IC16.4 forbids that use, whatever DF1's issue's state.

  Work that consumes only the decision to defer is not blocked by the
  deferral issue: B's falsification attempts and host measurements, and
  the D work that produces a deferral's proof. When such an issue is
  filed, it names the deferral issue in its body, and the deferral
  issue then names it back. That is a reference, not a relationship: no
  "blocked by" exists between them (`docs/workflow.md` §6). For DF1,
  C's design work also consumes only the decision to defer, and is not
  held by the proof it produces (property 1 of "DF1's carrier"); which
  issue it is done in, and which issue names DF1's deferral issue in
  its body, are DF1c's. So §3 step 3's blocker
  link goes on the first issue that needs the proof, which is the
  first that depends on how the point is decided: first in the order
  of dependency, never of filing. For DF1, and for DF7 per candidate,
  which issue that is is DF1c's ("DF1's carrier"); where C relies on
  B's measurement of lookup step 1 or K2 step 2, its blocker is the
  measurement: the B issues that make it, as §3 step 3 says for
  unmeasured operating-system behaviour. Changed in the link
  rule: 9.3 and the bullet "Due when the consumer is filed" gave every
  consumer a blocker link to each deferral it consumes, which would
  hold the work that produces the proof. This bullet is added; 13.7's
  opening says which consumer is the first; the table's column "First
  consumer (linked when filed)" is now "Consumers", and the rows of DF1
  to DF5 say which consumer is blocked and which names the issue.
  Changed in fix round 1 on the link rule: DF1's consumer was "a
  positive C for each candidate an open argument touches, and any use
  of a clean run as closing F5, F6 or F7", which blocked C while it
  produced the dispositions, and gave a rule of evidence as a link; it
  is now C's acceptance criterion, the closing condition of DF1's issue
  and the first D issue of each candidate with a positive C. DF2 to DF5
  put DF5's M3 evidence on the enablement gate's issue; DF5 is split
  into DF5a and DF5b, and the per-row rule is named as the gate's
  acceptance criterion. DF6 and DF10 named only C, and only while the
  evidence was open at C's filing; each consumer the rows name now
  gets the field, open or closed. The paragraph on a clean run is
  added. Changed in the redesign of DF1's carrier: the clause on the
  order is added. Changed in the split of DF1's carrier: the
  redesign's three sentences made each candidate's DF1 record that
  issue, in place of what fix round 1 made DF1's consumer, and the list
  above named C's issue where it now names C's design work; which issue
  it is is now DF1c's. Changed in fix round 1 on the split of DF1's
  carrier: C's design work stood in the list of issues that name the
  deferral issue in their bodies, though it is work, not an issue, and
  which issue holds it is DF1c's; and the measurement was the blocker
  "for lookup step 1 and K2 step 2", whether or not C relies on it.
- **If the owner declines a narrowing (OP-4).** The rows below are
  written with every narrowing accepted. Declining one changes its row
  only as far as evidence in fact moves, and this bullet is the one
  place that says how.
  - **N1 (DF5a), N3 (DF4), N4 (DF2), N5 (DF3): the evidence moves to
    B.** (Changed in fix round 1 on the link rule: "N1 (DF5)".) Only the evidence the narrowing would have deferred moves; it
    is then proof retained in B and no longer part of the deferral. Its
    suppliers are those the row names and, for a real-identity result
    read through the mount, the working authenticated read path of
    section 6's supplier table with what it consumes. Two dates apply
    to them. At the acceptance of these criteria: each supplier's issue
    is filed, and this section records which arm of B needs it. When
    the consuming B issue is filed, after the experiment plan is
    accepted: the blocker link from the supplier to that issue, which
    the plan names (IC16.12). The suppliers may start before a positive
    C; a positive C never waits for a supplier scheduled after it.
  - **What stays in D keeps the row's deferral.** Evidence that is D's
    whatever is decided stays under the row's deferral issue and seat.
    For DF5 that is two things, now two rows. DF5b: the store and
    recovery observations, and the `cancel` cases that need a mutating
    request, which are write-path cases and M3 follow-ups
    by #275 (PX3; changed in the deferral rows' fixes: the `cancel`
    cases are added). DF5a, of what it holds: the purge failure on each
    claimed row's kernel (IC16.3; F25), which section 12 counts among
    each row's own evidence (the C15 point 5 gate with a failed purge,
    IC8.3). So both deferral issues exist on either choice. The D work
    that makes DF5b's observations names DF5b's issue in its body
    (changed in the link rule: "links to it"), and D's M3 qualification
    issue is blocked by it; the D work that makes the purge failure's
    observation names DF5a's issue, and the enablement gate's issue is
    blocked by it ("The link rule"). With N1
    declined, what B owes for `purge_failed` is the core's handling of
    a valid report, on B's venue; the purge failure itself on each
    claimed row's kernel is D's, under DF5a. Changed in fix round 1 on
    the link rule: this paragraph held both under one row, DF5, whose
    single issue would have put the M3 evidence on the enablement gate.
  - **N2 (DF6), N8 (DF10): the evidence returns to A.** These are
    evidence-1 questions and no experiment of B consumes them.
    Declining one means the evidence is gathered into the research note
    before these criteria are accepted, and, for DF6, the analysis its
    row names is reviewed then too (changed in the deferral seats'
    conditions: the analysis is added), where it can be made (below);
    the row is then closed, with no
    deferral issue, no seat and no supplier. For DF6, the evidence is
    the same evidence of (1) and (2) that DF6's row names as its proof,
    gathered and reviewed in A before these criteria are accepted: (1)
    read at a primary source, recorded in the research note with its
    label, and checked by the controller at that source; and (2), with
    both its answers, `unsafe` and the panic boundary, reviewed by a
    class S design review, or, where (1) shows the interface R2 needs
    is not documented, recorded as not made, for that reason. The
    research note records (2) and its review's outcome, or the record
    that (2) was not made, beside (1). Or the owner withdraws R2 then:
    the owner's recorded withdrawal of R2 (OP-20), made before these
    criteria are accepted, closes the row in place of that evidence,
    with nothing gathered, as it would close DF6's issue, and takes R2
    out of IC10.1 and IC10.2 at once. What takes the place
    of DF6's field is A's gate: OP-18 makes that reviewed evidence, or
    that withdrawal, due before A's acceptance, so it is recorded before
    any issue of C exists, and DF6 gives R2 no exemption under IC10.2.
    The rule for an outcome of C relying on that evidence is the same
    as with DF6 deferred: a positive C relies on R2 only on that
    reviewed evidence, with (1)
    showing the documented interface IC10.1 requires and (2) giving both
    its answers, `unsafe` and the panic boundary, and with OP-20 decided
    with R2 kept; and an outcome that assesses an eligible R2 from that
    evidence, or records R2 as not eligible (IC10.1) or excluded (9.4)
    on it, takes it whatever it shows. The issue that accepts any such outcome names the note's
    record of that evidence in its body, where the field would have
    pointed; the issue of an outcome that does not rely on that
    evidence, as with DF6 deferred, need not name it.
    Changed in fix round 2 on the deferral seats' conditions: the
    withdrawal's close and what takes the field's place are added, and
    so is the requirement that the issue accepting a positive C relying
    on R2 name the note's record of that evidence in its body (changed
    in fix round 3 on the deferral seats' conditions: this note omitted
    that requirement), since
    the rule for a positive C relying on R2, in DF6's row, its bullet of
    "The link rule" and OP-20, required DF6's issue closed and its field,
    which this branch never files. Changed in fix round 3 on the
    deferral seats' conditions: (2) was reviewed with no exception,
    though where (1) shows no documented interface it cannot be made;
    the evidence was not said to be the same as DF6's proof, nor where
    (2) and its review are recorded; the withdrawal was not said to be
    made before these criteria are accepted, nor to take R2 out of
    IC10.1 and IC10.2 at once; and the issue that names the note's
    record was the one that accepts a positive C relying on R2 alone.
    Changed in the judgement on the deferral seats' conditions: the outcomes
    relying on that evidence did not name an assessment of an eligible
    R2 from it where C chooses another route or ends undecided.
  - N6, N7 and N9 have no row here.

**DF1's ruling, and the seats' agreement.** Added in the DF1 seat's
record. The controller's ruling: each argument DF1 lists stays open
after the DF1 gathering. For each that needs a guarantee, no primary
source the gathering read documents it. Two were not asked of the
gathering, and wait for B's measurement, not for a guarantee: lookup
step 1 and K2 step 2 (the third rule below). A may close with each of
them open. For each candidate an argument that lacks a guarantee
touches, C judges the argument as it stands: a positive C for that
candidate needs the guarantee found at a primary source, or the design
showing that it does not depend on it. Otherwise the argument is, for
that candidate, an observation that cannot be obtained (9.5); the
first rule below says when 9.4 applies instead. For the two measured
steps, C judges B's measurement, as the third rule below says. B's
falsification attempts and host measurements are not blocked: they
consume the decision to defer, not the proof. DF1's deferral issue
holds the open arguments, the decision needed and the evidence that
settles each. Changed in fix round 1 on the DF1 seat's record: the
ruling gave every argument's openness as a guarantee not found, these
two steps included; for the arguments that need a guarantee it is
unchanged.

The refutation seat (DeepSeek Flash, effort max) on f42d5e1 reviewed
that ruling on 2026-11-30, with no web access. Its family wrote none of
this document and raised none of F5, F6 or F7. It was one of the two
gatherers of note §2.12, and was asked to judge the ruling, not its
gathering. Its verdict, per group of DF1's arguments: 10.2's lookup
steps 1 and 2 for K1 and K3, stands; 10.2 step 3, single-read and
multi-read, stands; K2 step 1 beyond G7, and K2 step 2, stands; the
shared-binding lookup's steps 1 to 3, stands; 10.3 steps 2 to 5,
stands; 10.5's open keys, stands. Overall: the ruling stands, with
medium confidence, on four conditions. Its agreement covers the
arguments DF1 listed at f42d5e1. K2's channel step 3 was not in that
list, and this seat gave it no verdict: its fourth condition said the
step's missing facts are OP-25's, which DF1 holds under the
FUSE-liveness key, and asked that the step be named. Its verdict on
10.5's open keys covers FUSE liveness as a key, not the step.

A second refutation seat (GLM 5.4, effort high, research mode) ruled
on K2's channel step 3 alone, on 2026-11-30, from a read-only clone at
6fa2ecb, with no web access; it was resumed once after its turn cap.
Its family wrote none of this document and raised none of F5, F6 or
F7. Its verdict: the ruling stands for that step, on five conditions.
No guarantee the gathering found completes the step: OP-25's partial
facts do not, and OP-25 lists as not found the facts the step needs.
The step's openness leaves a positive C available to a design that
does not depend on what the kernel does at unmount or abort (IC4.3
case (c); IC5.4). No consumer that needs the proof is left unblocked,
and the ruling conflicts with none of 13.7, 9.4 and 9.5. Its ruling
is for K2's channel step 3 alone. It settles nothing on K2's steps 1
and 2, on K2's shared-binding lookup, or on 10.5's FUSE liveness
beyond what the first seat's verdict on 10.5's open keys covers. That
is its fifth condition; its first was that this record say which seat
ruled on the step.

This document carries the first seat's four conditions, and the second
seat's second to fourth, as rules:

- **A missing guarantee is never a no-go** (the first seat). For a
  candidate an argument that lacks a guarantee touches, the missing
  guarantee alone gives the undecided outcome (9.5). A bounded no-go
  (9.4) needs other reviewed evidence that a criterion cannot hold for
  that candidate, or an owner's cost decision (IC18.2). Section 10's
  opening, 9.4, 9.5 and DF1's row say so.
- **The deferral issue is required** (both seats). The agreement does
  not replace DF1's deferral issue. A is not accepted until that issue
  is filed and named in DF1's row, with the decision needed and the
  evidence that settles each argument, K2's channel step 3 included.
  The filed issue is #296.
- **Two arguments were not asked of the gathering** (the first seat).
  Lookup step 1 (for K1, K3 and K2's shared-binding lookup) and K2 step
  2. The evidence that settles each is B's measurement, not a further
  search. Step 1: which kernel identifier the header's pid is, and in
  which pid namespace it is expressed (note §2.1). K2 step 2, an entry
  question: the four ways a non-member's request may arrive (10.2), the
  first three from note §2.7, measured by B under IC5.2, and the fourth
  under IC3.9. DF1's row names both. Neither is a missing guarantee: C
  treats either as unobtainable only on 9.5's own terms. A clean run of
  either supplies no missing guarantee (IC16.4). B's entry measurements
  alone do not establish K2 step 2's property, that only a member can
  cause a request: that stays a design argument (AE-F; IC9.6), which
  B's measurements attempt to falsify. Section 10's opening says so.
- **K2's channel step 3 is one of DF1's arguments** (the first seat,
  and the second). 10.2's "Status in A" says F6 applies to K2 through
  it. DF1's row names it, with OP-25 (FUSE liveness) as its missing
  facts. A positive C for K2 on it needs the guarantee found at a
  primary source, or a design that does not depend on it; a clean run
  cannot close it (section 10's opening; IC16.4). OP-25's partial
  facts, the abort of waiting requests and `ENODEV` after an unmount,
  do not complete it.
- **B's race experiment for K2 needs only the decision to defer** (the
  second seat). OP-25 names it beside DF1. It consumes the decision to
  defer, not the outstanding proof ("What a link blocks"; "The link
  rule"). The second seat ruled on OP-25 alone. The controller applies
  the same reading, for consistency and not as that seat's ruling, to
  OP-5, OP-6, OP-8, OP-21, OP-26 and OP-29: OP-5, OP-6, OP-8 and OP-26
  say the same of the B work they name; OP-21 and OP-29 name C, where a
  positive C needs the proof or a design that does not depend on it.
  Changed in fix round 2 on the DF1 seat's record: this rule's last
  sentence read as the second seat's, for six rows it did not rule on.

Changed in fix round 1 on the DF1 seat's record: the paragraph on the
first seat said its agreement covered K2's channel step 3; it now says
what that seat covered, the second seat's paragraph is added, and the
heading names both seats. The first rule speaks of an argument that
lacks a guarantee, where it said an open argument; the second names
both seats and K2's channel step 3; the third and fourth gain what
their evidence does not establish; and the fifth is added.

**DF1's carrier.** Added in the split of DF1's carrier, in place of
the block "DF1's records". How DF1's deferral reaches its consumers,
and DF7's decision per candidate, is the design of the carrier design
issue, DF1c: a class S design issue of stage A, whose design is
accepted before the experiment plan is, since the plan's groups for
lookup step 1 and K2 step 2 follow it (IC16.12; section 11); so it is
accepted before any B issue is filed, and before C on any outcome.
It is accepted after A's acceptance, the owner's acceptance of these
criteria (section 11), so that it meets the requirement below as
accepted (property 7): a requirement, stated here. So DF1's and DF7's
own issues, filed before A's acceptance (item (3); OP-18), are filed
before it is accepted ("The link rule", DF1c).
These criteria state the requirement the carrier must meet, below:
the issues they already name (DF1's deferral issue, DF7's design
issue, B's issues), what is held and what is not, and the least the
carrier must record. Which further issues carry DF1's proof and DF7's
decision per candidate, which fields connect them, and the full closed
list of dispositions are DF1c's. Changed in fix round 1 on the split
of DF1's carrier: the design was due before the first B issue is
filed, which is after the plan that groups them is accepted; and this
paragraph said the criteria name none of the carrier's issues, fields
or dispositions, where property 2 names the B issues' blocker and
property 3 a minimum of dispositions. Changed in fix round 2 on the
deferral seats' conditions: the two sentences on this design's
acceptance after A's are added; nothing ordered the two, so DF1's and
DF7's issues were filed "possibly before" this design is accepted, and
their exception in "The link rule" had no time for one filed after it.

On 5d3bb3b a judgement seat upheld two majors against DF1's carrier,
and the owner permitted its redesign as a count of its own on
2026-11-30. The redesign of DF1's carrier (10d6df2) gave DF1 a record
per candidate, a closed list of dispositions and rules for each
outcome of C, and three fix rounds followed (b27727d, 8fa41e1,
e7189b8). Each round's verification found new majors, across the two
seats, in mechanism the round before had added: the GPT-6.2 Sol seat
(effort xhigh) 4, 3, 4 and 6, and the Gemini 4 Carbon seat (effort
high) 3, 0, 3 and 2, on the redesign and on fix rounds 1, 2 and 3. On
2026-12-01 the owner split it: these criteria keep the requirement
below, and the mechanism moves to DF1c. DF1c's input is the carrier
text the split removed, from fix round 1 on the link rule, the
deferral rows' fixes, the redesign of DF1's carrier and its three fix
rounds, with those rounds' verifications' findings. DF1's ruling, both
seats' agreement and conditions, and what settles each argument are
unchanged. Changed in fix round 1 on the split of DF1's carrier: this
paragraph said that each verification found new majors, which the
Gemini seat's 0 on fix round 1 does not bear out; and it named the
rounds' text as DF1c's input, where the split's notes also send
fix round 1 on the link rule and the deferral rows' fixes there.

The split (480b14a), which the owner permitted on 2026-12-01, failed
its verification by both seats: the Sol seat found four majors, and the
Gemini seat five. Fix round 1 on it (b8cae34): the Gemini seat passed
it with minors, and the Sol seat found three majors. Fix round 2 on it
(3d86344): both seats passed it with minors. Those minors are fixed in
the commit that adds this paragraph, under the stop rule
(`docs/workflow.md` §3 step 7), and that fix is not verified again.
Changed in the split's minors: this paragraph is added.

The requirement applies to each of DF1's arguments, and to DF7's
decision as far as a candidate's positive C relies on a served arm on
a shared binding (IC16.1 (b)), with how DF7's issue, and the served
arms' B issues it blocks, close on each outcome of C, a bounded no-go
that skips B included (changed in fix round 1 on the split of DF1's
carrier: that outcome is named). The carrier has these properties:

1. **Held only by what it consumes, per candidate.** What must be
   held: the acceptance of C's reliance on a part of DF1's proof that
   is still outstanding, for a candidate, until that part is settled;
   and the acceptance of C's reliance on a served arm on a shared
   binding, for a candidate, until DF7's supersession is accepted. What
   must not be: anything held by another candidate's or another
   argument's open proof, or by a part of a scope it does not rely on;
   and anything that produces a proof (B's measurements and
   falsification attempts; C's design work) held by what it produces.
   Which issue holds what, and through which field, is the design's
   (property 5). Changed in fix round 1 on the split of DF1's carrier:
   this property had every issue that needs a part of DF1's proof, or
   DF7's decision, blocked through a GitHub field by the issue that
   holds exactly that part for its candidate, which put a field on
   C's issue, swept in the served arms' B issues, and fixed how finely
   the issues are cut.
2. **Measured steps.** Where C relies on B's measurement (lookup step
   1; K2 step 2), the acceptance of that reliance is blocked by the B
   issues that make it: "for unmeasured operating-system behaviour,
   the measurement is the blocker" (`docs/workflow.md` §3 step 3). B's
   issues are filed only after the experiment plan is accepted
   (section 11; IC16.12), and the plan groups them as the design says;
   the design says what exists before then (changed in fix round 1 on
   the split of DF1's carrier: the plan's grouping is named).
3. **Closure, on every outcome.** Every valid outcome of C, a bounded
   no-go that skips B included (IC18.4), closes DF1 and DF7 as follows.
   - **Dispositions.** Each of DF1's arguments gets a recorded
     disposition for each candidate it touches, and, where evidence
     splits that candidate's scope (at an exclusion's bounds, IC15.4
     and IC18.1 to IC18.3, or where C's choice stops), one for each
     part of it, so one candidate can hold different dispositions on
     different parts. Each comes from a closed list that the design
     fixes and that has at least these: the guarantee found at a
     primary source; the design shown not to depend on it, which
     includes, where section 10 allows them, 10.2's check from
     documented facts that detects every case in which step 2 fails,
     and refuses (RC3), and 10.5's design that notices reuse before any
     attribution; a reviewed B result that C has judged, for the
     measured steps; "not run", with its reason, on a valid bounded
     no-go (IC18.4); a missing result on the undecided outcome (9.5;
     UD1 to UD3); a bounded no-go supported independently (IC18.2),
     naming its ground; and, for a measured step on a part where its B
     result has IC16.2's reviews closed and only C's own work is lacking
     (C's judgement of that result, or, for K2 step 2, C's design
     argument that only a member can cause a request, or its pass by
     C's design review), that result awaiting C: the disposition says
     which of C's work is lacking, and the results are kept (9.3;
     IC18.4; UD2). Each says which it is: proof of the argument; administrative
     closure; or a reviewed B result that awaits C, which is neither, and
     is never a missing result under UD1, since nothing from outside C
     is missing. No disposition erases reviewed proof, or carries an
     exclusion or an open question beyond the bounds of its evidence
     (IC18.3). Where an exclusion on independent grounds reaches a part
     on which an argument has reviewed proof, the record keeps both: the
     proof stands, and the exclusion is noted beside it, with its ground
     and its bounds.
   - **Proof.** A disposition is proof only with the reviews section 10
     requires for that step: for a guarantee, the controller's check at
     the primary source (section 10's opening); for a design argument,
     its check by C's reviewers, and the security review where 10.2
     asks for it (its lookup steps 2 and 3), with RC3's documented facts
     checked by the controller; for a B result, IC16.2's reviews,
     closed, and C's judgement of it (DF1's ruling). For K2 step 2 a
     reviewed B result alone is not proof: that only a member can cause
     a request stays a design argument (AE-F; IC9.6), which B's
     measurements attempt to falsify (the third rule above).
     Administrative closure never counts as proof, nor does a reviewed
     B result while it awaits C, and a missing guarantee alone is never
     a no-go (the first rule above).
   - **DF1's issue** closes only once every argument it holds has, for
     each candidate it touches, a recorded disposition from that list.
   - **DF7's issue** closes only on a recorded disposition. A served
     arm's B issue never runs, and is never ready
     (`docs/workflow.md` §6), unless the supersession is accepted,
     whatever disposition DF7's issue closes on and whenever that B
     issue is filed (IC16.1 (b)). A disposition that is not the owner's
     acceptance never stands for it, and arms that did not run, or an
     observation that is missing, never show that a served arm is not
     needed. DF7's disposition says which of these it is, and so tells
     a decision apart from a point never reached: the owner's acceptance of the
     supersession; a finding, on DF7's own evidence (the observation
     arms' reviewed results, recorded in the issue), that no candidate
     still open is worth a served arm on a shared binding; the owner's
     decision not to accept it, a recorded "cannot be obtained" (UD5)
     included; and administrative closure, where the point is never
     reached, which is never that finding and never the acceptance: each
     candidate that would rely on such an arm is excluded (IC18.1 to
     IC18.3), a positive C chooses a design and scope that do not rely
     on one (9.3), or C closes undecided (9.5) before the point is
     reached; the disposition says which, as the reason it gives (changed
     in the split's minors: "because no candidate C can still choose
     would rely on such an arm", which named the first case alone).
     DF7 may also close administratively, as part of closing C on a valid
     bounded no-go (9.4), where the DF7 decision was never reached. In
     the disposition, record the no-go's ground and bounds, identify any
     shared-binding served-arm scope outside the exclusion the no-go
     records, and link the open IC18.5 issue. Record the evidence or
     decision needed to reopen that scope in both the DF7 disposition and
     the IC18.5 issue. DF1c's design says how that unresolved scope
     reaches a later DF7 decision. Served-arm authorisation still
     requires the owner's acceptance of the applicable supersession.
     (Changed in the DF7 bounded-no-go closure correction: the previous
     list ended with "or C closes undecided (9.5) before the point is
     reached". It gave no administrative reason for a bounded no-go
     before the DF7 decision with served-arm scope outside the exclusion.)
     On any disposition but the owner's acceptance, each served arm's B
     issue that DF7's issue blocks and that is still open is closed "not
     run", with that disposition as its reason and what IC18.4 or UD3
     keeps for it on those outcomes, before DF7's issue closes; and one
     filed after DF7's issue has closed is closed "not run", with the
     same reason, in the step that files it. So DF7's closure never
     leaves a served arm's B issue open with no reason recorded.
   - **B work no longer needed.** On a positive C, each part of a B
     issue's measurement that has not run and that C no longer needs
     gets a recorded "not run", with its reason, whether that B issue
     serves only candidates or parts C does not choose or also serves
     the chosen scope: a part C does not choose, with its exclusion as
     the reason where one reaches it (IC16.12), and otherwise why it was
     no longer needed; and a measurement of a part C chooses that proof
     independent of it (for lookup step 1 or K2 step 2, the guarantee or
     the design) has made unnecessary there, where no "result: C" row
     of the chosen candidate needs it (9.3). Every executed result is
     kept. A B issue closes once what its acceptance asks of the parts
     that ran holds, their results' reviews closed (IC16.2;
     `docs/workflow.md` §6), and every part it serves that has not run
     has its "not run", so none stays open with work no longer needed,
     and none holds C's reliance by such work (property 1). On the other
     outcomes IC18.4, UD2 and UD3 say how. Changed in the split's
     minors: a B issue closed "once its measurement on every part it
     serves has run or has its 'not run'", which left the reviews
     implicit.

   Changed in fix round 1 on the split of DF1's carrier: this property,
   "Closure vocabulary", gave dispositions per candidate alone; it
   named "a reviewed B result" without the reviews that make a
   disposition proof, or the rule that for K2 step 2 a B result alone
   is not; and it gave no closing rule for DF1's issue, DF7's issue,
   the served arms' B issues or the B work a positive C no longer
   needs. Those rules are restored from the text the split removed, as
   requirements and without its mechanism: DF1's issue's from 5d3bb3b
   (fix round 1 on the link rule), DF7's from the deferral rows' fixes
   and fix round 1 on the redesign of DF1's carrier, the last from fix
   round 3 on it, and the reviews from its fix round 1 and from 10.2.

   Changed in fix round 2 on the split of DF1's carrier: three
   distinctions the redesign's text drew were still dropped, and are
   restored as requirements, without its mechanism. The list had no
   disposition for a measured step whose reviewed B result lacks only
   C's own work, and no rule keeping an independent exclusion beside
   reviewed proof on one part (fix rounds 2 and 3 on the redesign of
   DF1's carrier); "a reviewed B result" now says that C has judged it.
   The last bullet gave "not run" only to B work that serves only
   candidates or parts C does not choose, not to the unrun part of a B
   issue that also serves the chosen scope, nor to a measurement that
   independent proof made unnecessary, and gave no rule for when such a
   B issue closes (fix round 3 on it). And DF7's bullet did not require
   its disposition to tell a point never reached from a decision, nor
   each served arm's B issue it blocks to be closed "not run" before
   DF7's issue closes on any disposition but the acceptance, and a later
   one in the step that files it (the deferral rows' fixes and fix
   rounds 1 to 3 on the redesign of DF1's carrier).
4. **Nothing depends on filing order.** No rule picks an issue by when
   it is filed; each consumer is identified by what it consumes.
5. **Expressible on GitHub.** Only "blocked by", sub-issue
   relationships and issue bodies, and a relationship only between
   issues that concern the same thing (`docs/workflow.md` §6). The
   design makes as few issues as property 1 allows, and says how many
   and when each is filed.
6. **A's gate stays fileable in A.** What OP-18 makes due before A's
   acceptance needs no B, C or D issue to exist (item (3) above). What
   can exist only once an issue of C or of B does is filed then, and
   the design says by whom (changed in fix round 1 on the split of
   DF1's carrier: "once C's issue or B's issues do", which assumed C
   has one issue).
7. **Consistent** with 9.3, 9.4, 9.5 (UD1 to UD3), section 10,
   section 11, IC15.4, IC16.1, IC16.2, IC16.4, IC16.12, IC16.13, IC18.1
   to IC18.4, section 12, this section, OP-18, and `docs/workflow.md`
   §3 step 3 and §6. A change the design needs to any of them but
   `docs/workflow.md` is made as a named change to these criteria.
   Where DF1c's design needs a change to `docs/workflow.md`, that is a
   separate change to that file, of the class `docs/workflow.md` §1
   gives it once its scope is known, reviewed as that class requires
   and approved by the owner; these criteria only name it (changed in
   the deferral rows' remaining points: "to any of them is made as a
   named change to these criteria", which reached `docs/workflow.md`,
   a file these criteria do not change; changed in fix round 1 on the
   deferral seats' conditions: "a separate class P change", a class
   fixed before the change is known). After the owner has accepted
   these criteria, a change to them that DF1c's design needs is a named
   change, reviewed as this document's class S changes are, and
   accepted by the owner (changed in the deferral rows' remaining
   points: this sentence is added; no text said which review such a
   change needs). Changed in fix round 1 on the
   split of DF1's carrier: section 10, section 11, IC15.4, IC16.1,
   IC16.2, IC16.13, IC18.1, IC18.3 and UD1 to UD3 are added.

**The deferral seats, DF3 to DF10.** Changed in the deferral seats'
conditions: this block is added. The refutation seats item (2)
requires for DF3, DF4, DF5a, DF5b, DF6 and DF10 ruled on 2026-12-01,
each from a read-only clone at c263196.

- **GLM 5.4, effort high, research mode: DF3 and DF4.** Its family
  wrote none of this document and raised neither F11 nor F12, as its
  ruling states. DF3: stands, on five conditions (D3-1 to D3-5), with
  the issue's disposition on 9.4 and 9.5; not yet in force while the
  issue is not filed. DF4: stands, on four conditions (D4-1 to D4-4),
  with IC19.1 kept; not yet in force while the issue is not filed. It
  recorded that #275's text is not in the clone, so that its rulings
  rest on this document's account of #275, and that the owner's
  acceptance of the narrowings has no record in it (OP-4; OP-18).
- **GPT-6.2 Sol, effort xhigh: DF5a, DF5b, DF6 and DF10.** Its family
  wrote none of this document (IC16.2's seats). Its verdict: fail, on
  three majors. DF5a fails (a), (b) and (c): IC3.8 gave B every result
  of IC3, where N1 gives part of them to D, and DF5a's decision cell was
  empty. DF5b fails (b) and (c): its decision cell was empty, and
  section 12 did not hold scoped writes for D's M3 qualification. DF6
  fails (b) and (c): its evidence did not say what shows whether a Rust
  module needs `unsafe`, what closes its issue if the owner drops R2,
  or how C proceeds while R2 is unresolved. DF10 stands, on conditions:
  its issue filed and named before A's acceptance, the seat's agreement
  recorded, and the owner's decision to seek no site input now recorded
  before the issue closes; C and any separate comparison issue get the
  field when filed, also once the issue has closed.

What this change carries. GLM's conditions: D3-1 and D4-1, each issue
filed and named before A's acceptance, are item (3) and OP-18 as they
stand; D3-2 and D4-2, each issue's close, with its disposition on 9.4
and 9.5, are in DF3's and DF4's rows and in "The link rule"; D3-3 is
met by adding IC7.2 and IC7.3's tests to section 12's per-row evidence,
the smaller of its two options, since that list is the gate's
acceptance criterion; D3-4 and D4-4, the suppliers, and D3-5, DF3's
decision, are in the rows; D4-3, what D's issue for MIN1 and MIN2 is,
is in DF4's row; IC19.1 is unchanged, and DF4's row names an
operational claim as a consumer of its proof. Sol's fixes: IC3.8 names
the results each stage asserts, IC5.4's scope-end cases staying in B;
DF5a's and DF5b's decision cells are filled; DF5a's issue gets its
close and its disposition on 9.4 and 9.5, as DF3's; section 12 holds
scoped writes, and an operational claim for writes, for D's M3
qualification issue, and leaves read-only enablement free of it;
DF5b's evidence names L6 point 5's release fixture; DF6's row keeps the
interface, the `unsafe` analysis and the owner's decision apart, says
how each settles and how its issue closes, and, of C, only the issue
that accepts an outcome of C relying on DF6's evidence gets the field
to DF6's issue
("The link rule"; N2; OP-20; changed in fix round 1 on the deferral
seats' conditions: "C gets no field to DF6's issue"; changed in fix
round 3 on the deferral seats' conditions: "a positive C relying on
R2"); DF10's row records the owner's
decision and its close. These are to be confirmed by the same seats'
re-ruling of this change. Until a seat finds its rows stand on this
text, no agreement of its counts as recorded under item (2).

**The rounds and the re-rulings.** Changed in fix round 3 on the
deferral seats' conditions: this paragraph is added (changed in the judgement on the deferral seats' conditions:
it read "Added in fix round 3 on the deferral seats' conditions"). The verifications of this change found, of majors:
at 4b8829b, three by GPT-6.2 Sol and two by Gemini; at f84f78f (fix
round 1), four and two; at c993044 (fix round 2), one and one, the
same major in both. The seats' re-rulings: GLM 5.4 found DF3 and DF4
stand at 4b8829b; GPT-6.2 Sol found DF5b and DF10 stand at 4b8829b,
DF5a at f84f78f, and DF6 at c993044. The owner permitted this round,
fix round 3, on 2026-12-01, scoped to that major and the minors of the
verifications of c993044. This round records those findings and does
not change the rows' seat cells, OP-18's sentence on the seats or the
paragraph below; it changes DF6's text after c993044, the commit Sol's
re-ruling of DF6 read. The verification of d53755b, fix round 3,
found two majors by GPT-6.2 Sol and none by Gemini, which passed with
two minors. A judgement seat, GLM 5.4 (effort max), ruled on
2026-12-01 that the first major does not hold and the second holds:
the no-field example of an outcome made after the owner's withdrawal
of R2 also covered one that relies on DF6's evidence. Under the stop
rule, the judgement on the deferral seats' conditions fixes that
major and the minors of both verifications, and only the judgement
seat checks it. Changed in the judgement on the deferral seats' conditions: this
record, and the qualification of the seats' rulings in the gate
summary and OP-18, are added.

**Status at the criteria acceptance gate (2026-12-03).** Item (2) has
the recorded agreements for all its seats. The two DF1 seats together
cover every argument DF1 lists, including K2's channel step 3. On
`dde71b4a1675`, GLM 5.4 (effort high) confirmed DF3 and DF4 in its
original seat and confirmed DF10 as the replacement seat. DeepSeek
Flash (effort high) confirmed DF5a, DF5b and DF6 as the replacement
seats. The [current-text seat record](../reviews/2026-12-03-276-current-text-seats.md) gives their source checks and
dispositions. The earlier rulings above remain the history.

Item (3) is met. The filed deferrals are DF1 (#296), DF2 (#303),
DF3 (#298), DF4 (#299), DF5a (#300), DF5b (#302), DF6 (#294) and
DF10 (#293). The filed design issues are DF1c (#295), DF7 (#297),
DF8a-1 (#304), DF8a-2 (#305), DF8b (#301) and DF9a to DF9d
(#306, #307, #309 and #310), one for each DF9 approval. All their
numbers are in the rows below. OP-4 records that the owner accepted
all nine narrowings. For item (1), OP-1 records the owner's strict
reading. The owner accepted these criteria on 2026-12-03 at
`fe4eb49ae0db`, settling item (1) under section 4.1 and OP-1.

| Ref | What | Decision or evidence needed | What settles it | Its own issue | Consumers (linked when filed, as "The link rule" says) | Refutation seat |
|---|---|---|---|---|---|---|
| DF1 | F5, F6, F7: arguments owed in A that lack a documented guarantee, or, for lookup step 1 and K2 step 2, wait for B's measurement (changed in fix round 1 on the DF1 seat's record): 10.2 steps 1 and 2 of the lookup table, for K1 and K3; 10.2 step 3, per variant (below); 10.2 K2 step 1 as far as G7 does not reach (the descriptor's association with its mount and its exclusive custody, per route) and K2 step 2; 10.2 K2 step 3 (a request outstanding when the scope ends or the feature is withdrawn; OP-25); 10.2's lookup steps 1 to 3 for K2's shared-binding lookup; 10.3 steps 2 to 5; 10.5's open keys | Per argument: either the guarantee, or a ruling that A may close with that argument open and C judged on it. The ruling, and the seats' agreement to it, are recorded in 13.7 ("DF1's ruling"): the seat on f42d5e1 for every argument here but K2 step 3, and a second seat on 6fa2ecb for K2 step 3 alone. Changed in fix round 1 on the DF1 seat's record: this cell credited one seat with every argument here | A further gathering into the research note for OP-5, OP-6, OP-8, OP-21, OP-25 and OP-26, each read at a primary source; a guarantee found closes its step. **Lookup step 1 and K2 step 2: B's measurement.** Neither was asked of the gathering. Lookup step 1 (for K1, K3 and the shared-binding lookup): which kernel identifier the header's pid is, and in which pid namespace it is expressed (note §2.1). K2 step 2, an entry question: the four ways a non-member's request may arrive (10.2), the first three from note §2.7, measured by B under IC5.2, and the fourth under IC3.9. Neither is a missing guarantee, and C treats either as unobtainable only on 9.5's own terms. A clean run of either supplies no missing guarantee (IC16.4), and B's entry measurements alone do not establish K2 step 2's property, that only a member can cause a request: that stays a design argument (AE-F; IC9.6). **K2 step 3:** OP-25's facts, as for FUSE liveness under 10.5. OP-25's partial facts, the abort of waiting requests and `ENODEV` after an unmount, do not complete the step: a positive C for K2 on it needs the guarantee found at a primary source, or a design that does not depend on it, and a clean run cannot close it (IC16.4). **Step 3's obligation, per variant.** Single-read (K1-ps by the session field of one read; K1-au by one read; K1-cg by one read of the cgroup file; K3 by one registry lookup): that the one read returns one indivisible value (OP-26); K1-cg by one session lookup by process reference has the same obligation: G4 covers the recycling race inside the lookup and not the instant of the membership it reports, so it stays open with the others until a primary source states that property, or the design shows it does not depend on it. Multi-read (any variant once it also needs the thread's process, a property of the grouping or section 7.2's evidence of intent; and K2's shared-binding lookup): a documented snapshot, or a documented validation that detects a change between the reads. If none is found, the argument stays open and is, for the candidates it touches, an observation that cannot be obtained (9.5). That alone is never a bounded no-go: 9.4 needs other reviewed evidence that a criterion cannot hold for the candidate, or an owner's cost decision (IC18.2). **Changed in fix round 2 on OP-17: the gathering was made** on 2026-11-30 by two families, for these six points and OP-29, and the controller checked the quotes the note marks "checked" (note §2.12). It found no documented guarantee that completes any argument above. Lookup step 1: not asked of the gathering. What the note has is unchanged (§2.1): fuse(4) describes the header's pid as the requesting process's, libfuse's two headers describe it differently (a thread id; the process id of the calling thread), and which kernel identifier it is, and in which pid namespace it is expressed, are NOT VERIFIED. Step 2: no page read says a pid is held while a request is outstanding. Step 3, single-read: no page read says that one read of a file a variant uses returns one indivisible value. The only related statement, on the kernel's `/proc` page, is about `maps` and `smaps` alone: consistent output of those can be had only in a single read. That is a condition consistency needs, not a statement that a single read is consistent. Step 3, multi-read: no snapshot or validation found. K2 step 1 beyond G7: fuse(4) ties a descriptor to one filesystem, not to the scope's mount at handover, and a passed descriptor is a duplicate (quoted by both gatherings, not checked by the controller), so nothing found gives exclusive custody. K2 step 2: not asked of the gathering (entry, `/proc/<pid>/root`, propagation and a passed directory); it stands on note §2.7 as before. K2 step 3 was not listed here before the DF1 seat's record; OP-25 records what the gathering found for it: the error after an abort or a daemon's death, and what becomes of a request the daemon holds unanswered, were not found. The shared-binding lookup's steps 1 to 3: as K1's; one namespace gives equal numbers, and the converse is not stated. 10.3 step 2: no peer pidfd in released documentation. Step 3: the peer credentials are documented as those in effect at `connect`; for a cgroup, session or namespace, no page read gives a value as of `connect`. Steps 4 and 5: a passed socket is a duplicate (G5's third sentence, quoted by both gatherings, not checked by the controller), and nothing found gives an exclusive reader or one writer per frame. 10.5's open keys: no reuse or lifetime statement found for a cgroup path, a namespace's identity, the audit session id or a keyring serial; for FUSE liveness, fuse(4) documents `ENODEV` from the device's read and write once the filesystem was unmounted, and what the daemon gets after an abort or another teardown was not found; the security label was not gathered. So each argument stays open. Changed in fix round 1 on the DF1 record: lookup step 1 and K2 step 2 are marked not asked; step 3's `maps` statement and `ENODEV` keep the direction of the pages' conditions. Under 13.7 each needs the refutation seat's agreement before A closes with it open (OP-18). Changed in the DF1 seat's record: that agreement is recorded for every argument above (13.7, "DF1's ruling"), where this row said none was; K2 step 3 is added to the list, with OP-25 as its missing facts; the evidence that settles lookup step 1 and K2 step 2 is named; and a missing guarantee is said never to be a no-go. Changed in fix round 1 on the DF1 seat's record: the agreement is recorded per seat (the first for the arguments listed at f42d5e1, a second for K2 step 3 alone); lookup step 1 and K2 step 2 are said not to be missing guarantees, with what B's measurements alone do not establish; and K2 step 3 gains what OP-25's partial facts do not complete | #296 (the deferral issue). Due before A is accepted, with the decision needed and the evidence that settles each argument; the seats' agreement does not replace it (changed in fix round 1 on the DF1 seat's record: "the seat's"). Its carrier is DF1c's (13.7, "DF1's carrier"): what other issues carry DF1's proof, and how this issue closes on every outcome of C, a bounded no-go that skips B included, which is only once every argument here has, for each candidate it touches, a recorded disposition from DF1c's closed list (property 3; changed in fix round 2 on the split of DF1's carrier: "on every outcome of C" is added, as 9.4, 9.5 and property 3 give it). Changed in the split of DF1's carrier: it closed when every DF1 record had closed, the records being filed with C's issue (the redesign of DF1's carrier); before that, when each argument had a guarantee recorded or, in "C's record", a disposition for every candidate it touches (fix round 1 on the link rule). Changed in fix round 1 on the split of DF1's carrier: the split left this issue's close to DF1c with no rule; the rule of fix round 1 on the link rule is restored, as a requirement and without "C's record" | As DF1c designs it (13.7, "DF1's carrier"): what accepts C's reliance on each argument here, per candidate, and what blocks it; where C relies on B's measurement of lookup step 1 or K2 step 2, the B issues that make it. B's falsification attempts and host measurements for IC4.1 to IC4.4 and IC5.9 name this row's issue in their bodies and are not blocked by it: they consume the decision to defer, not the proof. C's design work consumes only the decision to defer too, and is not held by the proof it produces; which issue it is done in, and which issue names this row's issue in its body, are DF1c's. A clean run used as closing F5, F6 or F7 is not a consumer: IC16.4 forbids it. Changed in the link rule: they "link to it". Changed in fix round 1 on the link rule: the blocked consumers were "a positive C, for each candidate an open argument touches, and any use of a clean run as closing F5, F6 or F7". Changed in the split of DF1's carrier: fix round 1 on the link rule blocked the first D issue of each candidate with a positive C by this row's issue, and had C's issue carry the dispositions and name this row's issue unblocked; the redesign of DF1's carrier and its fix rounds made the consumer a DF1 record per candidate, a sub-issue of C's issue, blocked by the B issues and, where needed, by DF7's issue, with its dispositions per part. Both are DF1c's input. Changed in fix round 1 on the split of DF1's carrier: the split wrote "what they take from it is the decision to defer" for the words of 5d3bb3b now restored, with no note, and dropped C's issue from this cell with nothing in its place; and the B issues were named for the two measured steps whether or not C relies on the measurement | seat, for each argument A is to close with still open; none if all are completed. Recorded: the refutation seat (DeepSeek Flash, effort max) on f42d5e1 agreed on 2026-11-30 for every argument this row listed at that commit, on four conditions; a second refutation seat (GLM 5.4, effort high) on 6fa2ecb, with no web access, agreed on 2026-11-30 for K2 step 3 alone, on five conditions. 13.7 carries both seats' conditions. Changed in fix round 1 on the DF1 seat's record: this cell credited the first seat with K2 step 3 |
| DF1c | The carrier design issue: the design of how DF1's deferral, and DF7's decision per candidate, reach their consumers, and of how DF1's and DF7's issues close on every outcome of C (13.7, "DF1's carrier"). Added in the split of DF1's carrier; changed in fix round 1 on it: how the issues close is named | A mechanism that meets the seven properties of 13.7's "DF1's carrier", property 3's closing rules included, reviewed as class S design (changed in fix round 1 on the split of DF1's carrier: those rules are added to property 3) | Its design review, by two families, and the owner's acceptance, after A's acceptance and before the experiment plan's (section 11; IC16.12; 13.7, "DF1's carrier"; changed in fix round 2 on the deferral seats' conditions: "after A's acceptance" is added). Its input: the carrier text the split removed, from fix round 1 on the link rule, the deferral rows' fixes, the redesign of DF1's carrier and its three fix rounds, with those rounds' verifications' findings. Changed in fix round 1 on the split of DF1's carrier: the acceptance had no date here, and the input named the redesign's rounds alone | #295 (its design issue: a design issue of stage A, filed before A's acceptance whatever the owner's choice on OP-4, as item (3) says; changed in fix round 1 on the split of DF1's carrier: "as DF7 to DF9 are", which item (3) counts under the OP-4 condition; changed in fix round 2 on the split of DF1's carrier: item (3) now counts DF7 to DF9's design issues with this one, outside that condition, since none of them is a deferral of a finding) | The experiment plan's acceptance: the plan groups the B issues for lookup step 1 and K2 step 2, and says what they block, as this design says (IC16.12), so this design is accepted first, and no B issue is filed before it. C's acceptance, where it relies on a disposition of DF1's or DF7's. And the close of DF1's and DF7's issues, with the served arms' B issues DF7 blocks, on every outcome of C, a bounded no-go that skips B included, and so also on an outcome that relies on no disposition of theirs (9.3 to 9.5; property 3): every outcome of C is entered after the plan is accepted (section 11; 9.4), so this design gives DF1 and DF7 their close on each. This design is accepted before any issue it gives either of these two consumers is filed, other than DF1's and DF7's own issues (changed in the split's minors: the order was added for the close; the cell gave it for C's acceptance alone; changed in the deferral rows' remaining points: "the issue it gives that close", which an issue filed before this design is accepted could not meet; changed in fix round 1 on the deferral seats' conditions: the order was given apart for each consumer, for C's acceptance "before the issue it gives that acceptance is filed", with no exception, and for the close "other than one already filed when this design is accepted", which any issue filed early would meet). The issue this design gives each consumer from stage C gets the field to this row's issue when it is filed, whether or not this row's issue is still open. DF1's and DF7's own issues are the one exception, for this reason: they are issues of stage A, filed before A's acceptance (item (3); OP-18), and so before this design is accepted, which comes after A's acceptance (13.7, "DF1's carrier"). If this design gives either of them a field to this row's issue, it gets that field when this design is accepted (changed in the deferral rows' remaining points: this sentence is added, as in 13.7's link rule; changed in fix round 1 on the deferral seats' conditions: it read "An issue already filed when this design is accepted, as DF1's and DF7's own issues may be", which any issue filed early would meet; changed in fix round 2 on the deferral seats' conditions: the two issues were filed "possibly before this design is accepted", which left the exception's time with no meaning for one filed after it). No B issue is its consumer for when it is filed (property 4). How each consumer is linked: 13.7, "The link rule". Changed in fix round 1 on the split of DF1's carrier: this cell named "the first B issue the experiment plan files", chosen by when it is filed, and "C's issue's acceptance"; the design was due before that B issue, and the plan's acceptance was not a consumer. Changed in fix round 2 on the split of DF1's carrier: the close of DF1's and DF7's issues was given on every outcome but named as a consumer only where C relies on a disposition of theirs, so no issue got the field for it on another outcome; and this design's acceptance before the issue of C's acceptance is filed is stated, where "The link rule" inferred it | Not a deferral of a finding: a decision of its own |
| DF2 | F5 on the real control endpoint (N4) | — | The cells of IC6.6's table and the planted cases of 10.3 (a live-opener move, a reuse, a transfer, an opener's exit), with a holder that only reads while the opener sends and a frame split between two writers, on the endpoint's implementation and its real return path | #303 (the deferral issue). Its supplier, the control endpoint's implementation, is a separate issue, also to be filed. It stays open until the evidence that settles it is recorded and reviewed: the cells of IC6.6's table and 10.3's planted cases, on the endpoint's implementation and its real return path. On a bounded no-go (9.4) or an undecided C (9.5), where D is never entered and the enablement gate's issue is never filed, it closes on a recorded administrative closure, with that outcome as its reason, which is never its evidence; if C is entered again on a reopening trigger (IC18.5; UD4) and is positive, it is reopened before D's issues are filed. Changed in the deferral rows' remaining points: the issue had no close | D's control-path issue, filed after a positive C, which names this row's issue in its body and is not blocked by it. Blocked by this row's issue: the enablement gate's issue (section 12); and an issue other than the gate's that makes an operational claim for a row (IC19.1), when the claim's issue is filed, whether or not this row's issue is still open (13.7, "The link rule"). Changed in the link rule: this cell named only the D issue. Changed in fix round 1 on the deferral seats' conditions: the operational claim is added, as in DF4's row | Not a move: #275's own owner column says "then the control endpoint's implementation" |
| DF3 | F11 on the token store (N5) | Whether IC3.4, IC7.2 and IC7.3 hold on the built token store, with scopes: a row's enablement waits on that (section 12), and where they do not hold, or the evidence is missing, the mode stays withheld there. Changed in the deferral seats' conditions: this cell gave "Whether a model is the experiment #275 asks of B", which the owner settles at OP-4 and this row's evidence does not | The same cases as the model in B, on the built token store, with scopes: IC3.4's, with no anonymous call observed on the wire; IC7.2's attempts in flight at a durable change, a sign-out included; and IC7.3's restart cases. Changed in the deferral seats' conditions: this cell gave "The model in B; the same cases on the token store, IC7.2's attempts in flight at a durable change, a sign-out included" | #298 (the deferral issue). Its suppliers, each a separate issue, also to be filed (section 6's supplier table): the token store's implementation, an issue of its own (MISSING; to be filed), and the rest of the token path; the working authenticated read path; and the test cell, since IC3.4's falsifier is an anonymous call observed on the wire. The token store's implementation is a supplier, not the D work that tests it, which is this row's consumer. It stays open until the evidence that settles it is recorded and reviewed. On a bounded no-go (9.4) or an undecided C (9.5), where D is never entered and the enablement gate's issue is never filed, it closes on a recorded administrative closure, with that outcome as its reason, which is never its evidence; if C is entered again on a reopening trigger (IC18.5; UD4) and is positive, it is reopened before D's issues are filed. Changed in the deferral seats' conditions: its supplier was "the token store" alone, and the issue had no close. Changed in fix round 1 on the deferral seats' conditions: the suppliers began "the token path, the token store among it", which did not tell the token store's implementation from D's test work on it | D's token test issue: the test work that runs these cases on the built token store and produces this row's proof, an issue apart from the token store's implementation, which is its supplier. It is filed after a positive C, is blocked by its suppliers' issues (the token store's implementation and the rest of the token path, the working authenticated read path, the test cell), and names this row's issue in its body without being blocked by it. No supplier's issue is blocked by this row's issue. Blocked by this row's issue: the enablement gate's issue (section 12), whose per-row evidence holds IC3's tests and IC7.2 and IC7.3's; and an issue other than the gate's that makes an operational claim for a row (IC19.1), which consumes this proof as that row's enablement does (section 12), when the claim's issue is filed, whether or not this row's issue is still open (13.7, "The link rule"). Changed in the link rule: this cell named only the D issue. Changed in the deferral seats' conditions: the D issue's blockers, and IC7's tests at the gate, are named. Changed in fix round 1 on the deferral seats' conditions: the D issue was "D's token issue", which could also be the token store's implementation and so wait for the code it tests; and the operational claim is added, as in DF4's row | seat. Ruled by GLM 5.4 (effort high) from a clone at c263196 on 2026-12-01: stands, on conditions D3-1 to D3-5, carried in this change (13.7, "The deferral seats"; changed in the deferral seats' conditions: the ruling is recorded). Current-text agreement recorded: stands on `dde71b4a1675`, confirmed by the same GLM 5.4 High seat ([current-text seat record](../reviews/2026-12-03-276-current-text-seats.md)) |
| DF4 | F12, MIN1, MIN2 with real identities (N3) | Whether MIN1 and MIN2 hold through the test cell with real identities, three principals for one account: a row's enablement waits on that (section 12), and where they do not hold, or the evidence is missing, the mode stays withheld there. Not whether stand-in identities are enough for C, which the owner settles at OP-4 (N3) and this row's evidence does not. Changed in the deferral rows' remaining points: this cell gave "Whether stand-in identities are enough for C" | The same three-pattern runs as B's served arms for MIN1 and MIN2, made through the test cell with real identities, which needs three principals for one account (section 12). B's served arms, with stand-in identities, do not settle it. Changed in fix round 1 on the deferral seats' conditions: this cell began "The served arms for MIN1 and MIN2 in B;", which settle nothing on real identities | #299 (the deferral issue). Its suppliers are separate issues, also to be filed: the fixture's extension (#47 is the fixture as it stands); the working authenticated read path, which the runs' reads through the mount need; and the token path, since MIN1's lifecycle holds a token and obtains a second identity (changed in fix round 1 on the deferral seats' conditions: "which reads through the mount need"). It stays open until the three-pattern runs with real identities, through the test cell with three principals for one account, are recorded and reviewed. On a bounded no-go (9.4) or an undecided C (9.5), where D is never entered and the enablement gate's issue is never filed, it closes on a recorded administrative closure, with that outcome as its reason, which is never its evidence; if C is entered again on a reopening trigger (IC18.5; UD4) and is positive, it is reopened before D's issues are filed. Changed in the deferral seats' conditions: the token path is added, and the issue had no close | D's test issue for MIN1 and MIN2: the test work that makes the real-identity runs and produces this row's proof, not an acceptance of MIN1 and MIN2, which on each row is the enablement gate's (section 12). It is filed after a positive C, blocked by the three suppliers' issues, the fixture's extension, the working authenticated read path and the token path, and names this row's issue in its body without being blocked by it. Blocked by this row's issue: the enablement gate's issue (section 12). IC19.1 stands as it is: an operational claim for a row (IC19.1), one for MIN1 or MIN2 included, consumes this proof as that row's enablement does (section 12), and an issue other than the gate's that makes such a claim is blocked by this row's issue when the claim's issue is filed, whether or not this row's issue is still open (13.7, "The link rule"; changed in fix round 2 on the deferral seats' conditions: the claim was "an operational claim for MIN1 or MIN2 on a row", narrower than the link rule and DF2's, DF3's and DF5a's rows, though IC19.1 makes every operational claim for a row need that row's evidence). Changed in the link rule: the D issue was filed "with its links to this row's issue and to the fixture's". Changed in fix round 1 on the link rule: the D issue was blocked by "the fixture's issue" alone. Changed in the deferral seats' conditions: the D issue was "D's acceptance issue for MIN1 and MIN2", blocked by two suppliers' issues; what it is, the token path's blocker and the operational claim are added. Changed in fix round 1 on the deferral seats' conditions: the claim's issue was blocked "when it is filed", which could read as this row's issue, with no rule for a closed one, and 13.7's link rule did not name it | seat. Ruled by GLM 5.4 (effort high) from a clone at c263196 on 2026-12-01: stands, on conditions D4-1 to D4-4 and IC19.1 kept, carried in this change (13.7, "The deferral seats"; changed in the deferral seats' conditions: the ruling is recorded). Current-text agreement recorded: stands on `dde71b4a1675`, confirmed by the same GLM 5.4 High seat ([current-text seat record](../reviews/2026-12-03-276-current-text-seats.md)) |
| DF5a | DF5 is now the name of a group of two rows, DF5a and DF5b, each with its own deferral issue and seat (changed in fix round 1 on the link rule: DF5 was one row, and its one issue blocked the enablement gate's issue on DF5b's M3 evidence). DF5a: the results D asserts on the built design for the rows the enablement gate enables. P3.g's results that B does not assert (N1): handle operations and their revocation at scope end (IC3.5), enumeration through a passed directory (IC3.5; the test mount has no listing), binding operations (IC3.6) apart from the store and recovery observations of the commits they start and the `cancel` cases that need a mutating request (DF5b; changed in the deferral rows' fixes: the `cancel` cases are added), and a tokenless context with no authenticated intent (IC3.10). And, D's whatever is decided on N1, the purge failure on each claimed row's kernel (IC16.3; F25), which section 12 counts among each row's own evidence | For each claimed row: whether the mode is enabled there or stays withheld (section 12), on these results observed on the built design and, for the purge failure, on that row's kernel; a row whose observation fails or is missing keeps it withheld. Not N1's question, whether B may leave these results to D, which the owner settles at OP-4. Changed in the deferral seats' conditions: this cell was empty | One observation per deferred operation, on the built design. **Handle operations:** C13's tests with two scopes; a handle, token-bearing and anonymous, used before and after its scope's end: on a binding that survives the scope wherever a scoped handle can exist on one, and, where the handle's per-scope binding ends with the scope, through the descriptor a recipient kept, before and after that binding's teardown. **Enumeration:** a directory listing through a passed handle. On a binding that survives, a per-scope binding kept alive past its detach included, the observation shows the revocation while the binding is alive: that fixture is what establishes revocation independent of binding death. Where the binding dies, the record names every ground that applied and records the binding's lifetime apart (T-C14). **A binding operation (IC3.6):** one observation for each, from an input state the layer can reach; an existing test may supply it, by reference. A release of a file handle: clean, dirty (a writable file handle only), and already revoked or with its scope ended. A release of a directory handle: live, and revoked. `volume_sync`, with none held and, where a writable file handle can leave dirty data, with dirty data held. A dirty input is observed only where the built design can reach dirty state; where it cannot, as on a read-only path, the dirty cases are not observed and the row's enablement does not wait for them. Changed in the redesign of DF1's carrier (a minor of the reads of 5d3bb3b): `volume_sync` was observed "with dirty data held and with none", with no such limit, and the case of an input the design cannot reach was left to the rule above. Each of the others by its effect in `vfs-contract.md`: `reclaim` and `forget` drop the binding's references, and `pin` and `unpin` move its pins, a `pin` retaining its node or failing with `Busy` (5.6 points 1, 3 and 4); `cancel` fires the named request's cancel token and nothing else, and a cancel naming no open entry is ignored (5.8 point 7); that signal is judged apart from the target request's completion, which is what the claim rule of 5.8 points 4, 7 and 9 gives, here on a request that sends no mutation. Any claimant may win: the worker, the completion owner, the cancel's worker, shutdown or binding teardown. Each evaluates the deadline first, and after the deadline the completion is the deadline's error whoever wins. Before it, the completion is the winner's own: the cancel's worker claims with `Interrupted`, since no mutation is sent, and shutdown or teardown may claim with `Interrupted` too. Changed for #555: only the claim winner may write the chosen completion, subject to closing (vfs-contract.md 5.8, point 9). The `cancel` cases that need a mutating request are DF5b's: a cancel before its mutation is sent and after, and a mutation's read-back after a deadline completion (`vfs-contract.md` 10.5 case 5). `acknowledge` clears the effects merged at or below the acknowledged revision, while one merged later stays pending and its node gated (5.10 point 3). `purge_failed`: the node's handles are revoked in every context and an unrelated node stays usable (C15 point 6; IC8.6); which stage owes which part of this is 13.7's last bullet. Observed: every release succeeds and ends the handle's record, the revoked handle's included, and that cleanup is recorded apart from any commit it starts; no context is selected or minted for any of them. The commit a dirty release or a `volume_sync` starts is observed under DF5b; no file data and no authority changes beyond that commit. Each operation's own bookkeeping is checked: the handle ended, the references dropped, the pins moved. With clean state no call leaves. **A tokenless context:** the cell's `anonymous` policy applied to a tokenless scope exactly as to a tokenless default context. **The purge failure on each claimed row's kernel:** section 12's C15 point 5 gate with two scopes of one uid and a failed purge (IC8.3), on that row's booted kernel. Changed in fix round 1 on the link rule: the store and recovery observations are DF5b's, and the purge failure, named before only in 13.7's last bullet, is in this row. Changed in the deferral rows' fixes: this row also held the claim rule's cases once a mutation is sent and a mutation's read-back after a deadline completion, with 10.5 case 5 as their test, and named no supplier that sends a mutation. A mutation is write-path work, an M3 follow-up (PX3): M3 holds the stores, creates, renames and deletes, and M2b none (ADR 0004 O50 points 3 and 4, INSPECTED at 10d6df2). Naming that supplier here would hold the enablement gate's issue, which this row blocks, on M3 work, in whichever phase D's work lands (T-O50), so those cases, with the case of a mutating request cancelled before its mutation leaves, moved to DF5b, whose consumer is D's M3 qualification issue. This row keeps only what the rows it gates can reach, as its rule on dirty inputs already does | #300 (the deferral issue). Its suppliers, the Linux layer and the token path, are separate issues, also to be filed. Changed in fix round 1 on the link rule: the store and recovery suppliers are DF5b's. It stays open until the evidence that settles it is recorded and reviewed: each observation on the built design, and the purge failure on each claimed row's kernel. On a bounded no-go (9.4) or an undecided C (9.5), where D is never entered and the enablement gate's issue is never filed, it closes on a recorded administrative closure, with that outcome as its reason, which is never its evidence; if C is entered again on a reopening trigger (IC18.5; UD4) and is positive, it is reopened before D's issues are filed. Changed in the deferral seats' conditions: the issue had no close | D's Linux-layer and token issues, filed after a positive C, and the D work that makes the purge failure's observation on each claimed row's kernel. Each names this row's issue in its body and is not blocked by it. Blocked by this row's issue: the enablement gate's issue (section 12); and an issue other than the gate's that makes an operational claim for a row (IC19.1), when the claim's issue is filed, whether or not this row's issue is still open (13.7, "The link rule"; changed in fix round 1 on the deferral seats' conditions: the claim is added, as in DF4's row). No B issue consumes this row's proof: IC3.8 gives B only the results N1 leaves it (changed in the deferral seats' conditions: this sentence is added). Changed in the link rule: this cell named only the D work. Changed in fix round 1 on the link rule: the M3 qualification work is DF5b's | seat. Ruled by GPT-6.2 Sol (effort xhigh) from a clone at c263196 on 2026-12-01: fails, on (a), (b) and (c); its fixes are carried in this change (13.7, "The deferral seats"; changed in the deferral seats' conditions: the ruling is recorded). Current-text agreement recorded: stands on `dde71b4a1675`, confirmed by DeepSeek Flash High as the replacement seat ([current-text seat record](../reviews/2026-12-03-276-current-text-seats.md)) |
| DF5b | Of DF5's group (DF5a's row says what changed): the store and recovery observations of the commits that IC3.6's binding operations start, a dirty release and a `volume_sync`; and the `cancel` cases that need a mutating request (changed in the deferral rows' fixes: these were DF5a's). They are write-path cases, M3 follow-ups by #275 (PX3), and D's whatever is decided on N1 (13.7's last bullet). Added in fix round 1 on the link rule, from DF5's row | For each claimed row on which the built design can write under a scope: whether its scoped writes are enabled there, and an operational claim for writes made for it (IC19.1), or stay withheld. D's M3 qualification issue decides it on these observations, recorded and reviewed (section 12). Read-only enablement does not wait for it. Changed in the deferral seats' conditions: this cell was empty | For the commit a dirty release or a `volume_sync` starts, with a controlled store that succeeds: the planted dirty bytes reach the server, under the writer's retained authority and no other. With a controlled store that fails: the specified outcome is seen (for a release, the recovery record of the writer's durable owner and the side-channel report, L6 point 5; for `volume_sync`, the commit's error), and the bytes are not silently dropped. No file data and no authority changes beyond that. For a release, both on the fixture L6 point 5 gives the M3 tests: writes followed by no FLUSH, and two contexts holding the file, here two scopes of one uid, while the writer releases with no FLUSH and the other keeps it open (changed in the deferral seats' conditions: this fixture is added). **`cancel` on a mutating request** (a create, as `vfs-contract.md` 10.5 case 5 has it), by the claim rule of 5.8 points 4, 7 and 9. Every claimant evaluates the deadline first: after the deadline the completion is the deadline's error, whoever wins. Before it, the completion is the winner's own, and shutdown or binding teardown may win with `Interrupted`, before the mutation is sent or after (point 9). In 10.5 case 5's fixture, where neither shutdown nor teardown claims: a cancel before the mutation is sent, its worker claiming before the deadline, completes `Interrupted` and sends nothing; once the mutation is sent the cancel no longer ends the request, which completes with the mutation's outcome if the worker wins its claim before the deadline, and otherwise with the deadline's error, the outcome read back. A mutation's read-back after a deadline completion is recorded apart from the completion and does not change it, and the mutation is never repeated. Changed for #555: only the claim winner may write the chosen completion, subject to closing (vfs-contract.md 5.8, point 9). Changed in the deferral rows' fixes: these cases were DF5a's (DF5a's row says why). Changed in fix round 1 on the redesign of DF1's carrier (the reads of 8afeb2f): the cases gave `Interrupted` before the mutation is sent and the mutation's outcome after it with no condition, the deadline's error only as the fallback; the claim rule evaluates the deadline first, shutdown or teardown may win with `Interrupted`, and the fixture's conditions are now stated | #302 (the deferral issue). Its suppliers are more than the Linux layer and the token path: the write path, which sends the mutations, the journal and recovery records, and a server that accepts or refuses a store and answers a mutation (changed in the deferral rows' fixes: "the write path" and "a store" alone). Those are M3 work (PX3) with no issue named in the sources read (MISSING; to be filed). It closes once its observations are made and reviewed and D's M3 qualification issue is filed, named here and in it, and blocked by it; it stays open until then (changed in the redesign of DF1's carrier: this cell gave no close condition). On a bounded no-go (9.4) or an undecided C (9.5), where D is never entered and D's M3 qualification issue is never filed, it closes on a recorded administrative closure, with that outcome as its reason, which is never its evidence; if C is entered again on a reopening trigger (IC18.5; UD4) and is positive, it is reopened before D's issues are filed. Changed in the deferral rows' remaining points: the issue had no disposition on 9.4 and 9.5 | The D work that makes these observations, which names this row's issue in its body and is not blocked by it. Blocked by this row's issue: D's M3 qualification issue (13.7, "The link rule"; MISSING, to be filed with the M3 work, and no later than the first issue that enables or claims scoped writes on a row, section 12; changed in fix round 2 on the deferral seats' conditions: that latest time is added), named in this row and in this row's issue when it is filed (changed in the redesign of DF1's carrier: nothing made naming it due). The enablement gate's issue is not blocked by it. A row's scoped writes, and an operational claim for writes, wait for D's M3 qualification issue; read-only enablement does not (section 12; changed in the deferral seats' conditions: this sentence is added) | seat. Ruled by GPT-6.2 Sol (effort xhigh) from a clone at c263196 on 2026-12-01: fails, on (b) and (c); its fixes are carried in this change (13.7, "The deferral seats"; changed in the deferral seats' conditions: the ruling is recorded). Current-text agreement recorded: stands on `dde71b4a1675`, confirmed by DeepSeek Flash High as the replacement seat ([current-text seat record](../reviews/2026-12-03-276-current-text-seats.md)) |
| DF6 | The Rust PAM module claim (N2), an evidence-1 question | Three things, kept apart. (1) The PAM module interface: its documented ABI. (2) The Rust module's boundary on that interface: which of its parts need `unsafe`, and how a panic is kept from crossing the boundary into the login program (the panic-boundary assessment IC10.2 cites). (3) The owner's decision to keep or drop R2 (OP-20). Changed in the deferral seats' conditions: this cell gave "Whether to gather it or drop R2 (OP-20)". (1) alone decides R2's eligibility on evidence (IC10.1). (2) is a separate reviewed question, which a positive C relying on R2 also needs (IC10.2; IC10.3). (3) needs neither, and supplies neither; the owner's recorded withdrawal of R2 takes R2 out of IC10.1 and IC10.2 at once, whatever (1) and (2) hold. Changed in fix round 1 on the deferral seats' conditions: these three sentences are added. Changed in fix round 2 on the deferral seats' conditions: (2) was "Whether a Rust module on that interface needs `unsafe`", without the panic boundary; and the withdrawal's effect on IC10.1 and IC10.2 is added, with "on evidence" in the sentence on (1) and IC10.2 beside IC10.3 in the sentence on (2) | (1) The interface read at a primary source and recorded in the research note, with its label, and checked by the controller at that source. (2) An analysis, from that documented ABI, of what a Rust module on it does (its entry points, the types the library passes it, the library calls it makes), with two answers: whether each part needs `unsafe`, and how a panic in the module is kept from crossing its boundary into the login program. It is reviewed by a class S design review; the ABI alone settles neither answer. Where (1) shows the interface R2 needs is not documented, there is no documented interface to make (2) from: (2) is then recorded as not made, for that reason. (3) The owner's decision, recorded with its scope and grounds. Changed in the deferral seats' conditions: this cell gave the interface alone. Changed in fix round 2 on the deferral seats' conditions: (2) gave the `unsafe` answer alone, and had no rule where (1) finds no documented interface | #294. It records (1), (2) and (3) apart, and closes on one of two, recording which. (a) Its proof, the reviewed evidence of (1) and (2), whatever it shows: (1) checked at its primary source, and (2) with both its answers, `unsafe` and the panic boundary, or, where (1) shows the interface R2 needs is not documented, (2) recorded as not made, for that reason. (b) The owner's recorded withdrawal of R2 (3), which supplies no proof: R2 is then out of IC10.1 and IC10.2, and of every positive C. A positive C relies on R2 only on its proof, with (1) showing the documented interface IC10.1 requires and (2) giving both its answers, and with OP-20 decided with R2 kept; where (1) shows the interface not documented, R2 is not eligible (IC10.1). While this issue is open, IC10.2's exemption holds, for R2 only. IC10.3's approvals stay due before any R2 code. Changed in the deferral seats' conditions: the issue had no close; that change also added the sentence on IC10.3's approvals, which this note did not record until fix round 1 on the deferral seats' conditions. Changed in fix round 1 on the deferral seats' conditions: it closed "on the reviewed evidence of (1) and (2), or on the owner's recorded decision to drop R2 (3)", and nothing told a close on that decision from one on proof. Changed in fix round 2 on the deferral seats' conditions: its proof needed (2) whole, with no rule where (1) finds no documented interface, so the issue could then close only on the owner's decision; (2) had no panic-boundary answer; the close on its proof named (1) checked at its source, and the rule for a positive C relying on R2, in the next sentence, (1) showing the documented interface, so "its proof" read two ways; and the sentence on IC10.2's exemption is added | The issue that accepts an outcome of C relying on this row's evidence, and any R2 code issue. Any outcome of C that relies on this row's evidence consumes this row's proof, and, while this row is a deferral, the issue that accepts it is blocked by this row's issue: a positive C relying on R2; any outcome, a bounded no-go included, that records R2 as not eligible (IC10.1) or excluded (9.4) on evidence from this row's (1) or (2); and any outcome whose assessment of an eligible R2 under IC10.2 answers R2's questions from this row's (1) and (2), another route chosen (IC10.4) or C undecided (9.5) included. An outcome that does not rely on this row's evidence consumes nothing of it, and its issue gets no field: one that leaves R2 deferred under this row, one whose disposition of R2 rests on the owner's recorded withdrawal of R2 alone, or one that excludes R2 on other reviewed evidence alone. An outcome that also records R2 as not eligible or excluded on this row's (1) or (2) relies on this row's evidence. Each consumer is blocked by this row's issue, the field set when the consumer's issue is filed, whether or not this row's issue is still open; an issue filed before C first relies on this row's evidence, the issue that holds C's acceptance included, gets the field when C first relies on it, by its design on R2, its assessment of R2, or its record of R2 as not eligible (IC10.1) or excluded from that evidence, and in any case before it accepts the outcome that does. An issue that has the field loses it, with the reason recorded, if C stops relying on that evidence before that acceptance (13.7, "The link rule"). An outcome relies on this row's evidence only on this row's proof: a positive C relies on R2 only on it, with (1) showing the documented interface IC10.1 requires and (2) giving both its answers, and with OP-20 decided with R2 kept, and an outcome that assesses an eligible R2 from this row's evidence, or records R2 as not eligible (IC10.1) or excluded (9.4) on it, takes it whatever it shows; while this row is a deferral, that proof is what this issue closed on. If this issue closed on the owner's withdrawal of R2, R2 is out of every positive C. C may decide on the other routes, on any outcome (9.3 to 9.5), while this issue is open, and C's record then names R2 as deferred under this row only for the scope, by candidate, L37 row and criterion (IC18.1), that no reviewed evidence already excludes it from; for the scope such evidence reaches, the record gives that exclusion, and this row's open questions apart; once the owner's recorded withdrawal of R2 exists, R2 is out of IC10.1 and IC10.2, whatever (1) and (2) hold, and C's record names it as withdrawn by the owner. Reviewed evidence that R2 cannot meet a criterion, from this row's parts or from anywhere else, may exclude it under 9.4 (IC18.1 to IC18.3), as for any route; this row's open questions and the owner's withdrawal are not such evidence (IC10.2). Short of a withdrawal, R2's eligibility turns on (1) alone: until (1) shows the documented interface, R2 is not shown eligible (IC10.1); once it does, R2 is eligible, and (2), while this issue is open, holds only an outcome of C relying on this row's evidence (IC10.2; IC10.3). Where the owner declines N2, this row has no issue and no consumer gets a field: 13.7's last bullet says what takes the field's place. Changed in fix round 1 on the link rule: the cell named the consumers alone. Changed in the deferral seats' conditions: C was a consumer "if R2 is still a candidate", with the field; that change also added a sentence on IC10.1 and IC10.2, which this note did not record until fix round 1 on the deferral seats' conditions. Changed in fix round 1 on the deferral seats' conditions: the issue that holds C's acceptance named this issue in its body, with R2 "withheld from any positive C until this issue closes" as its acceptance criterion, and no issue that accepts a positive C relying on R2 had the field; and that sentence said that while this issue is open R2 is not shown to use a documented interface, which read an open `unsafe` analysis as a missing interface. Changed in fix round 2 on the deferral seats' conditions: C's record named R2 as deferred or as dropped by the owner, "never as excluded on evidence", which barred an exclusion that reviewed evidence supports; C could decide on the other routes only while this issue is open, not after the owner's withdrawal had closed it; a positive C relied on R2 "only if this issue closed on its proof", which the N2-declined branch never files; and that branch had no rule here. Changed in fix round 3 on the deferral seats' conditions: the consumer was "The issue that accepts a positive C relying on R2, which consumes this row's proof", and the cell said "A positive C that does not rely on R2, a bounded no-go and an undecided C consume nothing of this row's proof, and no issue that holds them gets the field", though an outcome that records R2 as not eligible or excluded on this row's evidence consumes it; the field's time was given by C's design relying on R2 alone, and the reliance on this row's proof for a positive C alone; (2), while this issue is open, held "only a positive C relying on R2"; and C's record named R2 as deferred under this row wherever this issue was open, though reviewed evidence may already exclude R2 for part of that scope. Changed in the judgement on the deferral seats' conditions: the outcomes with no field included "one made after the owner's recorded withdrawal of R2", which also covered an outcome that excludes R2 on this row's evidence after that withdrawal; the outcomes relying on this row's evidence did not name an assessment of an eligible R2 from (1) and (2) where C chooses another route or ends undecided; and the field's time and the proof rule named an exclusion of R2, not R2 recorded as not eligible (IC10.1) | seat, since it leaves evidence 1. Ruled by GPT-6.2 Sol (effort xhigh) from a clone at c263196 on 2026-12-01: fails, on (b) and (c); its fixes are carried in this change (13.7, "The deferral seats"; changed in the deferral seats' conditions: the ruling is recorded). Current-text agreement recorded: stands on `dde71b4a1675`, confirmed by DeepSeek Flash High as the replacement seat ([current-text seat record](../reviews/2026-12-03-276-current-text-seats.md)) |
| DF7 | A superseding ADR for C8 point 1, with the VFS contract's 5.3 point 1 changed, earlier than C | OP-1 settled in A; then the supersession's own design, review and acceptance | Its own evidence: the observation arms' results, which show whether any candidate is worth a served arm | #297 (its design issue under #275). How it closes on each outcome of C, and what then becomes of the served arms' B issues it blocks, are DF1c's (13.7, "DF1's carrier"), within its property 3: this issue closes only on a recorded disposition, which tells a point never reached (administrative closure) apart from a decision, on this issue's own evidence or by the owner; no served arm's B issue runs unless the supersession is accepted, whatever disposition this issue closes on; and, on any disposition but the owner's acceptance, each served arm's B issue this issue blocks is closed "not run", with that disposition as its reason, before this issue closes, and one filed later is so closed in the step that files it. Changed in the split of DF1's carrier: the deferral rows' fixes gave this cell a close condition, on one of three dispositions, and fix rounds 1 to 3 on the redesign of DF1's carrier added administrative closure, the order of the closures and the rule for a later filing; all are DF1c's input. Changed in fix round 1 on the split of DF1's carrier: the split left this issue's close to DF1c with no rule; the two rules are restored as requirements, without the dispositions' names. Changed in fix round 2 on the split of DF1's carrier: the first rule's distinction between a point never reached and a decision, and the third rule, are restored as requirements, still without the dispositions' names. Changed in the deferral rows' remaining points: "without the dispositions' names" is of this cell alone; property 3 of "DF1's carrier" names DF7's four kinds of disposition (the owner's acceptance of the supersession; a finding on DF7's own evidence; the owner's decision not to accept it, UD5 included; administrative closure) | The B issue of every served arm on a shared binding, a channel candidate's served refusals there included. And the acceptance of a positive C for a candidate that relies on such an arm (9.3; IC16.1 (b)), as DF1c designs it per candidate (13.7, "DF1's carrier"). Changed in the split of DF1's carrier: the consumer was "every positive C", which no field could name when C's issue is filed; the deferral rows' fixes made it C's issue, and fix rounds 1 to 3 on the redesign of DF1's carrier the DF1 record of each candidate that relies on such an arm, with when it gets, keeps and gets again the field; all are DF1c's input | Not a deferral of a finding: a decision of its own (F24) |
| DF8a-1 | DF8a is now the name of a group of two rows, DF8a-1 and DF8a-2, each with its own design issue, since IC16.1 (d) makes each approval its own design issue (changed in the deferral rows' fixes: DF8a was one row, whose one issue held both changes). DF8a-1: the new row of ADR 0005 point 2 (an amendment, decision 7 points 1 and 2) for an experiment arm that opens a process reference by number for another uid's process | OP-11; then the amendment | As ADR 0005 decision 7 | #304 (its design issue) | That arm's B issue, and no other arm's. That B issue is blocked by DF8a-2's design issue as well, and waits for both (IC16.1 (d); IC16.12; changed in fix round 1 on the split of DF1's carrier: the second blocker is named) | As DF7 |
| DF8a-2 | Of DF8a's group (DF8a-1's row says what changed): the amendment of ADR 0004 C5 point 5, a Working decision, for the same arm, since a process reference opened by number for another uid's process is a kind of call that point does not name. Changed in the deferral rows' fixes: this row is added, from DF8a's row (changed in fix round 1 on the redesign of DF1's carrier: this note read "Added in the deferral rows' fixes", without the change's marker) | OP-11; then the amendment | As `docs/adr/README.md`, "Amending a working decision" | #305 (its design issue) | That arm's B issue, and no other arm's. That B issue is blocked by DF8a-1's design issue as well, and waits for both (IC16.1 (d); IC16.12; changed in fix round 1 on the split of DF1's carrier: the second blocker is named) | As DF7 |
| DF8b | The amendment of ADR 0005 row 13 for an experiment arm that takes the peer process reference | OP-11; then the amendment | As ADR 0005 decision 7 | #301 (its design issue) | That arm's B issue, and no other arm's | As DF7 |
| DF9 | For an IronAFS experiment mount that departs from the rules in force, an amendment of each Working rule it departs from (changed in the deferral rows' remaining points: "every one that applies"): L7 point 1 (more than one IronAFS mount on a host at once: a shared mount with a per-scope mount, or two or more per-scope mounts; OP-28), L7 point 2 (through the set-uid helper), L5 point 1 (without `allow_other`). An arm with two departures needs both. And a superseding ADR for L3 point 1 where the arm's own step cannot pass `nosuid` and `nodev` (T-L3) | Which departures each K2 arm has, which the experiment plan names per arm (IC16.5); then each amendment | As `docs/adr/README.md`, "Amending a working decision"; for L3, a superseding ADR | DF9a #306 (L7 point 1), DF9b #307 (L7 point 2), DF9c #309 (L5 point 1) and DF9d #310 (L3 point 1) (four design issues: one for each of the four approvals this row names, each filed before A's acceptance, as item (3) says; each closes "not needed" if the accepted experiment plan names no arm that needs its approval. Changed in the deferral rows' remaining points: the count and that close are added) | The B issue of each arm that mounts that way; an arm with no such departure does not wait | As DF7 |
| DF10 | How sites would want to deploy the feature (N8), an evidence-1 question | Whether to seek it. The owner decided on 2026-11-30 to seek no site input now (changed in the deferral seats' conditions: the decision is added) | Site input the owner gathers, or its absence recorded. The design's statement under IC14.2 is a proposal and settles nothing about what sites want; the comparison says so | #293. It records the owner's decision of 2026-11-30 to seek no site input now, and closes on that recorded absence. Changed in the deferral seats' conditions: the issue had no close | C (IC14.2); the comparison's issue, if it has its own. Each is blocked by this row's issue when it is filed, whether or not that issue is still open (13.7, "The link rule"; changed in fix round 1 on the link rule: the cell named the consumers alone) | seat, since it leaves evidence 1. Ruled by GPT-6.2 Sol (effort xhigh) from a clone at c263196 on 2026-12-01: stands, on conditions, carried in this change (13.7, "The deferral seats"; changed in the deferral seats' conditions: the ruling is recorded). Current-text agreement recorded: stands on `dde71b4a1675`, confirmed by GLM 5.4 High as the replacement seat ([current-text seat record](../reviews/2026-12-03-276-current-text-seats.md)) |

## 14. Points left open for the owner

Each is needed before the stage named. None is decided here. The
owner's decisions of 2026-11-30 that this document's rows depend on
are recorded in the rows the owner decided, and for N1 to N9 under
13.5's table. A recorded decision does not by itself settle a row
that A's review seats also settle: OP-1 and OP-28 are settled by those
seats and the owner's acceptance of this text. The OP-17 row records
the note verification required in A. The owner accepted the criteria at `fe4eb49ae0db` on
2026-12-03, meeting OP-18. Each other row the owner has not decided
stays open until what its last column names. Changed in the deferral
rows' remaining points: this paragraph said
only the first two sentences. Changed in fix round 1 on the deferral
seats' conditions: it said "OP-17 and OP-18 stay open: they are A's
acceptance", where OP-17 is needed before A's review, and it read as
if no other row stayed open.

| Ref | Point | Needed before |
|---|---|---|
| OP-1 | **C8 point 1's reading, settled in A.** This document takes the strict one: selecting a context, or refusing one, on a shared binding from more than the header uid needs a superseding ADR for C8 point 1, in experiment code as in the design (section 4.1). #275's F24 gives A this question, so it is settled by A's design review and security review of this text and the owner's acceptance, not later and not by the owner alone. If the seats reject the strict reading, the ruling and everything that follows from it (IC16.1, DF7) is rewritten in A and re-reviewed, and the experiment plan is written from the rewritten text. Decided by the owner on 2026-11-30: "accepted (strict reading of C8 point 1)". Changed in the deferral rows' remaining points: the decision is recorded | A's acceptance |
| OP-2 | **C41: amendment or superseding ADR.** C41 is Working, and its "Revisit if" does not fire; an amendment would rest on "new evidence contradicts it". C18 points 2, 5 and 7 (Firm) take their reach from C41. Does widening that reach count as changing a Firm decision "through a decision a firm one depends on" (`docs/adr/README.md`)? | C |
| OP-3 | **P1's reach.** IC1.1 adopts the overview's "No kernel code and no third-party driver", wider than P1's wording, and counts a program loaded into the kernel at run time as kernel code. Accept or narrow. Decided by the owner on 2026-11-30: "accepted". Changed in the deferral rows' remaining points: the decision is recorded | A's acceptance |
| OP-4 | **The narrowings N1 to N9** of section 13.5, above all stand-in identities in B with real identities in D. The alternative is that B waits for the token path and the Linux layer; those suppliers, the working authenticated read path and the extended test-cell fixture then get their issues at the acceptance of the criteria and may start before a positive C; 13.7's last bullet gives the dates and what a declined narrowing changes, row by row. The owner accepted each of N1 to N9 on 2026-11-30 (13.5, under its table): N8 with "no site input now", N9 with "OP-27: refuse may apply to logins". OP-4 is therefore settled, with every narrowing accepted. Changed in the deferral rows' remaining points: the decision is recorded | A's acceptance |
| OP-5 | **A missing guarantee.** Whether any primary source documents that a pid stays allocated while a request its process issued is outstanding, or what a requester's exit does to the request; and how to force pid reuse deterministically. The note has neither. **Changed in fix round 2 on OP-17 (the DF1 gathering, note §2.12):** neither was found. What is documented, each from its own page: wait(2) says the kernel keeps a zombie's pid, with its status, until a wait collects it; the wait is the parent's, so the daemon has a say in it only for its own children (INFERRED). Separately, pidfd_open(2) says, for the caller's own child and only under three conditions, that the child's pid will not have been recycled by the time of the call. The kernel's `/proc` page says an open descriptor does not stop a pid's reuse once its process exits. `pid_max` is where pids wrap; pid_namespaces(7) says that at the next allocation the kernel searches for the lowest unallocated pid above the value in `ns_last_pid`, a file a process with a capability can write. No page read says which pid the next allocation in fact yields while other processes are also allocating, or gives a way to make one given pid be reused. The two gatherings quote `pid_max`'s boundary differently. Still open, both the guarantee and deterministic reuse. Changed in fix round 1 on the DF1 record: the zombie rule and pidfd_open's guarantee are stated apart, and the allocator's search no longer reads as a promise | A (DF1: the guarantee, or the recorded decision to defer it); B's race and reuse experiments, which for the guarantee need that decision, not the outstanding proof (13.7, "What a link blocks"), and need deterministic reuse as before. Changed in fix round 1 on the DF1 seat's record: this cell said "A (DF1); B's race and reuse experiments" |
| OP-6 | **The peer process reference.** Its behaviour in released documentation, and the kernel and systemd versions of the tier-1 rows (note open points 12 and 16). **Changed in fix round 2 on OP-17 (the DF1 gathering, note §2.12):** the released unix(7) and socket(7), man-pages 6.19, do not describe the peer-pidfd options (checked by the controller); no allowed page gives their kernel version. libsystemd's session lookup by pidfd exists from systemd 253 and is documented as free of the recycling race during the call (checked). The tier-1 rows' versions were not gathered. Still open | A (DF1: the guarantee, or the recorded decision to defer it); any arm that takes the peer process reference (DF8b), which for DF1's argument needs that decision, not the outstanding proof (13.7, "What a link blocks"). Changed in fix round 1 on the DF1 seat's record: this cell said "A (DF1); any arm that takes the peer process reference (DF8b)" |
| OP-7 | **Which batch scheduler** counts as "supported" for MIN2 and its measurement in B, whether it can be installed on a disposable venue, and whether the site model is that every job is scoped or only some (section 7.2, R4). The note records hooks for five schedulers and no installation or licence facts | The experiment plan; every B issue that needs a scheduler |
| OP-8 | **Missing reuse facts:** whether a cgroup path, and a namespace's identity, can be reused while something still refers to the old one. **Changed in fix round 2 on OP-17 (the DF1 gathering, note §2.12):** no page read documents a cgroup's id, its uniqueness, or reuse of a removed cgroup's path; a dying cgroup cannot revive. A namespace stays alive while a descriptor or a bind mount holds it, and one namespace gives equal device and inode numbers; that the numbers are unique, or not reused after the namespace is gone, is not documented. Still open | A (DF1: the guarantee, or the recorded decision to defer it); B's reuse experiment, which needs that decision, not the outstanding proof (13.7, "What a link blocks"). Changed in fix round 1 on the DF1 seat's record: this cell said "A (DF1); B's reuse experiment" |
| OP-9 | **Audit.** Whether audit events need to name the scope. O9 point 3's field list is Firm; adding to it would need a superseding ADR. And how that list's principal field states, within the Firm text, that the daemon established no principal (IC13.9) | C |
| OP-10 | **Privileged work per login or job** (K2-p, R1, R2). Whether it fits O24's "minimal mount step" exception or needs O24 superseded | C |
| OP-11 | **Experiment tooling.** IC16.5 allows safe Rust, existing `ironafs-os` sites and the distribution's command-line tools. May an experiment also use an interpreter's system-call wrappers, or does each such call wait for an ADR 0005 amendment, and, for a process reference opened by number, also for C5 point 5's (DF8a-1 and DF8a-2, DF8b; changed in the deferral rows' fixes: "(DF8a, DF8b)")? Which stock command, run by root, makes the test mount while row 15 is unimplemented; and which stock tool reads a login program's dump settings for IC10.5 | The experiment plan; the B issues that make a mount, measure a login program or need a new site |
| OP-12 | **The set-uid mount helper.** What mount flags it enforces for a user's mount is not in the note; T-L3 for K2-u, and a possible superseding ADR for L3, depend on it | C, for K2-u |
| OP-13 | **Security-module labels (K1-lb).** Tier-1 defaults were not gathered. Gather them, or drop the variant. Until then it has no experiment arm | Before any K1-lb arm |
| OP-14 | **O48 point 4's meaning on Linux** (note §7; IC8.5). The ADR process's to state | C |
| OP-15 | **ADV-H.** This document seeks no claim of defence against a hostile process of the same account. It does hold that a request the daemon serves under a scope to a process that did not enter it fails O46 point 1 whoever caused it, so a candidate on which such an act works is excluded or withheld there (IC15.2, IC15.4). The owner may find that too strict; O46 is Firm, so relaxing it needs a superseding ADR. Decided by the owner on 2026-11-30: "accepted". Changed in the deferral rows' remaining points: the decision is recorded | A's acceptance |
| OP-16 | **The minimum positive behaviour.** Section 9.1 keeps the default: both MIN1 and MIN2. A lesser minimum needs evidence and acceptance before B starts. Decided by the owner on 2026-11-30: "accepted: both MIN1 and MIN2". Changed in the deferral rows' remaining points: the decision is recorded | A's acceptance |
| OP-17 | **The note's verification.** The exclusions of section 3 and the facts of section 10 rest on the research note. Changed since the first text of this row. That text said the note's controller check and its refute-first read were pending; a later revision added that the note's text was still being corrected. Both rounds have now ended, and the note's "Checked" section records them, with the controller's later checks of 2026-11-30. They do not cover every premise: section 10's opening gives the coverage fact by fact, and the facts the controller must still check before a design relies on them. **The controller's check.** It attempted 25 checks of deciding facts of the note's first draft (6c7bdc9), through a summarising fetch tool. 21 were confirmed and 3 partly; one source could not be reached; none was contradicted. The four not fully confirmed: the audit login uid and session id rules (note §2.5) and Apple's audit session id for an XPC peer (note §6) stay INSPECTED on the author's reading of the sources now cited, which the controller has not read; that one user manager serves all of a user's sessions (note §2.6) is now INFERRED; and note §1.2 now says the kafs pages read document no PAG (INFERRED from absence). **What changed in the labels.** The fix rounds lowered labels and narrowed statements, these among them. Fix round 1 on this row lowered or narrowed four more in the note, after reviews of this row at cd836f2: whose label the security-context extension carries (§2.1), a launch through the user manager sitting outside the login's scope (§2.6), and the macOS statements (§1.5, §6). No label is now known to be stronger than its evidence. **What rests on them here.** K1-au, G9 and the audit row of section 10.5 rest on note §2.5, with the labels G9 gives each proposition. IC5.6, IC11.3 and the per-user login service's row of section 5 already cite note §2.6's sharing as INFERRED. PX1 rests on the confirmed half of note §6. Nothing here rests on note §1.2's kafs statement. K4, K1-kr and K1-gl: section 3.1 gives the premises each rests on, and whether F24's condition is met (changed in fix round 2 on this row; narrowed in fix round 1 on the DF1 record: no premise has changed, the inferred premises are still inferences, and the round has not closed). **The refute-first reads.** GPT's passed at a6a0afa and GLM's at 2ca2633. 25a77cb fixed the three minors of GPT's pass and was not read again. **The reads of this row's record.** Changed in fix round 2 on this row. GPT read fix round 1 (3c5afe4), its note changes included, and found two minors in the note's text; 8ae3d9d fixed them and was not read again. GLM read cd836f2 to 8ae3d9d and found one major (section 3.1) and four minors, and noted again a minor it had found before, in the opening's source lines. Fix round 2 (5e5b0a5) fixed the major and the four minors, and left that pre-existing minor unfixed; it also pinned the note (the opening's "Where its facts come from"), and recorded the DF1 gathering and the controller's later checks (note §2.12 and "Checked"). The previous text of this row said fix round 2 fixed five minors; that was one too many. **The reads of fix round 2.** GPT read 5e5b0a5 and failed it, with two majors (coverage of G5 and G8 not given by proposition; OP-26, DF1 and note §2.12 reversing the direction of a documented condition) and five minors. GLM passed it, with four minors, one of them the pre-existing minor in the opening. Fix round 1 on the DF1 record fixed them all, that one included: the opening's sentence is put back in the order its history shows (the list of repository texts belongs to the INSPECTED rule), with a correction note. **A correction to that round's commit message.** The message of b6a0989 says the round fixed the findings apart from the pre-existing minor, and that the opening's sentence was left as it was. That is wrong: the text b6a0989 commits fixes that minor, as this row says. Commit messages already pushed are not rewritten, so the correction is recorded here. **The reads of fix round 1 on the DF1 record.** The verifications of b6a0989 by GPT and GLM both passed with minors, which the minors fix on b6a0989 (the commit that adds this sentence) fixed under the stop rule, and that fix was not read again. GPT's three minors: §2.12 of the note still gave the pipe rule and G2's three conditions as INSPECTED without the page's words; its label rule let a checked absence keep INSPECTED, and G6 here followed it; and the commit message above. GLM's three: the same commit message; this document's opening gave 25a77cb a second description; and a missing full stop in DF1's row. **Deadline.** It stays A's review. The previous revision moved it to A's acceptance without a stated reason; fix round 1 on this row withdraws that move. A changed fact changes this document **Closure.** The controller checked the rest of section 10's inventory and the exclusion premises. The note's “Checked” section and the [OP-17 verification record](../reviews/2026-12-03-276-op17-verification.md) record the checks and the completed verification. The three exclusion premises remain unchanged. | A's review |
| OP-18 | **The gate of 13.7.** Before A is accepted: OP-1 settled; each of DF1 to DF6 and DF10, DF5a and DF5b each counted as a row, as far as it remains a deferral after the owner's choice on OP-4, with its own deferral issue filed and named, none of them a B, C or D issue; and, whatever the owner's choice on OP-4, the design issue of each of DF7, DF8a and DF8b, DF8a-1 and DF8a-2 each counted as a row (changed in the deferral rows' fixes: DF8a was one row with one issue), DF9's design issues, one for each approval its row names (IC16.1 (d)), each closing "not needed" if the accepted experiment plan names no arm that needs its approval (changed in the split's minors: "the design issue of each of DF7 to DF9", one for DF9; changed in the deferral rows' remaining points: "one for each approval its row names that applies", "the experiment plan saying which arm needs which", which only the plan, accepted after these criteria, at A's close (section 11), could settle; changed in fix round 1 on the deferral seats' conditions: the plan was "accepted after A", where section 11 makes its acceptance part of A's close), and DF1c's design issue (added in the split of DF1's carrier), each filed and named, no B, C or D issue either, since none of them is a deferral of a finding; the refutation seat's agreement recorded for DF3, DF4, DF5a, DF5b, DF6 and DF10 as far as each remains a deferral, and for each of DF1's arguments that is to stay open (none if DF1's arguments are all completed); and, for a declined narrowing, what 13.7's last bullet makes due at this point (supplier issues and the arm that needs each, for proof retained in B; the gathered evidence, for DF10; for DF6, the same evidence of (1) and (2) that DF6's row names as its proof, gathered and reviewed in A and recorded in the research note, (2) recorded as not made where (1) shows the interface R2 needs is not documented, or the owner's recorded withdrawal of R2, made then, in its place; changed in fix round 2 on the deferral seats' conditions: the withdrawal is added, as 13.7's last bullet gives it; changed in fix round 3 on the deferral seats' conditions: for DF6 this was "the gathered evidence", which did not name (2)'s review, the case where (2) cannot be made, or the time of the withdrawal). Later, each consumer is filed with the links 13.7's link rule gives it: B's issues after the experiment plan is accepted, D's after a positive C. A consumer is blocked by a deferral issue only where it needs that deferral's outstanding proof; work that needs only the decision to defer names the deferral issue in its body. For DF1, and for DF7 per candidate, the carrier is DF1c's: its design meets 13.7's requirement ("DF1's carrier") and is accepted before the experiment plan is, since the plan groups the B issues for lookup step 1 and K2 step 2 as that design says (IC16.12; section 11). So it is accepted before any B issue is filed and before C on any outcome, a bounded no-go that skips B included, and it gives DF1 and DF7 their close on each. It is accepted after A's acceptance (13.7, "DF1's carrier"), and before any issue it gives either consumer from stage C is filed, other than DF1's and DF7's own issues, which are the exception because they are filed before A's acceptance (item (3)) and so before it; if DF1c's design gives either of those a field to DF1c's design issue, it gets that field when that design is accepted (changed in the split's minors: "the issue it gives C's acceptance", which left the issue it gives the close of DF1's and DF7's issues to the time C's outcome is entered; changed in the deferral rows' remaining points: "the issue it gives either consumer from stage C", which an issue filed before DF1c's design is accepted could not meet, and the field of such an issue is added, as in 13.7's link rule; changed in fix round 1 on the deferral seats' conditions: the exception was "one already filed when it is accepted, as DF1's and DF7's own issues may be", which any issue filed early would meet; changed in fix round 2 on the deferral seats' conditions: those two issues were filed "possibly before" it, since nothing ordered its acceptance and A's, and "after A's acceptance" is added). Its consumers are the plan's acceptance; C's acceptance where it relies on a disposition of DF1's or DF7's; and the close of DF1's and DF7's issues on every outcome of C, one that relies on no disposition of theirs included (13.7, "The link rule"). The enablement gate's issue is blocked by each of DF2, DF3, DF4 and DF5a that remains a deferral, whether or not its issue is open when the gate's issue is filed, and holds the per-row rule as an acceptance criterion; DF5b blocks D's M3 qualification issue, which is named in DF5b's row and issue when it is filed, and DF5b's issue stays open until then, unless D is never entered (9.4; 9.5; changed in the deferral rows' remaining points: this exception is added, as DF5b's row gives it). **Changed in the link rule:** this row said each consumer is filed "with its blocker links". **Changed in fix round 1 on the link rule:** DF5 is now DF5a and DF5b, each with its own deferral issue and seat, and the sentences on DF1's consumer and on the enablement gate are added. **Changed in the DF1 seat's record:** this row said none of this was done. One part is: the refutation seats' agreement to the controller's ruling on DF1 (13.7, "DF1's ruling"). The seat on f42d5e1 (DeepSeek Flash, effort max) agreed for every argument DF1 listed at that commit, on four conditions. A second seat on 6fa2ecb (GLM 5.4, effort high), with no web access, agreed for K2's channel step 3 alone, which 6fa2ecb added, on five conditions. **Changed in fix round 1 on the DF1 seat's record:** this row credited the first seat with K2's channel step 3. **Changed in the redesign of DF1's carrier** (minors of the reads of 5d3bb3b): the gate's fields had no rule for a deferral issue already closed, and nothing made naming DF5b's consumer due. **Changed in the split of DF1's carrier:** for DF1 this row named the first D issue of each candidate with a positive C as the blocked consumer, and C's issue as the carrier of the dispositions (fix round 1 on the link rule); the redesign of DF1's carrier and its three fix rounds replaced them with DF1's records, DF7's field on them and the order of DF7's closures. Those are DF1c's input, and DF1c's design issue is added to what is due before A's acceptance. **Changed in fix round 1 on the split of DF1's carrier:** the split also added that DF1c's design is accepted before the first B issue is filed, which its note did not record; it is now due before the experiment plan's acceptance, and its consumers are named. DF1c's design issue is due whatever the owner's choice on OP-4, and it and the deferral issues are no B, C or D issue, where the deferral issues were said to be no B or D issue and DF1c's clause stood outside that. And the redesign's note above did not record "and DF5b's issue stays open until then", which came with DF5b's close condition (DF5b's row). **Changed in fix round 2 on the split of DF1's carrier:** DF7 to DF9's design issues stood with the deferral issues, under the OP-4 condition, though none of them is a deferral of a finding; they now stand with DF1c's, here and in what is not done, below. DF1c's consumers from stage C named C's acceptance alone, not the close of DF1's and DF7's issues on an outcome that relies on no disposition of theirs; and DF1c's acceptance before the issue of C's acceptance is filed is stated, not inferred. DF1's issue (#296), DF2's issue (#303), DF3's issue (#298), DF4's issue (#299), DF5a's issue (#300), DF5b's issue (#302), DF6's issue (#294), DF10's issue (#293), DF1c's issue (#295), DF7's issue (#297), DF8a-1's issue (#304), DF8a-2's issue (#305), DF8b's issue (#301), DF9a's issue (#306), DF9b's issue (#307), DF9c's issue (#309) and DF9d's issue (#310) are filed and named. No other deferral issue is filed. Each DF9 approval has its own filed issue (changed in the split's minors: "the design issue of any of DF7 to DF9"; changed in the deferral rows' remaining points: "that applies"), and the refutation agreements are recorded, including DF1's existing agreements and the 2026-12-03 agreements for DF3, DF4, DF5a, DF5b, DF6 and DF10 on `dde71b4a1675` (13.7; [current-text seat record](../reviews/2026-12-03-276-current-text-seats.md)). OP-4 records all nine narrowings accepted. OP-1 records the owner's decision on the strict reading. The owner accepted these criteria on 2026-12-03 at `fe4eb49ae0db`. That acceptance settles the strict reading under section 4.1 and OP-1 and meets this gate | A's acceptance |
| OP-19 | **The venue.** Whether the hosted runner images allow what the host measurements and the test mount need is unknown until each group's first step. The fallback is a disposable VM on the maintainer's test host | The first B issues |
| OP-20 | **The Rust PAM module claim** (N2, DF6). Whether to gather it, or drop R2. DF6 keeps this decision apart from the interface and the analysis of the module's boundary (`unsafe` and the panic boundary), and closes on the owner's recorded decision to drop R2 or on that reviewed evidence, whatever it shows. Changed in the deferral seats' conditions: the point read "Whether to gather it before C, or drop R2", needed before C. The owner's recorded withdrawal of R2 takes R2 out of IC10.1 and IC10.2 at once, whatever DF6's other parts hold, and supplies no proof: R2 is then out of every positive C. A positive C relies on R2 only on that reviewed evidence, with (1) showing the documented interface IC10.1 requires and (2) giving both its answers, and with this point decided with R2 kept. While DF6 is a deferral, the issue that accepts such a C is blocked by DF6's issue (13.7, "The link rule"); where the owner declines N2, the same evidence of (1) and (2) that DF6's row names as its proof is gathered and reviewed in A before these criteria are accepted, and recorded in the research note, (2) recorded as not made where (1) shows the interface R2 needs is not documented, or the owner withdraws R2 then, and A's gate takes the field's place (13.7's last bullet). Changed in fix round 1 on the deferral seats' conditions: these two sentences are added. Changed in fix round 2 on the deferral seats' conditions: "the `unsafe` analysis" is now the analysis of the module's boundary, with the panic boundary, and DF6 closes on that evidence "whatever it shows"; the withdrawal's effect on IC10.1 and IC10.2, what the evidence must show for a positive C relying on R2, and the N2-declined branch are added; the field was required with no condition, though that branch files no DF6 issue. Changed in fix round 3 on the deferral seats' conditions: the N2-declined branch read "the evidence is reviewed in A, or R2 withdrawn", which did not say that the evidence is the same as DF6's proof, nor give the case where (2) cannot be made or the time of the withdrawal | A positive C that keeps R2; C may decide on the other routes before it (DF6) |
| OP-21 | **Membership at `connect`.** No fact in the note binds a membership read to the time a control connection was opened (10.3, step 3). Is there a documented way to know a process's grouping as of its `connect`? If not, IC4.4's refusal rule is all a design has. **Changed in fix round 2 on OP-17 (the DF1 gathering, note §2.12):** none was found. unix(7) documents the peer credentials as those in effect at `connect`, `listen` or `socketpair` (checked by the controller). For a peer's cgroup, session or namespace, neither gathering found a page that gives its value as of `connect`; that no such way exists is not shown, only that the pages read have none (NOT VERIFIED). libsystemd's socket forms read `/proc` and are documented as not for authorisation. Still open for C. Changed in fix round 1 on the DF1 record: the earlier "only the peer credentials are fixed at `connect`" read a search's result as a guarantee | A (DF1: the guarantee, or the recorded decision to defer it); C, where a positive C needs the outstanding proof, or a design that does not depend on it (13.7, "What a link blocks"). Changed in fix round 1 on the DF1 seat's record: this cell said "A (DF1); C" |
| OP-22 | **O23 is superseded by every positive C** (section 2; T-O23). #276 requires it for a defence against an adversary O23 does not list, and the criteria marked ADV-C address one. The earlier draft of this document made that conditional on the owner's reading; it is no longer conditional. The owner should know that a positive C therefore changes two Firm decisions at least: C8 point 1 and O23. Until then the comparison may state only the invariant (IC8.2), and the held draft of the comparison must be checked against that. Decided by the owner on 2026-11-30: "accepted". Changed in the deferral rows' remaining points: the decision is recorded | A's acceptance |
| OP-23 | **The time bound** under IC10's table: 5 seconds added to a login or job start. It is a proposal with no measurement behind it. Accept or replace it before B; it is not changed after a run. Decided by the owner on 2026-11-30: "accepted: 5 seconds". Changed in the deferral rows' remaining points: the decision is recorded | A's acceptance, or at the latest the experiment plan's |
| OP-24 | **Evidence of intent after the fact** (section 7.2). Whether the daemon can read, for a running session or job, which service's configuration started it or whether site policy scopes it; and, for a channel candidate, evidence on the shared binding that a caller is a member of a live scope. Not in the note. Where the fact is missing after reads that succeeded, were tied to the requester and are current and consistent, and it is needed to decide the result (no other condition decides it), the refusal is RC12; where a read failed, the requester could not be shown, or the observation is stale or inconsistent, it is RC2, RC3 or RC4. Whether the daemon's account can obtain each item from inside its sandbox is the daemon's row of section 5 | B's measurement for IC5.7, on login paths and on the scheduler |
| OP-25 | **Requests outstanding at teardown.** What the kernel does with requests outstanding on a FUSE connection when its filesystem is unmounted, lazily unmounted or aborted, and how a daemon learns that a connection it holds is dead. Not in the note. **Changed in fix round 2 on OP-17 (the DF1 gathering, note §2.12):** partly documented. The connection lasts until the daemon dies or the filesystem is unmounted, and outlives a lazy unmount while references remain. Aborting it through the control filesystem aborts "all waiting requests" and returns an error for them and for new ones (checked by the controller). The daemon's read returns `ENODEV` if the filesystem was unmounted (checked). Not found: the error after an abort or a daemon's death, which error a requester gets, and what becomes of a request the daemon holds unanswered. Still open | A (DF1: the guarantee, or the recorded decision to defer it); B's race experiment for K2, which needs that decision, not the outstanding proof (13.7, "What a link blocks"). Changed in fix round 1 on the DF1 seat's record: this cell said "A (DF1); B's race experiment for K2" |
| OP-26 | **One read, or a snapshot.** Whether a single read of a caller's `/proc` file returns one indivisible value, and whether any documented way exists to read several facts about a process as of one instant or to detect that one changed between reads. Not in the note. Without the first a single-read establishment step, a session lookup by process reference included, rests on an unstated property; without the second a several-value step has no support (10.2, step 3; DF1). **Changed in fix round 2 on OP-17 (the DF1 gathering, note §2.12):** neither was found. The kernel's `/proc` page says, of `maps` and `smaps` only, that reading them is racy and that consistent output can be had only in a single read: a single read is a condition for consistent output of those two files, and the page does not say that a single read gives it. It has no statement on consistency for `status`, `stat`, `cgroup`, `sessionid` or `loginuid` (both checked by the controller). No page read gives a snapshot of several facts or a way to detect a change between reads. Still open. Changed in fix round 1 on the DF1 record: the previous text read the page's necessary condition as a guarantee | A (DF1: the guarantee, or the recorded decision to defer it); B's race experiment, which needs that decision, not the outstanding proof (13.7, "What a link blocks"). Changed in fix round 1 on the DF1 seat's record: this cell said "A (DF1); B's race experiment" |
| OP-27 | **Refusing a supported login (N9).** #275's P5 lets a site's policy refuse a login or job whose scope could not be made; its P10 has a supported login complete within the bound and allows refusal only for a job start. IC10.6 follows P5 and offers "refuse" for a login whose scope is not established within the bound, which narrows P10; a login whose scope is established in time completes under either policy. Accept N9, or have a supported login always complete and keep "refuse" for jobs only. Decided by the owner on 2026-11-30: "N9 accepted (OP-27: refuse may apply to logins)". Changed in the deferral rows' remaining points: the decision is recorded | A's acceptance |
| OP-28 | **A second IronAFS mount in an experiment.** T-L7 reads L7 point 1 ("the shared FUSE mount at `/afs`") as changed by a design with more than one IronAFS mount, and this document applies that to experiment code as it applies C8 point 1 (OP-1): an arm that has more than one IronAFS mount on a host at once waits for an amendment of L7 point 1 (DF9). The topologies put to the seats and the owner are three: a shared mount with one per-scope mount; two or more per-scope mounts with no shared one; and one IronAFS mount alone, shared or per-scope, which does not wait. Under the strict reading the first two wait alike. That delays, behind a decision that is not C's, only the arms that need two IronAFS mounts at once, which a two-scope observation of a channel candidate does; an arm with one IronAFS mount is not delayed. It is settled as OP-1 is: by A's review seats and the owner's acceptance of this text. If they read L7 point 1 as not reaching a test mount, T-L7, IC16.5 and DF9 are rewritten in A. Decided by the owner on 2026-11-30: "accepted (strict)". Changed in the deferral rows' remaining points: the decision is recorded | A's acceptance |
| OP-29 | **Who reads a reply, and who wrote a frame.** Whether any documented guarantee lets a daemon show that only the requester can read what it writes to a connected stream socket that another process may hold, or that one process wrote every byte of a frame. Not in the note. Without it IC6.6 (d) and (e) leave refusal or withholding (RC10) as all a design has on that transport. **Changed in fix round 2 on OP-17 (the DF1 gathering, note §2.12):** none was found. Stream sockets keep no record boundaries; a sequenced-packet socket keeps them; a passed socket is a duplicate of the descriptor. None of this says who reads or who wrote. Still open | A (DF1: the guarantee, or the recorded decision to defer it); C, where a positive C needs the outstanding proof, or a design that does not depend on it (13.7, "What a link blocks"). Changed in fix round 1 on the DF1 seat's record: this cell said "A (DF1); C" |
| OP-30 | **Admission denial within one account.** Whether the owner accepts, as a residual, that one session or a burst of jobs can hold all of an account's scope slots and so deny that account's later scoped logins and jobs, and for how long; or requires reserved or fairly allocated capacity (IC13.7) | C |

## Review

One round has run on this document, at the class S design-review seat,
by two families, and a fix round followed. Its findings and their
dispositions belong in this issue's review record in `docs/reviews/`.
A second fix round followed a second read by the same seats.

After that round the document had not converged, and the unconverged
part was the experiment designs and the groups of stage B. Of that
round's 30 findings, 12 named only the criteria, 6 only an experiment
or a group, and 12 both. The owner
decided on 2026-11-30 to split it inside #276, and permitted one scoped
fix round on the criteria part. This revision is that round, the third
on the count this document keeps. It removed the experiment and group
sections (section 11 says where they went), fixed the round's findings
that name a defect in the criteria, and carried the findings that name
only an experiment's design to the experiment plan as input, unfixed.
Section 12 is what the earlier text said D needs, kept here.

That round was verified by the same two seats, which disagreed; a
judgement seat from a third family ruled each finding at its source.
A fourth fix round followed on the findings it upheld and on the
passing seat's minors. Both seats then failed it, on thirteen findings
and on one major and four minors, several in text the fourth round had
added; a fifth fix round followed on all of them. A sixth
round followed, scoped by the owner to the findings then open, as a
refutation seat from a third family ruled them. The strongest seat
then returned eight blockers, most of them in text the sixth round
had added, and the owner permitted a seventh round on those eight.
That left one blocker and four majors, and an eighth and last round,
scoped to those five, followed. It left one blocker and one major,
and the owner permitted a ninth round on those two. Both design seats
then passed.

The security review on the strongest row followed, and returned two
blockers and eight majors: counterexamples that a design could meet
the rules as written and still fail. The owner permitted a first
security fix round on those ten. The security seat found four of them
fixed and six partly fixed, each of the six a new rule that collided
with an existing one, and a second security fix round followed on
those six. Four majors remained, and a third security fix round
followed on those four. One was confirmed fixed; the seat found four
majors in the text that round had added and one residual, and a
fourth security fix round followed on those five. Two were confirmed
fixed and three majors remained, all in IC8.1 and its neighbours; a
fifth security fix round followed on those three. Two majors
remained, and a sixth security fix round followed on those two. The
security seat's verification of it passed at `3ee34de` with no
findings: both were confirmed fixed and nothing new was found.

#276's acceptance evidence 2 also requires the security review on the
strongest row, by a family whose text remains in none of A's
documents, and then the owner's acceptance (evidence 3). #276 counts
three documents; since the split the texts whose authorship matters are
four: the research note, these criteria, the experiment plan and the
comparison. Eligibility is determined from the surviving text of each
at the revision reviewed.
