use std::{
    alloc::Allocator,
    mem::ManuallyDrop,
    sync::{Mutex, MutexGuard, PoisonError},
    vec::Vec,
};

use alloc::{alloc::Global, boxed::Box};

use crate::{
    Bump,
    config::{BumpConfig, DEFAULT_BUMP_CONFIG},
};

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
/// use bump_scope::BumpPool;
///
/// let pool: BumpPool = BumpPool::new();
/// let (sender, receiver) = std::sync::mpsc::sync_channel(10);
///
/// std::thread::scope(|s| {
///     s.spawn(|| {
///         let guard = pool.get();
///         let bump = guard.get();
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
pub struct BumpPool<const C: BumpConfig = DEFAULT_BUMP_CONFIG, A: Allocator + 'static = Global> {
    bumps: Mutex<Vec<Box<Bump<'static, C, A>>>>, // the latter 'static is actually self referential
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
        for bump in self.bumps.get_mut().unwrap_or_else(PoisonError::into_inner).iter_mut() {
            bump.reset();
        }
    }

    /// [`reset_to_start`](Bump::reset_to_start) all `Bump`s in this pool.
    pub fn reset_to_start(&mut self) {
        for bump in self.bumps.get_mut().unwrap_or_else(PoisonError::into_inner).iter_mut() {
            bump.reset_to_start();
        }
    }

    /// Returns the vector of `Bump`s.
    pub fn bumps(&mut self) -> impl Iterator<Item = &mut Bump<'static, C, A>> {
        self.bumps
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner)
            .iter_mut()
            .map(|b| &mut **b)
    }

    /// Returns the amount of allocated bytes.
    /// This includes padding and wasted space due to reallocations.
    pub fn allocated(&mut self) -> usize {
        self.bumps().map(|b| b.allocated()).sum()
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Box<Bump<'static, C, A>>>> {
        self.bumps.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<const C: BumpConfig, A: Allocator + Clone> BumpPool<C, A> {
    /// Borrows a bump allocator from the pool.
    /// With this `BumpPoolGuard` you can make allocations that live for as long as the pool lives.
    #[inline]
    #[must_use]
    #[cfg(feature = "panic-on-alloc")]
    pub fn get(&self) -> BumpPoolGuard<'_, C, A> {
        BumpPoolGuard {
            pool: self,
            bump: ManuallyDrop::new(match self.lock().pop() {
                Some(bump) => bump,
                None => Box::new(Bump::new_in(self.allocator.clone())),
            }),
        }
    }
}

/// This is a wrapper around [`Bump`] that derefs to it and returns its [`Bump`] back to the [`BumpPool`] on drop.
#[derive(Debug)]
pub struct BumpPoolGuard<'pool, const C: BumpConfig = DEFAULT_BUMP_CONFIG, A: Allocator + 'static = Global> {
    bump: ManuallyDrop<Box<Bump<'static, C, A>>>,
    pool: &'pool BumpPool<C, A>,
}

impl<'a, const C: BumpConfig, A: Allocator> BumpPoolGuard<'a, C, A> {
    /// The [`BumpPool`], this [`BumpPoolGuard`] was created from.
    #[must_use]
    pub fn pool(&self) -> &'a BumpPool<C, A> {
        self.pool
    }

    /// TODO
    #[must_use]
    pub fn get(&self) -> &'a Bump<'static, C, A> {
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
        //   however the `Bump` won't be dropped either, so the bump itself along
        //   with its allocations will live for `'static` which is compatible with `'a`.
        unsafe { &*Box::as_ptr(&self.bump) }
    }
}

impl<const C: BumpConfig, A: Allocator> Drop for BumpPoolGuard<'_, C, A> {
    fn drop(&mut self) {
        let bump = unsafe { ManuallyDrop::take(&mut self.bump) };
        self.pool.lock().push(bump);
    }
}
