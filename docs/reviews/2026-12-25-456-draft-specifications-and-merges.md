<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Code on a draft specification: it merges on reviewed sections, and it does not ship (#456)

Class S: the rule decides what may merge into the decoders of untrusted input. Refs [#456](https://github.com/ironafs/ironafs/issues/456), which stays open: how a specification becomes `reviewed` is not decided here.

`claude-code:claude-opus-5-6` wrote the text and this record.

Base: `7098942a10568b6e2d29c7bf0ba99f879f8171b1`.

## What changes

[The specifications' README](../specs/README.md), "Status": code that implements a `draft` specification was not to merge, except a spike. Now it merges when the sections it implements have passed their class's review with no finding open, and it does not ship until the whole specification is `reviewed`. The other gates stay.

Four texts named the old rule or relied on it. `directory-format.md` and `volume-incarnation.md` now cite ADR 0004, C6, point 3, which is the gate that holds them. `local-ipc-windows.md`, Q4, now blocks the merge itself, because it contradicts a Firm line of the ADR. The research note on the spike no longer quotes the old sentence.

## Why

- At the base, 22 of the 23 specifications are `draft`, `test-cell.md` being the other. Two attempts to write the rule by which one leaves `draft` failed their reviews and are parked (#456).
- So the old rule stopped code also where the sections it implements have a review record and no fact is missing. The part of the contract crate and of the FUSE codec that is ready now is such code.
- What the old rule protected is that no code rests on text that nobody reviewed. The new one keeps that, per section.
- There is no release yet. Whoever builds `main` runs what is merged, so review before the merge stays the protection.

## Departures under the old rule

The rule was not kept. After the plan's order of 2026-11-28 (#41), which repeated it, at least these merged code that implements a draft, and none names the rule: `47b6f7f3` (events), `44e3d530` (XDR), `60bf0262` and `b1f0e343` (configuration), `05b46b54` (the opaque reference's HMAC), `5d946ba8` (#475, the contract's values) and `6f362e30` (the scripted core). #457 records all of them, with the state of their sections, and none ships before that.

## Checks

MISSING.

## Seats

MISSING.
