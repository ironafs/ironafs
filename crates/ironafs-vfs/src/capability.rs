// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Caller and handle capabilities (ADR 0004, C8 and C13; the contract
//! specification, 5.3): the only way an operation names who acts.
//!
//! A capability's fields are private to this crate, so a layer can neither
//! write one as a literal nor change one it was given; it gets them only
//! from the core. The core mints them through a [`Mint`] and records each
//! one. Refusing a capability it did not record for the request's binding
//! (C8, point 2; 5.3, point 3) is the core's run-time check: no type here
//! makes it. Which crates may name `Mint` is a rule that review holds; no
//! automated check enforces it (5.11, point 3).
//!
//! Each compile-fail example below differs from code that compiles only in
//! the property it shows, and names the error it is written to give. Stable
//! rustdoc checks that it fails to compile, not which error it gives.
//!
//! ```compile_fail,E0451
//! // A layer cannot write a caller capability as a literal: every field
//! // is given, with its own type, and each is private.
//! use ironafs_vfs::{BindingId, CallerCap, ContextId, CredentialGeneration};
//! let _ = CallerCap {
//!     binding: BindingId(1),
//!     context: ContextId(1),
//!     generation: CredentialGeneration(1),
//!     nonce: 0,
//! };
//! ```
//!
//! ```compile_fail,E0451
//! // Nor a handle capability.
//! use ironafs_vfs::{BindingId, HandleCap, HandleId};
//! let _ = HandleCap { binding: BindingId(1), handle: HandleId(1), nonce: 0 };
//! ```
//!
//! ```compile_fail,E0616
//! // It cannot move a capability it holds to another binding: the field
//! // is private, though the binding can be read.
//! fn rebind(cap: &mut ironafs_vfs::CallerCap) {
//!     cap.binding = ironafs_vfs::BindingId(2);
//! }
//! ```
//!
//! ```
//! // Reading the binding through its getter compiles.
//! fn binding(cap: &ironafs_vfs::CallerCap) -> ironafs_vfs::BindingId {
//!     cap.binding()
//! }
//! ```
//!
//! ```compile_fail,E0616
//! // Nor can it move a handle capability to another binding.
//! fn rebind(cap: &mut ironafs_vfs::HandleCap) {
//!     cap.binding = ironafs_vfs::BindingId(2);
//! }
//! ```
//!
//! ```
//! // Reading a handle capability's binding compiles too.
//! fn binding(cap: &ironafs_vfs::HandleCap) -> ironafs_vfs::BindingId {
//!     cap.binding()
//! }
//! ```
//!
//! Nor can a layer change any other field of a capability it holds.
//!
//! ```compile_fail,E0616
//! // A caller capability's context.
//! fn change(cap: &mut ironafs_vfs::CallerCap) {
//!     cap.context = ironafs_vfs::ContextId(2);
//! }
//! ```
//!
//! ```compile_fail,E0616
//! // Its credential generation.
//! fn change(cap: &mut ironafs_vfs::CallerCap) {
//!     cap.generation = ironafs_vfs::CredentialGeneration(2);
//! }
//! ```
//!
//! ```compile_fail,E0616
//! // Its nonce.
//! fn change(cap: &mut ironafs_vfs::CallerCap) {
//!     cap.nonce = 0;
//! }
//! ```
//!
//! ```compile_fail,E0616
//! // A handle capability's handle.
//! fn change(cap: &mut ironafs_vfs::HandleCap) {
//!     cap.handle = ironafs_vfs::HandleId(2);
//! }
//! ```
//!
//! ```compile_fail,E0616
//! // Its nonce.
//! fn change(cap: &mut ironafs_vfs::HandleCap) {
//!     cap.nonce = 0;
//! }
//! ```
//!
//! ```compile_fail,E0277
//! // A handle capability does not implement `Clone`.
//! fn keep(cap: &ironafs_vfs::HandleCap) -> ironafs_vfs::HandleCap {
//!     <ironafs_vfs::HandleCap as Clone>::clone(cap)
//! }
//! ```
//!
//! ```
//! // A caller capability does: the same call compiles.
//! fn keep(cap: &ironafs_vfs::CallerCap) -> ironafs_vfs::CallerCap {
//!     <ironafs_vfs::CallerCap as Clone>::clone(cap)
//! }
//! ```
//!
//! ```compile_fail,E0382
//! // Nor is it `Copy`: a handle capability taken by value is moved, so
//! // using it twice does not compile.
//! fn twice(cap: ironafs_vfs::HandleCap) -> (ironafs_vfs::HandleCap, ironafs_vfs::HandleCap) {
//!     (cap, cap)
//! }
//! ```
//!
//! ```compile_fail,E0308
//! // A handle capability is not a caller capability (C7, points 2 and 3).
//! fn caller_operation(_caller: &ironafs_vfs::CallerCap) {}
//! fn misuse(handle: &ironafs_vfs::HandleCap) {
//!     caller_operation(handle);
//! }
//! ```
//!
//! ```compile_fail,E0277
//! // There is no default caller capability to fall back on.
//! let _ = <ironafs_vfs::CallerCap as Default>::default();
//! ```
//!
//! ```compile_fail,E0277
//! // Nor a default handle capability.
//! let _ = <ironafs_vfs::HandleCap as Default>::default();
//! ```

