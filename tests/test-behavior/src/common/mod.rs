mod disaligning_allocator;
mod expect_leaks;
mod instrumented_allocator;
mod test_wrap;

use std::{
    alloc::{AllocError, Allocator, Layout},
    any::Any,
    boxed::Box,
    string::{String, ToString},
};

use bump_scope::{AsBumpScope, config::BumpConfig};
pub(crate) use disaligning_allocator::DisaligningAllocator;
pub(crate) use expect_leaks::ExpectLeaks;
pub(crate) use instrumented_allocator::InstrumentedAllocator;
pub(crate) use test_wrap::TestWrap;

type Result<T = (), E = AllocError> = core::result::Result<T, E>;

macro_rules! up_and_down {
    ($($tt:tt)*) => {
        mod upwards {
            #[allow(unused_imports)]
            use super::*;

            #[allow(unused_imports)]
            use bump_scope::{
                config::{BumpConfig, BumpConfigBuilder},
                BumpAllocator, MutBumpAllocator, BumpAllocatorScope,
                AsBumpScope,
                extra
            };

            const DEFAULT_C: BumpConfig = BumpConfigBuilder::new()
                .upwards(true)
                .build();

            $($tt)*
        }

        mod downwards {
            #[allow(unused_imports)]
            use super::*;

            #[allow(unused_imports)]
            use bump_scope::{
                config::{BumpConfig, BumpConfigBuilder},
                BumpAllocator, MutBumpAllocator, BumpAllocatorScope,
                AsBumpScope,
                extra
            };

            const DEFAULT_C: BumpConfig = BumpConfigBuilder::new()
                .upwards(false)
                .build();

            $($tt)*
        }
    };
}

pub(crate) use up_and_down;

pub(crate) fn expect_no_panic<T>(result: Result<T, Box<dyn Any + Send>>) -> T {
    match result {
        Ok(value) => value,
        Err(payload) => unexpected_panic(payload),
    }
}

#[expect(clippy::match_wild_err_arm)]
fn unexpected_panic(payload: Box<dyn Any + Send>) -> ! {
    match panic_payload_string(payload) {
        Ok(msg) => panic!("unexpected panic: {msg}"),
        Err(_) => panic!("unexpected panic (no message)"),
    }
}

fn panic_payload_string(payload: Box<dyn Any + Send>) -> Result<String, Box<dyn Any + Send>> {
    let payload = match payload.downcast::<&'static str>() {
        Ok(string) => return Ok(string.to_string()),
        Err(payload) => payload,
    };

    let payload = match payload.downcast::<String>() {
        Ok(string) => return Ok(*string),
        Err(payload) => payload,
    };

    Err(payload)
}

pub(crate) fn allocate_another_chunk<const C: BumpConfig>(bump: impl AsBumpScope<C>, dummy_size: usize) {
    let bump = bump.as_bump_scope();
    let start_chunks = bump.stats().count();

    // fill the existing chunk if there is one
    let remaining = bump.stats().remaining();
    if remaining != 0 {
        bump.allocate(Layout::from_size_align(remaining, 1).unwrap()).unwrap();
    }
    assert_eq!(bump.stats().count(), start_chunks);

    bump.allocate(Layout::from_size_align(dummy_size, 1).unwrap()).unwrap();
    assert_eq!(bump.stats().count(), start_chunks + 1);
    assert_eq!(bump.stats().current_chunk().unwrap().allocated(), dummy_size);
}
