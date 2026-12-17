use std::alloc::Layout;

use crate::common::up_and_down;

up_and_down! {
    const C: BumpConfig = DEFAULT_C;

    #[test]
    fn test_scoped_alloc() {
        let bump = Bump::<C>::new();

        {
            let bump = bump.begin_scope();

            let _three = bump.alloc([0u8; 3]).into_boxu();
            let five = bump.alloc([0u8; 5]).into_boxu();

            {
                let bump = bump.begin_scope();
                drop(extra::box_replace_allocator(five, &bump));
                // deallocation succeeds and the bump pointer is unaligned
                bump.alloc(0u64).into_boxu();
            }
        }
    }

    #[test]
    fn test_scoped_allocate() {
        let bump = Bump::<C>::new();

        {
            let bump = bump.begin_scope();

            let _three = bump.allocate(Layout::new::<[u8; 3]>()).unwrap();
            let five = bump.allocate(Layout::new::<[u8; 5]>()).unwrap();

            {
                let bump = bump.begin_scope();
                unsafe { bump.deallocate(five.cast(), Layout::new::<[u8; 5]>()) };
                bump.alloc(0u64).into_boxu();
            }
        }
    }

    #[test]
    #[cfg(false)] // TODO
    fn test_scoped_aligned_alloc() {
        let bump = Bump::<C>::new();

        {
            let bump = bump.begin_scope();

            let _three = bump.alloc([0u8; 3]).into_boxu();
            let five = bump.alloc([0u8; 5]).into_boxu();

            bump.begin_scope().with_config::<C_MIN_ALIGN_8, ()>(|bump| {
                drop(extra::box_replace_allocator(five, &bump));
                // deallocation succeeds and the bump pointer is unaligned
                bump.alloc(0u64).into_boxu();
            });
        }
    }

    #[test]
    #[cfg(false)] // TODO
    fn test_scoped_aligned_allocate() {
        let bump = Bump::<C>::new();

        {
            let bump = bump.begin_scope();

            let _three = bump.allocate(Layout::new::<[u8; 3]>()).unwrap();
            let five = bump.allocate(Layout::new::<[u8; 5]>()).unwrap();

            bump.begin_scope().with_config::<C_MIN_ALIGN_8, ()>(|bump| {
                unsafe { bump.deallocate(five.cast(), Layout::new::<[u8; 5]>()) };
                bump.alloc(0u64).into_boxu();
            });
        }
    }
}
