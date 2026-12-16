# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Match the reviewed held-run replies against their bound digests and IDs."""

from unicodedata import normalize

from fixtures import match
from records import SHA

OWNER_TEXT_TEMPLATES = {
    "packet": (
        "approve dispatch packet {sha}",
        "i approve dispatch packet {sha}",
        "approve the dispatch packet {sha}",
        "i approve the dispatch packet {sha}",
    ),
    "release": (
        "approve release {repository} pull/{pr} run {run_id} attempt {attempt} "
        "{environment} environment {environment_id} sequence {sequence} receipt {sha}",
        "i approve release {repository} pull/{pr} run {run_id} attempt {attempt} "
        "{environment} environment {environment_id} sequence {sequence} receipt {sha}",
        "authorize release {repository} pull/{pr} run {run_id} attempt {attempt} "
        "{environment} environment {environment_id} sequence {sequence} receipt {sha}",
        "i authorize release {repository} pull/{pr} run {run_id} attempt {attempt} "
        "{environment} environment {environment_id} sequence {sequence} receipt {sha}",
    ),
    "review": ("{comment_id} {sha}",),
}


def _matches_template(text, kind, sha, **fields):
    if not isinstance(text, str) or not match(sha, SHA):
        return False
    normalized = " ".join(normalize("NFC", text).split()).casefold().removesuffix(".")
    return any(normalized == template.format(sha=sha, **fields).casefold()
               for template in OWNER_TEXT_TEMPLATES[kind])


def approves_packet(text, sha):
    return _matches_template(text, "packet", sha)


def authorizes_release(text, repository, pr, run_id, attempt, environment, environment_id, sequence, receipt_sha):
    return _matches_template(text, "release", receipt_sha, repository=repository, pr=pr, run_id=run_id,
                             attempt=attempt, environment=environment, environment_id=environment_id, sequence=sequence)


def matches_deployment_review(text, comment_id, body_sha):
    return _matches_template(text, "review", body_sha, comment_id=comment_id)
