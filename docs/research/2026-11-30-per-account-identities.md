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
    (PAGs today; Linux mechanisms) were gathered twice, independently;
  - a third family formed this view from the dossier and the repository,
    with no web access;
  - the controller checks each deciding fact at its source, and a family
    that wrote none of it reads the note refute-first. "Checked", at the
    end, records both.
- Sources allowed: man pages, the kernel's `Documentation/` tree and
  `include/uapi/linux/fuse.h`, libfuse's public headers and documentation,
  project, vendor and site documentation, and mailing-list or forum prose.
  No source code of another AFS client, of the kernel's FUSE implementation
  or of libfuse's implementation was read (ADR 0001; specifications
  register, row E70). Every statement here about another AFS client comes
  from its public documentation.
- Labels as in the [research index](README.md):
  - **INSPECTED:** a gatherer read it in the cited primary source (a man
    page, kernel or project documentation, a public header, a vendor's or a
    site's own published guidance);
  - **RELAYED:** read only in a mailing-list post, a forum thread or an
    issue thread;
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
    at tag v7.3 (protocol 7.46, row E70). Nothing below depends on a
    difference between the two, but a deciding fact is re-read at the
    registered edition.
- Nothing was mounted or run. There is no MEASURED or EXECUTED claim in
  this note.

## Answer

INFERRED from the sections below. These are findings, not a choice.

- **A PAG is a kernel-kept, inherited grouping of processes.** The clients
  in wide use keep it in kernel state: group-list entries, a kernel
  keyring, or (for the in-kernel client) the session keyring itself (§1).
  The filesystem code in the kernel reads that state for the calling
  process directly. A FUSE daemon cannot: the request tells it a uid, a gid
  and a pid, and nothing else about the caller (§2.1).
- **No mechanism found is both carried with the request and unforgeable
  within one uid.** Every per-session or per-job grouping the kernel keeps
  (session keyring, session id, audit session id, cgroup, namespaces) must
  be looked up after the request arrives, keyed by the pid, or must be
  arranged beforehand so that the request arrives on a distinguishable
  channel (a separate mount). The first kind inherits pid reuse and exit
  races (§2.2). The second kind moves the question to who may enter the
  place the mount is visible in (§2.7).
- **Groupings differ in who can change them.** A process can leave a
  session keyring, a POSIX session or (through its user manager) a systemd
  scope at will. None of these can be forced onto an unrelated process by
  another unprivileged process. The audit session id is the one grouping a
  process cannot rewrite once set (§2.5). Leaving is therefore cheap almost
  everywhere; entering someone else's group is not. Whether that is enough
  depends on the adversary, which the criteria document names.
- **PAGs themselves do not confine a hostile process of the same account,
  and are not uniform.** They can be lost by accident (`setgroups`, a
  default `sudo`), login integration for them is deprecated on one major
  distribution family, and they do not reach `systemd --user` services
  (§1.5). Sites still rely on them for a small set of behaviours (§1.4).
- **Batch systems split two ways.** Some create a PAG per job; others give
  each job its own Kerberos cache and run the token step inside the job,
  with no PAG (§1.4, §3.4).
- **macOS:** FSKit's caller context has user and group ids only. Apple's
  audit session id has login-session semantics, but no page read shows it
  reaching a filesystem extension (§6).

## 1. PAGs in the clients in wide use, and what sites rely on

Three Linux clients are covered: OpenAFS, AuriStorFS and the in-kernel
client (kafs) with its `kafs-client` tools.

### 1.1 What a PAG is

- A PAG is an identifier the client's cache manager uses to find a set of
  tokens, in place of the local uid. It comes from a counter, so it is
  unique on the machine (INSPECTED, [OpenAFS Administration Guide,
  "Identifying AFS Tokens by PAG"][adminguide-pag]; [pagsh(1)][pagsh];
  AuriStorFS says the same in its own [pagsh(1)][yfs-pagsh]).
- Tokens obtained inside a PAG belong to the PAG. Child processes inherit
  the PAG and share its tokens (INSPECTED, [pagsh(1)][pagsh];
  [Administration Guide][adminguide-pag]).
- The documented reasons for PAGs: local root can take any uid and so use
  tokens kept by uid; without a PAG all sessions of one uid share one token
  set; and a daemon run by root is otherwise anonymous to AFS (INSPECTED,
  [Administration Guide][adminguide-pag]; [pagsh(1)][pagsh]; [CMU SCS, "AFS
  Cache Manager and Authentication"][cmu-cache]).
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
  high-numbered group (INSPECTED, [Stanford UIT, 2023-04-12][stanford-web]).
- **OpenAFS on Linux also uses kernel keyrings.** The PAM module's README
  says the module creates a keyring to stand for the PAG and hold the
  tokens (INSPECTED, [pam-afs-session README, 2.6][pam-afs-readme]). The
  project's release notes list keyring fixes for PAGs on Linux (INSPECTED,
  [OpenAFS NEWS][openafs-news]; a documentation file kept in the project's
  repository, first part read only). Which representation is the default on
  current Linux is NOT VERIFIED: one gatherer found nothing that states it,
  and the other found only the two-slot description.
- **AuriStorFS:** its PAM module documents the PAG as built on Linux
  keyrings (INSPECTED, [AuriStorFS pam_afs_session(7)][yfs-pam]). Its
  maintainer says the group entries are not needed on Linux because the
  cache manager tracks PAGs with keyrings (RELAYED, [openafs-info,
  2016-11-17][altman-2016]). How its `pagsh` makes a PAG is not documented
  on the pages read (NOT VERIFIED).
- **kafs has no PAG.** A process holds a key for a cell in a keyring,
  normally its session keyring, and file operations by a possessor of the
  key use it (INSPECTED, [kernel AFS documentation][kdoc-afs];
  [kafs(7)][kafs7]; [aklog-kafs(1)][aklog-kafs]). The kstart tools make a
  new session keyring for kafs where they would make a PAG for the other
  clients (INSPECTED, [k5start(1)][k5start]; [kstart README][kstart-readme]).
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
- At login, `pam_afs_session` makes a new PAG at session open unless
  `nopag` is set, then runs an external `aklog`. A failure to make the PAG
  fails the module; a failure to get tokens is a warning. `notokens` gives
  a PAG with no tokens (INSPECTED, [pam_afs_session(5)][pam-afs-man];
  [AuriStorFS pam_afs_session(7)][yfs-pam]). The upstream package says it
  is orphaned (INSPECTED, [pam-afs-session project page][pam-afs-page]).
- For kafs: `pam_keyinit` makes a session keyring at login, `aklog-kafs`
  puts the key there, and `keyctl session` runs a command in a new session
  keyring (INSPECTED, [pam_keyinit(8)][pam-keyinit];
  [aklog-kafs(1)][aklog-kafs]; [keyctl(1)][keyctl1]). That these are the
  kafs counterparts of `pagsh` is INFERRED; no kafs page read says so.
- `k5start` and `krenew` make a PAG, or a session keyring for kafs, before
  running a command, and keep tickets and tokens renewed (INSPECTED,
  [k5start(1)][k5start]; [krenew(1)][krenew]).

**Behaviours.**

| Behaviour | What is documented | Label and source |
|---|---|---|
| Inheritance | Children inherit the PAG (OpenAFS, AuriStorFS). A session keyring is inherited across fork and kept across exec | INSPECTED, [pagsh(1)][pagsh], [AuriStorFS pagsh(1)][yfs-pagsh], [session-keyring(7)][session-keyring] |
| Set-uid programs | A set-uid program run inside a PAG can use the PAG's token. A session keyring is kept across a set-uid exec | INSPECTED, [CMU SCS][cmu-cache], [session-keyring(7)][session-keyring], [kernel keys documentation][kdoc-keys] |
| One per process | A process is in one PAG at a time | INSPECTED, [Stanford UIT][stanford-web] |
| One token per cell | A PAG holds one token per cell, and tokens for many cells. A second identity in the same cell needs a second PAG, or the new token replaces the old | INSPECTED, [Administration Guide][adminguide-pag], [OpenAFS User Guide][userguide-20], [klog(1)][klog] |
| No switching | Nothing, root included, can move an existing process into another PAG; a PAG is entered when it is made | RELAYED, [openafs-info, 2016-11-17][altman-2016] |
| `tokens`, `unlog` | AuriStorFS documents that inside a PAG `tokens` shows only the PAG's tokens and `unlog` discards only those. The OpenAFS pages for the two commands do not mention PAGs | INSPECTED, [AuriStorFS tokens(1)][yfs-tokens], [AuriStorFS unlog(1)][yfs-unlog]; INFERRED from absence, [tokens(1)][tokens], [unlog(1)][unlog] |
| Logout | The PAM module deletes the session's tokens at close unless `retain_after_close`. The User Guide says logging out does not by itself destroy tokens. The difference is the PAM configuration | INSPECTED, [pam_afs_session(5)][pam-afs-man], [User Guide][userguide-33] |
| End of life | OpenAFS: a PAG expires two hours after its tokens expire or are discarded. AuriStorFS: the kernel module cleans up when the PAG's last process exits. kafs: a session keyring goes when its last process exits, and PAM may revoke it at logout | INSPECTED, [Administration Guide][adminguide-pag], [AuriStorFS pam_afs_session(7)][yfs-pam], [session-keyring(7)][session-keyring] |
| Token lifetime | Never longer than the Kerberos ticket it came from; sites publish 10, 18 and 25 hours | INSPECTED, [User Guide][userguide-20], [MIT CSAIL][csail-afs], [Edinburgh Informatics][edinburgh], [CMU SCS][cmu-auth] |

**`su` and `sudo`.** There is no single documented behaviour.

- A group-list PAG can be lost when a process sets its group list and no
  room is left to put the PAG back (RELAYED, [openafs-info,
  2005-04-04][hutzelman-2005]).
- `sudo` by default sets the group list to the target user's groups, and
  the option that keeps the caller's list is off by default (INSPECTED,
  [sudoers manual][sudoers]). That this drops a group-list PAG is INFERRED.
- A 2002 post reports that a `sudo` which prompted for a password made a
  new PAG without tokens, and one that did not prompt kept the old PAG
  (RELAYED, [openafs-devel, 2002-03-27][atkins-2002]).
- A session keyring survives a set-uid exec, and `pam_keyinit` is
  documented as not for use by `su`, so that keys reach the new context
  (INSPECTED, [session-keyring(7)][session-keyring];
  [pam_keyinit(8)][pam-keyinit]). That a keyring-kept PAG or a kafs key
  therefore survives `su` is INFERRED.
- A site's procedure for an administrator's identity says not to use
  `sudo` for it (INSPECTED, [OpenDev system-config, AFS][opendev]).
- Current OpenAFS behaviour across `sudo`, as project or site
  documentation, is NOT VERIFIED.

### 1.4 What sites rely on

Each row is a reliance found in public documentation. A reliance not stated
there is marked INFERRED.

| Reliance | Evidence | Label |
|---|---|---|
| Each login of one account is kept apart | The PAM module isolates each login in its own PAG; a site says each login is in a separate PAG; a site says sessions of one user can hold different token sets | INSPECTED, [pam-afs-session README][pam-afs-readme], [Stanford UIT][stanford-web], [CMU SCS][cmu-cache] |
| An administrator's second identity for the same cell | A site's procedure: `pagsh`, a private Kerberos cache, the administrative principal, `aklog`; then `unlog`, destroy the cache and leave. Another site says caches and PAGs let a user work with different identities at once. A 2009 post describes a wrapper that does the same | INSPECTED, [OpenDev][opendev], [MPCDF][mpcdf]; RELAYED, [openafs-info, 2009-02-13][info-2009]. One gatherer found no site page stating this and marked it INFERRED from the one-token rule; the other found the pages cited here. Both are kept: the reliance is INSPECTED at two sites |
| Per-job credentials in a batch system, with a PAG | LSF creates a separate PAG for a job and its helper processes, and runs `aklog` after each ticket renewal. Grid Engine runs the job and its shepherd inside `pagsh` when configured to | INSPECTED, [IBM Spectrum LSF 10.1.0][lsf-afs], [sge_conf(5)][sge-conf] |
| Per-job credentials, without a PAG | HTCondor gives a job a copy of the user's Kerberos cache in its sandbox and keeps the cache and an AFS token refreshed; its page does not mention PAGs. A Slurm site recipe gives each job its own cache and runs the Kerberos and token steps in the job. Slurm has no AFS support of its own; a third-party helper forwards Kerberos credentials, and `aklog` must still run on each node | INSPECTED, [HTCondor manual][htcondor], [CERN batch documentation][cern-batch], [PSI Slurm guide, 2022][psi-slurm], [Slurm related software][slurm-related], [ENEA workshop slides, 2024][enea]. Where HTCondor keeps the job's token (a PAG, a session or the uid) is NOT VERIFIED |
| A background job that outlives logout | A site wraps the job in `pagsh` so logout does not take its tokens; sites document `k5start`, `krenew` and local wrappers for long jobs | INSPECTED, [UMD physics, 2006][umd], [MIT CSAIL long-running jobs][csail-long], [Pittsburgh CS][pitt], [Edinburgh Informatics][edinburgh] |
| A service with its own identity | Sites start the service and `k5start` inside `pagsh`, so the service does not share tokens with other processes of its uid, and a restart by a logged-in user does not run it with that user's tokens | INSPECTED, [Stanford UIT][stanford-web], [Stanford UIT, automated authentication][stanford-srvtabs], [CMU SCS, daemons][cmu-daemons] |
| Scheduled jobs | Sites say cron jobs cannot use the user's tokens and need a keytab with `k5start` | INSPECTED, [Dartmouth RC][dartmouth], [Edinburgh Informatics][edinburgh] |
| A service acting for several users | A maintainer says such a service keeps the users' tokens itself and installs the right one before each operation, because a PAG holds one token per cell. A web-server module is described as switching AFS users per request | RELAYED, [openafs-info, 2016-11-17][altman-2016], [openafs-info, 2017-07-11][edgecombe-2017]. One gatherer found no documentation of this at all. NOT VERIFIED beyond the posts |
| Containers each with their own tokens | A 2015 thread reports tokens shared across containers, with the view that they should not be if the container is the boundary | RELAYED, [openafs-info, 2015][info-2015] |

PBS: no vendor documentation of AFS tokens for jobs was found. A forum
thread describes a site's own changes (RELAYED, [OpenPBS community,
2016–2018][openpbs]). NOT VERIFIED as a supported feature.

