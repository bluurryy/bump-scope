use core::{alloc::Layout, mem::transmute, ptr::NonNull};

use crate::{
    bumping::{BumpProps, BumpUp, bump_down, bump_up},
    chunk_types::{AllocatedChunk, DummyChunk},
    config::{BumpConfig, config},
    layout::{CustomLayout, LayoutProps},
};

#[repr(C, align(16))]
struct Header {
    pos: NonNull<u8>,
    end: NonNull<u8>,
}

#[repr(transparent)]
#[derive(Clone, Copy)]
pub(crate) struct Chunk<const C: BumpConfig> {
    header: NonNull<Header>,
}

impl<const C: BumpConfig> Chunk<C> {
    pub(crate) const BORROWED: Self = Self::from_dummy(DummyChunk::BORROWED);
    pub(crate) const CONST_CONSTRUCTED: Self = Self::from_dummy(DummyChunk::CONST_CONSTRUCTED);

    #[inline(always)]
    pub(crate) fn as_ptr(self) -> NonNull<()> {
        self.header.cast()
    }

    #[inline(always)]
    pub(crate) fn pos(self) -> NonNull<u8> {
        unsafe { (&raw const (*self.header.as_ptr()).pos).read() }
    }

    #[inline(always)]
    pub(crate) fn end(self) -> NonNull<u8> {
        unsafe { (&raw const (*self.header.as_ptr()).end).read() }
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
    pub(crate) fn is_const_constructed(self) -> bool {
        self.as_ptr() == DummyChunk::<C>::CONST_CONSTRUCTED.as_ptr()
    }

    #[inline(always)]
    pub(crate) fn is_borrowed(self) -> bool {
        self.as_ptr() == DummyChunk::<C>::BORROWED.as_ptr()
    }

    #[inline(always)]
    pub(crate) fn kind(self) -> ChunkKind<C> {
        unsafe {
            if self.is_const_constructed() {
                ChunkKind::ConstConstructed
            } else if self.is_borrowed() {
                ChunkKind::Borrowed
            } else {
                ChunkKind::Allocated(transmute::<Chunk<C>, AllocatedChunk<C>>(self))
            }
        }
    }

    #[inline(always)]
    pub(crate) fn as_allocated(self) -> Option<AllocatedChunk<C>> {
        match self.kind() {
            ChunkKind::Borrowed | ChunkKind::ConstConstructed => None,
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

    /// Checks whether `alloc` would return `Some`, returning `true` in that case.
    #[inline(always)]
    pub(crate) fn can_fit(self, layout: Layout) -> bool {
        let props = self.bump_props(CustomLayout(layout));

        if config!(upwards) {
            bump_up(props).is_some()
        } else {
            bump_down(props).is_some()
        }
    }

    #[inline(always)]
    fn bump_props<L>(self, layout: L) -> BumpProps
    where
        L: LayoutProps,
    {
        let pos = self.pos().addr().get();
        let end = self.end().addr().get();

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
    Borrowed,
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
