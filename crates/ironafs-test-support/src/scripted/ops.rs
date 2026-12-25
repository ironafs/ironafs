// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Contract operation handlers, admission checks, reply preparation and
//! the submission fence check (contract specification, 5.1 to 5.9).

use ironafs_time::WatchRef;
use ironafs_vfs::{
    AccessMask, AccessMode, BindingId, ByteRange, CallerCap, Completion, ContextId, Cookie,
    CredentialGeneration, DirectoryEntry, Disposition, Envelope, Extensions, HandleCap,
    IgnoredExtensions, Listing, ListingBudget, Name, NodeId, NodeKind, Open, OpenFlags, OpenTarget,
    ReadData, Reply, RequestId, Reserved, VfsError,
};

use super::binding::{ClaimEffect, OpenRequest, PreparedOutcome, TicketAuth};
use super::ledger::{CheckedHandle, HandleKind, HandleSpec};
use super::stream::Stream;
use super::{State, SubmitOutcome};

/// A caller request that passed ingress checks (binding attached, unique
/// id, table space, valid capability, valid extensions, not cancelled).
struct AdmittedCaller {
    binding: BindingId,
    request: RequestId,
    cancel: WatchRef,
    ignored: IgnoredExtensions,
    nonce: u128,
    context: ContextId,
    generation: CredentialGeneration,
}

/// A handle request that passed ingress checks.
struct AdmittedHandle {
    binding: BindingId,
    request: RequestId,
    cancel: WatchRef,
    ignored: IgnoredExtensions,
    handle: CheckedHandle,
}

impl AdmittedCaller {
    const fn auth(&self) -> TicketAuth {
        TicketAuth::Caller {
            nonce: self.nonce,
            context: self.context,
            generation: self.generation,
        }
    }
}

pub(super) fn lookup(
    state: &mut State,
    envelope: Envelope,
    caller: &CallerCap,
    parent: NodeId,
    name: &Name,
) {
    let Some(req) = admit_caller(state, envelope, caller) else {
        return;
    };
    let mut lock_set = vec![(parent, state.tree.break_counter(parent))];
    let mut caller_right_checks = Vec::new();
    let outcome = prepare_lookup(
        state,
        &req,
        parent,
        name,
        &mut lock_set,
        &mut caller_right_checks,
    );
    let entry = OpenRequest {
        auth: req.auth(),
        cancel: req.cancel,
        ignored_extensions: req.ignored,
        lock_set,
        require_held: None,
        refuse_unlinked: None,
        caller_right_checks,
        outcome,
    };
    enqueue_or_submit(state, req.binding, req.request, entry);
}

fn prepare_lookup(
    state: &State,
    req: &AdmittedCaller,
    parent: NodeId,
    name: &Name,
    lock_set: &mut Vec<(NodeId, u64)>,
    caller_right_checks: &mut Vec<(NodeId, u32)>,
) -> PreparedOutcome {
    if !binding_holds(state, req.binding, parent) || state.node_stale(parent) {
        return PreparedOutcome::Error(VfsError::Stale);
    }
    match state.tree.kind(parent) {
        None => return PreparedOutcome::Error(VfsError::Stale),
        Some(NodeKind::Directory) => {}
        Some(_) => return PreparedOutcome::Error(VfsError::NotADirectory),
    }
    if state.tree.effective_access_bits(parent, req.context) & AccessMask::EXECUTE == 0 {
        return PreparedOutcome::Error(VfsError::Access);
    }
    caller_right_checks.push((parent, AccessMask::EXECUTE));
    let child = match state.tree.lookup(parent, name) {
        Ok(child) => child,
        Err(error) => return PreparedOutcome::Error(error),
    };
    if child != parent {
        lock_set.push((child, state.tree.break_counter(child)));
    }
    if state.node_stale(child) {
        return PreparedOutcome::Error(VfsError::Stale);
    }
    match state.tree.attributes_for(child, req.context) {
        Ok(attributes) => PreparedOutcome::Reply {
            reply: Reply::Entry(attributes),
            effect: ClaimEffect::AddLookup {
                child,
                context: req.context,
                generation: req.generation,
            },
        },
        Err(error) => PreparedOutcome::Error(error),
    }
}