### 1.5 Limits that projects and sites document

- **Scarce slots.** A group-list PAG uses two group slots, and `pagsh`
  fails when none are free (INSPECTED, [pagsh(1)][pagsh]). AuriStorFS says
  PAG support can be capped by local resources (INSPECTED, [AuriStorFS
  pagsh(1)][yfs-pagsh]).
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
- **Deprecated login integration.** The Red Hat `pam_krb5` module could
  make a PAG and get tokens; it is deprecated, and the SSSD migration guide
  lists its AFS features, a PAG-only module and that package's `pagsh` as
  having no replacement (INSPECTED, [pam_krb5(8)][pam-krb5]; [SSSD,
  "Migrating from pam_krb5"][sssd-migration]).
- **No PAGs on macOS.** The PAM module's default there is `nopag`
  (INSPECTED, [pam_afs_session(5)][pam-afs-man]).
- **Persistent sessions lose tokens.** Users of `screen` lost access after
  logout; a site's `tmux` wrapper must be the first `tmux` server on the
  machine or renewal fails (RELAYED, [openafs-info, 2009-02-13][info-2009];
  INSPECTED, [MIT CSAIL][csail-long]).
- **Output files before the token.** A Slurm site had to change the
  scheduler so that `aklog` runs before the job's output files on AFS are
  made, and needed the token in the step daemon too (INSPECTED, [ENEA
  slides][enea]; RELAYED, [Auks issue 15][auks-15]).
