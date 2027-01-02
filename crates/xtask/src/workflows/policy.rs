// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Closed workflow routes and the approved executable definitions.
//!
//! The structural checks identify the violated condition. The last check
//! binds the full reviewed definition, including every shell body, action
//! input, expression, execution context and data sink. A heuristic that
//! sees no forbidden command can never grant admission.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    Classification, Destination, Inventory, LOCAL_ACTION_FILES, Role, Workflow, blob_id, matrix,
    yaml::{self, Node},
};

const PR_BLOBS: &[&str] = &[
    "8b58467387137fa6bca5e6ae33531844e4debb93",
    "0c8eecce330cd12cb377cbc4854a67d65d687434",
];
// These snapshots are approved only in base, default and prior inventories.
const PR_BASE_BLOBS: &[&str] = &[
    "bbcd06ab6c0345a042d81219b8c1b2cb1e392093",
    "e7b70f29fdbfe2e62c3a16c6e13efbdecb25cc6f",
    "86b8a7770979fde8fe8ea92ed1b12080cb62bd5c",
    "6d1234b917c7596f79a857f55144335ae1c0048c",
    "2652c561dbf4d9bf6a2c125ab38846bca87ba609",
    "dac2fdbaa8cfa9b997206076675a25eda7f082bb",
    "30b9f8c9565d895ac759b5449a3c4fee49572c7c",
    "1daf7bb121f0cc5b610f3f2505bedcde4f442752",
    "fd419858d1ed523f13b9624f87eb567ffe05dcd0",
    "574d024b5e848ab41e76571095a28113292429b1",
    "63a65d362c0281a08f64a7bd44db396401e7ab33",
    "93231cee285c5985df382f19afdb21b155f53d2c",
];
const MAIN_BLOB: &str = "33b8a83c57741231627261ea9e52738a9eb8d35f";
const MAIN_BASE_BLOBS: &[&str] = &[
    "a30bf6fc4c0a3b8c89fb4304be9c8b09e39b0d0e",
    "75a71d190be98d8eb85f233d7fa65fa9c67dd7e5",
    "fd4bff617125f5487a59fcdd9b32fee77d5d65b0",
    "f17aa75d018b5ac1186470f8aa3e6215f44a7a22",
    "72d1228bfc9c9f23ab58aa795dc9e2ab80de6c92",
    "de6d79764d90326f81d3991176d1eba0c466394e",
    "d6d5e6a909dd4e75c5ae43bc8da24e0b90fa7ce1",
    "5cd554e6ee9ec51deb0643bd73c3e82cc9b808a6",
    "f5d06d29c817c1b58f9e255e0ca86cfb3631e5cf",
    "604380e1911fb8942269f7282a491557c665331b",
];
const PR_PRIOR_BLOB: &str = "98b9b82fec42eeb181a74c6ab2ad644c57b8a375";
const MAIN_PRIOR_BLOB: &str = "d59c9fcd8b514bbac3cba6318884ffa496edc15b";
pub(super) const MEASUREMENT_REF: &str = "refs/heads/m2a-269-cell-trust";
const MEASUREMENT_PATH: &str = "cell-isolation-measure.yml";
const MEASUREMENT_BLOB: &str = "8547296b70526055b422c04ef20d17c5139cc8f9";

const MIXED_CI_BLOB: &str = "ad76a3f6596f91129b497cd783f472707a963b63";

/// Recognizes the archived pair solely for an attested clean branch push.
pub(super) fn measurement_baseline(inventory: &Inventory, destination: &Destination) -> bool {
    if destination.reference != MEASUREMENT_REF
        || destination.pr.is_some()
        || destination.glm
        || inventory.reference != MEASUREMENT_REF
        || !matches!(inventory.role, Role::Candidate | Role::Prior)
        || inventory.files.len() != 2
        || !inventory
            .files
            .iter()
            .any(|file| file.name == MEASUREMENT_PATH && file.oid == MEASUREMENT_BLOB)
    {
        return false;
    }
    let Some(mixed) = inventory
        .files
        .iter()
        .find(|file| file.name == "ci.yml" && file.oid == MIXED_CI_BLOB)
    else {
        return false;
    };
    // A branch-only push cannot start pull_request. The only push filter
    // matches main, which is distinct from the verified measurement ref.
    yaml::parse(&mixed.text).is_ok_and(|root| {
        events(&root).is_ok_and(|mut events| {
            events.remove("pull_request").is_some() && check_main_events(&events).is_ok()
        })
    })
}

