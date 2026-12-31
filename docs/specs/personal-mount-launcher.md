<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Personal mount launcher

Status: reviewed (2026-12-31). Raised in issue #649.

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

1. Protect both images first. The parent checks entry and policy,
   takes the lock, checks the target, opens the device and starts the
   worker. The worker verifies the hand-off, drops privilege and
   reports ready. The parent mounts, proves the attachment, closes
   its device copy and releases service. The same parent takes the cut.
   Follow first mount §5.4a for control octets, priority and deadlines.
   [ADR 0020 decision 4: Working]

## 4. Terms

1. **Fixture** means the outside owner of a disposable host and session.
   **Cut** means the end sequence in first mount §5.4a point 6.
   **Custody** means sole ownership of the spawned child's wait and
   signal handle until exit is collected. These terms name the authority
   used by the checks below. [OWN]

## 5. Specification

### 5.1 Installed entry and exec

1. The fixture installs one literal sudo grant per session. Substitute
   the validated values below into this sudoers line, without quoting
   metacharacters or adding a wildcard. `#U` is sudoers' numeric
   invoking-user selector. The three command arguments are literal.
   Grant only the following command as root:root.
   [ADR 0020 decision 4: Working]

   ```sudoers
   Cmnd_Alias IRONAFS_PERSONAL = /usr/libexec/ironafs/personal-mount V T S
   Defaults!IRONAFS_PERSONAL env_reset, !setenv, !use_pty, closefrom=3, !closefrom_override, umask=0077, umask_override
   #U ALL=(root:root) NOSETENV: IRONAFS_PERSONAL
   ```

2. Both images check their own argument count and each argument before
   using it. Select the role by the installed image. Ignore argv[0] for
   authority. Pass the worker the checked arguments and an empty
   environment. The literal grant selects the session tuple. Runtime
   validation checks actual argument boundaries. [OWN]

   | Image | Entries including argv[0] | Arguments in order |
   |---|---:|---|
   | `/usr/libexec/ironafs/personal-mount` | 4 | V, T, S. Take U and G only from the entry's `SUDO_UID` and `SUDO_GID`. |
   | `/usr/libexec/ironafs/personal-worker` | 6 | V, T, S, U, G. Check U and G independently of the parent. |
   | Both | | V and the final name in T are 1–64 ASCII letters, digits, dots, underscores or hyphens, excluding `.` and `..`. T is exactly `/mnt/ironafs-personal/U/name`. S is an absolute path of at most 4,095 bytes, with nonempty components from that same alphabet, excluding `.` and `..`. U and G are canonical ASCII decimal in 1–4294967294, without signs, spaces or leading zeros. |

3. Apply the same checked walk to both installed paths. From `/`, each
   ancestor is a link-free directory with search permission, uid 0 and
   `mode & 0o022 == 0`. The final component is a regular file, uid 0,
   owner executable, with `mode & 0o6022 == 0`. The fixture checks both
   before granting entry, including absence of executable file
   capabilities. The parent repeats the worker walk before spawn.
   Pin the image, interpreter and libraries in the root-owned
   installation, with no caller-directed loader inputs or path
   replacements through exec. **UNVERIFIED (QL1)**. The exact sudo and
   loader build must enforce these properties, including any matching
   of flattened arguments. A descriptor-bound exec would add a site
   and an ownership proof. [OWN]

### 5.2 IDs and role

1. Require the parent and the worker at entry to have all four UIDs
   and GIDs zero and no supplementary group except 0. Require effective
   `CAP_SYS_ADMIN` in the parent before opening the lock or device or
   spawning. Compare the parent's `/proc/self/ns/user` and
   `/proc/self/ns/mnt` link values with the corresponding links under
   `/proc/1/ns/`. Require equal `user:[decimal]` and `mnt:[decimal]`
   identifiers and preserve that pair for later checks. Refuse any
   parse, read or comparison failure. Limit each link value to 32
   bytes and its identifier to an unsigned 64-bit integer.
   **UNVERIFIED (QL2)**. The fixture
   qualifies the kernel's proc view and process 1 as its host reference.
   [ADR 0020 decisions 2 and 4: Firm for 2, Working for 4]

2. Use one bounded status/stat reader. Read to EOF with a one-byte
   excess check, at most 64 KiB for status and 4 KiB for stat. Require
   complete newline-terminated records. In status, select each exact
   key once, with ASCII space or tab separators. Reject a missing,
   repeated, malformed or out-of-range selected field. Other keys carry
   no authority. In stat, require one record. Parse the decimal PID
   and the parenthesized command through its last closing parenthesis,
   then the state and decimal fields through field 7. Reject an
   ambiguous or incomplete prefix. **UNVERIFIED (QL2, QL6)**. These
   are the accepted input shapes, to be proved on the exact build.
   [OWN]

   | Input | Shape and required result |
   |---|---|
   | Status `Uid:`, `Gid:`, `Groups:` | Four unsigned 32-bit values each for the real, effective, saved and filesystem IDs. Groups is a list of unsigned 32-bit values. After drop all four IDs in each set equal U or G respectively, and the list is empty. |
   | Status `Threads:`, `Umask:` | One thread. Four octal digits equal to `0077`. |
   | Status `CapInh:`, `CapPrm:`, `CapEff:`, `CapBnd:`, `CapAmb:` | Exactly 16 hex digits each. Check `CAP_SYS_ADMIN` in parent `CapEff` using the ABI-proved bit. Require zero ambient at both entries and zero inheritable, permitted, effective and ambient in the dropped worker. Read the bounding mask as a ceiling. |
   | Status `NoNewPrivs:`, `SigBlk:`, `SigIgn:`, `SigCgt:` | One bit (1 after worker drop), then three 16-digit hex masks. Compare blocked bits with §5.5 and check dispositions under §5.6. |
   | Stat field 7, `tty_nr` | Signed 32-bit decimal equal to zero. Fields 1 and 4–6 are bounded decimal IDs. Field 3 is one ASCII state letter. |

