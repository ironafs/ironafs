#!/bin/bash
# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

set -euo pipefail
case "$(uname -m)" in
    x86_64) digest="$NEXTEST_SHA256_X86_64" ;;
    aarch64) digest="$NEXTEST_SHA256_AARCH64" ;;
    *) exit 1 ;;
esac
target="$(uname -m)-unknown-linux-gnu"
archive="$RUNNER_TEMP/stage-a-nextest.tar.gz"
url="https://github.com/nextest-rs/nextest/releases/download/cargo-nextest-$NEXTEST_VERSION/cargo-nextest-$NEXTEST_VERSION-$target.tar.gz"
curl --proto '=https' --tlsv1.2 --fail --silent --show-error --location --output "$archive" "$url"
printf '%s  %s\n' "$digest" "$archive" | sha256sum --check --strict
dir="$RUNNER_TEMP/stage-a-nextest"
mkdir -m 0700 "$dir"
tar -xzf "$archive" -C "$dir" cargo-nextest
printf '%s\n' "$dir" >>"$GITHUB_PATH"
