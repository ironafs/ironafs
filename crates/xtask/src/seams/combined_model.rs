// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Assemble and run the test-only client and cache model.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::cell::{Ran, capture};
use crate::fixture::{with_fresh_dir, write_file};
use crate::json::{self, Value};
use crate::metadata::{self, Workspace, array, string, strings};
use crate::os::pin::without_wrappers;
use crate::{Command, Error, bans, fuzz, rust_source};

use super::{depth, inside_macro};
use rust_source::{Token, ident, is_punct};

#[cfg(test)]
mod tests;

const CHECK: &str = "combined directory model";
const TARGET: &str = "ironafs_combined_model";
const MODEL_CASES: &[&str] = &[
    "combined_model::module_identity",
    "combined_lifecycle::qualification::kinds::a_second_silence_at_a_lost_page_suppresses_kinds_after_reconnection",
    "combined_lifecycle::qualification::kinds::combined_kind_local_failures_add_no_record",
    "combined_lifecycle::qualification::call_mix::the_subdirectory_and_root_each_keep_their_accepted_fill",
    "combined_lifecycle::qualification::call_mix::revalidation_fetches_fresh_evidence_under_a_hit_or_a_new_pair",
    "combined_lifecycle::qualification::call_mix::identical_lab_directory_bytes_keep_nothing_without_the_private_promise",
    "combined_lifecycle::qualification::call_mix::lookup_counts_each_prefix_on_a_cold_and_a_bare_route",
    "combined_lifecycle::qualification::call_mix::opendir_stat_and_start_use_their_own_fresh_status",
    "combined_lifecycle::qualification::call_mix::file_open_and_read_each_fetch_their_own_status_and_data",
    "combined_lifecycle::qualification::call_mix::the_768_name_mix_uses_two_fills_and_no_later_parent_fetches",
    "combined_lifecycle::qualification::kinds::interrupted_kind_send_repeats_only_through_half_the_window",
    "combined_lifecycle::qualification::kinds::kind_silence_and_malformed_replies_hold_the_link_until_settlement",
    "combined_lifecycle::qualification::kinds::fitted_local_starts_and_continuations_use_only_the_fitted_ids",
    "combined_lifecycle::qualification::kinds::fits_kinds_under_required_and_optional_page_ends",
    "combined_lifecycle::qualification::kinds::revalidated_and_empty_pages_keep_their_original_kind_evidence",
    "combined_lifecycle::qualification::continuation::kn2_local_continuation_claim_checks_each_dependency_without_tickets",
    "combined_lifecycle::qualification::continuation::kn5_other_operations_end_all_affected_pins_before_the_next_continuation",
    "combined_lifecycle::qualification::continuation::kn1_kn4_f41_f45_local_pages_keep_the_cookie_pin_and_delivered_prefix",
    "combined_lifecycle::qualification::continuation::kn2_kn5_f22_f23_f40_revalidation_keeps_observation_order_and_endings",
    "combined_lifecycle::qualification::continuation::kn2_kn4_f40_continuation_retry_revalidates_the_surviving_cookie",
    "combined_lifecycle::qualification::page::an_ended_borrow_cannot_fund_a_fresh_start_attempt",
    "combined_lifecycle::qualification::page::cancellation_at_the_kept_byte_sample_precedes_construction",
    "combined_lifecycle::qualification::page::a_count_only_loss_retries_under_the_original_borrow_and_can_end_the_old_snapshot",
    "combined_lifecycle::qualification::page::a_restart_keeps_its_pin_on_access_and_claims_an_observed_ending",
    "combined_lifecycle::qualification::page::a_zero_delivery_start_keeps_its_own_pin_until_live_release",
    "combined_lifecycle::qualification::open::a_start_qualifies_listing_and_lookup_promises_independently",
    "combined_lifecycle::qualification::page::kn1_kn2_kn3_start_misses_before_reading_without_socket_or_either_proof",
    "combined_lifecycle::qualification::page::kn4_kn5_f41_f45_full_pins_serve_fresh_and_retire_together",
    "combined_lifecycle::qualification::page::kn2_f5_f6_guard_after_build_preserves_the_previous_snapshot_on_refusal",
    "combined_lifecycle::qualification::page::kn2_kn3_f5_f6_ticketless_claim_checks_each_live_fact_and_ends",
    "combined_lifecycle::qualification::page::kn2_kn4_f40_start_retries_once_after_build_without_reusing_the_mark",
    "combined_lifecycle::qualification::page::kn1_kn4_f5_f7_f40_f45_kept_starts_settle_only_the_original_prefix",
    "combined_lifecycle::qualification::open::a_start_fill_keeps_its_pin_only_with_the_accepted_page",
    "combined_lifecycle::qualification::name::a_refused_resend_preserves_a_live_kept_name_until_its_end",
    "combined_lifecycle::qualification::open::releasing_one_directory_open_preserves_its_live_siblings",
    "combined_lifecycle::qualification::open::an_accepted_nonroot_open_can_outlive_its_lookup",
    "combined_lifecycle::qualification::open::opendir_observes_its_status_before_kind_size_and_grant_replay",
    "combined_lifecycle::qualification::open::only_a_checked_and_accepted_opendir_keeps_its_own_record",
    "combined_lifecycle::qualification::open::a_retained_open_still_builds_a_fresh_page_from_its_own_replies",
    "combined_lifecycle::qualification::open::opendir_retirement_wins_over_the_undecided_grant",
    "combined_lifecycle::qualification::open::a_built_fresh_page_is_guarded_before_returning",
    "combined_lifecycle::qualification::open::a_cold_opendir_can_keep_its_offer_without_borrowing",
    "combined_lifecycle::qualification::repairs::a_discard_clears_the_component_before_returning_fresh_room",
    "combined_lifecycle::qualification::repairs::a_crossed_parent_cannot_witness_an_independent_raw_retirement",
    "combined_lifecycle::qualification::repairs::a_checked_address_retires_the_old_link_after_the_parent_crosses",
    "combined_lifecycle::qualification::call_mix::an_expiring_parent_cannot_hide_the_childs_checked_status",
    "combined_lifecycle::qualification::repairs::fresh_attempts_compare_before_refusing_the_abandoned_route_bound",
    "combined_lifecycle::qualification::repairs::a_handle_reply_on_its_own_ended_route_cannot_compare",
    "combined_lifecycle::qualification::repairs::a_retiring_wrong_kind_fetch_still_unlinks_its_file_connection",
    "combined_lifecycle::qualification::repairs::a_retry_compares_fresh_bytes_under_its_prior_bare_borrow",
    "combined_lifecycle::qualification::repairs::an_entry_finding_checks_the_borrow_left_by_retry",
    "combined_lifecycle::qualification::repairs::an_optional_parent_fill_cannot_change_a_child_retirement_claim",
    "combined_lifecycle::qualification::repairs::combined_startup_claim_checks_cancellation_before_socket_evidence",
    "combined_lifecycle::qualification::repairs::an_unchanged_entry_propagates_the_crossed_parent_before_retry",
    "combined_lifecycle::qualification::repairs::the_fresh_decoder_drops_before_child_handoff",
    "combined_lifecycle::qualification::repairs::an_unfresh_selection_uses_the_fresh_handoff_guard",
    "combined_lifecycle::qualification::repairs::claim_cancellation_precedes_socket_freshness",
    "combined_lifecycle::qualification::repairs::fresh_names_are_guarded_after_their_only_decode",
    "combined_lifecycle::qualification::repairs::kept_claim_checks_request_id_and_holds_the_name_until_settlement",
    "combined_lifecycle::qualification::repairs::a_false_fill_settlement_ends_serving",
    "combined_lifecycle::qualification::name::a_kept_absence_claim_checks_live_facts_without_file_tickets",
    "combined_lifecycle::qualification::name::a_kept_child_requires_its_own_status_and_route",
    "combined_lifecycle::qualification::name::an_ended_parent_pair_can_only_witness_the_checked_refusal",
    "combined_lifecycle::qualification::name::a_lost_kept_grant_retries_once_and_preserves_the_request",
    "combined_lifecycle::combined_start_refuses_unusable_owners_and_geometry_before_calls",
    "combined_lifecycle::startup_guards_fresh_room_before_funding_the_combined_store",
    "combined_lifecycle::serving_funds_fresh_work_and_returns_its_receipt_at_end",
    "combined_lifecycle::discard_and_drop_return_receipts_without_sampling",
    "combined_lifecycle::idle_wait_preserves_readiness_and_stop_closes_once",
    "combined_lifecycle::qualification::first_possible_send_keeps_its_pre_sample",
    "combined_lifecycle::qualification::accepted_entries_compare_all_open_handles_before_site_refusal",
    "combined_lifecycle::qualification::raw_word_difference_survives_loss_of_last_holder_until_claim",
    "combined_lifecycle::qualification::a_finding_still_needs_the_original_location_ticket_and_deadline",
    "combined_lifecycle::qualification::routing::a_bare_route_hits_at_three_seconds_and_never_renews",
    "combined_lifecycle::qualification::routing::claim_checks_the_borrow_and_its_own_fresh_file_ticket",
    "combined_lifecycle::qualification::routing::a_matched_abort_preserves_the_pair_and_a_malformed_reply_retires_it",
    "combined_lifecycle::qualification::routing::a_borrowed_identity_refusal_ends_all_handles_and_claims_without_rpc",
    "combined_lifecycle::qualification::routing::a_route_hit_cannot_supply_the_open_file_proof",
    "combined_lifecycle::qualification::routing::a_refused_or_incomplete_entry_cannot_hold_a_slot",
    "combined_lifecycle::combined_fresh_overflow_is_out_of_range_at_start_and_at_begin",
    "combined_lifecycle::qualification::blocked_entry_retry_preserves_its_admitted_fence",
    "combined_lifecycle::qualification::sibling_file_and_ninth_directory_are_in_the_checked_comparison",
    "combined_lifecycle::qualification::cancellation_at_the_comparison_sample_preserves_volume_authority",
    "combined_lifecycle::qualification::routing::a_bare_borrow_does_not_require_freshness_on_a_same_hold_repeat",
    "combined_lifecycle::qualification::routing::a_blocked_bare_borrow_waits_for_new_socket_evidence",
    "combined_lifecycle::qualification::observation::planning_checks_extent_kind_bound_and_grant_before_data",
    "combined_lifecycle::qualification::observation::whole_directory_checks_structure_then_grant_then_version_then_contents",
    "combined_lifecycle::qualification::observation::status_only_checks_its_own_grants_and_defers_refusals_to_claim",
    "combined_lifecycle::qualification::observation::fresh_page_continuation_compares_version_and_count_even_at_eof",
    "combined_lifecycle::qualification::observation::node_and_handle_reads_observe_their_own_status_and_data",
    "combined_lifecycle::qualification::observation::a_fresh_absence_keeps_the_parents_checked_prefix_through_claim",
    "combined_lifecycle::qualification::fill::only_an_accepted_original_lookup_installs_the_claimed_parent",
    "combined_lifecycle::qualification::fill::absent_mismatched_or_expired_promises_leave_the_fresh_lookup_usable",
    "combined_lifecycle::qualification::fill::fresh_comparisons_retire_images_before_decoding_or_denial",
    "combined_lifecycle::qualification::fill::a_fresh_replacement_keeps_the_installed_slot_until_its_write_is_accepted",
];
const QUALIFICATION: &str = "
use core::time::Duration;