struct Parked {
    path: &'static str,
    blob: &'static str,
    reference: &'static str,
    pr: u64,
    head: &'static str,
    tree: &'static str,
}

const PARKED_BASE: &str = "8fdff00d4b964079f8175af836ad687e420cc401";
const PARKED: &[Parked] = &[
    Parked {
        path: "stage-a.yml",
        blob: "01364fa71a1896655ff31032481d38550e5db583",
        reference: "refs/heads/measure/282-stage-a",
        pr: 308,
        head: "b2aa6c523d6b237ed6cbcb2b4c90044181519482",
        tree: "7d568f0bfe380cc692cf9531623b172b62ebe65e",
    },
    Parked {
        path: "stage-a-miri.yml",
        blob: "5fce55db9bb208302b970392cb38f756e9015fab",
        reference: "refs/heads/measure/282-stage-a-miri",
        pr: 311,
        head: "20540b84758bf550f2563dcee081c67d7f2d5e56",
        tree: "db3188c8cf1764740f8e1b10d1383fc5c3ba3145",
    },
];

const CHECKOUT: &str = "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1";
const SHA: &str = "${{ github.sha }}";
const GUARD: &str = "github.event.repository.id > 0 && github.event.pull_request.head.repo.id == github.event.repository.id && github.event.pull_request.base.repo.id == github.event.repository.id";
const ORIGIN_CHECK: &str = "[[ \"$EVENT_REPO_ID\" =~ ^[1-9][0-9]*$ && \"$HEAD_REPO_ID\" == \"$EVENT_REPO_ID\" && \"$BASE_REPO_ID\" == \"$EVENT_REPO_ID\" ]]";
const ORIGIN_ENV: [(&str, &str); 3] = [
    ("EVENT_REPO_ID", "${{ github.event.repository.id }}"),
    (
        "HEAD_REPO_ID",
        "${{ github.event.pull_request.head.repo.id }}",
    ),
    (
        "BASE_REPO_ID",
        "${{ github.event.pull_request.base.repo.id }}",
    ),
];
// The only diagnostic command allowed before the result check. Its arguments
// are for display and never determine which jobs must succeed.
const RESULT_PRINTF: &str = r#"printf 'lint: %s\ntest: %s\nos-linux: %s\nglibc 2.28: %s\nmiri: %s\ntrailers: %s\nfuzz: %s\n' "$LINT_RESULT" "$TEST_RESULT" "$OS_LINUX_RESULT" "$OLD_GLIBC_RESULT" "$MIRI_RESULT" "$TRAILERS_RESULT" "$FUZZ_RESULT""#;
const ACTIVITIES: &[&str] = &["opened", "edited", "synchronize", "reopened"];
const DENIABLE: &[&str] = &[
    "actions",
    "attestations",
    "checks",
    "contents",
    "deployments",
    "discussions",
    "issues",
    "models",
    "packages",
    "pages",
    "pull-requests",
    "security-events",
    "statuses",
];

