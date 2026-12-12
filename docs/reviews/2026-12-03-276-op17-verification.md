<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# #276 OP-17 verification closure

On 2026-12-03 Pacific the controller checked the remaining
source propositions from the opening of criteria §10. The checks
use the accepted criteria at `fe4eb49ae0db` with the correction
recorded at `e3ca6b3dc59c`, read at task head `9878d7509ef4`.
They close the source verification round under the existing §3.1
rule. The exclusion premises for K4, K1-kr as a lookup and K1-gl
retain their original scope and evidence labels. The DF1 proof
and measurement dispositions remain in force.

## Controller source checks

| Proposition | Check and limit | Permitted primary source |
|---|---|---|
| G2, three conditions | Confirmed in the parent/own-child example. SIGCHLD was never explicitly set to SIG_IGN for the case, SA_NOCLDWAIT was not specified, and the zombie was not reaped elsewhere in the program. The guarantee is scoped to the example with those conditions. An arbitrary requester's PID gains no such guarantee from this paragraph. | [pidfd_open(2), NOTES](https://man7.org/linux/man-pages/man2/pidfd_open.2.html), lines 79–109 |
| G3 and G3a | Confirmed the documented distinction. Holding an open descriptor for the old proc entry does not reserve its PID, and an operation on that dead process's descriptor never operates on a later process assigned its number. ESRCH is the usual failure, with no universal error promise. The initial lookup-by-number boundary in G3a remains an inference. | [Kernel proc documentation](https://docs.kernel.org/filesystems/proc.html), process-specific entries, line 36 |
| G4 | Confirmed both clauses. The pidfd variants avoid recycling during the invocation because the reference pins the process for that call. The socket forms read peer fields via proc and the publisher calls those fields unsuitable for authorisation because of races. No connect-time membership guarantee follows. | [systemd 262, sd_pid_get_session(3)](https://www.freedesktop.org/software/systemd/man/latest/sd_pid_get_session.html), lines 132–134 |
| G5, descriptor transfer | Confirmed SCM_RIGHTS passes an open-file-description reference into another process, equivalent to duplication into its descriptor table. This supports transfer of the connected socket. The separate, previously checked SO_PEERCRED timing does not identify the later holder. No frame-author or exclusive-reader guarantee follows. | [unix(7), Ancillary messages](https://man7.org/linux/man-pages/man7/unix.7.html), lines 255–267 |
| G6, presence and released-manual check | Confirmed SO_PASSPIDFD and SO_PEERPIDFD definitions in the public asm-generic socket header at v6.5 and absence in the same header at v6.4. Checked the absence of both spellings and SCM_PIDFD in the examined released unix(7) and socket(7) pages. This is an option-definition check for the OS control interface, with no ABI site approval, runtime kernel claim or FUSE wire fact inferred. | [Linux v6.5 public header](https://raw.githubusercontent.com/torvalds/linux/v6.5/include/uapi/asm-generic/socket.h), lines 128–129 · [Linux v6.4 public header](https://raw.githubusercontent.com/torvalds/linux/v6.4/include/uapi/asm-generic/socket.h) · [unix(7)](https://man7.org/linux/man-pages/man7/unix.7.html) · [socket(7)](https://man7.org/linux/man-pages/man7/socket.7.html) |
| G6a, draft description | The original October archive link was unavailable through the fetch. Checked the proposed manual text in the subsequent November 3 revision of the same documentation work. It describes a descriptor for the process reported by SO_PEERCRED and distinguishes stale/reaped handling. The thread identifies review and draft status. Retain RELAYED for the behaviour. G6a's conclusion about acquisition is an inference, with no released guarantee or substitute for DF1 evidence. | [Proposed unix(7) PIDFD documentation](https://lore.kernel.org/linux-man/20261103202211.13820-7-gnoack3000%40gmail.com/), proposed SO_PEERPIDFD paragraph and review replies |
| G7, FUSE lifetime and the mount-view inference | Confirmed E72's definition: the connection lasts until daemon death or filesystem unmount, and lazy detach leaves it alive until the last reference is released. The mount manuals describe copying the mount list and attaching the existing filesystem by bind. A copied or bound view shares the connection by inference from those descriptions. This does not prove mount-to-descriptor association, exclusive custody, or exact outstanding-request outcomes. | [Registered E72 v7.3 FUSE overview](https://raw.githubusercontent.com/torvalds/linux/v7.3/Documentation/filesystems/fuse/fuse.rst), lines 21–26 · [mount_namespaces(7)](https://man7.org/linux/man-pages/man7/mount_namespaces.7.html), lines 30–43 · [mount(8), Bind mount operation](https://man7.org/linux/man-pages/man8/mount.8.html), lines 267–278 |
| G8, ID assignment and audit case | Confirmed systemd 262 documents once per machine uptime and separately says a session ID is never reused while the machine is online. Its logind manual states the audit ID is used when auditing is available and the ID is already set, otherwise a separate counter is used. The within-boot argument uses systemd's documented scope. It supplies no Linux audit-counter wrap rule. | [pam_systemd(8), XDG_SESSION_ID](https://www.freedesktop.org/software/systemd/man/latest/pam_systemd.html), lines 104–109 · [sd-login(3)](https://www.freedesktop.org/software/systemd/man/latest/sd-login.html), line 35 · [systemd-logind.service(8)](https://www.freedesktop.org/software/systemd/man/latest/systemd-logind.service.html), lines 15–18 |
| G9, key serial | Confirmed the kernel documentation explicitly bounds uniqueness to the key's lifetime. Possible reuse after the lifetime remains inferred. Its closely related permission and lifetime rules do not prove boot-long uniqueness. | [Kernel key retention documentation](https://docs.kernel.org/security/keys/core.html), key properties, lines 35–53 |
| G9, POSIX session ID | Confirmed a new POSIX session takes the PID of the process creating the session, its leader. Reuse after the session ends remains an inference. | [credentials(7), Process group ID and session ID](https://man7.org/linux/man-pages/man7/credentials.7.html), lines 56–64 |
| G9, audit session ID | Confirmed the stable ABI describes a decimal u32 automatically assigned serially with each new login. The session-ID subsection gives neither inheritance nor wrap behaviour. Those propositions remain NOT VERIFIED. The distinct login-UID subsection confirms the access conditions the note attributes to that field. | [Kernel stable audit proc ABI](https://www.kernel.org/doc/Documentation/ABI/stable/procfs-audit_loginuid), lines 6–13 and 20–24 |
| §3.1, K4, K1-kr as lookup, K1-gl | The previous controller source check and independent verdict 01708c765e94 agree that the documented premises hold in their stated scope. E70 identifies the create-only extensions, the group extension supplies one group, the tree codec declines both, and setgroups(2) requires CAP_SETGID in the applicable user namespace. The keyctl operation that maps the special session ID is caller-scoped. Absence of lookup by another process's PID stays an inference from the documented interfaces examined. No evidence here changes the K3 registration question or opens K1-lb. | [Registered E70 v7.3 FUSE header](https://raw.githubusercontent.com/torvalds/linux/v7.3/include/uapi/linux/fuse.h), flags and request header · [setgroups(2)](https://man7.org/linux/man-pages/man2/setgroups.2.html) · [Keyring ID operation](https://man7.org/linux/man-pages/man2/KEYCTL_GET_KEYRING_ID.2const.html) · [keyctl(2), operation index](https://man7.org/linux/man-pages/man2/keyctl.2.html) · IronAFS codec §§5.4–5.5 at 121265617d2a |

## Independent verification

Patch SHA-256 `db85f20bbe32a4eb7a810821bf8383a81d0dd30fc7467a1223b26c3b7983a9e8`. The source
packet included the patch, the controller's checked propositions
and their permitted source locations. Each seat had only the inlined
material and returned structured output. The controller verified the
terminal result, input, served model and effort, tool scope and
both end checks.

| Scope | Served model and effort | Verdict | Verdict SHA-256 prefix |
|---|---|---|---|
| Earlier focused check of the existing closure record | GLM 5.4 Max | FAIL. The exclusion premises held within their scope and the round lacked a closure receipt. | `01708c765e94` |
| Verification of the new record and exact patch | GLM 5.4 High | PASS | `254f1e548d99` |
| Independent focused verification of the same record and patch | DeepSeek Flash High | PASS | `6f8b30df339c` |

The two closure seats cover the source record and its status changes.
Both gathered or reviewed related evidence earlier, and neither wrote
retained text in the note or criteria. Their scope leaves the
experiment plan's own required reviews for its exact revision.

The controller checked the seats' source-access limits against the
sources above. The new note passage sits in “Checked”. The exact G4
and G6 rows remain in §10.1, including the evidence limit on the
released manuals' silence. The three exclusion premises and their
labelled scopes precede the revised §3.1 disposition. The OP-17 row
retains the earlier dispositions and records this round's closure.
The referenced verification record is this file.

Written by codex:gpt-6 for the maintainer.
