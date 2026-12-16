use core::{
    alloc::{AllocError, Allocator, Layout},
    cell::Cell,
    hint::cold_path,
    ptr::NonNull,
};

#[cfg(feature = "alloc")]
use core::{num::NonZeroUsize, ops::Range};

use crate::{
    BumpClaimGuard, BumpScopeGuard, Checkpoint, allocator_impl,
    base_allocator_storage::BaseAllocatorStorage,
    chunk_size::{ChunkLayout, ChunkSizeCapacityFirst, ChunkSizeDefault},
    chunk_types::{AllocatedChunk, Chunk, ChunkKind},
    chunks::Chunks,
    config::{BumpConfig, config},
    error_mode,
    error_mode::ErrorMode,
    layout::{CustomLayout, LayoutProps},
    polyfill::hint::unlikely,
    util::{align_pos, const_assert, const_assert_matches_upwards},
};

#[cfg(feature = "alloc")]
use crate::{
    layout::{ArrayLayout, SizedLayout},
    util::{SizedTypeProperties, bump_down, up_align_usize_unchecked},
};

#[allow(unused_imports, reason = "for doc")]
use crate::BumpScope;

// The structure shared by `Bump` and `BumpScope`.
#[repr(C)]
pub(crate) struct RawBump<const C: BumpConfig, A> {
    /// Either a chunk allocated from `A`, or a [`CLAIMED`] or [`CONST_CONSTRUCTED`] dummy chunk.
    ///
    /// [`CLAIMED`]: crate::chunk_types::DummyChunk::CLAIMED
    /// [`CONST_CONSTRUCTED`]: crate::chunk_types::DummyChunk::CONST_CONSTRUCTED
    chunk: Cell<Chunk<C>>,
    allocator: BaseAllocatorStorage<A>,
}

/// Utility
impl<const C: BumpConfig, A> RawBump<C, A> {
    #[inline]
    pub(crate) const fn const_new_in(allocator: A) -> Self {
        assert!(config!(const_constructible));

        Self {
            chunk: Cell::new(Chunk::CONST_CONSTRUCTED),
            allocator: BaseAllocatorStorage::new(allocator),
        }
    }

    #[inline]
    pub(crate) fn new_in<E: ErrorMode>(chunk_layout: impl ChunkLayout, allocator: A) -> Result<Self, E>
    where
        A: Allocator,
    {
        Ok(Self {
            chunk: Cell::new(Chunk::from_allocated(AllocatedChunk::new_first::<E, A>(
                chunk_layout,
                &allocator,
            )?)),
            allocator: BaseAllocatorStorage::new(allocator),
        })
    }

    #[inline(always)]
    pub(crate) fn chunk(&self) -> Chunk<C> {
        self.chunk.get()
    }

    #[inline(always)]
    pub(crate) fn set_chunk(&self, chunk: Chunk<C>) {
        self.chunk.set(chunk);
    }

    #[inline(always)]
    pub(crate) fn align_to(&self, align: usize) {
        assert!(align.is_power_of_two() && align <= 16);

        if align > config!(min_align) {
            // a dummy chunk is always aligned
            if let Some(chunk) = self.chunk().as_allocated() {
                let pos = chunk.pos().addr().get();
                let addr = align_pos(config!(upwards), align, pos);
                unsafe { chunk.set_pos_addr(addr) };
            }
        }
    }
}

/// Checkpoints and reset
impl<const C: BumpConfig, A: Allocator> RawBump<C, A> {
    /// # Safety
    ///
    /// All safety conditions of `reset_to` must be satisfied.
    /// As well as `checkpoint.chunk.is_dummy()` must be false.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub(crate) unsafe fn reset_to_non_dummy_checkpoint(&self, checkpoint: Checkpoint) {
        debug_assert!(!checkpoint.chunk.is_dummy::<C>());

        // Check if the checkpoint belongs to this bump allocator.
        #[cfg(debug_assertions)]
        if !self.chunk().is_claimed() {
            let chunk = self
                .chunks()
                .small_to_big()
                .find(|chunk| chunk.as_ptr().addr() == checkpoint.chunk.as_ptr().addr())
                .expect("this checkpoint does not refer to any chunk in this bump allocator");

            let start = chunk.content_start().addr().get();
            let end = chunk.content_end().addr().get();
            let addr = checkpoint.address.get();

            assert!(
                addr >= start && addr <= end,
                "checkpoint address is not in the chunk's content range"
            );
        }

