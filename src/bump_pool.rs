use std::{
    alloc::{AllocError, Allocator, Layout},
    mem::ManuallyDrop,
    ops::Deref,
    sync::{Mutex, MutexGuard, PoisonError},
    vec::Vec,
};

use alloc::alloc::Global;
use bump_scope_core::config::{BumpConfig, DEFAULT_BUMP_CONFIG};

use crate::{AsBumpScope as _, Bump, BumpAllocator, BumpScope, BumpScopeGuardMut};

/// A pool of bump allocators.
///
/// This type allows bump allocations in parallel, with the allocations' lifetimes tied to the pool.
///
/// # Examples
///
/// Using `BumpPool` with parallel iterators from [`rayon`](https://docs.rs/rayon):
/// ```
/// # println!("this is actually tested in tests/test-behavior/src/bump_pool_doc.rs");
/// # /*
/// use bump_scope::{BumpPool, BumpAllocator};
/// use rayon::prelude::{ParallelIterator, IntoParallelIterator};
/// # if cfg!(miri) { return } // rayon violates strict-provenance :(
///
/// let mut pool: BumpPool = BumpPool::new();
///
/// let strings: Vec<&str> = (0..1000)
///     .into_par_iter()
///     .map_init(|| pool.get(), |bump, i| {
///         // do some expensive work
///         bump.alloc_fmt(format_args!("{i}")).into_ref()
///     })
///     .collect();
///
/// dbg!(&strings);
///
/// pool.reset();
///
/// // memory of the strings is freed, trying to access `strings` will result in a lifetime error
/// // dbg!(&strings);
/// # */
/// ```
///
/// Using `BumpPool` with [`std::thread::scope`]:
/// ```
/// use bump_scope::{BumpPool, BumpAllocator};
///
/// let pool: BumpPool = BumpPool::new();
/// let (sender, receiver) = std::sync::mpsc::sync_channel(10);
///
/// std::thread::scope(|s| {
///     s.spawn(|| {
///         let bump = pool.get();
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
#[derive(Debug)]
pub struct BumpPool<const C: BumpConfig = DEFAULT_BUMP_CONFIG, A: Allocator = Global> {
    bumps: Mutex<Vec<Bump<C, A>>>,
    allocator: A,
}

impl<const C: BumpConfig, A: Allocator + Default> Default for BumpPool<C, A> {
    fn default() -> Self {
        Self {
            bumps: Mutex::default(),
            allocator: Default::default(),
        }
    }
}

impl<const C: BumpConfig, A: Allocator + Default> BumpPool<C, A> {
    /// Constructs a new `BumpPool`.
    #[inline]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl<const C: BumpConfig, A: Allocator> BumpPool<C, A> {
    /// Constructs a new `BumpPool` with the provided allocator.
    #[inline]
    #[must_use]
    pub const fn new_in(allocator: A) -> Self {
        Self {
            bumps: Mutex::new(Vec::new()),
            allocator,
        }
    }

    /// [`reset`](Bump::reset) all `Bump`s in this pool.
    pub fn reset(&mut self) {
        for bump in self.bumps() {
            bump.reset();
        }
    }

    /// [`reset_to_start`](Bump::reset_to_start) all `Bump`s in this pool.
    pub fn reset_to_start(&mut self) {
        for bump in self.bumps() {
            bump.reset_to_start();
        }
    }

    /// Returns the vector of `Bump`s.
    pub fn bumps(&mut self) -> &mut Vec<Bump<C, A>> {
        self.bumps.get_mut().unwrap_or_else(PoisonError::into_inner)
    }

