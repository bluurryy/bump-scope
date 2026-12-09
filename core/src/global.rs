cfg_select! {
    feature = "alloc" => {
        pub(crate) use alloc::alloc::Global;
    }
    _ => {
        use core::{
            alloc::{Allocator, Layout},
            ptr::NonNull,
        };

        pub(crate) use GlobalStub as Global;

        #[derive(Default, Debug, Clone, Copy)]
        pub(crate) struct GlobalStub;

        unsafe impl Allocator for GlobalStub {
            fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, core::alloc::AllocError> {
                unimplemented!(
                    "this `Global` type is just a placeholder since the \"alloc\" feature of `bump-scope-core` is not active"
                )
            }

            unsafe fn deallocate(&self, _: NonNull<u8>, _: Layout) {
                alloc_feature_not_active()
            }
        }

        #[cold]
        #[inline(never)]
        fn alloc_feature_not_active() -> ! {
            unimplemented!(
                "this `Global` type is just a placeholder since the \"alloc\" feature of `bump-scope-core` is not active"
            )
        }
    }
}
