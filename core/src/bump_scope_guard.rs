use core::{
    alloc::{AllocError, Allocator, Layout},
    fmt,
    ptr::NonNull,
};

use crate::{
    BumpAllocator, BumpScope, Checkpoint, ErrorMode,
    chunk_types::Chunk,
    config::{BumpConfig, DEFAULT_BUMP_CONFIG, config},
    global::Global,
    raw_bump::RawBump,
    stats::Stats,
    util::const_assert_matches_upwards,
};

/// Returned from [`BumpScope::begin_scope`].
///
/// [`BumpScope::begin_scope`]: crate::BumpScope::begin_scope
#[repr(C)] // we put the hot field at the start
#[must_use]
pub struct BumpScopeGuard<'a, const C: BumpConfig = DEFAULT_BUMP_CONFIG, A: Allocator = Global> {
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
        self.scope.stats().debug_format("BumpScopeGuard", f)
    }
}

impl<'a, const C: BumpConfig, A: Allocator> BumpScopeGuard<'a, C, A> {
    #[inline(always)]
    pub(crate) fn new_claim<E: ErrorMode>(parent: &'a RawBump<C, A>) -> Result<Self, E> {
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

    #[inline(always)]
    pub(crate) fn new_mut<E: ErrorMode>(parent: &'a mut RawBump<C, A>) -> Result<Self, E> {
        parent.make_allocated::<E>()?;
        let checkpoint = parent.checkpoint();

        // SAFETY: `parent` is unused until the guard is dropped or `reset` is called,
        // which updates the `scope` with it.
        let scope = unsafe { parent.clone_unchecked() };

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
    pub fn mut_begin_scope<E: ErrorMode>(&mut self) -> Result<BumpScopeGuard<'_, C, A>, E> {
        self.scope.mut_begin_scope()
    }

    /// Calls `f` with a new config.
    ///
    /// # Compile-Time Assertions
    /// - Fails to compile if [`upwards`] changes
    ///
    /// [`upwards`]: crate::config::BumpConfigBuilder::upwards
    /// [`const_constructible`]: crate::config::BumpConfigBuilder::const_constructible
    ///
    /// # Examples
    /// ```
    /// # extern crate alloc;
    /// use alloc::alloc::{Global, Allocator, Layout, AllocError};
    ///
    /// use bump_scope_core::{
    ///     BumpAllocator,
    ///     config::{BumpConfig, BumpConfigBuilder, DEFAULT_BUMP_CONFIG},
    /// };
    ///
    /// type Bump = bump_scope_core::Bump;
    ///
    /// const CONFIG_MIN_ALIGN_8: BumpConfig = BumpConfigBuilder::new()
    ///     .min_align(8)
    ///     .build();
    ///
    /// let mut bump = Bump::new();
    ///
    /// // bump starts off by being aligned to 16
    /// assert!(bump.stats().bump_position().unwrap().addr().get() % 16 == 0);
    ///
    /// // allocate one byte
    /// bump.allocate(Layout::new::<u8>())?;
    ///
    /// // now the bump is only aligned to 1
    /// // (if our `MIN_ALIGN` was higher, it would be that)
    /// assert!(bump.stats().bump_position().unwrap().addr().get() % 2 == 1);
    /// assert_eq!(bump.allocated(), 1);
    ///
    /// bump.begin_scope()?.with_config::<CONFIG_MIN_ALIGN_8, Result<(), AllocError>>(|bump| {
    ///     // in here, the bump will have the specified minimum alignment of 8
    ///     assert!(bump.stats().bump_position().unwrap().addr().get() % 8 == 0);
    ///     assert_eq!(bump.allocated(), 8);
    ///
    ///     // allocating a value with its size being a multiple of 8 will no longer have
    ///     // to align the bump pointer before allocation
    ///     bump.allocate(Layout::new::<u64>())?;
    ///     assert!(bump.stats().bump_position().unwrap().addr().get() % 8 == 0);
    ///     assert_eq!(bump.allocated(), 16);
    ///
    ///     // allocating a value smaller than the minimum alignment must align the bump pointer
    ///     // after the allocation, resulting in some wasted space
    ///     bump.allocate(Layout::new::<u8>())?;
    ///     assert!(bump.stats().bump_position().unwrap().addr().get() % 8 == 0);
    ///     assert_eq!(bump.allocated(), 24);
    ///
    ///     Ok(())
    /// })?;
    ///
    /// assert_eq!(bump.allocated(), 1);
    /// # Ok::<(), alloc::alloc::AllocError>(())
    /// ```
    #[inline(always)]
    pub fn with_config<const NEW_C: BumpConfig, R>(mut self, f: impl FnOnce(BumpScope<'_, NEW_C, A>) -> R) -> R {
        const_assert_matches_upwards::<C, NEW_C>();

        // The scope guard will reset the bump pointer to the current position,
        // which is aligned to the current `min_align`.
        let scope = self.scope_by_value();
        scope.align_to(config!(NEW_C, min_align));
        f(unsafe { scope.change_config_unchecked() })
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
    fn allocated(&self) -> usize {
        self.scope.allocated()
    }

    #[inline(always)]
    fn is_claimed(&self) -> bool {
        self.scope.is_claimed()
    }

    #[inline(always)]
    fn allocator(&self) -> &Self::BaseAllocator {
        self.scope.allocator()
    }

    #[inline(always)]
    fn reserve<E: ErrorMode>(&self, additional: usize) -> Result<(), E> {
        self.scope.reserve(additional)
    }

    #[inline(always)]
    fn checkpoint(&self) -> crate::Checkpoint {
        self.scope.checkpoint()
    }

    #[inline(always)]
    unsafe fn reset_to(&self, checkpoint: crate::Checkpoint) {
        unsafe { self.scope.reset_to(checkpoint) };
    }

    #[inline(always)]
    fn alloc<E: ErrorMode>(&self, layout: Layout) -> Result<NonNull<u8>, E> {
        self.scope.alloc(layout)
    }

    #[inline(always)]
    fn alloc_sized<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
        self.scope.alloc_sized()
    }

    #[inline(always)]
    fn alloc_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<T>, E> {
        self.scope.alloc_slice(len)
    }

    #[inline(always)]
    fn alloc_slice_for<E: ErrorMode, T>(&self, slice: &[T]) -> Result<NonNull<T>, E> {
        self.scope.alloc_slice_for(slice)
    }

    #[inline(always)]
    fn prepare_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<[T]>, E> {
        self.scope.prepare_slice(len)
    }

    #[inline(always)]
    unsafe fn commit_slice<T>(&self, ptr: NonNull<T>, len: usize, cap: usize) -> NonNull<[T]> {
        unsafe { self.scope.commit_slice(ptr, len, cap) }
    }

    #[inline(always)]
    unsafe fn shrink_slice<T>(&self, ptr: NonNull<T>, old_len: usize, new_len: usize) -> Option<NonNull<T>> {
        unsafe { self.scope.shrink_slice(ptr, old_len, new_len) }
    }

    #[inline(always)]
    fn prepare_sized_allocation<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
        self.scope.prepare_sized_allocation()
    }

    #[inline(always)]
    fn pos(&self) -> NonNull<u8> {
        self.scope.pos()
    }

    #[inline(always)]
    unsafe fn set_pos(&self, addr: usize) {
        unsafe { self.scope.set_pos(addr) };
    }
}
