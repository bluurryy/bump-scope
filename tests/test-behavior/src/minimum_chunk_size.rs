use crate::common::up_and_down;

up_and_down! {
    #[test]
    fn test_chunk_size_1() {
        const MY_C: BumpConfig = BumpConfigBuilder(DEFAULT_C).min_chunk_size(1).build();
        type MyBump = Bump<'static, MY_C>;

        fn with_size(size: usize) -> MyBump {
            let bump = MyBump::new();
            bump.reserve_chunk(size);
            bump
        }

        fn with_capacity(layout: Layout) -> MyBump {
            let bump = MyBump::new();
            bump.reserve_layout(layout);
            bump
        }

        assert_eq!(0, MyBump::new().chunks().size());
        assert_eq!(size_of::<[usize; 4]>(), with_size(0).chunks().size());
        assert_eq!(size_of::<[usize; 4]>(), with_size(1).chunks().size());
        assert_eq!(size_of::<[usize; 8]>(), with_capacity(Layout::new::<u8>()).chunks().size());
        assert_eq!(4096, with_size(4096).chunks().size());
        assert_eq!(size_of::<[usize; 4]>(), MyBump::new().begin_scope().chunks().size());
    }

    #[test]
    fn test_chunk_size_4096() {
        const MY_C: BumpConfig = BumpConfigBuilder(DEFAULT_C).min_chunk_size(4096).build();
        type MyBump = Bump<'static, MY_C>;

        fn with_size(size: usize) -> MyBump {
            let bump = MyBump::new();
            bump.reserve_chunk(size);
            bump
        }

        fn with_capacity(layout: Layout) -> MyBump {
            let bump = MyBump::new();
            bump.reserve_layout(layout);
            bump
        }

        assert_eq!(0, MyBump::new().chunks().size());
        assert_eq!(4096, with_size(0).chunks().size());
        assert_eq!(4096, with_size(1).chunks().size());
        assert_eq!(4096, with_capacity(std::alloc::Layout::new::<u8>()).chunks().size());
        assert_eq!(4096, with_size(4096).chunks().size());
        assert_eq!(4096, MyBump::new().begin_scope().chunks().size());
    }
}