    /// Returns the amount of allocated bytes.
    /// This includes padding and wasted space due to reallocations.
    pub fn allocated(&mut self) -> usize {
        self.bumps().iter().map(BumpAllocator::allocated).sum()
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Bump<C, A>>> {
        self.bumps.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<const C: BumpConfig, A: Allocator + Clone> BumpPool<C, A> {
    /// Borrows a bump allocator from the pool.
    /// With this `BumpPoolGuard` you can make allocations that live for as long as the pool lives.
    ///
    /// If this needs to create a new `Bump`, it will be constructed by calling <code>Bump::[new]\()</code>.
    ///
    /// [new]: Bump::new
    ///
    /// # Panics
    /// Panics if the allocation fails.
    #[inline]
    #[must_use]
    #[cfg(feature = "panic-on-alloc")]
    pub fn get(&self) -> BumpPoolGuard<'_, C, A> {
        let bump = match self.lock().pop() {
            Some(bump) => bump,
            None => Bump::new_in(self.allocator.clone()),
        };

        BumpPoolGuard {
            pool: self,
            bump: ManuallyDrop::new(bump),
        }
    }

    /// Borrows a bump allocator from the pool.
    /// With this `BumpPoolGuard` you can make allocations that live for as long as the pool lives.
    ///
    /// If this needs to create a new `Bump`, it will be constructed by calling <code>Bump::[try_new]\()</code>.
    ///
    /// [try_new]: Bump::try_new
    ///
    /// # Errors
    /// Errors if the allocation fails.
    #[inline]
    pub fn try_get(&self) -> Result<BumpPoolGuard<'_, C, A>, AllocError> {
        let bump = match self.lock().pop() {
            Some(bump) => bump,
            None => Bump::try_new_in(self.allocator.clone())?,
        };

        Ok(BumpPoolGuard {
            pool: self,
            bump: ManuallyDrop::new(bump),
        })
    }

    /// Borrows a bump allocator from the pool.
    /// With this `BumpPoolGuard` you can make allocations that live for as long as the pool lives.
    ///
    ///  If this needs to create a new `Bump`, it will be constructed by calling <code>Bump::[with_size]\(size)</code>.
    ///
    /// [with_size]: Bump::with_size
    ///
    /// # Panics
    /// Panics if the allocation fails.
    #[inline]
    #[must_use]
    #[cfg(feature = "panic-on-alloc")]
    pub fn get_with_size(&self, size: usize) -> BumpPoolGuard<'_, C, A> {
        let bump = match self.lock().pop() {
            Some(bump) => bump,
            None => Bump::with_size_in(size, self.allocator.clone()),
        };

        BumpPoolGuard {
            pool: self,
            bump: ManuallyDrop::new(bump),
        }
    }

    /// Borrows a bump allocator from the pool.
    /// With this `BumpPoolGuard` you can make allocations that live for as long as the pool lives.
    ///
    ///  If this needs to create a new `Bump`, it will be constructed by calling <code>Bump::[try_with_size]\(size)</code>.
    ///
    /// [try_with_size]: Bump::try_with_size
    ///
    /// # Errors
    /// Errors if the allocation fails.
    #[inline]
    pub fn try_get_with_size(&self, size: usize) -> Result<BumpPoolGuard<'_, C, A>, AllocError> {
        let bump = match self.lock().pop() {
            Some(bump) => bump,
            None => Bump::try_with_size_in(size, self.allocator.clone())?,
        };

        Ok(BumpPoolGuard {
            pool: self,
            bump: ManuallyDrop::new(bump),
        })
    }

    /// Borrows a bump allocator from the pool.
    /// With this `BumpPoolGuard` you can make allocations that live for as long as the pool lives.
    ///
    /// If this needs to create a new `Bump`, it will be constructed by calling <code>Bump::[with_capacity]\(layout)</code>.
    ///
    /// [with_capacity]: Bump::with_capacity
    ///
    /// # Panics
    /// Panics if the allocation fails.
    #[inline]
    #[must_use]
    #[cfg(feature = "panic-on-alloc")]
    pub fn get_with_capacity(&self, layout: Layout) -> BumpPoolGuard<'_, C, A> {
        let bump = match self.lock().pop() {
            Some(bump) => bump,
            None => Bump::with_capacity_in(layout, self.allocator.clone()),
        };

        BumpPoolGuard {
            pool: self,
            bump: ManuallyDrop::new(bump),
        }
    }

    /// Borrows a bump allocator from the pool.
    /// With this `BumpPoolGuard` you can make allocations that live for as long as the pool lives.
    ///
    ///  If this needs to create a new `Bump`, it will be constructed by calling <code>Bump::[try_with_capacity]\(layout)</code>.
    ///
    /// [try_with_capacity]: Bump::try_with_capacity
    ///
    /// # Errors
    /// Errors if the allocation fails.
    #[inline]
    pub fn try_get_with_capacity(&self, layout: Layout) -> Result<BumpPoolGuard<'_, C, A>, AllocError> {
        let bump = match self.lock().pop() {
            Some(bump) => bump,
            None => Bump::try_with_capacity_in(layout, self.allocator.clone())?,
        };

        Ok(BumpPoolGuard {
            pool: self,
            bump: ManuallyDrop::new(bump),
        })
    }
}

