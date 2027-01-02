<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://www.ironafs.org/brand/ironafs-logo-on-dark.svg">
  <img alt="IronAFS" src="https://www.ironafs.org/brand/ironafs-logo-on-light.svg" width="420">
</picture>

# IronAFS™

[![Project status: WIP, initial development, no stable release yet](https://www.repostatus.org/badges/latest/wip.svg)](https://www.repostatus.org/#wip)
[![Licence: GPL-3.0-or-later](https://img.shields.io/badge/licence-GPL--3.0--or--later-blue)](LICENSING.md)
[![Built with AI models from five families](https://img.shields.io/badge/AI--assisted-5%20model%20families-informational)](AI.md)

A modern AFS client, written in Rust, with one shared core for every
operating system and no kernel code of its own.

Website: <https://www.ironafs.org>

> [!IMPORTANT]
> **Early development: not ready for use.** There is no client for use and
> no release yet. This repository holds the decisions, the rules, the
> specifications and the first crates ([below](#what-is-here-today)). The
> current work is the
> [M2a milestone](https://github.com/ironafs/ironafs/milestone/3), the core
> and Linux, read-only; all of the
> [milestones](https://github.com/ironafs/ironafs/milestones) show the plan.

## Why

The AFS clients in wide use run in the kernel. OpenAFS and AuriStor ship
their own kernel components: a module on Linux, a kernel extension on
macOS, a driver on Windows. Linux also has kafs, an AFS client built into
the kernel itself, for Linux only. (OpenAFS also includes a FUSE client,
which Debian packages as experimental and read-only.) Kernel code from
outside the operating system is getting harder to ship:

- **On macOS,** third-party kernel extensions need Reduced Security on Apple
  silicon, set by the user in Recovery. Apple's user-space alternative for
  file systems is FSKit.
- **On Linux,** the kernel keeps no stable interface for modules, some symbols
  are only for GPL-tagged modules, and on Debian, for example, Secure Boot
  blocks unsigned modules built outside the kernel tree. FUSE lets a file
  system run in user space instead. For per-user correctness, the planned FUSE
  layer starts with entry and attribute caching off and uses neither
  passthrough nor the writeback cache. The kernel would then ask IronAFS again
  for every lookup and attribute read, so IronAFS expects metadata-heavy work
  to be slower than with those results cached in the kernel, until measured.
- **On Windows,** new kernel drivers must, with some exceptions, be signed
  through Microsoft. Windows 11 24H2 and later, and Windows Server 2025, are
  removing default trust in older cross-signed drivers, apart from an allow
  list. IronAFS plans a small SMB server of its own on the local machine
  instead, reached through Windows' own SMB client (see below).

All three systems offer a way to expose files without third-party kernel
code: FUSE and FSKit as supported filesystem interfaces, and on Windows, if
the gate passes, Windows' own SMB client talking to a local server. IronAFS
is a client built for that world: one core for all three, in safe Rust,
outside the kernel. The sources are in two research notes:
[kernel code against user space](docs/research/2026-11-20-kernel-code-and-user-space.md)
and [AFS clients without kernel code](docs/research/2026-11-18-driverless-afs-clients.md).

## Goals

- **Do what users of an AFS client rely on.** `/afs`, tokens and `aklog`,
  the `fs` commands, mount points, ACLs and volume access, against existing
  cells; then add what a client written today can. Where IronAFS will
  differ, [ADR 0004](docs/adr/0004-architecture.md) says so. Two
  differences matter most:
  - **One AFS identity per account, for now.** As designed (ADR 0004,
    C41), a local account on Linux and macOS holds one AFS identity per
    cell: installing a token for another identity in the same cell, from a
    second login, a batch job or an administrator's second identity,
    replaces it for every process of that account. On Windows each logon
    is planned to be its own context; the elevated and limited processes
    of one sign-in share it. Separate identities within one account on
    Linux, close to AFS process authentication groups (PAGs) or better,
    without kernel code and as an optional feature that is off by default,
    are planned work for M2b: research, then experiments that try it on
    Linux, then a design decision
    ([#275](https://github.com/ironafs/ironafs/issues/275)).
  - **Nothing in AFS gains local privileges.** Set-uid and set-gid bits
    and device files in a cell grant nothing on the local machine.
- **Share as much as possible.** One core does everything that is not
  operating-system specific; each platform adds only a thin layer.
- **No kernel code of our own.** FUSE on Linux, FSKit on macOS, and on
  Windows a small SMB server of our own on the local machine, reached through
  Windows' own SMB client. Other systems with FUSE, or a similar interface,
  can follow.
- **Safe by construction.** Everything that parses data from the network is
  safe Rust, with no `unsafe` and no panics on bad input. The only `unsafe`
  in the tree is in one crate, `ironafs-os`, the operating-system bindings:
  each site is on a closed list and checked against it
  ([ADR 0005](docs/adr/0005-ironafs-os.md)).
- **Few dependencies, all of them readable.** IronAFS writes its own protocol
  code (Rx, XDR, the FUSE wire protocol) and its own plumbing. In shipped
  code, third-party crates are used only where writing them ourselves would
  be less safe: mainstream cryptography, and each operating system's own
  interfaces. Today the workspace has no third-party crate at all. Testing
  adds one exception, the fuzzing engine's binding (`libfuzzer-sys`, pinned
  in the separate `fuzz/` crate, with the nine crates it brings). Every
  dependency is a recorded decision by the maintainer. The reasons are
  supply-chain security and code anyone can audit (rule 21 of the
  [coding standards](docs/coding-standards.md)).

## The planned design

Three thin platform layers (FUSE on Linux, FSKit on macOS, a local SMB
server on Windows) sit on one shared Rust core, which the `afs` command line
uses too:

```
                 afs command line
                        |
   +--------------------------------------------+
   |  IronAFS core (Rust, shared by all)        |
   |  Rx and its security classes, XDR,         |
   |  protocol clients, cache manager,          |
   |  tokens, configuration                     |
   +--------------------------------------------+
        |                |                 |
   FUSE layer      FSKit layer       SMB layer
     (Linux)         (macOS)          (Windows)
```

This is the intended shape; the crates that exist so far are listed
[below](#what-is-here-today). The architecture is decided in
[ADR 0004](docs/adr/0004-architecture.md), accepted on 2026-11-20.

**Windows, planned:** an online path through Windows' own SMB client to an
SMB 3.1.1 server of IronAFS's own on the local machine, as `\\afs` where
that name can be used and otherwise by the loopback address, behind a gate on
identity, security, application compatibility and coherency. What has been
measured is the transport: Windows' SMB client reaching a listener on the
local machine beside Windows' own file sharing, on Windows 10 22H2 and
Windows 11 24H2 and 26H2, to the client's first packet. A full SMB session has not been
measured yet ([the UNC note](docs/research/2026-11-19-windows-unc-without-a-driver.md)).
A Cloud Files replica may follow later as an optional offline companion,
and becomes the Windows surface if the gate fails; if both fail,
Windows has no surface until one passes. ADR 0004 records this
decision ([part 2](docs/adr/0004-architecture-2-os-layers.md), L15).

**Planned platforms** ([part 2](docs/adr/0004-architecture-2-os-layers.md),
L37 to L39):

- tier 1: Ubuntu 24.04 and 26.04 (x86_64 and aarch64), on qualified hosted
  kernel builds; macOS 27 on Apple silicon; Windows 11 Pro 26H2
  (x64), in a workgroup at first;
- tier 2: Windows 11 Pro 26H2 (Arm64), in a workgroup at first; Windows 10
  Pro 22H2 (x86_64), in a workgroup, SMB only, with Extended Security
  Updates and the current cumulative update, until 2027-10-12;
- candidates: Ubuntu's generic kernels, until tested on a native kernel
  (L37); and RHEL 7.9, 8.10, 9 and 10, Debian 12 and 13, Windows 11 Pro
  25H2, Windows 11 Home, Enterprise and Education, static musl builds,
  and FreeBSD (L39). Each becomes a target only on the conditions its decision names,
  such as a named test venue that qualifies it.

**Order of work** ([part 3](docs/adr/0004-architecture-3-operations.md),
O50). A plan, with no dates:

1. M2a: the core and Linux, read-only and unauthenticated; a small Windows
   SMB identity spike runs beside it.
2. M2b: rxkad, the security class existing cells use, with `aklog`, once
   a specification route for rxkad that meets ADR 0001 exists.
3. M3: writes and locks on Linux.
4. M4: macOS.
5. M5: Windows.
6. M6: rxgk and other security work.
7. M7: proposed later work.

## What is here today

The specifications the code is written from are in
[docs/specs/](docs/specs/README.md). All but one, the test cell's, still have
the status `draft`, including those whose code has landed.

The client crates, under `crates/`, and what each holds now:

- `ironafs-xdr`: the XDR codec, with a size cap on every variable-length item,
  one memory budget per message, and a strict decoder.
- `ironafs-fuse`: the Linux layer's own codec for the FUSE protocol. It
  decodes the requests it handles and encodes the replies, and does no I/O.
  An optional feature, for tests and the lab mount, adds a driver that reads
  and writes `/dev/fuse`.
- `ironafs-os`: the operating-system bindings, the few calls that need
  `unsafe`, behind safe interfaces. It builds only for x86_64 and aarch64
  Linux (glibc and musl), aarch64 macOS and x86_64 and aarch64 Windows (MSVC),
  each by its exact Rust target.
- `ironafs-config`: the parser for IronAFS's strict subset of TOML, the checks
  of the local and policy configuration, and the canonical cell name.
- `ironafs-crypto`: the cryptography interface, the random generator built
  only from the entropy source it is given, and SHA-256 and HMAC-SHA-256 for
  the control schema's digest and for opaque references.
- `ironafs-time`: the clock and randomness interfaces and the 64-bit time
  types. Interfaces and types only.
- `ironafs-clock`: the safe production `Clock` driver over `ironafs-os`'s raw
  monotonic clock reads and standard-library wall time, with the helper-thread
  pause.
- `ironafs-budget`: the pure process byte account and its reservation receipts.
- `ironafs-vfs`: the contract between the core and the platform layers: its
  values (capabilities, names, attributes, errors, extensions and
  invalidations) and the operations of the read-only milestone. The
  operations that change a volume are not there yet.
- `ironafs-rx`: Rx's packet codec, the outgoing calls and the answers to a
  server's own calls, both without authentication, and the `Rpc` interface.
  The lab listing and mount owners enable single-packet request resends for
  their five typed reads.
- `ironafs-net`: the UDP sockets under Rx, IPv4 only so far.
- `ironafs-proto`: the requests and replies for finding a volume and reading
  from a file server, and the directory format.
- `ironafs-client`: the calls and checks that turn those into the lab's
  listings, file reads and read-only mount answers.
- `ironafs-events`: the event catalogue, with redaction, rate limits, metrics
  and health, and the encodings for journald and syslog.
- `ironafs-cache`: the cache's `Disk` interface and its types. Interface only,
  so far.
- `ironafs-cli`: the `afs` command line, a placeholder that prints its
  version.

Tools for building and testing it, not part of the client:

- `xtask`: the repository's automation (`cargo xtask check` and the checks
  it runs).
- `ironafs-rx-lab`: the listing and mount programs for the isolated lab, and
  the model servers they are tested with. The fixed mount programs are
  `ironafs-rx-mount`, `ironafs-rx-mount-routes`, and
  `ironafs-rx-mount-combined`. The combined program's production promise
  supplier always returns `None`.
- `ironafs-sim`: the deterministic simulator: its scheduler, trace, replay and
  models of the servers' procedures. No client crate runs in it yet.
- `ironafs-test-support`: the seeded generators, clocks and random bytes
  the tests use, and a scripted core for the layers' tests.
- `ironafs-bans-canary`: planted calls to every banned item, which prove
  the lint bans fire.
- `fuzz/`: the fuzz targets, outside the workspace, on their own nightly
  toolchain.

## Compatibility

IronAFS is being designed to speak the AFS-3 protocol family (Rx, with its
security classes) and to work with existing AFS cells. It does not support any
server yet. In an isolated lab, on 2026-12-27, its test mount listed one
volume of OpenAFS servers and read two small files correctly, without
authentication
([#591](https://github.com/ironafs/ironafs/issues/591#issuecomment-8141336560)).
The first target is the maintained OpenAFS 1.8 line
([ADR 0004, part 3](docs/adr/0004-architecture-3-operations.md), O39,
which also names what is excluded). Other AFS-3 servers, AuriStor included,
are a goal, and each is listed as supported only once it passes the
interoperability suite.

## How IronAFS is built

One person builds IronAFS with AI models from **five families**. Each has a
main role (the table; [AI.md](AI.md) has the others), and **every change with a
required review is reviewed by a family that wrote none of it**: models from
other families tend to miss different things. A fresh Claude Code or Codex
session may take the second seat under workflow §2, and the review record
says when it does. The more a mistake could cost, the more reviews a change
needs ([docs/workflow.md](docs/workflow.md)).

| Family | Models | Role |
|---|---|---|
| Anthropic | Claude Opus 5.6; Claude Mythos 5.2 (security reviews, judgements and architecture decisions) | Plans, routes and checks the work. Implements when needed and reviews others' work. See the [Mythos preference in §2, "Security review"](docs/workflow.md#seats-by-class). |
| OpenAI | GPT-6.2 Sol; GPT-6.3 Astra (security reviews, judgements and architecture decisions) | Sol implements by default through codex, and Astra when the difficulty warrants it. OpenAI also holds review, design and research seats. |
| Zhipu | GLM 5.3 | Optional extra reviews of others' code, and required ones when no family ahead of it in the [review order](docs/workflow.md#seats-by-class) can take them; may write code once a later change settles how its code is received, checked and run |
| Google | Gemini 4 Neon; Gemini 4 Carbon as its fallback | First, second-family and security reviews; implementation via agy when codex is out of quota |
| DeepSeek | DeepSeek V4.1 Flash | Research; reviews when no family ahead of it can take the seat |

Model versions change; [AI.md](AI.md) always has the current list.

**The human stays in charge.** Every commit that lands on `main` is shown to
the maintainer with its exact message, and made only after their approval.
Every squash merge to `main` must end with trailers that give its class, which
models wrote it (or `none`), which independent ones reviewed it (required for every class but
editorial fixes) and the maintainer's sign-off; the
[errata](docs/reviews/2026-11-21-commit-message-errata.md) record the early
exceptions. Every decision carries its full review history, findings included.
[AI.md](AI.md) explains how to read it all.

**Contributors may use AI too.** Disclose it in the commit trailers, write
your own sign-off in the pull request description, and answer for the change
([CONTRIBUTING.md](CONTRIBUTING.md)).

## Where to start reading

- [docs/adr/](docs/adr/README.md): the decisions, each with its full review
  history.
- [AI.md](AI.md): how AI models are used to build IronAFS, and how commits
  credit them.
- [docs/workflow.md](docs/workflow.md): how a change is classed, made and
  reviewed.
- [docs/coding-standards.md](docs/coding-standards.md): the rules for Rust
  code, tests and layout.
- [docs/specs/](docs/specs/README.md): the specifications the code is
  written from, with their sources.
- [docs/reviews/](docs/reviews/README.md): which models reviewed each
  change, what they found and what was done.
- [docs/research/](docs/research/): the research the decisions rest on.

The rules and the specifications come first, on purpose. A filesystem
client parses untrusted network data and handles users' credentials. To contribute, [CONTRIBUTING.md](CONTRIBUTING.md) is all you need to
read.

## Building

```sh
cargo build
cargo run --bin afs
```

Today this builds a placeholder `afs` binary that prints its version.
Development uses the exact toolchain pinned in `rust-toolchain.toml`
(1.100.0). `rust-version` in `Cargo.toml` (1.100) is the minimum.

Run `cargo xtask check` for the local checks (install
[cargo-nextest](https://nexte.st/) first).
[CONTRIBUTING.md](CONTRIBUTING.md) explains the optional git hooks and how
to run each check on its own. CI runs the tests on Linux, and Clippy for
Linux, Windows and macOS. `ironafs-os` refuses to build on any other target
(see [above](#what-is-here-today)). The fuzz targets in `fuzz/` use their
own pinned nightly toolchain; `cargo xtask fuzz` replays their tracked
seeds (it needs `cargo-fuzz`, and runs on Linux and macOS only).

## Contributing

Questions, ideas and bug reports are welcome as
[issues](https://github.com/ironafs/ironafs/issues). Pull requests are
welcome too: [CONTRIBUTING.md](CONTRIBUTING.md) explains how a change gets
in, including how to disclose AI use. Everyone taking part follows the
[code of conduct](CODE_OF_CONDUCT.md).

## Security

Please report vulnerabilities privately: see [SECURITY.md](SECURITY.md).

IronAFS code and installers have no telemetry, crash uploads, usage
statistics or update checks, even as options, and send operational data only
to the OS log, the site’s chosen collector or a support bundle an
administrator chooses to share.

## Licence

Copyright © 2026 Adrian Ana. IronAFS is free software under the
[GNU General Public License, version 3 or later](LICENSE)
(`GPL-3.0-or-later`). You may use, study, change and share it. If you
distribute IronAFS, or a work based on it, you must license it under the
same terms and make its complete source available to the people you
distribute it to, by one of the methods the GPL allows. (Shipping it beside
other, separate programs does not put those programs under the GPL.) That
way IronAFS, and every version of it that is distributed, stays free and open
source, and improvements can flow back to its users and the wider community.
[LICENSING.md](LICENSING.md) has the details.

IronAFS contains no code from OpenAFS, AuriStor, the Linux kernel's AFS, Rx
and FUSE implementations, or libfuse
([ADR 0001](docs/adr/0001-licence-and-dont-copy.md),
[ADR 0007](docs/adr/0007-fuse-sources-not-read.md)).

AFS is the Andrew File System. IronAFS is an independent project and is not
affiliated with or endorsed by IBM, the OpenAFS Foundation or AuriStor. The
names of OpenAFS, AuriStor and other software are used here only to
identify software discussed in this documentation or intended as
interoperability targets.

IronAFS™ and the IronAFS logo are trademarks of Adrian Ana.
[TRADEMARKS.md](TRADEMARKS.md) explains how to refer to the project and to
modified versions; it does not limit the rights the licence gives.
