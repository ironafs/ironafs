<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Separate AFS identities within one local account on Linux: research notes (2026-11-30)

**How this note was made.**

- Scope: whether a client with no kernel code of its own, serving `/afs`
  through FUSE from a user-space daemon, could give one local Linux account
  more than one AFS identity for a cell at the same time, as process
  authentication groups (PAGs) do. This is research for issue #276 (tracked
  by #275). It describes candidate mechanisms and their facts. It chooses
  none, and it sets no criteria: those are a separate document.
- Method, as `docs/workflow.md` §2 sets out for research:
  - two model families that write none of this note gathered a dossier from
    public documentation on 2026-11-29 and 2026-11-30. The first two topics
    (PAGs today; Linux mechanisms) were gathered twice, independently. A
    later gathering covered `pam_exec`, the PAM module interface and peer
    credentials on a local socket;
  - a third family formed this view from the dossier and the repository,
    with no web access. After each review round it revised the note,
    and re-read at its source each fact it changed or added;
  - the controller attempted checks at their sources of 25 deciding
    facts of the first draft (one source could not be reached). That
    check did not cover facts changed or added later, nor the facts of
    the first draft it did not choose (the criteria's section 10 names
    those it uses). Some of those the controller checked afterwards, on
    2026-11-30, the peer credentials' timing at `connect` among them;
    "Checked" and §2.12 say which. Families that wrote none of
    the note read it refute-first until it passed.
    "Checked", at the end, records what each of these covered;
  - a further gathering, for the criteria's DF1, was made by two
    families on 2026-11-30, with the controller's check of its deciding
    quotes. §2.12 records it, with its own method and limits.
- Sources allowed: man pages, the kernel's `Documentation/` tree and
  `include/uapi/linux/fuse.h`, libfuse's public headers and documentation,
  project, vendor and site documentation, and mailing-list or forum prose.
  No source code of another AFS client, of the kernel's FUSE implementation
  or of libfuse's implementation was read (ADR 0001; specifications
  register, row E70). Every statement here about another AFS client comes
  from its public documentation.
- Labels as in the [research index](README.md):
  - **INSPECTED:** read in the cited primary source, which states it (a
    man page, kernel or project documentation, a public header, a vendor's
    page about its own product, a site's page about its own practice);
  - **RELAYED:** read only in a secondary source: a mailing-list post, a
    forum thread, an issue thread, or a site's account of how a client it
    did not write works inside;
  - **INFERRED:** a conclusion drawn from labelled facts, or from the
    absence of something on the pages read;
  - **NOT VERIFIED:** stated, but not checked, or looked for and not found.
- Two cautions on the evidence:
  - the gatherers' excerpts came back through a summarising fetch tool, so
    the few quoted words here must be re-read at the source before anyone
    relies on their exact wording;
  - the kernel pages were read as rendered for a 7.4 release candidate, the
    FUSE header at the `master` branch (protocol 7.47) and libfuse's
    headers at `master`. The specifications register reads the FUSE header
    at tag v7.3 (protocol 7.46, row E70). The header's extension flags and
    the extension length field were re-read at that tag and at six earlier
    tags (§2.11); the other header facts were read at `master` only.
- Nothing was mounted or run. There is no MEASURED or EXECUTED claim in
  this note.

## Answer

INFERRED from the sections below. These are findings, not a choice.

- **A PAG is a kernel-kept, inherited grouping of processes.** The clients
  in wide use keep it in kernel state: two representations are
  documented, group-list entries and a kernel keyring. The in-kernel
  client documents no PAG; its session keyring is the inferred counterpart
  (§1.2).
  The filesystem code in the kernel reads that state for the calling
  process directly. A FUSE daemon cannot: the request has fields for a
  uid, a gid and a pid, and nothing else about the caller, and on some
  requests those fields do not name a caller (§2.1).
- **No mechanism found is both carried with the request and unforgeable
  within one uid.** Every per-session or per-job grouping the kernel keeps
  (session keyring, session id, audit session id, cgroup, namespaces) must
  be looked up after the request arrives, keyed by the pid, or must be
  arranged beforehand so that the request arrives on a distinguishable
  channel (a separate mount). The first kind inherits pid reuse and exit
  races (§2.2). For the second kind three separate checks decide whether
  a process of the account outside the scope gets in, and the note keeps
  them apart (§2.7):
  - entering a namespace the account itself made is permitted by the
    documented capability rules for a process in the parent user
    namespace whose effective uid owns it, under conditions on the joiner
    and on reading the target's namespace links;
  - following `/proc/<pid>/root` shows the target's mount view without
    entering anything, under a ptrace read check only. That check has
    more conditions than matching ids and a dumpable target: all three
    of the target's uids and gids, a capability comparison, the user
    namespaces of both, and any security module;
  - using a FUSE path found either way is still subject to FUSE's own
    access rule. With `allow_other` the page's wording for the ordinary
    gate admits the mount's user namespace and its descendants, and so
    not an ancestor or a sibling; the same page names a module option
    under which the super-user's processes have access whatever
    `allow_other` or the mounting user's namespace is. Without
    `allow_other`, the outcome for a process outside the
    mount's user namespace is not settled by the pages read (NOT
    VERIFIED).
- **Groupings differ in who can change them, and each has conditions.**
  - A process can give itself a new session keyring. A process that is
    not a process-group leader can start a new POSIX session; a leader
    must fork first, and then it is the child that leaves (§2.3, §2.4).
  - A process can be started in a new systemd scope through its user
    manager. Whether a running process can be moved, by itself or by
    another process of the account, turns on write access to cgroup files
    that was not measured; and threads of one process can sit in different
    cgroups inside a threaded subtree (§2.6).
  - The audit session id has no documented write interface. The login uid
    it goes with can be rewritten by a process with an audit capability
    unless the host makes it immutable. Whether a new session id can be
    obtained indirectly, and whether ids wrap, is not documented (§2.5).
  - No interface read lets one unprivileged process put an unrelated
    process into a keyring or a POSIX session. For cgroups the documented
    rule allows a move wherever the file permissions do (§2.6).
- **What a PAG withstands from a hostile process of the same account on
  current Linux clients is NOT VERIFIED.** Project and site documentation
  claim that a PAG limits tokens to its own processes and that no process
  can be moved into one (§1.1). Nothing gathered says what debugging
  interfaces allow against a member, and Linux's own rules for one uid
  vary with host policy (§1.1). ADR 0004 O23 is Firm and has no row for a
  hostile process of the same account; it says that changing who is in
  scope needs a superseding ADR.
- **PAGs are not uniform.** Two representations are documented, with the
  in-kernel client's session keyring as an inferred counterpart; login
  integration for them is deprecated in one distribution family's own
  module, and they are reported not to reach `systemd --user` services
  (§1.2, §1.5). Sites still rely on them for a small set of behaviours
  (§1.4).
- **Batch integrations are documented case by case.** LSF and Grid Engine
  document a PAG per job. HTCondor documents a per-job Kerberos cache and
  an AFS token, differently for each job universe, and does not say where
  the token is kept (§1.4, §3.4).
- **macOS:** FSKit's caller context has user and group ids only. Apple's
  audit session id has login-session semantics, but no page read shows it
  reaching a filesystem extension (§6).

## 1. PAGs in the clients in wide use, and what sites rely on

Three Linux clients are covered: OpenAFS, AuriStorFS and the in-kernel
client (kafs) with its `kafs-client` tools.

### 1.1 What a PAG is

- A PAG is an identifier the client's cache manager uses to find a set of
  tokens, in place of the local uid, and it is unique on the machine
  (INSPECTED, [OpenAFS Administration Guide, "Identifying AFS Tokens by
  PAG"][adminguide-pag]; [pagsh(1)][pagsh]; [AuriStorFS
  pagsh(1)][yfs-pagsh]). OpenAFS's guide says the cache manager allocates
  it from a counter (INSPECTED, [Administration Guide][adminguide-pag]);
  AuriStorFS's page says only that it is unique.
- Tokens obtained inside a PAG belong to the PAG. Child processes inherit
  the PAG and share its tokens (INSPECTED, [pagsh(1)][pagsh];
  [Administration Guide][adminguide-pag]).
- The documented reasons for PAGs: local root can take any uid and so use
  tokens kept by uid; without a PAG all sessions of one uid share one token
  set; and, "in many environments" in the man page's words, daemons that
  run under identities such as root are otherwise anonymous to AFS
  (INSPECTED, [Administration Guide][adminguide-pag]; [pagsh(1)][pagsh];
  RELAYED for the shared token set, [CMU SCS, "AFS Cache Manager and
  Authentication"][cmu-cache]).
- **Claims about what a PAG keeps apart.** These are what the sources
  say, not a check of what current Linux clients do:
  - the PAM module's man page says a PAG limits a user's tokens to the
    processes in that PAG (INSPECTED, [pam_afs_session(5)][pam-afs-man]);
  - a site says tokens in a PAG are usable only by processes inside it,
    and are not shared in either direction with processes outside
    (RELAYED, [Stanford UIT][stanford-web]);
  - a site says that a daemon started without its own PAG shares one
    token with every other PAG-less process of its uid, and may so get
    access it should not have (RELAYED, [CMU SCS, daemons][cmu-daemons]);
  - a maintainer calls it an explicit security property that no user,
    root included, can switch a process into a PAG (RELAYED, [openafs-info,
    2016-11-17][altman-2016]).
- **What was not found.** No page read says what a process of the same
  uid can do to a PAG member through debugging interfaces (NOT VERIFIED;
  #275's F31). Linux's own rule for one uid varies with host policy: with
  the Yama module at its classic setting a process may attach to any
  dumpable process of its uid, and with its restricted setting only to its
  descendants or to a process that named it (INSPECTED, [kernel Yama
  documentation][kdoc-yama]). So whether a PAG confines a hostile process
  of the same account on a current Linux client is NOT VERIFIED either
  way.
- A long-standing maintainer's description: a PAG is a group of processes
  that share one authentication context; the number and its place in the
  group list are details of one implementation (RELAYED, [openafs-info,
  2004-08-09][hutzelman-2004]).
- The idea predates the Linux clients. A 1998 kernel-list proposal
  describes every process as belonging to a PAG, inherited at fork, made
  new at login (RELAYED, [linux-kernel, 1998-02-17][braam-1998]).

### 1.2 How each client represents a PAG

"PAG" is not one mechanism. The three clients differ.

- **OpenAFS, as its man page describes it:** a PAG takes two of the slots
  the kernel uses for a process's groups, and `pagsh` fails when none are
  free (INSPECTED, [pagsh(1)][pagsh]). A site describes it as a temporary
  high-numbered group (RELAYED, [Stanford UIT, 2023-04-12][stanford-web]).
  The man page is generic across operating systems and says the slot
  limit "is not a problem with most operating systems", which offer at
  least 16 slots.
- **OpenAFS on Linux also uses kernel keyrings.** The PAM module's README
  says the module creates a keyring to stand for the PAG and hold the
  tokens (INSPECTED, [pam-afs-session README, 2.6][pam-afs-readme]). The
  project's release notes, in their Linux entries (INSPECTED, [OpenAFS
  NEWS][openafs-news]; a documentation file kept in the project's
  repository):
  - under 1.4.2: group-based PAG support "is still enabled when
    possible";
  - under 1.4.12: a way to find out whether Linux uses "one group, two
    group, or only keyring based PAGs";
  - under 1.5.68 (2009-12-08): "for sufficiently new kernels, use only
    keyring-based PAGs, and disable group PAGs entirely";
  - later entries fix keyring handling for PAGs on particular kernels.

  So the two-slot description in the man page is not the whole of Linux
  behaviour, and has not been since 2009 on kernels that release calls
  sufficiently new. Which kernels those are, and what a current package
  does by default, is NOT VERIFIED: the notes do not say.
- **AuriStorFS:** its PAM module documents the PAG as built on Linux
  keyrings (INSPECTED, [AuriStorFS pam_afs_session(7)][yfs-pam]). Its
  maintainer says the group entries are not needed on Linux because the
  cache manager tracks PAGs with keyrings (RELAYED, [openafs-info,
  2016-11-17][altman-2016]). How its `pagsh` makes a PAG is not documented
  on the pages read (NOT VERIFIED).
- **kafs documents no PAG.** Its pages never use the term (INFERRED from
  absence, [kernel AFS documentation][kdoc-afs]; [kafs(7)][kafs7]). A
  process holds a key for a cell in a keyring. `aklog-kafs` puts it in a
  session keyring if it finds one, and otherwise falls back to the uid's
  session keyring, which every process of the uid without a session
  keyring of its own shares (INSPECTED for the fallback,
  [aklog-kafs(1)][aklog-kafs]; INFERRED for the sharing). The kernel page
  shows the key in a session keyring by example, not in prose. The kstart
  tools make a new session keyring for kafs where they would make a PAG
  for the other clients, under the build conditions in §1.3 (INSPECTED,
  [k5start(1)][k5start]; [kstart README][kstart-readme]).
  A 2024 documentation patch says kafs offers PAG-like and token functions
  through keyring operations and other interfaces of its own (RELAYED,
  [linux-afs, 2024-07-06][altman-2024]).

### 1.3 How a user gets one, and how it behaves

**Entry points.**

- `pagsh` starts a shell in a new PAG; it needs no privilege on an
  ordinary client (INSPECTED, [pagsh(1)][pagsh]; [AuriStorFS
  pagsh(1)][yfs-pagsh]).
- `aklog -setpag` tries to put the parent process in a new PAG. Its man
  page warns that this does not work on all Linux kernels (INSPECTED,
  [aklog(1)][aklog]). `klog` is documented as obsolete (INSPECTED,
  [klog(1)][klog]). AuriStorFS's `aklog` page lists no such option
  (INFERRED from absence, [AuriStorFS aklog(1)][yfs-aklog]).
- At login, a PAM module. The two documented ones are described
  separately. Each provides session functions and credential-setting
  functions, with a placeholder authentication function that always
  succeeds.
  - **`pam_afs_session` (upstream, as packaged by Debian)** (INSPECTED,
    [pam_afs_session(5)][pam-afs-man]):
    - *two options that make it do nothing.* With `ignore_root` set it
      takes no action and returns success when the account is named
      root; with `minimum_uid` set it does the same when the account's
      uid is below the given value. The page states both for the account
      "for which the session is being established";
    - *session open.* It first checks whether AFS is running. If not, it
      logs a message and returns success, having made nothing. If AFS is
      running, and neither option above applies, it makes a new PAG,
      unless `nopag` is set. It then tries to
      get tokens, directly if it was built with Heimdal's AFS library and
      otherwise by running an external `aklog`; by default it tries only
      when a Kerberos cache is named in the PAM environment, and
      `always_aklog` makes it try regardless. A failure to
      make the PAG fails the module; a failure to get tokens is logged.
      `notokens` gives a PAG with no tokens, and overrides
      `always_aklog`; with both `nopag` and `notokens` the page says the
      module "essentially does nothing";
    - *session close.* It deletes the tokens only if the open obtained
      them and AFS is still running, unless told to keep them;
    - *setting credentials.* Establishing does what session open does,
      with the same options, and deleting does what session close does.
      Reinitialising or refreshing makes no new PAG and only tries for
      tokens, under the same gate as at open: only when a Kerberos cache
      is named in the PAM environment or `always_aklog` is set.

    Whether the two do-nothing options and `notokens` also apply on the
    reinitialise and refresh path is not said in so many words; the
    options' own wording is general (NOT VERIFIED for that path).

    So a successful return does not by itself show that a PAG was made
    (INFERRED). The upstream package says it is orphaned (INSPECTED,
    [pam-afs-session project page][pam-afs-page]).
  - **AuriStorFS's `pam_afs_session`.** Its page gives the same sequence:
    a first check that AuriStorFS or kafs is running, with a logged
    message and success if not; the same PAG, Kerberos-cache and close
    rules; the same `ignore_root` and `minimum_uid` options, under which
    it takes no action and returns success; and the same four
    credential-setting cases, with the same gate on trying for tokens
    when reinitialising or refreshing. It names only an
    external `aklog` (INSPECTED, [AuriStorFS pam_afs_session(7)][yfs-pam]).
- For kafs: `pam_keyinit` gives a login a session keyring where it had
  only the uid's default one (§2.3), `aklog-kafs` puts the key in a
  session keyring or falls back as in §1.2, and `keyctl session` runs a
  command in a new session keyring (INSPECTED,
  [pam_keyinit(8)][pam-keyinit]; [aklog-kafs(1)][aklog-kafs];
  [keyctl(1)][keyctl1]). That these are the kafs counterparts of `pagsh`
  is INFERRED; no kafs page read says so.
- `k5start` and `krenew` keep tickets and tokens renewed for a command,
  and can isolate its AFS credentials, under conditions (INSPECTED,
  [k5start(1)][k5start]; [krenew(1)][krenew]; [kstart
  README][kstart-readme]):
  - a new PAG only if the tool was built with PAG support, which the
    build does not enable by default, and AFS is available; `krenew`
    states this for the case where tokens are requested;
  - otherwise a new session keyring only if kafs is available and the
    tool was built with the keyring library;
  - otherwise `k5start` runs the command with no isolation, and its page
    warns that this may also change the invoking process's credentials.

**Behaviours.**

| Behaviour | What is documented | Label and source |
|---|---|---|
| Inheritance | Children inherit the PAG (OpenAFS, AuriStorFS). A session keyring is inherited across fork and kept across exec | INSPECTED, [pagsh(1)][pagsh], [AuriStorFS pagsh(1)][yfs-pagsh], [session-keyring(7)][session-keyring] |
| Set-uid programs | A site says a set-uid program can use the token of the PAG it inherited. A session keyring is kept across a set-uid exec | RELAYED, [CMU SCS][cmu-cache]; INSPECTED, [session-keyring(7)][session-keyring], [kernel keys documentation][kdoc-keys] |
| One per process | A site says a process is in one PAG at a time | RELAYED, [Stanford UIT][stanford-web] |
| One token per cell | A PAG holds one token per cell, and tokens for many cells. A second identity in the same cell needs a second PAG, or the new token replaces the old | INSPECTED, [Administration Guide][adminguide-pag], [OpenAFS User Guide][userguide-20], [klog(1)][klog] |
| No switching | Nothing, root included, can move an existing process into another PAG; a PAG is entered when it is made | RELAYED, [openafs-info, 2016-11-17][altman-2016] |
| `tokens`, `unlog` | AuriStorFS documents that inside a PAG `tokens` shows only the PAG's tokens and `unlog` discards only those. The OpenAFS pages for the two commands do not mention PAGs | INSPECTED, [AuriStorFS tokens(1)][yfs-tokens], [AuriStorFS unlog(1)][yfs-unlog]; INFERRED from absence, [tokens(1)][tokens], [unlog(1)][unlog] |
| Logout | The PAM module deletes the session's tokens at close only if its own open obtained them and AFS is still running, and not when `retain_after_close` is set. The User Guide says logging out does not by itself destroy tokens. The difference is the PAM configuration | INSPECTED, [pam_afs_session(5)][pam-afs-man], [User Guide][userguide-33] |
| End of life | OpenAFS: a PAG expires two hours after its tokens expire or are discarded. AuriStorFS: the kernel module cleans up when the PAG's last process exits. kafs: a session keyring goes when its last process exits, and PAM may revoke it at logout | INSPECTED, [Administration Guide][adminguide-pag], [AuriStorFS pam_afs_session(7)][yfs-pam], [session-keyring(7)][session-keyring] |
| Token lifetime | Never longer than the Kerberos ticket it came from; sites publish 10, 18 and 25 hours | INSPECTED, [User Guide][userguide-20], [MIT CSAIL][csail-afs], [Edinburgh Informatics][edinburgh], [CMU SCS][cmu-auth] |

**`su` and `sudo`.** There is no single documented behaviour.

- **Losing a group-list PAG: not on Linux, by the one source.** A 2005
  post by a maintainer says that on systems where the group list is a
  fixed-size array, a process that sets its group list loses its PAG when
  no room is left to put it back. The same post says this does not happen
  on Linux 2.6, where the list is sized as needed and the PAG entries are
  added to whatever was set, and that PAGs were expected to move to the
  session keyring, out of reach of any change to the group list (RELAYED,
  [openafs-info, 2005-04-04][hutzelman-2005]). A 2016 post says the
  group entries are not required on Linux (RELAYED, [openafs-info,
  2016-11-17][altman-2016]).
- `sudo` by default sets the group list to the target user's groups, and
  the option that keeps the caller's list is off by default (INSPECTED,
  [sudoers manual][sudoers]). Whether that drops a PAG on any current
  Linux client is NOT VERIFIED; the two posts above say the group list is
  not what holds it there.
- A 2002 post reports that a `sudo` which prompted for a password made a
  new PAG without tokens, and one that did not prompt kept the old PAG
  (RELAYED, [openafs-devel, 2002-03-27][atkins-2002]).
- A session keyring survives a set-uid exec, and `pam_keyinit`'s page
  says it should generally not be invoked by programs like `su`, so that
  the keys reach the new context (INSPECTED,
  [session-keyring(7)][session-keyring]; [pam_keyinit(8)][pam-keyinit]).
  That a keyring-kept PAG or a kafs key therefore survives `su` is
  INFERRED.
- A site's procedure for an administrator's identity says not to use
  `sudo` for it (INSPECTED, [OpenDev system-config, AFS][opendev]).
- Current OpenAFS behaviour across `sudo`, as project or site
  documentation, is NOT VERIFIED.

### 1.4 What sites rely on

Each row is a reliance found in public documentation. A reliance not stated
there is marked INFERRED.

