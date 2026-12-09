<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0009: Bind the macOS cell host guard to directory descriptors

Status: accepted 2026-12-08 by the owner (#356). Class S, milestone M2a.

## Context

- **INSPECTED** at `e05a7225` on branch `m2a-269-cell-trust`.
  [Issue #356](https://github.com/ironafs/ironafs/issues/356)
  records the approved design constraints from
  [#269](https://github.com/ironafs/ironafs/issues/269), including the
  workspace-wide ban on unsafe code, the single home ACL exception,
  and measurements before ADR review. The design treats the run
  account and trusted host administrators as authorized writers.
- **EXECUTED — owner's macOS 27.2.1, build 26B131, arm64.** The
  sanitized [#269 baseline transcript](../reviews/evidence/269/macos-baseline.txt)
  (SHA-256
  `8d419c58ae3f0e69cc2858df6f1373cc7af551db69e0ef8b261db8fa379f3e36`)
  records a run-owned `0750` diagnostic home with one UUID-form
  deny-delete entry, an ACL-free `0755` diagnostic target, and an
  ACL-free `1777` `/private/tmp`. It shows local APFS on the root and
  Data volumes and records `/var`, `/etc` and `/tmp` resolving to
  their counterparts under `/private`. Neither the diagnostic home
  nor the diagnostic target has an eligibility verdict. (Sanitized
  baseline lines 1–20, 37–51, 83–96, 113–145 and 177–213.)
- **EXECUTED — same corrected baseline.** The fixture predicate passed
  the ACL-free `0700` directory and refused `0720`, `0702`, confirmed
  `1700`, `2700` and `4700`, deny, inheritable deny, allow, two entries,
  and live and dangling links. The #356 pinned excerpts record both
  `group:everyone` and raw UUID renderings under different
  name-resolution conditions, and the correction that retains the
  sticky bit. (Baseline lines 83–96 and 214–411.)
- **INSPECTED.** The corrected [#269 probe](../reviews/evidence/269/macos-baseline-probe.sh)
  (SHA-256
  `4e0dd6afb190906281afdd196c7d2a4049ec1560e7738f7bba861cc432579db9`)
  used a caller home and pathname ACL listings. It supplies no held
  descriptor ACL, effective-UID account record or direct Data mirror
  identity comparison. (Baseline probe lines 77–96, 165–194 and 196–280.)

## Decision

### 1. Directory identity and the gate

**Firm.** Qualify and use the same held directory. Read type, numeric
ownership, full mode, filesystem identity and flags, effective search
and complete ACL evidence for each held directory. Read entries in
stored order with the stored principal bytes, tag, complete rights,
ACL-level flags and entry flags. An absent ACL is eligible only when
the qualified interface proves absence. A present zero-entry ACL
requires zero flags and an explicit, complete enumeration. Errors,
partial data and unavailable evidence refuse.

Begin at a held root, walk one child name from its held parent at a time,
and disallow following links at each ordinary step. Keep the validated
descriptors through operations. Create and open children, stage and rename
files, and remove names relative to the applicable validated descriptors.
A path, an equality check followed by a fresh pathname operation, or a
separately opened directory cannot confer authority. Refuse a mismatch
or an interface that loses the binding. Reused directories and operation
operands that already exist must pass before the first affected mutation,
including an engine action. For a missing leaf, first validate its
held parent, create exclusively and verify the new leaf by a no-follow
open from that parent before giving it children or publishing or using it.
Rollback may remove only an object that remains bound and verified.

### 2. Account, ACL and mode policy

**Firm.** Use the effective UID of the run process for ownership and
account selection. Refuse effective UID 0 as the run account. Trusted
owners of ancestors are UID 0 in its OS role and the non-root run UID.
The workspace metadata target and each run-state directory belong to the
run UID. Require effective search on every
guarded directory and reject group or other write and sticky, setgid
or setuid bits using the complete mode (`mode & 0o7022 == 0`). A matching
group grants no ownership or mode exception. An ACL-free directory at
`0755` can be an ancestor, but the target and run-state leaves
(`xtask-cell`, run directories, keys and handoff directories) require
`mode & 0o7777 == 0o0700` and verified ACL absence on creation and
reuse. An empty representation counts only where the qualified
interface identifies it as the encoding of absence.

Skip the account-record and everyone-group lookups when the qualified
walk has zero extended entries and zero ACL flags. Allow one extended
entry across the guarded path, counted by physical directory identity
as specified in decision 3. Its tag must be deny, its entire rights set
must be delete only, and both flag sets must be zero. Compare the
entry's stored identifier byte for byte with the OS everyone group's
independently verified identity. A displayed everyone name backed by
another identifier fails. An allow, any other or combined right,
additional entry, any ACL-level flag, any inheritance or inherited
entry flag, or any other entry flag fails.

Look up an authoritative OS account record by numeric effective UID
and require exactly one result with the same numeric UID and exactly
one absolute home. Refuse missing, ambiguous, wrong-UID or malformed
records. Ignore caller identity and home values, including `$HOME`,
`$USER` and `$LOGNAME`. Open and verify the home in a separate
no-follow walk. Compare its held descriptor's physical identity
`(f_fsid, st_dev, st_ino)` to the same tuple read from a held strict
ancestor of the target. Apple SDK `sys/mount.h` and `sys/stat.h` name
these fields. Require complete identity evidence and exact tuple
equality. Path strings and the Working mappings in decision 3 cannot
establish equality. The matching ancestor must be owned on disk by
the effective UID. UID 0 in its OS role, a different run-owned ancestor,
the target itself, a home outside the chain, and run-state leaves are
ineligible for the exception. A qualified home may be outside `/Users`.
Modes such as `0700`, `0750` and `0755` can pass for this home if all
checks pass. Desktop, Documents and other home subfolders with an
extended ACL are ineligible, including when the entry is identical.
This is the departure from the Linux access ACL rule in #269.

### 3. Ancestry and filesystems

**Working.** Revisit if the held-descriptor topology measurement shows
another safe layout is needed, or a supported venue changes the
System/Data mapping. Initially consider only a local run account and
the measured root/Data APFS layout. Each component must be
on APFS with effective local, ownership-enforcing mount flags, on one
of the qualified mount instances anchored by the held `/` and
`/System/Volumes/Data` descriptors. Require read-only System ancestry
and writable Data for state. Refuse remote, automounted, ownership-
ignoring, union and other unqualified mounts. Refuse mount identity
changes outside the transitions below and incomplete filesystem evidence. Compare the
descriptor's filesystem ID and device against the held anchors during
the walk. Mountpoint strings serve as diagnostics. An APFS type or a
matching name supplies no mount identity.
(Apple SDK `sys/mount.h` declares `fstatfs` and defines `MNT_LOCAL`,
`MNT_RDONLY`, `MNT_IGNORE_OWNERSHIP`, `MNT_AUTOMOUNTED` and
`MNT_UNION`. Exact Darwin `fstatfs` identity and flags are **UNVERIFIED**.
M3 records the host topology and the separate `fstatvfs` comparison.)

Require a bounded, absolute, componentwise walk. Refuse empty
components, dot components, control bytes, NUL and paths outside the
interface's bounds. Use filesystem component bytes, without user-space
case folding or Unicode rewriting. The only proposed mount or
firmlink transitions are entry into the Data mount at
`/System/Volumes/Data` and the System-to-Data crossings at the
top-level `/Users` and `/private`. Verify each of those crossings
by comparing the mount instance, device and inode of both held
ends of the proposed logical mapping, namely `/Users` and
`/System/Volumes/Data/Users`, and `/private` and
`/System/Volumes/Data/private`, respectively. Qualify both prefixes
under decisions 1 and 2, including `/System`, `/System/Volumes`,
the Data root and each mirror directory that the requested walk
uses. Accept a direct Data spelling only under one of the two
verified branches. Once the endpoints match by
`(f_fsid, st_dev, st_ino)`, walk the suffix once from the qualified
held endpoint of the requested spelling. Keep the primary handles
for use and release auxiliary prefix handles when their comparisons
finish. Count each physical directory once for the ACL-entry cap.
When a check revisits an identity, require matching policy evidence
before counting it once. Apply the descriptor and cumulative work
limits in decision 4 to every acquisition and traversal. Any additional
crossing, mismatch or unclassified component refuses.
(M3 records held device/inode and `statvfs.f_fsid` equality for
the sampled logical and direct Data endpoints. A qualified,
componentwise walk and its response to unexpected transitions are
**UNVERIFIED**, M3.)

Consider only the root's `/var` alias for initial qualification.
Require a held, qualified System root and a root-owned symlink with
the exact recorded relative link value `private/var`, inspect it
relative to that root, and resume from the independently qualified,
held `/private/var` destination after checking its full ancestry.
Never follow an unapproved link. `/etc` is a diagnostic alias and
remains ineligible. Refuse `/tmp`, `/private/tmp` and
the direct Data spelling as ancestors, and refuse equivalent spellings
and aliases by physical identity. To identify the forbidden destination,
inspect `tmp` without following it from the held System root and
verify `readlinkat(root_fd, "tmp")` returns `private/tmp`. Walk
`/private/tmp` separately from the held root with no-follow checks
and verified transitions. Read the held destination tuple, including
the applicable Data mirror, for exclusion only. Its unsafe mode supplies
no exception to the guard. Refuse missing or mismatched identity
evidence and any system temporary ancestor with sticky, group-write
or other-write bits.
(M3 records `/var` and temporary alias targets, full modes and held
endpoint comparisons. An authoritative descriptor ACL and complete
anchor eligibility are **UNVERIFIED**, M1 and M3.)

### 4. Binding and interface limits

**Working.** **No compliant safe binding under the current rules.**
Keep the macOS venue gated, including ACL-free paths. On the measured
host the pathname tools expose useful observations and the no-operand
`stat` and marker read retain descriptor identity. The held
`/dev/fd/0` listings omit known ACL entries and the security
attribute reads fail. The pinned Rust standard library supplies no
descriptor ACL, `fstatfs`, `faccessat` or descriptor-relative
`*at` interface. Python provides measurement controls for some of
these operations. See M1–M5 below.

**Revisit if** a documented, eligible interface can meet the
complete held-descriptor contract, or the owner authorizes a
separately reviewed change to the allowed interfaces. The owner
options and their costs are under Alternatives considered.

- Use byte paths of at most 4,096 bytes, 64 components per walk and
  255 bytes per component. Cap **concurrent guard-owned descriptors**
  at 80, including held ancestors, mirror and temporary checks, locks
  and transient descriptors used for tools. Preserve primary
  authorized handles through use. Close auxiliary walk descriptors
  after their comparisons. At session entry, use a verified soft
  `RLIMIT_NOFILE`, subtract the already-open descriptors and reserve
  at least 16 slots for other process activity. Use the smaller of
  the resulting capacity and 80. Enforce the quota on acquisition,
  refuse unknown headroom or exhaustion, and keep a separate
  cumulative bound of 512 walked components across all lookups.
  The counts are proposed limits. M4 records the probe process's soft
  and hard limits. Headroom accounting and the complete guard flow
  are **UNVERIFIED**. Apple SDK
  `sys/resource.h` defines `RLIMIT_NOFILE`.
- Require effective search on each held directory, including the
  terminal directory. Apple SDK `sys/unistd.h` and `sys/fcntl.h`
  declare `faccessat`, `X_OK` and `AT_EACCESS`. A pathname
  `test -x` is a diagnostic control. M4 records effective search
  on a held descriptor through Python. The same check through a
  compliant production interface is **UNVERIFIED**.
- Distinguish verified ACL absence, complete ACL and failure. Limit a
  complete ACL to 128 entries and a raw reply to 4,096 bytes. Preserve
  ordered entries, duplicates, 16-byte principals, tag, full rights
  and both flag sets. Refuse unknown kinds, bits, invalid lengths or
  counts, trailing bytes and truncation. Apple SDK `sys/acl.h` and
  `sys/kauth.h` define the entry limit, fields and flags. The
  measurements can test visible data and candidate addressability.
  Complete absence, empty and error distinctions and the ACL-level
  flag remain **UNVERIFIED** (M1, M5).

#### System tools and proposed output contracts

The following absolute Apple commands are measurement candidates. The
probe fixes `LC_ALL=C`, `TZ=UTC0` and working directory `/`, and
supplies null stdin unless a held directory is duplicated onto
descriptor 0. It captures at most 32,768 stdout bytes and 4,096 stderr
bytes per tool, with a ten-second deadline. A result proposed for
consumption must have normal exit zero, empty stderr and a complete
supported format. Unknown, missing, ambiguous, invalid and over-limit
data refuse. Tool commands and status details appear in M1–M5. Other
measurement-only Python controls are identified in those rows.

| Tool and arguments | What the tool can establish |
| --- | --- |
| `/usr/bin/id -u`, `/usr/bin/id -un` | Apple `id(1)` documents the numeric effective UID and displayed account name. Require one canonical u32 decimal line for `-u`. The measurement checks it against the probe's own effective UID. A name is a record locator only. |
| `/usr/bin/dscl -plist /Local/Default -search /Users UniqueID <uid>` and `/usr/bin/dscl -plist /Local/Default -read /Users/<name> UniqueID RecordName NFSHomeDirectory` | Apple `dscl(1)` documents plist output, node search and selected attributes. Check the actual search and read grammar in M2. The local account returned by the read must agree with the queried effective UID and uniquely selected record. |
| `/usr/bin/dscl -plist /Local/Default -read /Groups/everyone PrimaryGroupID RecordName GeneratedUID`, `/usr/bin/dsmemberutil getuuid -g 12`, `/usr/bin/dsmemberutil getid -X <uuid>` | A tool candidate must bind the built-in local everyone record to the UUID independently of ACE displays. Require exactly GID 12, an everyone record name, one valid `GeneratedUID`, a numeric group-to-UUID result that matches it byte for byte, and a reverse `gid: 12` result. Refuse missing, ambiguous or mismatched evidence. Apple `dsmemberutil(1)` documents the numeric group queries. M2 measured the round trip and a read of the group record without `GeneratedUID`. The direct group-to-UUID binding is **UNVERIFIED**, M2. |
| `/bin/ls -lde -- <path>`, `/bin/ls -lden -- <path>`, and the same forms with and without `-H` on `/dev/fd/0` | Apple `ls(1)` documents ACL listings and numeric owner/group columns. Apple `fd(4)` promises duplication for an `open(2)` call on the fd pathname. It makes no promise for the metadata or ACL pathname lookups used by the listing. M5 records omission of known ACEs with all four held-fd listing forms. |
| `/usr/bin/stat -f <format>` with no operand and held stdin, and pathname `stat -f <format> <path>` or `stat -L -f <format> /dev/fd/0` | The probe format is `dev=%Ud ino=%Ui uid=%u gid=%g mode=%OMp%03OLp type=%HT`. Apple `stat(1)` documents descriptor stdin with no operand. Its `-f` sets a file metadata format. It gives neither `fstatfs` filesystem ID nor mount flags. M3 and M5 record the pathname results, held-stdin identity and distinct fd-path metadata. |
| `/bin/df -n -l -P <path>`, `/sbin/mount`, `/bin/test -x <path>` | Apple `df(1)`, `mount(8)` and `test(1)` describe pathname or mount-table diagnostics. These supply a mount association, displayed flags or pathname access result. Each still lacks the required held descriptor control, M3 and M4. |
| `/usr/bin/xattr -s <path>`, `/usr/bin/xattr /dev/fd/0` and `/usr/bin/xattr -px <attribute> <path-or-fd>` | Apple `xattr(1)` documents attribute names and hex reads. Apple SDK `sys/kauth.h` names `com.apple.system.Security`. Apple `fd(4)` does not specify lookup behavior for `getxattr`. The probe attempts the security attribute on fixtures and a fixture-only marker. M5 records the marker following the held object and `EPERM` for the protected security attribute on both forms. |

For an account-tool candidate, accept structured plist with exactly one
matched local user and an explicit UID. The record must contain one UID
and one absolute home value, each a string. Require an exact UID match.
Accept a bounded list of `RecordName` aliases and bind the chosen
record locator to the selected record. Aliases cannot determine the
effective UID or the home. Apply the same type and unique-value rule to
group numeric ID. A path with internal spaces is one value if encoded
as one string. Reject duplicate keys, missing fields, more than one
home value and output that cannot be decoded as one complete supported
plist. Cap a prospective record at 32 aliases of 255 bytes each, the
path bounds above and the tool byte limits. Expect no external
references. M2 records shape before adopting any grammar.
Do not fall back to a whitespace-split textual `dscl` search or read.

For diagnostic text, retain ACL order and parse consecutive zero-based
indices. Recognize the form
`SP index ":" SP subject SP [ "inherited" SP ] action SP tokens LF`,
with lowercase `inherited`, `allow` or `deny` and comma-separated
rights and flags in the recorded order. Apple `chmod(1)` gives
`inherited` before the action in its `ls -le` examples. Record
actual whitespace and unknown forms without accepting them. Read the
ACE lines regardless of the mode suffix. On the measured host pathname
`ls` displayed `@` on listings that also emitted ACEs (public Run 2
lines 463–464, 493–494, 517–518 and 526–527). A UUID token has 8-4-4-4-12 hexadecimal digits with literal hyphens. Accept
either hex case when comparing the decoded 16 bytes. A literal
`group:everyone` is a display spelling. Independently resolve the
stored everyone-group identity and require complete stored ACL evidence.
(M1, M2 and M5.)

Apply coding standards rules 3 and 15 to any eventual production
parser. Use exact refusal assertions, independent synthetic fixtures,
property tests and a fuzz target. Show red against a plausible faulty
implementation and green on the intended assertion. #269 coordinates
its decoder inventory with #268.

### 5. State lifecycle and reuse

**Firm.** Use one guard at every macOS host-state entry point. The
descriptor contract applies to create, discovery, reuse, publish,
teardown and the pin path. **INSPECTED** at `e05a7225` on branch
`m2a-269-cell-trust`. The existing Linux measurement guard in
[`host.rs`](../reviews/evidence/269/e05a7225/host.rs.txt) lines
11–107 uses pathname inspection and unbounded tool capture. Reuse
its ownership/mode policy and failure conventions where they meet
the contract. [`host_tools.rs`](../reviews/evidence/269/e05a7225/host_tools.rs.txt)
lines 24–94 provides a scrubbed environment and bounded stdout, with
stderr discarded. Reuse that setup where it fits. For concurrent
stream capture and overflow handling, consult
[`runtime.rs`](../reviews/evidence/269/e05a7225/runtime.rs.txt) lines 255–343
and 444–482. A candidate host tool needs independent stream caps,
captured stderr, a deadline and descriptor stdin where applicable. Keep the policy with
[`state.rs`](../../crates/xtask/src/cell/state.rs), around `RunDir`.

- **Create and reuse** (`state.rs` lines 153–232 and 515–525). Guard
  the provisioned target first. Keep exclusive private creation,
  ID format and collision handling, including the handoff sibling
  under #269. After mkdir, qualify every new directory at
  `0700` before using it or creating children. Reopen and qualify
  existing directories from their held parents. Preserve the
  private builder's mode intent. Path-based `create_dir_all` and
  path-only builders cannot serve as the macOS primitive.
- **Select and publish** (`state.rs` lines 172–177 and 213–232,
  326–399). Hold the checked `latest.lock` across selecting, acting
  on and publishing `latest`, as #269 §4 specifies. Reuse
  `State::record`, `Staging` and the staged-write/rename sequence
  of [`files::replace_staged`](../../crates/xtask/src/files.rs),
  preserving #227's error semantics, legacy state records and
  record-before-create. Anchor both names of a rename to held
  directories. Require #336's no-follow bounded state and marker
  reads. A run ID must remain a validated single component.
- **Teardown** (`state.rs` lines 420–468 and 497–535). Qualify
  existing removal operands before any affected mutation, and
  retain the held directories throughout `down`, removal and
  retry-state publication. Reuse the teardown order, aggregation,
  verified-missing behavior of `files::remove_dir` and the
  remaining-record retry contract. For the #269 handoff record,
  preserve the guard, ID check, dependency on successful container
  removal, host-removal order and record retention on refusal or
  `Unknown::Forget`.
  A safely verified absent leaf beneath a checked parent needs no
  removal. Never recurse through links or unqualified children.
- **Handoff use.** Qualify handoff identity through the consuming
  boundary before use. A path-only reopen by a consumer cannot
  carry a descriptor guarantee. #269 §5 supplies the additional
  host/VM share or transfer and engine-side identity evidence.
  M4 names the local binding obligation. If either boundary loses
  the qualified identity, keep that use gated.

The deliberate implementation departure is descriptor-relative I/O
and descriptor-backed metadata in place of path-based inspection,
staging and deletion where those would reopen a checked directory.
Keep neighboring naming, `Failure` reporting, check and lock order,
doc comments and test layout. Reuse existing helpers at the points
where their contracts suffice, adapting the I/O seam instead of
duplicating the lifecycle.
([#269](https://github.com/ironafs/ironafs/issues/269), §§4 and 7.
[Workflow §3a](../workflow.md#3a-reuse-and-consistency).)

## Consequences

### Blocking measurements for #356

**EXECUTED — #269 baseline.** The controller ran the probe on the
owner's macOS 27.2.1 build 26B131 arm64 host. The output file was
written at `2026-12-07T08:28:50Z` with empty standard error. The exact
invocation and exit status were not recorded. Those limits apply to
this historical baseline. The pinned probe's usage line retains its
earlier filename, `measure-macos-host.sh` (line 78).

The sanitized [baseline transcript](../reviews/evidence/269/macos-baseline.txt)
and [probe](../reviews/evidence/269/macos-baseline-probe.sh) both passed
review by two families. The
[evidence README](../reviews/evidence/269/README.md#269-macos-host-baseline)
records both public SHA-256 digests. The diagnostic home and target
carry no eligibility verdict.

**EXECUTED — Run 2.** The controller ran probe SHA-256
`6a7c1e83c23ce649f70753a861a4e51470b8e1e7981bdc66a79044eaa116b9a1`
on the owner's macOS 27.2.1 build 26B131 arm64 on 2026-12-08 at
14:21:09 UTC. The command was
`/bin/sh probes/measure-356.sh --local-directory`, with stdout and
the checksum redirected to separate files. The archived
[probe bytes](../reviews/evidence/269/measure-356.sh) match this run.
The probe removed the fixture and exited 0 with
`production_verdict="none"` at 14:21:10 UTC.
(Run 2 lines 1–13 and 554–599.)

The committed [public Run 2 transcript](../reviews/evidence/269/measure-356.txt)
contains 599 records and matches SHA-256
`e006d554f1e1218c61c09c5e121dcbcf448ab4bf97f9864707a347af442e0ddd`.
The [evidence README](../reviews/evidence/269/README.md#356-macos-host-measurement)
records the public digest and sanitization rules. All Run 2 line
numbers refer to this public file.

At both directory checks, `/Search` reported custom and active paths
of `/Local/Default`. `/Search/Contacts` reported an empty custom path
and the sole active path `/Local/Default`. Both reported
`dsAttrTypeStandard:NSPSearchPath`. `/Contact` was recorded as
unavailable with status 69. These are two observations of the
checked paths. The probe supplies no evidence about direct plugin
lookups, cached identities or reverted changes between checks.
The controller reports the host remained online. A Platform SSO
node outside the checked paths or a network request by another
process is outside this precondition. (Run 2 lines 2–7 and 593–598.)

| Measurement | Run 2 observations |
| --- | --- |
| **M1 — ACL data** | Pathname `/bin/ls -lde -- <path>` and `-lden` distinguished the ACL-free fixture, deny-delete, combined `search,delete`, directory inheritance, an actual inherited child, the explicitly inherited ACE, allow-list and an ordered two-entry ACL. The home listing showed `group:everyone` and the independently matched `<EVERYONE-UUID>` label. The security-xattr reads on the flag fixture returned status 1 with `EPERM` by pathname and via held fd 0. The flag-only write was skipped because no readable `kauth_filesec` ACE was available. (Lines 162–163, 175–192, 200–218, 226–244, 252–286, 302–312, 328–338, 354–365 and 381–407.) |
| **M2 — account and group** | Real and effective UID matched, and `/usr/bin/id -u` matched the probe's effective UID. The `dscl -plist /Local/Default -search /Users UniqueID <uid>` command exited 0 but the result was not a decodable plist. `id -un` supplied a locator for a selected local XML plist read with a single matching UID, a single home string and a matching `RecordName` alias. The local everyone record matched GID 12. Its `GeneratedUID` was outside the probe query. `dsmemberutil getuuid -g 12` and `getid -X <uuid>` agreed on the numeric group round trip. The selected read established fixture placement. Unique record selection by effective UID and a direct local group UUID match remain **UNVERIFIED**. (Lines 14–22.) |
| **M3 — real ancestry and mounts** | `mount` reported local APFS on System (read-only) and Data. `df` associated the inspected paths with those mounts. The checked anchors were OS-owned `0755` directories with no pathname ACE lines. Held `fstat` returned the same device label across the sampled System and Data anchors, while held `fstatvfs` returned distinct filesystem labels. The `/var` link read `private/var` and the `/tmp` link read `private/tmp`. Held device/inode and reported `statvfs.f_fsid` matched for the `/var` pair, both logical/Data mirror pairs and both temporary pairs. The temporary target was `1777`. The run-owned `0750` home matched the fixture's held parent, including the sampled alternate spelling. The target itself and off-chain control failed the tuple comparison. (Lines 23–113, 114–158 and 159–174.) |
| **M4 — effective search and use** | Python reported support for both `dir_fd` and effective IDs. `os.access(".", os.X_OK, dir_fd=held, effective_ids=True)`, pathname `/bin/test -x` and held relative sentinel opens agreed at `0100`, `0400` and `0700`. Only `0400` refused search and relative open returned errno 13. Reported soft and hard `RLIMIT_NOFILE` values were 1,048,576 and 9,223,372,036,854,775,807. After pathname replacement, Python opened the original sentinel and completed relative mkdir, rename, unlink and rmdir through the held descriptor. The replacement had zero children. (Lines 408–428, 485–488 and 548–553.) |
| **M5 — tool transport and output** | The pathname controls distinguished the original deny-delete ACL from the replacement allow-list ACL and the matching marker values. After the original's ACL changed in place, the pathname listings showed the ACE. All four held `/dev/fd/0` listings (`-lde`, `-lden`, `-Hlde`, `-Hlden`) omitted it. They also omitted the known ACEs after replacement and with the replacement held. With the original held on stdin, `/usr/bin/stat -f <format>` with no operand matched its held metadata after rename. `stat -L -f <format> /dev/fd/0` preserved the inode label but returned a different device label and mode `0400` instead of `0700`. With null stdin it reported a character device. `xattr -px org.ironafs.probe356 /dev/fd/0` followed the marker on the held original and the held replacement. `xattr -px com.apple.system.Security` returned `EPERM` for existing fixtures both by pathname and on fd 0, while the missing pathname control returned `ENOENT`. (Lines 429–457, 458–484 and 485–547.) |

#### Unverified requirements and the measurements that would settle them

- **M1 and M5 — authoritative ACL on the held object. UNVERIFIED.**
  On the measured host, compare a candidate's held-descriptor ACL
  read against Apple SDK `acl_get_fd_np` and an extended-security
  read such as `fgetattrlist` on the same open descriptor, through an
  authorized measurement interface. Use separate fixtures for no
  ACL, a present empty ACL, unreadable ACL, a nonzero ACL-level flag
  with unchanged ACEs, and ordered ACEs with exact principals, tags,
  rights and entry flags. Repeat the in-place ACL change and
  original/replacement comparison and require the authoritative
  read to track the held object and distinguish every case. The
  existing tool failures above already rule out those invocations
  as the ACL authority.
- **M2 — unique effective-UID account lookup and direct group UUID
  binding. UNVERIFIED.** Measure
  a candidate local OS record query keyed by numeric effective UID
  that exposes record multiplicity. Compare its unique selected
  UID and home to the OS account record. On disposable records,
  exercise zero matches, duplicate UID matches, the wrong UID,
  multiple home values and a supported home outside `/Users`.
  Show that caller-provided identity and home cannot move the
  selection. Compare the single `GeneratedUID` from the same local
  everyone record as its name and GID with both the numeric
  membership UUID and the ACE's stored identifier. Use mismatched
  UUID and duplicate GID controls and refuse ambiguous results.
  The published search result and group round trip leave these
  checks open.
- **M3 — production mount and ancestry contract. UNVERIFIED.**
  Capture Darwin `fstatfs` `f_fsid`, filesystem type and complete
  mount flags from the held directory used for each no-follow walk
  step. Check ownership enforcement, expected System/Data
  transitions, alias destinations, case-equivalent spellings and
  the temporary identities. Use controls for unexpected mounts,
  mismatched Data aliases and links. Compare the home and target
  ancestor by the full required tuple. The measured
  `fstatvfs` labels and pathname flags do not provide those raw
  `fstatfs` fields.
- **M4 — eligible production interface and guard flow. UNVERIFIED.**
  Through a candidate safe Rust interface, repeat the held search
  and relative open, mkdir, rename and removal controls on the
  measured host. Test a fresh no-follow open of a search-only directory
  as well as search on an already-held descriptor. Run 2 changed the
  mode after opening the directory. Exercise an allowed disposable
  case in which real and effective IDs differ. Verify descriptor
  headroom and the full descriptor-relative create, reuse, publish
  and teardown sequence on disposable fixtures. Require
  the consuming handoff to retain the proven identity as specified
  in decision 5. The Python fixture establishes the observed
  operations for that interpreter only.

**Disposition.** No compliant safe binding under the current rules.
Keep the macOS venue gated. The owner can retain the gate, open a
separate reviewed unsafe-FFI decision, consider a qualifying vendor
crate under rule 21, or review a change to admit a third-party
binding. The alternatives below give the costs and approvals.
Additional versions, builds and architectures are **UNVERIFIED**. A claim for macOS 27.0 requires
the relied-on measurements there.
[ADR 0004 L8](0004-architecture-2-os-layers.md#l8-macos-uses-fskit-on-macos-27-and-later-apple-silicon-only)
concerns the separate FSKit platform floor.

### Review and #359 handoff

1. Use the committed baseline and archived M1–M5 run for the
   independent Class S design review by a non-author family. Obtain
   the design PASS and the Class S security review before the ADR PR
   merges, using the applicable strongest routing in workflow §2. Record every round
   and each finding's disposition here. Land the ADR under
   `docs/adr/` and add its index entry in `docs/adr/README.md` in
   that PR. Close #356 once the owner accepts it and the ADR status
   records `accepted` and the date.
2. Keep the venue gated unless the accepted ADR establishes a
   compliant binding. [#359](https://github.com/ironafs/ironafs/issues/359)
   now carries the #269 criterion-6 macOS work, with all four routes
   open. Approval precedes implementation and execution
   of the #269 §4 macOS acceptance controls and affected pin and state
   work in steps 3–4. Require a reviewed pass of those controls on each
   claimed venue before production host checks, including macOS pin
   output comparison in #269 criterion 6. Apply the associated
   emulated-platform image-identity measurement and review gate in
   #269 step 2 and record the native or emulated engine pairing.
3. Carry forward the #269 §4 positives and pre-mutation refusals.
   They include a qualified ACL-free path with zero account lookups,
   the exact home exception at `0700`, `0750` and `0755`, creation
   and reuse, misleading and unset caller values, a home outside
   `/Users`, and qualified aliases. The negatives exercise decisions
   1–3, each rights, identity and flag refusal independently, both
   temporary ancestry forms, `0755` private target or leaf, and
   each special and write mode with and without the exact home entry.
   Demonstrate that an unverified or substituted directory is
   refused before publication, removal or an engine action.
   ([#269](https://github.com/ironafs/ironafs/issues/269), §§4–7.)

## Alternatives considered

- **Existing tools by pathname.** `ls -lde` and the corrected
  `ls -ldenq` probe provide useful listings on the owner's measured
  host. `stat`, `readlink`, `df`, `mount` and xattr listings give
  baseline topology and metadata. The listing is a separate lookup
  and F2 shows that principal rendering varies. Repeat pathname
  checks, cwd changes via a pathname, and final canonicalization
  leave the check and use unbound. Reject as authority.
- **Existing tools with a held descriptor.** Apple `fd(4)` documents
  open-time duplication and `stat(1)` documents descriptor stdin.
  M5 shows held identity through no-operand `stat` and through a
  harmless marker read. The tested fd-path listings omit the known
  ACEs, and the security-xattr read fails with `EPERM`. Reject these
  forms as an ACL authority. They also supply no production
  descriptor-relative lifecycle binding.
- **An ACL-free-only venue.** A qualified ACL-free path skips the
  account lookup. It still needs a descriptor-backed proof of ACL
  absence and the same path and lifecycle binding. It also leaves
  the exact home-ACL case required by #269 unsupported. Keep the
  venue gated while M1 and M4 remain open.
- **Account tools as a partial interface.** `id`, focused local
  `dscl` queries and numeric `dsmemberutil` may supply UID, home
  and group identity. Apple `id(1)`, `dscl(1)` and
  `dsmemberutil(1)` document the query interfaces. M2 shows the selected
  read and group round trip. The numeric-UID search supplied no
  decodable plist. `id -un` by itself yields no home and
  `dscacheutil(1)` documents a broad user result with a password
  field, so omit that tool. Caller variables and a hard-coded
  `/Users/<name>` path cannot define an account record.
- **Safe standard-library or vendor OS interface.** The Rust standard
  library supplies owned descriptors and basic metadata. At the
  pinned repository revision no existing safe wrapper provides the
  required ACL, filesystem, effective search and relative operations.
  Apple SDK `sys/stat.h`, `sys/acl.h`, `sys/attr.h` and `unistd.h`
  expose C interfaces, including `fstatx_np`, `acl_get_fd_np` and
  `fgetattrlist`. M1–M5 record which parts can be observed with
  existing tools without introducing a runtime interface.
- **Unsafe FFI or an IronAFS native shim.** Rejected for #356 under
  the #269 constraints. This route requires the owner to open a
  separate design issue, amend #269 §4, approve an
  unsafe-FFI ADR and make any applicable ADR 0005 inventory amendment
  before writing code. Name each `// SAFETY:` site. A narrow binding
  could expose Apple descriptor ACL, mount, search and relative
  operation primitives under IronAFS's own ABI, site and validation
  checks. IronAFS would own the ABI proof, the safety invariants,
  native tests and upkeep for every supported target. Miri checks
  Rust around stand-ins. The native ABI and call still need separate
  evidence. The small POSIX surface leaves M2 open. `getpwuid_r`
  returns a single record and gives no evidence of record multiplicity.
  Supply an authorized OpenDirectory binding or qualify a local
  directory query that detects duplicate numeric UID records and
  binds the group UUID.
  (Apple SDK `pwd.h` and `ODQuery.h`. [ADR 0005](0005-ironafs-os.md)
  decisions 5–7.)

  The current `ironafs-os` crate builds on `aarch64-apple-darwin` and
  refuses `x86_64-apple-darwin`. The workspace build/lint matrix
  includes both macOS targets. An arm64-only binding therefore needs
  target-gated wiring with the unsupported path gated. Broader
  `ironafs-os` support needs an ADR 0005 target amendment and checks
  on the added targets. Adding xtask-only sites to a crate shipped
  with the client expands that crate's unsafe inventory. A separate
  boundary would need its own reviewed inventory and enforcement.
  The GPLv3 System Library treatment of macOS `libSystem` is an
  open owner item in ADR 0005, including the evidence for the
  actual interfaces and linkage. Assess OpenDirectory separately
  if that route links it.
  ([Target gate](../../crates/ironafs-os/src/lib.rs), lines 37–66.
  [Cargo target list](../../rust-toolchain.toml), lines 8–17.
  [ADR 0005](0005-ironafs-os.md), decision 5.3 and
  “Linked operating-system components and GPLv3.”)
- **Vendor OS binding under rule 21 or a third-party exception.**
  Rule 21 prefers IronAFS code and permits dependencies only where
  writing the code ourselves would be less safe, for mainstream
  cryptography or the operating system's own interfaces. Mainstream
  primitives use well-reviewed crates or system cryptography. Its OS
  allowance includes supported system libraries shipped by the
  platform vendor or distribution, including separately installed
  system packages. The platform ADR names the library, linkage and
  either an IronAFS-written binding following rule 5 or the vendor's
  own crate. The rule applies to test and fuzz manifests. Property
  tests use IronAFS's seeded helpers. It names
  `libfuzzer-sys` as a planned owner-decided exception and pins
  separately run tools by version. Every dependency requires an
  owner decision recorded in the adding commit with the
  `add-dependency` checklist for replacement, full transitive cost,
  build-time code, licence and owners.
  ([Coding standards, rule 21](../coding-standards.md#dependencies).)

  No qualifying Apple Rust crate has been established here. A
  third-party OS wrapper would need an explicit reviewed change or
  exception to rule 21 before approval, including reconciliation
  with ADR 0005 decision 5.1 where it excludes `libc` and `rustix`.
  A wrapper can reduce the project's own ABI and maintenance work,
  while its underlying Darwin FFI remains unsafe and outside the
  coverage of IronAFS's `check-os`, `check-abi` and in-crate Miri
  stand-ins. Review the upstream FFI and release process, transitive
  dependencies, build scripts and proc macros, and prove native
  behavior per enabled target. Version-specific coverage is
  **UNVERIFIED**. No reviewed candidate, including `rustix`,
  `cap-std` or `nix`, has evidence for the full contract. Require a
  capability and target inventory and native M1–M5 measurements
  for the proposed version, especially raw Darwin descriptor ACLs
  and flag words, `fstatfs`, effective search, relative operations and
  numeric-UID record multiplicity through OpenDirectory or another
  eligible source. Missing pieces may still require a separately
  approved binding. Keep unsupported targets gated and retain the
  xtask build/lint matrix. Both routes remain owner decisions.
  ([ADR 0005](0005-ironafs-os.md), decision 5.1, decision 6 and
  “Alternatives considered.”)

## Review

The [review record](../reviews/2026-12-08-356-adr-0009.md) also covers
the probe and public evidence rounds.

### Initial ADR draft, revision `225d2fbf`

**Design seat `gemini:gemini-4-neon-high`, High.** FAIL with two
blockers, two majors and four minors. The envelope gives the model
pin and has no separate served-model field.

| Finding | Disposition |
| --- | --- |
| Blocker 1. Placeholder measurements had no concrete safe interface. | Fixed. The host probe measured concrete tool forms and the ADR records the gated outcome and owner options. |
| Blocker 2. Required baseline and feasibility evidence and reviews were missing. | Fixed for the evidence prerequisite. Run 2 and the reviewed baseline are committed. Consequences records the historical metadata and its limits. The earlier verdict stands. |
| Major 1. System/Data anchors and mirror directories lacked ACL and mode evidence. | Fixed for the feasibility scope. Public Run 2 lines 24–113 record those anchors, their modes and pathname listings. The held ACL and mount contract remain unverified. |
| Major 2. The home match did not specify held physical identity. | Fixed. Decision 2 requires exact `(f_fsid, st_dev, st_ino)` equality and ownership on the held strict ancestor. |
| Minor 1. Plain-text `dscl` grammar could misread numeric search output, aliases and home values with spaces. | Fixed. The candidate contract uses typed values and allows name aliases with a unique UID and home. The measured numeric search did not yield a decodable plist, so the selection proof remains open. |
| Minor 2. The descriptor limit mixed work and simultaneous ownership. | Fixed. Decision 4 separates simultaneous descriptors from cumulative work and reserves slots beneath the soft limit. |
| Minor 3. Descriptor-open documentation did not prove pathname ACL behavior and the grammar omitted `inherited`. | Fixed. The grammar accounts for `inherited`. M5 measures inode, marker and ACL behavior separately. |
| Minor 4. Baseline and wording citations pointed to private artifacts. | Fixed. The public issue and committed evidence paths and the sanitized baseline pin are named. |

**Design seat `glm:glm-5.4`, max, served `glm-5.4`.** Reported PASS
with two cosmetic findings. The controller judged that run
insufficient to count as the independent design PASS.

| Finding | Disposition |
| --- | --- |
| Inconsistent continuation indentation in teardown, around `Unknown::Forget`. | Fixed in decision 5. |
| Clarify the distinction between `stat -f` file metadata and `fstatfs` mount evidence. | Clarified in decision 4 and M3. The original metadata-only claim was correct. |

### Class S review, revision `1d5c6787`

**Security seat `glm:glm-5.4`, max, served `glm-5.4`.** FAIL with
one blocker, four majors and two minors.

| Finding | Disposition |
| --- | --- |
| Blocker. Sanitized baseline had not been committed and the draft cited the private transcript pin and a non-existent sidecar. | Fixed. The reviewed baseline transcript and probe are in the [macOS evidence archive](../reviews/evidence/269/README.md#269-macos-host-baseline) with public SHA-256 pins. Consequences records the available metadata and its limits. |
| Major 1. The draft reproduced a redacted UID-query output length. | Fixed. M2 uses only the public decode outcome and exit status. No redacted count is repeated. |
| Major 2. Run 2 used the wrong digest and status, cited a sidecar and repeated scrubbed ACL-read output sizes. | Fixed. The committed file and evidence README supply the public digest. M1 records the public status and error class. |
| Major 3. Owner options misstated rule 21 and omitted unsafe FFI, target, coverage and linkage costs. | Fixed. Alternatives records rule 21, third-party exception requirements, where the checks apply, the target split and the open System Library decision. |
| Major 4. The Review section lacked previous seats, findings and dispositions. | Fixed. Both earlier ADR seats and all findings are recorded above. |
| Minor 1. The numeric membership round trip did not bind the UUID to the local everyone record. | Fixed in the proposed contract. M2 explicitly leaves that match unverified and names the `GeneratedUID` measurement and refusal controls. |
| Minor 2. Root-account placement, temporary aliases, mount flags, citations, listing markers and reuse needed precision. | Fixed in decisions 2–5 and M1/M4. The handoff already required tracked ADR placement and indexing before merge. A fresh open of a search-only directory remains an M4 measurement. |

**Design seat `gemini:gemini-4-neon-high`, High.** FAIL with two
majors and four minors. The envelope gives the model pin and has no
separate served-model field.

| Finding | Disposition |
| --- | --- |
| Major 1. The Run 2 source conflated the private and committed public copies. | Fixed. The public file and evidence README supply the digest and line citations. |
| Major 2. Baseline was uncommitted or cited using stale pins. | Fixed. The sanitized transcript and probe are in the [macOS evidence archive](../reviews/evidence/269/README.md#269-macos-host-baseline) with verified public SHA-256 pins. The recorded run metadata and its limits appear in Consequences. |
| Minor 1. M1 omitted the ACL-free fd-path controls and asserted a scrubbed output size. | Fixed. M1 cites public lines 175–192 and relies on status and diagnostic class. |
| Minor 2. The alternatives omitted unique-account selection and practical binding coverage gaps. | Fixed. Alternatives and M2 require multiplicity-aware lookup and a candidate-specific capability matrix. |
| Minor 3. Direct Data duplicated the shared suffix walk and could double count the home ACL or descriptors. | Fixed. Decision 3 compares both prefixes to held equal endpoints, walks the suffix once and counts repeated physical directories once for the ACL cap. Actual descriptor acquisitions and walk steps still consume their respective limits. |
| Minor 4. The non-root invariant and exact private directory mode were ambiguous. | Fixed. Firm decision 2 refuses effective UID 0 and gives the full mode mask and required ACL absence. |

### Fix round 7 verification, revision `621af1bb`

**Design verification seat `gemini:gemini-4-neon-high`, High.** FAIL
with one remaining blocker. The envelope gives the model pin and has
no separate served-model field.

| Finding | Disposition |
| --- | --- |
| Baseline publication and run metadata were missing. | Fixed in round 8. Both reviewed artifacts and their public SHA-256 pins are in the [macOS evidence archive](../reviews/evidence/269/README.md#269-macos-host-baseline). Consequences records the historical metadata, with the unrecorded exit status as a limit. |

### Fix round 8 verification, revision `07ced8ab`

**Class S design verification seat `gemini:gemini-4-neon-high`, High.**
PASS with zero findings. The run records the model pin and has no
separate served-model field.

**Class S security verification seat `glm:glm-5.4`, max, served
`glm-5.4`.** PASS with zero findings. The seat verified the seven
earlier security findings as resolved. Both editorial notes were
optional for PASS.

### Record round 9, revision `cb2e26b8`

Starting from `07ced8ab`, this round marked the round 7 baseline blocker
fixed in round 8, recorded both round 8 PASS verdicts and their
dispositions, and replaced the missing-verdict notice with the pending
landing steps. The ADR stayed proposed. The round applied both optional
wording edits below.

| Editorial note | Disposition |
| --- | --- |
| The baseline probe file timestamp is recorded only in the private record. | Removed the probe file timestamp from the ADR. |
| The unsafe FFI or native shim alternative omitted its explicit rejection under the current constraints. | Restored “Rejected for #356 under the #269 constraints” at the opening of that alternative. |

### Owner acceptance (2026-12-08)

> ADR 0009 ACCEPTED with the macOS venue gated; the #269 criterion-6 macOS work moved to issue #359 (filed today, blocked by #356; all four routes open).

### Landing review of `396a6cf0`

The landing preparation applied the owner’s acceptance, routed the
gated macOS follow-up to #359, indexed the ADR and review record, and
placed the evidence and source citations in the tree. The landing fix
round clarified attribution, provenance and review scope, named the
accepting party in the status line, and removed draft wording from the
unchanged `/etc` eligibility rule. The [review record](../reviews/2026-12-08-356-adr-0009.md#landing-review-of-396a6cf0)
has the landing verdicts and dispositions. Review trailer credit for
the final landing change is pending. Close #356 when the landing PR
merges.
