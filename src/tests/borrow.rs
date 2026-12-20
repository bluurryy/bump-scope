use std::{
    alloc::{AllocError, Allocator, Layout},
    panic::{AssertUnwindSafe, UnwindSafe},
    ptr::NonNull,
    string::String,
};

use crate::{Bump, tests::up_and_down, traits::RawBumpAllocator};

up_and_down! {
    const C: BumpConfig = DEFAULT_C;

    #[test]
    fn api_fails_on_borrowed_bump() {
        trait Whatever {}
        impl<T: ?Sized> Whatever for T {}

        #[expect(clippy::needless_pass_by_value)]
        fn expect_err(result: Result<impl Whatever, AllocError>) {
            assert!(result.is_err());
        }

        fn expect_panic<R>(f: impl FnMut() -> R) {
            match catch(AssertUnwindSafe(f)) {
                Ok(_) => panic!("expected panic"),
                Err(err) => {
                    assert!(err == "bump allocator is borrowed", "wrong panic message: {err}");
                }
            }
        }

        let bump = Bump::<C>::new();
        let mut boxed = bump.alloc::<[u8; 2]>([1, 2]).into_boxu();
        let ptr = NonNull::new(boxed.as_mut_ptr()).unwrap().cast::<u8>();

        let original_allocated = 2;
        assert_eq!(bump.allocated(), original_allocated);

        let guard = bump.begin_scope();

        // Allocator
        {
            // allocate
            expect_err(bump.allocate(Layout::new::<()>()));
            expect_err(bump.allocate(Layout::new::<u8>()));

            // allocate_zeroed
            expect_err(bump.allocate_zeroed(Layout::new::<()>()));
            expect_err(bump.allocate_zeroed(Layout::new::<u8>()));

            // grow
            expect_err(unsafe { bump.grow(ptr, Layout::new::<[u8; 2]>(), Layout::new::<[u8; 3]>()) });

            // grow_zeroed
            expect_err(unsafe { bump.grow_zeroed(ptr, Layout::new::<[u8; 2]>(), Layout::new::<[u8; 3]>()) });

            // shrink
            // doesn't error, but will just return the old ptr and len
            let new_ptr = unsafe { bump.shrink(ptr, Layout::new::<[u8; 2]>(), Layout::new::<[u8; 1]>()).unwrap() };
            assert_eq!(new_ptr.len(), 2);
            assert_eq!(ptr, new_ptr.cast());
            assert_eq!(guard.allocated(), original_allocated);

            // deallocate
            // doesn't do anything
            unsafe { bump.deallocate(ptr, Layout::new::<[u8; 2]>()) };
            assert_eq!(guard.allocated(), original_allocated);
        }

        // raw
        {
            // allocate_layout
            expect_panic(|| bump.raw_alloc::<!>(Layout::new::<()>()));
            expect_panic(|| bump.raw_alloc::<!>(Layout::new::<u8>()));
            expect_err(bump.raw_alloc::<AllocError>(Layout::new::<()>()));
            expect_err(bump.raw_alloc::<AllocError>(Layout::new::<u8>()));

            // allocate sized
            expect_panic(|| bump.raw_alloc_sized::<!, ()>());
            expect_panic(|| bump.raw_alloc_sized::<!, u8>());
            expect_err(bump.raw_alloc_sized::<AllocError, ()>());
            expect_err(bump.raw_alloc_sized::<AllocError, u8>());

            // allocate slice
            expect_panic(|| bump.raw_alloc_slice::<!, ()>(123));
            expect_panic(|| bump.raw_alloc_slice::<!, u8>(0));
            expect_panic(|| bump.raw_alloc_slice::<!, u8>(1));
            expect_err(bump.raw_alloc_slice::<AllocError, ()>(123));
            expect_err(bump.raw_alloc_slice::<AllocError, u8>(0));
            expect_err(bump.raw_alloc_slice::<AllocError, u8>(1));

            // allocate slice for
            expect_panic(|| bump.raw_alloc_slice_for::<!, ()>(&[(), (), ()]));
            expect_panic(|| bump.raw_alloc_slice_for::<!, u8>(&[]));
            expect_panic(|| bump.raw_alloc_slice_for::<!, u8>(&[1]));
            expect_err(bump.raw_alloc_slice_for::<AllocError, ()>(&[(), (), ()]));
            expect_err(bump.raw_alloc_slice_for::<AllocError, u8>(&[]));
            expect_err(bump.raw_alloc_slice_for::<AllocError, u8>(&[1]));

            // shrink slice
            assert!(unsafe { bump.raw_shrink_slice(ptr, 2, 1) }.is_none());

            // dealloc
            drop(extra::box_replace_allocator(boxed, &bump));
            assert_eq!(guard.allocated(), original_allocated);

            // reserve
            expect_panic(|| bump.reserve(123));
            expect_err(bump.try_reserve(123));
        }

        drop(guard);
        _ = bump.alloc_str("okey dokey");
        drop(bump);
    }
}

fn catch<F: FnOnce() -> R + UnwindSafe, R>(f: F) -> Result<R, String> {
    match std::panic::catch_unwind(f) {
        Ok(r) => Ok(r),
        Err(err) => {
            if let Some(&err) = err.downcast_ref::<&str>() {
                return Err(err.into());
            }

            if let Some(err) = err.downcast_ref::<String>() {
                return Err(err.into());
            }

            Err("panicked".into())
        }
    }
}