#[cfg(test)]
pub(super) mod tests;

#[derive(Debug)]
pub struct PromiseQualification(Duration);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QualifiedPromise(Duration);

impl QualifiedPromise {
    /// Takes a qualified conversion to a duration. Zero keeps no proof.
    #[must_use]
    pub fn new(qualification: &PromiseQualification) -> Option<Self> {
        (!qualification.0.is_zero()).then_some(Self(qualification.0))
    }
    pub(super) const fn span(self) -> Duration {
        self.0
    }
}
";
const PROOF_MODULE: &str = "pub mod proof;";
const QUALIFICATION_MODULE: &str =
    "mod qualification; pub use qualification::{PromiseQualification, QualifiedPromise};";
const CLIENT: &str = "ironafs-client";
const CACHE: &str = "ironafs-cache";
const SUPPORT: &str = "ironafs-test-support";
const CACHE_MODULES: &[&str] = &["directory", "funded", "location", "proof", "routes"];
const CLIENT_MODULES: &str =
    "mod datagram;\nmod mount;\nmod mount_tables;\nmod owner;\nmod policy;\npub mod time;";
const TEST_ROOT: &str = r#"
#[cfg(not(test))]
compile_error!("combined directory model requires cfg(test)");

extern crate alloc;
extern crate self as ironafs_cache;