| Reliance | Evidence | Label |
|---|---|---|
| Each login of one account is kept apart | The PAM module isolates each login in its own PAG; a site says that on its systems each login is in a separate PAG; a site says sessions of one user can hold different token sets | INSPECTED, [pam-afs-session README][pam-afs-readme], [Stanford UIT][stanford-web] (its own practice); RELAYED, [CMU SCS][cmu-cache] |
| An administrator's second identity for the same cell | A site's procedure: `pagsh`, a private Kerberos cache, the administrative principal, `aklog`; then `unlog`, destroy the cache and leave. Another site says caches and PAGs let a user work with different identities at once. A 2009 post describes a wrapper that does the same | INSPECTED, [OpenDev][opendev], [MPCDF][mpcdf]; RELAYED, [openafs-info, 2009-02-13][info-2009]. One gatherer found no site page stating this and marked it INFERRED from the one-token rule; the other found the pages cited here. Both are kept: the reliance is INSPECTED at two sites |
| Per-job credentials in a batch system, with a documented PAG | LSF creates a separate PAG for a job and its helper processes, and runs `aklog` after each ticket renewal. Grid Engine runs the job and its shepherd inside `pagsh` when configured to | INSPECTED, [IBM Spectrum LSF 10.1.0][lsf-afs], [sge_conf(5)][sge-conf] |
| Per-job credentials in HTCondor | By job universe. Vanilla, container and parallel jobs: a Kerberos cache in the job's scratch directory, its location set for the job, and an AFS token, both kept refreshed on the execution side. Local jobs: a token and a cache file whose location is not set for the job. Scheduler-universe jobs: a token, and no access to the Kerberos credential at all. The page says nothing of PAGs or PAM, and does not say what the token is attached to. One site that runs HTCondor says its service keeps Kerberos tickets and AFS tokens current for jobs | INSPECTED, [HTCondor manual][htcondor]; [CERN batch documentation][cern-batch] (its own service). Whether a job's token sits in a PAG, a session keyring or under the uid is NOT VERIFIED; silence is not evidence that no PAG is used |
| Per-job credentials in Slurm, at two sites | Slurm documents no AFS support of its own (INFERRED from absence on its pages). One site's slides: a third-party helper forwards Kerberos credentials to the job, a token still needs `aklog` on every node, and the site patched the helper to run it. Another site's guide gives each job its own Kerberos cache and runs the Kerberos and token steps in the job. Neither says whether a PAG is made | INSPECTED for each site's own practice, [ENEA workshop slides, 2024][enea], [PSI Slurm guide, 2022][psi-slurm]; [Slurm related software][slurm-related]. PAG use at either site is NOT VERIFIED |
| A background job that outlives logout | A site wraps the job in `pagsh` so logout does not take its tokens; sites document `k5start`, `krenew` and local wrappers for long jobs | INSPECTED, [UMD physics, 2006][umd], [MIT CSAIL long-running jobs][csail-long], [Pittsburgh CS][pitt], [Edinburgh Informatics][edinburgh] |
| A service with its own identity | Three sources, kept apart. *One site's web-service guide* gives two strategies and says that "both methods are currently in use for different services" there, recommending the second slightly: one runs `k5start` and the server from boot-time scripts, both outside any PAG, the server using the PAG-free token `k5start` obtains; the other (a) has the service's start script use `pagsh` as its shell and run `k5start` inside it: here `pagsh` makes the PAG, and `k5start` only obtains and renews. *The same site's automated-authentication page* gives a different launch, (b): `k5start` alone is pointed at a keytab and runs the application, isolating it itself; only this route depends on how `k5start` was built (§1.3). That page does not say who runs it. *A second site's page* is a procedure that has a daemon get its own PAG before it starts. The effects the pages give: for (a), that a restart by a logged-in user does not run the service with that user's tokens; for the second site, in its Fedora instructions, that if the daemon is not given its own PAG before it starts, all processes without a PAG that have the daemon's uid share the same token; that is the case of a daemon running outside every PAG, and the page does not describe a daemon started inside an existing PAG | INSPECTED for the first site's report of its own use of the two web-service strategies, (a) among them, [Stanford UIT][stanford-web]. INSPECTED as published procedures only for (b), [Stanford UIT, automated authentication][stanford-srvtabs], and for the second site, [CMU SCS, daemons][cmu-daemons]: who runs them, and whether they are deployed, is NOT VERIFIED. RELAYED for the effects on tokens, same pages |
| Scheduled jobs | One site says cron cannot act as the user towards the filesystem and gives a keytab with `k5start` as the way. Another says only that cron jobs that touch AFS need another mechanism | INSPECTED, [Dartmouth RC][dartmouth], [Edinburgh Informatics][edinburgh] |
| A service acting for several users | A maintainer says such a service keeps the users' tokens itself and installs the right one before each operation, because a PAG holds one token per cell. A web-server module is described as switching AFS users per request | RELAYED, [openafs-info, 2016-11-17][altman-2016], [openafs-info, 2017-07-11][edgecombe-2017]. One gatherer found no documentation of this at all. NOT VERIFIED beyond the posts |
| Containers each with their own tokens | A 2015 thread reports tokens shared across containers, with the view that they should not be if the container is the boundary | RELAYED, [openafs-info, 2015][info-2015] |

PBS: no vendor documentation of AFS tokens for jobs was found. A forum
thread describes a site's own changes (RELAYED, [OpenPBS community,
2016–2018][openpbs]). NOT VERIFIED as a supported feature.

### 1.5 Limits that projects and sites document

- **Scarce slots, on some systems.** A group-list PAG uses two group
  slots, and `pagsh` fails when none are free; the same page says most
  operating systems offer at least 16 and that this is not a problem there
  (INSPECTED, [pagsh(1)][pagsh]). AuriStorFS says that on some operating
  systems PAG support is limited by local resources (INSPECTED,
  [AuriStorFS pagsh(1)][yfs-pagsh]). For Linux, §1.3's posts say the group
  list no longer limits it.
- **`-setpag` is unreliable on Linux** (INSPECTED, [aklog(1)][aklog];
  [klog.krb5(1)][klog-krb5]).
- **`pam_keyinit` can remove the PAG's keyring.** The AFS module must run
  after it in the session stack (INSPECTED, [pam-afs-session
  README][pam-afs-readme]; [pam_afs_session(5)][pam-afs-man]).
- **`nopag` shares tokens.** If the login manager itself runs in a PAG,
  every login through it shares that PAG (INSPECTED,
  [pam_afs_session(5)][pam-afs-man]).
- **`systemd --user` is outside the login's keyring.** A maintainer says
  user-manager processes do not share the login's session keyring, so a PAG
  cannot be made as a side effect of a graphical login, and advises turning
  PAG creation off for the display manager (RELAYED, [openafs-info,
  2022-08-28][altman-2022]).
- **Deprecated login integration, in one module.** The Red Hat `pam_krb5`
  module could make a PAG and get tokens; it is deprecated, and the SSSD
  migration guide says SSSD does not handle that module's AFS features and
  lists its AFS options, a PAG-only module and that package's `pagsh` as
  having no replacement (INSPECTED, [pam_krb5(8)][pam-krb5]; [SSSD,
  "Migrating from pam_krb5"][sssd-migration]). That is a statement about
  what SSSD replaces. It is not a statement about what a distribution
  packages: Fedora's catalogue lists `pam_afs_session` as a package for
  its current releases (INSPECTED, [Fedora package
  catalogue][fedora-pam-afs]).
- **On macOS the module defaults to `nopag`.** The PAM module's page
  documents that default (INSPECTED, [pam_afs_session(5)][pam-afs-man]).
  Whether a PAG is made on macOS in any other set-up was not gathered
  (NOT VERIFIED).
- **Persistent sessions lose tokens.** Users of `screen` lost access after
  logout; a site's `tmux` wrapper must be the first `tmux` server on the
  machine or renewal fails (RELAYED, [openafs-info, 2009-02-13][info-2009];
  INSPECTED, [MIT CSAIL][csail-long]).
- **Output files before the token.** A Slurm site had to change the
  scheduler so that `aklog` runs before the job's output files on AFS are
  made, and needed the token in the step daemon too (INSPECTED, [ENEA
  slides][enea]; RELAYED, [Auks issue 15][auks-15]).
- **At one site, key-based ssh logins get no tokens.** The page describes
  that site's own login setup (INSPECTED, [Edinburgh
  Informatics][edinburgh]). Whether it holds elsewhere depends on the
  site's login configuration (INFERRED).

## 2. Candidate Linux mechanisms

Each subsection gives the facts for one mechanism: what the operating
system attests, what a process of the same uid can forge or leave, races
and reuse, and the version it needs. None is chosen here.

### 2.1 What a FUSE request carries

**The header.**

- Every request starts with one header. Its caller fields are a uid, a gid
  and a pid. It has no field for a session, a group list, a cgroup, an
  audit id, a keyring or a security label (INSPECTED, [FUSE protocol
  header][fuse-h]: the header structure; [fuse(4)][fuse4]).
- fuse(4) describes the three as the ids of the requesting process
  (INSPECTED, [fuse(4)][fuse4]). That page describes protocol 7.26 and
  calls itself incomplete; the header read is at 7.47 (INSPECTED, same
  sources).
- **Which pid.** The sources disagree: fuse(4) says the process's pid;
  libfuse's low-level header says a thread id; libfuse's high-level header
  says the process id of the calling thread (INSPECTED, [fuse(4)][fuse4];
  [fuse_lowlevel.h][fuse-lowlevel-h]; [fuse.h][libfuse-fuse-h]). Both
  gatherers report this. Which kernel value it is, and in which pid
  namespace it is expressed, is NOT VERIFIED from permitted sources.
- **Which uid.** Whether the header's uid and gid are the real, effective
  or filesystem ids is not stated on the pages read (NOT VERIFIED). A
  process may set its filesystem uid only to one of its own real,
  effective, saved or current filesystem uids, unless it is privileged, in
  which case it may set any (INSPECTED, [setfsuid(2)][setfsuid]). That a
  process without that privilege cannot make the header show a uid it does
  not hold is INFERRED.

**When the fields do not identify a caller.**

- libfuse's low-level header says the reported uid, gid and pid may be
  zero in some situations, for example when the filesystem runs in a pid or
  user namespace and is used from outside it (INSPECTED,
  [fuse_lowlevel.h][fuse-lowlevel-h]). The text names all three fields.
  Which of them becomes zero in which namespace arrangement is NOT
  VERIFIED; it needs a measurement.
- libfuse's high-level header says the three are not filled for a
  writepage operation (INSPECTED, [fuse.h][libfuse-fuse-h]).
- With idmapped mounts enabled by the daemon (protocol 7.41), the uid and
  gid are set to an invalid value when no mapping is available (INSPECTED,
  [FUSE protocol header][fuse-h]).

**Re-check: "every request" against "most requests".** The claim record
of ADR 0004 says every request carries the caller's uid, gid and pid (row
DES-022, [claim record](../reviews/2026-11-20-adr-0004-claims.md)). The
[driverless-clients note](2026-11-18-driverless-afs-clients.md) says FUSE
passes them with most requests and that the ids can be zero. Set against
the primary sources:

- the three fields are in the header of every request (INSPECTED, [FUSE
  protocol header][fuse-h]). Read as a statement about the layout, DES-022
  holds;
- DES-022's wording goes further: it says the values are the caller's.
  libfuse documents requests where they are not filled (writepage), and
  arrangements where they may be zero (INSPECTED, above). So DES-022 as
  worded does not match its sources, and this note flags the discrepancy.
  Whether the record is corrected is the controller's call, not this
  note's;
- how often the values name a caller is not stated by any source read
  (NOT VERIFIED). "Most requests" in the driverless note is not something
  the header or libfuse says;
- a zero uid in the header is therefore not by itself evidence that root
  is calling (INFERRED).

Field presence and caller attribution are different facts. ADR 0004 C13
gives reads and writes that arrive without a caller the authority of the
handle they use. That is a rule about handle authority; it does not say
that a request whose header names no caller is authorised as some caller's
operation, and C41 rests on DES-022 for the caller's uid and gid (C41
point 2). The driverless note's "ids can be zero" matches libfuse's
wording for all three fields.

**The extensions.**

| Extension | What it carries | When | Label and source |
|---|---|---|---|
| Security context (init flag; protocol 7.36, kernel v5.17) | A security context. The header does not say whose. libfuse's extension document says the kernel sends it only for operations "where security labels can be atomically set during creation". This note concludes from that condition that it is the label for the object being created | On create, mkdir, symlink and mknod only | INSPECTED for the flag and its four operations, [FUSE protocol header][fuse-h]; INSPECTED for the condition, [libfuse README.extensions][libfuse-ext]; INFERRED for whose label it is |
| Supplementary group (init flag; kernel v6.3, protocol 7.38) | One group, the one that matches the parent directory, in a structure that could hold a list | On create, mkdir, symlink and mknod | INSPECTED, [FUSE protocol header][fuse-h] |
| Extension length field (kernel v6.3, protocol 7.38) | The size of whatever extensions follow | In the header | INSPECTED, [FUSE protocol header][fuse-h] |
| Idmapped mounts (protocol 7.41, kernel v6.12) | Changes what the header's uid and gid mean | When the daemon enables it | INSPECTED, [FUSE protocol header][fuse-h] |

- Both are opt-in at initialisation. That the kernel sends them only after
  the daemon asks is INFERRED from their being init flags.
- The security context is therefore taken here to be the new object's
  label (INFERRED). No page read says it is the caller's security domain.
  How the new object's label relates to the caller's process label, or to
  any scope, is not stated by the pages read (NOT VERIFIED), so the
  extension is not counted below as a way the caller's label reaches the
  daemon. The first draft called it the caller's label; the fix rounds
  changed that.
- Which requests, if any, carry a full group list in the groups extension
  is NOT VERIFIED: the header names the type and the structure only, and
  the flag's comment says a single group.
- libfuse still documents that the kernel passes no group list, and reads
  the caller's groups from `/proc` by thread id (INSPECTED,
  [fuse.h][libfuse-fuse-h]; [fuse_lowlevel.h][fuse-lowlevel-h]). ADR 0004's
  claim record has the same fact (DRV-065).
- **Kernel releases, from the header at release tags** (INSPECTED, [FUSE
  protocol header][fuse-h] at each tag named):
  - the security-context flag is absent at v5.16 (protocol 7.35) and
    present at v5.17 (7.36);
  - v6.2 already declares protocol 7.38 but has neither the
    supplementary-group flag nor the extension length field; v6.3, also
    7.38, has both. So the protocol minor alone does not tell a daemon
    whether the kernel has them: the init flags the kernel offers do;
  - the idmapped-mount flag is absent at v6.11 (7.40) and present at
    v6.12 (7.41);
  - the registered edition, v7.3 (7.46), has all three flags and the
    length field.
- No extension carries a session, a keyring or a cgroup. Neither carries
  anything on a lookup, an open or a read (INFERRED from the table).
- IronAFS's codec declines both extensions and idmapped mounts today
  (INSPECTED, [fuse-codec.md](../specs/fuse-codec.md), 5.4 point 3 and
  5.5).

**What the kernel does around the request.**

- By default only the mount's owner may use a FUSE mount; `allow_other`
  lifts that, and is root's to give unless the host's FUSE configuration
  lets users (INSPECTED, [kernel FUSE documentation][kdoc-fuse];
  [mount.fuse3(8)][mount-fuse3]).
- **A connection is not a mount.** The kernel page defines the connection
  between daemon and kernel as lasting until the daemon dies or the
  filesystem is unmounted, and says a lazy unmount does not break it: it
  lasts until the last reference is released (INSPECTED, [kernel FUSE
  documentation][kdoc-fuse]). A new mount namespace starts with a copy of
  its parent's mount list (INSPECTED, [mount_namespaces(7)][mount-ns]). So
  a mount seen in a second namespace, or bound at a second path, is
  another view of the same connection, not a new one; and a view can
  disappear from a path while open files still hold the connection
  (INFERRED).
- The kernel decides whether another process may use an unprivileged mount
  by a test like the one for ptrace: the page says "the same criteria as
  used in ptrace can be used", and does not list them (INSPECTED, [kernel
  FUSE documentation][kdoc-fuse]). The ptrace check is more than a uid
  match (§2.7). In the plain case, where the mount and the process are in
  one user namespace and the process's ids all equal the owner's, nothing
  read separates the owner's sessions, so a mount owned by an account is
  not by itself a boundary between them (INFERRED). Whether a process of
  the owner's uid passes when the mount was made inside another user
  namespace is not stated (NOT VERIFIED; §2.7).
- `allow_other` reaches only users in the mount's user namespace or a
  descendant (INSPECTED, [kernel FUSE documentation][kdoc-fuse]).
- Permission checks are the daemon's unless the mount asks the kernel to
  check modes first with `default_permissions`; the mount manual adds that
  a filesystem can also turn the kernel's checks on by negotiating ACL
  support at initialisation (INSPECTED, [fuse_lowlevel.h][fuse-lowlevel-h];
  [fuse(4)][fuse4]; [mount.fuse3(8)][mount-fuse3]).
- libfuse's README records a kernel caching issue it calls known and
  unfixed: without the kernel's own permission checks, the result of the
  first check on a directory entry is cached and reused (INSPECTED as a
  project statement, [libfuse README][libfuse-readme]; not checked against
  the kernel). The README names two workarounds: the kernel's own checks,
  or turning off caching of directory-entry attributes altogether.
- In cached mode the kernel may satisfy a read from the page cache; in
  direct-I/O mode the page cache is bypassed for reads and writes
  (INSPECTED, [kernel FUSE I/O documentation][kdoc-fuse-io]). A read
  served from a kernel cache does not reach the daemon, so no check of the
  daemon's applies to it (INFERRED).
- The kernel's caches sit above the daemon and are keyed without any
  notion of a scope (INFERRED). ADR 0004 L5 already starts the Linux layer
  with entry and attribute timeouts at zero and direct I/O on every open,
  for the two-user case; C18 point 3 keeps one deliberate exception, an
  open handle passed on by its opener, whose operations run in the
  opener's context. How those rules meet two scopes of one account is
  #275's finding F10 and belongs to the criteria.

### 2.2 Looking the caller up by pid: `/proc` and pidfd

Any grouping not in the header must be found from the pid after the
request arrives.

- **What can be read.** `/proc/<pid>/stat` gives the process group, the
  POSIX session and the start time; `/proc/<pid>/status` gives the thread
  group id, the four uids and gids, the group list and the ids in each pid
  namespace (INSPECTED, [proc_pid_stat(5)][proc-stat];
  [proc_pid_status(5)][proc-status]).
- **Who may read: the general guidance.** The kernel's `/proc` page says
  a process reads its own entries with no extra permission, and that to
  read another process's read-only information the reader needs either
  the ptrace capability with a read-mode ptrace check, or the
  performance-monitoring capability (INSPECTED, [kernel /proc
  documentation][kdoc-proc]). The page gives memory maps and the
  environment as examples; it does not list every file.
- **The ptrace check itself.** The target's real, effective and saved
  user ids must match the reader's user id, and its three group ids the
  reader's group id, or the reader needs the ptrace capability in the
  target's user namespace; a target that is not dumpable is refused
  without that capability; then the host's security modules are asked
  (INSPECTED, [ptrace(2)][ptrace]).
- **Per file.** In `stat` the fields that read as zero when the check
  fails are marked one by one. The process group, the session and the
  start time are not among them (INSPECTED,
  [proc_pid_stat(5)][proc-stat]). So one file's rule must not be assumed
  for another: the rule for `status`, `cgroup`, `loginuid` and `sessionid`
  is not stated on their pages (NOT VERIFIED), and how the general
  guidance applies to each on a tier-1 host needs a measurement.
- **A daemon under its own account** is not the same uid as its callers.
  What it can read of them without a capability is therefore the open
  point above, and a host may hide other users' processes altogether with
  the `hidepid` mount option (INSPECTED, [proc(5)][proc5], since Linux
  3.3). INFERRED: a design that reads `/proc` from the daemon meets O24 and
  O25 and P13 of #275 at exactly this point.
- **What the caller can do to the lookup.** A process can make itself not
  dumpable, which changes the ownership of its `/proc` files to root
  (INSPECTED, [proc_pid(5)][proc-pid]; [PR_SET_DUMPABLE][pr-dumpable]).
  That a caller can so deny a same-uid reader is INFERRED. The initial
  environment in `/proc/<pid>/environ` is what the program was started
  with, is gated by the same check, and is in any case something the
  process chose (INSPECTED, [proc_pid_environ(5)][proc-environ]).
- **The race.** Between the request and the lookup the caller can exit and
  its pid be reused (INFERRED). A pidfd is a stable reference to one
  process and cannot be confused by later reuse (INSPECTED,
  [pidfd_send_signal(2)][pidfd-signal]; [pidfd_open(2)][pidfd-open], since
  Linux 5.3). It fixes later tracking, not the first step: `pidfd_open`
  takes a number, and the page promises no protection against reuse except
  for a caller's own unreaped child (INSPECTED, [pidfd_open(2)][pidfd-open];
  the conclusion INFERRED).
- **Opening by number against holding a descriptor.** The kernel page
  separates the two. An open descriptor for `/proc/<pid>` or a file under
  it does not stop the pid being reused, but operations on it never act on
  a later process that got the same number; they usually fail with a "no
  such process" error (INSPECTED, [kernel /proc documentation][kdoc-proc]).
  So the reuse race is in the first open by number, as with a pidfd; later
  reads through a descriptor already held are not exposed to it
  (INFERRED).
- **Threads.** If the header's pid is a thread id, finding the process
  needs a `/proc` read while that thread lives. A per-thread pidfd exists
  from Linux 6.9 (INSPECTED, [pidfd_open(2)][pidfd-open];
  [proc_pid_status(5)][proc-status]; the conclusion INFERRED).
- **Permission to open.** `pidfd_open(2)` lists no permission error. Both
  gatherers note this as an absence, not a statement (INFERRED).
