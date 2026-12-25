<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Code on a draft specification: it may merge, and it does not ship (#456)

Class S: the rule decides what may merge into the decoders of untrusted input. Refs [#456](https://github.com/ironafs/ironafs/issues/456), which stays open: how a specification becomes `reviewed` is not decided here.

`claude-code:claude-opus-5-6` wrote the text and this record.

Base: `7098942a10568b6e2d29c7bf0ba99f879f8171b1`.

## What changes

[The specifications' README](../specs/README.md), "Status": code that implements a `draft` specification was not to merge, except a spike. Now it may merge and does not ship. The other gates stay: ADR 0004, C6, points 3 and 4, each specification's open questions, and what an issue asks for.

## Why

- At the base, 23 of the 24 specifications with a status are `draft`, `test-cell.md` being the other. Two attempts to write the rule by which one leaves `draft` failed their reviews and are parked (#456).
- So the old rule stopped all code of the platform layers and the contract, also where the specification has a review record and no fact is missing.
- ADR 0004, C6, asks for a specification before protocol code, and for a reviewed one before the parts it lists. It does not ask that of the FUSE codec or of the contract crate.
- There is no release. Code on `main` reaches no user.

## A departure under the old rule

#475 (`5d946ba84227f6d962fbcec62e95ddcb3fd88b75`, 2026-12-24) added code of the contract crate while `vfs-contract.md` was a draft. Neither its pull request nor its record names the rule. The plan's order of 2026-11-28 (#41) held such code. The code itself passed its class S reviews.

## Checks

MISSING.

## Seats

MISSING.