use core::fmt;

#[cfg(test)]
mod tests;

/// A binding: one attachment of a layer to the core (a FUSE mount, an
/// FSKit volume, an SMB share). Binding operations act on it alone (C7,
/// point 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BindingId(pub u64);

/// A daemon-issued credential context id (C40, point 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ContextId(pub u64);

/// A credential context's generation (C40, point 7). The core refuses a
/// caller capability of a retired generation, and a handle whose generation
/// is neither current nor suspended (C14; the contract specification, 5.3,
/// point 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CredentialGeneration(pub u64);

/// An open handle's id in the core.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HandleId(pub u64);

/// The operating system's own statement of who a caller is, which a layer
/// presents for the core to mint a caller capability from (C8, point 1).
///
/// The values are untrusted input: the core decides what each means, and a
/// layer naming a caller here is not the core accepting it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Attestation {
    /// The uid in a FUSE request header.
    FuseUid {
        /// The uid.
        uid: u32,
    },
    /// The uid in FSKit's caller context.
    FskitUid {
        /// The uid.
        uid: u32,
    },
    /// An authenticated SMB session of the front end (L17, L18). The core
    /// accepts only one it authenticated for the binding and that has not
    /// ended (the contract specification, 5.3, point 1).
    SmbSession {
        /// The session id.
        session: u64,
    },
}

/// The one constructor of capabilities.
///
/// The core holds the daemon's mint; the composition creates it once and
/// gives it to the core. A crate that builds its own `Mint` can make values
/// of the capability types; the core must refuse every capability it did
/// not record itself (C8, point 2; the contract specification, 5.3,
/// point 3).
///
/// Only this crate, the composition (`ironafsd`), the core
/// (`ironafs-client`) and the test-only crates (`ironafs-sim`,
/// `ironafs-test-support`) name `Mint`, and none of them exposes a function
/// or a macro that returns one, or a capability built outside the core's
/// record (5.11, point 1). The type cannot enforce that, and no automated
/// check does: review holds the rule until the checks of 5.11, point 3,
/// exist.
///
/// It implements neither `Default`, `Clone` nor `Copy`: [`Mint::new`] is
/// its one constructor (the contract specification, 5.11, point 1).
///
/// ```
/// // The one way to get a mint, as the composition does.
/// let _mint = ironafs_vfs::Mint::new();
/// ```
///
/// ```compile_fail,E0423
/// // A mint cannot be written as a literal: its field is private.
/// let _ = ironafs_vfs::Mint(());
/// ```
///
/// ```compile_fail,E0277
/// // No default mint.
/// let _ = <ironafs_vfs::Mint as Default>::default();
/// ```
///
/// ```compile_fail,E0277
/// // No clone of a mint.
/// fn copy(mint: &ironafs_vfs::Mint) -> ironafs_vfs::Mint {
///     <ironafs_vfs::Mint as Clone>::clone(mint)
/// }
/// ```
///
/// ```compile_fail,E0382
/// // No implicit copy: a mint taken by value is moved.
/// fn twice(mint: ironafs_vfs::Mint) -> (ironafs_vfs::Mint, ironafs_vfs::Mint) {
///     (mint, mint)
/// }
/// ```
#[derive(Debug)]
pub struct Mint(());