- **Membership can change mid-request.** A process that holds a stable
  reference still reports its current grouping when asked, not the one it
  had when it made the request (INFERRED; #275's F6).

### 2.3 Session keyrings

- **What they are.** Each process has a session keyring. It is inherited
  across fork and kept across exec, including a set-uid exec (INSPECTED,
  [kernel keys documentation][kdoc-keys]; [session-keyring(7)][session-keyring]).
  The keyring interface dates from Linux 2.6.10 (INSPECTED,
  [keyctl(2)][keyctl2]).
- **Creation at login.** `pam_keyinit` acts only when the process's
  session keyring is the uid's default one: it then makes a new session
  keyring and links the user's keyring into it, so that keys common to the
  user stay reachable. With `force` it replaces the session keyring
  whatever it was. Its page says it is meant for login processes and
  should generally not be invoked by programs like `su` (INSPECTED,
  [pam_keyinit(8)][pam-keyinit]). Its example says that adding the module
  to login entries starts each login session with its own session keyring
  and that this "will prevent keys from one session leaking into another
  session for the same user" (INSPECTED, same page). That is a
  statement about what a login starts with and its children inherit.
  Deliberate access from another session is a separate question, below.
- **Replacing one's own.** Any process can replace its own session
  keyring with a new empty one; no capability is mentioned (INSPECTED for
  the operation, [KEYCTL_JOIN_SESSION_KEYRING][keyctl-join]; INFERRED for
  "no privilege").
- **Joining by name.** A named keyring can be joined by a process with
  search permission on it. A keyring made without a name cannot be joined
  by name (INSPECTED, [KEYCTL_JOIN_SESSION_KEYRING][keyctl-join];
  [keyctl(1)][keyctl1]).
- **Reassigning the parent's.** A process can replace its parent's
  session keyring with its own, under conditions: the keyring must grant
  the caller link permission; the parent must be single-threaded, have the
  same effective ownership, and not be set-uid or set-gid; the owners of
  both session keyrings must match the caller's effective uid; and the
  change takes effect when the parent next returns to user space
  (INSPECTED, [KEYCTL_SESSION_TO_PARENT][keyctl-parent], since 2.6.32).
  No operation read pushes a keyring onto an unrelated process (INFERRED
  from the operation list, [keyctl(2)][keyctl2]).
- **Deliberate access by another process of the uid.** This is a
  different question from the inheritance the example describes, and no
  one keyring's mask settles it. Every key and every keyring has its own
  owner and its own permission mask, in four sets: possessor, user, group,
  other. The user set applies when the key's uid matches the caller's
  filesystem uid, and the possessor set is added when the caller
  possesses the key; in addition a security module may refuse by its
  policy (INSPECTED, [keyrings(7)][keyrings]; [kernel keys
  documentation][kdoc-keys]). Each route has its own checks (INSPECTED,
  same pages):
  - *joining a named session keyring*: search permission on that keyring
    for the caller;
  - *finding a key by search*: search permission on the key, and on each
    keyring the search goes through; a keyring that does not grant it is
    not recursed into;
  - *by serial number*: the check of the operation used, on the object
    named. Reading needs read permission on the key; linking it into a
    keyring needs link permission on the key and write permission on the
    destination keyring. A key linked into a keyring the caller possesses
    is then possessed, subject to search permission.

  So a process of the owning uid that knows a serial number can use
  whatever the user set of that key grants, as far as policy allows
  (INFERRED). The kernel page says of the key-creation operation that
  new keys get all user permissions; that is a statement about that
  operation, not about the keyring a login module makes. The masks of
  the session keyring `pam_keyinit` makes, of one made by joining with no
  name, and of a key placed in either, and the policy of any security
  module on a tier-1 host, were not found (NOT VERIFIED). One gatherer
  concludes keyrings group processes but do not hide keys within a uid;
  the other leaves it on the unverified masks. Both are kept.
- **Why this matters even with no secret in the keyring.** C42 point
  1 keeps tokens in the daemon, so a keyring would hold at most a marker
  of a scope. If another process of the uid can link or read that marker,
  it can present it (INFERRED). Whether it can depends, per route, on the
  marker's own mask, on write permission on the destination keyring for
  a link, on the masks of the keyrings on any search path to it, on
  possession and on security policy, as above; none of these was
  gathered (NOT VERIFIED). Operating on a keyring or a key by serial
  number is not joining the keyring: it does not make it the caller's
  session keyring.
- **What a daemon can learn.** No operation takes a pid and returns that
  process's keyring; the special keyring ids refer to the caller (INSPECTED
  for the scoping, [kernel keys documentation][kdoc-keys]; INFERRED for the
  absence, both gatherers). A FUSE daemon therefore cannot ask which
  session keyring a requester has (INFERRED).
- **The one kernel path that names a requester's keyrings** is the
  request-key upcall. It starts in one of two ways: a kernel service asks
  for a key, or a user-space process calls `request_key` itself, misses,
  and supplied callout information. The kernel then runs a helper program
  and passes it the filesystem uid and gid of the caller and the ids of
  the caller's thread, process and session keyrings; the helper's key
  searches use the uid, gid, groups and security information of the
  requesting process (INSPECTED, [request_key(2)][request-key]; [kernel
  request-key documentation][kdoc-request-key]). What account the helper
  process itself runs under is not stated on those pages (NOT VERIFIED).
- **What that route can and cannot establish.** A process could use the
  second trigger to register itself: the helper would learn, from the
  kernel, the keyrings of the process that made the call (INFERRED). That
  is a control-path fact about the registering process at that moment. It
  does not bind a later FUSE request to it: the request still arrives with
  a uid, a gid and a pid, and the daemon has no trigger of its own for the
  upcall on the filesystem path (INFERRED).
- **Lifetime.** A session keyring is destroyed when its last process exits
  (INSPECTED, [session-keyring(7)][session-keyring]). A key's serial number
  is unique for the lifetime of that key (INSPECTED, [kernel keys
  documentation][kdoc-keys]). Nothing read promises more, so a serial
  number may be issued again after the key is gone (INFERRED; #275's F7).
- **`systemd --user`.** User-manager processes are reported not to share
  the login's session keyring (RELAYED, [openafs-info,
  2022-08-28][altman-2022]).

### 2.4 POSIX sessions and process groups

- A process that is not a process-group leader can start a new session
  with `setsid`; no privilege is needed. A process-group leader cannot:
  the call fails for it (INSPECTED, [setsid(2)][setsid]). A leader can
  fork, and the child, which is not a leader, can then start a new
  session; that moves the child, not the leader (INSPECTED for the child's
  inherited session and the rule, same page; the consequence INFERRED).
- No call makes a process a member of an existing session (INFERRED from
  [setsid(2)][setsid] and [setpgid(2)][setpgid]). So a session cannot be
  entered from outside, and can be left by any process that is not a
  group leader or through a child.
- The session id is a pid, the leader's. It is readable from `/proc` and
  with `getsid`, which Linux does not refuse across sessions (INSPECTED,
  [proc_pid_stat(5)][proc-stat]; [getsid(2)][getsid]). Being a pid, it can
  be reused after the session ends (INFERRED).
- `su -c` and many daemons start a new session (INSPECTED for `su`,
  [su(1)][su]). A session is therefore smaller than a login in ordinary use
  (INFERRED).
- Precedent: one user-space filesystem caches its authorisation decisions
  per session id (§4).

### 2.5 The audit login uid and audit session id

- `pam_loginuid` sets a login uid on the process at login; it is meant for
  entry points such as login, sshd, the display manager, cron and at, and
  its page warns against using it for `su` or `sudo` (INSPECTED,
  [pam_loginuid(8)][pam-loginuid]).
- The value is inherited by child processes (INSPECTED,
  [audit_setloginuid(3)][audit-setloginuid]; the other gatherer found only
  indirect evidence and marked inheritance INFERRED).
- **Who can change the login uid.** The kernel's ABI file says the
  `loginuid` file is written to set it and read to get it; while it is
  unset, no permission is needed to set it; once set, writing it needs the
  audit-control capability in the initial user namespace; and a host
  feature makes it unwritable once set (INSPECTED, [kernel ABI,
  procfs-audit_loginuid][kabi-loginuid], from kernel.org's copy of
  `Documentation/ABI`; [auditctl(8)][auditctl] for the option that turns
  the feature on). So on a host without that feature a privileged process
  can rewrite it, and a process whose login uid is in fact unset can set
  one of its choosing, once (INFERRED). Being started outside a PAM entry
  point is not enough for that: the value is inherited (above), so such a
  process may already carry its parent's. This is the login uid; the
  session id is a separate value (next).
- **The session id.** The same file says `/proc/<pid>/sessionid` is read
  to get the audit session id, an unsigned 32-bit number, and that it is
  set automatically and assigned serially with each new login (INSPECTED,
  [kernel ABI][kabi-loginuid]). It documents no write to that file. That
  the file is read-only, and that a process cannot change its session id
  directly, are INFERRED from that silence. Left open by the file, each
  NOT VERIFIED:
  - whether children inherit the id;
  - whether writing the login uid, where that is allowed, gives the
    process a new session id (an indirect reassignment);
  - what happens when the 32-bit counter wraps, and so whether an id is
    unique for the life of the boot.
- systemd-logind reuses the audit session id as its session id only if
  auditing is available and an audit session id is already set for the
  session; otherwise it uses a counter of its own (INSPECTED,
  [systemd-logind.service(8)][logind]).
- The audit specification says the login uid is used to track what the
  user does whatever account they later `su` or `sudo` to (INSPECTED,
  [audit login lifecycle specification][audit-spec]). That sentence is
  about the login uid. That the session id likewise stays the same across
  `su`, so that an administrator's `su` to a second role stays in the
  first login's audit session, is INFERRED.
- Limits: it needs auditing in the kernel and a PAM stack that sets it; in
  a user namespace the PAM module may do nothing (INSPECTED,
  [pam_loginuid(8)][pam-loginuid]). Batch jobs started by a scheduler
  daemon have whatever the daemon had (INFERRED). Reading it means a
  `/proc` read by pid, with §2.2's limits.

### 2.6 cgroups, systemd scopes and logind sessions

- **Membership.** In cgroup v2 a process is in exactly one cgroup, all its
  threads with it, and a child starts in its parent's cgroup. The same
  page describes an exception: inside a threaded subtree the threads of
  one process can be put in different cgroups (INSPECTED, [kernel cgroup
  v2 documentation][kdoc-cgroup]). So a thread's cgroup is not always its
  process's, which matters if the header's pid is a thread id (INFERRED;
  §2.1). cgroup v2 has been official since Linux 4.5 (INSPECTED,
  [cgroups(7)][cgroups7]).
- **Migration.** A process is moved by writing its pid to the
  destination's membership file. For a writer that is not root, the page
  requires write access to that file and to the membership file of the
  common ancestor of source and destination. Under those two conditions a
  delegate "may migrate processes around freely" inside the delegated
  subtree, and cannot pull a process in from outside or push one out
  (INSPECTED, [kernel cgroup v2 documentation][kdoc-cgroup]). The rule is
  stated for "a target process": the writer need not be the process that
  is moved. So one unprivileged process can move another wherever both
  file permissions allow it (INFERRED from the rule's wording).
- **Login sessions.** `pam_systemd` registers a login with logind, and
  for a registered session a scope is made under the user's slice. logind
  makes one slice per user and one scope per concurrent registered
  session (INSPECTED,
  [pam_systemd(8)][pam-systemd]; [systemd-logind.service(8)][logind]).
  A session of the class that skips registration has no scope (below),
  so a login where the module ran does not by that alone have one. A
  session id is given once per boot (INSPECTED, [pam_systemd(8)][pam-systemd]).
- **Scopes.** A scope groups processes that something else started; it has
  no main process and lives while it has one (INSPECTED,
  [systemd.scope(5)][systemd-scope]). `systemd-run --scope` makes one and
  runs a command in it, also through the user's own manager with `--user`
  (INSPECTED, [systemd-run(1)][systemd-run], since systemd 206). That is a
  launch: the page describes starting a new command in a new scope, not
  moving a process that is already running.
- **The user manager.** logind starts one per-user service manager for
  each logged-in user, as an instance of a system service (INSPECTED,
  [systemd-logind.service(8)][logind]). The page does not say in words
  that it is shared by the user's sessions; that follows from there being
  one per user (INFERRED). Lingering keeps it after logout (INSPECTED,
  [loginctl(1)][loginctl]). So user services, timers and anything started
  through the user's manager sit outside every login's scope (INFERRED;
  #275's F4 and P5).
- **Not every session has a user manager.** `pam_systemd` documents
  session classes. Several, added in systemd 256 and 258, do not pull in
  the user's manager, so that none may be running; one skips registering
  the session with logind at all, with no scope made. Sessions with no
  terminal or display known at registration, such as cron's, default to a
  background class (INSPECTED, [pam_systemd(8)][pam-systemd]).
- **Launch, migration and what is open.** Three different things:
  - a new command can be started in a new scope through the user manager
    (INSPECTED, [systemd-run(1)][systemd-run]). That it then sits outside
    the login's scope is INFERRED, as in the bullet on the user manager
    above;
  - whether a running process can move itself, or be moved by another
    process of the account, between two login scopes turns on write
    access to the destination's membership file and to the common
    ancestor's, which for two session scopes is the user's slice
    (INSPECTED for the rule, [kernel cgroup v2
    documentation][kdoc-cgroup]). Who owns those files for logind's
    session scopes on a tier-1 host is NOT VERIFIED and needs a
    measurement;
  - no systemd page read says whether scopes are or are not a security
    boundary within one user (NOT VERIFIED; one gatherer infers they are
    not).
- **What a daemon can learn, by pid.** `/proc/<pid>/cgroup`, with §2.2's
  limits; a cgroup namespace changes what that file shows (INSPECTED,
  [cgroup_namespaces(7)][cgroup-ns], since Linux 4.6).
- **What a daemon can learn, from logind and libsystemd.** logind's bus
  interface has a call that returns the session of a pid. libsystemd has
  the same lookup by pid, a form that takes a pidfd (added in systemd
  253) and is documented as free of the pid-recycling race because the
  descriptor pins the process for the call, and forms that take a
  connected socket and report on its peer. The page says the socket forms
  are subject to races and are not to be used for authorisation
  (INSPECTED, [logind bus interface][logind-bus];
  [sd_pid_get_session(3)][sd-pid]). The pidfd form removes the race inside
  the lookup. It does not remove the race in getting a pidfd from a
  number (§2.2), nor a membership that changes after the lookup
  (INFERRED).
- **Lifetime.** When a session ends its scope may be abandoned, not
  killed, depending on logind's configuration (INSPECTED,
  [logind.conf(5)][logind-conf]). Processes can outlive the login in its
  old scope (INFERRED).
- **Without systemd** `pam_systemd` does nothing (INSPECTED,
  [pam_systemd(8)][pam-systemd]). A batch system may manage cgroups itself,
  and one vendor says `pam_systemd` conflicts with its own cgroup handling
  (INSPECTED, [IBM Spectrum LSF, PAM configuration][lsf-pam]).

### 2.7 Namespaces, and a connection per scope

A different shape: instead of asking who the caller is, arrange that each
scope reaches the daemon through its own FUSE connection, so the
connection the request arrives on names the scope. Three things have to
be kept apart for this shape: who can enter the namespace, who can reach
the mount by a path without entering, and what an already-open descriptor
still allows.

- **Mount namespaces** give each namespace its own list of mounts; a child
  namespace starts with a copy of its parent's (INSPECTED,
  [mount_namespaces(7)][mount-ns], since Linux 2.4.19).
- **Making one** needs a capability, which an unprivileged process gets by
  first making a user namespace (INSPECTED, [unshare(2)][unshare2];
  [user_namespaces(7)][user-ns], unprivileged since Linux 3.8). Inside it
  the process's ids are remapped, and only its own uid can be mapped
  without privilege (INSPECTED, [user_namespaces(7)][user-ns]).
- **A distribution can restrict that, apart from the kernel version.**
  Ubuntu 24.04, a tier-1 row of ADR 0004 L37, restricts unprivileged user
  namespaces through AppArmor: its release notes say an unprivileged,
  unconfined program may still create one but is denied the use of any
  capability inside it, unless a profile allows it or the administrator
  turns the restriction off (INSPECTED, [Ubuntu 24.04 release
  notes][ubuntu-2404]). An unprivileged wrapper that makes a user
  namespace in order to mount would be stopped there by default
  (INFERRED). The other tier-1 rows were not checked (NOT VERIFIED).
- **Entering a mount namespace: the rule.** The caller needs two
  capabilities in its own user namespace and the administrative
  capability in the user namespace that owns the target mount namespace
  (INSPECTED, [setns(2)][setns]). So an unprivileged process cannot enter
  a mount namespace owned by the initial user namespace, such as one root
  made (INFERRED).
- **Entering one that the account made: permitted, by documentation.**
  - When a user namespace is created, the kernel records the creator's
    effective uid as its owner. A process in the parent user namespace
    whose effective uid is that owner has all capabilities in the
    namespace. A single-threaded process with the administrative
    capability in a user namespace can join it, and then holds a full set
    of capabilities there (INSPECTED, [user_namespaces(7)][user-ns]).
  - The handles used to join are links under `/proc/<pid>/ns`, gated by a
    read-mode ptrace check that uses the caller's filesystem uid and gid
    (INSPECTED, [namespaces(7)][namespaces]). The page gives that check
    as a sequence (INSPECTED, [ptrace(2)][ptrace]):
    - within one thread group it is always allowed;
    - it is denied unless the target's real, effective and saved uids all
      equal the caller's filesystem uid and its real, effective and saved
      gids all equal the caller's filesystem gid, or the caller has the
      ptrace capability in the target's user namespace;
    - it is denied if the target is not dumpable, unless the caller has
      that capability;
    - security modules are then asked, for a request that was neither
      allowed at the first step nor denied at the two before this one.
      The capability module, which is always invoked at this step,
      denies unless the caller and target are in the same
      user namespace and the caller's effective capabilities are a
      superset of the target's permitted ones, or the caller has the
      ptrace capability in the target's user namespace. Any other enabled
      module may refuse as its policy says.

    So matching ids and a dumpable target are not sufficient: a target
    with a differing saved or real id, a target with capabilities the
    caller lacks, a target in another user namespace, or a module's
    policy can each refuse a caller without the capability. With the
    capability in the target's user namespace, the id, dumpability and
    capability-module steps pass; other modules are still asked
    (INFERRED from the sequence). A process in the parent user namespace
    whose effective uid owns the target's user namespace has every
    capability in it by the owner rule, so by documentation it passes
    those steps even for a member that is not dumpable (INFERRED). Two
    rules give a capability in a namespace to a process outside it, and
    they are different (INSPECTED, [user_namespaces(7)][user-ns]): the
    owner rule, stated for a process in the parent namespace whose
    effective uid is the owner; and the rule that a process with a
    capability in a user namespace has it in every child and further
    descendant namespace, by which the page says the owner has all
    capabilities in further descendants too. A process covered by
    neither is given the capability by nothing read.
  - Joining has conditions of its own, separate from that check: a
    process cannot join a user namespace or a mount namespace while it
    shares filesystem attributes, such as its root directory, with another
    process, and cannot join a user namespace while multithreaded
    (INSPECTED, [setns(2)][setns]).
  - So another process of the account, outside the scope, in the parent
    user namespace and with the owning effective uid, can join the
    scope's user namespace and then its mount namespace in two steps
    (INFERRED from these rules; not run). On dumpability: a task that
    changes one of its effective ids has the flag reset to the host's
    `suid_dumpable` setting (INSPECTED, [user_namespaces(7)][user-ns]),
    which is 0 by default (INSPECTED, [PR_SET_DUMPABLE][pr-dumpable]). It
    also depends on the host's `/proc` not being hidden from the joiner
    and on no security module refusing. How these fall on a tier-1 host
    is NOT VERIFIED.
- **Following `/proc/<pid>/root`: a different check from entry.** The
  link gives the same view of the filesystem as the process itself has,
  namespaces and its own set of mounts included. Following it is gated by
  a read-mode ptrace check (INSPECTED, [proc_pid_root(5)][proc-root]).
  None of the joining conditions apply to it: the follower stays in its
  own namespaces and may be multithreaded (INFERRED). The check is the
  sequence given above, with its conditions:
  - *follower and target in the same user namespace.* This is so for a
    mount namespace a login module made (below), and also when both are
    inside one user namespace the account made, or when a scope has a
    mount namespace of its own but no user namespace of its own. No
    capability is needed if the target's three uids and three gids match
    the follower's filesystem ids, the target is dumpable, the
    follower's effective capabilities cover the target's permitted ones,
    and no other security module refuses (INFERRED). A separate mount
    namespace alone therefore does not bring in the capability
    requirement;
  - *follower and target in different user namespaces.* The capability
    module's step then passes only with the ptrace capability in the
    target's user namespace, and with it the id and dumpability steps
    pass too. By the two rules above:
    - a follower in the parent of the target's user namespace whose
      effective uid owns that namespace has it, by the owner rule
      (INFERRED);
    - a follower that holds the capability in any ancestor of the
      target's user namespace has it, by the descendant rule; that
      includes the owner of an ancestor namespace, and a privileged
      process in the initial one (INFERRED);
    - a follower in an ancestor without the capability there and
      without the owner match, in a sibling namespace, or in a
      descendant of the target's, is given the capability by neither
      rule, and without it the sequence denies (INFERRED). Whether such
      a follower can hold it some other way was not found (NOT
      VERIFIED).

    Other security modules are asked only where the request reaches the
    security-module step of the sequence: not within one thread group,
    where access is allowed first, and not where an earlier step has
    already denied.

  Refusing entry to the namespace would not close this route.
- **Using the FUSE path so reached: FUSE's own rule still applies.**
  Reaching a path on the scope's mount, by entry or by the link, is not
  yet permission to use it. By default only the mount's owner may use a
  FUSE mount, by a test like the one for ptrace; with `allow_other` the
  kernel page restricts access "to users in the same userns or a
  descendant" of the mount's (INSPECTED, [kernel FUSE
  documentation][kdoc-fuse]). Where the caller's user namespace stands
  relative to the mount's decides which case applies:
  - *an ancestor of the mount's user namespace*, such as the parent,
    where a process of the account that stayed outside the scope usually
    is. With `allow_other` it is in neither the mount's user namespace
    nor a descendant, so by the page's wording it is refused (INFERRED).
    Without `allow_other`, whether it counts as the mount's owner when
    the mount was made inside a user namespace of the same account is
    not stated (NOT VERIFIED);
  - *a sibling*, such as another scope's user namespace made by the same
    account. With `allow_other` it is likewise neither the same nor a
    descendant, and is refused by the wording (INFERRED). Without it,
    not stated (NOT VERIFIED);
  - *a descendant of the mount's user namespace*, such as one a member
    of the scope made. With `allow_other` the page's wording admits it
    (INFERRED). Without it, the owner test applies and its outcome
    across the two namespaces is not stated (NOT VERIFIED);
  - *the mount's own user namespace*, which a process that entered it is
    in. The owner test or `allow_other` then applies as for a member
    (INFERRED).

  The page also names a module option under which the super-user's
  processes have access whatever `allow_other` or the mounting user's
  namespace is (INSPECTED, same page).

  So the link route can show a path that FUSE then refuses, and it can
  also work where entry is blocked. Which happens for each arrangement
  needs a measurement.
- **What a descriptor already allows.** An open file or directory on the
  scope's mount stays usable after it is passed to another process, and
  the connection outlives a lazy unmount while references remain (§2.1;
  INFERRED). ADR 0004 C18 point 3 already treats a passed handle as a
  deliberate delegation.
