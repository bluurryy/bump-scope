use core::{
    alloc::{AllocError, Allocator, Layout},
    fmt,
    ops::Deref,
    ptr::NonNull,
};

use crate::{
    BumpAllocator, BumpAllocatorScope, BumpScope, BumpScopeGuard, ErrorMode, MutBumpAllocator,
    bump_allocator::{
        impl_bump_allocator, impl_bump_allocator_inherent, impl_bump_allocator_inherent_items, impl_bump_allocator_scope,
        impl_bump_allocator_scope_inherent, impl_mut_bump_allocator, impl_mut_bump_allocator_inherent,
    },
    chunk_types::Chunk,
    config::{BumpConfig, DEFAULT_BUMP_CONFIG, config},
    global::Global,
    raw_bump::RawBump,
};

/// Returned from [`BumpScope::claim`].
#[repr(C)] // we put the hot field at the start
#[must_use]
pub struct BumpClaimGuard<'b, 'a, const C: BumpConfig = DEFAULT_BUMP_CONFIG, A: Allocator = Global> {
    claimant: BumpScope<'a, C, A>,
    original: &'b BumpScope<'a, C, A>,
}

impl<const C: BumpConfig, A: Allocator> Drop for BumpClaimGuard<'_, '_, C, A> {
    #[inline(always)]
    fn drop(&mut self) {
        self.original.set_chunk(self.claimant.chunk());
    }
}

impl<const C: BumpConfig, A: Allocator> fmt::Debug for BumpClaimGuard<'_, '_, C, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.claimant.stats().debug_format("BumpClaimGuard", f)
    }
}

impl<'a, const C: BumpConfig, A: Allocator> Deref for BumpClaimGuard<'_, 'a, C, A> {
    type Target = BumpScope<'a, C, A>;

    #[inline(always)]
    fn deref(&self) -> &Self::Target {
        &self.claimant
    }
}

impl<'b, 'a, const C: BumpConfig, A: Allocator> BumpClaimGuard<'b, 'a, C, A> {
    #[inline(always)]
    pub(crate) fn new(original: &'b BumpScope<'a, C, A>) -> Self {
        assert!(config!(claimable), "`claim` is only available when `claimable` is enabled");

        if original.chunk().is_claimed() {
            already_claimed();
        }

        let claimant = unsafe { original.clone_unchecked() };

        original.set_chunk(Chunk::CLAIMED);

        Self { claimant, original }
    }

    #[inline(always)]
    pub(crate) fn raw(&self) -> &RawBump<C, A> {
        self.claimant.raw()
    }

    #[inline(always)]
    pub(crate) fn raw_mut(&mut self) -> &mut RawBump<C, A> {
        self.claimant.raw_mut()
    }
}

#[cold]
#[cfg_attr(not(panic = "immediate-abort"), inline(never))]
fn already_claimed() {
    panic!("bump allocator is already claimed");
}

unsafe impl<const C: BumpConfig, A: Allocator> Allocator for BumpClaimGuard<'_, '_, C, A> {
    #[inline(always)]
    fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        self.claimant.allocate(layout)
    }

    #[inline(always)]
    unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
        unsafe { self.claimant.deallocate(ptr, layout) };
    }

    #[inline(always)]
    fn allocate_zeroed(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        self.claimant.allocate_zeroed(layout)
    }

    #[inline(always)]
    unsafe fn grow(&self, ptr: NonNull<u8>, old_layout: Layout, new_layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        unsafe { self.claimant.grow(ptr, old_layout, new_layout) }
    }

    #[inline(always)]
    unsafe fn grow_zeroed(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        unsafe { self.claimant.grow_zeroed(ptr, old_layout, new_layout) }
    }

    #[inline(always)]
    unsafe fn shrink(&self, ptr: NonNull<u8>, old_layout: Layout, new_layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        unsafe { self.claimant.shrink(ptr, old_layout, new_layout) }
    }
}

impl_bump_allocator_inherent! {
    impl<const C: BumpConfig, A: Allocator> BumpClaimGuard<'_, '_, C, A> {
        impl_bump_allocator_inherent_items!(C, A);
    }
}

unsafe impl<const C: BumpConfig, A: Allocator> BumpAllocator for BumpClaimGuard<'_, '_, C, A> {
    impl_bump_allocator!(C, A);
}

impl_mut_bump_allocator_inherent! {
    impl<const C: BumpConfig, A: Allocator> BumpClaimGuard<'_, '_, C, A> {
        impl_mut_bump_allocator_inherent_items!(C, A);
    }
}

unsafe impl<const C: BumpConfig, A: Allocator> MutBumpAllocator for BumpClaimGuard<'_, '_, C, A> {
    impl_mut_bump_allocator!(C, A);
}

impl_bump_allocator_scope_inherent! {
    impl<'a, const C: BumpConfig, A: Allocator> BumpClaimGuard<'_, 'a, C, A> {
        impl_bump_allocator_scope_inherent_items!(C, A, 'a);
    }
}

unsafe impl<'a, const C: BumpConfig, A: Allocator> BumpAllocatorScope<'a> for BumpClaimGuard<'_, 'a, C, A> {
    impl_bump_allocator_scope!(C, A);
}