pub mod directory;
mod funded;
pub mod location;
pub mod proof;
pub mod routes;

#[cfg(test)]
mod combined_lifecycle;

#[cfg(test)]
mod combined_model {
    pub(super) use crate::proof::tests::model_promise;

    #[test]
    fn module_identity() {
        let proof: ironafs_cache::proof::ProofInput = crate::proof::tests::evidence();
        assert_eq!(core::any::TypeId::of::<ironafs_cache::proof::ProofInput>(),
                   core::any::TypeId::of::<crate::proof::ProofInput>());
        assert_eq!(core::any::TypeId::of::<crate::MountConfig<'static>>(),
                   core::any::TypeId::of::<crate::mount::MountConfig<'static>>());
        assert!(proof.data.is_none());
    }
}
"#;
const TARGET_FLAGS: &str = "\
publish = false
autolib = false
autobins = false
autoexamples = false
autotests = false
autobenches = false
build = false

[workspace]
";

pub(super) fn run(
    workspace: &Workspace,
    packages: &Value,
    output: &mut impl Write,
) -> Result<(), Error> {
    let package = |name| {
        let lib = workspace.root.join("crates").join(name).join("src/lib.rs");
        let member = workspace
            .members
            .iter()
            .find(|member| {
                member.name == name
                    && member.lib_root.as_ref() == Some(&lib)
                    && member.build_script.is_none()
            })
            .ok_or_else(|| refused(format!("unexpected source targets for {name}")))?;
        metadata::package_by_id(array(packages, "packages")?, &member.id)
    };
    let (client, cache) = (package(CLIENT)?, package(CACHE)?);
    with_fresh_dir(&std::env::temp_dir(), "combined-model", |dir| {
        check(&workspace.root, client, cache, dir)
    })
    .map_err(|error| match error {
        Error::PathIo { operation, .. } => refused(operation),
        other => other,
    })?;
    writeln!(
        output,
        "check-seams: {} exact combined directory model case(s) passed; both non-test builds refused",
        MODEL_CASES.len()
    )
    .map_err(Error::io("report combined directory model"))
}

fn refused(detail: impl Into<String>) -> Error {
    Error::rule(CHECK, detail)
}

fn check(root: &Path, client: &Value, cache: &Value, dir: &Path) -> Result<(), Error> {
    copy_exact(
        &root.join("rust-toolchain.toml"),
        &dir.join("rust-toolchain.toml"),
    )?;
    let (normal, dev, cache_dependency) = dependencies(root, client, cache)?;
    let common = package(client)?;
    let model = dir.join("model");
    stage_sources(root, &model)?;
    let model_manifest = format!(
        "{common}\n[[test]]\nname = {TARGET:?}\npath = \"src/lib.rs\"\n\
         [dependencies]\n{normal}\n[dev-dependencies]\n{dev}"
    );
    write_file(&model.join("Cargo.toml"), &model_manifest)?;
    let build = dir.join("build");
    let made = cargo(
        &model,
        &build,
        &["test", "--no-run", "--message-format=json"],
    )?;
    if !made.success {
        return Err(refused("the assembled test target did not build"));
    }
    let executable = executable(as_text(&made.stdout)?, &build)?;
    run_cases(MODEL_CASES, |args| {
        capture(
            Command::new(&executable).current_dir(&model).args(args),
            "run model test harness",
            Duration::from_secs(10),
        )
        .map_err(|error| refused(error.to_string()))
    })?;

    let guard = dir.join("guard");
    write_file(
        &guard.join("Cargo.toml"),
        &format!("{common}\n[lib]\npath = \"../model/src/lib.rs\"\n[dependencies]\n{normal}"),
    )?;
    require_refusal(
        &cargo(&guard, &build, &["check", "--lib"])?,
        "error: combined directory model requires cfg(test)",
    )?;
    let dependent = dir.join("dependent");
    write_file(
        &dependent.join("Cargo.toml"),
        &format!("{common}\n[lib]\npath = \"lib.rs\"\n[dependencies]\n{cache_dependency}"),
    )?;
    write_file(
        &dependent.join("lib.rs"),
        "pub fn probe() {
            use core::time::Duration;
            let _ = ironafs_cache::proof::tests::model_promise(Duration::from_secs(1));
            let _ = ironafs_cache::proof::PromiseQualification(Duration::from_secs(1));
            let _ = ironafs_cache::proof::QualifiedPromise(Duration::from_secs(1));
        }\n",
    )?;
    let dependent = cargo(&dependent, &build, &["check", "--lib"])?;
    require_refusal(&dependent, "error[E0433]: cannot find `tests` in `proof`")?;
    let diagnostics = as_text(&dependent.stderr)?;
    for constructor in ["PromiseQualification", "QualifiedPromise"] {
        let probe = format!("let _ = ironafs_cache::proof::{constructor}(");
        if !diagnostics.split("\nerror[").any(|error| {
            error.starts_with(
                "E0423]: cannot initialize a tuple struct which contains private fields",
            ) && error.contains(&probe)
        }) {
            return Err(refused(format!(
                "build did not refuse the private {constructor} constructor"
            )));
        }
    }
    check_qualification_boundary(root)?;
    build_mount_programs(root, &dir.join("programs"))
}

