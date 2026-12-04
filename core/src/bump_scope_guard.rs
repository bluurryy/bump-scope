use core::{
    alloc::{AllocError, Allocator, Layout},
    fmt,
    ptr::NonNull,
};

use crate::{
    BumpAllocator, BumpScope, BumpScopeGuardMut, Checkpoint, ErrorMode,
    bump_allocator::Private,
    chunk_types::Chunk,
    config::{BumpConfig, config},
    raw_bump::RawBump,
    stats::Stats,
};

/// Returned from [`BumpScope::begin_scope`].
///
/// [`BumpScope::begin_scope`]: crate::BumpScope::begin_scope
#[repr(C)] // we put the hot field at the start
#[must_use]
pub struct BumpScopeGuard<'a, const C: BumpConfig, A: Allocator> {
    scope: RawBump<C, A>,
    parent: &'a RawBump<C, A>,
    checkpoint: Checkpoint,
}

impl<const C: BumpConfig, A: Allocator> Drop for BumpScopeGuard<'_, C, A> {
    #[inline(always)]
    fn drop(&mut self) {
        // SAFETY: We ensured in the constructor that the scope points to an allocated chunk.
        // An allocated scope cannot become unallocated and we provide no api that would allow
        // a user to "claim" our checkpoint.
        unsafe { self.parent.reset_to_non_dummy_checkpoint(self.checkpoint) };
    }
}

impl<const C: BumpConfig, A: Allocator> fmt::Debug for BumpScopeGuard<'_, C, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.parent.stats().debug_format("BumpClaimGuard", f)
    }
}

impl<'a, const C: BumpConfig, A: Allocator> BumpScopeGuard<'a, C, A> {
    #[inline(always)]
    pub(crate) fn new<E: ErrorMode>(parent: &'a RawBump<C, A>) -> Result<Self, E> {
        assert!(
            config!(claimable),
            "`begin_scope` is only available when `claimable` is enabled"
        );

        parent.make_allocated::<E>()?;
        let checkpoint = parent.checkpoint();

        // SAFETY: `parent` is unused until the guard is dropped or `reset` is called,
        // which updates the `scope` with it.
        let scope = unsafe { parent.clone_unchecked() };
        parent.set_chunk(Chunk::CLAIMED);

        Ok(Self {
            scope,
            parent,
            checkpoint,
        })
    }

    /// Returns a type which provides statistics about the memory usage of the bump allocator.
    #[must_use]
    #[inline(always)]
    pub fn stats(&self) -> Stats<'_, C> {
        self.scope.stats()
    }

    /// Returns the `BumpScope` by value.
    #[inline(always)]
    pub fn scope_by_value(&mut self) -> BumpScope<'_, C, A> {
        let scope = BumpScope::from_raw_mut(&mut self.scope);

        // SAFETY: `scope` can't be used by the virtue of us holding a mutable reference
        unsafe { scope.clone_unchecked() }
    }

    /// Returns a reference to the `BumpScope`.
    #[inline(always)]
    pub fn as_scope(&self) -> &BumpScope<'_, C, A> {
        BumpScope::from_raw_ref(&self.scope)
    }

    /// See [`BumpScope::begin_scope`].
    #[inline(always)]
    #[expect(clippy::missing_errors_doc, reason = "forwarding")]
    pub fn begin_scope<E: ErrorMode>(&self) -> Result<BumpScopeGuard<'_, C, A>, E> {
        self.scope.begin_scope()
    }

    /// See [`BumpScope::mut_begin_scope`].
    #[inline(always)]
    #[expect(clippy::missing_errors_doc, reason = "forwarding")]
    pub fn mut_begin_scope<E: ErrorMode>(&mut self) -> Result<BumpScopeGuardMut<'_, C, A>, E> {
        self.scope.mut_begin_scope()
    }

    /// Frees the memory taken up by allocations made since creation of this bump scope guard.
    #[inline(always)]
    pub fn reset(&mut self) {
        // SAFETY: We ensured in the constructor that the scope points to an allocated chunk.
        // An allocated scope cannot become unallocated and we provide no api that would allow
        // a user to "claim" our checkpoint.
        unsafe { self.scope.reset_to_non_dummy_checkpoint(self.checkpoint) };
    }
}

unsafe impl<const C: BumpConfig, A: Allocator> Allocator for BumpScopeGuard<'_, C, A> {
    #[inline(always)]
    fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        self.scope.allocate(layout)
    }

    #[inline(always)]
    unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
        unsafe { self.scope.deallocate(ptr, layout) };
    }

    #[inline(always)]
    fn allocate_zeroed(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        self.scope.allocate_zeroed(layout)
    }

    #[inline(always)]
    unsafe fn grow(&self, ptr: NonNull<u8>, old_layout: Layout, new_layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        unsafe { self.scope.grow(ptr, old_layout, new_layout) }
    }

    #[inline(always)]
    unsafe fn grow_zeroed(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        unsafe { self.scope.grow_zeroed(ptr, old_layout, new_layout) }
    }

    #[inline(always)]
    unsafe fn shrink(&self, ptr: NonNull<u8>, old_layout: Layout, new_layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        unsafe { self.scope.shrink(ptr, old_layout, new_layout) }
    }
}

impl<const C: BumpConfig, A: Allocator> BumpAllocator for BumpScopeGuard<'_, C, A> {
    type BaseAllocator = A;
    const CONFIG: BumpConfig = C;

    #[inline(always)]
    #[expect(private_interfaces)]
    fn __forward(&self, _: Private) -> &impl BumpAllocator<BaseAllocator = Self::BaseAllocator> {
        &self.scope
    }
}
