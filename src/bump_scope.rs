use core::{
    alloc::{AllocError, Allocator, Layout},
    fmt,
    panic::{RefUnwindSafe, UnwindSafe},
    ptr::NonNull,
};

#[cfg(feature = "nightly")]
use alloc::alloc::AllocatorNightly;
use alloc::alloc::Global;

use bump_scope_core::{
    BumpAllocator as CoreBumpAllocator, BumpScope as CoreBumpScope,
    config::{BumpConfig, DEFAULT_BUMP_CONFIG},
    stats::Stats,
};

use crate::{
    BumpAllocator, BumpAllocatorScope, BumpClaimGuard, BumpScopeGuard, BumpScopeGuardMut, MutBumpAllocator, NoDrop,
    traits::BumpAllocatorPrivate,
    util::{transmute_mut, transmute_ref, transmute_value},
};

#[cfg(feature = "panic-on-alloc")]
use crate::error_mode::panic_on_error;

/// A bump allocation scope.
///
/// A `BumpScope`'s allocations are live for `'a`, which is the lifetime of its associated `BumpScopeGuardMut` or `scoped` closure.
///
/// This type is provided as a parameter to the closure of [`scoped`], or created
/// by [`BumpScopeGuardMut::scope_by_value`]. A [`Bump`] can also be turned into a `BumpScope` using
/// [`as_bump_scope`].
///
/// [`scoped`]: crate::BumpScope::scoped
/// [`BumpScopeGuardMut::scope_by_value`]: crate::BumpScopeGuardMut::scope_by_value
/// [`Bump`]: crate::Bump
/// [`as_bump_scope`]: crate::AsBumpScope::as_bump_scope
/// [`reset`]: crate::Bump::reset
#[repr(transparent)]
pub struct BumpScope<'a, const C: BumpConfig = DEFAULT_BUMP_CONFIG, A: Allocator = Global> {
    core: CoreBumpScope<'a, C, A>,
}

impl<const C: BumpConfig, A: Allocator + UnwindSafe + RefUnwindSafe> UnwindSafe for BumpScope<'_, C, A> {}
impl<const C: BumpConfig, A: Allocator + RefUnwindSafe> RefUnwindSafe for BumpScope<'_, C, A> {}

impl<const C: BumpConfig, A: Allocator> fmt::Debug for BumpScope<'_, C, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.core.fmt(f)
    }
}

impl<'a, const C: BumpConfig, A: Allocator> From<CoreBumpScope<'a, C, A>> for BumpScope<'a, C, A> {
    fn from(core: CoreBumpScope<'a, C, A>) -> Self {
        Self { core }
    }
}

impl<'b, 'a, const C: BumpConfig, A: Allocator> From<&'b CoreBumpScope<'a, C, A>> for &'b BumpScope<'a, C, A> {
    fn from(core: &'b CoreBumpScope<'a, C, A>) -> Self {
        // SAFETY: we are repr(transparent) and have the same invariants
        unsafe { transmute_ref(core) }
    }
}

impl<'b, 'a, const C: BumpConfig, A: Allocator> From<&'b mut CoreBumpScope<'a, C, A>> for &'b mut BumpScope<'a, C, A> {
    fn from(core: &'b mut CoreBumpScope<'a, C, A>) -> Self {
        // SAFETY: we are repr(transparent) and have the same invariants
        unsafe { transmute_mut(core) }
    }
}

impl<'a, const C: BumpConfig, A: Allocator> AsRef<CoreBumpScope<'a, C, A>> for BumpScope<'a, C, A> {
    fn as_ref(&self) -> &CoreBumpScope<'a, C, A> {
        &self.core
    }
}

impl<'a, const C: BumpConfig, A: Allocator> AsMut<CoreBumpScope<'a, C, A>> for BumpScope<'a, C, A> {
    fn as_mut(&mut self) -> &mut CoreBumpScope<'a, C, A> {
        &mut self.core
    }
}

/// # Private methods
impl<const C: BumpConfig, A: Allocator> BumpScope<'_, C, A> {
    #[cfg(feature = "std")]
    pub(crate) unsafe fn ref_change_alloc_lifetime<'new_a>(&self) -> &BumpScope<'new_a, C, A> {
        unsafe { transmute_ref(self) }
    }

    pub(crate) unsafe fn mut_change_alloc_lifetime<'new_a>(&mut self) -> &mut BumpScope<'new_a, C, A> {
        unsafe { transmute_mut(self) }
    }
}