        unsafe {
            // Reset the chunk position of the checkpoint chunk.
            let ptr = checkpoint.chunk.as_ptr().with_addr(checkpoint.address).cast();
            AllocatedChunk::<C>::from_ptr(checkpoint.chunk.as_ptr()).set_pos(ptr);
            self.set_chunk(Chunk::from_ptr(checkpoint.chunk.as_ptr()));
        }
    }

    /// # Safety
    ///
    /// All safety conditions of `reset_to` must be satisfied.
    /// As well as `checkpoint.chunk.is_dummy()` must be true.
    #[cold]
    #[inline(never)]
    unsafe fn reset_to_dummy_checkpoint(&self, checkpoint: Checkpoint) {
        debug_assert!(checkpoint.chunk.is_dummy::<C>());

        if unlikely(config!(claimable) && checkpoint.chunk.is_claimed::<C>()) {
            // We do nothing if the checkpoint is claimed.
            // This state is reachable in safe code when a `BumpClaimGuard` is forgotten.
            return;
        }

        // Now the chunk must be const constructed, because it is the only dummy chunk
        // variant other than "claimed".
        debug_assert!(checkpoint.chunk.is_const_constructed::<C>());

        // If the checkpoint was created when the bump allocator had no allocated chunk
        // then the chunk pointer will point to the const constructed chunk.
        //
        // In such cases we reset the bump pointer to the very start of the very first chunk.
        //
        // SAFETY: nothing is allocated
        unsafe { self.reset_to_start() };
    }

    /// See [`BumpScope::reset_to_start`].
    #[inline(always)]
    pub(crate) unsafe fn reset_to_start(&self) {
        let Some(mut chunk) = self.chunk().as_allocated() else {
            return;
        };

        while let Some(prev) = chunk.prev() {
            chunk = prev;
        }

        chunk.reset();

        self.set_chunk(Chunk::from_allocated(chunk));
    }
}

/// Change config
impl<const C: BumpConfig, A: Allocator> RawBump<C, A> {
    #[inline]
    pub(crate) fn assert_valid_ref_change_config<const NEW_C: BumpConfig>(&self) {
        const_assert_matches_upwards::<C, NEW_C>();

        const_assert!(
            config!(NEW_C, min_align) == config!(min_align),
            "can't change `min_align` using `ref_change_config`"
        );

        // We can't change claimable because another shared reference can claim `self` at any time.
        const_assert!(
            config!(NEW_C, claimable) == config!(claimable),
            "can't change `claimable` using `ref_change_config`"
        );

        // Once a chunk has been allocated the bump will never return to a state where it had
        // no chunks (from a shared reference) (other than being replaced by a "claimed" dummy chunk).
        if unlikely(!config!(NEW_C, const_constructible) && self.chunk().as_allocated().is_none()) {
            error_mode::panic::unallocated();
        }
    }

    #[inline]
    pub(crate) fn assert_valid_mut_change_config<const NEW_C: BumpConfig>(&mut self) {
        const_assert_matches_upwards::<C, NEW_C>();

        const_assert!(
            config!(NEW_C, min_align) >= config!(min_align),
            "can't decrease `min_align` using `mut_change_config`"
        );

        const_assert!(
            config!(NEW_C, claimable) == config!(claimable),
            "can't change `claimable` using `mut_change_config`"
        );

        const_assert!(
            config!(NEW_C, const_constructible) == config!(const_constructible),
            "can't change `const_constructible` using `mut_change_config`"
        );

        self.align_to(config!(NEW_C, min_align));
    }
}

/// Miscellaneous
impl<const C: BumpConfig, A: Allocator> RawBump<C, A> {
    /// # Safety
    ///
    /// The caller must ensure that `self` isn't used while the clone is usable.
    pub(crate) unsafe fn clone_unchecked(&self) -> RawBump<C, A> {
        Self {
            chunk: self.chunk.clone(),
            allocator: self.allocator.create_ref(),
        }
    }

    #[inline]
    pub(crate) fn make_allocated<E: ErrorMode>(&self) -> Result<(), E> {
        match self.chunk().kind() {
            ChunkKind::Claimed => {
                cold_path();
                Err(E::claimed())
            }
            ChunkKind::ConstConstructed => {
                cold_path();
                let allocator = self.allocator();
                let chunk = Chunk::from_allocated(AllocatedChunk::new_first::<E, A>(ChunkSizeDefault, allocator)?);
                self.set_chunk(chunk);
                Ok(())
            }
            ChunkKind::Allocated(_) => Ok(()),
        }
    }