pub(super) fn classify(
    file: &Workflow,
    inventory: &Inventory,
    destination: Option<&Destination>,
    inventories: &[Inventory],
) -> Result<Classification, String> {
    if file.oid == MEASUREMENT_BLOB {
        return measurement(file, inventory, destination).map_err(str::to_owned);
    }
    if let Some(parked) = PARKED.iter().find(|pin| pin.blob == file.oid) {
        return parked_class(file, parked, inventory, destination).map_err(str::to_owned);
    }
    if file.name == MEASUREMENT_PATH || PARKED.iter().any(|pin| pin.path == file.name) {
        return Err("changed measurement blob".into());
    }

    let document = yaml::read(&file.text).map_err(|error| error.to_string())?;
    let definition = &document.root;
    let events = events(definition).map_err(str::to_owned)?;
    let jobs = definition.get("jobs").and_then(Node::map);
    alternate_routes(file, &events, jobs, inventory, inventories)?;
    let class = match file.name.as_str() {
        "ci.yml" => {
            check_pr_events(&events)?;
            Classification::Pr
        }
        "ci-main.yml" => {
            check_main_events(&events)?;
            Classification::Main
        }
        _ => return Err("unreviewed workflow definition".into()),
    };
    let jobs = jobs
        .filter(|jobs| !jobs.is_empty())
        .ok_or("missing workflow jobs")?;
    check_content(definition, class, jobs)?;
    if !reviewed_blob(class, inventory.role, &file.oid) {
        let normalized = normalized_trigger(&file.text, class, document.trigger)
            .ok_or("unreviewed workflow trigger syntax")?;
        let oid = blob_id(&normalized)
            .map_err(|error| format!("cannot bind normalized workflow: {error}"))?;
        if !reviewed_blob(class, inventory.role, &oid) {
            return Err("unreviewed workflow definition: shell, action, data flow or syntax differs from the approved blob".into());
        }
    }
    Ok(class)
}

fn reviewed_blob(class: Classification, role: Role, oid: &str) -> bool {
    let base = matches!(role, Role::Base | Role::Default | Role::Prior);
    let prior = role == Role::Prior;
    match class {
        Classification::Pr => {
            PR_BLOBS.contains(&oid)
                || (base && PR_BASE_BLOBS.contains(&oid))
                || (prior && oid == PR_PRIOR_BLOB)
        }
        Classification::Main => {
            oid == MAIN_BLOB
                || (base && MAIN_BASE_BLOBS.contains(&oid))
                || (prior && oid == MAIN_PRIOR_BLOB)
        }
        _ => false,
    }
}

/// Canonicalizes just the trigger after its event and exact filters have
/// passed structurally. The bytes of every executable or data-flow input
/// remain part of the reviewed blob identity.
fn normalized_trigger(
    text: &str,
    class: Classification,
    span: Option<std::ops::Range<usize>>,
) -> Option<String> {
    let span = span?;
    if !yaml::supported_characters(text) {
        return None;
    }
    let canonical = match class {
        Classification::Pr => {
            "on:\n  pull_request:\n    types: [opened, edited, synchronize, reopened]\n    branches: [main]\n\n"
        }
        Classification::Main => "on:\n  push:\n    branches: [main]\n\n",
        _ => return None,
    };
    let mut lines = text.split_inclusive('\n');
    let mut normalized = String::with_capacity(text.len());
    normalized.extend(lines.by_ref().take(span.start));
    // Leave all bytes outside the parsed range intact, including comments.
    if !lines
        .by_ref()
        .take(span.end.checked_sub(span.start)?)
        .all(str::is_ascii)
    {
        return None;
    }
    normalized.push_str(canonical);
    normalized.extend(lines);
    Some(normalized)
}

fn measurement(
    file: &Workflow,
    inventory: &Inventory,
    destination: Option<&Destination>,
) -> Result<Classification, &'static str> {
    if file.name != MEASUREMENT_PATH {
        return Err("measurement blob at an unapproved path");
    }
    if let Some(destination) = destination {
        if destination.glm {
            return Err("measurement route with GLM-bearing provenance");
        }
        if destination.reference != MEASUREMENT_REF
            || inventory.reference != MEASUREMENT_REF
            || destination.pr.is_some()
            || !matches!(inventory.role, Role::Candidate | Role::Prior)
        {
            return Err("branch measurement destination mismatch");
        }
    }
    let definition = yaml::parse(&file.text).map_err(|_| "unparsed branch measurement")?;
    let events = events(&definition)?;
    let jobs = definition
        .get("jobs")
        .and_then(Node::map)
        .ok_or("branch measurement jobs are absent")?;
    if events.len() != 1
        || events
            .get("push")
            .and_then(|event| *event)
            .and_then(|event| event.get("branches"))
            .and_then(Node::seq)
            .is_none_or(|branches| !literal_set(branches, &["m2a-269-cell-trust"]))
        || jobs.len() != 1
        || jobs.get("measure").and_then(|job| scalar(job, "if"))
            != Some("github.ref == 'refs/heads/m2a-269-cell-trust'")
    {
        return Err("branch measurement is missing its exact push guard");
    }
    // The exact blob also binds the steps, permissions and in-job step
    // outputs. There is no PR trigger or cross-workflow run output route.
    Ok(if destination.is_some() {
        Classification::Measurement
    } else {
        Classification::RecognizedMeasurement
    })
}