/// # Create a child scope.
impl<const C: BumpConfig, A: Allocator> BumpScope<'_, C, A> {
    /// Calls `f` with a new child scope.
    ///
    /// # Panics
    /// Panics if the allocation fails.
    ///
    /// # Examples
    /// ```
    /// use bump_scope::{Bump, BumpAllocator};
    /// let mut bump: Bump = Bump::new();
    ///
    /// bump.scoped(|bump| {
    ///     bump.alloc_str("Hello, world!").into_ref();
    ///     assert_eq!(bump.allocated(), 13);
    /// });
    ///
    /// assert_eq!(bump.allocated(), 0);
    /// ```
    ///
    /// [claimed]: crate::BumpScope::claim
    #[inline(always)]
    #[cfg(feature = "panic-on-alloc")]
    pub fn scoped<R>(&mut self, f: impl FnOnce(BumpScope<'_, C, A>) -> R) -> R {
        let mut guard = self.mut_begin_scope();
        f(guard.scope_by_value())
    }

    /// Calls `f` with a new child scope.
    ///
    /// # Errors
    /// Errors if the allocation fails.
    ///
    /// # Examples
    /// ```
    /// use bump_scope::{Bump, BumpAllocator};
    /// let mut bump: Bump = Bump::new();
    ///
    /// bump.scoped(|bump| {
    ///     bump.alloc_str("Hello, world!").into_ref();
    ///     assert_eq!(bump.allocated(), 13);
    /// });
    ///
    /// assert_eq!(bump.allocated(), 0);
    /// ```
    ///
    /// [claimed]: crate::BumpScope::claim
    #[inline(always)]
    pub fn try_scoped<R>(&mut self, f: impl FnOnce(BumpScope<'_, C, A>) -> R) -> Result<R, AllocError> {
        let mut guard = self.try_mut_begin_scope()?;
        Ok(f(guard.scope_by_value()))
    }

    /// Creates a new child scope.
    ///
    /// # Panics
    /// Panics on allocation failure.
    ///
    /// # Examples
    /// ```
    /// use bump_scope::{Bump, BumpAllocator};
    /// let bump: Bump = Bump::new();
    ///
    /// {
    ///     let bump = bump.begin_scope();
    ///     bump.alloc_str("Hello, world!").into_ref();
    ///     assert_eq!(bump.allocated(), 13);
    /// }
    ///
    /// assert_eq!(bump.allocated(), 0);
    /// ```
    #[inline(always)]
    #[cfg(feature = "panic-on-alloc")]
    pub fn begin_scope(&self) -> BumpScopeGuard<'_, C, A> {
        BumpScopeGuard::from_core(panic_on_error(self.core.begin_scope()))
    }

    /// Creates a new child scope.
    ///
    /// # Errors
    /// Errors on allocation failure.
    ///
    /// # Examples
    /// ```
    /// # extern crate alloc;
    /// use bump_scope::{Bump, BumpAllocator};
    /// let bump: Bump = Bump::new();
    ///
    /// {
    ///     let bump = bump.try_begin_scope()?;
    ///     bump.alloc_str("Hello, world!").into_ref();
    ///     assert_eq!(bump.allocated(), 13);
    /// }
    ///
    /// assert_eq!(bump.allocated(), 0);
    /// # Ok::<(), alloc::alloc::AllocError>(())
    /// ```
    #[inline(always)]
    pub fn try_begin_scope(&self) -> Result<BumpScopeGuard<'_, C, A>, AllocError> {
        Ok(BumpScopeGuard::from_core(self.core.begin_scope()?))
    }

    /// Creates a new child scope.
    ///
    /// # Panics
    /// Panics on allocation failure.
    ///
    /// # Examples
    /// ```
    /// use bump_scope::{Bump, BumpAllocator};
    /// let mut bump: Bump = Bump::new();
    ///
    /// {
    ///     let mut guard = bump.mut_begin_scope();
    ///     let bump = guard.scope_by_value();
    ///     bump.alloc_str("Hello, world!").into_ref();
    ///     assert_eq!(bump.allocated(), 13);
    /// }
    ///
    /// assert_eq!(bump.allocated(), 0);
    /// ```
    ///
    /// [claimed]: crate::BumpScope::claim
    #[inline(always)]
    #[cfg(feature = "panic-on-alloc")]
    pub fn mut_begin_scope(&mut self) -> BumpScopeGuardMut<'_, C, A> {
        let scope = unsafe { self.mut_change_alloc_lifetime() };
        panic_on_error(BumpScopeGuardMut::from_bump_scope(scope))
    }

    /// Creates a new child scope.
    ///
    /// # Errors
    /// Errors on allocation failure.
    ///
    /// # Examples
    /// ```
    /// # extern crate alloc;
    /// use bump_scope::{Bump, BumpAllocator};
    /// let mut bump: Bump = Bump::new();
    ///
    /// {
    ///     let mut guard = bump.try_mut_begin_scope()?;
    ///     let bump = guard.scope_by_value();
    ///     bump.alloc_str("Hello, world!").into_ref();
    ///     assert_eq!(bump.allocated(), 13);
    /// }
    ///
    /// assert_eq!(bump.allocated(), 0);
    /// # Ok::<(), alloc::alloc::AllocError>(())
    /// ```
    ///
    /// [claimed]: crate::BumpScope::claim
    #[inline(always)]
    pub fn try_mut_begin_scope(&mut self) -> Result<BumpScopeGuardMut<'_, C, A>, AllocError> {
        let scope = unsafe { self.mut_change_alloc_lifetime() };
        BumpScopeGuardMut::from_bump_scope(scope)
    }
}

