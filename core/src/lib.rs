#![no_std]
#![cfg_attr(
    feature = "nightly",
    allow(incomplete_features),
    feature(
        allocator_ext,
        trivial_clone,
        const_trait_impl,
        specialization,
        doc_cfg,
        gca_min_const_items,
        gca_const_items,
    )
)]
#![warn(
    clippy::pedantic,
    clippy::cargo,
    clippy::correctness,
    clippy::perf,
    clippy::style,
    clippy::suspicious,
    clippy::as_pointer_underscore,
    clippy::as_ptr_cast_mut,
    clippy::assigning_clones,
    clippy::dbg_macro,
    clippy::debug_assert_with_mut_call,
    clippy::else_if_without_else,
    clippy::empty_drop,
    clippy::infinite_loop,
    missing_docs,
    rustdoc::missing_crate_level_docs
)]
#![deny(unconditional_recursion)]
#![expect(clippy::inline_always, clippy::module_name_repetitions, clippy::copy_iterator)]
//! A fast bump allocator that supports allocation scopes / checkpoints. Aka an arena for values of arbitrary types.
//!
//! This crate provides just the core bump allocation facilities. Its goal is to provide a stable and simple if inconvenient api.
//! For a rich api with helper methods for safe allocations, support for parallel allocation and `Box` and `Vec` interactions have a look at [bump-scope].
//!
//! # Overview
//!
//! - Implements `core`'s `Allocator` and takes an `Allocator`.
//! - Supports [scopes and checkpoints](#scopes-and-checkpoints).
//! - Very fast, see [benches].
//! - Provides configuration options to let you optimize the bump allocator for your application.
//!
//! # Scopes and Checkpoints
//!
//! You can create scopes to make allocations that live only for a part of its parent scope.
//! Entering and exiting scopes is virtually free. Allocating within a scope has no overhead.
//!
//! You can create a new scope with a [`begin_scope`] or [`mut_begin_scope`]:
//! ```
//! # extern crate alloc;
//! use alloc::alloc::Layout;
//! use bump_scope_core::BumpAllocator;
//! type Bump = bump_scope_core::Bump;
//!
//! let bump = Bump::new();
//!
//! {
//!     let bump = bump.begin_scope()?;
//!     let two = bump.raw_alloc_sized::<!, [u8; 2]>()?;
//!     # _ = two;
//!     assert_eq!(bump.allocated(), 2);
//!
//!     {
//!         let bump = bump.begin_scope()?;
//!         let three = bump.raw_alloc_sized::<!, [u8; 3]>();
//!         # _ = three;
//!         assert_eq!(bump.allocated(), 5);
//!     }
//!
//!     assert_eq!(bump.allocated(), 2);
//! }
//!
//! assert_eq!(bump.stats().allocated(), 0);
//! # Ok::<(), !>(())
//! ```
//! You can also use the unsafe [`checkpoint`] api
//! to reset the bump pointer to a previous position.
//! ```
//! # extern crate alloc;
//! # use alloc::alloc::{Global, Layout, AllocError};
//! # use bump_scope_core::BumpAllocator;
//! # type Bump = bump_scope_core::Bump;
//! #
//! let bump = Bump::new();
//! let checkpoint = bump.checkpoint();
//!
//! let three = bump.raw_alloc_sized::<!, [u8; 3]>()?;
//! assert_eq!(bump.allocated(), 3);
//! # _ = three;
//!
//! unsafe { bump.reset_to(checkpoint); }
//! assert_eq!(bump.allocated(), 0);
//! # Ok::<(), !>(())
//! ```
//!
//! # Feature Flags
//! <!-- feature documentation start -->
//! - **`alloc`** *(enabled by default)* — Makes use of [`alloc::alloc::handle_alloc_error`] when appropriate.
//! - **`panic-on-alloc`** — Adds api that will panic when allocations fail.
//!   Turn this feature off to avoid allocation errors causing panics.
//! - **`nightly`** — Enables nightly features. ***This feature is exempt from semver.***
//!   - Promises symbolic alignment to miri for bump allocations
//!   - Reduces the size of `Bump(Scope)` when the base allocator is `AllocatorClone + TriviallyClone`
//! <!-- feature documentation end -->
//!
//! [benches]: https://github.com/bluurryy/bump-scope/tree/main/benches
//! [`claim`]: BumpScope::claim
//! [`checkpoint`]: BumpScope::checkpoint
//! [`begin_scope`]: BumpScope::begin_scope
//! [`mut_begin_scope`]: BumpScope::mut_begin_scope
//! [bump-scope]: https://docs.rs/bump-scope

#[cfg(feature = "alloc")]
extern crate alloc;

mod allocator_impl;
mod base_allocator_storage;
mod bump;
mod bump_allocator;
mod bump_claim_guard;
mod bump_scope;
mod bump_scope_guard;
mod bumping;
mod checkpoint;
mod chunk_size;
mod chunk_size_config;
mod chunk_types;
mod const_default;
mod destructure;
mod error_mode;
mod global;
mod layout;
mod polyfill;
mod raw_bump;
mod util;

pub mod config;
pub mod stats;

pub use bump::Bump;
pub use bump_allocator::{BumpAllocator, BumpAllocatorScope, MutBumpAllocator, MutBumpAllocatorScope};
pub use bump_claim_guard::BumpClaimGuard;
pub use bump_scope::BumpScope;
pub use bump_scope_guard::BumpScopeGuard;
pub use checkpoint::Checkpoint;
pub use error_mode::ErrorMode;