pub(super) fn get_attributes(
    state: &mut State,
    envelope: Envelope,
    caller: &CallerCap,
    node: NodeId,
) {
    let Some(req) = admit_caller(state, envelope, caller) else {
        return;
    };
    let outcome = if !binding_holds(state, req.binding, node) || state.node_stale(node) {
        PreparedOutcome::Error(VfsError::Stale)
    } else {
        match state.tree.attributes_for(node, req.context) {
            Ok(attributes) => PreparedOutcome::Reply {
                reply: Reply::Attributes(attributes),
                effect: ClaimEffect::None,
            },
            Err(error) => PreparedOutcome::Error(error),
        }
    };
    let entry = OpenRequest {
        auth: req.auth(),
        cancel: req.cancel,
        ignored_extensions: req.ignored,
        lock_set: vec![(node, state.tree.break_counter(node))],
        require_held: None,
        refuse_unlinked: None,
        caller_right_checks: Vec::new(),
        outcome,
    };
    enqueue_or_submit(state, req.binding, req.request, entry);
}

pub(super) fn access(
    state: &mut State,
    envelope: Envelope,
    caller: &CallerCap,
    node: NodeId,
    mask: AccessMask,
) {
    let Some(req) = admit_caller(state, envelope, caller) else {
        return;
    };
    let mut caller_right_checks = Vec::new();
    let outcome = if !binding_holds(state, req.binding, node)
        || state.node_stale(node)
        || state.tree.kind(node).is_none()
    {
        PreparedOutcome::Error(VfsError::Stale)
    } else {
        let effective = state.tree.effective_access_bits(node, req.context);
        if (effective & mask.bits()) == mask.bits() {
            caller_right_checks.push((node, mask.bits()));
            PreparedOutcome::Reply {
                reply: Reply::Done,
                effect: ClaimEffect::None,
            }
        } else {
            PreparedOutcome::Error(VfsError::Access)
        }
    };
    let entry = OpenRequest {
        auth: req.auth(),
        cancel: req.cancel,
        ignored_extensions: req.ignored,
        lock_set: vec![(node, state.tree.break_counter(node))],
        require_held: None,
        refuse_unlinked: None,
        caller_right_checks,
        outcome,
    };
    enqueue_or_submit(state, req.binding, req.request, entry);
}

pub(super) fn open(state: &mut State, envelope: Envelope, caller: &CallerCap, open: &Open) {
    let Some(req) = admit_caller(state, envelope, caller) else {
        return;
    };
    // Apply `Open::refusal` after request id, capability and extension
    // checks, before acting on the target or stream (contract 5.4,
    // point 6; `Core::open`).
    if let Some(error) = open.refusal() {
        complete_error(state, req.binding, req.request, error, req.ignored);
        return;
    }
    if open.stream.is_some() {
        complete_error(
            state,
            req.binding,
            req.request,
            Reserved::NamedStream.refusal(),
            req.ignored,
        );
        return;
    }
    let entry = prepare_open(state, req, open);
    enqueue_or_submit(state, entry.0, entry.1, entry.2);
}

struct OpenPlan {
    lock_set: Vec<(NodeId, u64)>,
    require_held: Option<NodeId>,
    refuse_unlinked: Option<NodeId>,
    caller_right_checks: Vec<(NodeId, u32)>,
    outcome: PreparedOutcome,
}

fn prepare_open(
    state: &State,
    req: AdmittedCaller,
    open: &Open,
) -> (BindingId, RequestId, OpenRequest) {
    let plan = resolve_open(state, &req, open);
    let entry = OpenRequest {
        auth: req.auth(),
        cancel: req.cancel,
        ignored_extensions: req.ignored,
        lock_set: plan.lock_set,
        require_held: plan.require_held,
        refuse_unlinked: plan.refuse_unlinked,
        caller_right_checks: plan.caller_right_checks,
        outcome: plan.outcome,
    };
    (req.binding, req.request, entry)
}

fn resolve_open(state: &State, req: &AdmittedCaller, open: &Open) -> OpenPlan {
    let mut plan = OpenPlan {
        lock_set: Vec::new(),
        require_held: None,
        refuse_unlinked: None,
        caller_right_checks: Vec::new(),
        outcome: PreparedOutcome::Error(VfsError::Stale),
    };
    let want_dir = open.flags.bits() & OpenFlags::DIRECTORY != 0;
    let want_non_dir = open.flags.bits() & OpenFlags::NON_DIRECTORY != 0;
    if want_dir && want_non_dir {
        plan.outcome = PreparedOutcome::Error(VfsError::OutOfRange);
        return plan;
    }
    let write_flags = OpenFlags::TRUNCATE | OpenFlags::APPEND | OpenFlags::WRITE_THROUGH;
    if open.disposition != Disposition::Open
        || open.flags.bits() & write_flags != 0
        || matches!(open.access, AccessMode::Write | AccessMode::ReadWrite)
    {
        plan.outcome = PreparedOutcome::Error(VfsError::ReadOnly);
        return plan;
    }
    let (node, add_ref) = match resolve_open_target(state, req, &open.target, &mut plan) {
        Ok(target) => target,
        Err(error) => {
            plan.outcome = PreparedOutcome::Error(error);
            return plan;
        }
    };
    plan.outcome = check_open_node(state, req, open, node, add_ref, want_dir, &mut plan);
    plan
}