    #[inline]
    pub(crate) fn make_not_const_constructed<E: ErrorMode>(&self) -> Result<(), E> {
        if unlikely(self.chunk().is_unallocated()) {
            let allocator = self.allocator();
            let chunk = Chunk::from_allocated(AllocatedChunk::new_first::<E, A>(ChunkSizeDefault, allocator)?);
            self.set_chunk(chunk);
        }

        Ok(())
    }

    /// # Safety
    /// Must only be called from [`Bump::into_raw_parts`].
    #[inline]
    #[must_use]
    pub(crate) unsafe fn into_raw_parts(self) -> (NonNull<()>, A) {
        let ptr = self.chunk.get().as_ptr();
        // SAFETY: `Bump` does store the base allocator
        let alloc = unsafe { self.allocator.into_inner() };
        (ptr, alloc)
    }

    /// # Safety
    /// Must only be called from [`Bump::from_raw_parts`].
    #[inline]
    #[must_use]
    pub(crate) unsafe fn from_raw_parts(ptr: NonNull<()>, allocator: A) -> Self {
        Self {
            chunk: Cell::new(unsafe { Chunk::from_ptr(ptr.cast()) }),
            allocator: BaseAllocatorStorage::new(allocator),
        }
    }
}

/// Specialized allocation methods
impl<const C: BumpConfig, A: Allocator> RawBump<C, A> {
    /// Returns a pointer range.
    /// The start and end pointers are aligned.
    /// But `end - start` is *not* a multiple of `size_of::<T>()`.
    /// So `end.offset_from_unsigned(start)` may not be used!
    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn prepare_allocation_range<B: ErrorMode, T>(&self, cap: usize) -> Result<Range<NonNull<T>>, B> {
        let Ok(layout) = ArrayLayout::array::<T>(cap) else {
            return Err(B::capacity_overflow());
        };

        let range = match self.chunk().prepare_allocation_range(layout) {
            Some(ptr) => ptr,
            None => self.prepare_allocation_range_in_another_chunk(layout)?,
        };

        Ok(range.start.cast::<T>()..range.end.cast::<T>())
    }
}

/// Allocation slow paths
impl<const C: BumpConfig, A: Allocator> RawBump<C, A> {
    /// Allocation slow path.
    /// The active chunk must *not* have space for `layout`.
    #[cold]
    #[inline(never)]
    pub(crate) fn alloc_in_another_chunk<E: ErrorMode>(&self, layout: Layout) -> Result<NonNull<u8>, E> {
        unsafe { self.in_another_chunk(CustomLayout(layout), Chunk::alloc) }
    }

    #[cold]
    #[inline(never)]
    #[cfg(feature = "alloc")]
    pub(crate) fn alloc_sized_in_another_chunk<E: ErrorMode, T>(&self) -> Result<NonNull<u8>, E> {
        self.alloc_in_another_chunk(Layout::new::<T>())
    }

    #[cold]
    #[inline(never)]
    #[cfg(feature = "alloc")]
    pub(crate) fn alloc_slice_in_another_chunk<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<u8>, E> {
        let Ok(layout) = Layout::array::<T>(len) else {
            return Err(E::capacity_overflow());
        };

        self.alloc_in_another_chunk(layout)
    }

    #[cold]
    #[inline(never)]
    #[cfg(feature = "alloc")]
    pub(crate) fn prepare_allocation_in_another_chunk<E: ErrorMode, T>(&self) -> Result<NonNull<u8>, E> {
        let layout = CustomLayout(Layout::new::<T>());
        unsafe { self.in_another_chunk(layout, Chunk::prepare_allocation) }
    }

    #[cold]
    #[inline(never)]
    #[cfg(feature = "alloc")]
    fn prepare_allocation_range_in_another_chunk<E: ErrorMode>(&self, layout: ArrayLayout) -> Result<Range<NonNull<u8>>, E> {
        unsafe { self.in_another_chunk(layout, Chunk::prepare_allocation_range) }
    }

