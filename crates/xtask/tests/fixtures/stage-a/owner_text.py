# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Read explicit, digest-bound owner statements without rewriting their source text."""

import re

from fixtures import match
from records import SHA

HEX = re.compile(r"[0-9A-Fa-f]+")
REFERENCES = re.compile(
    r"(?<=\])\((?:[^()\n]|\([^()\n]*\))*\)|<[^<>\n]+>|^ {0,3}>[^\n]*|"
    r"(?i:(?<![\w./@-])(?:[a-z][a-z0-9+.-]*://|//|(?:[a-z0-9-]+\.)+[a-z]{2,}(?=[/?:#]))[^\s<>\x60\[\]()]+)",
    re.MULTILINE,
)
UNCERTAIN = re.compile(
    r"\b(?:if|unless|maybe|whether|subject to|pending approval|conditional(?:ly)?|"
    r"revoke[ds]?|reject(?:ed)?|withdraw\w*)\b|"
    r"\b(?:not|never)\s+(?:(?:yet|hereby|explicitly|formally)\s+)?(?:approv\w*|authoriz\w*)\b",
    re.IGNORECASE,
)
SEP = r"[\s:=#/|]*"
NUMBER = r"([0-9]+)(?![\w]|[.]\d)"
ALTERNATE_NUMBER = re.compile(r"\s*(?:\bor\b|/)\s*#?\s*[0-9]", re.IGNORECASE)
NAME_END = r"(?![\w-]|\.[\w.-])"
REPOSITORY = r"[A-Za-z0-9][A-Za-z0-9_.-]*/[A-Za-z0-9][A-Za-z0-9_.-]*"
PR_URL = re.compile(rf"(?<![\w./-])https?://github\.com/({REPOSITORY})/pull/{NUMBER}")


def visible_digest_text(text, sha):
    if not isinstance(text, str) or not match(sha, SHA):
        return None
    visible = REFERENCES.sub(lambda reference: " " * len(reference[0]), text)
    # Establish token boundaries in the original decoded text before removing
    # Markdown punctuation. A link label can name a digest; its destination cannot.
    tokens = {word[0] for word in HEX.finditer(text)
              if len(word[0]) >= 64 and visible[word.start():word.end()] == word[0]}
    if tokens != {sha}:
        return None
    return re.sub(r"[`\[\]*]", "", visible)


def affirmative(text, subject, *, release=False):
    if text is None or not re.search(rf"\b(?:{subject})\b", text, re.IGNORECASE) or UNCERTAIN.search(text):
        return False
    action = r"(?:authorize|approve)" if release else "approve"
    decided = r"(?:authorized|approved)" if release else "approved"
    noun = r"(?:authorization|approval)" if release else "approval"
    declarations = (
        rf"\bi(?:\s+(?:(?:have|do)\s+)?|['’]ve\s+)"
        rf"(?:(?:hereby|explicitly|formally)\s+)?(?:{action}|{decided}|(?:give|confirm) my {noun})\b",
        rf"(?:^|[\n.!;])\s*(?:{action}|{decided}|(?:{noun})\s+granted)\b",
        rf"\b(?:is|has been)\s+(?:hereby\s+)?{decided}\b",
        rf"\b(?:has|you have|this is)\s+my\s+(?:(?:explicit|formal)\s+)?{noun}\b",
        rf"\b{noun}\s+(?:is\s+)?(?:hereby\s+)?granted\b",
        rf"\b(?:{subject})\s+(?:hereby\s+)?{decided}\b",
    )
    for statement in re.split(r"(?<=[.!?])\s+", text):
        names_subject = re.search(rf"\b(?:{subject})\b", statement, re.IGNORECASE)
        standalone = re.fullmatch(rf"\s*(?:{decided}|{noun}\s+granted)[.!]?\s*", statement, re.IGNORECASE)
        if standalone or (names_subject and not statement.rstrip().endswith("?") and any(
            re.search(pattern, statement, re.IGNORECASE) for pattern in declarations
        )):
            return True
    return False


def approves_packet(text, sha):
    visible = visible_digest_text(text, sha)
    return affirmative(visible, "packet")


def names_release(text, repository, pr, run_id, attempt, environment, environment_id, sequence, receipt_sha):
    visible = visible_digest_text(text, receipt_sha)
    if not affirmative(visible, "release|deployment", release=True) or not re.search(r"\breceipt\b", visible, re.IGNORECASE):
        return False

    def fields(label):
        matches = list(re.finditer(rf"\b(?:{label}){SEP}{NUMBER}", visible, re.IGNORECASE))
        if any(ALTERNATE_NUMBER.match(visible, found.end()) for found in matches):
            return set()
        return {found[1] for found in matches}

    repositories = {value.removesuffix(".") for value in re.findall(
        rf"\b(?:repo|repository)(?:\s+name)?{SEP}({REPOSITORY}){NAME_END}", visible, re.IGNORECASE,
    )}
    prs = fields(r"(?:pull(?:\s+request)?|pr)(?:\s+number)?")
    for repo, number in PR_URL.findall(text):
        repositories.add(repo)
        prs.add(number)
    if re.search(rf"(?<![\w./-]){re.escape(repository)}{NAME_END}", visible):
        repositories.add(repository)

    named_envs = {value.removesuffix(".") for value in re.findall(
        rf"\benvironment\s+name{SEP}([a-zA-Z_][\w.-]*)", visible, re.IGNORECASE,
    )}
    if named_envs - {environment}:
        return False
    env_ids = fields(r"environment(?:\s+(?:id|number))?")
    for found in re.finditer(
        rf"\benvironment(?:\s+name)?{SEP}([a-zA-Z_][\w.-]*)\s*[(:,|]?\s*(?:id|number){SEP}{NUMBER}",
        visible, re.IGNORECASE,
    ):
        if found[1] != environment or ALTERNATE_NUMBER.match(visible, found.end()):
            return False
        env_ids.add(found[2])
    return (
        repositories == {repository} and prs == {str(pr)}
        and fields(r"(?:workflow\s+)?run(?:\s+(?:id|number))?") == {str(run_id)}
        and fields(r"attempt(?:\s+number)?") == {str(attempt)}
        and fields(r"(?:dispatch\s+)?sequence(?:\s+number)?") == {str(sequence)}
        and env_ids == {str(environment_id)}
        and re.search(rf"(?<![\w.-]){re.escape(environment)}{NAME_END}", visible) is not None
    )