fn parked_class(
    file: &Workflow,
    parked: &Parked,
    inventory: &Inventory,
    destination: Option<&Destination>,
) -> Result<Classification, &'static str> {
    if file.name != parked.path {
        return Err("measurement blob at an unapproved path");
    }
    let Some(destination) = destination else {
        return Ok(Classification::RecognizedParked);
    };
    if destination.glm {
        return Err("measurement route with GLM-bearing provenance");
    }
    if destination.reference != parked.reference
        || destination.pr != Some(parked.pr)
        || destination.head != parked.head
        || destination.tree != parked.tree
        || destination.base != PARKED_BASE
        || inventory.tree != parked.tree
        || !matches!(inventory.role, Role::Candidate | Role::Merge)
    {
        return Err("parked workflow destination mismatch");
    }
    // The archived blobs are opaque by design. Their exact object IDs
    // bind the reopened-only event, merge-ref guards and environment.
    Ok(Classification::Parked)
}

type Events<'a> = BTreeMap<&'a str, Option<&'a Node>>;

/// GitHub accepts one bare event, a sequence of events or an event map.
fn events(root: &Node) -> Result<Events<'_>, &'static str> {
    let trigger = root.get("on").ok_or("(1) missing workflow trigger")?;
    let events = match trigger {
        Node::Scalar(name) => BTreeMap::from([(name.as_str(), None)]),
        Node::Seq(items) => {
            let mut events = BTreeMap::new();
            for item in items {
                let name = item.scalar().ok_or("invalid literal workflow event")?;
                if events.insert(name, None).is_some() {
                    return Err("duplicate workflow event");
                }
            }
            events
        }
        Node::Map(events) => events
            .iter()
            .map(|(name, values)| (name.as_str(), Some(values)))
            .collect(),
        Node::Null => return Err("(1) missing workflow trigger"),
    };
    if events.is_empty()
        || events.keys().any(|name| {
            name.is_empty()
                || !name
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte == b'_')
        })
    {
        return Err("invalid literal workflow event");
    }
    Ok(events)
}

fn check_pr_events(events: &Events<'_>) -> Result<(), &'static str> {
    let Some(pr) = events.get("pull_request").filter(|_| events.len() == 1) else {
        return Err("(1) sole pull_request trigger required");
    };
    let options = pr
        .and_then(Node::map)
        .ok_or("(1) literal main base required")?;
    if !options
        .get("branches")
        .and_then(Node::seq)
        .is_some_and(|items| literal_set(items, &["main"]))
    {
        return Err("(1) literal main base required");
    }
    if options.contains_key("paths") || options.contains_key("paths-ignore") {
        return Err("(1) path filters are refused");
    }
    if !options
        .get("types")
        .and_then(Node::seq)
        .is_some_and(|items| literal_set(items, ACTIVITIES))
        || options.len() != 2
    {
        return Err("(1) pull_request activities and filters must match policy");
    }
    Ok(())
}

fn check_main_events(events: &Events<'_>) -> Result<(), &'static str> {
    if events.len() != 1
        || events
            .get("push")
            .and_then(|event| *event)
            .and_then(Node::map)
            .filter(|options| options.len() == 1)
            .and_then(|options| options.get("branches"))
            .and_then(Node::seq)
            .is_none_or(|items| !literal_set(items, &["main"]))
    {
        return Err("(2) alternate push or main-push trigger");
    }
    Ok(())
}

fn literal_set(items: &[Node], expected: &[&str]) -> bool {
    items.len() == expected.len()
        && expected
            .iter()
            .all(|wanted| items.iter().any(|node| node.scalar() == Some(*wanted)))
}

fn scalar<'a>(node: &'a Node, field: &str) -> Option<&'a str> {
    node.get(field).and_then(Node::scalar)
}