fn check_open_node(
    state: &State,
    req: &AdmittedCaller,
    open: &Open,
    node: NodeId,
    add_ref: bool,
    want_dir: bool,
    plan: &mut OpenPlan,
) -> PreparedOutcome {
    let Some(kind) = state.tree.kind(node) else {
        return PreparedOutcome::Error(VfsError::Stale);
    };
    if want_dir && kind != NodeKind::Directory {
        return PreparedOutcome::Error(VfsError::NotADirectory);
    }
    match kind {
        NodeKind::Directory => return PreparedOutcome::Error(VfsError::IsADirectory),
        NodeKind::SymbolicLink | NodeKind::UnresolvedMountPoint | NodeKind::Special => {
            return PreparedOutcome::Error(VfsError::NotSupported);
        }
        NodeKind::File => {}
    }
    let rights_at_open = state.tree.effective_access_bits(node, req.context);
    let required = if open.access == AccessMode::Read {
        AccessMask::READ
    } else {
        0
    };
    if required != 0 && (rights_at_open & required) != required {
        return PreparedOutcome::Error(VfsError::Access);
    }
    if required != 0 {
        plan.caller_right_checks.push((node, required));
    }
    match state.tree.attributes_for(node, req.context) {
        Ok(entry) => PreparedOutcome::MintOnClaim(ClaimEffect::OpenFile {
            node,
            context: req.context,
            generation: req.generation,
            access: open.access,
            rights_at_open,
            entry,
            add_ref,
        }),
        Err(error) => PreparedOutcome::Error(error),
    }
}

fn resolve_open_target(
    state: &State,
    req: &AdmittedCaller,
    target: &OpenTarget,
    plan: &mut OpenPlan,
) -> Result<(NodeId, bool), VfsError> {
    match target {
        OpenTarget::Entry { parent, name } => {
            plan.lock_set
                .push((*parent, state.tree.break_counter(*parent)));
            if !binding_holds(state, req.binding, *parent) || state.node_stale(*parent) {
                return Err(VfsError::Stale);
            }
            match state.tree.kind(*parent) {
                None => return Err(VfsError::Stale),
                Some(NodeKind::Directory) => {}
                Some(_) => return Err(VfsError::NotADirectory),
            }
            if state.tree.effective_access_bits(*parent, req.context) & AccessMask::EXECUTE == 0 {
                return Err(VfsError::Access);
            }
            plan.require_held = Some(*parent);
            plan.caller_right_checks
                .push((*parent, AccessMask::EXECUTE));
            let child = state.tree.lookup(*parent, name)?;
            if child != *parent {
                plan.lock_set.push((child, state.tree.break_counter(child)));
            }
            if state.node_stale(child) {
                return Err(VfsError::Stale);
            }
            Ok((child, true))
        }
        OpenTarget::Node(node) => {
            plan.lock_set.push((*node, state.tree.break_counter(*node)));
            if !binding_holds(state, req.binding, *node)
                || state.node_stale(*node)
                || state.tree.is_unlinked_while_open(*node)
                || !binding_has_lookup(state, req.binding, *node, req.context, req.generation)
            {
                return Err(VfsError::Stale);
            }
            plan.require_held = Some(*node);
            plan.refuse_unlinked = Some(*node);
            Ok((*node, false))
        }
    }
}

pub(super) fn open_directory(
    state: &mut State,
    envelope: Envelope,
    caller: &CallerCap,
    node: NodeId,
) {
    let Some(req) = admit_caller(state, envelope, caller) else {
        return;
    };
    let mut require_held = None;
    let mut caller_right_checks = Vec::new();
    let outcome = prepare_open_directory(
        state,
        &req,
        node,
        &mut require_held,
        &mut caller_right_checks,
    );
    let entry = OpenRequest {
        auth: req.auth(),
        cancel: req.cancel,
        ignored_extensions: req.ignored,
        lock_set: vec![(node, state.tree.break_counter(node))],
        require_held,
        refuse_unlinked: None,
        caller_right_checks,
        outcome,
    };
    enqueue_or_submit(state, req.binding, req.request, entry);
}