fn check_qualification_boundary(root: &Path) -> Result<(), Error> {
    let cache = root.join("crates/ironafs-cache/src");
    // The root edge prevents an alternate proof file from leaving the pinned module unused.
    for (file, module, pin) in [
        ("lib.rs", "proof", PROOF_MODULE),
        ("proof.rs", "qualification", QUALIFICATION_MODULE),
    ] {
        require_module(&read_tokens(&cache.join(file))?, module, pin)?;
    }
    require_qualification(&read_tokens(&cache.join("proof/qualification.rs"))?)
}

fn require_module(tokens: &[Token], name: &str, pin: &str) -> Result<(), Error> {
    let expected = source_tokens(pin)?;
    let edges = tokens
        .windows(expected.len())
        .enumerate()
        .filter(|&(at, window)| {
            same_tokens(window, &expected)
                && depth(tokens, at) == 0
                && !inside_macro(tokens, 0, at, ident)
                && (at == 0
                    || [';', '}']
                        .into_iter()
                        .any(|end| is_punct(tokens, at - 1, end)))
        })
        .count();
    if edges != 1 {
        return Err(refused(format!("changed module declaration for {name}")));
    }
    Ok(())
}

fn require_qualification(tokens: &[Token]) -> Result<(), Error> {
    if !same_tokens(tokens, &source_tokens(QUALIFICATION)?) {
        return Err(refused("the promise qualification module changed"));
    }
    Ok(())
}