- **Key-based ssh logins get no tokens** (INSPECTED, [Edinburgh
  Informatics][edinburgh]).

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
  effective, saved or current filesystem uids (INSPECTED,
  [setfsuid(2)][setfsuid]). That an ordinary process cannot make the header
  show a uid it does not hold is INFERRED.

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
passes them with most requests and that the ids can be zero. Both read
correctly against the primary sources, at different levels (INFERRED from
the facts above):

- as a statement about the layout, DES-022 holds: the three fields are in
  the header of every request;
- as a statement about meaning, the fields name the caller only where the
  request has one that the kernel can express to the daemon. Requests the
  kernel issues for its own reasons (writepage is the documented case),
  callers in a namespace the daemon's cannot express, and idmapped mounts
  without a mapping carry zero or an invalid value instead.

So "the fields are present in every request; their values identify the
caller on most" is the reading this note uses. A zero uid in the header is
therefore not by itself evidence that root is calling. ADR 0004 already
treats reads and writes that arrive without a caller through the handle
(C13). The two repository texts need no change of substance; the driverless
note's "ids can be zero" matches libfuse's wording for all three fields.

**The extensions.**

| Extension | What it carries | When | Label and source |
|---|---|---|---|
| Security context (init flag, protocol 7.36) | The caller's security label or labels | On create, mkdir, symlink and mknod only | INSPECTED, [FUSE protocol header][fuse-h] |
| Supplementary group (init flag, protocol 7.38) | One group, the one that matches the parent directory, in a structure that could hold a list | On create, mkdir, symlink and mknod | INSPECTED, [FUSE protocol header][fuse-h] |
| Extension length field (7.38) | The size of whatever extensions follow | In the header | INSPECTED, [FUSE protocol header][fuse-h] |
| Idmapped mounts (7.41) | Changes what the header's uid and gid mean | When the daemon enables it | INSPECTED, [FUSE protocol header][fuse-h] |

- Both are opt-in at initialisation. That the kernel sends them only after
  the daemon asks is INFERRED from their being init flags.
- Which requests, if any, carry a full group list in the groups extension
  is NOT VERIFIED: the header names the type and the structure only, and
  the flag's comment says a single group.
- libfuse still documents that the kernel passes no group list, and reads
  the caller's groups from `/proc` by thread id (INSPECTED,
  [fuse.h][libfuse-fuse-h]; [fuse_lowlevel.h][fuse-lowlevel-h]). ADR 0004's
  claim record has the same fact (DRV-065).
- The kernel releases that match protocols 7.36, 7.38 and 7.41 were not
  found in permitted sources (NOT VERIFIED).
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
- The kernel decides whether another process may use an unprivileged mount
  by a test like the one for ptrace (INSPECTED, [kernel FUSE
  documentation][kdoc-fuse]). Every ordinary process of the owner's uid
  passes it, so a mount owned by an account is not by itself a boundary
  between that account's sessions (INFERRED).
- `allow_other` reaches only users in the mount's user namespace or a
  descendant (INSPECTED, [kernel FUSE documentation][kdoc-fuse]).
- Permission checks are the daemon's unless the mount asks the kernel to
  check modes first (INSPECTED, [fuse_lowlevel.h][fuse-lowlevel-h];
  [fuse(4)][fuse4]).
- libfuse's README records a kernel caching issue it calls known and
  unfixed: without the kernel's own permission checks, the result of the
  first check on a directory entry is cached and reused (INSPECTED as a
  project statement, [libfuse README][libfuse-readme]; not checked against
  the kernel). The kernel's caches sit above the daemon and are keyed
  without any notion of a scope (INFERRED). #275's finding F10 is this
  question.

### 2.2 Looking the caller up by pid: `/proc` and pidfd

Any grouping not in the header must be found from the pid after the
request arrives.

- **What can be read.** `/proc/<pid>/stat` gives the process group, the
  POSIX session and the start time; `/proc/<pid>/status` gives the thread
  group id, the four uids and gids, the group list and the ids in each pid
  namespace (INSPECTED, [proc_pid_stat(5)][proc-stat];
  [proc_pid_status(5)][proc-status]).
- **Who may read.** Many `/proc` files are gated by the ptrace access
  check: the target's real, effective and saved ids must match the
  reader's, or the reader needs a capability; a target that is not dumpable
  is refused (INSPECTED, [ptrace(2)][ptrace]). Some fields of `stat` read
  as zero when the check fails (INSPECTED, [proc_pid_stat(5)][proc-stat]).
  The rule for `status`, `loginuid` and `sessionid` is not stated on the
  pages read (NOT VERIFIED).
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
  `pam_keyinit` gives a login a new one, with the stated aim of keeping
  keys of one session from another session of the same user (INSPECTED,
  [pam_keyinit(8)][pam-keyinit]). The keyring interface dates from Linux
  2.6.10 (INSPECTED, [keyctl(2)][keyctl2]).
- **Leaving.** Any process can replace its own session keyring with a new
  empty one; no capability is mentioned (INSPECTED for the operation,
  [KEYCTL_JOIN_SESSION_KEYRING][keyctl-join]; INFERRED for "no privilege").