    /// # Safety
    ///
    /// `f` on the new chunk created by `RawChunk::append_for` with the layout `layout` must return `Some`.
    #[inline(always)]
    pub(crate) unsafe fn in_another_chunk<E: ErrorMode, R, L: LayoutProps>(
        &self,
        layout: L,
        mut f: impl FnMut(Chunk<C>, L) -> Option<R>,
    ) -> Result<R, E>
    where
        A: Allocator,
    {
        let new_chunk: AllocatedChunk<C> = match self.chunk().kind() {
            ChunkKind::Claimed => Err(E::claimed()),
            ChunkKind::ConstConstructed => {
                let allocator = self.allocator();
                let size = ChunkSizeCapacityFirst(*layout);
                AllocatedChunk::new_first::<E, A>(size, allocator)
            }
            ChunkKind::Allocated(mut chunk) => {
                while let Some(next_chunk) = chunk.next() {
                    chunk = next_chunk;

                    // We don't reset the chunk position when we leave a scope, so we need to do it here.
                    chunk.reset();

                    self.set_chunk(Chunk::from_allocated(chunk));

                    if let Some(ptr) = f(Chunk::from_allocated(chunk), layout) {
                        return Ok(ptr);
                    }
                }

                // there is no chunk that fits, we need a new chunk
                AllocatedChunk::new_non_first(*layout, chunk, self.allocator())
            }
        }?;

        self.set_chunk(Chunk::from_allocated(new_chunk));

        match f(Chunk::from_allocated(new_chunk), layout) {
            Some(ptr) => Ok(ptr),
            _ => {
                // SAFETY: We just appended a chunk for that specific layout, it must have enough space.
                // We don't panic here so we don't produce any panic code when using `try_` apis.
                // We check for that in `test-no-panic`.
                unsafe { core::hint::unreachable_unchecked() }
            }
        }
    }
}

unsafe impl<const C: BumpConfig, A: Allocator> Allocator for RawBump<C, A> {
    #[inline(always)]
    fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        allocator_impl::allocate(self, layout)
    }

    #[inline(always)]
    unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
        unsafe { allocator_impl::deallocate(self, ptr, layout) };
    }

    #[inline(always)]
    fn allocate_zeroed(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        let ptr = self.allocate(layout)?;
        // SAFETY: `alloc` returns a valid memory block
        unsafe { ptr.cast::<u8>().write_bytes(0, ptr.len()) }
        Ok(ptr)
    }

    #[inline(always)]
    unsafe fn grow(&self, ptr: NonNull<u8>, old_layout: Layout, new_layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        unsafe { allocator_impl::grow(self, ptr, old_layout, new_layout) }
    }

    #[inline(always)]
    unsafe fn grow_zeroed(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        unsafe { allocator_impl::grow_zeroed(self, ptr, old_layout, new_layout) }
    }

    #[inline(always)]
    unsafe fn shrink(&self, ptr: NonNull<u8>, old_layout: Layout, new_layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        unsafe { allocator_impl::shrink(self, ptr, old_layout, new_layout) }
    }
}