fn prepare_open_directory(
    state: &State,
    req: &AdmittedCaller,
    node: NodeId,
    require_held: &mut Option<NodeId>,
    caller_right_checks: &mut Vec<(NodeId, u32)>,
) -> PreparedOutcome {
    let via_lookup = binding_has_lookup(state, req.binding, node, req.context, req.generation);
    if !binding_holds(state, req.binding, node)
        || state.node_stale(node)
        || !(via_lookup || binding_is_root(state, req.binding, node))
    {
        return PreparedOutcome::Error(VfsError::Stale);
    }
    match state.tree.kind(node) {
        None => return PreparedOutcome::Error(VfsError::Stale),
        Some(NodeKind::Directory) => {}
        Some(_) => return PreparedOutcome::Error(VfsError::NotADirectory),
    }
    let rights_at_open = state.tree.effective_access_bits(node, req.context);
    if rights_at_open & AccessMask::READ == 0 {
        return PreparedOutcome::Error(VfsError::Access);
    }
    *require_held = Some(node);
    caller_right_checks.push((node, AccessMask::READ));
    PreparedOutcome::MintOnClaim(ClaimEffect::OpenDirectory {
        node,
        context: req.context,
        generation: req.generation,
        rights_at_open,
    })
}

pub(super) fn read_link(state: &mut State, envelope: Envelope, caller: &CallerCap, node: NodeId) {
    let Some(req) = admit_caller(state, envelope, caller) else {
        return;
    };
    let mut caller_right_checks = Vec::new();
    let outcome = if !binding_holds(state, req.binding, node)
        || state.node_stale(node)
        || state.tree.kind(node).is_none()
    {
        PreparedOutcome::Error(VfsError::Stale)
    } else if state.tree.kind(node) != Some(NodeKind::SymbolicLink) {
        PreparedOutcome::Error(VfsError::OutOfRange)
    } else if state.tree.effective_access_bits(node, req.context) & AccessMask::READ == 0 {
        PreparedOutcome::Error(VfsError::Access)
    } else {
        match state.tree.read_link(node) {
            Ok(target) => {
                caller_right_checks.push((node, AccessMask::READ));
                PreparedOutcome::Reply {
                    reply: Reply::LinkTarget(target),
                    effect: ClaimEffect::None,
                }
            }
            Err(error) => PreparedOutcome::Error(error),
        }
    };
    let entry = OpenRequest {
        auth: req.auth(),
        cancel: req.cancel,
        ignored_extensions: req.ignored,
        lock_set: vec![(node, state.tree.break_counter(node))],
        require_held: None,
        refuse_unlinked: None,
        caller_right_checks,
        outcome,
    };
    enqueue_or_submit(state, req.binding, req.request, entry);
}

pub(super) fn statistics(state: &mut State, envelope: Envelope, caller: &CallerCap, node: NodeId) {
    let Some(req) = admit_caller(state, envelope, caller) else {
        return;
    };
    let outcome = if !binding_holds(state, req.binding, node)
        || state.node_stale(node)
        || state.tree.kind(node).is_none()
    {
        PreparedOutcome::Error(VfsError::Stale)
    } else {
        match state.tree.statistics() {
            Some(figures) => PreparedOutcome::Reply {
                reply: Reply::Statistics(figures.clone()),
                effect: ClaimEffect::None,
            },
            // C46, point 4; 5.7, point 3: never invent zero figures.
            None => PreparedOutcome::Error(VfsError::Unreachable),
        }
    };
    let entry = OpenRequest {
        auth: req.auth(),
        cancel: req.cancel,
        ignored_extensions: req.ignored,
        lock_set: vec![(node, state.tree.break_counter(node))],
        require_held: None,
        refuse_unlinked: None,
        caller_right_checks: Vec::new(),
        outcome,
    };
    enqueue_or_submit(state, req.binding, req.request, entry);
}

pub(super) fn read(state: &mut State, envelope: Envelope, handle: &HandleCap, range: ByteRange) {
    let Some(req) = admit_handle(state, envelope, handle) else {
        return;
    };
    let info = req.handle;
    let mut required_right = 0;
    let outcome = prepare_read(state, info, range, &mut required_right);
    let entry = OpenRequest {
        cancel: req.cancel,
        ignored_extensions: req.ignored,
        auth: TicketAuth::Handle {
            nonce: info.nonce,
            handle: info.handle,
            context: info.context,
            generation: info.generation,
            node: info.node,
            rights_at_open: info.rights_at_open,
            required_right,
        },
        lock_set: vec![(info.node, state.tree.break_counter(info.node))],
        require_held: None,
        refuse_unlinked: None,
        caller_right_checks: Vec::new(),
        outcome,
    };
    enqueue_or_submit(state, req.binding, req.request, entry);
}