/// # Miscellaneous.
impl<'a, const C: BumpConfig, A: Allocator> BumpScope<'a, C, A> {
    /// Claims exclusive access to the bump allocator from a shared reference.
    ///
    /// This makes it possible to enter scopes while a there are still outstanding
    /// references to that bump allocator.
    ///
    /// The `claim` call replaces this allocator with a dummy allocator while the returned `BumpClaimGuard`
    /// is live. This dummy allocator errors on `allocate` / `grow`, does nothing on `deallocate` / `shrink` and
    /// reports an empty bump allocator from the `stats` api.
    ///
    /// # Panics
    /// Panics if the bump allocator is already claimed.
    ///
    /// # Compile-Time Assertions
    /// Fails to compile when not [`claimable`].
    ///
    /// # Examples
    /// ```
    /// use bump_scope::{Bump, MutBumpAllocator, extra};
    ///
    /// let bump: Bump = Bump::new();
    /// let vec1: Vec<u8, _> = extra::vec![in &bump; 1, 2, 3];
    /// let vec2: Vec<u8, _> = extra::vec![in &bump; 4, 5, 6];
    ///
    /// // you can use `claim` to enter scopes
    /// bump.claim().scoped(|bump| {
    ///     // ...
    ///     # _ = bump;
    /// });
    ///
    /// // or to use methods from `MutBumpAllocator`
    /// let vec3: &[u8] = bump.claim().mut_alloc_iter([7, 8, 9]).into_ref();
    ///
    /// assert_eq!(vec1, [1, 2, 3]);
    /// assert_eq!(vec2, [4, 5, 6]);
    /// assert_eq!(vec3, [7, 8, 9]);
    /// ```
    ///
    /// [`claimable`]: crate::config::BumpConfigBuilder::claimable
    pub fn claim(&self) -> BumpClaimGuard<'_, 'a, C, A> {
        BumpClaimGuard::new(self)
    }

    /// Returns a type which provides statistics about the memory usage of the bump allocator.
    #[must_use]
    #[inline(always)]
    pub fn stats(&self) -> Stats<'a, C> {
        // SAFETY: stats are valid while the allocations are valid
        unsafe { transmute_value(self.core.stats()) }
    }

    /// Converts this `&mut BumpScope` into an owned `BumpScope`.
    ///
    /// Allocates a chunk if none has been allocated yet.
    ///
    /// This can be used to remove an indirection and allow
    /// for more config conversions via [`change_config`].
    ///
    /// # Panics
    /// Panics if the bump allocator is currently [claimed].
    ///
    /// Panics if the allocation fails.
    ///
    /// [claimed]: crate::BumpScope::claim
    /// [`change_config`]: BumpScope::change_config
    /// [`mut_change_config`]: BumpScope::mut_change_config
    #[must_use]
    #[inline(always)]
    #[cfg(feature = "panic-on-alloc")]
    pub fn by_value(&mut self) -> BumpScope<'_, C, A> {
        let core = panic_on_error(self.core.by_value());
        BumpScope { core }
    }

    /// Converts this `&mut BumpScope` into an owned `BumpScope`.
    ///
    /// Allocates a chunk if none has been allocated yet.
    ///
    /// This can be used to remove an indirection and allow
    /// for more config conversions via [`change_config`].
    ///
    /// # Errors
    /// Errors if the bump allocator is currently [claimed].
    ///
    /// Errors if the allocation fails.
    ///
    /// [claimed]: crate::BumpScope::claim
    /// [`change_config`]: BumpScope::change_config
    /// [`mut_change_config`]: BumpScope::mut_change_config
    #[inline(always)]
    pub fn try_by_value(&mut self) -> Result<BumpScope<'_, C, A>, AllocError> {
        let core = self.core.by_value()?;
        Ok(BumpScope { core })
    }
}

