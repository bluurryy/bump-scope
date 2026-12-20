use crate::common::up_and_down;

up_and_down! {
    const C: BumpConfig = DEFAULT_C;

    #[test]
    fn test_unborrow_via_reset() {
        let mut bump = Bump::<C>::new();
        forget(bump.begin_scope());
        assert!(bump.is_borrowed());
        bump.reset();
        assert!(!bump.is_borrowed());
    }

    #[test]
    fn test_unborrow_via_reset_to_start() {
        let mut bump = Bump::<C>::new();
        forget(bump.begin_scope());
        assert!(bump.is_borrowed());
        bump.reset_to_start();
        assert!(!bump.is_borrowed());
    }

    #[test]
    fn test_scope_unborrow_via_reset() {
        let bump = Bump::<C>::new();

        {
            let mut bump = bump.begin_scope();
            forget(bump.begin_scope());
            assert!(bump.is_borrowed());
            bump.reset();
            assert!(!bump.is_borrowed());
        }
    }

    #[test]
    fn test_scope_unborrow_via_reset_to_start() {
        let bump = Bump::<C>::new();

        {
            let mut bump = bump.begin_scope();
            forget(bump.begin_scope());
            assert!(bump.is_borrowed());
            bump.reset_to_start();
            assert!(!bump.is_borrowed());
        }
    }

    #[test]
    fn test_reset() {
        let mut bump = Bump::<C>::new();
        bump.reset();
    }

    #[test]
    fn test_reset_to_start() {
        let mut bump = Bump::<C>::new();
        bump.reset_to_start();
    }

    #[test]
    fn test_reset_one_chunk() {
        let mut bump = Bump::<C>::new();
        allocate_another_chunk(&bump);
        bump.reset();
        assert_eq!(bump.allocated(), 0);
    }


    #[test]
    fn test_reset_to_start_one_chunk() {
        let mut bump = Bump::<C>::new();
        allocate_another_chunk(&bump);
        bump.reset_to_start();
        assert_eq!(bump.allocated(), 0);
    }

    #[test]
    fn test_reset_two_chunks() {
        let mut bump = Bump::<C>::new();
        allocate_another_chunk(&bump);
        allocate_another_chunk(&bump);
        bump.reset();
        assert_eq!(bump.allocated(), 0);
    }

    #[test]
    fn test_reset_to_start_two_chunks() {
        let mut bump = Bump::<C>::new();
        allocate_another_chunk(&bump);
        allocate_another_chunk(&bump);
        bump.reset_to_start();
        assert_eq!(bump.allocated(), 0);
    }

    #[test]
    fn test_scope_reset() {
        let bump = Bump::<C>::new();

        {
            let mut bump = bump.begin_scope();
            bump.reset();
        }
    }

#[test]
    fn test_scope_reset_to_start() {
        let bump = Bump::<C>::new();

        {
            let mut bump = bump.begin_scope();
            bump.reset_to_start();
        }
    }

    #[test]
    fn test_scope_reset_one_chunk() {
        let bump = Bump::<C>::new();

        {
            let mut bump = bump.begin_scope();
            allocate_another_chunk(&bump);
            bump.reset();
            assert_eq!(bump.allocated(), 0);
        }
    }

    #[test]
    fn test_scope_reset_to_start_one_chunk() {
        let bump = Bump::<C>::new();

        {
            let mut bump = bump.begin_scope();
            allocate_another_chunk(&bump);
            bump.reset_to_start();
            assert_eq!(bump.allocated(), 0);
        }
    }

    #[test]
    fn test_scope_reset_two_chunks() {
        let bump = Bump::<C>::new();

        {
            let mut bump = bump.begin_scope();
            allocate_another_chunk(&bump);
            allocate_another_chunk(&bump);
            bump.reset();
            assert_eq!(bump.allocated(), 0);
        }
    }

    #[test]
    fn test_scope_reset_to_start_two_chunks() {
        let bump = Bump::<C>::new();

        {
            let mut bump = bump.begin_scope();
            allocate_another_chunk(&bump);
            allocate_another_chunk(&bump);
            bump.reset_to_start();
            assert_eq!(bump.allocated(), 0);
        }
    }

    #[test]
    fn test_dummy_chunk_isnt_written_to() {
        // Resetting a borrowed `Bump` mustn't write
        // to the dummy chunk.
        //
        // This would be caught by miri here as it would trigger
        // a data race on the dummy static.

        fn inner() {
            let bump = Bump::<C>::new();
            let mut scope = bump.begin_scope();
            forget(scope.begin_scope());
            assert!(scope.is_borrowed());
            scope.reset();
        }

        std::thread::spawn(inner);
        std::thread::spawn(inner);
    }

    #[test]
    fn test_misalignment_due_to_reset() {
        const ALIGNED: BumpConfig = BumpConfigBuilder(C).min_align(16).build();

        let bump = Bump::<C>::new();
        bump.alloc(0u8).leak();

        {
            let scope = bump.begin_scope();
            assert_eq!(scope.allocated(), 1);

            let mut scope_aligned = scope.change_config::<ALIGNED>();
            assert_eq!(scope_aligned.allocated(), 16);

            // this mustn't move the bump pointer!
            scope_aligned.reset();
            assert_eq!(scope_aligned.allocated(), 16);
        }
    }
}