- **Joining.** A named keyring can be joined by a process with search
  permission on it. An anonymous one cannot be joined by name (INSPECTED,
  [keyctl(1)][keyctl1]). A process can replace its parent's session
  keyring, under conditions: same ids, a single-threaded parent that is
  not set-id (INSPECTED, [KEYCTL_SESSION_TO_PARENT][keyctl-parent], since
  2.6.32). There is no way to push a keyring onto an unrelated process
  (INFERRED from the operation list, [keyctl(2)][keyctl2]).
- **Reading by another process of the uid.** Access is by permission mask:
  possessor, user, group, other. New keys get all user permissions
  (INSPECTED, [kernel keys documentation][kdoc-keys];
  [keyrings(7)][keyrings]). One gatherer concludes that a same-uid process
  that learns a key's serial number can use the user rights, so keyrings
  group processes but do not hide keys within a uid (INFERRED). The other
  says this turns on the mask of the keyring `pam_keyinit` makes, which it
  could not find (NOT VERIFIED). Both are kept. It matters only to a design
  that stores a secret in the keyring, which C42 point 1 already rules on
  for tokens.
- **What a daemon can learn.** No operation takes a pid and returns that
  process's keyring; the special keyring ids refer to the caller (INSPECTED
  for the scoping, [kernel keys documentation][kdoc-keys]; INFERRED for the
  absence, both gatherers). A FUSE daemon therefore cannot ask which
  session keyring a requester has (INFERRED).
- **The one kernel path that names the requester's keyrings** is the
  request-key upcall: the kernel starts a helper and gives it the ids of
  the calling process's keyrings (INSPECTED, [request_key(2)][request-key];
  [kernel request-key documentation][kdoc-request-key]). It is triggered by
  a kernel filesystem or service asking for a key. A FUSE daemon has no
  such trigger of its own (INFERRED). What the helper runs as is not stated
  (NOT VERIFIED).
- **Lifetime.** A session keyring is destroyed when its last process exits
  (INSPECTED, [session-keyring(7)][session-keyring]). Whether a serial
  number can then be reused was not gathered (NOT VERIFIED; #275's F7).
- **`systemd --user`.** User-manager processes are reported not to share
  the login's session keyring (RELAYED, [openafs-info,
  2022-08-28][altman-2022]).

### 2.4 POSIX sessions and process groups

- Any process that is not a group leader can start a new session with
  `setsid`; no privilege is needed (INSPECTED, [setsid(2)][setsid]).
- No call makes a process a member of an existing session (INFERRED from
  [setsid(2)][setsid] and [setpgid(2)][setpgid]). So a session can be left
  at will and cannot be entered from outside.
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
- **Who can change it.** The kernel's ABI file says: while unset, no
  permission is needed to set it; once set, changing it needs an audit
  capability; a host can make it immutable once set (INSPECTED, [kernel
  ABI, procfs-audit_loginuid][kabi-loginuid], read from a mirror of the
  kernel's `Documentation/ABI`; [auditctl(8)][auditctl]). So a process
  started outside any PAM entry point can set an arbitrary login uid once
  (INFERRED).
- **The session id.** `/proc/<pid>/sessionid` is read-only and is assigned
  by the kernel, serially, with each new login (INSPECTED, [kernel
  ABI][kabi-loginuid]). That children inherit it is not stated there (NOT
  VERIFIED). A process cannot write it (INSPECTED, same file). Whether an
  unprivileged process can cause itself to get a fresh one by setting an
  unset login uid is INFERRED as possible and NOT VERIFIED.
- systemd-logind reuses the audit session id as its session id when
  auditing is on (INSPECTED, [systemd-logind.service(8)][logind]).
- It tracks the login across `su` and `sudo` (INSPECTED, [audit login
  lifecycle specification][audit-spec]). So an administrator's `su` to a
  second role stays in the first login's audit session (INFERRED).
- Limits: it needs auditing in the kernel and a PAM stack that sets it; in
  a user namespace the PAM module may do nothing (INSPECTED,
  [pam_loginuid(8)][pam-loginuid]). Batch jobs started by a scheduler
  daemon have whatever the daemon had (INFERRED). Reading it means a
  `/proc` read by pid, with §2.2's limits.

### 2.6 cgroups, systemd scopes and logind sessions

- **Membership.** In cgroup v2 a process is in exactly one cgroup, all its
  threads with it; a child starts in its parent's cgroup (INSPECTED, [kernel
  cgroup v2 documentation][kdoc-cgroup]). cgroup v2 has been official since
  Linux 4.5 (INSPECTED, [cgroups(7)][cgroups7]).
- **Moving.** A process is moved by writing its pid to the destination's
  membership file. That needs write access to the destination's file and
  to the common ancestor's. A delegate may arrange processes inside its
  subtree and cannot move them in from, or out to, elsewhere (INSPECTED,
  [kernel cgroup v2 documentation][kdoc-cgroup]).
- **Login sessions.** `pam_systemd` registers a login with logind and
  makes a scope for it under the user's slice. logind makes one slice per
  user and one scope per concurrent session (INSPECTED,
  [pam_systemd(8)][pam-systemd]; [systemd-logind.service(8)][logind]). A
  session id is given once per boot (INSPECTED, [pam_systemd(8)][pam-systemd]).
- **Scopes.** A scope groups processes that something else started; it has
  no main process and lives while it has one (INSPECTED,
  [systemd.scope(5)][systemd-scope]). `systemd-run --scope` makes one, also
  through the user's own manager with `--user` (INSPECTED,
  [systemd-run(1)][systemd-run], since systemd 206).
- **The user manager is shared.** One user manager serves all of a user's
  sessions (INSPECTED, [systemd-logind.service(8)][logind]). Lingering
  keeps it after logout (INSPECTED, [loginctl(1)][loginctl]). So user
  services, timers and anything started through the user's manager sit
  outside every login's scope (INFERRED; #275's F4 and P5).
- **Leaving and entering.** A process can ask its user manager for a new
  scope and so leave the login's scope (INFERRED from
  [systemd-run(1)][systemd-run] and delegation). Whether a user can move a
  process of theirs from one login scope into another turns on write access
  to the common ancestor, which for two session scopes is the user's slice
  (INSPECTED for the rule, [kernel cgroup v2 documentation][kdoc-cgroup]);
  who owns those files on a tier-1 host is NOT VERIFIED and needs a
  measurement. No systemd page read says whether scopes are or are not a
  security boundary within one user (NOT VERIFIED; one gatherer infers
  they are not).
- **What a daemon can learn.** `/proc/<pid>/cgroup` by pid, with §2.2's
  limits; a cgroup namespace changes what that file shows (INSPECTED,
  [cgroup_namespaces(7)][cgroup-ns], since Linux 4.6).
- **Lifetime.** When a session ends its scope may be abandoned, not
  killed, depending on logind's configuration (INSPECTED,
  [logind.conf(5)][logind-conf]). Processes can outlive the login in its
  old scope (INFERRED).
- **Without systemd** `pam_systemd` does nothing (INSPECTED,
  [pam_systemd(8)][pam-systemd]). A batch system may manage cgroups itself,
  and one vendor says `pam_systemd` conflicts with its own cgroup handling
  (INSPECTED, [IBM Spectrum LSF, PAM configuration][lsf-pam]).

