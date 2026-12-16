# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Read literal Stage A job matrices and their admission conditions."""

from itertools import product
import re

from fixtures import FixtureError

JOB_PROPERTIES = {
    "name", "if", "environment", "strategy", "runs-on", "timeout-minutes", "permissions", "env", "steps", "container",
}
HEADER_KEYS = {"name", "on", "permissions", "defaults", "env"}
REOPENED_TRIGGER = "on:\n  pull_request:\n    branches: [main]\n    types: [reopened]\n"


def job_blocks(workflow):
    prefix, separator, body = workflow.decode("utf-8").partition("\njobs:\n")
    if not separator or re.search(r"^jobs\s*:", prefix, re.M):
        raise FixtureError("expected one literal workflow jobs mapping")
    heads = list(re.finditer(r"^  ([a-z][a-z0-9-]*): *$", body, re.M))
    if not heads or body[:heads[0].start()].strip() or len({head[1] for head in heads}) != len(heads):
        raise FixtureError("unresolved workflow job mapping")
    blocks = {}
    for index, head in enumerate(heads):
        end = heads[index + 1].start() if index + 1 < len(heads) else len(body)
        block = body[head.end():end]
        if any(line.strip() and not line.lstrip().startswith("#") and not line.startswith("    ")
               for line in block.splitlines()):
            raise FixtureError("unsupported workflow job syntax")
        found = set()
        for line in block.splitlines():
            if not line.strip() or line.lstrip().startswith("#") or line.startswith("     "):
                continue
            prop = re.match(r"^    ([a-z][a-z-]*):(?: |$)", line)
            if not prop or prop[1] not in JOB_PROPERTIES or prop[1] in found:
                raise FixtureError("unsupported or duplicate workflow job property")
            found.add(prop[1])
        blocks[head[1]] = block
    return blocks


def matches(row, rule):
    return all(row.get(key) == value for key, value in rule.items())


def parse_matrix(block):
    strategies = re.findall(r"^    strategy:\n((?:      [^\n]*\n)+)", block, re.M)
    if len(strategies) != 1:
        raise FixtureError("expected one literal matrix strategy")
    matrix = re.findall(r"^      matrix:\n((?:        [^\n]*\n)+)", strategies[0], re.M)
    if len(matrix) != 1:
        raise FixtureError("expected one literal job matrix")
    axes, rules, mode = {}, {}, None
    for line in re.sub(r"\[([^\]]*)\]", lambda m: "[" + " ".join(m[1].split()) + "]", matrix[0]).splitlines():
        axis = re.fullmatch(r"        ([a-z_]+): \[([^\]]+)\]", line)
        rule = re.fullmatch(r"        (include|exclude):", line)
        member = re.fullmatch(r"          (- |  )([a-z_]+): ([a-zA-Z0-9_./:@-]+)", line)
        if axis:
            name, items = axis.groups()
            values = [value.strip() for value in items.split(",")]
            if name in axes or len(set(values)) != len(values) or not all(
                re.fullmatch(r"[a-zA-Z0-9_./:@-]+", value) for value in values
            ):
                raise FixtureError("nonliteral or duplicate job matrix axis")
            axes[name] = values
            mode = None
        elif rule and rule[1] not in rules:
            mode = rule[1]
            rules[mode] = []
        elif member and mode:
            marker, field, value = member.groups()
            if marker == "- ":
                rules[mode].append({})
            if not rules[mode] or field in rules[mode][-1]:
                raise FixtureError("invalid job matrix rule")
            rules[mode][-1][field] = value
        else:
            raise FixtureError("unsupported literal job matrix syntax")
    if not axes or any(not rule for rule in rules.values()):
        raise FixtureError("empty job matrix")
    originals = [dict(zip(axes, row)) for row in product(*axes.values())]
    excluded = rules.get("exclude", [])
    if any(not row.keys() <= axes.keys() for row in excluded):
        raise FixtureError("job matrix exclusion names an unknown axis")
    originals = [row for row in originals if not any(matches(row, rule) for rule in excluded)]
    rows = [row.copy() for row in originals]
    for extra in rules.get("include", []):
        constraints = {key: extra[key] for key in extra.keys() & axes.keys()}
        indices = [i for i, original in enumerate(originals) if matches(original, constraints)]
        if indices:
            for index in indices:
                rows[index].update(extra)
        elif axes.keys() <= extra.keys():
            rows.append(extra)
        else:
            raise FixtureError("job matrix inclusion would create an incomplete child")
    if not rows or len({tuple(sorted(row.items())) for row in rows}) != len(rows):
        raise FixtureError("empty or duplicate job matrix children")
    return rows


def workflow_children(workflow):
    return [(job, row) for job, block in job_blocks(workflow).items() for row in parse_matrix(block)]


def verify_admission(workflow, base):
    header = workflow.decode("utf-8").partition("\njobs:\n")[0]
    error = "workflow must use unique literal header keys for the reopened-only pull_request trigger"
    # Check YAML line breaks before stripping comments from the LF-delimited header.
    if re.search(r"[\r\x85\u2028\u2029]", header):
        raise FixtureError(error)
    lines = [line for line in header.split("\n") if line.strip() and not line.lstrip().startswith("#")]
    blocks = {}
    for block in re.split(r"\n(?=[^ \t])", "\n".join(lines)):
        head, _, body = block.partition("\n")
        key = re.fullmatch(r"([a-z][a-z-]*)[ \t]*:(?:[ \t]+(.*))?", head)
        if not key or key[1] not in HEADER_KEYS or key[1] in blocks:
            raise FixtureError(error)
        if body:
            indent = re.match(r" +", body)
            if key[2] or not indent or any(
                not line.startswith(indent[0]) or line.lstrip(" ").startswith("\t")
                for line in body.split("\n")
            ):
                raise FixtureError(error)
        blocks[key[1]] = block
    if blocks.get("on") != REOPENED_TRIGGER.removesuffix("\n"):
        raise FixtureError("workflow must use the reopened-only pull_request trigger")
    clauses = {
        "github.run_attempt == '1'",
        "github.event.number == 308",
        "github.event.action == 'reopened'",
        "github.event.pull_request.head.repo.full_name == github.repository",
        "github.event.pull_request.base.repo.full_name == github.repository",
        f"github.event.pull_request.base.sha == '{base}'",
        "github.event.pull_request.head.ref == 'measure/282-stage-a'",
    }
    anchor = False
    for block in job_blocks(workflow).values():
        if re.findall(r"^    environment: *(.*)$", block, re.M) != ["stage-a-282"]:
            raise FixtureError("workflow job has an unverified held environment or dependency")
        admission = re.findall(r"^    if: *(.*)$", block, re.M)
        if len(admission) != 1:
            raise FixtureError("workflow job lacks one held admission condition")
        if admission[0] == "*measurement" and anchor:
            continue
        if admission[0] not in (">-", "&measurement >-"):
            raise FixtureError("workflow job does not enforce the held admission condition")
        _, _, tail = block.partition(f"    if: {admission[0]}\n")
        terms = []
        for line in tail.splitlines():
            if not line.startswith("      "):
                break
            terms.append(line.strip())
        expression = " ".join(terms).split(" && ")
        if len(expression) != len(clauses) or set(expression) != clauses:
            raise FixtureError("workflow job lacks the conjunctive held admission condition")
        if admission[0] == "&measurement >-":
            if anchor:
                raise FixtureError("workflow redefines its held admission condition")
            anchor = True