/// # Change config parameters.
impl<'a, const C: BumpConfig, A: Allocator> BumpScope<'a, C, A> {
    /// Changes this `BumpScope`'s `C: BumpConfig` parameter.
    ///
    /// With this method you can:
    /// - toggle [`shrinks`]
    /// - toggle [`deallocates`]
    /// - toggle [`claimable`] *(see panics below)*
    /// - toggle [`const_constructible`]
    /// - increase [`min_align`]
    ///
    /// # Panics
    /// - Panics if [`claimable`] becomes false and <code>self.[is_claimed]\()</code>
    ///
    /// # Compile-Time Assertions
    /// - Fails to compile if [`upwards`] changes
    /// - Fails to compile if [`min_align`] decreases
    ///
    /// [`shrinks`]: crate::config::BumpConfigBuilder::shrinks
    /// [`deallocates`]: crate::config::BumpConfigBuilder::deallocates
    /// [`upwards`]: crate::config::BumpConfigBuilder::upwards
    /// [`min_align`]: crate::config::BumpConfigBuilder::min_align
    /// [`claimable`]: crate::config::BumpConfigBuilder::claimable
    /// [`const_constructible`]: crate::config::BumpConfigBuilder::const_constructible
    /// [is_claimed]: crate::BumpAllocator::is_claimed
    #[inline]
    pub fn change_config<const NEW_C: BumpConfig>(self) -> BumpScope<'a, NEW_C, A> {
        self.core.change_config().into()
    }

    /// Changes this `&BumpScope`'s `C: BumpConfig` parameter.
    ///
    /// With this method you can:
    /// - toggle [`shrinks`]
    /// - toggle [`deallocates`]
    /// - disable [`const_constructible`] *(see panics below)*
    ///
    /// # Panics
    /// - Panics if [`const_constructible`] becomes false and `self` has no chunks
    ///
    /// # Compile-Time Assertions
    /// - Fails to compile if [`upwards`] changes
    /// - Fails to compile if [`claimable`] changes
    /// - Fails to compile if [`min_align`] changes
    ///
    /// [`shrinks`]: crate::config::BumpConfigBuilder::shrinks
    /// [`deallocates`]: crate::config::BumpConfigBuilder::deallocates
    /// [`upwards`]: crate::config::BumpConfigBuilder::upwards
    /// [`claimable`]: crate::config::BumpConfigBuilder::claimable
    /// [`const_constructible`]: crate::config::BumpConfigBuilder::const_constructible
    /// [`min_align`]: crate::config::BumpConfigBuilder::min_align
    #[inline]
    pub fn ref_change_config<const NEW_C: BumpConfig>(&self) -> &BumpScope<'a, NEW_C, A> {
        self.core.ref_change_config().into()
    }

    /// Changes this `&mut BumpScope`'s `C: BumpConfig` parameter.
    ///
    /// With this method you can:
    /// - toggle [`shrinks`]
    /// - toggle [`deallocates`]
    /// - increase [`min_align`]
    ///
    /// # Compile-Time Assertions
    /// - Fails to compile if [`upwards`] changes
    /// - Fails to compile if [`claimable`] changes
    /// - Fails to compile if [`const_constructible`] changes
    /// - Fails to compile if [`min_align`] decreases
    ///
    /// [`shrinks`]: crate::config::BumpConfigBuilder::shrinks
    /// [`deallocates`]: crate::config::BumpConfigBuilder::deallocates
    /// [`upwards`]: crate::config::BumpConfigBuilder::upwards
    /// [`claimable`]: crate::config::BumpConfigBuilder::claimable
    /// [`const_constructible`]: crate::config::BumpConfigBuilder::const_constructible
    /// [`min_align`]: crate::config::BumpConfigBuilder::min_align
    #[inline]
    pub fn mut_change_config<const NEW_C: BumpConfig>(&mut self) -> &mut BumpScope<'a, NEW_C, A> {
        self.core.mut_change_config().into()
    }

    /// Calls `f` on a child scope with a new config.
    ///
    /// # Compile-Time Assertions
    /// - Fails to compile if [`upwards`] changes
    ///
    /// # Panics
    /// - Panics if the allocation fails
    ///
    /// [`upwards`]: crate::config::BumpConfigBuilder::upwards
    /// [`claimable`]: crate::config::BumpConfigBuilder::claimable
    /// [`self.is_claimed()`]: crate::traits::BumpAllocator::is_claimed
    /// [`const_constructible`]: crate::config::BumpConfigBuilder::const_constructible
    ///
    /// # Examples
    ///
    /// ```
    /// use bump_scope::{Bump, BumpAllocator, config::{BumpConfig, BumpConfigBuilder}};
    ///
    /// const CONFIG_MIN_ALIGN_8: BumpConfig = BumpConfigBuilder::new()
    ///     .min_align(8)
    ///     .build();
    ///
    /// let mut bump: Bump = Bump::new();
    ///
    /// // bump starts off by being aligned to 16
    /// assert!(bump.stats().bump_position().unwrap().addr().get() % 16 == 0);
    ///
    /// // allocate one byte
    /// bump.alloc(1u8).into_ref();
    ///
    /// // now the bump is only aligned to 1
    /// // (if our `MIN_ALIGN` was higher, it would be that)
    /// assert!(bump.stats().bump_position().unwrap().addr().get() % 2 == 1);
    /// assert_eq!(bump.allocated(), 1);
    ///
    /// bump.scoped_with_config::<CONFIG_MIN_ALIGN_8, ()>(|bump| {
    ///    // in here, the bump will have the specified minimum alignment of 8
    ///    assert!(bump.stats().bump_position().unwrap().addr().get() % 8 == 0);
    ///    assert_eq!(bump.allocated(), 8);
    ///
    ///    // allocating a value with its size being a multiple of 8 will no longer have
    ///    // to align the bump pointer before allocation
    ///    bump.alloc(1u64).into_ref();
    ///    assert!(bump.stats().bump_position().unwrap().addr().get() % 8 == 0);
    ///    assert_eq!(bump.allocated(), 16);
    ///    
    ///    // allocating a value smaller than the minimum alignment must align the bump pointer
    ///    // after the allocation, resulting in some wasted space
    ///    bump.alloc(1u8).into_ref();
    ///    assert!(bump.stats().bump_position().unwrap().addr().get() % 8 == 0);
    ///    assert_eq!(bump.allocated(), 24);
    /// });
    ///
    /// assert_eq!(bump.allocated(), 1);
    /// ```
    ///
    /// [claimed]: crate::BumpScope::claim
    #[inline(always)]
    #[cfg(feature = "panic-on-alloc")]
    pub fn scoped_with_config<const NEW_C: BumpConfig, R>(&mut self, f: impl FnOnce(BumpScope<'_, NEW_C, A>) -> R) -> R {
        panic_on_error(self.core.scoped_with_config(move |core| f(core.into())))
    }

    /// Calls `f` on a child scope with a new config.
    ///
    /// # Compile-Time Assertions
    /// - Fails to compile if [`upwards`] changes
    ///
    /// # Panics
    /// - Panics if [`const_constructible`] becomes false and `self` has no chunks
    ///
    /// # Errors
    /// - Errors if the allocation fails.
    ///
    /// [`upwards`]: crate::config::BumpConfigBuilder::upwards
    /// [`claimable`]: crate::config::BumpConfigBuilder::claimable
    /// [`self.is_claimed()`]: crate::traits::BumpAllocator::is_claimed
    /// [`const_constructible`]: crate::config::BumpConfigBuilder::const_constructible
    ///
    /// # Examples
    /// ```
    /// # extern crate alloc;
    /// use bump_scope::{Bump, BumpAllocator, config::{BumpConfig, BumpConfigBuilder}};
    ///
    /// const CONFIG_MIN_ALIGN_8: BumpConfig = BumpConfigBuilder::new()
    ///     .min_align(8)
    ///     .build();
    ///
    /// let mut bump: Bump = Bump::new();
    ///
    /// // bump starts off by being aligned to 16
    /// assert!(bump.stats().bump_position().unwrap().addr().get() % 16 == 0);
    ///
    /// // allocate one byte
    /// bump.alloc(1u8).into_ref();
    ///
    /// // now the bump is only aligned to 1
    /// // (if our `MIN_ALIGN` was higher, it would be that)
    /// assert!(bump.stats().bump_position().unwrap().addr().get() % 2 == 1);
    /// assert_eq!(bump.allocated(), 1);
    ///
    /// bump.try_scoped_with_config::<CONFIG_MIN_ALIGN_8, ()>(|bump| {
    ///    // in here, the bump will have the specified minimum alignment of 8
    ///    assert!(bump.stats().bump_position().unwrap().addr().get() % 8 == 0);
    ///    assert_eq!(bump.allocated(), 8);
    ///
    ///    // allocating a value with its size being a multiple of 8 will no longer have
    ///    // to align the bump pointer before allocation
    ///    bump.alloc(1u64).into_ref();
    ///    assert!(bump.stats().bump_position().unwrap().addr().get() % 8 == 0);
    ///    assert_eq!(bump.allocated(), 16);
    ///    
    ///    // allocating a value smaller than the minimum alignment must align the bump pointer
    ///    // after the allocation, resulting in some wasted space
    ///    bump.alloc(1u8).into_ref();
    ///    assert!(bump.stats().bump_position().unwrap().addr().get() % 8 == 0);
    ///    assert_eq!(bump.allocated(), 24);
    /// })?;
    ///
    /// assert_eq!(bump.allocated(), 1);
    /// # Ok::<(), alloc::alloc::AllocError>(())
    /// ```
    ///
    /// [claimed]: crate::BumpScope::claim
    #[inline(always)]
    pub fn try_scoped_with_config<const NEW_C: BumpConfig, R>(
        &mut self,
        f: impl FnOnce(BumpScope<'_, NEW_C, A>) -> R,
    ) -> Result<R, AllocError> {
        self.core.scoped_with_config(move |core| f(core.into()))
    }
}

impl<const C: BumpConfig, A: Allocator> NoDrop for BumpScope<'_, C, A> {}

unsafe impl<const C: BumpConfig, A: Allocator> Allocator for BumpScope<'_, C, A> {
    #[inline(always)]
    fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        self.core.allocate(layout)
    }

    #[inline(always)]
    unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
        unsafe { self.core.deallocate(ptr, layout) };
    }

    #[inline(always)]
    fn allocate_zeroed(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        self.core.allocate_zeroed(layout)
    }

    #[inline(always)]
    unsafe fn grow(&self, ptr: NonNull<u8>, old_layout: Layout, new_layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        unsafe { self.core.grow(ptr, old_layout, new_layout) }
    }

    #[inline(always)]
    unsafe fn grow_zeroed(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        unsafe { self.core.grow_zeroed(ptr, old_layout, new_layout) }
    }

    #[inline(always)]
    unsafe fn shrink(&self, ptr: NonNull<u8>, old_layout: Layout, new_layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        unsafe { self.core.shrink(ptr, old_layout, new_layout) }
    }
}

#[cfg(feature = "nightly")]
impl<const C: BumpConfig, A: Allocator> AllocatorNightly for BumpScope<'_, C, A> {}

impl<const C: BumpConfig, A: Allocator> BumpAllocatorPrivate for BumpScope<'_, C, A> {
    const CONFIG_PRIVATE: BumpConfig = C;

    fn core(&self) -> &impl CoreBumpAllocator {
        let core: &CoreBumpScope<C, A> = self.as_ref();
        core
    }
}

unsafe impl<const C: BumpConfig, A: Allocator> BumpAllocator for BumpScope<'_, C, A> {
    const CONFIG: BumpConfig = C;
    type BaseAllocator = A;

    #[inline]
    fn allocator(&self) -> &Self::BaseAllocator {
        self.core.allocator()
    }
}
unsafe impl<'a, A: Allocator, const C: BumpConfig> BumpAllocatorScope<'a> for BumpScope<'a, C, A> {}
unsafe impl<A: Allocator, const C: BumpConfig> MutBumpAllocator for BumpScope<'_, C, A> {}