/// Implementations for [`RawBumpAllocator`].
///
/// [`RawBumpAllocator`]: crate::traits::BumpAllocator
impl<const C: BumpConfig, A: Allocator> RawBump<C, A> {
    #[inline(always)]
    pub(crate) fn raw_alloc<E: ErrorMode>(&self, layout: Layout) -> Result<NonNull<u8>, E> {
        match self.chunk().alloc(CustomLayout(layout)) {
            Some(ptr) => Ok(ptr),
            None => self.alloc_in_another_chunk(layout),
        }
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    pub(crate) fn raw_alloc_sized<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
        let layout = const {
            match SizedLayout::new::<T>().increase_align(config!(min_align)) {
                Ok(ok) => ok,
                Err(_) => panic!("failed to construct sized layout with min_align"),
            }
        };

        match self.chunk().alloc(layout) {
            Some(ptr) => Ok(ptr.cast()),
            None => match self.alloc_sized_in_another_chunk::<E, T>() {
                Ok(ptr) => Ok(ptr.cast()),
                Err(err) => Err(err),
            },
        }
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    pub(crate) fn raw_alloc_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<T>, E> {
        let Ok(layout) = ArrayLayout::array::<T>(len) else {
            return Err(E::capacity_overflow());
        };

        match self.chunk().alloc(layout) {
            Some(ptr) => Ok(ptr.cast()),
            None => match self.alloc_slice_in_another_chunk::<E, T>(len) {
                Ok(ptr) => Ok(ptr.cast()),
                Err(err) => Err(err),
            },
        }
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    pub(crate) fn raw_alloc_slice_for<E: ErrorMode, T>(&self, slice: &[T]) -> Result<NonNull<T>, E> {
        let layout = ArrayLayout::for_value(slice);

        match self.chunk().alloc(layout) {
            Some(ptr) => Ok(ptr.cast()),
            None => match self.alloc_slice_in_another_chunk::<E, T>(slice.len()) {
                Ok(ptr) => Ok(ptr.cast()),
                Err(err) => Err(err),
            },
        }
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    pub(crate) fn raw_prepare_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<[T]>, E> {
        let range = self.prepare_allocation_range::<E, T>(len)?;

        // NB: We can't use `offset_from_unsigned`, because the size is not a multiple of `T`'s.
        let cap = unsafe { range.end.byte_offset_from_unsigned(range.start) } / T::SIZE;

        let ptr = if config!(upwards) {
            range.start
        } else {
            unsafe { range.end.sub(cap) }
        };

        Ok(NonNull::slice_from_raw_parts(ptr, cap))
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    pub(crate) unsafe fn raw_commit_slice<T>(&self, ptr: NonNull<T>, len: usize, cap: usize) -> NonNull<[T]> {
        unsafe {
            // SAFETY: successful `spec_prepare_slice` guarantees an allocated chunk
            let chunk = self.chunk().as_allocated_unchecked();
            let end = ptr.add(len);

            if config!(upwards) {
                chunk.set_pos_addr_and_align_from(end.addr().get(), T::ALIGN);
                NonNull::slice_from_raw_parts(ptr, len)
            } else {
                let dst_end = ptr.add(cap);
                let dst = dst_end.sub(len);
                ptr.copy_to(dst, len);
                chunk.set_pos_addr_and_align_from(dst.addr().get(), T::ALIGN);
                NonNull::slice_from_raw_parts(dst, len)
            }
        }
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    pub(crate) unsafe fn raw_shrink_slice<T>(&self, ptr: NonNull<T>, old_len: usize, new_len: usize) -> Option<NonNull<T>> {
        if !config!(shrinks) {
            return None;
        }

        let old_ptr = ptr.cast::<u8>();
        let old_size = old_len * T::SIZE; // we already allocated that amount so this can't overflow
        let new_size = new_len * T::SIZE; // its less than the capacity so this can't overflow

        // Adapted from `Allocator::shrink`.
        unsafe {
            let chunk = self.chunk();

            let is_last = if config!(upwards) {
                old_ptr.as_ptr().add(old_size) == chunk.pos().as_ptr()
            } else {
                old_ptr == chunk.pos()
            };

            // if that's not the last allocation, there is nothing we can do
            if !is_last {
                return None;
            }

            // `is_last` is true, which guarantees a non-dummy, see `allocator_impl::is_last`
            let chunk = chunk.as_allocated_unchecked();

            if config!(upwards) {
                let end = old_ptr.addr().get() + new_size;

                // Up-aligning a pointer inside a chunk by `MIN_ALIGN` never overflows.
                let new_pos = up_align_usize_unchecked(end, config!(min_align));

                chunk.set_pos_addr(new_pos);
                Some(old_ptr.cast())
            } else {
                let old_addr = old_ptr.addr();
                let old_addr_old_end = NonZeroUsize::new_unchecked(old_addr.get() + old_size);

                let new_addr = bump_down(old_addr_old_end, new_size, T::ALIGN.max(config!(min_align)));
                let new_addr = NonZeroUsize::new_unchecked(new_addr);
                let new_ptr = old_ptr.with_addr(new_addr);

                old_ptr.copy_to(new_ptr, new_size);

                chunk.set_pos(new_ptr);
                Some(new_ptr.cast())
            }
        }
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    pub(crate) fn raw_prepare_sized_allocation<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
        match self.chunk().prepare_allocation(SizedLayout::new::<T>()) {
            Some(ptr) => Ok(ptr.cast()),
            None => match self.prepare_allocation_in_another_chunk::<E, T>() {
                Ok(ptr) => Ok(ptr.cast()),
                Err(err) => Err(err),
            },
        }
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    pub(crate) fn raw_pos(&self) -> NonNull<u8> {
        self.chunk().pos()
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    pub(crate) unsafe fn raw_set_pos(&self, addr: usize) {
        // SAFETY: callee must guarantee that the chunk is allocated
        unsafe { self.chunk().as_allocated_unchecked().set_pos_addr(addr) };
    }
}

/// Implementations for [`BumpAllocator`].
///
/// [`BumpAllocator`]: crate::traits::BumpAllocator
impl<const C: BumpConfig, A: Allocator> RawBump<C, A> {
    #[inline(always)]
    pub(crate) fn begin_scope<E: ErrorMode>(&self) -> Result<BumpScopeGuard<'_, C, A>, E> {
        BumpScopeGuard::new_claim(self)
    }

    #[inline(always)]
    pub(crate) fn allocated(&self) -> usize {
        self.chunks().allocated()
    }

    #[inline(always)]
    pub(crate) fn chunks(&self) -> Chunks<'_, C> {
        Chunks::from_raw_chunk(self.chunk())
    }

    #[inline(always)]
    pub(crate) fn is_claimed(&self) -> bool {
        self.chunk().is_claimed()
    }

    #[inline(always)]
    pub(crate) fn allocator(&self) -> &A {
        &self.allocator
    }

    #[inline(always)]
    pub(crate) fn reserve<E: ErrorMode>(&self, additional: usize) -> Result<(), E> {
        let chunk = self.chunk();

        match chunk.kind() {
            ChunkKind::Claimed => Err(E::claimed()),
            ChunkKind::ConstConstructed => {
                let Ok(layout) = Layout::from_size_align(additional, 1) else {
                    return Err(E::capacity_overflow());
                };

                let allocator = self.allocator();
                let size = ChunkSizeCapacityFirst(layout);
                let chunk = AllocatedChunk::new_first::<E, A>(size, allocator)?;
                self.set_chunk(Chunk::from_allocated(chunk));
                Ok(())
            }
            ChunkKind::Allocated(mut chunk) => {
                let mut additional = additional;

                if let Some(rest) = additional.checked_sub(chunk.remaining()) {
                    additional = rest;
                } else {
                    return Ok(());
                }

                while let Some(next) = chunk.next() {
                    chunk = next;

                    if let Some(rest) = additional.checked_sub(chunk.capacity()) {
                        additional = rest;
                    } else {
                        return Ok(());
                    }
                }

                if additional == 0 {
                    return Ok(());
                }

                let Ok(layout) = Layout::from_size_align(additional, 1) else {
                    return Err(E::capacity_overflow());
                };

                AllocatedChunk::new_non_first(layout, chunk, self.allocator()).map(drop)
            }
        }
    }

    #[inline(always)]
    pub(crate) fn checkpoint(&self) -> Checkpoint {
        Checkpoint::new(self.chunk())
    }

    #[inline]
    pub(crate) unsafe fn reset_to(&self, checkpoint: Checkpoint) {
        // The safety conditions say that we don't have to worry about a dummy chunk ("bump allocator with no chunks")
        // when the current bump allocator is neither const constructible nor claimable.
        let is_dummy_checkpoint = (config!(const_constructible) || config!(claimable)) && checkpoint.chunk.is_dummy::<C>();

        if unlikely(is_dummy_checkpoint) {
            unsafe { self.reset_to_dummy_checkpoint(checkpoint) }
        } else {
            unsafe { self.reset_to_non_dummy_checkpoint(checkpoint) }
        }
    }
}

/// Implementations for [`MutBumpAllocator`].
///
/// [`MutBumpAllocator`]: crate::traits::MutBumpAllocator
impl<const C: BumpConfig, A: Allocator> RawBump<C, A> {
    #[inline(always)]
    pub(crate) fn mut_begin_scope<E: ErrorMode>(&mut self) -> Result<BumpScopeGuard<'_, C, A>, E> {
        BumpScopeGuard::new_mut(self)
    }

    #[inline(always)]
    pub(crate) fn scope_by_value<E: ErrorMode>(&mut self) -> Result<BumpScope<'_, C, A>, E> {
        self.make_not_const_constructed()?;

        let scope = BumpScope::from_raw_mut(self);

        // SAFETY: `scope` can't be used by the virtue of us holding a mutable reference
        unsafe { Ok(scope.clone_unchecked()) }
    }
}

/// Implementations for [`BumpAllocatorScope`].
///
/// [`BumpAllocatorScope`]: crate::traits::BumpAllocatorScope
impl<const C: BumpConfig, A: Allocator> RawBump<C, A> {
    /// # Safety
    /// Allocations must stay valid for the lifetime of `'a`.
    pub(crate) unsafe fn claim<'a>(&self) -> BumpClaimGuard<'_, 'a, C, A> {
        let scope = BumpScope::from_raw_ref(self);

        // SAFETY: our caller must uphold the safety conditions
        let scope = unsafe { scope.change_lifetime() };

        BumpClaimGuard::new(scope)
    }
}