/// This is a wrapper around [`Bump`] that mutably derefs to a [`BumpScope`] and returns its [`Bump`] back to the [`BumpPool`] on drop.
#[derive(Debug)]
pub struct BumpPoolGuard<'a, const C: BumpConfig = DEFAULT_BUMP_CONFIG, A: Allocator = Global> {
    bump: ManuallyDrop<Bump<C, A>>,
    pool: &'a BumpPool<C, A>,
}

impl<'a, const C: BumpConfig, A: Allocator> BumpPoolGuard<'a, C, A> {
    /// The [`BumpPool`], this [`BumpPoolGuard`] was created from.
    pub fn pool(&self) -> &'a BumpPool<C, A> {
        self.pool
    }
}

impl<'a, const C: BumpConfig, A: Allocator> Deref for BumpPoolGuard<'a, C, A> {
    type Target = BumpScope<'a, C, A>;

    #[inline(always)]
    fn deref(&self) -> &Self::Target {
        let scope = self.bump.as_bump_scope();

        // SAFETY: We return allocations for the lifetime of the pool reference
        // instead of `bump`s own lifetime. This is fine because `BumpPool` and
        // `BumpPoolGuard` don't expose any api to invalidate an allocation for
        // lifetime `'a`.
        //
        // - `BumpPool::reset` requires a mutable reference, and since allocations
        //   immutably borrow the pool, the compiler doesn't allow you to `reset`
        //   before all allocations are gone.
        //
        // - `mem::forget(bump_pool_guard)` will not return the `Bump` to its pool,
        //   however the `Bump` won't be dropped either, so its allocations will
        //   live for `'static` which is compatible with `'a`.
        unsafe { scope.ref_change_alloc_lifetime() }
    }
}

impl<const C: BumpConfig, A: Allocator> Drop for BumpPoolGuard<'_, C, A> {
    fn drop(&mut self) {
        let bump = unsafe { ManuallyDrop::take(&mut self.bump) };
        self.pool.lock().push(bump);
    }
}

impl<const C: BumpConfig, A: Allocator> BumpPoolGuard<'_, C, A> {
    /// See [`BumpScope::scoped`].
    #[inline(always)]
    #[cfg(feature = "panic-on-alloc")]
    pub fn scoped<R>(&mut self, f: impl FnOnce(BumpScope<C, A>) -> R) -> R {
        self.bump.scoped(f)
    }

    /// See [`BumpScope::try_scoped`].
    #[inline(always)]
    #[expect(clippy::missing_errors_doc, reason = "forwarding")]
    pub fn try_scoped<R>(&mut self, f: impl FnOnce(BumpScope<C, A>) -> R) -> Result<R, AllocError> {
        self.bump.try_scoped(f)
    }

    /// See [`BumpScope::mut_begin_scope`].
    #[inline(always)]
    #[cfg(feature = "panic-on-alloc")]
    pub fn mut_begin_scope(&mut self) -> BumpScopeGuardMut<'_, C, A> {
        self.bump.mut_begin_scope()
    }

    /// See [`BumpScope::try_mut_begin_scope`].
    #[inline(always)]
    #[expect(clippy::missing_errors_doc, reason = "forwarding")]
    pub fn try_mut_begin_scope(&mut self) -> Result<BumpScopeGuardMut<'_, C, A>, AllocError> {
        self.bump.try_mut_begin_scope()
    }
}