fn prepare_read(
    state: &State,
    info: CheckedHandle,
    range: ByteRange,
    required_right: &mut u32,
) -> PreparedOutcome {
    if state.node_stale(info.node) {
        return PreparedOutcome::Error(VfsError::Stale);
    }
    if info.kind == HandleKind::Directory {
        return PreparedOutcome::Error(VfsError::IsADirectory);
    }
    if !matches!(info.access, AccessMode::Read | AccessMode::ReadWrite) {
        return PreparedOutcome::Error(VfsError::Access);
    }
    let current = state.tree.effective_access_bits(info.node, info.context);
    if (info.rights_at_open & current & AccessMask::READ) == 0 {
        return PreparedOutcome::Error(VfsError::Access);
    }
    let bytes = match state.tree.file_bytes(info.node, info.context) {
        Ok(bytes) => bytes,
        Err(error) => return PreparedOutcome::Error(error),
    };
    let slice = slice_bytes(bytes, range);
    match ReadData::new(slice, Extensions::new()) {
        Ok(data) => {
            *required_right = AccessMask::READ;
            PreparedOutcome::Reply {
                reply: Reply::Data(data),
                effect: ClaimEffect::None,
            }
        }
        Err(error) => PreparedOutcome::Error(error),
    }
}

fn slice_bytes(bytes: &[u8], range: ByteRange) -> Vec<u8> {
    let Ok(start) = usize::try_from(range.offset()) else {
        return Vec::new();
    };
    if start >= bytes.len() {
        return Vec::new();
    }
    let length = usize::try_from(range.length()).unwrap_or(usize::MAX);
    let end = start.saturating_add(length).min(bytes.len());
    bytes.get(start..end).unwrap_or_default().to_vec()
}

pub(super) fn read_directory(
    state: &mut State,
    envelope: Envelope,
    handle: &HandleCap,
    cookie: Cookie,
    budget: ListingBudget,
) {
    let Some(req) = admit_handle(state, envelope, handle) else {
        return;
    };
    let info = req.handle;
    let mut required_right = 0;
    let outcome = prepare_read_directory(state, info, cookie, budget, &mut required_right);
    let entry = OpenRequest {
        cancel: req.cancel,
        ignored_extensions: req.ignored,
        auth: TicketAuth::Handle {
            nonce: info.nonce,
            handle: info.handle,
            context: info.context,
            generation: info.generation,
            node: info.node,
            rights_at_open: info.rights_at_open,
            required_right,
        },
        lock_set: vec![(info.node, state.tree.break_counter(info.node))],
        require_held: None,
        refuse_unlinked: None,
        caller_right_checks: Vec::new(),
        outcome,
    };
    enqueue_or_submit(state, req.binding, req.request, entry);
}

fn prepare_read_directory(
    state: &mut State,
    info: CheckedHandle,
    cookie: Cookie,
    budget: ListingBudget,
    required_right_out: &mut u32,
) -> PreparedOutcome {
    if state.node_stale(info.node) {
        return PreparedOutcome::Error(VfsError::Stale);
    }
    if info.kind == HandleKind::File {
        return PreparedOutcome::Error(VfsError::NotADirectory);
    }
    let current = state.tree.effective_access_bits(info.node, info.context);
    if (info.rights_at_open & current & AccessMask::READ) == 0 {
        return PreparedOutcome::Error(VfsError::Access);
    }
    let (version, all_entries) = match state.tree.directory_entries(info.node) {
        Ok(listing) => listing,
        Err(error) => return PreparedOutcome::Error(error),
    };
    let start_index = if cookie == Cookie::START {
        0
    } else {
        let Some((issued_version, index)) = state.ledger.lookup_cookie(info.nonce, cookie) else {
            return PreparedOutcome::Error(VfsError::Stale);
        };
        if issued_version != version {
            return PreparedOutcome::Error(VfsError::Stale);
        }
        index
    };
    let (outcome, required_right) =
        build_listing_page(state, info.nonce, version, all_entries, start_index, budget);
    *required_right_out = required_right;
    outcome
}

fn build_listing_page(
    state: &mut State,
    handle_nonce: u128,
    version: u64,
    all_entries: Vec<super::tree::RawEntry>,
    start_index: usize,
    budget: ListingBudget,
) -> (PreparedOutcome, u32) {
    let total = all_entries.len();
    let budget_bytes = usize::try_from(budget.bytes()).unwrap_or(usize::MAX);
    let mut used = 0_usize;
    let mut page = Vec::new();
    let mut issued = Vec::new();
    let mut cursor = start_index;
    for (index, raw) in all_entries.into_iter().enumerate().skip(start_index) {
        let next = state.ledger.fresh_cookie();
        let entry = DirectoryEntry {
            name: raw.name,
            display: raw.display,
            kind: raw.kind,
            next,
        };
        let Some(next_used) = used.checked_add(entry.counted_bytes()) else {
            break;
        };
        if next_used > budget_bytes {
            break;
        }
        used = next_used;
        cursor = index.saturating_add(1);
        issued.push((next, version, cursor));
        page.push(entry);
    }
    let ended = cursor >= total;
    match Listing::new(page, ended) {
        Ok(listing) => (
            PreparedOutcome::Reply {
                reply: Reply::Listing(listing),
                effect: ClaimEffect::CommitCookies {
                    handle_nonce,
                    issued,
                },
            },
            AccessMask::READ,
        ),
        Err(error) => (PreparedOutcome::Error(error), 0),
    }
}

