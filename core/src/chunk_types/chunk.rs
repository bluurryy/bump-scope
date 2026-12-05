use core::{cell::Cell, mem::transmute, num::NonZeroUsize, ops::Range, ptr::NonNull};

use crate::{
    bumping::{BumpProps, BumpUp, bump_down, bump_prepare_down, bump_prepare_up, bump_up},
    chunk_types::{AllocatedChunk, CLAIMED_POS, CONST_CONSTRUCTED_POS, DummyChunk, dummy_memory_region},
    config::{BumpConfig, config},
    layout::LayoutProps,
};

#[repr(C, align(16))]
struct Header {
    pos: Cell<NonNull<u8>>,
    end: NonNull<u8>,
}

#[repr(transparent)]
#[derive(Clone, Copy)]
pub(crate) struct Chunk<const C: BumpConfig> {
    header: NonNull<Header>,
}

impl<const C: BumpConfig> Chunk<C> {
    pub(crate) const CLAIMED: Self = Self::from_dummy(DummyChunk::CLAIMED);
    pub(crate) const CONST_CONSTRUCTED: Self = Self::from_dummy(DummyChunk::CONST_CONSTRUCTED);

    #[inline(always)]
    pub(crate) fn as_ptr(self) -> NonNull<()> {
        self.header.cast()
    }

    #[inline(always)]
    pub(crate) fn pos(self) -> NonNull<u8> {
        unsafe { self.header.as_ref() }.pos.get()
    }

    #[inline(always)]
    pub(crate) fn set_pos(self, addr: NonZeroUsize) {
        let ptr = self.header.cast::<u8>().with_addr(addr);
        unsafe { self.header.as_ref() }.pos.set(ptr);
    }

    #[inline(always)]
    pub(crate) unsafe fn from_ptr(header: NonNull<()>) -> Self {
        Self { header: header.cast() }
    }

    #[inline(always)]
    pub(crate) const fn from_allocated(chunk: AllocatedChunk<C>) -> Self {
        unsafe { transmute(chunk) }
    }

    #[inline(always)]
    pub(crate) const fn from_dummy(chunk: DummyChunk<C>) -> Self {
        unsafe { transmute(chunk) }
    }

    #[inline(always)]
    #[expect(unused)]
    pub(crate) fn is_dummy(self) -> bool {
        dummy_memory_region::is_dummy_pos(self.pos().addr().get())
    }

    #[inline(always)]
    pub(crate) fn is_unallocated(self) -> bool {
        config!(const_constructible) && self.pos() == CONST_CONSTRUCTED_POS
    }

    #[inline(always)]
    pub(crate) fn is_claimed(self) -> bool {
        config!(claimable) && self.pos() == CLAIMED_POS
    }

    #[inline(always)]
    pub(crate) fn kind(self) -> ChunkKind<C> {
        unsafe {
            if self.is_unallocated() {
                ChunkKind::ConstConstructed
            } else if self.is_claimed() {
                ChunkKind::Claimed
            } else {
                ChunkKind::Allocated(transmute::<Chunk<C>, AllocatedChunk<C>>(self))
            }
        }
    }

    #[inline(always)]
    pub(crate) fn as_allocated(self) -> Option<AllocatedChunk<C>> {
        match self.kind() {
            ChunkKind::Claimed | ChunkKind::ConstConstructed => None,
            ChunkKind::Allocated(chunk) => Some(chunk),
        }
    }

    #[inline(always)]
    pub(crate) unsafe fn as_allocated_unchecked(self) -> AllocatedChunk<C> {
        debug_assert!(matches!(self.kind(), ChunkKind::Allocated(_)));
        unsafe { transmute(self) }
    }

    /// Attempts to allocate a block of memory.
    ///
    /// On success, returns a [`NonNull<u8>`] meeting the size and alignment guarantees of `layout`.
    #[inline(always)]
    pub(crate) fn alloc(self, layout: impl LayoutProps) -> Option<NonNull<u8>> {
        let props = self.bump_props(layout);

        let ptr = if config!(upwards) {
            let BumpUp { new_pos, ptr } = bump_up(props)?;

            // SAFETY: allocations never succeed for a dummy chunk
            unsafe {
                let chunk = self.as_allocated_unchecked();
                chunk.set_pos_addr(new_pos);
                chunk.content_ptr_from_addr(ptr)
            }
        } else {
            let ptr = bump_down(props)?;

            // SAFETY: allocations never succeed for a dummy chunk
            unsafe {
                let chunk = self.as_allocated_unchecked();
                chunk.set_pos_addr(ptr);
                chunk.content_ptr_from_addr(ptr)
            }
        };

        miri_promise_symbolic_alignment(ptr.as_ptr().cast(), layout.align());

        Some(ptr)
    }