struct Flow {
    output: bool,
    dispatch: bool,
}

fn shell_flow(body: &str) -> Flow {
    let body = body.to_ascii_lowercase();
    Flow {
        output: [
            "/actions/runs",
            "/actions/artifacts",
            "gh run download",
            "gh run view",
            "actions/upload-artifact",
            "actions/download-artifact",
            "github.event.workflow_run",
        ]
        .iter()
        .any(|pattern| body.contains(pattern)),
        dispatch: ["gh workflow run", "/dispatches", "gh api repos/"]
            .iter()
            .any(|pattern| body.contains(pattern)),
    }
}

/// Checks every loaded ref. No alternate event, repository workflow call
/// or local action can be a member of the closed two-workflow route set.
fn alternate_routes(
    file: &Workflow,
    events: &Events<'_>,
    jobs: Option<&BTreeMap<String, Node>>,
    inventory: &Inventory,
    inventories: &[Inventory],
) -> Result<(), String> {
    if events.contains_key("workflow_run") {
        return Err("(3) workflow_run listener".into());
    }
    let flow = shell_flow(&file.text);
    if flow.output && !matches!(file.name.as_str(), "ci.yml" | "ci-main.yml") {
        return Err("(4) independent run output consumer".into());
    }
    if flow.dispatch || events.contains_key("repository_dispatch") {
        return Err("(3) dispatch forwarding or listener".into());
    }
    if events.contains_key("pull_request_target") {
        return Err("(2) pull_request_target route".into());
    }
    if events.contains_key("workflow_dispatch") || events.contains_key("schedule") {
        return Err("(2) selectable event may run a candidate".into());
    }
    if file.name != "ci.yml" && file.name != "ci-main.yml" && events.contains_key("push") {
        return Err("(2) alternate push route".into());
    }
    if file.name != "ci.yml" && events.contains_key("pull_request") {
        return Err("(2) alternate PR route".into());
    }
    for job in jobs.into_iter().flat_map(BTreeMap::values) {
        if let Some(call) = scalar(job, "uses") {
            return Err(call_diagnostic(call, inventory, inventories));
        }
        if let Some(action) = job
            .get("steps")
            .and_then(Node::seq)
            .into_iter()
            .flatten()
            .filter_map(|step| scalar(step, "uses"))
            .find(|action| action.starts_with("./"))
        {
            return Err(local_action_diagnostic(action, inventory));
        }
    }
    Ok(())
}

/// A local step resolves only against the tree that supplies the workflow.
fn local_action_diagnostic(action: &str, inventory: &Inventory) -> String {
    let directory = action
        .strip_prefix("./")
        .unwrap_or_default()
        .trim_end_matches('/');
    for file in LOCAL_ACTION_FILES {
        let path = if directory.is_empty() {
            (*file).to_owned()
        } else {
            format!("{directory}/{file}")
        };
        if inventory.local_actions.contains(&path) {
            return format!("(3) local action resolved to {path} and requires policy review");
        }
    }
    format!("(3) local action {action:?} is absent from the supplied inventory")
}

fn call_diagnostic(call: &str, inventory: &Inventory, inventories: &[Inventory]) -> String {
    let mut targets = BTreeSet::new();
    if let Some(path) = call.strip_prefix("./.github/workflows/") {
        targets.extend(
            inventory
                .files
                .iter()
                .filter(|file| file.name == path)
                .map(|file| &file.oid),
        );
    } else if let Some((path, reference)) = call
        .strip_prefix("ironafs/ironafs/.github/workflows/")
        .and_then(|target| target.split_once('@'))
    {
        let branch = format!("refs/heads/{reference}");
        let tag = format!("refs/tags/{reference}");
        targets.extend(inventories.iter().filter(|source| matches!(source.reference.as_str(), found if found == reference || found == branch || found == tag || source.commit == reference))
            .flat_map(|source| &source.files).filter(|file| file.name == path).map(|file| &file.oid));
    }
    if targets.len() == 1 {
        "(3) resolved reusable workflow call requires policy review".into()
    } else {
        "(3) unresolved or ambiguous reusable workflow call".into()
    }
}