### 2.7 Namespaces, and a mount per scope

A different shape: instead of asking who the caller is, arrange that each
scope reaches the daemon through its own FUSE mount, so the mount the
request arrives on names the scope.

- **Mount namespaces** give each namespace its own list of mounts; a child
  namespace starts with a copy of its parent's (INSPECTED,
  [mount_namespaces(7)][mount-ns], since Linux 2.4.19).
- **Making one** needs a capability, which an unprivileged process gets by
  first making a user namespace (INSPECTED, [unshare(2)][unshare2];
  [user_namespaces(7)][user-ns], unprivileged since Linux 3.8). Inside it
  the process's ids are remapped, and only its own uid can be mapped
  without privilege (INSPECTED, [user_namespaces(7)][user-ns]). Whether a
  distribution restricts unprivileged user namespaces is not in the man
  page (NOT VERIFIED).
- **Entering one** needs a capability over the target's user namespace
  (INSPECTED, [setns(2)][setns]). An unprivileged process cannot enter a
  mount namespace made by root. For one made inside the same user's own
  user namespace, whether another process of that uid can enter is NOT
  VERIFIED and is the deciding question for this shape.
- **Propagation.** On systemd hosts mounts are shared by default, so a
  mount made in a new namespace is private only if propagation was made
  private first; `unshare(1)` does that by default (INSPECTED,
  [mount_namespaces(7)][mount-ns]; [unshare(1)][unshare1]).
- **Who can make the FUSE mount.** An unprivileged user mounts through
  `fusermount3`, a privileged helper, on a mount point they can write to
  (INSPECTED, [kernel FUSE documentation][kdoc-fuse];
  [fusermount3(1)][fusermount3]; [mount.fuse3(8)][mount-fuse3]). The pages
  disagree on how the helper is installed, set-uid root or set-gid to a
  `fuse` group; both gatherers report it and neither resolved it. That the
  helper mounts into the caller's namespace is INFERRED by one gatherer and
  NOT VERIFIED by the other.
- **FUSE inside a user namespace.** A project man page dates it to Linux
  4.18 (INSPECTED, [fuse-overlayfs(1)][fuse-overlayfs]). The kernel's FUSE
  page presupposes it. `user_namespaces(7)`'s list of filesystems mountable
  there does not name FUSE (INSPECTED, [user_namespaces(7)][user-ns]). NOT
  VERIFIED from kernel documentation.
- **What the daemon would see.** Requests from inside a pid or user
  namespace may show zero ids (§2.1). A per-scope mount would then identify
  the scope by the connection, while the uid in the header may no longer
  identify the account (INFERRED). C8 point 1 mints a caller from the
  header's uid, so this is where a per-mount design meets a Firm decision;
  the criteria document traces it (#275's F13 and F24).
- **The path.** A scope's processes need the mount at `/afs`. Covering the
  host's `/afs` inside a namespace is a mount operation there (INFERRED).
  ADR 0004's L3 and L7 decide how `/afs` is mounted today; the trace
  belongs to the criteria.
- **Inherited by children; not left by accident.** A child starts in its
  parent's namespaces, and a namespace lives while a process is in it
  (INSPECTED, [namespaces(7)][namespaces]). Leaving one means entering
  another, which needs the capabilities above (INFERRED from
  [setns(2)][setns]). Programs that enter the host's namespaces, such as a
  container runtime's helper, need privilege to do so (INFERRED).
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

### 2.9 A connection the process opens itself

Not gathered as a cluster, so only what the repository already holds:

- on the control endpoint the daemon takes the caller from the socket's
  peer credentials, fixed when the connection is made (INSPECTED, ADR 0004
  C8 point 1, C45; [local-ipc.md](../specs/local-ipc.md) 5.6.3);
- a token is bound to the context the operating system attests for the
  connection that delivered it (INSPECTED, ADR 0004 C40 point 4).

A peer credential names a process at connection time, with no pid lookup
race for that instant (INFERRED). It does not by itself tie later
filesystem requests to that process: those still arrive with a uid, a gid
and a pid. Primary-source facts for the peer-credential and
descriptor-passing interfaces, including whether a process reference can be
received with them and from which kernel, were not in the dossier (NOT
VERIFIED here; ADR 0005 rows 13 and 14 hold what is decided).

### 2.10 Side by side

Every cell restates a labelled claim above; the label is in the
subsection.

| Mechanism | Reaches the daemon | A process of the uid can leave it | Can be forced onto, or entered by, another process of the uid | Races and reuse | Needs |
|---|---|---|---|---|---|
| Header uid, gid, pid | In every header; names the caller on most requests | Not applicable: one uid | Not applicable | pid reuse; thread ids; zero values | Any FUSE |
| Header extensions | Label and one group, on creates only | — | — | — | Protocol 7.36, 7.38 |
| `/proc` by pid | By lookup; access rules for another uid open | Can hide (not dumpable; `hidepid` host-wide) | — | Exit and reuse before the lookup; pidfd fixes only what follows | pidfd: Linux 5.3; per thread: 6.9 |
| Session keyring | No lookup by pid exists | Yes, at will | Named: by search permission. Anonymous: no. Parent only, under conditions | Destroyed with last process; serial reuse not gathered | Linux 2.6.10 |
| POSIX session | By `/proc` or `getsid` | Yes, at will | No call to join | The id is a pid | POSIX |
| Audit session id | By `/proc`; access rule open | Not once set; while unset, open | Not writable | Per boot counter; inheritance by children unsourced | Auditing in the kernel and PAM |
| logind session scope / cgroup | By `/proc`; cgroup namespaces change the view | Yes, through the user manager | By write access to the common ancestor: unmeasured | Scope can outlive the login; user services are outside | cgroup v2 (4.5); systemd |
| Mount per namespace | By which mount the request arrives on | Needs the capability to enter another | Needs a capability over the target's user namespace: same-uid case unverified | Header ids may read zero | User namespaces 3.8; FUSE there 4.18 (one source) |
| Group list | No (one group on creates) | By `setgroups`, with privilege | Needs privilege | — | — |

### 2.11 Version floors gathered

INSPECTED at the pages cited above unless marked. keyctl 2.6.10; session
keyring to parent 2.6.32; mount namespaces 2.4.19; pid namespaces 2.6.24
([clone(2)][clone]); unprivileged user namespaces 3.8; `hidepid` 3.3;
cgroup v2 4.5; cgroup namespaces 4.6; pidfd signalling 5.1; `pidfd_open`
5.3; per-thread pidfd 6.9; `systemd-run --scope` systemd 206. FUSE in a
user namespace: 4.18, one project man page. FUSE protocol 7.36, 7.38 and
7.41: kernel releases NOT VERIFIED. The tier-1 Linux rows are ADR 0004's
L37; which kernel and systemd each ships was not gathered.

## 3. Login-integration routes (P10)

P10 of #275 names four kinds of route. The dossier gathered the system
facts each rests on. It did not gather the security history of PAM
modules, or `pam_exec`'s own page; those are open points below.

### 3.1 What the login paths offer

- **PAM session modules are where logins are set up.** sshd runs PAM
  account and session modules for every authentication type when `UsePAM`
  is on; it is off by default in the portable release (INSPECTED,
  [sshd_config(5)][sshd-config]). `sudo` opens a PAM session and sets
  credentials for the target user by default (INSPECTED, [sudoers
  manual][sudoers]). `su` uses PAM for authentication, account and session
  (INSPECTED, [su(1)][su]). No non-PAM hook for a session's credentials is
  documented on those pages (INFERRED).
- **The modules already in a typical session stack** each make one of
  §2's groupings: `pam_keyinit` (session keyring), `pam_loginuid` (audit
  login uid), `pam_systemd` (logind session and scope). Each provides the
  session type only (INSPECTED, [pam_keyinit(8)][pam-keyinit];
  [pam_loginuid(8)][pam-loginuid]; [pam_systemd(8)][pam-systemd]).