impl Mint {
    /// A mint, for the composition to give the core.
    #[expect(
        clippy::new_without_default,
        reason = "a mint is made on purpose, never as a default"
    )]
    #[must_use]
    pub const fn new() -> Self {
        Self(())
    }

    /// Mints a caller capability for one binding and one credential context
    /// at one generation (C8, point 1). `nonce` is drawn by the core from
    /// its `Rng`, so a capability cannot be guessed from the others.
    #[must_use]
    pub const fn caller(
        &self,
        binding: BindingId,
        context: ContextId,
        generation: CredentialGeneration,
        nonce: u128,
    ) -> CallerCap {
        CallerCap {
            binding,
            context,
            generation,
            nonce,
        }
    }

    /// Mints the capability for a handle the core opened on `binding`
    /// (C13, point 1). The handle's own authority (context, generation,
    /// node, mode, rights at open, incarnation) stays in the core's table.
    #[must_use]
    pub const fn handle(&self, binding: BindingId, handle: HandleId, nonce: u128) -> HandleCap {
        HandleCap {
            binding,
            handle,
            nonce,
        }
    }
}

/// The authority of one caller on one binding (C8): what a caller
/// operation carries (C7, point 2).
///
/// Its accessors are for the core's lookup, for logging and for the layer's
/// own routing. The core takes no decision from a value a capability
/// reports about itself, only from its record (the contract specification,
/// 5.3, point 4).
#[derive(Clone)]
pub struct CallerCap {
    binding: BindingId,
    context: ContextId,
    generation: CredentialGeneration,
    nonce: u128,
}

impl CallerCap {
    /// The binding it was minted for.
    #[must_use]
    pub const fn binding(&self) -> BindingId {
        self.binding
    }

    /// The credential context it acts in.
    #[must_use]
    pub const fn context(&self) -> ContextId {
        self.context
    }

    /// The context's generation it was minted at.
    #[must_use]
    pub const fn generation(&self) -> CredentialGeneration {
        self.generation
    }

    /// The nonce the core checks it by.
    #[must_use]
    pub const fn nonce(&self) -> u128 {
        self.nonce
    }
}

impl fmt::Debug for CallerCap {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CallerCap")
            .field("binding", &self.binding)
            .field("context", &self.context)
            .field("generation", &self.generation)
            .finish_non_exhaustive()
    }
}

/// The authority of one open handle (C13): what a handle operation carries
/// (C7, point 3).
///
/// It is neither `Clone` nor `Copy`, so a binding operation that releases
/// it can take it by value, and the value given up is gone from the
/// layer. The type does not make it unique: whoever holds a [`Mint`] can
/// build an equal value from the accessors. That a released handle no
/// longer acts is the core's run-time check of liveness (C13, point 2).
///
/// Its accessors serve what [`CallerCap`]'s do.
pub struct HandleCap {
    binding: BindingId,
    handle: HandleId,
    nonce: u128,
}

impl HandleCap {
    /// The binding it was opened on.
    #[must_use]
    pub const fn binding(&self) -> BindingId {
        self.binding
    }

    /// The handle's id in the core.
    #[must_use]
    pub const fn handle(&self) -> HandleId {
        self.handle
    }

    /// The nonce the core checks it by.
    #[must_use]
    pub const fn nonce(&self) -> u128 {
        self.nonce
    }
}

impl fmt::Debug for HandleCap {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HandleCap")
            .field("binding", &self.binding)
            .field("handle", &self.handle)
            .finish_non_exhaustive()
    }
}