fn read_tokens(file: &Path) -> Result<Vec<Token>, Error> {
    let (_, tokens) = rust_source::read_with_source(file)?
        .map_err(|_| refused("could not read Rust at the promise qualification boundary"))?;
    Ok(tokens)
}

fn source_tokens(source: &str) -> Result<Vec<Token>, Error> {
    rust_source::tokens_with_strings(source).map_err(|error| refused(error.to_string()))
}

fn same_tokens(actual: &[Token], expected: &[Token]) -> bool {
    actual
        .iter()
        .map(|token| (&token.kind, token.raw))
        .eq(expected.iter().map(|token| (&token.kind, token.raw)))
}

fn build_mount_programs(root: &Path, target: &Path) -> Result<(), Error> {
    let built = cargo(
        root,
        target,
        &[
            "build",
            "--locked",
            "-p",
            "ironafs-rx-lab",
            "--bin",
            "ironafs-rx-mount",
            "--bin",
            "ironafs-rx-mount-routes",
            "--bin",
            "ironafs-rx-mount-combined",
        ],
    )?;
    if built.success {
        Ok(())
    } else {
        Err(refused("a fixed mount program did not build"))
    }
}

fn package(client: &Value) -> Result<String, Error> {
    if !matches!(client.get("publish"), Some(Value::Array(registries)) if registries.is_empty()) {
        return Err(refused("the client package became publishable"));
    }
    let mut manifest = format!("[package]\nname = {TARGET:?}\n");
    for (key, cargo_key) in [
        ("description", "description"),
        ("version", "version"),
        ("edition", "edition"),
        ("rust-version", "rust_version"),
        ("license", "license"),
        ("repository", "repository"),
    ] {
        let value = quoted(string(client, cargo_key)?);
        let _ = writeln!(manifest, "{key} = {value}");
    }
    manifest.push_str(TARGET_FLAGS);
    Ok(manifest)
}