- **An existing login module makes a private mount namespace.**
  Linux-PAM's `pam_namespace` separates a session's mount namespace from
  its parent's and mounts instance directories in it. Its configuration
  names five ways to choose an instance: by user name; by user name with
  security level or security context, under SELinux only; a fresh `tmpfs`;
  or a temporary directory that is removed when the session closes. An
  administrator's script is run as root when an instance directory is set
  up (INSPECTED, [pam_namespace(8)][pam-namespace];
  [namespace.conf(5)][namespace-conf]). The last two methods give each
  session its own instance, so two logins of one uid can have different
  ones (INFERRED). The module runs inside the login program (§3.1), so it
  needs no user namespace of its own. The mount namespace it makes belongs
  to whatever user namespace that program runs in: the initial one for an
  ordinary host login, in which case the account cannot enter it by the
  owner rule above; another one where the login program itself runs
  inside a user namespace, such as a container (INFERRED). The
  `/proc/<pid>/root` link applies as above, and mount propagation as
  below. Whether a FUSE mount can be
  set up from its script, who could reach it and how it is torn down were
  not found (NOT VERIFIED).
- **Who can make the FUSE mount.** An unprivileged user mounts through
  `fusermount3`, a helper installed set-uid root. It allows the mount only
  where the user has write access to the mount point and the mount point
  is not a sticky directory (INSPECTED, [kernel FUSE
  documentation][kdoc-fuse]; [fusermount3(1)][fusermount3]). The gatherers
  also reported an installation set-gid to a `fuse` group; neither page
  says so and no distribution was named for it, so it is not kept as a
  fact (NOT VERIFIED). That the helper mounts into the caller's namespace
  is INFERRED by one gatherer and NOT VERIFIED by the other.
- **FUSE inside a user namespace.** A project man page dates it to Linux
  4.18 (INSPECTED, [fuse-overlayfs(1)][fuse-overlayfs]). The kernel's FUSE
  page presupposes it. `user_namespaces(7)`'s list of filesystems mountable
  there does not name FUSE (INSPECTED, [user_namespaces(7)][user-ns]). NOT
  VERIFIED from kernel documentation.
- **What the daemon would see.** Requests from inside a pid or user
  namespace may show zero ids (§2.1). A per-scope connection would then
  identify the scope, while the uid in the header may no longer identify
  the account (INFERRED). A bind mount or a copied view of an existing
  mount is the same connection and identifies nothing new (§2.1). C8 point
  1 mints a caller from the header's uid, so this is where a per-mount
  design meets a Firm decision; the criteria document traces it (#275's
  F13 and F24).
- **The path.** A scope's processes need the mount at `/afs`. Covering the
  host's `/afs` inside a namespace is a mount operation there (INFERRED).
  ADR 0004's L3 and L7 decide how `/afs` is mounted today; the trace
  belongs to the criteria.
- **Propagation: a mount made in one namespace can appear in another.**
  A separate mount namespace does not by itself keep a new mount to that
  namespace (INSPECTED, [mount_namespaces(7)][mount-ns]):
  - each mount has a propagation type. Under a shared mount, a mount or
    unmount made immediately under it happens automatically under every
    other mount of its peer group, and those peers can be in other mount
    namespaces; a private mount propagates nothing in or out; into a
    slave mount events propagate from its master peer group, and events
    under it do not propagate to that master. The page adds that a mount
    can be a slave of one peer group and at the same time share events
    with a peer group of its own, so a slave mount is not always silent:
    events under it can still reach its own peers;
  - the type that matters is the parent mount's: the one the new mount
    is made immediately under. A new mount under a shared parent is
    itself shared; otherwise it is private;
  - what a new namespace's copied mounts are depends on user namespaces.
    Each mount namespace has an owner user namespace. Where the new
    mount namespace and the one it was copied from are owned by
    different user namespaces, the page calls the new one "less
    privileged" and says that in creating it "shared mounts are reduced
    to slave mounts", so that what is mounted there "will not propagate
    to more privileged mount namespaces". Where both are owned by the
    same user namespace the page states no such reduction, and its
    worked example, made that way, shows the copies with "the same
    propagation types";
  - the kernel's default for a new mount is private in many cases, but
    the page says systemd remounts everything shared at startup, so that
    "on most modern systems" shared is the default in practice.

  So the directions differ by how the scope's mount namespace was made
  (INFERRED from these rules; not run):
  - *owned by the same user namespace as its source*, as when a login
    module in the initial user namespace makes it. A copy of a shared
    mount is still shared, so a mount made immediately under it on
    either side appears on the other, unless the set-up changes the
    type (below);
  - *owned by another user namespace*, as when the account makes a user
    namespace and a mount namespace with it. The copies of shared mounts
    are slaves. A mount over `/afs` made inside does not propagate to
    the more privileged namespace it was copied from, by the page's
    statement. A mount made outside, immediately under the master, can
    still propagate in, since a slave receives. And a mount inside can
    still propagate to peers of its own: other mounts sharing with the
    one it is made under, which can be in further mount namespaces
    copied from the less privileged one. Whether the reduction leaves a
    copied mount any peers of its own at the start is not stated (NOT
    VERIFIED).

  In both cases the outcome for `/afs` also depends on the propagation
  type of the mount it is made immediately under. This is independent of
  the three checks above: no entry and no link is involved. Two set-ups
  document their own handling:
  - `unshare`, since util-linux 2.27, sets propagation to private
    recursively in the new mount namespace unless told otherwise
    (INSPECTED, [unshare(1)][unshare1]; [mount_namespaces(7)][mount-ns]).
    A program that makes the namespace by the system call directly gets
    no such step unless it does it itself (INSPECTED,
    [mount_namespaces(7)][mount-ns]);
  - `pam_namespace` says mounts made in the parent namespace are not
    reflected in the session's, and that an administrator can use shared
    subtrees to let selected ones through. In the other direction it
    says it tries to detect a shared `/` and then makes "the
    polyinstantiated directories" private; its `mount_private` option
    marks the whole tree private and is needed where only a subtree is
    shared. It says mounts made in the private namespace do not affect
    the parent "if this option is used or when the shared / mount point
    is autodetected" (INSPECTED, [pam_namespace(8)][pam-namespace]).
    Whether that covers a mount made at a path that is not one of its
    polyinstantiated directories, such as `/afs`, when only detection
    applies, is not stated (NOT VERIFIED).

  Which type `/afs`'s parent mount has on a tier-1 host, in each of
  these set-ups, was not measured (NOT VERIFIED).
- **Inherited by children; not left by accident.** A child starts in its
  parent's namespaces, and a namespace lives while a process is in it
  (INSPECTED, [namespaces(7)][namespaces]). Leaving one means entering
  another under the rules above, or making a new one (INFERRED from
  [setns(2)][setns]). Entering the host's own mount namespace needs
  capabilities in the initial user namespace (INFERRED).
- **systemd can do the same for a unit:** a private mount namespace, a
  private user namespace, a restricted `/proc` (INSPECTED,
  [systemd.exec(5)][systemd-exec]). Whether those options apply to scope
  units, where systemd does not start the process, is NOT VERIFIED.
- **libfuse's service-mount mode** lets an unprivileged user ask for a
  mount that a service manager starts a fresh server for; the server never
  runs in the caller's environment (INSPECTED, [libfuse
  README.service-mount][libfuse-service]). How that server learns who asked
  is not described (NOT VERIFIED). It depends on how libfuse is built.

### 2.8 The group list

The oldest PAG representation. For a FUSE daemon:

- the header has no group list (§2.1), and the extension carries one group
  on creates at most;
- setting groups needs a capability, so an unprivileged helper cannot give
  a process a marker group (INSPECTED, [setgroups(2)][setgroups]);
- reading the list means `/proc` by pid, with §2.2's limits.

ADR 0004 rejected "PAGs emulated from process or group information" on
these grounds. Nothing gathered contradicts that (INFERRED).

**A security module's process label** is another marker the kernel keeps
per process and a login can set. It was not gathered as a cluster; two
pages were read:

- `pam_selinux` sets, at session open, the security context for the next
  program the login runs (INSPECTED, [pam_selinux(8)][pam-selinux]);
- a process's current label is in `/proc/<pid>/attr/current`. Exec is the
  preferred point for a change of label, and a process can change its own
  current label only where the policy authorises it (INSPECTED,
  [proc_pid_attr(5)][proc-attr]);
- so who can change it is a matter of the host's policy, not of the uid;
  it reaches a daemon only by a `/proc` read by pid, with §2.2's limits
  (INFERRED). The create-time extension carries a label, inferred to be
  the new object's (§2.1), whose relation to the caller's process label is unverified (§2.1), so
  it is not a second route;
- whether any tier-1 row runs such a module enforcing by default, and
  whether its policy gives two logins of one account different labels,
  was not gathered (NOT VERIFIED). A label names a policy domain; nothing
  read says it names a login.

### 2.9 A connection the process opens itself

What the repository already holds:

- on the control endpoint the daemon takes the caller from the socket's
  peer credentials, fixed when the connection is made (INSPECTED, ADR 0004
  C8 point 1, C45; [local-ipc.md](../specs/local-ipc.md) 5.6.3);
- a token is bound to the context the operating system attests for the
  connection that delivered it (INSPECTED, ADR 0004 C40 point 4).

What the socket interfaces document (ADR 0005 rows 13 and 14 hold what is
decided for IronAFS's own use of them):

- **Connection-time evidence.** The peer-credentials option returns the
  peer's pid, uid and gid. They are the credentials that were in effect
  at one of three calls: the peer's `connect`, the peer's `listen`, or
  the `socketpair` call. It works on connected stream sockets and on
  socket pairs (INSPECTED, [unix(7)][unix7]). The page does not say
  whether the ids are real or effective and gives no kernel version (NOT
  VERIFIED). So what a daemon reads about a client is a snapshot from the
  client's connect; what a client reads about a daemon is a snapshot from
  when the listening socket was put into the listening state, by whichever
  process did that; and on a socket pair it is the creator at creation
  (INFERRED). None of the three names whoever holds the socket later.
- **Message-time evidence.** With the pass-credentials option each
  received message carries the sender's pid, uid and gid, by default the
  real ids. A sender may supply its own values, which the kernel checks:
  an unprivileged sender may give only its own pid and one of its real,
  effective or saved ids; a privileged one may give others (INSPECTED,
  [unix(7)][unix7]; credentials on messages since Linux 2.2).
- **Descriptors travel.** A connected socket, like any descriptor, can be
  passed to another process over a socket (INSPECTED, [unix(7)][unix7]).
  So a retained or transferred connection carries the authority it was
  given at connection time to whoever holds it (INFERRED).
- **A process reference instead of a number.** Two things with different
  labels:
  - *presence.* The kernel's public socket header has two option
    constants, named for a peer pidfd and for passing a pidfd, at tag
    v6.5; neither is in the header at v6.4 (INSPECTED, [socket header at
    v6.5][sock-h-65], [at v6.4][sock-h-64]). The header gives names and
    numbers only;
  - *behaviour.* The released man page read does not describe them. What
    they do was read only in a documentation patch still under review,
    which says the first returns a pidfd for the process the
    peer-credentials option reports and the second attaches a pidfd to
    each message (RELAYED, [linux-man, 2026-10-21][linux-man-peerpidfd]).
    That a pidfd so obtained has no reuse race in its acquisition is
    INFERRED from that relayed description.
- **Beside a supervised launch.** A parent can open a pidfd for its own
  child by number. The page guarantees that the number has not been
  reused, even if the child has already ended, only if three conditions
  hold: the parent has not set the child-exit signal to be ignored; it
  did not ask for children not to become zombies when it set that
  signal's handling; and the ended child was not already reaped elsewhere
  in the program. If any fails, the page says the pidfd should be taken
  at creation instead (INSPECTED, [pidfd_open(2)][pidfd-open]). Under
  those conditions both routes give the daemon, or a launcher, a
  reference to one process at registration (INFERRED).

What none of this binds. A peer credential or a pidfd names a process at
registration. A filesystem request still arrives with a uid, a gid and a
pid number. Matching that number to a registered process is the lookup of
§2.2: the number may be a thread id, may be expressed in another pid
namespace, and may belong to a process that has exited since. A pidfd
held from registration can tell the daemon that its process has exited;
it cannot tell it which process sent a queued request (INFERRED).

### 2.10 Side by side

Every cell restates a labelled claim above; the label is in the
subsection.

| Mechanism | Reaches the daemon | A process of the uid can leave it | Can be forced onto, or entered by, another process of the uid | Races and reuse | Needs |
|---|---|---|---|---|---|
| Header uid, gid, pid | Fields in every header; not filled, zero or invalid on some requests; how often they name a caller is unverified | Not applicable: one uid | Not applicable | pid reuse; thread ids; zero values | Any FUSE |
| Header extensions | A security context (by inference, the label for the object being created) and one group, on creates only | — | — | — | Flags offered by the kernel: v5.17, v6.3 |
| `/proc` by pid | By lookup; general guidance documented, per-file rules for another uid open | Can hide (not dumpable; `hidepid` host-wide) | — | Exit and reuse before the first open; a held descriptor or pidfd is safe afterwards | pidfd: Linux 5.3; per thread: 6.9 |
| Session keyring | No lookup by pid exists; the request-key upcall names the caller's keyrings on the control path only | Yes: a process can replace its own | Joining: a named one by search permission; an unnamed one not by name. Parent's: under conditions. Separate from joining, and not making the caller a member: operating on the keyring or a key in it by serial number, as far as each operation's check on that object's own mask, write permission on the destination keyring for a link, and security policy allow; masks and policy unverified | Destroyed with last process; serial unique only for the key's lifetime | Linux 2.6.10 |
| POSIX session | By `/proc` or `getsid` | Yes, unless a process-group leader; a leader only through a child | No call to join | The id is a pid | POSIX |
| Audit session id | By `/proc`; access rule open | No write interface documented; indirect change through the login uid unverified | No write interface documented | 32-bit serial; wrap, and inheritance by children, undocumented | Auditing in the kernel and PAM |
| logind session scope / cgroup | By `/proc`; by logind's bus call, which takes a pid; or by libsystemd's calls, which take a pid, a pidfd or a connected socket (the socket form not for authorisation); cgroup namespaces change the view | A new command can be launched outside it (INFERRED, §2.6); moving a running process depends on file permissions, unmeasured | By write access to the destination and the common ancestor: unmeasured for session scopes | Scope can outlive the login; user services are outside (INFERRED, §2.6); threads can differ in a threaded subtree | cgroup v2 (4.5); systemd |
| Connection per namespace | By which connection the request arrives on | By entering or making another namespace | Three separate checks (§2.7). Entry: permitted by the capability rules for a namespace the account made, to a process in the parent user namespace whose effective uid owns it; the joiner must be single-threaded and share no filesystem attributes. Without entry: the `/proc/<pid>/root` link, under a ptrace read check on the follower's filesystem ids against all three of the target's uids and gids, the target's dumpability, a capability comparison within one user namespace, and any security module; the ptrace capability in the target's user namespace passes all but the other modules. Use of the FUSE path so reached: FUSE's own rule. With `allow_other`, the ordinary gate admits from the mount's user namespace or a descendant and refuses from an ancestor or a sibling, by the page's wording; a module option documented on the same page gives the super-user's processes access regardless. Without `allow_other`, the owner test's outcome across user namespaces is unverified | Header ids may read zero; a copied or bound view is the same connection | User namespaces 3.8, and no distribution restriction; FUSE there 4.18 (one source) |
| Group list | No (one group on creates) | By `setgroups`, with privilege | Needs privilege | — | — |
| Security-module label | By `/proc` only. The create-time extension carries a label, inferred to be the new object's (INFERRED, §2.1); relation to the caller's unverified | Only as policy allows | Only as policy allows | Not gathered | An enforcing module; tier-1 defaults not gathered |
| Peer credentials, pidfd of the peer | On a connection the process opens, not on a filesystem request | Not applicable | The socket can be passed on | Credentials: a snapshot at connect, listen or socket-pair creation, not naming a later holder of the socket. Peer pidfd: refers to the process those credentials report, so the same snapshot (RELAYED); that acquiring it has no pid-reuse race is INFERRED from that description (§2.9) | Peer pidfd: constants in the header from v6.5 |

### 2.11 Version floors gathered

INSPECTED at the pages cited above unless marked. keyctl 2.6.10; session
keyring to parent 2.6.32; mount namespaces 2.4.19; pid namespaces 2.6.24
([clone(2)][clone]); unprivileged user namespaces 3.8; `hidepid` 3.3;
cgroup v2 4.5; cgroup namespaces 4.6; pidfd signalling 5.1; `pidfd_open`
5.3; per-thread pidfd 6.9; `systemd-run --scope` systemd 206; libsystemd's
lookups by pidfd, systemd 253; credentials on socket messages 2.2; the
peer-pidfd socket options, first in the public header at v6.5. FUSE in a
user namespace: 4.18, one project man page.

FUSE features, by the first release tag whose header has them, with the
protocol minor that header declares. The two are recorded separately
because they do not move together (§2.1):

| Feature | First tag with it | Minor declared there | Tag before, and its minor |
|---|---|---|---|
| Security-context flag | v5.17 | 7.36 | v5.16, 7.35 |
| Supplementary-group flag; extension length field | v6.3 | 7.38 | v6.2, also 7.38, has neither |
| Idmapped-mount flag | v6.12 | 7.41 | v6.11, 7.40 |

Each pair of tags is two consecutive releases. The tier-1 Linux rows are
ADR 0004's L37; which kernel and systemd each ships was not gathered. A
distribution's own limits, such as Ubuntu 24.04's on unprivileged user
namespaces (§2.7), are separate from these floors.

### 2.12 The DF1 gathering (2026-11-30)

The criteria's DF1 asks whether the operating system documents the
guarantees its race and reuse arguments need. This subsection records
a gathering made for it, question by question, with the criteria's
open point for each. It adds facts. It changes no label in §2.1 to
§2.11.

**Method and limits.**

- Two families gathered on 2026-11-30, each without the other's
  output: Zhipu GLM 5.4 (A) and DeepSeek (B). Neither wrote this note.
- Each fetched pages only from man7.org, docs.kernel.org, kernel.org's
  `/doc` tree and the systemd manual pages on freedesktop.org (with
  systemd.io allowed). Neither used web search, followed a link to
  another host, or read source code. Each quoted the page's words with
  its URL.
- Versions: Linux man-pages 6.19 (2026-02-08); the kernel pages as
  rendered for 7.4-rc5; the systemd pages under the banner "systemd
  262" (A, at the unversioned path) or at `latest` (B). The links below
  are to `latest`.
- The FUSE overview is at `filesystems/fuse/fuse.html`; the path first
  given to the gatherers, `filesystems/fuse.html`, returned 404 (A).
- A labelled its fifth and sixth answers with the wrong open-point
  numbers. Their content follows the questions as asked, and they are
  filed here by content.
- A third family, Anthropic Claude, merged the two with no web access,
  marked its own inferences, and wrote this subsection from the two
  gatherings and the merge.
- The controller then fetched, from the same hosts, the pages behind
  the deciding quotes, and compared the text after removing markup.
  Those facts are marked "checked" below. Every other quote was read by
  the gatherers only, through a summarising fetch tool; the caution at
  the top of this note applies to them.
- Neither gathering fetched the kernel keys page that §2.3 cites for
  the key serial, or the kernel ABI file that §2.5 cites for the audit
  session id.

Labels are this note's. INSPECTED: the page's words, as a gatherer
fetched them, quoted here. INFERRED: a conclusion. NOT VERIFIED:
looked for and not found; a page's silence has no words to quote, so
the gatherers' report is all that supports it ("both" or "A only" says
whose). "Checked" is not a label. It records, beside the label, that
the controller compared the quote at source, or looked there for the
missing text and did not find it. A checked absence is still NOT
VERIFIED, since the page's silence still has no words to quote; the
check is written beside that label (the peer-pidfd options, the
`/proc` page's other files). "Gatherer-only" marks a quote that a fix
round took from the gatherings' output and the controller did not
check; every quote not marked "checked" is in the same position.
Changed in fix round 1 on the DF1 record: statements that paraphrased
a page now quote it, from the gatherings' output, and statements of a
page's silence that were labelled INSPECTED are now NOT VERIFIED.
Changed in the minors fix on b6a0989: this paragraph let a checked
absence keep the label INSPECTED, against its own definition; a
checked absence is now NOT VERIFIED, with the check beside it, and the
pipe and `pidfd_open` statements that still lacked the page's words
now quote them.

**OP-5: a pid while a request is outstanding, and pid reuse.**

- An ended child not yet waited for is a zombie. The kernel keeps its
  "(PID, termination status, resource usage information)" until a wait
  (INSPECTED, [wait(2)][wait2]).
- For one's own child, `pidfd_open` guarantees the PID "will not have
  been recycled", under the three conditions quoted under G2 below
  (INSPECTED, [pidfd_open(2)][pidfd-open]).
- An open `/proc/<pid>` descriptor "does not prevent <pid> from being
  reused for some other process in the event that <pid> exits"
  (INSPECTED, [kernel /proc documentation][kdoc-proc]).
- Allocation. `pid_max` is "the value at which PIDs wrap around"
  (INSPECTED, [proc_sys_kernel(5)][proc-sys-kernel]). After the value
  in `ns_last_pid`, "the kernel will search for the lowest unallocated
  PID that is greater than this value" (INSPECTED,
  [pid_namespaces(7)][pid-ns]; both). The file "is writable by a process that has the CAP_SYS_ADMIN
  or (since Linux 5.9) CAP_CHECKPOINT_RESTORE capability inside the
  user namespace that owns the PID namespace", and this "makes it
  possible to determine the PID that is allocated to the next process
  that is created inside this PID namespace" (INSPECTED, same page; A
  quotes both, B the second). The page describes the search; it does
  not say which pid the next allocation yields while other processes
  are also allocating (INFERRED).
- FUSE. For a request not yet sent to the daemon, when the signal is
  fatal, "the request is dequeued and returns immediately" (INSPECTED,
  [kernel FUSE documentation][kdoc-fuse]; both). For one already sent,
  "an INTERRUPT request is queued", and the daemon "may ignore the
  INTERRUPT requests entirely" (INSPECTED, same page; A only).
- Not found (NOT VERIFIED): that a pid stays allocated while a request
  its process issued is outstanding; what an outstanding request becomes
  when its issuer exits; a documented way to force reuse of one given
  pid.
