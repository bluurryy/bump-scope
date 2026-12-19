//! NB: we mustn't compare the `BORROWED` or `CONST_CONSTRUCTED` directly, since there might be multiple instances of the `Header` because
//! a `const` can be evaluated multiple times. We must compare the `pos` to `BORROWED_POS` etc. to find out whether it's a borrowed chunk.

use core::ptr::NonNull;

use crate::{
    chunk_types::dummy_memory_region::{DUMMY_POS, DUMMY_POS_MINUS_16, DUMMY_POS_PLUS_16},
    config::{BumpConfig, config},
};

#[repr(C, align(16))]
struct Header {
    pos: NonNull<u8>,
    end: NonNull<u8>,
}

/// SAFETY: we don't modify the dummy chunk headers
unsafe impl Sync for Header {}

const DUMMY_UPWARDS: Header = Header {
    pos: DUMMY_POS,
    end: DUMMY_POS_MINUS_16,
};

const DUMMY_DOWNWARDS: Header = Header {
    pos: DUMMY_POS,
    end: DUMMY_POS_PLUS_16,
};

static BORROWED_UPWARDS: Header = DUMMY_UPWARDS;
static BORROWED_DOWNWARDS: Header = DUMMY_DOWNWARDS;
static CONST_CONSTRUCTED_UPWARDS: Header = DUMMY_UPWARDS;
static CONST_CONSTRUCTED_DOWNWARDS: Header = DUMMY_DOWNWARDS;

#[repr(transparent)]
#[derive(Clone, Copy)]
pub(crate) struct DummyChunk<const C: BumpConfig> {
    header: NonNull<Header>,
}

impl<const C: BumpConfig> DummyChunk<C> {
    pub(crate) const BORROWED: Self = Self {
        header: NonNull::from_ref(if config!(upwards) {
            &BORROWED_UPWARDS
        } else {
            &BORROWED_DOWNWARDS
        }),
    };

    pub(crate) const CONST_CONSTRUCTED: Self = Self {
        header: NonNull::from_ref(if config!(upwards) {
            &CONST_CONSTRUCTED_UPWARDS
        } else {
            &CONST_CONSTRUCTED_DOWNWARDS
        }),
    };

    #[inline(always)]
    pub(crate) fn as_ptr(self) -> NonNull<()> {
        self.header.cast()
    }
}