fn permissions(permissions: &Node) -> Result<(), &'static str> {
    let permissions = permissions
        .map()
        .ok_or("(5) effective permissions must be an explicit map")?;
    if permissions.contains_key("id-token") {
        return Err("(10) id-token permission entry");
    }
    for (scope, grant) in permissions {
        match (scope.as_str(), grant.scalar()) {
            ("contents", Some("read")) => {}
            (scope, Some("none")) if DENIABLE.contains(&scope) => {}
            _ => return Err("(5) effective permissions exceed the approved scopes"),
        }
    }
    Ok(())
}

pub(super) fn check_content(
    root: &Node,
    class: Classification,
    jobs: &BTreeMap<String, Node>,
) -> Result<(), &'static str> {
    check_data(root)?;
    let workflow_permissions = root
        .get("permissions")
        .ok_or("(5) missing effective permissions: workflow default is unproved")?;
    permissions(workflow_permissions)?;
    let terminal = if class == Classification::Pr {
        "ci-pr-ok"
    } else {
        "ci-main-ok"
    };
    let terminal_job = jobs.get(terminal).ok_or("(1) missing terminal job")?;
    let is_candidate = |name: &str| name != terminal && name != "ci-ok";
    let expected: Vec<_> = jobs
        .keys()
        .map(String::as_str)
        .filter(|name| is_candidate(name))
        .collect();
    check_terminal(terminal_job, class, &expected)?;
    if let Some(compat) = jobs.get("ci-ok") {
        check_compatibility_terminal(compat, class)?;
    }
    for (name, job) in jobs {
        permissions(job.get("permissions").unwrap_or(workflow_permissions))?;
        if job.get("environment").is_some() {
            return Err("(9) job environment is refused");
        }
        matrix::check(job)?;
        let steps = job
            .get("steps")
            .and_then(Node::seq)
            .filter(|steps| !steps.is_empty())
            .ok_or("missing job steps")?;
        let candidate = is_candidate(name);
        if candidate && class == Classification::Pr && scalar(job, "if") != Some(GUARD) {
            return Err("(1) candidate origin guard is missing or differs");
        }
        let mut checkouts = 0;
        for step in steps {
            if let Some(action) = scalar(step, "uses") {
                check_action(
                    action,
                    step,
                    candidate,
                    class == Classification::Pr && name == "trailers",
                )?;
                checkouts += 1;
            }
        }
        if candidate && checkouts != 1 {
            return Err("(6) candidate job requires one reviewed checkout");
        }
    }
    Ok(())
}

fn check_terminal(
    job: &Node,
    class: Classification,
    expected: &[&str],
) -> Result<(), &'static str> {
    if scalar(job, "if") != Some("always()") {
        return Err("(1) terminal must run with always()");
    }
    if expected.is_empty()
        || job
            .get("needs")
            .and_then(Node::seq)
            .is_none_or(|needs| !literal_set(needs, expected))
    {
        return Err("(1) terminal needs must cover every candidate job exactly once");
    }
    let step = job
        .get("steps")
        .and_then(Node::seq)
        .filter(|steps| steps.len() == 1)
        .and_then(|steps| steps.first())
        .ok_or("(1) terminal requires its validation step")?;
    if step.map().is_none_or(|fields| {
        fields
            .keys()
            .any(|key| !matches!(key.as_str(), "name" | "env" | "run"))
    }) {
        return Err("(1) terminal validation step has unexpected fields");
    }
    let env = step
        .get("env")
        .and_then(Node::map)
        .ok_or("(1) terminal is missing a result binding")?;
    let run = scalar(step, "run").ok_or("(1) terminal requires one final result check")?;
    let mut commands = run.split_terminator('\n');
    let origin = if class == Classification::Pr {
        ORIGIN_ENV.as_slice()
    } else {
        &[]
    };
    if !origin.is_empty()
        && (commands.next() != Some(ORIGIN_CHECK)
            || origin
                .iter()
                .any(|(name, value)| env.get(*name).and_then(Node::scalar) != Some(*value)))
    {
        return Err("(1) terminal origin validation is missing or differs");
    }

    let mut untested = result_variables(env, origin, expected)?;
    if commands.next() != Some(RESULT_PRINTF) {
        return Err("(1) terminal result printf is missing or differs");
    }
    let (Some(last), None) = (commands.next(), commands.next()) else {
        return Err("(1) terminal requires one final result check");
    };
    let form = "(1) terminal requires a conjunction of success comparisons";
    let tests = last
        .strip_prefix("[[ ")
        .and_then(|line| line.strip_suffix(" ]]"))
        .ok_or(form)?;
    for test in tests.split(" && ") {
        let name = test
            .strip_prefix("\"$")
            .and_then(|test| test.strip_suffix("\" == success"))
            .filter(|name| shell_variable(name))
            .ok_or(form)?;
        if !untested.remove(name) {
            return Err("(1) terminal comparison repeats or lacks a result binding");
        }
    }
    if !untested.is_empty() {
        return Err("(1) terminal leaves a result untested");
    }
    Ok(())
}