- Two separate rules, which an earlier text of this subsection ran
  together. The zombie rule keeps a dead process's pid until a wait
  collects it; the wait is its parent's, so the daemon has a say in it
  only for its own children. `pidfd_open`'s guarantee is narrower and
  conditional: for the caller's own child, under three conditions, the
  pid "will not have been recycled" by the time of the call. Neither
  holds a requester's pid for the daemon while a request is outstanding
  (INFERRED). No page read reconciles the `/proc` page's "in the event
  that <pid> exits" with the zombie rule (A).
- **Disagreement.** On the boundary of `pid_max`, B quotes
  proc_sys_kernel(5): "PIDs greater than this value are not
  allocated". A quotes the [kernel sysctl page][kdoc-sysctl-kernel]:
  "PIDs of value pid_max or larger are not allocated". The man page also
  calls the value "one greater than the maximum PID". A test that
  relies on the boundary must read it again first.

**OP-6: a peer process reference on a Unix socket.**

- The peer credentials "are those that were in effect at the time of
  the call to connect(2), listen(2), or socketpair(2)" (INSPECTED,
  checked, [unix(7)][unix7]).
- The peer-pidfd option, the pass-pidfd option and the pidfd control
  message appear in neither unix(7) nor [socket(7)][socket7] of
  man-pages 6.19 (NOT VERIFIED; both). The controller looked for the
  three names in both pages at source and found none (checked); the
  check does not make the absence a quote. No allowed page gave a kernel
  version for them, or for the peer-credentials option (NOT VERIFIED).
  On credentials sent with messages: "SCM_CREDENTIALS and the abstract
  namespace were introduced with Linux 2.2" (INSPECTED, unix(7); both),
  and "SO_PASSCRED is new in Linux 2.2" (INSPECTED, socket(7); both).
- libsystemd's pidfd forms "are not subject to recycle race conditions
  as the process is pinned by the file descriptor during the whole
  duration of the invocation"; they "were added in version 253"
  (INSPECTED, checked, [sd_pid_get_session(3)][sd-pid]). "Checked"
  covers these two quotes only.
- The [logind bus interface][logind-bus] page:
  "PrepareForShutdownWithMetadata() and CreateSessionWithPIDFD() were
  added in version 255" (A; B quotes the sentence from
  `CreateSessionWithPIDFD()` on), and "LeaderPIDFDId was added in
  version 258" (both) (INSPECTED; not checked by the controller).
- [sd_session_is_active(3)][sd-session-active] has no pidfd form (NOT
  VERIFIED: both report none on the page).
- So released documentation still describes no peer pidfd. §2.9's
  relayed description is still the only one (INFERRED).

**OP-8: reuse of a cgroup or a namespace identity.**

- Removal. "To remove a cgroup, it must first have no child cgroups
  and contain no (nonzombie) processes" (INSPECTED,
  [cgroups(7)][cgroups7]; both). "A cgroup which doesn't have any
  children or live processes can be destroyed by removing the
  directory", and one "associated only with zombie processes is
  considered empty and can be removed" (INSPECTED, [kernel cgroup v2
  documentation][kdoc-cgroup]; both).
- The dying state. "A cgroup becomes dying after being deleted by a
  user" (both); it "will remain in dying state for some time undefined
  time" "before being completely destroyed" (B's two fragments, the
  page's wording; A joins the same words and calls its join
  approximate); and "A process can't enter a dying cgroup under any
  circumstances, a dying cgroup can't revive" (both) (INSPECTED, kernel
  cgroup v2 documentation).
- No page read documents a cgroup's inode number or id, its
  uniqueness, or whether a new cgroup may be made at a removed one's
  path (NOT VERIFIED).
- Identity and lifetime, on [namespaces(7)][namespaces]: "If two
  processes are in the same namespace, then the device IDs and inode
  numbers of their /proc/pid/ns/xxx symbolic links will be the same"
  (A; B quotes the clause from "the device IDs" on). Of a descriptor
  opened on such a link: "As long as this file descriptor remains open,
  the namespace will remain alive" (both). Bind mounting such a file
  "keeps the corresponding namespace of the process specified by pid
  alive even if all processes currently in the namespace terminate" (A
  only) (INSPECTED).
- [ioctl_ns(2)][ioctl-ns], of the descriptor its operations return: the
  "st_dev (resident device) and st_ino (inode number) fields together
  identify the owning/parent namespace" (INSPECTED; both).
- Neither page says the pair is unique, or is not reused after the
  namespace is gone (NOT VERIFIED; both).
- "Same namespace, same numbers" is stated; the converse is not
  (INFERRED).
- **Disagreement.** B quotes the dying-state sentences from cgroups(7)
  as well; A found no such text there. Both found them in the kernel
  cgroup v2 documentation, which is the citation above.

**OP-21: a grouping as of `connect`.**

- The peer credentials are documented as those in effect at
  `connect`, `listen` or `socketpair` (checked; OP-6, above). That is
  the one connect-time statement found. For a peer's cgroup, session
  or namespace, no page read documents a way to know it as of
  `connect` (NOT VERIFIED; both). This is a search's result on the
  pages read, not a statement that no such way exists. Changed in fix
  round 1 on the DF1 record: the earlier text said only the
  credentials are fixed at `connect`.
- libsystemd's socket forms read from `/proc`, "and hence are not
  suitable for authorization purposes, as they are subject to races"
  (INSPECTED, [sd_pid_get_session(3)][sd-pid]). `/proc/<pid>/cgroup`
  describes the cgroups "to which the process with the corresponding
  PID belongs" (INSPECTED, cgroups(7)).
- [setns(2)][setns] lets a thread "move into different namespaces"; a
  process's pid namespace membership "never changes" (INSPECTED,
  setns(2) and namespaces(7); A only).

**OP-25: requests outstanding at FUSE teardown.**

- "The connection exists until either the daemon dies, or the
  filesystem is umounted." A lazy unmount does not break it; it then
  lasts "until the last reference to the filesystem is released"
  (INSPECTED, [kernel FUSE documentation][kdoc-fuse]).
- Writing the control filesystem's `abort` file "will abort the
  filesystem connection. This means that all waiting requests will be
  aborted an error returned for all aborted and new requests"
  (INSPECTED, checked, same page; the wording is the page's). The same
  page's `waiting` file counts requests "waiting to be transferred to
  userspace or being processed by the filesystem daemon" (INSPECTED;
  A only).
- A forced unmount works "only if filesystem is still attached". The
  `abort` file "always works" (INSPECTED, same page).
- `ENODEV` is "Returned from read(2) and write(2) if the FUSE
  filesystem was unmounted", and "a file descriptor is associated with
  a unique FUSE filesystem" (INSPECTED, checked, [fuse(4)][fuse4]).
  The page names unmounting as the condition for `ENODEV`. It does not
  say that `ENODEV` comes only then, or what the read returns after any
  other teardown; those stay unknown (below).
- A lazy unmount completes "when the mount ceases to be busy". A forced
  one asks the filesystem "to abort pending requests", and the page
  lists "fuse (since Linux 2.6.16)" among the filesystems that support
  it (INSPECTED, [umount(2)][umount2]; the second quote A only).
- Not found (NOT VERIFIED): what the daemon's read returns after an
  abort, or after a teardown with no unmount; which error a requester
  gets for an aborted request; what becomes of a request the daemon
  holds and has not answered.
- The `abort` sentence does not say whether its "waiting requests" has
  the `waiting` file's sense, which includes requests the daemon is
  processing (INFERRED).

**OP-26: one read, or a snapshot.**

- Reading a process's `maps` or `smaps` "is inherently racy
  (consistent output can be achieved only in the single read call)"
  (INSPECTED, checked, [kernel /proc documentation][kdoc-proc]). The
  sentence is about those two files only. It makes a single read a
  condition for consistent output of them; it does not say that a
  single read of them, or of any other file, is consistent (INFERRED).
  Changed in fix round 1 on the DF1 record: the criteria had read it
  as single-read consistency.
- That page has no statement on consistency for `status`, `stat`,
  `cgroup`, `sessionid` or `loginuid` (NOT VERIFIED; both for the first
  three, A only for the last two; checked by the controller for all
  five). The man pages for
  `status`, `stat` and `cgroup` have none either (NOT VERIFIED; both).
- man7.org has no page for `sessionid` or `loginuid` (404; both).
- Not found (NOT VERIFIED): a way to read several facts about a
  process as of one instant, or to detect that one changed between
  reads. No page read says the start time can serve to detect it.
- [pidfd_open(2)][pidfd-open]: "When the task that it referred to
  terminates and becomes a zombie, these interfaces indicate the file
  descriptor as readable (EPOLLIN)", and "When the task is reaped,
  these interfaces produce a hangup event (EPOLLHUP)" (INSPECTED; A
  only).
- The kernel cgroup v2 documentation, of the `populated` value in
  `cgroup.events`: "poll and [id]notify events are triggered when the
  value changes" (INSPECTED; A only, in A's rendering).
- These detect an exit, or a change in the cgroup's own state. They do
  not detect a change of one process's grouping (INFERRED).

**OP-29: who reads a reply, and who wrote a frame.**

- Stream sockets "do not preserve record boundaries"; on a
  sequenced-packet socket "a consumer is required to read an entire
  packet with each input system call" (INSPECTED, [socket(2)][socket2]).
  In the Unix domain the sequenced-packet type, since Linux 2.6.4,
  "preserves message boundaries" (INSPECTED, [unix(7)][unix7]).
- Passing a descriptor "is equivalent to duplicating (dup(2)) a file
  descriptor into the file descriptor table of another process"
  (INSPECTED, unix(7)).
- [send(2)][send2]: "If the message is too long to pass atomically
  through the underlying protocol, the error EMSGSIZE is returned, and
  the message is not transmitted"; `EMSGSIZE` is listed for when "The
  socket type requires that message be sent atomically, and the size of
  the message to be sent made this impossible" (INSPECTED; both;
  gatherer-only).
- [pipe(7)][pipe7]: "POSIX.1 says that writes of less than PIPE_BUF
  bytes must be atomic" (A; B quotes it from "writes" on), and "On
  Linux, PIPE_BUF is 4096 bytes" (both) (INSPECTED; gatherer-only). The
  page is about pipes; that its rule does not reach sockets is a
  reading of its subject, not a sentence on it (INFERRED). socket(7)
  says nothing on any of this (NOT VERIFIED; both).
- Not found (NOT VERIFIED): a guarantee that only one holder of a
  connected socket reads what the server writes, or that one process
  wrote every byte of a frame.
- Record boundaries bear on whether a frame is whole, not on who sent
  it (INFERRED).

**The criteria's G facts (section 10.1 there).**

- **G1.** "a PID file descriptor is a stable reference to a specific
  process" (INSPECTED, [pidfd_send_signal(2)][pidfd-signal]; both).
  pidfd_open(2) alone states protection from reuse only for one's own
  child. A called G1 supported and B partly supported; they differ on
  which page carries it, not on the text.
- **G2.** "Note, however, that this is guaranteed only if the following
  conditions hold true:" (A), followed by the three conditions: "the
  disposition of SIGCHLD has not been explicitly set to SIG_IGN (see
  sigaction(2));" "the SA_NOCLDWAIT flag was not specified while
  establishing a handler for SIGCHLD or while setting the disposition of
  that signal to SIG_DFL (see sigaction(2)); and" "the zombie process
  was not reaped elsewhere in the program (e.g., either by an
  asynchronously executed signal handler or by wait(2) or similar in
  another thread)." (A; B quotes the opening words of each, up to
  "SIG_IGN", "not specified" and "elsewhere in the program")
  (INSPECTED, [pidfd_open(2)][pidfd-open]; gatherer-only; not checked
  by the controller). §2.9 gives the conditions in its own words.
  Changed in the minors fix on b6a0989: this line said both gatherings
  quote the conditions "word for word as §2.9 gives them"; §2.9
  paraphrases them, so they are quoted here.
- **G3.** On the kernel's `/proc` page, as §2.2 cites, and not on
  proc(5) or proc_pid(5). The page says such operations "usually fail
  with ESRCH" (INSPECTED; both).
- **G4.** The pidfd sentence (INSPECTED, checked). The socket forms'
  "not suitable for authorization purposes" (INSPECTED; both).
- **G5.** Its first sentence, the credentials' timing at `connect`,
  `listen` or `socketpair`: checked (OP-6, above). Its third sentence,
  that a connected socket can be passed to another process: both
  gatherings quote unix(7) on passing a descriptor (OP-29, above), and
  the controller did not check it. The check covers the first sentence
  only. Changed in fix round 1 on the DF1 record: this line said
  "Checked" for G5 as a whole.
- **G6.** Absent from the released man pages (NOT VERIFIED; both;
  checked by the controller, OP-6 above).
  The header, which §2.9 cites for the constants, was outside the
  allowed hosts.
- **G7.** The lifetime sentences (INSPECTED; both). A found no lifetime
  sentence in fuse(4); B cited its `ENODEV` line for it. fuse(4)'s
  "unique FUSE filesystem" bears on whether a copied view is the same
  connection, but does not state it (INFERRED).
- **G8.** "Session IDs are unique on the local machine and are never
  reused as long as the machine is online" (INSPECTED, checked,
  [sd-login(3)][sd-login]). "Each ID will be assigned only once during
  machine uptime" (INSPECTED, [pam_systemd(8)][pam-systemd]; both; not
  checked by the controller). The bus interface page says neither (NOT
  VERIFIED; A). "If auditing is available and an audit session ID is
  already set for a session, then this ID is reused as the session ID"
  (INSPECTED, [systemd-logind.service(8)][logind]; both; not checked by
  the controller). Then the no-reuse statement is systemd's own, and
  rests on no documented property of the audit counter (INFERRED). The
  controller's check covers the sd-login(3) sentence only.
- **G9.** keyrings(7) calls the serial "a unique integer handle"
  (INSPECTED, [keyrings(7)][keyrings]; both), and says nothing of its
  lifetime or reuse (NOT VERIFIED; both). §2.3's bound, unique "for the lifetime of that key", is cited
  to the kernel keys page, which no gatherer fetched; it rests on the
  author's reading only. A session's id is the pid of the process that
  called `setsid` (INSPECTED, [credentials(7)][credentials7]; both). No
  page fetched documents the audit session id's width, assignment,
  uniqueness or lifetime (NOT VERIFIED); §2.5's statement rests on the
  author's reading of the ABI file only.
- **G10.** On cgroups(7): the cgroup file describes the groups "to
  which the process with the corresponding PID belongs"; "Within a
  hierarchy, a process can be a member of exactly one cgroup"; and
  "Writing a process's PID to a cgroup.procs file automatically removes
  it from the cgroup of which it was previously a member" (INSPECTED;
  both). No page says "current" (NOT VERIFIED; A). G10 stays
  INFERRED.

**What the gathering settles.** No quote above gives a guarantee that
completes any argument the criteria's DF1 lists (INFERRED, from the
quotes and the controller's checks).

## 3. Login-integration routes (P10)

P10 of #275 names four kinds of route. The dossier gathered the system
facts each rests on, and a later gathering added `pam_exec`'s page, the
PAM module interface and the advisories it could find.

### 3.1 What the login paths offer

- **PAM session modules are where logins are set up.** sshd runs PAM
  account and session modules for every authentication type when `UsePAM`
  is on; it is off by default in the portable release (INSPECTED,
  [sshd_config(5)][sshd-config]). `sudo` opens a PAM session and sets
  credentials for the target user by default (INSPECTED, [sudoers
  manual][sudoers]). `su` uses PAM for authentication, account and session
  (INSPECTED, [su(1)][su]). Those pages document no hook outside PAM that
  another program could attach a session's credential step to (INFERRED).
  One of them does document a token step built into the login program
  itself: sshd has an option, off by default, to try to get an AFS token
  before it touches the user's home directory when AFS is active and the
  user has a Kerberos ticket (INSPECTED, [sshd_config(5)][sshd-config]).
- **The modules already in a typical session stack** each make one of
  §2's groupings: `pam_keyinit` (session keyring), `pam_loginuid` (audit
  login uid), `pam_systemd` (logind session and scope) (INSPECTED,
  [pam_keyinit(8)][pam-keyinit]; [pam_loginuid(8)][pam-loginuid];
  [pam_systemd(8)][pam-systemd]). `pam_keyinit`'s page is not consistent
  about its types: its description says it provides an auth component,
  limited to `pam_setcred`, as well as a session one, and its module-types
  section says only session.
- **`su` and `sudo` are treated differently by those modules.**
  `pam_keyinit`'s page says it should generally not be invoked by programs
  like `su`; it does not name `sudo`. `pam_loginuid`'s says not to use it
  for applications like `sudo` or `su`. `su`'s own page says that on
  systemd hosts `su` does not create a real session from PAM's point of
  view (INSPECTED, same pages; [su(1)][su]).