3. After the worker closes its fd listing (§5.8 point 1), read
   `Threads: 1` immediately before and after sheet 25's
   transition. Keep sheet 11's reset order. Run sheet 26, then set and
   read back no-new-privileges. Apply the dropped-worker predicates in
   the table. Fail before any settings, control or device input or
   ready on a failed or partial drop. [ADR 0020 decision 4: Working]

### 5.3 Dump control

1. Both images run sheet 11 first, then read `RLIMIT_CORE` with the
   §5.12 limit site and require `{0,0}`. Next establish the mask and then
   dispositions (§§5.5–5.6). The fixture sets and holds
   `/proc/sys/fs/suid_dumpable` at zero. The parent's read-only
   entry preflight requires exactly the two bytes `0\n` and EOF
   from trusted proc as the first path read. Refuse any other result
   before any launch opens. Keep sheet 11 before exec, after every
   possible reset and on failed exec. Its documented ID resets use
   this setting.
   The ordinary exec gap still owes the
   [#394 holds](../reviews/2026-12-14-394-a6-amendment.md#holds-and-earliest-dependent-work).
   Prove dump, trace and device protection across both execs and
   all setters with a working collector control. [ADR 0004 O25: Firm;
   O26.2 and .5: Working; ADR 0005 sheet 11: Working]

### 5.4 Inherited state and budgets

1. The only entry profile is a fixture-started sudo in its own session
   with no controlling terminal. Verify §5.2's stat rule. Require
   umask `077` at entry. The parent changes to `/` before opening
   launch resources and passes that directory to the worker. The
   fixture qualifies scheduling (`SCHED_OTHER`, nice 0), affinity
   (the full fixture CPU set), disarmed interval timers in both images
   and no inherited locked memory by outside observation.
   **UNVERIFIED (QL1–QL2)**.
   A hostile scheduling or memory value can starve the parent or
   prevent allocation. A timer can fail entry before masking. The
   fixture ends the session if the parent cannot run the cut.
   [ADR 0020 decision 4: Working]

2. Take the limits from the root-owned entry and verify them using
   §5.12. For the parent require both CPU, address-space and data
   limits unlimited, both stack limits at least 8 MiB and both
   descriptor limits at least 64. Reserve both mountinfo buffers
   and their bounded record storage and the cut state before
   acquiring the lock. Refuse reservation failure. Keep them
   through cleanup. **UNVERIFIED (QL2)**.
   Native pressure tests must show these minima suffice. [OWN]

### 5.5 Signal mask

1. In the parent, after §5.3's dump step, block every blockable signal
   except the synchronous fault signals `SIGBUS`, `SIGFPE`, `SIGILL`,
   `SIGSEGV`, `SIGSYS`, `SIGTRAP`, and platform-reserved signals.
   Determine that reserved set from the admitted target ABI. This
   includes blocking timer, file-size, CPU-limit and SIGCHLD signals.
   Read back the complete mask before launch opens and keep it through
   cleanup. Start the worker in its own process group with this mask.
   Require the inherited worker mask to match at entry. **UNVERIFIED
   (QL1, QL6)**. Prove the exact set and inheritance on each target.
   [ADR 0020 decision 4: Working]

### 5.6 Dispositions and child custody

1. With the mask in place, set SIGINT, SIGTERM, SIGHUP and SIGCHLD to
   `SIG_DFL` with flags zero. Read back defaults and no SIGCHLD
   auto-reap. Install no handler. Check that the four are absent
   from the ignored and caught masks (`SigIgn` and `SigCgt` in §5.2).
   Allow ignored dispositions for other blocked signals. The fault
   signals must not be ignored. Accept
   only the pinned std startup dispositions for `SIGBUS` and
   `SIGSEGV` as caught. **UNVERIFIED (QL1, QL4)**. Measure that
   startup profile and closed-peer protection on the installed build.
   [ADR 0005 1.2: Firm; ADR 0020 decision 4: Working]

2. Drain control through the first mount §5.4a point 4's nonblocking
   step on each tick through grace. Sample clocks, check due failure,
   child and attachment as applicable, then apply first mount §5.4a
   points 5–6 precedence. Wait only after due work. In the table cap
   every requested wait by time left to the next tick and earliest
   due deadline. Set each tick no later than 250 ms after the last
   one began. Use `sigtimedwait` only for the three stop signals,
   with `{0,0}` when polling. An interruption preserves the due time.
   [First mount §5.4a: OWN for the wait route]

   | State | Wait and maximum requested time | Control | Stop |
   |---|---|---|---|
   | Entry before spawn | Zero-time stop poll. Check pending blocked signals after setup and directly before spawn. | None. | Refuse on any blocked pending signal found at entry, or stop before spawn. A raced spawn cancels before mount. |
   | Ready wait | Synchronous stop wait, 250 ms. | Ready or failure. | Cancel before mount. |
   | Ready to mount, mount entry and read-back | Zero-time stop poll at the pre-mount and pre-serve checks. Mount and read-back are synchronous. | Drain at both checks. | Before mount cancel. After a possible attachment cut without serving. |
   | Startup watch | Synchronous stop wait, 250 ms. | Accept first answer only by first mount's startup deadline. | Cut without grace. |
   | Healthy | Synchronous stop wait, 250 ms. | Check/answer or failure. | A successfully delivered stop enters grace only under first mount §5.4a. |
   | Grace | Plain capped sleep, 250 ms. | Drain. Discard one owed answer, otherwise follow point 6. | Ignore. |
   | Cut and detach | No wait before kill and the detach attempt. The call is synchronous. | Ignore. | Ignore. |
   | Reap and confirmation after cut actions | Plain capped sleep, 250 ms while budget remains. | Ignore. | Ignore. |
   | End | None. | Closed. | Ignore. |

3. The sole parent retains the safe `Child` from a successful spawn.
   It never signals by bare PID. Signal through that handle only in
   Owned, once per cut. Never wait to collect the child before the
   cut's detach attempt. Apply the first mount clock-fault path even
   if custody is lost. **UNVERIFIED (QL4)**. Prove that safe std
   preserves these transitions and cannot signal a reused PID.
   [OWN]

   | Custody | Exact transition on the nonblocking child check |
   |---|---|
   | Owned, set on successful spawn | `Ok(None)` or `EINTR` retains it. `Ok(Some(status))` moves to Collected. Every other error, including `ECHILD`, moves to Lost. |
   | Collected | Terminal. Keep the status as reap proof and bar signalling. |
   | Lost | Terminal. Report reap unconfirmed and bar signalling. Attempt only an authorized detach. |

### 5.7 Parent signal exposure

1. Only sudo's relay of SIGINT, SIGTERM and SIGHUP may request stop
   from the invoking uid. Qualify the sole entry profile for no fatal
   or stopping relay outside the mask, including between exec and mask
   setup. Verify no controlling terminal and reject pending signals
   as in §§5.2 and 5.6, after the mask. The invoking user can still
   make launch fail before a launch resource opens. This leaves no
   mount or privileged worker to clean up. SIGSTOP and SIGKILL by
   permitted privileged senders or the kernel remain outside the
   guarantee. The same uid can stop or kill the dropped worker.
   **UNVERIFIED (QL1)**. A relay outside the three signals fails
   qualification. [ADR 0020 decisions 4 and 18: Working for 4, Firm for 18]

### 5.8 Descriptor entry and hand-off

1. In both images, verify one thread before the fd listing. Before
   opening that listing, require `F_GETFD` success and
   `FD_CLOEXEC == 0` on 0, 1 and 2, and use metadata of the three
   `/proc/self/fd/N` referents to check the types below. Require
   exactly `{0,1,2,k}` from a single safe std listing with `k > 2`.
   Keep the iterator live while checking the set, then close it
   before cloning stdio or dropping privilege. Refuse on any failure,
   unexpected number, duplicate, type, flag or missing fd. No other
   thread, handler or open runs during the listing. **UNVERIFIED (QL2,
   QL4)**. Prove `k` is the listing's sole descriptor and missing
   stdio cannot be masked by its opening. [ADR 0020 decision 4: Working]

   | Image | fd 0 | fd 1 | fd 2 |
   |---|---|---|---|
   | Parent | Read-only character device matching checked `/dev/null`. | Write-only character device matching checked `/dev/null`. | Writable pipe as supplied by the fixture. |
   | Worker | Character device matching checked `/dev/fuse`, read-write and nonblocking by `F_GETFL`. | Read-write nonblocking socket of the parent's Unix stream pair. Verify Unix local and peer addresses on the safe stream after the listing closes. | Inherited writable pipe. |

2. The parent checks the device node, opens the hand-off descriptor
   and verifies its identity. It creates one Unix stream pair. Use
   safe stdio inheritance to pass the owned device and paired control
   end on 0 and 1 and inherit 2. Set both peers nonblocking before
   spawn. Keep other open descriptors close-on-exec. Close the
   worker's peer in the parent immediately after spawn. Close the
   parent device copy before serve. On spawn error close all launch
   descriptors and release the lock. The parent reads only launcher
   control. It reads no settings, device payload or model traffic.
   [ADR 0020 decision 4: Working]
3. Use a safe Unix stream from a clone of 1. Ready is one nonblocking
   write. Then switch only that peer to the first mount §5.4a point 4
   blocking serve wait with its remaining timeout. Clear the timeout
   and restore nonblocking before the next step. Refuse a failed
   transition or write. **UNVERIFIED (QL4)**. Prove closed-peer errors
   on both control peers and the worker's fd 2 without signal death.
   ADR 0020 excludes direct SIGPIPE control and a `MSG_NOSIGNAL` fallback.
   [First mount §5.4a point 4: OWN for the stream route]

### 5.9 Live stdio at exit

1. Original 0 and 1 stay open and inheritable when a clone drops.
   Count them closed only on worker exit. Only control octets go to
   1. Worker startup notice and diagnostics use 2 alone. The worker
   starts no process or program. On parent loss observe first mount's
   EOF fence when the worker can run. **UNVERIFIED (QL4)**. Prove
   original fd life and exit closure on the installed build.
   [ADR 0020 decision 4: Working]

### 5.10 Target and lock

1. The canonical target and basename are in §5.1. Apply the checked
   walks below. For each directory require a directory, uid 0 and no
   followed link. Use metadata on its opened descriptor. Compare
   `(st_dev, st_ino)` for identity. [ADR 0020 decisions 2 and 4:
   Firm for 2, Working for 4]

   | Walk | Exact additional predicates |
   |---|---|
   | Both | `/` has `mode & 0o022 == 0`. |
   | Target | `/mnt`, `/mnt/ironafs-personal`, `/mnt/ironafs-personal/U` and its final `name` each have `mode & 0o022 == 0`. |
   | Lock | `/run` has `mode & 0o022 == 0`. Both `/run/ironafs-personal` and `/run/ironafs-personal/U` have exact mode `0700`. The existing `name` file is regular, uid 0, exact mode `0600`, with one link. |

2. Check unmanaged absence under ADR 0020 decision 2 before launch and
   again before mount. Open the preinstalled lock with no-follow,
   nonblocking and close-on-exec. Check it before the single exclusive
   try-lock. Busy refuses immediately. With the lock held, repeat
   the walk and all predicates and compare the file's device and inode
   to the retained fd. Refuse on difference. Hold the lock through
   cleanup determination. The fixture keeps successor launches
   closed after unconfirmed end. Prove that another uid can take
   neither shared nor exclusive lock, even before launch.
   [ADR 0020 decisions 2 and 4: Firm for 2, Working for 4]
3. With the lock held read §5.11's before-mount table before touching
   the target. Walk and retain the checked target. List
   `/proc/self/fd/N` using safe std, with the target fd N held for
   the entire operation. Require no entries. Close the iterator.
   Read a fresh before-mount table, then rewalk and compare identity
   and emptiness immediately before mount. **UNVERIFIED (QL5)**. Prove
   that listing follows only the qualified proc fd reference to that
   retained directory even if the pathname changes, and that lookup
   error refuses. The fixture keeps the checked paths stable through
   the mount and cut. [OWN]

### 5.11 Options, attachment and refusal

1. Sheet 15 gets source `ironafs`, type `fuse`, flags `MS_NOSUID`
   plus `MS_NODEV`, the device fd, root mode `S_IFDIR` with permission
   bits zero, and U and G. The personal profile omits `allow_other`.
   The root-mode type bit comes from [E74 `stat.h`: CONFIRMED].
   Keep L3 and [first mount §5.12](first-read-only-mount.md#512-what-is-refused).
   [ADR 0004 L3: Firm;
   ADR 0005 sheet 15 and ADR 0020 decision 4: Working]

2. From the moment the `mount` call is entered until the attachment
   is confirmed gone, take every fact about the target and its
   ancestry from `/proc/self/mountinfo` alone.
   No walk, stat, open or directory listing of that path while the
   rule applies. Keep the namespace comparison of §5.2 and the
   original lock. Read at most 1 MiB and 4,096 records, with lines
   at most 16 KiB, complete and newline-terminated. Parse the mount
   and parent IDs, major:minor, root, mount point, VFS options,
   optional fields, separator `-`, fs type, source and super
   options. Require unique nonzero mount IDs and valid record fields.
   Validate option contents only in Options. Use exact raw paths for
   the target and its slash prefixes. They have no escaped bytes
   under §5.1. A descendant starts with the target
   followed by slash. Other paths are opaque after field validation.
   **UNVERIFIED (QL5)**. Qualify these field shapes and option
   locations against independent native attachment observations.
   [OWN]

   | Stage | Required predicate or result |
   |---|---|
   | Before mount | In the checked namespace require exactly one visible `/` record, at most one mount per other proper prefix, and no record at or below the target. Each next parent ID must equal the preceding mount ID. Each relevant record has no optional propagation or unknown fields. Save the last before-mount list and its chain, including IDs, parent IDs, major:minor, roots and mount points. |
   | Identity | Require the same ancestry and exactly one target record whose ID is absent from the before-mount list. Require the deepest ancestor as parent, type `fuse`, source `ironafs`, the same private field rule and no descendant record. Save ID, parent ID, major:minor, root, mount point, type and source as soon as this holds, regardless of options. |
   | Options | Require VFS `nosuid,nodev`, super options `user_id=U,group_id=G`, no `allow_other` in either list, and no malformed, duplicate or contradictory option keys. Apply this check separately from Identity. |
   | First read-back | Mount success with Identity and Options allows serve. Save the options for progress checks. An Options failure cuts with the saved identity. Mount error with unchanged ancestry and no record at or below the target is definite refusal and ends the worker without detach. Other outcomes take the cut. |
   | Progress | Require the saved identity at the topmost target, the same ancestry, no descendant, and unchanged options that pass Options. Any failure cuts. An absent recorded mount is unexpected disappearance. |
   | Before detach | With a saved ID, require a readable list proving the saved identity at the topmost target, with the same ancestry and no descendant. Changes to options do not bar detach. Without a saved ID after failed initial read-back, use first mount §5.4a point 3: sole fixture control and a checked empty target authorize one attempt. Continued unreadability permits that attempt. Readable evidence contradicting Identity at either read bars it. |
   | After detach | Confirm only on `umount2` success and a readable list equal to the saved before-mount list, with the saved ID absent anywhere if one was saved. Unreadability, a changed list or a call error leaves detach unconfirmed. |

### 5.12 OS routes

1. Both images take clocks through `ironafs-clock`, with separate
   histories and the first mount §5.4a fault handling. ADR 0004 C4.3
   says “Only the composing programs `ironafs-rx-lab` and, later,
   `ironafsd` may declare a normal edge to the clock driver.” Amend
   that decision before a personal image declares this dependency.
   Amend C5.5 and ADR 0005 to admit the personal callers below, naming
   the worker for both 25 and 26. Keep #394's holds and ADR 0011's
   approval pin and ordered header mirror. Owner approval is a
   code-free change. Native implementation and proof follow it.
   [ADR 0004 C4.3: Working; ADR 0005 2 and 7, ADR 0011 1 and 3–4: Firm]

2. In the site table P and W are the personal parent and worker.
   An arity is the number of C arguments at the call. Proposed
   headers and layouts are **UNVERIFIED (QL6)**. Run ADR 0005
   §§5.6–5.7 and 6 on x86_64 and aarch64 Linux, GNU and musl
   separately. Prove prototypes, variadics, types, constants,
   layouts, link origin and native returns. Apply the native
   success, refusal, Miri and owned validator tests there.
   [ADR 0005 5.6–5.7 and 6: Firm]

   | Row and call site | Caller | Exact operation and restriction | Ordered Linux headers |
   |---|---|---|---|
   | 1 `linux-clock` | P/W via driver | `clock_gettime`/2, `CLOCK_BOOTTIME` or `CLOCK_MONOTONIC` | `time.h` |
   | 8 `linux-random` | W | `syscall`/7, `SYS_getrandom`, flags 0 and sheet 8 buffer and padding | `errno.h`, `unistd.h`, `sys/syscall.h` |
   | 11 `unix-nodump`, limit | P/W | `setrlimit`/2, `RLIMIT_CORE`, both limits zero | `sys/resource.h`, `sys/prctl.h` |
   | 11 `unix-nodump`, set | P/W | `prctl`/5, `PR_SET_DUMPABLE`, all value operands 0 | same row 11 list |
   | 11 `unix-nodump`, get | P/W | `prctl`/5, `PR_GET_DUMPABLE`, unused operands 0 | same row 11 list |
   | 15 `linux-mount` | P | `mount`/5, typed personal profile §5.11 | `sys/mount.h` |
   | 25 `linux-role-ids`, clear groups | W, changed scope | `setgroups`/2, zero and checked dummy | `grp.h`, `unistd.h` |
   | 25 `linux-role-ids`, set GIDs | W, changed scope | `setresgid`/3, all G | same row 25 list |
   | 25 `linux-role-ids`, set UIDs | W, changed scope | `setresuid`/3, all U | same row 25 list |
   | 25 `linux-role-ids`, count groups | W, changed scope | `getgroups`/2, zero and checked dummy | same row 25 list |
   | 25 `linux-role-ids`, read GIDs | W, changed scope | `getresgid`/3, three separate outputs | same row 25 list |
   | 25 `linux-role-ids`, read UIDs | W, changed scope | `getresuid`/3, three separate outputs | same row 25 list |
   | 26 `linux-capabilities`, set | W, changed scope | `syscall`/7, `SYS_capset`, V3/self, zero mask and padding | `unistd.h`, `sys/syscall.h`, `linux/capability.h` |
   | 26 `linux-capabilities`, get | W, changed scope | `syscall`/7, `SYS_capget`, V3/self, separate result and zero padding. Prove the `CAP_SYS_ADMIN` mask for P's pure parser. | same row 26 list |
   | New `linux-personal-openat`, open | P/W | `openat`/3, no creation. Always `O_CLOEXEC` and `O_NOFOLLOW`. Use `O_RDONLY,O_DIRECTORY` for walk directories and the target. Use `O_PATH` for inspected leaves: installed images, `/dev/null`, the `/dev/fuse` identity check, unmanaged leaves and the post-lock name check. Use `O_RDONLY,O_NONBLOCK` for the lock acquisition fd and settings file. Use `O_RDWR,O_NONBLOCK` for the parent's device hand-off fd. `AT_FDCWD` is only for absolute root bootstrap or the settings file. Other calls are relative to a checked directory fd. | `fcntl.h`, `unistd.h`, `errno.h` |
   | Same, fd adoption | P/W | No C call. `OwnedFd::from_raw_fd`/1 adopts only successful `openat` output, once. | same openat list |
   | New `linux-personal-limits` | P/W | `getrlimit`/2, W reads `RLIMIT_CORE`; P also reads `RLIMIT_CPU,RLIMIT_AS,RLIMIT_DATA,RLIMIT_STACK,RLIMIT_NOFILE`. | `sys/resource.h`, `errno.h` |
   | New `linux-personal-fd-flags` | P/W | `fcntl`/2, `F_GETFD` or `F_GETFL` only. | `fcntl.h`, `errno.h` |
   | New `linux-personal-nnp`, set | W | `prctl`/5, `PR_SET_NO_NEW_PRIVS`, value 1 and three typed zeros | `sys/prctl.h`, `errno.h` |
   | Same, get | W | `prctl`/5, `PR_GET_NO_NEW_PRIVS`, four typed zeros and result 1 | same nnp list |
   | New `linux-personal-mask`, full set | P/W | `sigfillset`/1, initialized owned storage | `signal.h`, `pthread.h`, `errno.h` |
   | Same, remove | P/W | `sigdelset`/2, §5.5 exclusions | same mask list |
   | Same, membership | P/W | `sigismember`/2 for checked signals | same mask list |
   | Same, block and read | P/W | `pthread_sigmask`/3, `SIG_SETMASK` with exact set or null set for read-back. Use its error result. | same mask list |
   | New `linux-personal-default-signal` | P/W | `sigaction`/3, the four signals in §5.6 with `SIG_DFL`, empty action mask and flags 0, or null new action for read-back | `signal.h`, `errno.h` |
   | New `linux-personal-stop-wait`, empty set | P/W for action masks | `sigemptyset`/1 | `signal.h`, `time.h`, `errno.h` |
   | Same, add | P | `sigaddset`/2, one of the three stop signals | same stop-wait list |
   | Same, pending | P | `sigpending`/1 with distinct output | same stop-wait list |
   | Same, timed wait | P | `sigtimedwait`/3, three-signal set, null info pointer, checked timeout 0–250 ms. Accept only those signals, timeout or interruption. | same stop-wait list |
   | New `linux-personal-model-poll` | W | `poll`/3, exactly two distinct borrowed fds, device then control. `POLLIN` and initially zero revents on each, 1–250 ms. Validate count and all four readiness/error bits per role, consume no bytes. | `poll.h`, `errno.h` |
   | New `linux-personal-umount` | P | `umount2`/2, verified target, exact `MNT_FORCE,MNT_DETACH,UMOUNT_NOFOLLOW` union | `sys/mount.h`, `errno.h` |

3. Use the model poll only on idle/INIT turns where both roles can
   run. During a live model call take the
   [seams §5.7a](seams-and-scheduling.md#57a-the-linux-mount-owners-wait)
   short pause through `Clock::wait` (at most 1 ms), and run one
   nonblocking control step with first mount §5.4a's drain. Rows 30
   and 31 remain UDP routes and have no caller in this build.
   [First mount §5.4a points 7–8 and seams §5.7a: OWN for the model route]

   | Safe library route | Callers and proof owed |
   |---|---|
   | Std argument and environment, working directory and wall sample, short sleep | P/W. Exact exec arguments, chosen environment, unchanged due time and clocks on return. |
   | Std file read/metadata, read_link, read_dir, descriptor clone and close | P/W. Bounded read-only proc files, qualified proc links and referent metadata, and exact `/proc/self/fd` and retained-target listings. W checks the immediate settings directory by path under ADR 0020 decision 1. P uses safe std file try-lock and verifies both modes and busy refusal. |
   | Std Unix streams, stdio, spawn, process group, child try-wait and kill, worker diagnostics and parent exit status | P/W for control, W for diagnostics and P for spawn, custody and verdict status. Prove paired stream type by creation and inheritance, modes, closed-peer operation and §§5.6, 5.8 and 7 outcomes. |

### 5.13 Detach scope

1. Follow first mount §5.4a point 6. Close any parent device copy,
   request kill only with Owned custody, and then perform the one
   authorized detach before waiting for reap. Its authority and
   result use §5.11's table. Call only §5.12's typed `umount2`.
   The fixture owns propagation. Q9 owns any later identity route.
   Report caller failure, detach and reap separately. [ADR 0020
   decision 4: Working]

## 6. Arithmetic

1. Check decimal accumulation, hex widths, byte counts and duration
   subtraction and conversion before using them. Refuse overflow,
   truncation and excess. Apply §5.1 and the proc caps in §§5.2 and
   5.11. Take protocol deadlines and drain caps from first mount
   §5.4a and the settings cap from ADR 0020 decision 1. [OWN]

## 7. Errors and failure

1. Dispose of launch descriptors on refusal. Apply first mount §5.4a
   for cancellation, cut and timing. Decide the end and release the
   lock and all device and control fds before exit. Never resume.
   [ADR 0020 decisions 4, 16–18:
   Working for 4, Firm for 16–18]
2. The parent's only report is its exit status. Exit 0 means
   confirmed clean end. Otherwise exit
   `1 + detach + 3*reap + 9*time`. For detach and reap use 0 for
   not needed, 1 for confirmed and 2 for unconfirmed. For time use
   0 for known and 1 for unconfirmed. The fixture decodes the status,
   prints failures and cleanup outcomes, and records caller failure
   independently. It completes teardown if needed and counts a
   missing status as an unsuccessful run. The parent never writes
   to fd 2, including panic or library messages, as tested by
   tracing those paths with a full pipe. **UNVERIFIED (QL1, QL4)**.
   Qualify the status through sudo on the pinned build. [OWN]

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

1. Run each plant alone, at its owning row's named assertion. Run a
   fault that breaks every launch only in that row's isolated check.
   M is the finite model. E is the two disposable kernels in
   [P1](first-read-only-mount.md#121-observed-behaviour). H is all
   four hosted L37.1 labels. ABI is the isolated native site build
   on the four Linux triples in §5.12, including the library floors.
   E/H install the personal model build and its fault variants.
   Keep shared and lab profile controls separate. [OWN]
2. Record exact launcher, worker, driver, fixture, package, gate
   and approval revisions, test paths, build flags, toolchain,
   libraries, sudo profile, kernel build, image, label, architecture,
   confinement, actual mount options and detach flags. Record caller
   bytes/error and both clocks, detach entry/result/confirmation, and
   child exit/reap independently. Record fixture end and holders.
   Requalify as L37.1 and ADR 0005 §5.7 require.
   [ADR 0004 L37.1: Working; ADR 0005 5.7: Firm]

| Case | Venue | Stimulus and expected assertion | Launcher or fixture fault |
|---|---|---|---|
| Entry (§5.1) | E/H, M | Submit a different valid tuple to the grant. At each image's argv check submit joined or reordered arguments. Substitute PATH, argv[0], environment, image path, loader or library separately with valid argv. Try each forbidden image type, owner or mode, among them a nonregular, set-id or non-executable image, and wrong ownership or write permission on the executable and on an ancestor. Require refusal before exec for bad components, an empty worker environment and unchanged IDs, image and load selection under substitution. The grant denies the other tuple and the argv check refuses malformed arguments. | Widen the grant, accept malformed argv, trust substituted input, or waive the corresponding file check. Check the local entry decision before exec. The Role row owns U/G validation. |
| Parent role (§5.2) | E/H, M | Use uid 0 and valid argv. Remove effective mount capability and, separately, use a foreign namespace. Assert refusal before opening the lock/device or spawning. | Skip the capability or namespace comparison. A later mount refusal does not satisfy the assertion. |
| Worker role (§5.2) | E/H, M, ABI | At each image's own validation point inject an invalid U or G. Around the worker drop observe IDs and threads. Substitute a wrong saved ID, residual group, extra thread, ambient bit or zero no-new-privileges read-back one at a time. Keep CapInh live through the ID drop and check successful clearance before input. | Skip the selected ID or role check, or skip sheet 26 with live CapInh. Assert the decision at that check. Use the owned result validator for each capability word. |
| Proc and bounds (§§5.2, 5.11, 6) | M/E/H | Feed valid rows and separately malformed, repeated, missing, truncated or over-cap fields. Probe overflow in length and duration conversion. Assert each reader or conversion rejects before authority is derived. | Accept a bad status/stat record, shortened namespace link, over-cap mountinfo, or overflowing length/duration. This row owns parsing and caps. Target owns readable but contradictory topology. |
| Dumps (§5.3) | E/H, ABI | Use a positive marker collector for plain and piped collection. In isolated preflight provide nonzero `suid_dumpable`. In each image separately return nonzero from `PR_GET_DUMPABLE` or in either `RLIMIT_CORE` field. Assert refusal at the respective check. Across both execs and attempted setters assert reset order and gap protection. | Accept nonzero policy, skip a dumpability or core-limit read-back or omit a sheet 11 reset. Check order directly even when the reset value was already zero. Run these faults only here. |
| Entry state and budgets (§5.4) | E/H | Start in a caller cwd other than `/` and require `/` in the parent before launch opens and at worker entry. Check umask and session. At preflight supply invalid umask or terminal state, finite CPU or a tight AS, DATA, STACK or NOFILE read-back separately. Assert refusal at that check. At the qualified minima trace reservation before lock and cut under pressure. The fixture separately rejects bad scheduling, affinity, locked memory or timer state at outside qualification. | Keep the caller cwd, accept the staged entry or limit violation, qualify the staged outside state or reserve cleanup storage after lock. The fixture owns the four outside qualification checks. |
| Mask, relay and loop (§§5.5–5.7) | M/E/H, ABI | Exercise sudo stop relay before spawn, at mount entry and at service. In isolation present a fatal or stopping relay outside the mask and require qualification to fail. Stage pending stop at the spawn check. Deliver timer, CPU, file-size and job-control signals at the signal seam. Check exact mask and worker group. Flood stops during grace and after cut. Check capped sleeps. | Qualify the unsafe relay, omit a required mask bit, spawn on pending stop, inherit the parent's group or use a signal wait during grace or reap. Run mask faults at the mask assertion only. Personal stop owns drain and interruption plants. |
| Custody (§5.6) | M/E/H, ABI | Enter with SIGCHLD or a stop signal ignored and check the corresponding default after masking. Supply separate EINTR and non-EINTR child wait errors. Assert Owned survives EINTR and Lost bars a kill. | Omit the staged disposition reset, lose custody on EINTR, signal after loss or use a bare PID at the handle check. Personal stop owns cut ordering. |
| Descriptor entry and ready (§5.8) | M/E/H | At each audit inject an extra fd, an fd 2 with `FD_CLOEXEC` set, or fd 0, 1 or 2 missing in turn, which a listing could reuse. Include a leak past worker spawn. Trace the parent closing its copy of the worker's peer immediately after spawn. Observe listing closure and fill the ready direction before ready. Assert audit refusal, listing closure and prompt nonblocking ready failure respectively. | List before standard fd validation, accept an extra fd, a missing standard fd or the bad fd 2 flag, retain the worker's peer in the parent, retain the listing descriptor or use blocking ready. Personal stop owns device closure and the isolated unsuppressed closed-peer control. |
| Originals and output (§5.9, §7) | E/H | Drop the worker's clones of fds 0 and 1 and require both originals to stay open until exit. Capture the worker notice in isolation and require it on fd 2. Fill the pipe on fd 2 and leave its reader open and idle. Require prompt parent exit with the encoded status. Trace a parent panic and a library failure separately with the same full pipe and require no fd 2 write. | Count either clone drop as original closure, claim device closure at clone drop, omit or send the worker notice to stdout, or make the parent write to fd 2. Run wrong-fd worker output only in the isolated capture. Personal stop owns cutoff timing and the process-start trace. |
| Lock (§5.10) | E/H | A qualified root holder takes each lock mode separately. Assert immediate busy refusal. In the broken setup try both modes as the other uid and fail qualification. Substitute a FIFO and require prompt refusal. Replace the lock with another compliant inode before the retry walk. Probe competing lock acquisition during cleanup before its decision. | Block or continue on busy, qualify the other-uid setup, open the FIFO blocking, skip the post-lock identity check or release before the cleanup decision. Assert at the named open, lock or identity step. |
| Target (§§5.10–5.11) | M/E/H | Swap the empty retained target's name with an occupied directory between open and listing. Assert the listing still reports the retained directory empty. Use an empty replacement for the final identity refusal. Stage a non-private ancestor or conflicting before-mount topology separately and refuse before target access. Refuse linked, occupied, dot, overlong and out-of-alphabet targets. | List by target name, skip the final identity check, accept non-private or conflicting preflight topology, or admit one of the forbidden paths. The listing assertion precedes the final rewalk. |
| Admission, settings and model (§2, §5.10) | M/E/H | Run ADR 0020's unmanaged, one-file and model cases including daemon marker survival. Inject sheet 8 failure after valid settings and role checks, before ready. Assert the matching local fence, read identity, tuple rejection or refusal before ready. | Skip an absence or live fence, read settings as root, allow a bad tuple or stale permit, or ignore entropy failure or use a fallback. Originals and output owns the notice. |
| Options, mount refusal and detach (§§5.11–5.13) | M/E/H, ABI | Trace target access from mount entry. With valid U and G trace the mount arguments and require exactly those of §5.11, with no `allow_other`, exact `user_id` and `group_id`, and a `rootmode` without permission bits. Fail spawn and check fd closure. Try mount error with proved absence. Supply an identifiable attachment with bad options at first read-back or changed options later. Require no serve after bad initial read-back, and cut and detach in both cases. On an authorized cut require the traced `umount2` flags to be exactly the union of `MNT_FORCE`, `MNT_DETACH` and `UMOUNT_NOFOLLOW`. After detach vary call success and readable confirmation independently. | Add `allow_other`, change either ID or set a `rootmode` permission bit in the mount arguments. Omit each detach flag in turn or add `MNT_EXPIRE`. Touch target via VFS after mount entry, leak a spawn-failure fd, detach on definite refusal, serve with wrong options, withhold detach solely for options, or confirm with just the call result or just the list. Personal stop owns the missing-ID and later identity-failure cases. |
| L3 and writes (§5.11) | E/H | Isolate mount flags and mode mapping as separate barriers with a synthetic set-id executable and device type. Run first mount §5.12 writes and open refusals. Assert the applicable barrier or refusal directly. | Drop either L3 barrier in its isolated check or accept a prohibited write or open. |
| Inventory and live wait (§5.12) | M/E/H, ABI | Verify staged approval and per-site proof. Require the inventory check to reject a single unapproved site. At idle trace a model poll and require exactly device and control roles. Queue a second device request during a live model call and observe one short pause and control step. | Add a site or edge without approval, change a header or ABI type, use a UDP role in model poll or poll the live call's device. Personal stop owns control-error precedence. |
| Personal stop and fixture (§5.13) | M/E/H as in first mount §10.5 | Run each first mount Personal stop case with its assertion. For initial read-back failure include continued unreadability, separately a readable contradiction, and later unreadability with a saved ID. Record caller failure, detach, reap and fixture end separately. | Use the first mount plants here. Keep the unsuppressed closed-peer control isolated. Assert authorized detach in the unreadable initial case, refusal in the latter two, and failed teardown if a holder remains at session end. |

3. Keep every [ADR 0020 acceptance gate](../adr/0020-personal-read-only-mount.md#acceptance-evidence)
   with its supplier, venue and revisions. This includes the separate
   real-network, ordinary host, driver, node table and kept-answer
   gates, guest stop evidence and regular-daemon packaging.
   Acceptance lifts only the launcher specification gate.
   [ADR 0020, Acceptance evidence: Firm]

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
| D2 | DECISION | [ADR 0004](../adr/0004-architecture.md), accepted 2026-11-20 as amended, C4.3, C5.5, L3, L7, L37.1, O24–O26 | §§1, 5, 9–11 |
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
| QL1. Installed entry and relay | Does the pinned sudo/session/loader profile enforce §§5.1 and 5.7, including literal argv selection, no unmasked fatal or stopping relay, and the verdict status? Trace each denial and the exec-to-mask interval on each build. |
| QL2. Proc and budgets | Does the pinned proc view satisfy all selected fields, links, descriptor shapes and host identities in §§5.2–5.4 and 5.8? Compare with independent observations and measure preflight and cleanup at the stated resource minima, under the stated schedule and timer profile. |
| QL3. Dump and ID reset | With the required zero reset setting and limits, do both exec and ID setter sequences satisfy #394? Exercise a working marker collector, both collection modes, and trace and device-access denial across each interval. |
| QL4. Safe std actions | Does std implement the prescribed custody, original fd life, wait and closed-peer rules? Trace PID churn, stdio and child setup, closed peers and safe library return values on each build. Check §7's no-write rule with a full pipe. |
| QL5. Lock and attachment | Do the stated lock, anchored listing and before/after mountinfo predicates identify the same object and convey only claimed authority? Compare device/inode and all selected records against outside observations with §10.5's races and refusals. |
| QL6. Headers and ABI | Do the proposed ordered headers and per-site assumptions hold on each GNU and musl triple? Run ADR 0005's native type, constant, signature and layout controls, including the capability bit, reserved signals, signal layouts, flags and errno paths. |
| First mount Q1, Q9, Q10 | Run the cited held-write, hostile path and ordinary-host identity cases and measure parent loss and every stop budget interval separately on each exact candidate. Blocks ordinary hosting even with models. |

## 14. Review

See the [review record](../reviews/2026-12-31-649-personal-mount-launcher.md). The
[stop state tables](../reviews/2026-12-31-647-stop-state-tables.md)
record the inherited stop ordering.
