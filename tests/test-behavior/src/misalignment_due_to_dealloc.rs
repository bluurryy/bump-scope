use crate::common::up_and_down;

up_and_down! {
    const C: BumpConfig = DEFAULT_C;
    const C_MIN_ALIGN_8: BumpConfig = BumpConfigBuilder(DEFAULT_C).min_align(8).build();

    #[test]
    fn test_scoped_aligned_alloc() {
        let bump = Bump::<C>::new();

        {
            let bump = bump.begin_scope();

            let _a = bump.alloc([0u8; 2]).into_boxu();
            let b = bump.alloc([0u8; 14]).into_boxu();

            {
                let bump = bump.begin_scope().change_config::<C_MIN_ALIGN_8>();
                assert_eq!(bump.allocated(), 16);
                // deallocation shifts the pointer; it stays aligned
                drop(extra::box_replace_allocator(b, &bump));
                assert_eq!(bump.allocated(), 8);
                bump.alloc(0u64).into_boxu();
                assert_eq!(bump.allocated(), 16);
            }

            assert_eq!(bump.allocated(), 16);
        }
    }

    #[test]
    fn test_scoped_aligned_allocate() {
        let bump = Bump::<C>::new();

        {
            let bump = bump.begin_scope();

            let _a = bump.allocate(Layout::new::<[u8; 2]>()).unwrap();
            let b = bump.allocate(Layout::new::<[u8; 14]>()).unwrap();

            {
                let bump = bump.begin_scope().change_config::<C_MIN_ALIGN_8>();
                assert_eq!(bump.allocated(), 16);
                // deallocation shifts the pointer; it stays aligned
                unsafe { bump.deallocate(b.cast(), Layout::new::<[u8; 14]>()) };
                assert_eq!(bump.allocated(), 8);
                bump.alloc(0u64).into_boxu();
                assert_eq!(bump.allocated(), 16);
            }
        }
    }
}
