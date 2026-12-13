#![no_std]
#![cfg_attr(
    feature = "nightly",
    allow(
        clippy::incompatible_msrv,
        incomplete_features, // for specialization
        invalid_doc_attributes, // false positive for doc_notable_trait
    ),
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
#![cfg_attr(all(feature = "nightly", feature = "alloc"), feature(clone_to_uninit, ptr_metadata))]
#![cfg_attr(
    all(feature = "nightly", feature = "alloc", feature = "panic-on-alloc"),
    feature(vec_repeat)
)]
#![cfg_attr(all(feature = "nightly", doctest), feature(offset_of_enum))]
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
#![doc(test(
    attr(deny(dead_code, unused_imports, deprecated)),
    attr(allow(unused_features)),
    attr(cfg_attr(feature = "nightly", feature(allocator_ext, btreemap_alloc))),
))]
//! <!-- crate documentation intro start -->
//! A fast bump allocator that supports allocation scopes / checkpoints. Aka an arena for values of arbitrary types.
//! <!-- crate documentation intro end -->
//!
//! **[Changelog][CHANGELOG] -**
//! **[Crates.io](https://crates.io/crates/bump-scope) -**
//! **[Repository](https://github.com/bluurryy/bump-scope)**
//!
//! <!-- crate documentation rest start -->
//! # What is bump allocation?
//! A bump allocator owns a big chunk of memory. It has a pointer that starts at one end of that chunk.
//! When an allocation is made that pointer gets aligned and bumped towards the other end of the chunk.
//! When its chunk is full, this allocator allocates another chunk with twice the size.
//!
//! This makes allocations very fast. The drawback is that you can't reclaim memory like you do with a more general allocator.
//! Memory for the most recent allocation *can* be reclaimed. You can also use [scopes, checkpoints](#scopes-and-checkpoints) and [`reset`](Bump::reset) to reclaim memory.
//!
//! A bump allocator is great for *phase-oriented allocations* where you allocate objects in a loop and free them at the end of every iteration.
//! ```
//! use bump_scope_core::Bump;
//! let mut bump: Bump = Bump::new();
//! # let mut first = true;
//!
//! loop {
//!     # if !first { break }; first = false;
//!     // use bump ...
//!     bump.reset();
//! }
//! ```
//! The fact that the bump allocator allocates ever larger chunks and [`reset`](Bump::reset) only keeps around the largest one means that after a few iterations, every bump allocation
//! will be done on the same chunk and no more chunks need to be allocated.
//!
//! The introduction of scopes makes this bump allocator also great for temporary allocations and stack-like usage.
//!
//! # Overview
//!
//! - Implements `core`'s `Allocator` and takes an `Allocator`.
//! - Supports [scopes and checkpoints](#scopes-and-checkpoints).
//! - Has helper methods for safely allocating values, slices, strings, collecting iterators, formatting, etc.
//! - Very fast, see [benches].
//! - Provides configuration options to let you optimize the bump allocator for your application.
//! - Supports parallel bump allocation with [`BumpPool`].
//!
//! # Scopes and Checkpoints
//!
//! You can create scopes to make allocations that live only for a part of its parent scope.
//! Entering and exiting scopes is virtually free. Allocating within a scope has no overhead.
//!
//! You can create a new scope with a [`begin_scope`] or [`mut_begin_scope`]:
//! ```
//! type Bump = bump_scope_core::Bump;
//!
//! let bump = Bump::new();
//!
//! {
//!     let bump = bump.begin_scope();
//!     let hello = bump.alloc_str("hello").into_ref();
//!     assert_eq!(bump.allocated(), 5);
//!
//!     {
//!         let bump = bump.begin_scope();
//!         let world = bump.alloc_str("world").into_ref();
//!
//!         println!("{hello} and {world} are both live");
//!         assert_eq!(bump.allocated(), 10);
//!     }
//!
//!     println!("{hello} is still live");
//!     assert_eq!(bump.allocated(), 5);
//! }
//!
//! assert_eq!(bump.allocated(), 0);
//! ```
//! You can also use the unsafe [`checkpoint`] api
//! to reset the bump pointer to a previous position.
//! ```
//! type Bump = bump_scope_core::Bump;
//!
//! let bump = Bump::new();
//! let checkpoint = bump.checkpoint();
//!
//! {
//!     let hello = bump.alloc_str("hello");
//!     assert_eq!(bump.allocated(), 5);
//!     # _ = hello;
//! }
//!
//! unsafe { bump.reset_to(checkpoint); }
//! assert_eq!(bump.allocated(), 0);
//! ```
//!
//! # Feature Flags
//! <!-- feature documentation start -->
//! - **`std`** *(enabled by default)* — Adds `BumpPool` and implementations of `std::io` traits.
//! - **`alloc`** *(enabled by default)* — Makes use of [`alloc::alloc::handle_alloc_error`] when appropriate.
//! - **`panic-on-alloc`** *(enabled by default)* — Adds api that will panic when allocations fail.
//!   Turn this feature off to avoid allocation errors causing panics.
//! - **`bytemuck`** — Adds `bytemuck` module with
//!   <code>[BumpAllocatorExt](bytemuck::BumpAllocatorExt)::[alloc_zeroed](bytemuck::BumpAllocatorExt::alloc_zeroed)([_slice](bytemuck::BumpAllocatorExt::alloc_zeroed_slice))</code>
//!   and <code>[box_zero_init](bytemuck::box_zero_init)([_slice](bytemuck::box_zero_init_slice))</code>.
//! - **`zerocopy-08`** — Adds `zerocopy_08` module with
//!   <code>[BumpAllocatorExt](zerocopy_08::BumpAllocatorExt)::[alloc_zeroed](zerocopy_08::BumpAllocatorExt::alloc_zeroed)([_slice](zerocopy_08::BumpAllocatorExt::alloc_zeroed_slice))</code>
//!   and <code>[box_zero_init](zerocopy_08::box_zero_init)([_slice](zerocopy_08::box_zero_init_slice))</code>.
//! - **`nightly`** — Enables nightly features. ***This feature is exempt from semver.***
//!   - Adds `Take(OwnedSlice)` implementations for `vec::IntoIter` and `vec::Drain` of any allocator.
//!   - Uses std's `vec::from_elem_in` instead of our polyfill for the `vec!` macro
//!   - Implements `AllocatorNightly` for our bump allocators
//!   - Adds `BumpAllocator::alloc_clone`
//!   - Promises symbolic alignment to miri for bump allocations
//!   - Reduces the size of `Bump(Scope)` when the base allocator is `AllocatorClone + TriviallyClone`
//! <!-- feature documentation end -->
//!
//! # MSRV policy
//! Increasing the minimum supported rust version is not considered a breaking change.
//! It can happen in any release.
//! The MSRV is currently **<!--msrv start-->1.100.0<!--msrv end-->**.
//!
//! # Alternatives
//! Check out the [Arenas] post by jdonszelmann.
//!
//! [benches]: https://github.com/bluurryy/bump-scope/tree/main/benches
//! [`Allocator`]: core::alloc::Allocator
//! [`claim`]: BumpScope::claim
//! [`checkpoint`]: BumpScope::checkpoint
//! [`begin_scope`]: BumpScope::begin_scope
//! [`mut_begin_scope`]: BumpScope::mut_begin_scope
//! [Arenas]: https://donsz.nl/blog/arenas
//! [bump-scope]: https://docs.rs/bump-scope
//! <!-- crate documentation rest end -->