/// Bind each dependency once, keeping the origin inputs out of the result set.
fn result_variables<'a>(
    env: &'a BTreeMap<String, Node>,
    origin: &[(&str, &str)],
    expected: &[&str],
) -> Result<BTreeSet<&'a str>, &'static str> {
    let mut unbound: BTreeSet<_> = expected.iter().copied().collect();
    let mut results = BTreeSet::new();
    for (name, value) in env {
        if origin.iter().any(|(key, _)| name == key) {
            continue;
        }
        let dependency = value
            .scalar()
            .filter(|_| shell_variable(name))
            .and_then(|value| value.strip_prefix("${{ needs."))
            .and_then(|value| value.strip_suffix(".result }}"))
            .ok_or("(1) terminal requires literal needs result bindings")?;
        if !unbound.remove(dependency) {
            return Err("(1) terminal result binding repeats or names an unexpected job");
        }
        results.insert(name.as_str());
    }
    if !unbound.is_empty() {
        return Err("(1) terminal is missing a result binding");
    }
    Ok(results)
}

fn shell_variable(name: &str) -> bool {
    !name.contains('-') && matrix::identifier(name).is_ok()
}

/// The rollout job reports the PR terminal result without running candidate steps.
fn check_compatibility_terminal(job: &Node, class: Classification) -> Result<(), &'static str> {
    if class != Classification::Pr {
        return Err("(1) compatibility terminal is PR-only");
    }
    if scalar(job, "needs") != Some("ci-pr-ok") {
        return Err("(1) compatibility terminal dependency differs");
    }
    if scalar(job, "if") != Some("always()") {
        return Err("(1) compatibility terminal must run with always()");
    }
    let step = job
        .get("steps")
        .and_then(Node::seq)
        .filter(|steps| steps.len() == 1)
        .and_then(|steps| steps.first())
        .ok_or("(1) compatibility terminal requires its validation step")?;
    let env = step
        .get("env")
        .ok_or("(1) compatibility terminal validation differs")?;
    if job.map().is_none_or(|map| map.len() != 6)
        || scalar(job, "name") != Some("ci-ok")
        || scalar(job, "runs-on") != Some("ubuntu-24.04")
        || scalar(job, "timeout-minutes") != Some("5")
        || step.map().is_none_or(|map| map.len() != 3)
        || scalar(step, "name") != Some("Require PR CI success")
        || env.map().is_none_or(|map| map.len() != 1)
        || scalar(env, "PR_RESULT") != Some("${{ needs.ci-pr-ok.result }}")
        || scalar(step, "run") != Some("test \"$PR_RESULT\" = success")
    {
        return Err("(1) compatibility terminal validation differs");
    }
    Ok(())
}