pub(super) fn get_information(state: &mut State, envelope: Envelope, handle: &HandleCap) {
    let Some(req) = admit_handle(state, envelope, handle) else {
        return;
    };
    let info = req.handle;
    let outcome = if state.node_stale(info.node) {
        PreparedOutcome::Error(VfsError::Stale)
    } else {
        match state.tree.attributes_for(info.node, info.context) {
            Ok(attributes) => PreparedOutcome::Reply {
                reply: Reply::Attributes(attributes),
                effect: ClaimEffect::None,
            },
            Err(error) => PreparedOutcome::Error(error),
        }
    };
    let entry = OpenRequest {
        cancel: req.cancel,
        ignored_extensions: req.ignored,
        auth: TicketAuth::Handle {
            nonce: info.nonce,
            handle: info.handle,
            context: info.context,
            generation: info.generation,
            node: info.node,
            rights_at_open: info.rights_at_open,
            required_right: 0,
        },
        lock_set: vec![(info.node, state.tree.break_counter(info.node))],
        require_held: None,
        refuse_unlinked: None,
        caller_right_checks: Vec::new(),
        outcome,
    };
    enqueue_or_submit(state, req.binding, req.request, entry);
}

pub(super) fn forget(state: &mut State, binding: BindingId, node: NodeId, count: u64) {
    if !state.ledger.attached(binding) {
        return;
    }
    let Some(binding_state) = state.bindings.get_mut(&binding) else {
        return;
    };
    let (excess, dropped) = binding_state.forget(node, count);
    if excess {
        state.ledger.fault(binding);
    }
    if dropped && let Some(stream) = state.streams.get_mut(&binding) {
        stream.unhold(node);
    }
}

pub(super) fn release(
    state: &mut State,
    binding: BindingId,
    request: RequestId,
    handle: HandleCap,
) {
    // Always end the handle even if `request` collides with an open entry
    // (contract specification, 5.2, point 1; C9, point 4).
    state.ledger.release(binding, handle);
    if !state.ledger.attached(binding) {
        return;
    }
    let duplicate = state
        .bindings
        .get(&binding)
        .is_some_and(|held| held.has_open(request));
    if duplicate {
        state.ledger.fault(binding);
        return;
    }
    if let Some(binding_state) = state.bindings.get_mut(&binding) {
        binding_state.push_completion(
            request,
            Completion {
                outcome: Ok(Reply::Done),
                ignored_extensions: IgnoredExtensions::default(),
            },
        );
    }
}

pub(super) fn cancel(state: &mut State, binding: BindingId, request: RequestId) {
    if !state.ledger.attached(binding) {
        return;
    }
    if let Some(binding_state) = state.bindings.get_mut(&binding) {
        binding_state.cancel(request);
    }
}

/// Runs the submission fence check (5.9, point 2) and claims an open
/// request entry.
pub(super) fn submit_open(
    state: &mut State,
    binding: BindingId,
    request: RequestId,
) -> SubmitOutcome {
    let Some(binding_state) = state.bindings.get_mut(&binding) else {
        return SubmitOutcome::Late;
    };
    let Some(entry) = binding_state.remove_open(request) else {
        return SubmitOutcome::Late;
    };
    if !state.ledger.attached(binding) {
        return SubmitOutcome::Late;
    }
    if entry.cancel.is_set() {
        complete_error(
            state,
            binding,
            request,
            VfsError::Interrupted,
            entry.ignored_extensions,
        );
        return SubmitOutcome::Late;
    }
    if let Err(error) = fence_check(state, binding, &entry) {
        complete_error(state, binding, request, error, entry.ignored_extensions);
        return SubmitOutcome::Fenced;
    }
    let outcome = match entry.outcome {
        PreparedOutcome::Error(error) => Err(error),
        PreparedOutcome::Reply { reply, effect } => {
            apply_claim_effect(state, binding, effect);
            Ok(reply)
        }
        PreparedOutcome::MintOnClaim(effect) => Ok(mint_on_claim(state, binding, effect)),
    };
    if let Some(binding_state) = state.bindings.get_mut(&binding) {
        binding_state.push_completion(
            request,
            Completion {
                outcome,
                ignored_extensions: entry.ignored_extensions,
            },
        );
    }
    SubmitOutcome::Delivered
}