/// TOML basic strings, including paths with quotes, backslashes or control characters.
fn quoted(text: &str) -> String {
    let mut quoted = String::from("\"");
    for character in text.chars() {
        match character {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\0'..='\u{1f}' | '\u{7f}' => {
                let _ = write!(quoted, "\\u{:04X}", u32::from(character));
            }
            _ => quoted.push(character),
        }
    }
    quoted.push('"');
    quoted
}

/// The dependency sections for the model, plus the real cache dependency
/// used only by the normal dependent control.
fn dependencies(
    root: &Path,
    client: &Value,
    cache: &Value,
) -> Result<(String, String, String), Error> {
    let mut normal = BTreeMap::new();
    let mut dev = BTreeMap::new();
    let mut cache_dependency = None;
    for package in [client, cache] {
        if !matches!(package.get("features"), Some(Value::Object(features)) if features.is_empty())
        {
            return Err(refused("unexpected features on a model input package"));
        }
        for dependency in array(package, "dependencies")? {
            let name = string(dependency, "name")?;
            let path = string(dependency, "path")?;
            if !name.starts_with("ironafs-")
                || Path::new(path) != root.join("crates").join(name)
                || !["source", "rename", "target", "registry"]
                    .iter()
                    .all(|key| dependency.get(key) == Some(&Value::Null))
                || dependency.get("optional") != Some(&Value::Bool(false))
            {
                return Err(refused("unsupported dependency on a model input package"));
            }
            let line = dependency_line(dependency, name, path)?;
            let map = match dependency.get("kind") {
                Some(Value::Null) if name != CACHE => &mut normal,
                Some(Value::Null) if package == client && name == CACHE => {
                    cache_dependency = Some(line);
                    continue;
                }
                Some(Value::String(kind)) if kind == "dev" && name == SUPPORT => &mut dev,
                _ => return Err(refused("unexpected model dependency kind")),
            };
            if map.get(name).is_some_and(|old| old != &line) {
                return Err(refused(format!("conflicting model dependency {name}")));
            }
            map.insert(name, line);
        }
    }
    if !dev.contains_key(SUPPORT) {
        return Err(refused("missing model test support"));
    }
    Ok((
        normal.into_values().collect(),
        dev.into_values().collect(),
        cache_dependency.ok_or_else(|| refused("missing client cache dependency"))?,
    ))
}