fn check_action(
    action: &str,
    step: &Node,
    candidate: bool,
    review: bool,
) -> Result<(), &'static str> {
    let action_name = action
        .split('@')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let inputs = step.get("with").and_then(Node::map);
    if action_name.contains("cache")
        || inputs.is_some_and(|inputs| {
            inputs
                .keys()
                .any(|key| key.to_ascii_lowercase().contains("cache"))
        })
    {
        return Err("(11) cache action or input");
    }
    if action_name.contains("artifact") {
        return Err("(12) artifact flow");
    }
    if action != CHECKOUT || !candidate {
        return Err("(6) unapproved action or checkout boundary");
    }
    if inputs.is_none_or(|inputs| {
        let history = review && inputs.get("fetch-depth").and_then(Node::scalar) == Some("0");
        inputs.len() != 2 + usize::from(history)
            || inputs.get("persist-credentials").and_then(Node::scalar) != Some("false")
            || inputs.get("ref").and_then(Node::scalar) != Some(SHA)
    }) {
        return Err("(6) checkout inputs differ from the approved ref and credential settings");
    }
    Ok(())
}

fn check_data(node: &Node) -> Result<(), &'static str> {
    match node {
        Node::Map(map) => {
            if map.contains_key("secrets") || map.contains_key("credentials") {
                return Err("(7) secret forwarding or credential inputs");
            }
            for (key, value) in map {
                if key == "if"
                    && let Some(condition) = value.scalar()
                    && !condition.contains("${{")
                {
                    check_expression(condition)?;
                }
                check_data(value)?;
            }
        }
        Node::Seq(items) => {
            for value in items {
                check_data(value)?;
            }
        }
        Node::Scalar(value) => {
            let mut remaining = value.as_str();
            while let Some((_, tail)) = remaining.split_once("${{") {
                let end = expression_end(tail).ok_or("unclosed workflow expression")?;
                check_expression(tail.get(..end).ok_or("invalid workflow expression")?)?;
                remaining = tail.get(end + 2..).ok_or("invalid workflow expression")?;
            }
            if shell_flow(value).output {
                return Err("(12) artifact flow or run-output API");
            }
            let lower = value.to_ascii_lowercase();
            if [
                "actions/cache",
                "actions/cache/",
                "actions_cache_url",
                "artifactcache",
                "actions/results",
            ]
            .iter()
            .any(|pattern| lower.contains(pattern))
            {
                return Err("(11) cache action or input");
            }
        }
        Node::Null => {}
    }
    Ok(())
}

const REVIEWED_GITHUB_PROPERTIES: &[&str] = &[
    "github.sha",
    "github.ref",
    "github.run_id",
    "github.event.repository.id",
    "github.event.pull_request.head.repo.id",
    "github.event.pull_request.base.repo.id",
    "github.event.pull_request.base.sha",
    "github.event.pull_request.head.sha",
    "github.event.pull_request.body",
    "github.event.pull_request.user.login",
];

/// Scans expressions without resolving variables or evaluating functions.
fn check_expression(mut text: &str) -> Result<(), &'static str> {
    while !text.is_empty() {
        let stop = text.find('\'').unwrap_or(text.len());
        let segment = text.get(..stop).ok_or("invalid workflow expression")?;
        for word in
            segment.split(|ch: char| !(ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.')))
        {
            let root = word.split('.').next().unwrap_or_default();
            if root.eq_ignore_ascii_case("secrets") {
                return Err("(7) secret reference");
            }
            if root.eq_ignore_ascii_case("github")
                && !REVIEWED_GITHUB_PROPERTIES
                    .iter()
                    .any(|allowed| allowed.eq_ignore_ascii_case(word))
            {
                return Err("(8) token or whole context");
            }
        }
        text = text.get(stop..).ok_or("invalid workflow expression")?;
        if !text.is_empty() {
            let end = yaml::quoted_end(text).ok_or("unclosed workflow expression string")?;
            text = text.get(end..).ok_or("invalid workflow expression")?;
        }
    }
    Ok(())
}

fn expression_end(mut text: &str) -> Option<usize> {
    let length = text.len();
    loop {
        let close = text.find("}}")?;
        match text.find('\'') {
            Some(quote) if quote < close => {
                text = text.get(quote..)?;
                text = text.get(yaml::quoted_end(text)?..)?;
            }
            _ => return (length - text.len()).checked_add(close),
        }
    }
}

#[cfg(test)]
pub(super) mod tests;