fn fence_check(state: &State, binding: BindingId, entry: &OpenRequest) -> Result<(), VfsError> {
    match entry.auth {
        TicketAuth::Caller {
            nonce,
            context,
            generation,
        } => {
            if !state
                .ledger
                .caller_still_live(binding, nonce, context, generation)
            {
                return Err(VfsError::Stale);
            }
        }
        TicketAuth::Handle {
            nonce,
            handle,
            context,
            generation,
            ..
        } => {
            if !state
                .ledger
                .handle_still_live(binding, nonce, handle, context, generation)
            {
                return Err(VfsError::Stale);
            }
        }
    }
    if state
        .streams
        .get(&binding)
        .is_some_and(Stream::has_overflow)
    {
        return Err(VfsError::Stale);
    }
    for &(node, expected_breaks) in &entry.lock_set {
        if state.tree.break_counter(node) != expected_breaks
            || state.node_stale(node)
            || state
                .streams
                .get(&binding)
                .is_some_and(|stream| stream.gated(node))
        {
            return Err(VfsError::Stale);
        }
    }
    if let Some(node) = entry.require_held
        && !binding_holds(state, binding, node)
    {
        return Err(VfsError::Stale);
    }
    if let Some(node) = entry.refuse_unlinked
        && state.tree.is_unlinked_while_open(node)
    {
        return Err(VfsError::Stale);
    }
    if let TicketAuth::Handle {
        context,
        node,
        rights_at_open,
        required_right,
        ..
    } = entry.auth
        && required_right != 0
    {
        let current = state.tree.effective_access_bits(node, context);
        if (rights_at_open & current & required_right) != required_right {
            return Err(VfsError::Access);
        }
    }
    for &(node, required_right) in &entry.caller_right_checks {
        if required_right != 0 {
            let current = state.tree.effective_access_bits(node, entry.auth.context());
            if (current & required_right) != required_right {
                return Err(VfsError::Access);
            }
        }
    }
    Ok(())
}

fn apply_claim_effect(state: &mut State, binding: BindingId, effect: ClaimEffect) {
    match effect {
        ClaimEffect::AddLookup {
            child,
            context,
            generation,
        } => {
            if let Some(binding_state) = state.bindings.get_mut(&binding) {
                binding_state.hold(child);
                binding_state.record_lookup(child, context, generation);
            }
            if let Some(stream) = state.streams.get_mut(&binding) {
                stream.hold(child);
            }
        }
        ClaimEffect::CommitCookies {
            handle_nonce,
            issued,
        } => {
            state.ledger.commit_cookies(handle_nonce, &issued);
        }
        ClaimEffect::None | ClaimEffect::OpenFile { .. } | ClaimEffect::OpenDirectory { .. } => {}
    }
}

fn mint_on_claim(state: &mut State, binding: BindingId, effect: ClaimEffect) -> Reply {
    match effect {
        ClaimEffect::OpenFile {
            node,
            context,
            generation,
            access,
            rights_at_open,
            entry,
            add_ref,
        } => {
            let handle = state.ledger.mint_handle(HandleSpec {
                binding,
                context,
                generation,
                node,
                kind: HandleKind::File,
                access,
                rights_at_open,
            });
            if add_ref {
                if let Some(binding_state) = state.bindings.get_mut(&binding) {
                    binding_state.hold(node);
                    binding_state.record_lookup(node, context, generation);
                }
                if let Some(stream) = state.streams.get_mut(&binding) {
                    stream.hold(node);
                }
            }
            Reply::Opened {
                handle,
                entry,
                created: false,
            }
        }
        ClaimEffect::OpenDirectory {
            node,
            context,
            generation,
            rights_at_open,
        } => {
            let handle = state.ledger.mint_handle(HandleSpec {
                binding,
                context,
                generation,
                node,
                kind: HandleKind::Directory,
                access: AccessMode::Read,
                rights_at_open,
            });
            Reply::DirectoryOpened(handle)
        }
        ClaimEffect::None | ClaimEffect::AddLookup { .. } | ClaimEffect::CommitCookies { .. } => {
            Reply::Done
        }
    }
}

