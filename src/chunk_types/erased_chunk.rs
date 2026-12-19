use core::{cell::Cell, fmt, mem::transmute, ptr::NonNull};

use crate::{
    chunk_types::{Chunk, DummyChunk},
    config::BumpConfig,
};

#[repr(C, align(16))]
struct Header {
    pos: Cell<NonNull<u8>>,
    end: NonNull<u8>,
}

#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct ErasedChunk {
    header: NonNull<Header>,
}

impl ErasedChunk {
    pub(crate) const INVALID: Self = Self {
        header: NonNull::dangling(),
    };

    #[inline(always)]
    pub(crate) fn as_ptr(self) -> NonNull<()> {
        self.header.cast()
    }

    #[expect(unused)]
    pub(crate) fn end(self) -> NonNull<u8> {
        unsafe { self.header.as_ref() }.end
    }

    #[inline(always)]
    pub(crate) fn is_dummy<const C: BumpConfig>(self) -> bool {
        // FIXME(perf): make this a single comparison
        self.is_const_constructed::<C>() | self.is_borrowed_by_child::<C>()
    }

    #[inline(always)]
    pub(crate) fn is_const_constructed<const C: BumpConfig>(self) -> bool {
        self.as_ptr() == DummyChunk::<C>::CONST_CONSTRUCTED.as_ptr()
    }

    #[inline(always)]
    pub(crate) fn is_borrowed_by_child<const C: BumpConfig>(self) -> bool {
        self.as_ptr() == DummyChunk::<C>::BORROWED.as_ptr()
    }

    #[inline(always)]
    pub(crate) fn erase<const C: BumpConfig>(chunk: Chunk<C>) -> Self {
        unsafe { transmute(chunk) }
    }
}

impl fmt::Debug for ErasedChunk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.header, f)
    }
}