    /// Prepares allocation for a block of memory.
    ///
    /// On success, returns a [`NonNull<u8>`] meeting the size and alignment guarantees of `layout`.
    ///
    /// This is like [`alloc`](Self::alloc), except that it won't change the bump pointer.
    #[inline(always)]
    pub(crate) fn prepare_allocation(self, layout: impl LayoutProps) -> Option<NonNull<u8>> {
        let props = self.bump_props(layout);

        let ptr = if config!(upwards) {
            bump_up(props)?.ptr
        } else {
            bump_down(props)?
        };

        // SAFETY: allocations never succeed for a dummy chunk
        let ptr = unsafe {
            let chunk = self.as_allocated_unchecked();
            chunk.content_ptr_from_addr(ptr)
        };

        miri_promise_symbolic_alignment(ptr.as_ptr().cast(), layout.align());

        Some(ptr)
    }

    /// Returns the rest of the capacity of the chunk.
    /// This does not change the position within the chunk.
    ///
    /// This is used in [`MutBumpVec`] where we mutably burrow bump access.
    /// In this case we do not want to update the bump pointer. This way
    /// neither reallocations (a new chunk) nor dropping needs to move the bump pointer.
    /// The bump pointer is only updated when we call [`into_slice`].
    ///
    /// - `range.start` and `range.end` are aligned.
    /// - `layout.size` must not be zero
    /// - `layout.size` must be a multiple of `layout.align`
    ///
    /// [`MutBumpVec`]: crate::MutBumpVec
    /// [`into_slice`]: crate::MutBumpVec::into_slice
    #[inline(always)]
    pub(crate) fn prepare_allocation_range(self, layout: impl LayoutProps) -> Option<Range<NonNull<u8>>> {
        let props = self.bump_props(layout);

        let range = if config!(upwards) {
            bump_prepare_up(props)
        } else {
            bump_prepare_down(props)
        }?;

        // SAFETY: allocations never succeed for a dummy chunk
        let ptrs = unsafe {
            let chunk = self.as_allocated_unchecked();
            chunk.content_ptr_from_addr_range(range)
        };

        miri_promise_symbolic_alignment(ptrs.start.as_ptr().cast(), layout.align());
        miri_promise_symbolic_alignment(ptrs.end.as_ptr().cast(), layout.align());

        Some(ptrs)
    }

    #[inline(always)]
    fn bump_props<L>(self, layout: L) -> BumpProps
    where
        L: LayoutProps,
    {
        let pos = self.pos().addr().get();
        let end = unsafe { self.header.as_ref() }.end.addr().get();

        let start = if config!(upwards) { pos } else { end };
        let end = if config!(upwards) { end } else { pos };

        #[cfg(debug_assertions)]
        if !matches!(self.kind(), ChunkKind::Allocated(_)) {
            assert!(start > end);
        }

        BumpProps {
            start,
            end,
            layout: *layout,
            min_align: config!(min_align),
            align_is_const: L::ALIGN_IS_CONST,
            size_is_const: L::SIZE_IS_CONST,
            size_is_multiple_of_align: L::SIZE_IS_MULTIPLE_OF_ALIGN,
        }
    }
}

pub(crate) enum ChunkKind<const C: BumpConfig> {
    Claimed,
    ConstConstructed,
    Allocated(AllocatedChunk<C>),
}

/// Miri doesn't understand how our bit twiddling aligns the pointer but we can promise it with this.
/// See <https://github.com/rust-lang/rust/pull/117840>
#[inline(always)]
fn miri_promise_symbolic_alignment(ptr: *const (), align: usize) {
    #[cfg(all(feature = "nightly", miri))]
    unsafe extern "Rust" {
        /// Miri-provided extern function to promise that a given pointer is properly aligned for
        /// "symbolic" alignment checks. Will fail if the pointer is not actually aligned or `align` is
        /// not a power of two. Has no effect when alignment checks are concrete (which is the default).
        unsafe fn miri_promise_symbolic_alignment(ptr: *const (), align: usize);
    }

    #[cfg(all(feature = "nightly", miri))]
    unsafe {
        miri_promise_symbolic_alignment(ptr, align);
    }

    #[cfg(not(all(feature = "nightly", miri)))]
    {
        _ = (ptr, align);
    }
}