fn dependency_line(dependency: &Value, name: &str, path: &str) -> Result<String, Error> {
    let Some(Value::Bool(defaults)) = dependency.get("uses_default_features") else {
        return Err(refused("missing model dependency default features"));
    };
    let features = strings(array(dependency, "features")?)?
        .iter()
        .map(|feature| quoted(feature))
        .collect::<Vec<_>>()
        .join(", ");
    Ok(format!(
        "{name} = {{ path = {}, version = {}, default-features = {defaults}, features = [{features}] }}\n",
        quoted(path),
        quoted(string(dependency, "req")?)
    ))
}

fn stage_sources(root: &Path, model: &Path) -> Result<(), Error> {
    let client = root.join("crates").join(CLIENT).join("src");
    let cache = root.join("crates").join(CACHE).join("src");
    let dest = model.join("src");
    let lib = client.join("lib.rs");
    let source = fs::read_to_string(&lib).map_err(Error::io("read client root"))?;
    if !source
        .lines()
        .filter(|line| line.starts_with("mod ") || line.starts_with("pub mod "))
        .eq(CLIENT_MODULES.lines())
    {
        return Err(refused("client root module declarations changed"));
    }
    copy_sources(&client, &dest, |path| path == lib)?;
    // These files are already reached by the client's own unit test modules.
    for path in ["script.rs", "vl_fs.rs", "vl_fs/crossing.rs"] {
        let path = Path::new("tests/it").join(path);
        copy_exact(
            &root.join("crates").join(CLIENT).join(&path),
            &model.join(path),
        )?;
    }
    for name in CACHE_MODULES {
        let file = format!("{name}.rs");
        copy_exact(&cache.join(&file), &dest.join(&file))?;
        let children = cache.join(name);
        if children.exists() {
            copy_sources(&children, &dest.join(name), |_| false)?;
        }
    }
    for fixture in [
        "directory/directory-3-files.page.hex",
        "directory/directory-17-octet-name.page.hex",
        "directory/model-root.hex",
        "directory/model-many.hex",
        "fs/fs-fetch-data64-whole.request.hex",
        "fs/fs-fetch-status-directory.reply.hex",
        "fs/fs-fetch-status.request.hex",
        "fs/fs-inline-bulk-mixed.reply.hex",
        "vl/vl-entry-rw-only.reply.hex",
        "vl/vl-get-addrs.reply.hex",
        "vl/vl-get-addrs.request.hex",
        "vl/vl-lookup-9.request.hex",
    ] {
        let path = Path::new("ironafs-proto/tests/fixtures").join(fixture);
        let to = model.join("..").join(&path);
        copy_exact(&root.join("crates").join(path), &to)?;
    }
    write_file(
        &dest.join("lib.rs"),
        &format!("#![allow(dead_code)]\n{source}{TEST_ROOT}"),
    )
}

fn copy_sources(from: &Path, to: &Path, skip: impl Fn(&Path) -> bool) -> Result<(), Error> {
    let mut sources = Vec::new();
    let link = Cell::new(false);
    rust_source::files(
        from,
        &|path| {
            if path.is_symlink() {
                link.set(true);
                return true;
            }
            skip(path)
        },
        &mut sources,
    )
    .map_err(|_| refused("cannot walk model source tree"))?;
    if link.get() || from.is_symlink() {
        return Err(refused("symbolic link in model source tree"));
    }
    for source in sources {
        let relative = source
            .strip_prefix(from)
            .map_err(|_| refused("model source escaped its tree"))?;
        copy_exact(&source, &to.join(relative))?;
    }
    Ok(())
}

/// Copies bytes unchanged and refuses an occupied destination.
fn copy_exact(from: &Path, to: &Path) -> Result<(), Error> {
    if !from.symlink_metadata().is_ok_and(|info| info.is_file()) {
        return Err(refused("missing or redirected model input file"));
    }
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).map_err(Error::io("create model source directory"))?;
    }
    let mut source = File::open(from).map_err(Error::io("read model input file"))?;
    let mut dest = File::create_new(to).map_err(Error::io("create model source file"))?;
    io::copy(&mut source, &mut dest).map_err(Error::io("copy model input file"))?;
    Ok(())
}