- **`su` and `sudo` are treated differently by those modules.**
  `pam_keyinit` and `pam_loginuid` are documented as not for them
  (INSPECTED, same pages). On systemd hosts `su --login` does not make a
  real session (INSPECTED, [su(1)][su]).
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
  the cache is not documented there (NOT VERIFIED). A key-based login
  brings no Kerberos credentials (INSPECTED, [Edinburgh
  Informatics][edinburgh]).

### 3.2 The four routes, with what was gathered

| Route | Facts gathered | Not gathered |
|---|---|---|
| IronAFS's program run by `pam_exec` | O36 point 3 already documents this route for sites (INSPECTED, ADR 0004). PAM session modules run inside the login program, before it changes to the user (INFERRED from the pages in §3.1) | `pam_exec`'s page: what the command runs as, what it is given, how failure and timeouts are handled. NOT VERIFIED here |
| A small PAM module in Rust, handing the session to an unprivileged agent | A PAM module is code loaded into the login program (sshd, `sudo`, `su`, the display manager), which runs privileged at that point (INFERRED from §3.1). #275 states the research claim that a Rust module still needs `unsafe` at the PAM interface; nothing gathered confirms or refutes it (NOT VERIFIED) | The PAM module interface itself; advisories for PAM modules of this kind; the dump state of the hosting process (#275's F17) |
| Following logind's session events from a per-user service, no code in the login path | logind signals when a user or session appears and ends, and documents lingering (INSPECTED, ADR 0004 C41 "Why", citing logind's bus interface). The session's scope and leader exist once `pam_systemd` has run (INSPECTED, [pam_systemd(8)][pam-systemd]). The per-user service is in the user manager, outside every session scope, and shared by the user's sessions (INSPECTED, [systemd-logind.service(8)][logind]) | Whether an unprivileged listener learns of a session before that session's first process can touch `/afs`: INFERRED that it does not, since nothing blocks the login on a listener. NOT VERIFIED. This is #275's F1 |
| Batch schedulers' own hooks | §3.4 | — |

Two existing routes outside the four, for comparison:

- **A wrapper the user runs**, as `pagsh`, `keyctl session`, `k5start` and
  `systemd-run --scope` are (§1.3, §2.6). No code in the login path; the
  scope starts where the user starts it (INFERRED).
- **A distribution's PAM profile mechanism** is how a packaged session
  module is switched on and off on Debian and Ubuntu (§5).

### 3.3 Failure behaviour of the existing module

`pam_afs_session` fails the session if the PAG cannot be made, and only
warns if tokens cannot be had (INSPECTED, [pam_afs_session(5)][pam-afs-man]).
That is the one documented precedent for P10's question of what a login
does when its scope cannot be made. What a login does when a session
module blocks was not gathered (NOT VERIFIED).

### 3.4 Batch schedulers

There is no common pattern.

| Scheduler | Hook, and what it runs as | Credential route documented | Label and source |
|---|---|---|---|
| Slurm | `Prolog` on the node as the daemon's user, normally root. `TaskProlog` as the job's user, and it can set variables for the task. Plugin hooks run in the job's user context just before the task starts, and one runs before privileges are dropped | None of its own. A third-party helper forwards Kerberos credentials; sites run `aklog` in the job | INSPECTED, [Slurm prolog and epilog guide][slurm-prolog], [Slurm SPANK][slurm-spank], [Slurm related software][slurm-related], [ENEA slides][enea] |
| HTCondor | The submit side stores the user's credential; a per-machine monitor running as root refreshes it; the starter copies a cache into the job's sandbox and sets its location for the job | Per-job Kerberos cache and an AFS token; no PAM | INSPECTED, [HTCondor manual][htcondor] |
| LSF | Either PAM limits with the job outside the PAM session, or a PAM session that the job's helper is started into | A PAG per job; `aklog` after each renewal | INSPECTED, [IBM Spectrum LSF, PAM configuration][lsf-pam], [IBM Spectrum LSF, AFS][lsf-afs] |
| Grid Engine | A configured command the job and its shepherd run inside | `pagsh` as that command; token set and extend commands | INSPECTED, [sge_conf(5)][sge-conf] |
| PBS Professional | Prologue and epilogue run as root and are not part of the job's session; hooks replace them | None found. What a hook runs as is NOT VERIFIED | INSPECTED, [PBS Professional Administrator's Guide][pbs-admin] |

- A scheduler's job is already a kernel grouping on most systems: a cgroup
  the scheduler made, a session, sometimes a PAM session (INFERRED from
  the rows above and §2.6).
- The token step must run in the job's own context, and the scheduler's
  own daemons may need the token too, for output files (INSPECTED, [ENEA
  slides][enea]; RELAYED, [Auks issue 15][auks-15]).