fn admit_caller(
    state: &mut State,
    envelope: Envelope,
    caller: &CallerCap,
) -> Option<AdmittedCaller> {
    let binding = envelope.binding;
    let request = envelope.ingress.request;
    if !check_ingress(state, binding, request) {
        return None;
    }
    let (context, generation) = match state.ledger.check_caller_full(binding, caller) {
        Ok(checked) => checked,
        Err(error) => {
            complete_error(state, binding, request, error, IgnoredExtensions::default());
            return None;
        }
    };
    let ignored = check_extensions(state, binding, request, &envelope.extensions)?;
    if envelope.ingress.cancel.is_set() {
        complete_error(state, binding, request, VfsError::Interrupted, ignored);
        return None;
    }
    let ignored = check_table_capacity(state, binding, request, ignored)?;
    Some(AdmittedCaller {
        binding,
        request,
        cancel: envelope.ingress.cancel,
        ignored,
        nonce: caller.nonce(),
        context,
        generation,
    })
}

fn admit_handle(
    state: &mut State,
    envelope: Envelope,
    handle: &HandleCap,
) -> Option<AdmittedHandle> {
    let binding = envelope.binding;
    let request = envelope.ingress.request;
    if !check_ingress(state, binding, request) {
        return None;
    }
    let checked = match state.ledger.check_handle_info(binding, handle) {
        Ok(checked) => checked,
        Err(error) => {
            complete_error(state, binding, request, error, IgnoredExtensions::default());
            return None;
        }
    };
    let ignored = check_extensions(state, binding, request, &envelope.extensions)?;
    if envelope.ingress.cancel.is_set() {
        complete_error(state, binding, request, VfsError::Interrupted, ignored);
        return None;
    }
    let ignored = check_table_capacity(state, binding, request, ignored)?;
    Some(AdmittedHandle {
        binding,
        request,
        cancel: envelope.ingress.cancel,
        ignored,
        handle: checked,
    })
}

/// Checks that `binding` is attached and `request` is not already open
/// (5.2, point 1).
fn check_ingress(state: &mut State, binding: BindingId, request: RequestId) -> bool {
    if !state.ledger.attached(binding) {
        return false;
    }
    if state
        .bindings
        .get(&binding)
        .is_some_and(|binding_state| binding_state.has_open(request))
    {
        state.ledger.fault(binding);
        return false;
    }
    true
}

/// Checks that the binding's request table has room (5.8, point 8),
/// returning `ignored` when admitted or completing with `Busy`.
fn check_table_capacity(
    state: &mut State,
    binding: BindingId,
    request: RequestId,
    ignored: IgnoredExtensions,
) -> Option<IgnoredExtensions> {
    let max_open = state.max_open_requests;
    let binding_state = state.bindings.get_mut(&binding)?;
    if binding_state.open_count() >= max_open {
        binding_state.record_busy();
        binding_state.push_completion(
            request,
            Completion {
                outcome: Err(VfsError::Busy),
                ignored_extensions: ignored,
            },
        );
        return None;
    }
    Some(ignored)
}

fn check_extensions(
    state: &mut State,
    binding: BindingId,
    request: RequestId,
    extensions: &Extensions,
) -> Option<IgnoredExtensions> {
    let ignored = IgnoredExtensions::new(extensions.ignored_tags(&[])).unwrap_or_default();
    if extensions.first_unknown_critical(&[]).is_some() {
        complete_error(state, binding, request, VfsError::NotSupported, ignored);
        return None;
    }
    Some(ignored)
}

fn enqueue_or_submit(
    state: &mut State,
    binding: BindingId,
    request: RequestId,
    entry: OpenRequest,
) {
    let holding = state
        .bindings
        .get_mut(&binding)
        .is_some_and(|binding_state| {
            binding_state.insert_open(request, entry);
            binding_state.holding
        });
    if !holding {
        let _ = submit_open(state, binding, request);
    }
}

fn complete_error(
    state: &mut State,
    binding: BindingId,
    request: RequestId,
    error: VfsError,
    ignored_extensions: IgnoredExtensions,
) {
    if let Some(binding_state) = state.bindings.get_mut(&binding) {
        binding_state.push_completion(
            request,
            Completion {
                outcome: Err(error),
                ignored_extensions,
            },
        );
    }
}

fn binding_holds(state: &State, binding: BindingId, node: NodeId) -> bool {
    state
        .bindings
        .get(&binding)
        .is_some_and(|held| held.holds(node))
}

fn binding_is_root(state: &State, binding: BindingId, node: NodeId) -> bool {
    state
        .bindings
        .get(&binding)
        .is_some_and(|held| held.is_root(node))
}

fn binding_has_lookup(
    state: &State,
    binding: BindingId,
    node: NodeId,
    context: ContextId,
    generation: CredentialGeneration,
) -> bool {
    state
        .bindings
        .get(&binding)
        .is_some_and(|held| held.has_lookup(node, context, generation))
}
