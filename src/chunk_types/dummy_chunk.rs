//! NB: we mustn't compare the `BORROWED` or `CONST_CONSTRUCTED` directly, since there might be multiple instances of the `Header` because
//! a `const` can be evaluated multiple times. We must compare the `pos` to `BORROWED_POS` etc. to find out whether it's a borrowed chunk.

use core::ptr::{self, NonNull};

use crate::{
    chunk_types::dummy_memory_region::{DUMMY_POS, DUMMY_POS_MINUS_16, DUMMY_POS_PLUS_16},
    config::{BumpConfig, config},
    util::{const_assert, down_align_usize},
};

#[repr(C, align(16))]
struct Header {
    pos: NonNull<u8>,
    end: NonNull<u8>,
}

/// SAFETY: we don't modify the dummy chunk headers
unsafe impl Sync for Header {}

const DUMMY_ALIGNMENT: usize = 64;

#[repr(C, align(64))]
struct Dummies {
    borrowed_upwards: Header,
    borrowed_downwards: Header,
    const_constructed_upwards: Header,
    const_constructed_downwards: Header,
}

const DUMMY_UPWARDS: Header = Header {
    pos: DUMMY_POS,
    end: DUMMY_POS_MINUS_16,
};

const DUMMY_DOWNWARDS: Header = Header {
    pos: DUMMY_POS,
    end: DUMMY_POS_PLUS_16,
};

static DUMMIES: Dummies = Dummies {
    borrowed_upwards: DUMMY_UPWARDS,
    borrowed_downwards: DUMMY_DOWNWARDS,
    const_constructed_upwards: DUMMY_UPWARDS,
    const_constructed_downwards: DUMMY_DOWNWARDS,
};

pub(crate) fn is_dummy_chunk(ptr: NonNull<()>) -> bool {
    // required for the downwards alignment to result in the same address as DUMMIES
    const_assert!(size_of::<Dummies>() <= DUMMY_ALIGNMENT);
    let addr = ptr.addr().get();
    down_align_usize(addr, DUMMY_ALIGNMENT) == ptr::from_ref(&DUMMIES).addr()
}

#[repr(transparent)]
#[derive(Clone, Copy)]
pub(crate) struct DummyChunk<const C: BumpConfig> {
    header: NonNull<Header>,
}

impl<const C: BumpConfig> DummyChunk<C> {
    pub(crate) const BORROWED: Self = Self {
        header: NonNull::from_ref(if config!(upwards) {
            &DUMMIES.borrowed_upwards
        } else {
            &DUMMIES.borrowed_downwards
        }),
    };

    pub(crate) const CONST_CONSTRUCTED: Self = Self {
        header: NonNull::from_ref(if config!(upwards) {
            &DUMMIES.const_constructed_upwards
        } else {
            &DUMMIES.const_constructed_downwards
        }),
    };

    #[inline(always)]
    pub(crate) fn as_ptr(self) -> NonNull<()> {
        self.header.cast()
    }
}