- Hooks that run as root are privileged code per job (P13 of #275);
  hooks that run as the user are inside the job and can be skipped by
  nothing but the scheduler (INFERRED).

## 4. What other filesystems with per-user credentials do

| Filesystem | How a request is tied to a credential | Label and source |
|---|---|---|
| NFS with Kerberos (kernel client) | Per uid. A daemon finds the user's Kerberos cache by a file name built from the uid, in fixed directories; uid 0 uses the machine's credential. No per-session notion is documented | INSPECTED, [nfs(5)][nfs5], [rpc.gssd(8)][rpc-gssd] |
| CIFS `multiuser` (kernel client) | Per uid, on one mount. The upcall helper looks in the calling process's environment for the Kerberos cache location, never for uid 0. NTLM credentials are kept in the user's session keyring | INSPECTED, [mount.cifs(8)][mount-cifs], [cifs.upcall(8)][cifs-upcall], [cifscreds(1)][cifscreds] |
| Lustre with Kerberos (kernel client) | Per user, through a request-key upcall on each node | INSPECTED, [Lustre wiki][lustre]; that it is keyed by uid and not by session is INFERRED |
| CephFS | Per client key, not per local user | INSPECTED, [CephFS client authentication][ceph-auth] |
| EOS (FUSE) | Per calling process, with a tool that binds the current Linux session to a credential file, so one user can hold several identities. A process whose session is not bound is refused, or mapped to `nobody`. The tool does not check that the file is valid | INSPECTED, [EOS FUSE client documentation][eos-fuse], [EOS fusex README][eos-readme]. How the daemon finds the caller's binding is NOT VERIFIED (the papers that describe it could not be read) |
| CernVM-FS (FUSE) | The daemon passes the caller's uid, gid and pid to a helper process, which returns a decision and may return a credential. Decisions are cached for the session that contains the calling pid | INSPECTED, [CernVM-FS client plug-ins][cvmfs] |
| XRootD's FUSE client | One identity for the mount by default; per-caller identity only with a shared-key scheme | INSPECTED, [xrootdfs(1)][xrootdfs] |
| sshfs, rclone mount (FUSE) | One identity for the whole mount | INSPECTED, [sshfs(1)][sshfs], [rclone mount][rclone] |
| OpenAFS's and AuriStorFS's FUSE variants | Both list an experimental FUSE build of the cache manager. The pages say nothing about PAGs there | INSPECTED, [AuriStorFS afsd(8)][yfs-afsd]; NOT VERIFIED for PAG handling |

What this shows (INFERRED):

- kernel clients that want per-user credentials stop at the uid, or use
  the request-key upcall, which a FUSE daemon does not have (§2.3);
- the two FUSE filesystems that go below the uid both do it by looking the
  caller's pid up after the request (EOS, CernVM-FS), with a POSIX session
  as the unit, and one of them documents that its binding is not checked.
  Neither page claims this resists a hostile process of the same uid;
- reading the caller's environment for a credential location is done by
  one kernel helper and avoided for root. C40 point 5 already rules that
  the daemon never reads a user's credential cache;
- most FUSE filesystems do not attempt per-caller credentials at all.

Kerberos caches, for the "which credentials does a scope hold" half of the
question (P11 of #275): the cache is chosen by an environment variable,
then by configuration, then by a built-in default; cache types include
per-uid files, kernel keyrings (including a per-session form) and a daemon
that checks its client's uid (INSPECTED, [MIT Kerberos, credential
cache][mit-ccache]; [sssd-kcm(8)][sssd-kcm]). The administrator's-identity
procedures in §1.4 all set a private cache location for the second
identity (INSPECTED, [OpenDev][opendev]).

## 5. How sites would deploy an optional feature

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
  by hand, with no PAG and no PAM step (INSPECTED, [CERN ABP computing
  guide][cern-abp]). Sites differ on whether they use PAGs at all.

**What the host already configures.**

- FUSE policy is host configuration: whether users may pass `allow_other`,
  and how many mounts a user may make, 1000 by default (INSPECTED,
  [mount.fuse3(8)][mount-fuse3]).
- systemd offers templated units (one instance per name) and socket units
  that start an instance per connection (INSPECTED,
  [systemd.unit(5)][systemd-unit]; [systemd.socket(5)][systemd-socket]). Of
  five filesystem packages looked at on one Debian release, none ships a
  socket unit; one FUSE client ships a per-mount template (INSPECTED,
  [Ceph, mount using FUSE][ceph-fuse]; INFERRED from the packages' file
  lists).
- A user service cannot change its identity (INSPECTED,
  [systemd.exec(5)][systemd-exec]).

**Distribution shape.**

- The existing clients' packaging differs across the Debian, Red Hat and
  SUSE families: unit and init script and a configuration directory on
  Debian; a unit and a `sysconfig` file on the RPM side, from a third-party
  repository; kernel-module packages tied to a kernel release on SUSE
  (INSPECTED, [Debian file list, openafs-client][deb-openafs]; [OpenAFS
  wiki, RPM installation][openafs-rpm]; [openSUSE pagsh(1)][suse-pagsh];
  the comparison INFERRED). That the Red Hat family's own repositories do
  not ship the client is INFERRED from the instruction to get it elsewhere.
- On the Red Hat family the PAM route for PAGs has no supported
  replacement (§1.5). A site there that wants per-login separation today
  has no packaged module for it (INFERRED).

**What this means for an optional, off-by-default feature (INFERRED).**

- Sites are used to enabling PAG behaviour per entry point (this PAM
  service, this scheduler), not per host. #275's P14 asks for a per-host
  administrator policy. The two are compatible only if the per-host policy
  is the gate and the entry points are what it gates.
- Where login integration is a PAM entry, sites enable and disable it with
  the distribution's own tool, and an upgrade must not re-enable it.
- A display-manager login is the documented hard case for anything tied
  to the login's own process tree, because the user manager is outside it.
- A second identity for an administrator is, in every published procedure
  found, a deliberate act by the user (run a wrapper, authenticate, leave).
  Per-job credentials are set up by the scheduler. Neither needs every
  login on the host to be scoped.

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
  process's life (RELAYED, Apple Developer Forums, answers by Apple's
  support engineers, [thread 769767][apple-769767]; [thread
  849029][apple-849029]). The older security-session id now sits on it
  (RELAYED, [thread 132875][apple-132875]).
- A listener on an XPC connection can read the connecting process's audit
  session id (INSPECTED, [Apple, auditSessionIdentifier][apple-asid], since
  macOS 10.8). That is a control-path fact: it applies to a process that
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
- There are no PAGs on macOS in the existing clients' login module (§1.5).

So on macOS the operating system has a per-login marker, and the control
path could see it, but the filesystem path today cannot (INFERRED). #275
puts macOS out of scope for this reason; a route found later is an M4
follow-up there.

## 7. How this note reads O48 point 4 beside C41 point 3

ADR 0004 O48 point 4 lists, as an acceptance case on every operating
system, "two AFS identities of one account, as two contexts (C18, point
2)". C41 point 3 says that on Linux and macOS two logins of one account
cannot hold different AFS identities for one cell: the later token
replaces the earlier.

This note reads the two together as follows (INFERRED from the ADR's
text; INSPECTED for each quoted rule):

- C40 point 3 makes the AFS identity part of a context's key. So when one
  account installs a token for identity B in a cell where it held identity
  A, B's context is a different context from A's, though the uid is the
  same.
- C18 point 2 names "two AFS identities of one account" as separate
  contexts, without the "where the operating system can tell them apart"
  qualifier it puts on two sessions. The separation is for privacy: nothing
  A's context cached may be served to B's.
- Under C41 point 3 on Linux those two contexts exist one after the other,
  never side by side: installing B replaces A's token.
- So on Linux today the O48 case is the **sequential** one: identity A,
  then identity B, same uid and cell, and no cache entry, grant or handle
  of A's is reused under B (C14 covers the handles). It is not a case of
  two identities in use at once.

The simultaneous case is what #275 asks about. Whether O48's bullet should
say which it means on Linux is for the criteria document's trace row; this
note does not decide it.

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
  current default unverified (§1.2).
- A Slurm site's guide: one gatherer read a page of that site that runs
  the Kerberos and token steps per job; the other read a later page of the
  same site that covers Kerberos for another filesystem and does not
  mention AFS (§1.4 cites the first).

**Where sources disagree.**