- **Which process runs a session module, and as whom.** A PAM module is
  the PAM library loads for the application, as the configuration file
  directs; the application that opens a session should be sufficiently
  privileged (INSPECTED, [pam_open_session(3)][pam-open-session];
  [Linux-PAM administrators' guide, overview][pam-sag]). That a session module
  therefore runs inside the login program, with its privilege, is
  INFERRED. Whether the program has already changed to the user at that
  point is not stated by the man pages and differs by program: a 2020
  post says `sudo`, sshd and cron make all PAM calls in the parent and
  fork the user's process as a child, and that systemd's own PAM support
  does the reverse; a 2006 post describes an sshd of that time opening
  the session in different processes for root and other users (RELAYED,
  [systemd-devel, 2020-10-16][sd-devel-2020]; [openssh-unix-dev,
  2006-04-27][openssh-2006]).
- **Environment does not survive.** `sudo` resets the environment to a
  short list by default; `su --login` clears it; user services get the
  user manager's environment, not the login shell's (INSPECTED, [sudoers
  manual][sudoers]; [su(1)][su]; [environment.d(5)][environment-d]). sshd
  accepts client environment only where configured (INSPECTED,
  [sshd_config(5)][sshd-config]). A variable is in any case an assertion
  by the process (C40 point 2).
- **Kerberos credentials at login.** sshd can receive delegated
  credentials and destroys the user's cache at logout by default
  (INSPECTED, [sshd_config(5)][sshd-config]; [ssh(1)][ssh]). Where it puts
  the cache is not documented there (NOT VERIFIED). One site says that
  with its ssh setup a login by public key gets no Kerberos ticket and no
  AFS token (INSPECTED for that site, [Edinburgh Informatics][edinburgh]).
  What a key-based login brings under another ssh configuration was not
  gathered (NOT VERIFIED).

### 3.2 The four routes, with what was gathered

| Route | Facts gathered | Not gathered |
|---|---|---|
| IronAFS's program run by `pam_exec` | O36 point 3 already documents this route for sites (INSPECTED, ADR 0004). The module's documented behaviour is listed under this table | No time limit on the command is documented on the page read; the command's group ids; how its exit status maps to a PAM result beyond "failed" (NOT VERIFIED) |
| A small PAM module in Rust, handing the session to an unprivileged agent | A PAM module is code loaded into the login program (sshd, `sudo`, `su`, the display manager) (§3.1). O36 point 3 is a Working decision that says no PAM module is written, because it would need C and `unsafe`; a new module would be a reconsideration of that decision, which is the ADR process's to make and not this note's. #275 states the research claim that a Rust module still needs `unsafe` at the PAM interface; nothing gathered confirms or refutes it (NOT VERIFIED) | Advisories for PAM modules of this kind beyond the two under this table; the dump state of the hosting process (#275's F17) |
| Following logind's session events from a per-user service, no code in the login path | logind signals when a user or session appears and ends, and documents lingering (INSPECTED, ADR 0004 C41 "Why", citing logind's bus interface). Where `pam_systemd` registers the session, its scope and leader exist once the module has run; one session class skips registration, and then no scope is made (INSPECTED, [pam_systemd(8)][pam-systemd]). The per-user service is in the user manager, outside every session scope (INFERRED, §2.6). Some session classes start no user manager, and one registers no session, so on those the listener may not be running or may be told nothing (INSPECTED, [pam_systemd(8)][pam-systemd]; the consequence INFERRED). Lookups are in §2.6: logind's bus interface offers the session of a pid; the pidfd and socket-peer forms are libsystemd calls, not bus calls, and the socket form is documented as not for authorisation | Whether an unprivileged listener learns of a session before that session's first process can touch `/afs`: INFERRED that it does not, since nothing blocks the login on a listener. NOT VERIFIED. This is #275's F1 |
| Batch schedulers' own hooks | §3.4 | — |

**`pam_exec`, as documented** (INSPECTED, [pam_exec(8)][pam-exec], unless
marked):

- it runs an external command, for any module type; a call to set
  credentials does not run it;
- **identity.** By default the command runs with the real uid of the
  calling process; with `seteuid`, with its effective uid. Which uid that
  is depends on the program that invoked PAM and on where in its run the
  module is called, which §3.1 leaves open program by program: root where
  the caller's real uid is root, the user where the caller has already
  changed to the user (INFERRED). C42 requires that `aklog` run as the
  user. Whether a command started this way does is therefore not answered
  by the page; it depends on the invoker;
- **what it is given.** The PAM environment list, plus the remote host,
  remote user, service, terminal, user name and module type as variables.
  The page warns that the user can have control over the environment. The
  user name is the name PAM was asked about. It is an assertion passed in
  a variable, not the operating system's attestation of a caller, so by
  itself it does not meet C40 point 2 (INFERRED);
- **failure.** A failed command makes the module return a system error.
  What that does to the login is not the module's to say: the control
  field of its line in the stack decides whether a failure fails the
  stack, ends it at once or is ignored (INSPECTED,
  [pam.conf(5)][pam-conf]). So "the hook failed" and "the login failed"
  are different events, and the same hook can behave differently on two
  stacks (INFERRED);
- the command is a separate process. It does not change the login
  program's namespace or credentials (INFERRED). For the session keyring
  there is one documented exception: a child can replace its parent's
  session keyring under the conditions in §2.3, among them a
  single-threaded parent that is not set-id and matching ownership.
  Whether a `pam_exec` command meets them in a given login program was
  not checked (NOT VERIFIED).

**Advisories found** (INSPECTED): Ubuntu's notice for a session module
that cleaned the environment incorrectly while running its scripts, so
that in certain environments a local attacker could run code as root
([Ubuntu security notice USN-1237-1][usn-1237]; CVE-2011-3628); Linux-PAM
1.6.0 fixed a stack overflow in `pam_exec` on binary output from the
command ([Linux-PAM 1.6.0 release notes][pam-160]). A keyword search of
one vulnerability database for `pam_exec` returned nothing, which does not
show there is none (NOT VERIFIED).

Routes outside the four, for comparison:

- **`pam_namespace`**, a stock module that gives a session a private
  mount namespace (§2.7).
- **A token step built into the login program**, as sshd's option is
  (§3.1).

- **A wrapper the user runs**, as `pagsh`, `keyctl session`, `k5start` and
  `systemd-run --scope` are (§1.3, §2.6). No code in the login path; the
  scope starts where the user starts it (INFERRED).
- **A distribution's PAM profile mechanism** is how a packaged session
  module is switched on and off on Debian and Ubuntu (§5).

### 3.3 Failure behaviour of the existing module

`pam_afs_session` returns failure if the PAG cannot be made, and only
logs it if tokens cannot be had (INSPECTED,
[pam_afs_session(5)][pam-afs-man]). Whether the module's failure fails the
login depends on the control field of its line in the stack (INSPECTED,
[pam.conf(5)][pam-conf]); the module's own synopsis shows it as `required`
for sessions and `optional` for auth. That is the one documented precedent
for P10's question of what a login does when its scope cannot be made.
What a login does when a session module blocks was not gathered (NOT
VERIFIED).

### 3.4 Batch schedulers

There is no common pattern. Each row is what that scheduler's own pages
document; where a page is silent on PAGs or PAM, that is silence, not
evidence that neither is used.

| Scheduler | Hook, and what it runs as | Credential route documented | Label and source |
|---|---|---|---|
| Slurm | `Prolog` on the node as the daemon's user, normally root. `TaskProlog` as the job's user, and it can set variables for the task. Plugin hooks run in the job's user context just before the task starts, and one runs before privileges are dropped | None documented for AFS on the pages read (INFERRED from absence). A third-party helper forwards Kerberos credentials; one site's slides show `aklog` run on each node through a patched helper | INSPECTED, [Slurm prolog and epilog guide][slurm-prolog], [Slurm SPANK][slurm-spank], [Slurm related software][slurm-related]; one site's practice, [ENEA slides][enea] |
| HTCondor | The submit side stores the user's credential; a per-machine monitor refreshes it; the starter places a cache in the job's scratch directory. What the job is given differs by job universe (§1.4) | A Kerberos cache for some universes and an AFS token for all three groups described. Where the token is attached, and whether PAM or a PAG is involved, is not stated (NOT VERIFIED) | INSPECTED, [HTCondor manual][htcondor] |
| LSF | Either PAM limits with the job outside the PAM session, or a PAM session that the job's helper is started into | A PAG per job; `aklog` after each renewal | INSPECTED, [IBM Spectrum LSF, PAM configuration][lsf-pam], [IBM Spectrum LSF, AFS][lsf-afs] |
| Grid Engine | A configured command the job and its shepherd run inside | `pagsh` as that command; token set and extend commands | INSPECTED, [sge_conf(5)][sge-conf] |
| PBS Professional | Two things. Legacy prologue and epilogue scripts run as root and are not part of the job's session. Hooks run as the administrator by default, or as the job's owner when set to; running as the owner can be set only for the prologue, epilogue and pre-termination hook events on the execution host, and several other events state that they run as the administrator. A hook has an alarm, a time limit. What a failed hook does to the job differs by event: if a prologue hook raises an unhandled error or hits its alarm, the job is killed and requeued; for a pre-termination hook the job continues to run; for an epilogue hook the job exits on that node and the server deletes it | No AFS credential route found | INSPECTED, [PBS Professional Administrator's Guide][pbs-admin], [PBS Professional Hooks Guide 2022.1][pbs-hooks] |

- A scheduler's job is already a kernel grouping on most systems: a cgroup
  the scheduler made, a session, sometimes a PAM session (INFERRED from
  the rows above and §2.6).
- At one Slurm site the token step had to run where the job's processes
  could use the result, and the scheduler's own step daemon needed the
  token too, for output files (INSPECTED for that site, [ENEA
  slides][enea]; RELAYED, [Auks issue 15][auks-15]).
- Hooks that run as root are privileged code per job (P13 of #275). A
  hook that runs under the job owner's uid is not thereby a member of the
  job: no page read says that such a hook shares the job's session,
  cgroup, keyring or PAG (NOT VERIFIED for each scheduler).

## 4. What other filesystems with per-user credentials do

| Filesystem | How a request is tied to a credential | Label and source |
|---|---|---|
| NFS with Kerberos (kernel client) | Per uid. A daemon finds the user's Kerberos cache by a file name built from the uid, in fixed directories. By default uid 0 uses the machine's credential; an option of the daemon makes uid 0 get a user credential instead. No per-session notion is documented | INSPECTED, [nfs(5)][nfs5], [rpc.gssd(8)][rpc-gssd] |
| CIFS `multiuser` (kernel client) | Per uid, on one mount. The upcall helper looks in the calling process's environment for the Kerberos cache location, never for uid 0. NTLM credentials are kept in the user's session keyring | INSPECTED, [mount.cifs(8)][mount-cifs], [cifs.upcall(8)][cifs-upcall], [cifscreds(1)][cifscreds] |
| Lustre with Kerberos (kernel client) | Per user, through a request-key upcall on each node | INSPECTED, [Lustre wiki][lustre]; that it is keyed by uid and not by session is INFERRED |
| CephFS | Per client key, not per local user | INSPECTED, [CephFS client authentication][ceph-auth] |
| EOS (FUSE) | What the user sees: a tool binds "the current linux session" to one credential file, and the page says one user can so use several identities. A process whose session is not bound to a valid credential file is refused, or mapped to `nobody` where so configured. The tool checks only that the file exists and has owner-only permissions; the mount does the authentication. Binding a bound session replaces its binding. A user can show and remove bindings for the current session or for all of the user's sessions, so one session of a user can unbind another | INSPECTED, [EOS FUSE client documentation][eos-fuse], [EOS fusex README][eos-readme]. What "session" is in kernel terms, and how the daemon finds a caller's binding (by pid or otherwise), is NOT VERIFIED: the page does not say, and the papers that describe it could not be read |
| CernVM-FS (FUSE) | The daemon passes the caller's uid, gid and pid to a helper process, which returns a decision and may return a credential. Decisions are cached for the session that contains the calling pid | INSPECTED, [CernVM-FS client plug-ins][cvmfs] |
| XRootD's FUSE client | One identity for the mount by default; per-caller identity only with a shared-key scheme | INSPECTED, [xrootdfs(1)][xrootdfs] |
| sshfs, rclone mount (FUSE) | One identity for the whole mount | INSPECTED, [sshfs(1)][sshfs]. For rclone INFERRED: its page has an option to let other users in and nothing about per-caller credentials, [rclone mount][rclone] |
| OpenAFS's and AuriStorFS's FUSE variants | Each client's own man page describes an experimental variant of its start-up program that runs a FUSE-based cache manager; OpenAFS's says it needs a build-time switch. The pages say nothing about PAGs there | INSPECTED, [OpenAFS afsd(8)][afsd], [AuriStorFS afsd(8)][yfs-afsd]; NOT VERIFIED for PAG handling |

What this shows (INFERRED):

- the kernel clients in the table that want per-user credentials stop at
  the uid, or use the request-key upcall. A FUSE daemon cannot trigger
  that upcall for a filesystem request; a process can trigger it for
  itself, which is a registration route and not a per-request one (§2.3);
- of the FUSE filesystems in the table, two go below the uid. CernVM-FS
  documents how: the daemon hands the caller's pid to a helper and caches
  the answer for the session that contains it. EOS documents a per-session
  binding from the user's side only; its mechanism is not established
  here, so it is not counted as a second instance of lookup by pid.
  Neither page claims to resist a hostile process of the same uid, and
  EOS's lets one session of a user unbind another;
- reading the caller's environment for a credential location is done by
  one kernel helper and avoided for root. C40 point 5 already rules that
  the daemon never reads a user's credential cache;
- three of the FUSE filesystems in the table (XRootD's by default, sshfs,
  rclone) use one identity per mount. This is a statement about the
  filesystems and versions read, not about FUSE filesystems in general.

Kerberos caches, for the "which credentials does a scope hold" half of the
question (P11 of #275): the cache is chosen by an environment variable,
then by configuration, then by a built-in default; cache types include
per-uid files, kernel keyrings (including a per-session form) and a daemon
that checks its client's uid (INSPECTED, [MIT Kerberos, credential
cache][mit-ccache]; [sssd-kcm(8)][sssd-kcm]). The administrator's-identity
procedures in §1.4 all set a private cache location for the second
identity (INSPECTED, [OpenDev][opendev]).

## 5. How sites switch such features on today

**How PAGs are switched on today.**

- No client-wide or per-host switch for PAGs was found in OpenAFS's
  documentation. PAGs are made where a login, shell or job gets its
  credentials: the PAM module, `pagsh`, a scheduler's setting (NOT VERIFIED
  as a negative; INSPECTED for each control, [Administration
  Guide][adminguide-pag]; [pam_afs_session(5)][pam-afs-man]; RELAYED,
  [openafs-info, 2023-06-07][altman-2023]).
- The PAM module's options can be set as PAM arguments or in the host's
  Kerberos configuration, and an option enabled there cannot be turned off
  from PAM (INSPECTED, [pam_afs_session(5)][pam-afs-man]).
- On Debian and Ubuntu a package ships a PAM profile, and the
  administrator enables or disables it by name with the distribution's
  tool; the AFS session module ships one (INSPECTED,
  [pam-auth-update(8)][pam-auth-update]; [Debian file list,
  libpam-afs-session][deb-pam-afs]). That this is the site's on/off switch
  there is INFERRED.
- OpenAFS's quick-start guide names the PAM files to edit on Red Hat and
  on Debian-derived systems (INSPECTED, [OpenAFS Quick
  Start][quickstart]). The page predates current releases.
- Scheduler switches are per cluster: one setting in LSF, one command path
  in Grid Engine, a feature macro in HTCondor (INSPECTED, [IBM Spectrum
  LSF][lsf-afs]; [sge_conf(5)][sge-conf]; [HTCondor manual][htcondor]).
- A published site guide installs the client and has users authenticate
  by hand with the Kerberos and token commands; its recipe has no PAG step
  and no PAM step (INSPECTED, [CERN ABP computing guide][cern-abp]). A
  step missing from a recipe does not show what the host does: whether
  those hosts use a PAG or PAM is NOT VERIFIED.

**What the host already configures.**

- FUSE policy is host configuration: whether users may pass `allow_other`,
  and how many mounts a user may make, 1000 by default (INSPECTED,
  [mount.fuse3(8)][mount-fuse3]).
- systemd offers templated units (one instance per name) and socket units
  that start an instance per connection (INSPECTED,
  [systemd.unit(5)][systemd-unit]; [systemd.socket(5)][systemd-socket]).
  One FUSE client documents a per-mount template unit (INSPECTED, [Ceph,
  mount using FUSE][ceph-fuse]). A gatherer reported that none of five
  filesystem packages on one Debian release ships a socket unit; the file
  lists are not cited here, so that is NOT VERIFIED.
- A user service cannot change its identity (INSPECTED,
  [systemd.exec(5)][systemd-exec]).

**Distribution shape.**

- The existing clients' packaging, where a page was read: on Debian, a
  unit, an init script and a configuration directory (INSPECTED, [Debian
  file list, openafs-client][deb-openafs]); on the RPM side, a unit, with the
  packages taken from a third-party repository (INSPECTED, [OpenAFS wiki,
  RPM installation][openafs-rpm]). That the Red Hat family's own
  repositories do not ship the client is INFERRED from the instruction to
  get it elsewhere. For SUSE only a command's man page was read, which
  says nothing about how the kernel module is packaged (NOT VERIFIED).
- Login integration on the Red Hat family, as two separate facts: the
  `pam_krb5` route to a PAG has no replacement in SSSD (§1.5); and
  Fedora's catalogue lists a `pam_afs_session` package (§1.5). Whether
  Red Hat Enterprise Linux or its rebuilds ship a PAM module that makes a
  PAG was not checked (NOT VERIFIED).

**What the pages show about how these are switched on.** Observations
only; what an IronAFS feature should require is for the criteria document.

- The PAG controls found are per entry point (a PAM service, a wrapper, a
  scheduler setting), and no per-host switch was found (above). #275's P14
  asks for a per-host administrator policy. How a per-host policy and
  per-entry-point enabling would relate is an open question for the
  criteria; the pages read neither require nor exclude any arrangement.
- Where login integration is a PAM entry on Debian and Ubuntu, sites
  enable and disable it with the distribution's own tool (above). What
  that tool does to an administrator's choice on a package upgrade was not
  gathered (NOT VERIFIED).
- A maintainer reports that a graphical login's user manager is outside
  the login's own keyring (§1.5, RELAYED). That is the one login path for
  which a limit of this kind was found reported.
- In the published procedures found, an administrator's second identity
  is a deliberate act by the user (run a wrapper, authenticate, leave),
  and per-job credentials are set up by the scheduler (§1.4). No page
  found describes a site that scopes every login in order to get either;
  none says a site does not (NOT VERIFIED either way).

## 6. The macOS finding

- FSKit's context for an operation has four properties: real and
  effective user id, real and effective group id. Its page shows no process
  id, session id or audit token (INSPECTED for the properties, [Apple,
  FSContext][apple-fscontext]; INFERRED for the absence, from the member
  list). ADR 0004's claim record agrees (DRV-025).
- The FSKit framework page says macOS 15.4; the FSContext page says macOS
  27.0 (INSPECTED, [Apple, FSKit][apple-fskit];
  [FSContext][apple-fscontext]). The [macOS options
  note](2026-11-19-macos-options.md) already records that the caller
  context arrives with macOS 27.
- Apple's audit session id is the value with login-session semantics: it
  is given at login, inherited, and generally does not change for a
  process's life, though an Apple engineer adds that it can (RELAYED,
  Apple Developer Forums, answers by Apple's support engineers, [thread
  769767][apple-769767]; [thread 849029][apple-849029]). The older
  security-session id now sits on it (RELAYED, [thread
  132875][apple-132875]).
- The same thread, all RELAYED ([thread 849029][apple-849029]):
  - audit tokens are said to have built-in protection against pid reuse,
    and the engineer advises using interfaces that take an audit token;
  - session ids are 32-bit and the system "tries to avoid" reusing them,
    with nothing said to prevent it outright;
  - security sessions are called more of an implementation detail than an
    interface, and the audit interface they belong to is deprecated;
  - a control-path route is proposed, for a graphical login session
    only: a `launchd` agent in that session learns its own audit session
    id and passes it to a controlling daemon, and the system ends the
    agent when the user logs out. The asker had limited the question to
    the local graphical login; the thread says nothing of this route for
    other kinds of login, such as ssh;
  - a participant then asks how the daemon could tell that agent from
    another process of the same uid running the same signed code. The
    thread has no answer to that.
- A listener on an XPC connection can read the connecting process's audit
  session id (INSPECTED, [Apple, auditSessionIdentifier][apple-asid], since
  macOS 10.8; read from the page's data file, since the page itself is
  drawn by script). That is a control-path fact: it applies to a process that
  connects to the daemon, not to a filesystem request (INFERRED).
- A process can put itself in a new security session, containing only
  itself; it cannot be done to another process (INSPECTED, [Apple,
  SessionCreate][apple-sessioncreate]). An XPC service gets its own session
  unless its property list says to join the caller's (INSPECTED for the
  key, [Apple, JoinExistingSession][apple-join]; RELAYED for the behaviour,
  [thread 695146][apple-695146]).
- No Apple page read documents creating or joining an audit session as
  such (NOT VERIFIED; Apple's man pages and system headers were outside
  the gatherer's allowed sources for this cluster).
- The PAM module of §1.5 defaults to `nopag` on macOS. Nothing broader
  about PAGs on macOS was gathered (§1.5).

So on macOS the operating system has a per-login marker, and the control
path could see it, but the filesystem path today cannot (INFERRED). The
control-path route has the same open question as on Linux: telling the
intended process from another of the same uid. #275
puts macOS out of scope for this reason; a route found later is an M4
follow-up there.

## 7. O48 point 4 beside C41 point 3: what the texts say

ADR 0004 O48 point 4 lists, as an acceptance case on every operating
system, "two AFS identities of one account, as two contexts (C18, point
2)". It does not say whether the two identities are held one after the
other or at once, nor whether they are in one cell.

What the other decisions establish (INSPECTED for each rule):

- C41 point 3: on Linux and macOS two logins of one account cannot hold
  different AFS identities "for the same cell"; the later token replaces
  the earlier. The rule is about one cell.
- C40 point 3: the cell and the AFS identity are part of a context's key.
  So identity A and identity B of one account are different contexts,
  whether they are in one cell or two.
- N36: identity is (namespace, issuer, name), and two names from
  different issuers never alias.
- C18 point 2: "two AFS identities of one account" are separate contexts,
  without the "where the operating system can tell them apart" qualifier
  it puts on two sessions; nothing private crosses contexts. C18 point 3
  keeps one exception, a handle its opener passed on.

What follows, and what does not (INFERRED):

- Across two cells, one account on Linux today can hold identity A in one
  cell and identity B in the other. Those are two contexts in use at the
  same time, under the rules as they stand.
