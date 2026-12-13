use core::ptr::NonNull;
use std::{
    alloc::{AllocError, Allocator, Layout},
    mem::ManuallyDrop,
    ops::Deref,
    sync::{Mutex, MutexGuard, PoisonError},
    vec::Vec,
};

use alloc::alloc::Global;

use crate::{
    Bump, BumpAllocator, BumpScope,
    config::{BumpConfig, DEFAULT_BUMP_CONFIG},
    raw_bump::RawBump,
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
/// use bump_scope_core::{BumpPool, BumpAllocator};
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
/// use bump_scope_core::BumpPool;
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
    fn pop_or(&self, f: impl FnOnce(A) -> Bump<C, A>) -> BumpPoolGuard<'_, C, A> {
        BumpPoolGuard {
            pool: self,
            bump: ManuallyDrop::new(match self.lock().pop() {
                Some(bump) => bump,
                None => f(self.allocator.clone()),
            }),
        }
    }

    fn pop_or_try(
        &self,
        f: impl FnOnce(A) -> Result<Bump<C, A>, AllocError>,
    ) -> Result<BumpPoolGuard<'_, C, A>, AllocError> {
        Ok(BumpPoolGuard {
            pool: self,
            bump: ManuallyDrop::new(match self.lock().pop() {
                Some(bump) => bump,
                None => f(self.allocator.clone())?,
            }),
        })
    }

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
        self.pop_or(Bump::new_in)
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
        self.pop_or_try(Bump::try_new_in)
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
        self.pop_or(|a| Bump::with_size_in(size, a))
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
        self.pop_or_try(|a| Bump::try_with_size_in(size, a))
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
        self.pop_or(|a| Bump::with_capacity_in(layout, a))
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
        self.pop_or_try(|a| Bump::try_with_capacity_in(layout, a))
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

    #[inline(always)]
    pub(crate) fn raw(&self) -> &RawBump<C, A> {
        self.bump.raw()
    }

    #[inline(always)]
    pub(crate) fn raw_mut(&mut self) -> &mut RawBump<C, A> {
        self.bump.raw_mut()
    }
}

impl<'a, const C: BumpConfig, A: Allocator> Deref for BumpPoolGuard<'a, C, A> {
    type Target = BumpScope<'a, C, A>;

    #[inline(always)]
    fn deref(&self) -> &Self::Target {
        let scope = self.bump.as_scope();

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
        unsafe { scope.ref_change_lifetime() }
    }
}

impl<const C: BumpConfig, A: Allocator> Drop for BumpPoolGuard<'_, C, A> {
    fn drop(&mut self) {
        let bump = unsafe { ManuallyDrop::take(&mut self.bump) };
        self.pool.lock().push(bump);
    }
}

unsafe impl<const C: BumpConfig, A: Allocator> Allocator for BumpPoolGuard<'_, C, A> {
    #[inline(always)]
    fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        self.bump.allocate(layout)
    }

    #[inline(always)]
    unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
        unsafe { self.bump.deallocate(ptr, layout) };
    }

    #[inline(always)]
    fn allocate_zeroed(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        self.bump.allocate_zeroed(layout)
    }

    #[inline(always)]
    unsafe fn grow(&self, ptr: NonNull<u8>, old_layout: Layout, new_layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        unsafe { self.bump.grow(ptr, old_layout, new_layout) }
    }

    #[inline(always)]
    unsafe fn grow_zeroed(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        unsafe { self.bump.grow_zeroed(ptr, old_layout, new_layout) }
    }

    #[inline(always)]
    unsafe fn shrink(&self, ptr: NonNull<u8>, old_layout: Layout, new_layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        unsafe { self.bump.shrink(ptr, old_layout, new_layout) }
    }
}

crate::bump_allocator::impl_traits! {
    impl<const C: BumpConfig, A: Allocator> BumpPoolGuard<'_, C, A>;
    impl<'a, const C: BumpConfig, A: Allocator> BumpPoolGuard<'a, C, A>;
}