- The header's pid: process id or thread id (§2.1).
- How `fusermount3` is installed: set-uid root or set-gid `fuse` (§2.7).
- FUSE in a user namespace: a project man page and the kernel's FUSE page
  against the man page's list that omits it (§2.7).
- The kernel's AFS page describes an old token tool and old ticket types;
  the `kafs-client` pages describe the current tools. The kernel text looks
  stale (INFERRED).
- `pam_keyinit` says it keeps one session's keys from another's; the
  keyring permission model allows access by uid. They agree only if the
  keyring it makes withholds user rights (§2.3).
- PAG clean-up: two hours after the tokens, at the last process's exit, at
  PAM session close. Three statements, possibly about three layers (§1.3).

**Evidence against "PAGs are a clear target to match".**

- PAGs can be lost without the user meaning to (§1.3), do not reach user
  services (§1.5), and their login integration is deprecated on one
  distribution family (§1.5). A feature that only matches PAGs inherits
  these as expectations sites may or may not want.
- Half of the batch integrations found use no PAG (§1.4). Per-job
  credentials there mean a per-job Kerberos cache and a token step in the
  job. Under one-identity-per-account those jobs' tokens still replace each
  other when they differ (C41 point 3); when every job of an account uses
  the same identity, nothing is replaced. How often sites run one account's
  jobs under different AFS identities was not found (NOT VERIFIED).
- No source found claims that a PAG protects one process from a hostile
  process of the same uid. The documented purposes are against root taking
  a uid, and against sessions of one uid sharing by accident (§1.1). What
  the same uid can do to a PAG member through debugging interfaces was not
  gathered for the existing clients (NOT VERIFIED; #275's F31).

**Evidence against each candidate, in one place.**

- Anything looked up by pid: the reuse race is in the first step and a
  pidfd does not remove it (§2.2); a daemon under its own account may not
  be allowed the read at all (§2.2).
- Session keyring, POSIX session, systemd scope: a process leaves each at
  will (§2.3, §2.4, §2.6). Whether leaving matters depends on what a
  process outside every scope gets, which is #275's P3 and P5.
- Audit session id: needs auditing and a PAM stack; follows `su`; batch
  jobs have the scheduler's (§2.5).
- A mount per scope: the header may stop naming the account (§2.1, §2.7);
  entry by another process of the uid is unverified; kernel caches above
  the daemon are per mount, which may help F10 or not, unmeasured.

**Open points: what was looked for and not found.**

1. Which kernel value the header's pid is, and its form across pid
   namespaces.
2. Which of uid, gid and pid read zero in which namespace arrangement.
3. Which requests carry the groups extension, and the kernel releases for
   protocols 7.36, 7.38 and 7.41.
4. The access rule for another uid reading `/proc/<pid>/status`, `cgroup`,
   `loginuid` and `sessionid`.
5. Whether `pidfd_open` has a permission check the man page omits.
6. The permission mask of the session keyring `pam_keyinit` makes; reuse of
   keyring serial numbers.
7. Inheritance of the audit session id; whether an unprivileged process
   can obtain a fresh one.
8. Who owns the cgroup files that would let a user move a process between
   two of their login scopes on a tier-1 host.
9. Whether a process can enter a mount namespace that another process of
   its uid made in that process's own user namespace.
10. Distribution limits on unprivileged user namespaces on the tier-1 rows.
11. `pam_exec`'s behaviour, the PAM module interface, and advisories for
    session modules; what a blocked session module does to a login.
12. Peer-credential and descriptor-passing facts for the control path
    (§2.9).
13. How EOS finds a caller's bound credential; where HTCondor keeps a job's
    token.
14. Current behaviour of the existing clients' PAGs across `sudo`, and
    which PAG form OpenAFS uses by default on current Linux.
15. Any Apple reference page for creating or joining an audit session.
16. Kernel and systemd versions of the tier-1 rows (L37), to set against
    §2.11.

Points 1, 2, 4, 5, 8 and 9 are measurable on a disposable Linux machine
with no IronAFS code beyond a test mount, or none. They are candidates for
the experiment plan; this note does not order them.

## Sources

The links beside each claim are the sources. Read dates: 2026-11-29 and
2026-11-30, by the gatherers. Pages with no date or version of their own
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
  guide][sssd-migration]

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
  Administrator's Guide][pbs-admin]

**Mailing lists, forums and issue threads (RELAYED).**

- [linux-kernel, 1998-02-17][braam-1998]; [openafs-devel,
  2002-03-27][atkins-2002]; [openafs-info, 2004-08-09][hutzelman-2004];
  [openafs-info, 2005-04-04][hutzelman-2005]; [openafs-info,
  2009-02-13][info-2009]; [openafs-info, 2015][info-2015]; [openafs-info,
  2016-11-17][altman-2016]; [openafs-info, 2017-07-11][edgecombe-2017];
  [openafs-info, 2022-08-28][altman-2022]; [openafs-info,
  2023-06-07][altman-2023]; [linux-afs, 2024-07-06][altman-2024]; [Auks
  issue 15][auks-15]; [OpenPBS community][openpbs]
- Apple Developer Forums: [132875][apple-132875]; [695146][apple-695146];
  [769767][apple-769767]; [849029][apple-849029]

**Linux: kernel documentation and public headers.**

- [FUSE protocol header][fuse-h] (`include/uapi/linux/fuse.h`, `master`,
  protocol 7.47); [kernel FUSE documentation][kdoc-fuse]; [kernel keys
  documentation][kdoc-keys]; [kernel request-key
  documentation][kdoc-request-key]; [kernel cgroup v2
  documentation][kdoc-cgroup]; [kernel ABI,
  procfs-audit_loginuid][kabi-loginuid] (read from a mirror)
- libfuse (`master`, public headers and documentation only):
  [fuse_lowlevel.h][fuse-lowlevel-h]; [fuse.h][libfuse-fuse-h];
  [README][libfuse-readme]; [README.service-mount][libfuse-service];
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
  [clone(2)][clone]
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
  [environment.d(5)][environment-d]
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

**In this repository.** ADR 0004 (C8, C13, C15, C18, C40 to C43, O23, O36,
O48) and its [claim record](../reviews/2026-11-20-adr-0004-claims.md);
[fuse-codec.md](../specs/fuse-codec.md); [local-ipc.md](../specs/local-ipc.md);
the [driverless-clients note](2026-11-18-driverless-afs-clients.md); the
[macOS options note](2026-11-19-macos-options.md).

## Checked

Gathered by two families (DeepSeek and Zhipu GLM); the view written by a
third (Anthropic Claude) from the dossier, without web access. The
controller's check of each deciding fact at its source, and the
refute-first read by a family that wrote none of this, are recorded here
when done; until then no decision rests on this note.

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
[kabi-loginuid]: https://git.zx2c4.com/linux-rng/plain/Documentation/ABI/stable/procfs-audit_loginuid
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
[apple-asid]: https://developer.apple.com/documentation/foundation/nsxpcconnection/auditsessionidentifier
[apple-sessioncreate]: https://developer.apple.com/documentation/security/sessioncreate(_:_:).md
[apple-join]: https://developer.apple.com/documentation/bundleresources/information-property-list/xpcservice/joinexistingsession