- Within one cell and one uid, C41 point 3 means the two contexts exist
  one after the other on Linux today: installing B replaces A's token. A
  test of that order (A, then B, with no cache entry, grant or handle of
  A's reused under B) is one possible reading of the O48 case for that
  situation.
- The ADR text does not say which of these O48 point 4 means, or whether
  it means both. This note does not choose. The simultaneous case within
  one cell is what #275 asks about; the authoritative reading of O48
  belongs to the criteria document's trace or to the ADR process.

On the adversary: ADR 0004 O23, the threat model, is Firm and says that
changing who is in scope needs a superseding ADR. Its table has rows for
another local user and for a malicious local IPC client, and none for a
hostile process of the same account. So whether such a process is in
scope for this feature is not something a criteria document can settle
alone (INSPECTED for O23's rule and rows; the consequence INFERRED).

## Counter-evidence and open points

**Where the two gatherers disagree.** Both readings are kept above.

- An administrator's second identity as a site reliance: one found no
  site page and inferred it; the other found two sites that document it
  (§1.4).
- A service acting for several users: one found mailing-list posts; the
  other found nothing (§1.4).
- Whether keyrings hide keys within one uid: one says no, from the default
  permissions; the other says it depends on a mask it could not find
  (§2.3).
- Inheritance of the audit login uid: one cites a library man page; the
  other found only indirect evidence (§2.5).
- That `fusermount3` mounts into the caller's mount namespace: inferred by
  one, unverified by the other (§2.7).
- The group-list form of OpenAFS PAGs: one treats two slots as the
  documented form; the other found keyring statements too and marks the
  current default unverified. The release notes read since say keyring-only
  on sufficiently new kernels (§1.2).
- A Slurm site's guide: one gatherer read a page of that site that runs
  the Kerberos and token steps per job; the other read a later page of the
  same site that covers Kerberos for another filesystem and does not
  mention AFS (§1.4 cites the first).

**Where sources disagree.**

- The header's pid: process id or thread id (§2.1).
- FUSE in a user namespace: a project man page and the kernel's FUSE page
  against the man page's list that omits it (§2.7).
- The kernel's AFS page describes an old token tool and old ticket types;
  the `kafs-client` pages describe the current tools. The kernel text looks
  stale (INFERRED).
- The PAM module's page says a PAG limits tokens to its own processes;
  a 2005 maintainer's post describes a way a process on older systems
  could drop its PAG. They are about different things (who can get in,
  who can get out) and different platforms (§1.1, §1.3).
- `pam_keyinit`'s example says a per-login session keyring prevents keys
  leaking from one session of a user into another; the keyring permission
  model has a user set that applies to any process of the owning uid.
  These are about two things. The example is about inheritance: each
  login starts with its own session keyring, so a key added in one is not
  in the other's (INSPECTED, [pam_keyinit(8)][pam-keyinit]). Deliberate
  access from another session of the same uid is a separate question. It
  is governed by the permission masks of the key itself and of each
  keyring on the path by which it is searched for, by whether the caller
  possesses them, and by any security module's policy (INSPECTED,
  [keyrings(7)][keyrings]; [kernel keys documentation][kdoc-keys]); no
  single keyring's mask decides it. Those masks and policies were not
  gathered, so the manual's example is kept as it reads and the second
  question is NOT VERIFIED (§2.3).
- DES-022 says the header's ids are the caller's on every request;
  libfuse documents requests where they are not (§2.1).
- PAG clean-up: two hours after the tokens, at the last process's exit, at
  PAM session close. Three statements, possibly about three layers (§1.3).

**Evidence on "PAGs are a clear target to match", both ways.**

- Against: they are reported not to reach user services, and one
  module's login integration for them is deprecated (§1.5); two
  representations are documented, and the in-kernel client has a third
  arrangement that is not called a PAG (§1.2). That a PAG can be lost
  without the user meaning to is documented only for systems with a
  fixed-size group list,
  and its source says it does not apply on Linux (§1.3); for current
  Linux clients it is NOT VERIFIED.
- For: project and site documentation and a maintainer claim that a PAG
  limits tokens to its own processes and that a process cannot be moved
  into one (§1.1). The documented purposes are: root taking a uid;
  sessions of one uid sharing by accident; a daemon without its own PAG
  sharing a token with other processes of its uid; and no entry into an
  existing PAG.
- Open: what the same uid can do to a PAG member through debugging
  interfaces was not gathered for the existing clients (NOT VERIFIED;
  #275's F31). So this note does not say that PAGs confine a hostile
  process of the same account, and does not say that they fail to.
- Batch: LSF and Grid Engine document a PAG per job. HTCondor's manual
  and the two Slurm sites' pages do not say whether a PAG is used
  (§1.4). No count of integrations that use no PAG can be drawn from
  that. Under one-identity-per-account, jobs of one account whose tokens
  differ in one cell replace each other's (C41 point 3); how often sites
  run one account's jobs under different AFS identities was not found
  (NOT VERIFIED).

**Evidence against each candidate, in one place.**

- Anything looked up by pid: the reuse race is in the first step and a
  pidfd does not remove it (§2.2); a daemon under its own account may not
  be allowed the read at all (§2.2); a thread's cgroup can differ from
  its process's (§2.6).
- Session keyring, POSIX session, systemd scope: each can be left, under
  the conditions in §2.3, §2.4 and §2.6. Whether leaving matters depends
  on what a process outside every scope gets, which is #275's P3 and P5.
  A keyring's marker may be linkable or readable by another process of
  the uid, depending on the marker's own mask, write permission on the
  destination keyring for a link, the masks of the keyrings searched,
  possession and security policy, all unverified (§2.3); that is
  operating on it by serial number, not joining the keyring. A
  cgroup move by another
  process is allowed wherever file permissions allow it (§2.6).
- Audit session id: needs auditing and a PAM stack; the login uid follows
  `su`; batch jobs have the scheduler's; wrap and indirect change are
  undocumented (§2.5).
- A connection per scope: the header may stop naming the account (§2.1,
  §2.7); by documentation, another process of the uid can reach the
  scope's mount through `/proc/<pid>/root` and can enter a namespace the
  account made, each under the conditions in §2.7; a copied or bound
  view is not a new connection,
  and a connection outlives a lazy unmount (§2.1); a tier-1 distribution
  restricts unprivileged user namespaces (§2.7); FUSE's own access rule
  may refuse a path that the link route shows (§2.7).
- Kernel caches and views: a bind mount makes "the same contents"
  reachable at a second place and is just another attachment of the same
  filesystem (INSPECTED, [mount(8)][mount8]); a mount namespace starts
  with a copy of its parent's mounts (§2.1). So a bound or copied view
  shares the filesystem, and with it whatever the kernel caches for that
  filesystem; an extra view of the same backing objects gives no
  separation of the cache state kept for them (INFERRED). That is all
  these pages support. What would separate the caches that matter to
  F10, and under what conditions, is not established by them and is left
  open (NOT VERIFIED).
- Peer credentials and a peer pidfd: they name a process at registration
  and bind no later filesystem request (§2.9).

**Open points: what was looked for and not found.**

1. Which kernel value the header's pid is, and its form across pid
   namespaces.
2. Which of uid, gid and pid read zero in which namespace arrangement.
3. Which requests carry the groups extension; whose label the
   security-context extension carries (the note infers the new object's),
   and how it relates to the caller's process
   label; how often the header's ids name a caller.
4. The access rule for another uid reading `/proc/<pid>/status`, `cgroup`,
   `loginuid` and `sessionid`, file by file.
5. Whether `pidfd_open` has a permission check the man page omits.
6. The permission masks of the session keyring `pam_keyinit` makes, of
   an unnamed one, and of a key placed in either; what account the
   request-key helper runs under.
7. Inheritance of the audit session id; whether writing the login uid
   gives a new one; what happens when the counter wraps.
8. Who owns the cgroup files that would let a process be moved between
   two login scopes of one user on a tier-1 host.
9. For a namespace the account made, three separate things on a tier-1
   host (§2.7): whether entry works as the capability rules imply, and
   what a hidden `/proc` or a security module changes; whether the
   `/proc/<pid>/root` link can be followed, including to a non-dumpable
   member, to one whose ids or capabilities differ, and from a user
   namespace other than the parent; and whether FUSE then lets a process
   in an ancestor, a sibling or a descendant of the mount's user
   namespace use the path, with and without `allow_other`.
10. Limits on unprivileged user namespaces on the tier-1 rows other than
    Ubuntu 24.04.
11. Which process runs a session module in each current login program,
    and whether it has changed to the user by then; a time limit on a
    `pam_exec` command; what a blocked session module does to a login.
12. Whether the peer-credentials ids are real or effective; the released
    documentation of the peer-pidfd options.
13. How EOS finds a caller's bound credential and what its "session" is;
    where HTCondor keeps a job's token; whether a scheduler hook that runs
    as the job's owner shares the job's grouping.
14. Current behaviour of the existing clients' PAGs across `sudo`; which
    kernels count as "sufficiently new" for keyring-only PAGs; what a
    same-uid process can do to a PAG member.
15. Any Apple reference page for creating or joining an audit session;
    how a daemon tells a per-login agent from another process of its uid.
16. Kernel and systemd versions of the tier-1 rows (L37), to set against
    §2.11; whether any tier-1 row enforces a security module whose labels
    differ between two logins of one account.
17. Whether a FUSE mount can be set up from `pam_namespace`'s script, and
    its teardown.
18. What ADR 0004 O48 point 4 means on Linux (§7), and whether O23's
    scope is to change (§7). These are not research questions; they are
    listed so that they are not taken as settled here.

Points 1, 2, 4, 5, 6 (the masks), 8 and 9 are measurable on a disposable
Linux machine with no IronAFS code beyond a test mount, or none. They are
candidates for the experiment plan; this note does not order them.

## Sources

The links beside each claim are the sources. Read dates: 2026-11-29 and
2026-11-30, by the gatherers; §2.12's on 2026-11-30. Pages with no date or version of their own
are marked "undated".

**AFS clients' public documentation.**

- OpenAFS: [Administration Guide, tokens and PAGs][adminguide-pag]
  (undated); [User Guide, using OpenAFS][userguide-20]; [User Guide,
  logging out][userguide-33]; [pagsh(1)][pagsh]; [aklog(1)][aklog];
  [klog(1)][klog]; [klog.krb5(1)][klog-krb5]; [tokens(1)][tokens];
  [unlog(1)][unlog]; [Quick Start, Linux][quickstart]; [NEWS, release
  notes][openafs-news]; [wiki, RPM installation][openafs-rpm]
- pam-afs-session 2.6: [man page][pam-afs-man]; [README][pam-afs-readme];
  [project page][pam-afs-page]
- AuriStorFS: [pagsh(1)][yfs-pagsh]; [pam_afs_session(7)][yfs-pam];
  [aklog(1)][yfs-aklog]; [tokens(1)][yfs-tokens]; [unlog(1)][yfs-unlog];
  [afsd(8)][yfs-afsd]
- kafs: [kernel AFS documentation][kdoc-afs]; [kafs(7)][kafs7];
  [aklog-kafs(1)][aklog-kafs]
- kstart 4.3: [README][kstart-readme]; [k5start(1)][k5start];
  [krenew(1)][krenew]
- Other PAM: [pam_krb5(8)][pam-krb5]; [SSSD migration
  guide][sssd-migration]; [Fedora package catalogue,
  pam_afs_session][fedora-pam-afs]
- OpenAFS: [afsd(8)][afsd]

**Sites and schedulers.**

- Sites: [Stanford UIT, web pages from AFS][stanford-web]; [Stanford UIT,
  automated authentication][stanford-srvtabs]; [CMU SCS, cache manager and
  authentication][cmu-cache]; [CMU SCS, authentication][cmu-auth]; [CMU
  SCS, daemons][cmu-daemons]; [MIT CSAIL, AFS basics][csail-afs]; [MIT
  CSAIL, long-running jobs][csail-long]; [Edinburgh
  Informatics][edinburgh]; [Pittsburgh CS][pitt]; [UMD physics][umd];
  [Dartmouth RC][dartmouth]; [OpenDev][opendev]; [MPCDF][mpcdf]; [CERN
  batch][cern-batch]; [CERN ABP][cern-abp]; [PSI Slurm guide][psi-slurm];
  [ENEA slides][enea]
- Schedulers: [IBM Spectrum LSF, AFS][lsf-afs]; [IBM Spectrum LSF,
  PAM][lsf-pam]; [sge_conf(5)][sge-conf]; [HTCondor manual][htcondor];
  [Slurm related software][slurm-related]; [Slurm prolog and
  epilog][slurm-prolog]; [Slurm SPANK][slurm-spank]; [PBS Professional
  Administrator's Guide][pbs-admin]; [PBS Professional Hooks Guide
  2022.1][pbs-hooks]

**Mailing lists, forums and issue threads (RELAYED).**

- [linux-kernel, 1998-02-17][braam-1998]; [openafs-devel,
  2002-03-27][atkins-2002]; [openafs-info, 2004-08-09][hutzelman-2004];
  [openafs-info, 2005-04-04][hutzelman-2005]; [openafs-info,
  2009-02-13][info-2009]; [openafs-info, 2015][info-2015]; [openafs-info,
  2016-11-17][altman-2016]; [openafs-info, 2017-07-11][edgecombe-2017];
  [openafs-info, 2022-08-28][altman-2022]; [openafs-info,
  2023-06-07][altman-2023]; [linux-afs, 2024-07-06][altman-2024]; [Auks
  issue 15][auks-15]; [OpenPBS community][openpbs]; [systemd-devel,
  2020-10-16][sd-devel-2020]; [openssh-unix-dev, 2006-04-27][openssh-2006];
  [linux-man, 2026-10-21][linux-man-peerpidfd] (a documentation patch
  under review)
- Apple Developer Forums: [132875][apple-132875]; [695146][apple-695146];
  [769767][apple-769767]; [849029][apple-849029]

**Linux: kernel documentation and public headers.**

- [FUSE protocol header][fuse-h] (`include/uapi/linux/fuse.h`, `master`,
  protocol 7.47; also read at tags v5.16, v5.17, v6.2, v6.3, v6.11, v6.12
  and v7.3, at the same path under each tag); socket header
  (`include/uapi/asm-generic/socket.h`) [at v6.5][sock-h-65] and [at
  v6.4][sock-h-64]; [kernel FUSE documentation][kdoc-fuse]; [kernel FUSE
  I/O documentation][kdoc-fuse-io]; [kernel keys
  documentation][kdoc-keys]; [kernel request-key
  documentation][kdoc-request-key]; [kernel cgroup v2
  documentation][kdoc-cgroup]; [kernel /proc documentation][kdoc-proc];
  [kernel Yama documentation][kdoc-yama]; [kernel ABI,
  procfs-audit_loginuid][kabi-loginuid]
- libfuse (`master`, public headers and documentation only):
  [fuse_lowlevel.h][fuse-lowlevel-h]; [fuse.h][libfuse-fuse-h];
  [README][libfuse-readme]; [README.extensions][libfuse-ext];
  [README.service-mount][libfuse-service];
  [mount.fuse3(8)][mount-fuse3]; [fusermount3(1)][fusermount3]

**Linux: man pages.**

- FUSE: [fuse(4)][fuse4]; [fuse-overlayfs(1)][fuse-overlayfs]
- Keys: [keyrings(7)][keyrings]; [session-keyring(7)][session-keyring];
  [keyctl(1)][keyctl1]; [keyctl(2)][keyctl2];
  [KEYCTL_JOIN_SESSION_KEYRING][keyctl-join];
  [KEYCTL_SESSION_TO_PARENT][keyctl-parent]; [request_key(2)][request-key];
  [pam_keyinit(8)][pam-keyinit]
- Processes: [setsid(2)][setsid]; [setpgid(2)][setpgid];
  [getsid(2)][getsid]; [setfsuid(2)][setfsuid]; [setgroups(2)][setgroups];
  [ptrace(2)][ptrace]; [PR_SET_DUMPABLE][pr-dumpable]; [proc(5)][proc5];
  [proc_pid(5)][proc-pid]; [proc_pid_stat(5)][proc-stat];
  [proc_pid_status(5)][proc-status]; [proc_pid_environ(5)][proc-environ];
  [pidfd_open(2)][pidfd-open]; [pidfd_send_signal(2)][pidfd-signal];
  [clone(2)][clone]; [proc_pid_root(5)][proc-root];
  [proc_pid_attr(5)][proc-attr]; [unix(7)][unix7]
- PAM: [pam_exec(8)][pam-exec]; [pam.conf(5)][pam-conf];
  [pam_open_session(3)][pam-open-session]; [Linux-PAM administrators'
  guide, overview][pam-sag]; [pam_namespace(8)][pam-namespace];
  [namespace.conf(5)][namespace-conf]; [pam_selinux(8)][pam-selinux];
  [Linux-PAM 1.6.0 release notes][pam-160]; [Ubuntu security notice
  USN-1237-1][usn-1237]
- Distribution: [Ubuntu 24.04 release notes][ubuntu-2404]
- Mounts: [mount(8)][mount8]
- Audit: [pam_loginuid(8)][pam-loginuid];
  [audit_setloginuid(3)][audit-setloginuid]; [auditctl(8)][auditctl];
  [audit login lifecycle specification][audit-spec]
- Namespaces and cgroups: [namespaces(7)][namespaces];
  [mount_namespaces(7)][mount-ns]; [user_namespaces(7)][user-ns];
  [cgroup_namespaces(7)][cgroup-ns]; [cgroups(7)][cgroups7];
  [setns(2)][setns]; [unshare(2)][unshare2]; [unshare(1)][unshare1]
- systemd 262: [pam_systemd(8)][pam-systemd];
  [systemd-logind.service(8)][logind]; [logind.conf(5)][logind-conf];
  [loginctl(1)][loginctl]; [systemd.scope(5)][systemd-scope];
  [systemd-run(1)][systemd-run]; [systemd.exec(5)][systemd-exec];
  [systemd.unit(5)][systemd-unit]; [systemd.socket(5)][systemd-socket];
  [environment.d(5)][environment-d]; [logind bus interface][logind-bus];
  [sd_pid_get_session(3)][sd-pid]
- Added by the DF1 gathering (§2.12), read 2026-11-30:
  [wait(2)][wait2]; [proc_sys_kernel(5)][proc-sys-kernel];
  [pid_namespaces(7)][pid-ns]; [kernel sysctl
  documentation][kdoc-sysctl-kernel]; [socket(7)][socket7];
  [socket(2)][socket2]; [send(2)][send2]; [pipe(7)][pipe7];
  [ioctl_ns(2)][ioctl-ns]; [umount(2)][umount2];
  [credentials(7)][credentials7]; [sd-login(3)][sd-login];
  [sd_session_is_active(3)][sd-session-active]. The gatherings fetched
  further pages; this note cites only the pages §2.12 uses
- Login programs: [sshd_config(5)][sshd-config]; [ssh(1)][ssh];
  [sudoers manual][sudoers]; [su(1)][su];
  [pam-auth-update(8)][pam-auth-update]

**Other filesystems and Kerberos.**

- [nfs(5)][nfs5]; [rpc.gssd(8)][rpc-gssd]; [mount.cifs(8)][mount-cifs];
  [cifs.upcall(8)][cifs-upcall]; [cifscreds(1)][cifscreds]; [Lustre
  wiki][lustre]; [CephFS client authentication][ceph-auth]; [Ceph, mount
  using FUSE][ceph-fuse]; [EOS FUSE client][eos-fuse]; [EOS fusex
  README][eos-readme]; [CernVM-FS client plug-ins][cvmfs];
  [xrootdfs(1)][xrootdfs]; [sshfs(1)][sshfs]; [rclone mount][rclone]
- [MIT Kerberos, credential cache][mit-ccache]; [sssd-kcm(8)][sssd-kcm]
- Packaging: [Debian file list, openafs-client][deb-openafs]; [Debian file
  list, libpam-afs-session][deb-pam-afs]; [openSUSE pagsh(1)][suse-pagsh]

**Apple.**

- [FSKit][apple-fskit]; [FSContext][apple-fscontext];
  [auditSessionIdentifier][apple-asid];
  [SessionCreate][apple-sessioncreate];
  [JoinExistingSession][apple-join]

**In this repository.** ADR 0004 (C8, C13, C15, C18, C40 to C43, L5, L37,
N36, O23, O36, O48) and its [claim record](../reviews/2026-11-20-adr-0004-claims.md);
[fuse-codec.md](../specs/fuse-codec.md); [local-ipc.md](../specs/local-ipc.md);
the [driverless-clients note](2026-11-18-driverless-afs-clients.md); the
[macOS options note](2026-11-19-macos-options.md).

## Checked

**Who made it.** Gathered by two families (DeepSeek and Zhipu GLM); the
view written by a third (Anthropic Claude) from the dossier, without web
access for the first draft, and revised by it in each fix round, with
each changed or added fact re-read at its source by the author. The
same two families made §2.12's gathering, and the same third wrote it
up without web access.

**The controller's check of the deciding facts.** On 2026-11-30 the
controller chose, from the first draft (6c7bdc9), 25 facts that the
note's findings rest on, and tried to check each at the source the note
cited: 25 attempted checks. Each source was requested through a
summarising fetch tool. For the sources it reached, the quotes it
returned were set against the note, so the wording was not checked byte
for byte against the pages. One source could not be reached (the first
item below). Result: 21 confirmed, three of them with a
caveat; 3 partly confirmed; 1 not reachable; none contradicted. The
caveats: the kernel FUSE page's restriction of `allow_other` to the
mount's user namespace and its descendants came back as a paraphrase, not
a quote (§2.7 quotes it; the caution at the top of this note
applies); the remark that an unnamed session keyring cannot be joined is
in keyctl(1), not the join operation's page (§2.3 cites both); the SSSD
migration guide does not use the word "PAG" (§1.5 describes what it
lists). The four not fully confirmed, and how they stand now:

- *The audit login uid and session id rules (§2.5).* The copy first
  cited, a mirror, refused the connection three times. Fix round 1 moved
  the citation to kernel.org's copy of the same file. The author read it,
  and the refute-first seat cited it when it verified §2.5; the
  controller has not read it. The label stays INSPECTED on that basis.
- *logind and `pam_systemd` (§2.6).* A scope per registered session, and
  `pam_systemd` doing nothing without systemd, were confirmed. That one
  user manager is shared by all of a user's sessions was not stated in
  words on the page read. §2.6 now labels the sharing INFERRED.
- *PAGs in the three clients (§1.2).* AuriStorFS's keyring statement and
  kstart's were confirmed. The kernel's AFS page never mentions PAGs and
  shows the key in a session keyring only in an example. §1.2 now says
  kafs documents no PAG (INFERRED from absence) and that the kernel page
  shows the key by example, not in prose.
- *macOS (§6).* FSContext's four properties and its availability were
  confirmed. The `auditSessionIdentifier` page is drawn by script, and
  its description and availability could not be read. §6 now cites the
  page's data file, which the author read; the controller has not. The
  label stays INSPECTED on that basis.

The fix rounds after the check changed the wording or the label of ten
of the 25 facts, in §1.2 to §1.5, §2.1, §2.2, §2.5 to §2.7, §3.4 and
§6. Most narrowed a statement or moved a conclusion to INFERRED or NOT
VERIFIED. One went the other way: entry into a namespace the account
made (§2.7) was NOT VERIFIED and is now a conclusion INFERRED from the
documented capability rules, with the measurement kept as open point 9.
The author
re-read each changed fact at its source; the controller did not check
them again. The fix rounds also changed the meaning of the
security-context extension's row (§2.1): the first draft read it as the
caller's label, and the note now infers that it is the new object's.
Facts added after the first draft, among
them §2.9's socket facts and the kernel `/proc` page's guidance in §2.2,
were not among the 25, and that check did not cover them. Some facts of
the first draft were not among the 25 and have not changed since; that
check did not cover them either. The controller's later checks, below,
reached some of these facts: of §2.9's socket facts, only the peer
credentials' timing at `connect`. The rest, descriptor passing and the
`/proc` page's guidance among them, still have no controller check;
the criteria's section 10 names those it uses.

**The refute-first reads.** OpenAI GPT, a family that wrote none of the
note or the dossier, read each revision from the first draft to a6a0afa,
where it passed. Zhipu GLM, which wrote none of the note but gathered
part of the dossier, read the first two and passed the second, 2ca2633.
Blockers, majors and minors:

| Revision | GPT | Zhipu GLM |
|---|---|---|
| 6c7bdc9, first draft | FAIL: 2, 20, 4 | 0, 5, 8 |
| 2ca2633, fix round 1 (it also answered the controller's check) | 0, 9, 5 | PASS, with 5 minors |
| 4ef3bee, fix round 2 | 0, 4, 4 | not read again; its minors fixed here |
| 29f4ace, fix round 3 | 0, 2, 3 | not read |
| a6a0afa, fix round 4 | PASS, with 3 minors | not read |

The three minors of GPT's pass were fixed in 25a77cb and, under the
stop rule, not read again. After 25a77cb the note's text changed only
in this section, and once more in fix round 1 on the criteria's record
of these checks (OP-17), after two families reviewed that record at
cd836f2. That round lowered or narrowed four statements: whose label
the security-context extension carries (§2.1, now INFERRED); that a
command launched through the user manager sits outside the login's
scope (§2.6, now INFERRED); and the macOS statements in §1.5 and §6,
now limited to the module's documented default. It also made the
method lines at the top say what the controller's check covered.

**The reads of that record, and fix round 2.** GPT read fix round 1
(3c5afe4), its note changes included, and found two minors in the
note's own text: the summaries and the opening's method lines. 8ae3d9d
fixed both, and GPT did not read it again. GLM read the whole range
from cd836f2 to 8ae3d9d. It found one major, in the criteria's
section 3.1, and four minors, and noted again a minor it had found
before, in the criteria's opening source lines. Two of the four were
in this note: the §2.10 logind row lacked the INFERRED labels §2.6
gives, and the opening's method lines understated what the
controller's check left out. Fix round 2 on OP-17 (5e5b0a5) fixed the
major and the four minors and left the pre-existing one; it also
pinned this note at a commit, recorded these reads, and added §2.12,
the DF1 gathering, with the controller's checks. An earlier text of
this paragraph said five minors were fixed; four were.

**The reads of fix round 2, and fix round 1 on the DF1 record.** GPT
read 5e5b0a5 and failed it, with two majors and five minors; GLM
passed it, with four minors, one of them the pre-existing minor again.
In this note they found: §2.12 marked G5 checked as a whole, when the
controller checked only its sentence on the credentials' timing; §2.12
and the criteria read the `/proc` page's condition for consistent
`maps` output as a guarantee; §2.12 joined the zombie rule to
`pidfd_open`'s guarantee, and wrote of the peer credentials as the only
thing fixed at `connect`; several INSPECTED statements in §2.12 gave no
quote; and the opening and this section said facts added later had no
controller check, though the later checks reached one of them. Fix round 1
on the DF1 record fixed these. Where the gathering's output has the
page's words, §2.12 now quotes them; where a statement was a page's
silence, reported by the gatherers with nothing to quote, its label
is now NOT VERIFIED. It fixed the criteria's findings too, the
pre-existing minor included: the criteria's opening sentence is put
back in the order its history shows, with a correction note. That
round's commit message, b6a0989, says the opening's minor was left
unfixed; the committed text fixes it, and the criteria's OP-17 records
the correction.

**The reads of fix round 1 on the DF1 record.** The verifications of
b6a0989 by GPT and GLM both passed with minors, which the minors fix
on b6a0989 (the commit that adds this sentence) fixed under the stop
rule, and that fix was not read again. In this note the minors were:
§2.12 still gave the pipe rule and G2's three conditions as INSPECTED
without the page's words, and its label rule let a checked absence keep
INSPECTED. §2.12 now quotes the gatherings for both, and labels a
checked absence NOT VERIFIED with the check beside it.

**Which text is cited.** The criteria cite this note as at 5e5b0a5
plus the changes of fix round 1 on the DF1 record and of the minors
fix on b6a0989: the commit that records the minors fix holds that
text.

**The controller's later checks.** On 2026-11-30 the controller also
fetched, from the hosts §2.12 names, the pages behind the DF1
gathering's deciding quotes, and compared the text after removing
markup. §2.12 lists what was checked. It also checked one fact of
§2.8 at [setgroups(2)][setgroups]: the call fails with EPERM when the
caller lacks the capability `CAP_SETGID` in its user namespace
(confirmed). From its earlier check it restates two results the
criteria rely on: the security-context extension applies to create,
mkdir, symlink and mknod only (§2.1, its fact 5, confirmed); and the
session keyring facts of §2.3 on inheritance and replacement, and that
no keyring operation takes a pid (its facts 11 to 13, confirmed). The
last is still a finding from absence on the pages read.

**OP-17 source verification.** The controller checked the remaining
propositions listed in the criteria's section 10 opening on 2026-12-03.
The [verification record](../reviews/2026-12-03-276-op17-verification.md)
gives the source and limit of each check and the round's closure.

- The own-child guarantee in pidfd_open(2) has all three conditions in
  section 2.9. An open descriptor to a dead process's proc entry does
  not act on a replacement process. ESRCH remains the usual failure.
- The systemd 262 lookup manual limits the pidfd protection to the
  invocation and identifies the socket forms as unsuitable for
  authorisation. unix(7) documents descriptor transfer as duplication
  of the open file description into the receiving process.
- The published v6.5 socket header contains both named pidfd options,
  which are absent from the corresponding v6.4 header. The controller
  did not find their descriptions in the released unix(7) or socket(7)
  pages checked. The later manual proposal, linked in the verification
  record, supports the peer-process description as RELAYED. The
  acquisition conclusion remains INFERRED.
- Registered FUSE documentation gives the daemon, unmount and lazy
  detach lifetimes. Mount namespace copying and a bind attachment of
  the existing filesystem support the shared-connection inference.
  The lifetime text does not settle descriptor custody or outstanding
  requests.
- The systemd manuals support the within-uptime session ID rule and
  logind's conditional use of an existing audit ID. The kernel keys
  documentation bounds a key serial's uniqueness to its lifetime.
  credentials(7) ties the POSIX session ID to its creator's PID. The
  kernel audit ABI gives the audit session ID's u32 format and serial
  assignment at login. Inheritance and wrap remain NOT VERIFIED.

The controller rechecked the premises of K4, K1-kr as a lookup and
K1-gl at the registered FUSE interface, the codec contract and the
relevant manuals. The evidence limits remain the ones in the criteria's
section 3.1, including the inference from the documented keyctl
operations. None of the three exclusion premises changed.

**The security review.** The controller's retained records show that the
owner's choice for #276's security review named the criteria document and
this note at 8ddecce, where this note's text is that of 25a77cb. The
criteria document's record of that review gives findings in the criteria
only, and its pass at 3ee34de. It does not record what the seat read or
found in this note, so this section claims no security-review coverage
of it.

[adminguide-pag]: https://docs.openafs.org/AdminGuide/HDRWQ63.html
[userguide-20]: https://docs.openafs.org/UserGuide/HDRWQ20.html
[userguide-33]: https://docs.openafs.org/UserGuide/HDRWQ33.html
[pagsh]: https://docs.openafs.org/Reference/1/pagsh.html
[aklog]: https://docs.openafs.org/Reference/1/aklog.html
[klog]: https://docs.openafs.org/Reference/1/klog.html
[klog-krb5]: https://docs.openafs.org/Reference/1/klog.krb5.html
[tokens]: https://docs.openafs.org/Reference/1/tokens.html
[unlog]: https://docs.openafs.org/Reference/1/unlog.html
[quickstart]: https://docs.openafs.org/QuickStartUnix/HDRWQ41.html
[openafs-news]: https://raw.githubusercontent.com/openafs/openafs/master/NEWS
[openafs-rpm]: https://wiki.openafs.org/admin/RpmClientInstallationWithDKMS/
[pam-afs-man]: https://manpages.debian.org/trixie/libpam-afs-session/pam_afs_session.5.en.html
[pam-afs-readme]: https://www.eyrie.org/~eagle/software/pam-afs-session/readme.html
[pam-afs-page]: https://www.eyrie.org/~eagle/software/pam-afs-session
[yfs-pagsh]: https://www.auristor.com/documentation/man/linux/1/pagsh.html
[yfs-pam]: https://www.auristor.com/documentation/man/linux/7/pam_afs_session.html
[yfs-aklog]: https://www.auristor.com/documentation/man/linux/1/aklog.html
[yfs-tokens]: https://www.auristor.com/documentation/man/linux/1/tokens.html
[yfs-unlog]: https://www.auristor.com/documentation/man/linux/1/unlog.html
[yfs-afsd]: https://www.auristor.com/documentation/man/linux/8/afsd.html
[kdoc-afs]: https://docs.kernel.org/filesystems/afs.html
[kafs7]: https://www.mankier.com/7/kafs
[aklog-kafs]: https://manpages.debian.org/trixie/kafs-client/aklog-kafs.1.en.html
[kstart-readme]: https://raw.githubusercontent.com/rra/kstart/main/README.md
[k5start]: https://www.eyrie.org/~eagle/software/kstart/k5start.html
[krenew]: https://www.eyrie.org/~eagle/software/kstart/krenew.html
[pam-krb5]: https://manpages.opensuse.org/Tumbleweed/pam_krb5/pam_krb5.8.en.html
[sssd-migration]: https://sssd.io/docs/krb/krb-migration.html
[stanford-web]: https://uit.stanford.edu/service/afs/sysadmin/userguide/webpages
[stanford-srvtabs]: https://uit.stanford.edu/service/afs/sysadmin/userguide/srvtabs
[cmu-cache]: https://computing.cs.cmu.edu/help-support/afs-cache
[cmu-auth]: https://computing.cs.cmu.edu/help-support/afs-auth
[cmu-daemons]: https://computing.cs.cmu.edu/help-support/afs-auth-daemons
[csail-afs]: http://tig.csail.mit.edu/data-storage/afs/afs-basic-use/
[csail-long]: http://tig.csail.mit.edu/accounts-authentication/long-run/
[edinburgh]: https://computing.help.inf.ed.ac.uk/afs-top-ten-tips
[pitt]: https://tech.cs.pitt.edu/faqs/view/54
[umd]: https://www.physics.umd.edu/pnce/user-docs/HowTos/afs-intro.html
[dartmouth]: https://rc.dartmouth.edu/storage/dartfs-keytab-kerberos-creds/
[opendev]: https://docs.opendev.org/opendev/system-config/latest/afs.html
[mpcdf]: https://docs.mpcdf.mpg.de/doc/data/store/specific-technical/authentication-within-afs.html
[cern-batch]: https://batchdocs.web.cern.ch/concepts/kerberos.html
[cern-abp]: https://abpcomputing.web.cern.ch/guides/openafs/
[psi-slurm]: https://gitea.psi.ch/HPCE/gitea-pages/raw/commit/779ff85ea20920dd87c0c561647657334ef10247/pages/merlin6/02-How-To-Use-Merlin/kerberos.md
[enea]: https://www.afs.enea.it/bracco/papers/ENEA_OpenAFSWorkshop_20240611.pdf
[lsf-afs]: https://www.ibm.com/docs/en/spectrum-lsf/10.1.0?topic=tips-integration-afs
[lsf-pam]: https://www.ibm.com/docs/en/spectrum-lsf/10.1.0?topic=limits-configuring-pam-file
[sge-conf]: https://gridengine.sourceforge.io/SGE/htmlman/htmlman5/sge_conf.html
[htcondor]: https://htcondor.readthedocs.io/en/latest/admin-manual/file-and-cred-transfer.html
[slurm-related]: https://slurm.schedmd.com/related_software.html
[slurm-prolog]: https://slurm.schedmd.com/prolog_epilog.html
[slurm-spank]: https://slurm.schedmd.com/spank.html
[pbs-admin]: https://help.altair.com/2022.1.0/PBS%20Professional/PBSAdminGuide2022.1.pdf
[braam-1998]: https://lkml.indiana.edu/9802.2/0287.html
[atkins-2002]: http://lists.openafs.org/pipermail/openafs-devel/2002-March/007777.html
[hutzelman-2004]: http://lists.openafs.org/pipermail/openafs-info/2004-August/014415.html
[hutzelman-2005]: https://www.cs.cmu.edu/afs/gco/archive/pipermail/openafs-info/2005-April/017355.html
[info-2009]: https://lists.openafs.org/pipermail/openafs-info/2009-February/030890.html
[info-2015]: https://openafs-info.openafs.narkive.com/qffmAU2Q/openafs-containers-afs-ubuntu-stopped-working
[altman-2016]: https://www.mail-archive.com/openafs-info%40openafs.org/msg40172.html
[edgecombe-2017]: https://lists.openafs.org/pipermail/openafs-info/2017-July/042156.html
[altman-2022]: https://www.cs.cmu.edu/afs/gco/archive/pipermail/openafs-info/2022-August/043311.html
[altman-2023]: http://lists.openafs.org/pipermail/openafs-info/2023-June/043403.html
[altman-2024]: http://lists.infradead.org/pipermail/linux-afs/2024-July/008596.html
[auks-15]: https://github.com/hautreux/auks/issues/15
[openpbs]: https://community.openpbs.org/t/kerberos-support/48
[apple-132875]: https://developer.apple.com/forums/thread/132875
[apple-695146]: https://developer.apple.com/forums/thread/695146
[apple-769767]: https://developer.apple.com/forums/thread/769767
[apple-849029]: https://developer.apple.com/forums/thread/849029
[fuse-h]: https://raw.githubusercontent.com/torvalds/linux/master/include/uapi/linux/fuse.h
[kdoc-fuse]: https://docs.kernel.org/filesystems/fuse/fuse.html
[kdoc-keys]: https://docs.kernel.org/security/keys/core.html
[kdoc-request-key]: https://docs.kernel.org/security/keys/request-key.html
[kdoc-cgroup]: https://docs.kernel.org/admin-guide/cgroup-v2.html
[kabi-loginuid]: https://www.kernel.org/doc/Documentation/ABI/stable/procfs-audit_loginuid
[fuse-lowlevel-h]: https://raw.githubusercontent.com/libfuse/libfuse/master/include/fuse_lowlevel.h
[libfuse-fuse-h]: https://raw.githubusercontent.com/libfuse/libfuse/master/include/fuse.h
[libfuse-readme]: https://raw.githubusercontent.com/libfuse/libfuse/master/README.md
[libfuse-service]: https://raw.githubusercontent.com/libfuse/libfuse/master/doc/README.service-mount
[mount-fuse3]: https://raw.githubusercontent.com/libfuse/libfuse/master/doc/mount.fuse3.8
[fusermount3]: https://raw.githubusercontent.com/libfuse/libfuse/master/doc/fusermount3.1
[fuse4]: https://man7.org/linux/man-pages/man4/fuse.4.html
[fuse-overlayfs]: https://manpages.ubuntu.com/manpages/noble/man1/fuse-overlayfs.1.html
[keyrings]: https://man7.org/linux/man-pages/man7/keyrings.7.html
[session-keyring]: https://man7.org/linux/man-pages/man7/session-keyring.7.html
[keyctl1]: https://man7.org/linux/man-pages/man1/keyctl.1.html
[keyctl2]: https://man7.org/linux/man-pages/man2/keyctl.2.html
[keyctl-join]: https://man7.org/linux/man-pages/man2/KEYCTL_JOIN_SESSION_KEYRING.2const.html
[keyctl-parent]: https://man7.org/linux/man-pages/man2/KEYCTL_SESSION_TO_PARENT.2const.html
[request-key]: https://man7.org/linux/man-pages/man2/request_key.2.html
[pam-keyinit]: https://man7.org/linux/man-pages/man8/pam_keyinit.8.html
[setsid]: https://man7.org/linux/man-pages/man2/setsid.2.html
[setpgid]: https://man7.org/linux/man-pages/man2/setpgid.2.html
[getsid]: https://man7.org/linux/man-pages/man2/getsid.2.html
[setfsuid]: https://man7.org/linux/man-pages/man2/setfsuid.2.html
[setgroups]: https://man7.org/linux/man-pages/man2/setgroups.2.html
[ptrace]: https://man7.org/linux/man-pages/man2/ptrace.2.html
[pr-dumpable]: https://man7.org/linux/man-pages/man2/PR_SET_DUMPABLE.2const.html
[proc5]: https://man7.org/linux/man-pages/man5/proc.5.html
[proc-pid]: https://man7.org/linux/man-pages/man5/proc_pid.5.html
[proc-stat]: https://man7.org/linux/man-pages/man5/proc_pid_stat.5.html
[proc-status]: https://man7.org/linux/man-pages/man5/proc_pid_status.5.html
[proc-environ]: https://man7.org/linux/man-pages/man5/proc_pid_environ.5.html
[pidfd-open]: https://man7.org/linux/man-pages/man2/pidfd_open.2.html
[pidfd-signal]: https://man7.org/linux/man-pages/man2/pidfd_send_signal.2.html
[clone]: https://man7.org/linux/man-pages/man2/clone.2.html
[pam-loginuid]: https://man7.org/linux/man-pages/man8/pam_loginuid.8.html
[audit-setloginuid]: https://man.archlinux.org/man/audit_setloginuid.3.en
[auditctl]: https://man7.org/linux/man-pages/man8/auditctl.8.html
[audit-spec]: https://github.com/linux-audit/audit-documentation/wiki/SPEC-User-Login-Lifecycle-Events
[namespaces]: https://man7.org/linux/man-pages/man7/namespaces.7.html
[mount-ns]: https://man7.org/linux/man-pages/man7/mount_namespaces.7.html
[user-ns]: https://man7.org/linux/man-pages/man7/user_namespaces.7.html
[cgroup-ns]: https://man7.org/linux/man-pages/man7/cgroup_namespaces.7.html
[cgroups7]: https://man7.org/linux/man-pages/man7/cgroups.7.html
[setns]: https://man7.org/linux/man-pages/man2/setns.2.html
[unshare2]: https://man7.org/linux/man-pages/man2/unshare.2.html
[unshare1]: https://man7.org/linux/man-pages/man1/unshare.1.html
[pam-systemd]: https://www.freedesktop.org/software/systemd/man/latest/pam_systemd.html
[logind]: https://www.freedesktop.org/software/systemd/man/latest/systemd-logind.service.html
[logind-conf]: https://www.freedesktop.org/software/systemd/man/latest/logind.conf.html
[loginctl]: https://www.freedesktop.org/software/systemd/man/latest/loginctl.html
[systemd-scope]: https://www.freedesktop.org/software/systemd/man/latest/systemd.scope.html
[systemd-run]: https://www.freedesktop.org/software/systemd/man/latest/systemd-run.html
[systemd-exec]: https://www.freedesktop.org/software/systemd/man/latest/systemd.exec.html
[systemd-unit]: https://www.freedesktop.org/software/systemd/man/latest/systemd.unit.html
[systemd-socket]: https://www.freedesktop.org/software/systemd/man/latest/systemd.socket.html
[environment-d]: https://www.freedesktop.org/software/systemd/man/latest/environment.d.html
[sshd-config]: https://man7.org/linux/man-pages/man5/sshd_config.5.html
[ssh]: https://man7.org/linux/man-pages/man1/ssh.1.html
[sudoers]: https://www.sudo.ws/docs/man/sudoers.man/
[su]: https://man7.org/linux/man-pages/man1/su.1.html
[pam-auth-update]: https://manpages.ubuntu.com/manpages/noble/man8/pam-auth-update.8.html
[nfs5]: https://man7.org/linux/man-pages/man5/nfs.5.html
[rpc-gssd]: https://man7.org/linux/man-pages/man8/rpc.gssd.8.html
[mount-cifs]: https://man7.org/linux/man-pages/man8/mount.cifs.8.html
[cifs-upcall]: https://man7.org/linux/man-pages/man8/cifs.upcall.8.html
[cifscreds]: https://man7.org/linux/man-pages/man1/cifscreds.1.html
[lustre]: https://wiki.lustre.org/Lustre_Kerberos_SSK_Authentication
[ceph-auth]: https://docs.ceph.com/en/latest/cephfs/client-auth/
[ceph-fuse]: https://docs.ceph.com/en/latest/cephfs/mount-using-fuse/
[eos-fuse]: https://eos-docs.web.cern.ch/configuration/fuse.html
[eos-readme]: https://github.com/cern-eos/eos/blob/master/fusex/README.md
[cvmfs]: https://cvmfs.readthedocs.io/en/2.3/cpt-plugins.html
[xrootdfs]: https://xrootd.web.cern.ch/doc/man/xrootdfs.1.html
[sshfs]: https://man7.org/linux/man-pages/man1/sshfs.1.html
[rclone]: https://rclone.org/commands/rclone_mount/
[mit-ccache]: https://web.mit.edu/kerberos/krb5-latest/doc/basic/ccache_def.html
[sssd-kcm]: https://manpages.debian.org/testing/sssd-kcm/sssd-kcm.8.en.html
[deb-openafs]: https://packages.debian.org/bookworm/amd64/openafs-client/filelist
[deb-pam-afs]: https://packages.debian.org/bookworm/amd64/libpam-afs-session/filelist
[suse-pagsh]: https://manpages.opensuse.org/Leap-15.6/openafs-client/pagsh.1.en.html
[apple-fskit]: https://developer.apple.com/tutorials/data/documentation/fskit.json
[apple-fscontext]: https://developer.apple.com/tutorials/data/documentation/fskit/fscontext.json
[apple-asid]: https://developer.apple.com/tutorials/data/documentation/foundation/nsxpcconnection/auditsessionidentifier.json
[apple-sessioncreate]: https://developer.apple.com/documentation/security/sessioncreate(_:_:).md
[apple-join]: https://developer.apple.com/documentation/bundleresources/information-property-list/xpcservice/joinexistingsession
[kdoc-yama]: https://docs.kernel.org/admin-guide/LSM/Yama.html
[kdoc-proc]: https://docs.kernel.org/filesystems/proc.html
[kdoc-fuse-io]: https://docs.kernel.org/filesystems/fuse/fuse-io.html
[sock-h-65]: https://raw.githubusercontent.com/torvalds/linux/v6.5/include/uapi/asm-generic/socket.h
[sock-h-64]: https://raw.githubusercontent.com/torvalds/linux/v6.4/include/uapi/asm-generic/socket.h
[proc-root]: https://man7.org/linux/man-pages/man5/proc_pid_root.5.html
[proc-attr]: https://man7.org/linux/man-pages/man5/proc_pid_attr.5.html
[unix7]: https://man7.org/linux/man-pages/man7/unix.7.html
[pam-exec]: https://man7.org/linux/man-pages/man8/pam_exec.8.html
[pam-conf]: https://man7.org/linux/man-pages/man5/pam.conf.5.html
[pam-open-session]: https://man7.org/linux/man-pages/man3/pam_open_session.3.html
[pam-sag]: https://www.chiark.greenend.org.uk/doc/libpam-doc/html/sag-overview.html
[pam-namespace]: https://man7.org/linux/man-pages/man8/pam_namespace.8.html
[namespace-conf]: https://man7.org/linux/man-pages/man5/namespace.conf.5.html
[pam-selinux]: https://man7.org/linux/man-pages/man8/pam_selinux.8.html
[pam-160]: https://github.com/linux-pam/linux-pam/releases/tag/v1.6.0
[usn-1237]: https://ubuntu.com/security/notices/USN-1237-1
[ubuntu-2404]: https://documentation.ubuntu.com/release-notes/24.04/
[logind-bus]: https://www.freedesktop.org/software/systemd/man/latest/org.freedesktop.login1.html
[sd-pid]: https://www.freedesktop.org/software/systemd/man/latest/sd_pid_get_session.html
[fedora-pam-afs]: https://packages.fedoraproject.org/pkgs/pam_afs_session/
[afsd]: https://docs.openafs.org/Reference/8/afsd.html
[pbs-hooks]: https://help.altair.com/2022.1.0/PBS%20Professional/PBSHooks2022.1.pdf
[sd-devel-2020]: https://www.mail-archive.com/systemd-devel@lists.freedesktop.org/msg44937.html
[openssh-2006]: https://marc.info/?l=openssh-unix-dev&m=114641802324464&w=4
[linux-man-peerpidfd]: https://marc.info/?l=linux-man&m=179261771504321&w=2
[libfuse-ext]: https://raw.githubusercontent.com/libfuse/libfuse/master/doc/README.extensions
[mount8]: https://man7.org/linux/man-pages/man8/mount.8.html
[wait2]: https://man7.org/linux/man-pages/man2/wait.2.html
[proc-sys-kernel]: https://man7.org/linux/man-pages/man5/proc_sys_kernel.5.html
[pid-ns]: https://man7.org/linux/man-pages/man7/pid_namespaces.7.html
[kdoc-sysctl-kernel]: https://docs.kernel.org/admin-guide/sysctl/kernel.html
[socket7]: https://man7.org/linux/man-pages/man7/socket.7.html
[socket2]: https://man7.org/linux/man-pages/man2/socket.2.html
[send2]: https://man7.org/linux/man-pages/man2/send.2.html
[pipe7]: https://man7.org/linux/man-pages/man7/pipe.7.html
[ioctl-ns]: https://man7.org/linux/man-pages/man2/ioctl_ns.2.html
[umount2]: https://man7.org/linux/man-pages/man2/umount.2.html
[credentials7]: https://man7.org/linux/man-pages/man7/credentials.7.html
[sd-login]: https://www.freedesktop.org/software/systemd/man/latest/sd-login.html
[sd-session-active]: https://www.freedesktop.org/software/systemd/man/latest/sd_session_is_active.html
