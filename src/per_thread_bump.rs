use core::fmt;
use std::alloc::Allocator;

use alloc::alloc::Global;
use thread_local::ThreadLocal;

use crate::{
    Bump,
    config::{BumpConfig, DEFAULT_BUMP_CONFIG},
    doc,
};

/// A bump allocator per thread.
///
/// This type allows bump allocations in parallel, with the allocations' lifetimes tied to the `PerThreadBump`.
///
/// # Examples
///
/// Using `PerThreadBump` with parallel iterators from [`rayon`](https://docs.rs/rayon):
/// ```
/// # println!("this is actually tested in tests/test-behavior/src/per_thread_bump_doc.rs");
/// # /*
/// use bump_scope::PerThreadBump;
/// use rayon::prelude::{IntoParallelIterator, ParallelIterator};
///
/// let mut bumps: PerThreadBump = PerThreadBump::new();
///
/// let strings: Vec<&str> = (0..1000)
///     .into_par_iter()
///     .map_init(
///         || bumps.get(),
///         |bump, i| {
///             // do some expensive work
///             bump.alloc_fmt(format_args!("{i}")).into_ref()
///         },
///     )
///     .collect();
///
/// dbg!(&strings);
///
/// bumps.reset();
///
/// // memory of the strings is freed, trying to access `strings` will result in a lifetime error
/// // dbg!(&strings);
/// # */
/// ```
///
/// Using `PerThreadBump` with [`std::thread::scope`]:
/// ```
/// use bump_scope::PerThreadBump;
///
/// let bumps: PerThreadBump = PerThreadBump::new();
/// let (sender, receiver) = std::sync::mpsc::sync_channel(10);
///
/// std::thread::scope(|s| {
///     s.spawn(|| {
///         let bump = bumps.get();
///         let string = bump.alloc_str("Hello").into_ref();
///         sender.send(string).unwrap();
///         drop(sender);
///     });
///
///     s.spawn(|| {
///         for string in receiver {
///             assert_eq!(string, "Hello");
///         }
///     });
/// });
/// ```
///
#[doc(alias = "Herd")]
#[derive(Default)]
pub struct PerThreadBump<const C: BumpConfig = DEFAULT_BUMP_CONFIG, A: Allocator + Send + Sync = Global> {
    storage: ThreadLocal<BumpOwner<C, A>>,
    allocator: A,
}

/// While `Bump` itself isn't `Send`, when it is the `Owner` variant, sending it to another thread
/// can not cause Undefined Behavior. When such an `Owner` is sent, it is the only one with access to the chunk list and nothing references
/// the `Bump` instance itself. So it is sound to implement `Send` for this type.
struct BumpOwner<const C: BumpConfig, A: Allocator>(Bump<'static, C, A>);

/// SAFETY: see type docs
unsafe impl<const C: BumpConfig, A: Allocator> Send for BumpOwner<C, A> {}

impl<const C: BumpConfig, A: Allocator + Send + Sync + fmt::Debug> fmt::Debug for PerThreadBump<C, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PerThreadBump")
            .field("allocator", &self.allocator)
            .finish_non_exhaustive()
    }
}

impl<const C: BumpConfig, A: Allocator + Send + Sync> PerThreadBump<C, A> {
    cfg_select! {
        feature = "nightly" => {
            doc::doc_per_thread_bump_new! {
                #[must_use]
                pub const fn new() -> Self
                where
                    A: [const] Default,
                {
                    PerThreadBump::new_in(A::default())
                }
            }
        }
        _ => {
            doc::doc_per_thread_bump_new! {
                #[must_use]
                pub fn new() -> Self
                where
                    A: Default,
                {
                    PerThreadBump::new_in(A::default())
                }
            }
        }
    }

    /// Constructs a new `PerThreadBump` with the provided allocator.
    #[inline]
    #[must_use]
    pub const fn new_in(allocator: A) -> Self {
        Self {
            storage: ThreadLocal::new(),
            allocator,
        }
    }

    /// Returns the `Bump` for this thread.
    #[inline]
    #[must_use]
    #[cfg_attr(not(feature = "nightly"), expect(private_bounds))]
    pub fn get(&self) -> &Bump<'_, C, A>
    where
        A: AllocatorClone,
    {
        &self.storage.get_or(|| BumpOwner(Bump::new_in(self.allocator.clone()))).0
    }

    /// Calls [`reset`](Bump::reset) on all `Bump`s.
    pub fn reset(&mut self) {
        for bump in &mut self.storage {
            bump.0.reset();
        }
    }

    /// Calls [`reset_to_start`](Bump::reset_to_start) on all `Bump`s.
    pub fn reset_to_start(&mut self) {
        for bump in &mut self.storage {
            bump.0.reset_to_start();
        }
    }

    /// Drops all `Bump`s.
    pub fn clear(&mut self) {
        self.storage.clear();
    }

    /// Returns an iterator over the `Bump`s.
    pub fn iter(&mut self) -> impl Iterator<Item = &Bump<'static, C, A>> {
        self.storage.iter_mut().map(|b| &b.0)
    }

    /// Returns an iterator over the `Bump`s.
    #[deprecated(note = "can cause UB when a `Bump` is swapped out", since = "3.0.5")]
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut Bump<'static, C, A>> {
        self.storage.iter_mut().map(|b| &mut b.0)
    }

    /// Returns the sum of [`allocated`].
    ///
    /// [`allocated`]: Bump::allocated
    pub fn allocated(&mut self) -> usize {
        self.iter().map(Bump::allocated).sum()
    }
}

cfg_select! {
    feature = "nightly" => {
        use core::alloc::AllocatorClone;
    }
    _ => {
        // This module is only enabled with the `std` feature,
        // so we don't need to feature gate for `Global` and `System`.

        use std::alloc::System;

        #[diagnostic::on_unimplemented(
            message = "`PerThreadBump::get` can only be called when the base allocator is `Global` or `System`",
            label = "custom base allocator type not supported on stable",
            note = "You can make this work by enabling the \"nightly\" feature and implementing `AllocatorClone` for the base allocator"
        )]
        trait AllocatorClone: Allocator + Clone {}
        impl AllocatorClone for Global {}
        impl AllocatorClone for System {}
    }
}