fn cargo(dir: &Path, build: &Path, args: &[&str]) -> Result<Ran, Error> {
    let mut cargo = fuzz::command_in(Path::new("cargo"), dir);
    cargo.args(args).args(["--offline", "--color", "never"]);
    without_wrappers(&mut cargo);
    bans::isolated_build(&mut cargo, build)?;
    capture(&mut cargo, "build model target", Duration::from_mins(2))
        .map_err(|error| refused(error.to_string()))
}

fn as_text(bytes: &[u8]) -> Result<&str, Error> {
    std::str::from_utf8(bytes).map_err(|_| refused("non-UTF-8 model tool output"))
}

fn executable(report: &str, build: &Path) -> Result<PathBuf, Error> {
    let mut executable = None;
    for line in report.lines() {
        let entry = json::parse(line).map_err(|_| refused("invalid cargo build message"))?;
        if entry.get("reason").and_then(Value::as_str) == Some("compiler-artifact")
            && entry
                .get("target")
                .and_then(|target| target.get("name"))
                .and_then(Value::as_str)
                == Some(TARGET)
            && let Some(path) = entry.get("executable").and_then(Value::as_str)
        {
            let path = PathBuf::from(path);
            if executable.is_some() || !path.starts_with(build) || !path.is_file() {
                return Err(refused("unexpected model test executable"));
            }
            executable = Some(path);
        }
    }
    executable.ok_or_else(|| refused("cargo did not report the model test executable"))
}

fn require_refusal(ran: &Ran, diagnostic: &str) -> Result<(), Error> {
    if ran.success || !as_text(&ran.stderr)?.lines().any(|line| line == diagnostic) {
        return Err(refused(format!("build did not refuse with {diagnostic}")));
    }
    Ok(())
}

fn run_cases(
    expected: &[&str],
    mut invoke: impl FnMut(&[&str]) -> Result<Ran, Error>,
) -> Result<(), Error> {
    if expected.is_empty() {
        return Err(refused("no expected model cases"));
    }
    let listed = invoke(&["--list", "--format", "terse"])?;
    if !listed.success {
        return Err(refused("the model test list failed"));
    }
    let list = as_text(&listed.stdout)?;
    for name in expected {
        let present = list
            .lines()
            .any(|line| line.strip_suffix(": test") == Some(name));
        if !present {
            return Err(refused(format!("missing model case {name}")));
        }
    }
    for name in expected {
        let ran = invoke(&["--exact", "--format", "terse", name])?;
        check_case(name, &ran)?;
    }
    Ok(())
}

fn check_case(name: &str, ran: &Ran) -> Result<(), Error> {
    let summary = as_text(&ran.stdout)?
        .lines()
        .find_map(|line| line.strip_prefix("test result: "))
        .and_then(|line| line.split_once(". ").map(|(_, counts)| counts))
        .ok_or_else(|| refused(format!("no test result for {name}")))?;
    let count = |label| -> Result<usize, Error> {
        summary
            .split("; ")
            .find_map(|part| part.strip_suffix(label))
            .and_then(|value| value.parse().ok())
            .ok_or_else(|| refused(format!("invalid test result for {name}")))
    };
    let ignored = count(" ignored")?;
    let failed = count(" failed")?;
    let passed = count(" passed")?;
    if ignored != 0 {
        return Err(refused(format!("ignored model case {name}")));
    }
    if !ran.success || failed != 0 {
        return Err(refused(format!("failed model case {name}")));
    }
    let total = [passed, failed, ignored]
        .into_iter()
        .try_fold(0, usize::checked_add);
    if total != Some(1) {
        return Err(refused(format!("expected one passing run of {name}")));
    }
    Ok(())
}
