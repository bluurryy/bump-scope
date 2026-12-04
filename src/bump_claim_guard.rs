use core::{
    alloc::{AllocError, Allocator, Layout},
    ops::Deref,
    ptr::NonNull,
};

use alloc::alloc::Global;

use bump_scope_core::{
    BumpAllocator as CoreBumpAllocator, BumpClaimGuard as CoreBumpClaimGuard, BumpScope as CoreBumpScope,
    config::{BumpConfig, DEFAULT_BUMP_CONFIG},
};

use crate::{BumpScope, BumpScopeGuardMut};

#[cfg(feature = "panic-on-alloc")]
use crate::error_mode::panic_on_error;

/// For docs.
#[allow(unused_imports)]
use crate::traits::*;

/// Returned from [`BumpScope::claim`].
#[must_use]
pub struct BumpClaimGuard<'b, 'a, const C: BumpConfig = DEFAULT_BUMP_CONFIG, A: Allocator = Global> {
    core: CoreBumpClaimGuard<'b, 'a, C, A>,
}

impl<'b, 'a, const C: BumpConfig, A: Allocator> From<CoreBumpClaimGuard<'b, 'a, C, A>> for BumpClaimGuard<'b, 'a, C, A> {
    fn from(core: CoreBumpClaimGuard<'b, 'a, C, A>) -> Self {
        Self { core }
    }
}

impl<'b, 'a, const C: BumpConfig, A: Allocator> From<BumpClaimGuard<'b, 'a, C, A>> for CoreBumpClaimGuard<'b, 'a, C, A> {
    fn from(value: BumpClaimGuard<'b, 'a, C, A>) -> Self {
        value.core
    }
}

impl<'a, const C: BumpConfig, A: Allocator> Deref for BumpClaimGuard<'_, 'a, C, A> {
    type Target = BumpScope<'a, C, A>;

    #[inline(always)]
    fn deref(&self) -> &Self::Target {
        (&*self.core).into()
    }
}

impl<'b, 'a, const C: BumpConfig, A: Allocator> BumpClaimGuard<'b, 'a, C, A> {
    #[inline(always)]
    pub(crate) fn new(original: &'b BumpScope<'a, C, A>) -> Self {
        let core = original.as_ref().claim();
        Self { core }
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
}

unsafe impl<const C: BumpConfig, A: Allocator> Allocator for BumpClaimGuard<'_, '_, C, A> {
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

impl<const C: BumpConfig, A: Allocator> BumpAllocatorPrivate for BumpClaimGuard<'_, '_, C, A> {
    const CONFIG_PRIVATE: BumpConfig = C;

    fn core(&self) -> &impl CoreBumpAllocator {
        let core: &CoreBumpScope<C, A> = self.as_ref();
        core
    }
}

unsafe impl<const C: BumpConfig, A: Allocator> BumpAllocator for BumpClaimGuard<'_, '_, C, A> {
    const CONFIG: BumpConfig = C;
    type BaseAllocator = A;

    #[inline]
    fn allocator(&self) -> &Self::BaseAllocator {
        self.core.allocator()
    }
}
unsafe impl<'a, A: Allocator, const C: BumpConfig> BumpAllocatorScope<'a> for BumpClaimGuard<'_, 'a, C, A> {}
unsafe impl<A: Allocator, const C: BumpConfig> MutBumpAllocator for BumpClaimGuard<'_, '_, C, A> {}