#[cfg(feature = "std")]
extern crate std;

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
mod destructure;
mod error_mode;
mod global;
mod layout;
mod macros;
mod no_drop;
mod polyfill;
mod raw_bump;
mod unmanaged;
mod util;

#[cfg(feature = "alloc")]
mod bump_allocation;

#[cfg(feature = "alloc")]
mod containers;

#[cfg(feature = "alloc")]
mod const_default;

#[cfg(feature = "std")]
mod bump_pool;

#[cfg(feature = "alloc")]
pub mod extra;

/// This is not part of the public api. This module is semver-exempt!
#[doc(hidden)]
pub mod private;

#[cfg(feature = "alloc")]
#[cfg(any(feature = "bytemuck", feature = "zerocopy-08"))]
mod bytemuck_and_zerocopy;

pub mod config;
pub mod stats;

pub use bump::Bump;
pub use bump_allocator::{
    BumpAllocator, BumpAllocatorOrUnmanaged, BumpAllocatorScope, BumpAllocatorScopeOrUnmanaged, MutBumpAllocator,
    MutBumpAllocatorScope,
};
pub use bump_claim_guard::BumpClaimGuard;
pub use bump_scope::BumpScope;
pub use bump_scope_guard::BumpScopeGuard;
pub use checkpoint::Checkpoint;
pub use error_mode::ErrorMode;
pub use no_drop::NoDrop;
pub use unmanaged::Unmanaged;

#[cfg(feature = "alloc")]
pub use bump_allocation::{BoxU, BumpAllocation, VecU};

#[cfg(feature = "alloc")]
#[cfg(feature = "bytemuck")]
// manually set because otherwise it would additionally mention `bytemuck or zerocopy-08`
#[cfg_attr(feature = "nightly", doc(cfg(all(feature = "bytemuck", feature = "alloc"))))]
pub use bytemuck_and_zerocopy::bytemuck;

#[cfg(feature = "alloc")]
#[cfg(feature = "zerocopy-08")]
// manually set because otherwise it would additionally mention `bytemuck or zerocopy-08`
#[cfg_attr(feature = "nightly", doc(cfg(all(feature = "zerocopy-08", feature = "alloc"))))]
pub use bytemuck_and_zerocopy::zerocopy_08;

#[cfg(feature = "std")]
pub use bump_pool::{BumpPool, BumpPoolGuard};

/// The changelog.
///
#[doc = include_str!("../../CHANGELOG.md")]
#[expect(non_snake_case)]
pub mod CHANGELOG {}
