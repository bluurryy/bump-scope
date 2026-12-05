use core::{
    alloc::{AllocError, Allocator, Layout},
    fmt,
    ptr::NonNull,
};

use alloc::alloc::Global;

use bump_scope_core::{
    BumpAllocator as CoreBumpAllocator, BumpScope as CoreBumpScope, BumpScopeGuardMut as CoreBumpScopeGuardMut,
    config::{BumpConfig, DEFAULT_BUMP_CONFIG},
    stats::Stats,
};

use crate::{
    AsBumpScope, Bump, BumpAllocator, BumpAllocatorScope, BumpClaimGuard, BumpScope, BumpScopeGuard, MutBumpAllocator,
    error_mode::ErrorMode, traits::BumpAllocatorPrivate,
};

#[cfg(feature = "panic-on-alloc")]
use crate::error_mode::panic_on_error;

/// Returned from [`BumpScope::mut_begin_scope`].
///
/// [`BumpScope::mut_begin_scope`]: crate::BumpScope::mut_begin_scope
#[must_use]
pub struct BumpScopeGuardMut<'a, const C: BumpConfig = DEFAULT_BUMP_CONFIG, A: Allocator = Global> {
    core: CoreBumpScopeGuardMut<'a, C, A>,
}

impl<const C: BumpConfig, A: Allocator> fmt::Debug for BumpScopeGuardMut<'_, C, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.core.fmt(f)
    }
}

impl<'a, const C: BumpConfig, A: Allocator> BumpScopeGuardMut<'a, C, A> {
    #[inline(always)]
    pub(crate) fn from_core(core: CoreBumpScopeGuardMut<'a, C, A>) -> Self {
        Self { core }
    }

    #[inline(always)]
    pub(crate) fn from_bump<E: ErrorMode>(scope: &'a mut Bump<C, A>) -> Result<Self, E> {
        let core = scope.as_mut().mut_begin_scope()?;
        Ok(Self { core })
    }

    #[inline(always)]
    pub(crate) fn from_bump_scope<E: ErrorMode>(scope: &'a mut BumpScope<'_, C, A>) -> Result<Self, E> {
        let core = scope.as_mut().mut_begin_scope()?;
        Ok(Self { core })
    }

    /// Returns a type which provides statistics about the memory usage of the bump allocator.
    #[must_use]
    #[inline(always)]
    pub fn stats(&self) -> Stats<'_, C> {
        self.core.stats()
    }

    /// Returns the `BumpScope` by value.
    #[inline(always)]
    pub fn scope_by_value(&mut self) -> BumpScope<'_, C, A> {
        self.core.scope_by_value().into()
    }

    /// Returns a reference to the `BumpScope`.
    #[inline(always)]
    pub fn as_scope(&self) -> &BumpScope<'_, C, A> {
        self.core.as_scope().into()
    }

    /// See [`BumpScope::scoped`].
    #[inline(always)]
    #[cfg(feature = "panic-on-alloc")]
    pub fn scoped<R>(&mut self, f: impl FnOnce(BumpScope<C, A>) -> R) -> R {
        let mut guard = self.mut_begin_scope();
        f(guard.scope_by_value())
    }

    /// See [`BumpScope::try_scoped`].
    #[inline(always)]
    #[expect(clippy::missing_errors_doc, reason = "forwarding")]
    pub fn try_scoped<R>(&mut self, f: impl FnOnce(BumpScope<C, A>) -> R) -> Result<R, AllocError> {
        let mut guard = self.try_mut_begin_scope()?;
        Ok(f(guard.scope_by_value()))
    }

    /// See [`BumpScope::begin_scope`].
    #[inline(always)]
    #[cfg(feature = "panic-on-alloc")]
    pub fn begin_scope(&self) -> BumpScopeGuard<'_, C, A> {
        BumpScopeGuard::from_core(panic_on_error(self.core.begin_scope()))
    }

    /// See [`BumpScope::try_begin_scope`].
    #[inline(always)]
    #[expect(clippy::missing_errors_doc, reason = "forwarding")]
    pub fn try_begin_scope(&self) -> Result<BumpScopeGuard<'_, C, A>, AllocError> {
        Ok(BumpScopeGuard::from_core(self.core.begin_scope()?))
    }

    /// See [`BumpScope::mut_begin_scope`].
    #[inline(always)]
    #[cfg(feature = "panic-on-alloc")]
    pub fn mut_begin_scope(&mut self) -> BumpScopeGuardMut<'_, C, A> {
        BumpScopeGuardMut::from_core(panic_on_error(self.core.mut_begin_scope()))
    }

    /// See [`BumpScope::try_mut_begin_scope`].
    #[inline(always)]
    #[expect(clippy::missing_errors_doc, reason = "forwarding")]
    pub fn try_mut_begin_scope(&mut self) -> Result<BumpScopeGuardMut<'_, C, A>, AllocError> {
        Ok(BumpScopeGuardMut::from_core(self.core.mut_begin_scope()?))
    }

    /// Calls `f` on a child scope with a new config.
    ///
    /// # Compile-Time Assertions
    /// - Fails to compile if [`upwards`] changes
    ///
    /// # Panics
    /// - Panics if [`self.is_claimed()`]
    /// - Panics if [`const_constructible`] becomes false and `self` has no chunks
    ///
    /// [`upwards`]: crate::config::BumpConfigBuilder::upwards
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
    /// bump.mut_begin_scope().with_config::<CONFIG_MIN_ALIGN_8, ()>(|bump| {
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
    #[inline(always)]
    pub fn with_config<const NEW_C: BumpConfig, R>(self, f: impl FnOnce(BumpScope<'_, NEW_C, A>) -> R) -> R {
        self.core.with_config(move |core| f(core.into()))
    }

    /// See [`BumpScope::claim`].
    #[inline(always)]
    pub fn claim(&self) -> BumpClaimGuard<'_, '_, C, A> {
        self.as_bump_scope().claim()
    }

    /// Frees the memory taken up by allocations made since creation of this bump scope guard.
    #[inline(always)]
    pub fn reset(&mut self) {
        self.core.reset();
    }
}

unsafe impl<const C: BumpConfig, A: Allocator> Allocator for BumpScopeGuardMut<'_, C, A> {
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

impl<const C: BumpConfig, A: Allocator> BumpAllocatorPrivate for BumpScopeGuardMut<'_, C, A> {
    const CONFIG_PRIVATE: BumpConfig = C;

    fn core(&self) -> &impl CoreBumpAllocator {
        let core: &CoreBumpScope<C, A> = self.core.as_scope();
        core
    }
}

unsafe impl<const C: BumpConfig, A: Allocator> BumpAllocator for BumpScopeGuardMut<'_, C, A> {
    const CONFIG: BumpConfig = C;
    type BaseAllocator = A;

    #[inline]
    fn allocator(&self) -> &Self::BaseAllocator {
        self.core.allocator()
    }
}
unsafe impl<'a, const C: BumpConfig, A: Allocator> BumpAllocatorScope<'a> for BumpScopeGuardMut<'a, C, A> {}
unsafe impl<const C: BumpConfig, A: Allocator> MutBumpAllocator for BumpScopeGuardMut<'_, C, A> {}

impl<const C: BumpConfig, A: Allocator> AsBumpScope<C, A> for BumpScopeGuardMut<'_, C, A> {
    #[inline(always)]
    fn as_bump_scope(&self) -> &BumpScope<'_, C, A> {
        self.as_scope()
    }
}
