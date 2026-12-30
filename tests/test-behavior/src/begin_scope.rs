use crate::common::up_and_down;

up_and_down! {
    const C: BumpConfig = DEFAULT_C;

    #[test]
    fn test_begin_scope() {
        let bump = Bump::<C>::new();
        assert_eq!(bump.chunks().count(), 0);
        assert_eq!(bump.chunks().allocated(), 0);

        {
            let child = bump.begin_scope();
            child.alloc_str("hello").leak();
            assert_eq!(child.chunks().count(), 1);
            assert_eq!(child.chunks().allocated(), 5);

            // parent is borrowed
            assert_eq!(bump.chunks().count(), 0);
            assert_eq!(bump.chunks().allocated(), 0);
        }

        assert_eq!(bump.chunks().count(), 1);
        assert_eq!(bump.chunks().allocated(), 0);
    }

    #[test]
    fn test_begin_scope_already_allocated() {
        let bump = Bump::<C>::new();
        bump.alloc_str("hii").leak();
        assert_eq!(bump.chunks().count(), 1);
        assert_eq!(bump.chunks().allocated(), 3);

        {
            let child = bump.begin_scope();
            child.alloc_str("iiiii").leak();
            assert_eq!(child.chunks().count(), 1);
            assert_eq!(child.chunks().allocated(), 8);

            // parent is borrowed
            assert_eq!(bump.chunks().count(), 0);
            assert_eq!(bump.chunks().allocated(), 0);
        }

        assert_eq!(bump.chunks().count(), 1);
        assert_eq!(bump.chunks().allocated(), 3);
    }

    #[test]
    fn test_begin_scope_claimed() {
        let bump = Bump::<C>::new();
        assert!(!bump.is_borrowed());

        let child1 = bump.begin_scope();
        assert!(!child1.is_borrowed());

        assert!(bump.is_borrowed());

        // this is ok, but not useful
        let child2 = bump.begin_scope();
        assert!(child2.is_borrowed());

        drop(child2);
        drop(child1);

        assert!(!bump.is_borrowed());
    }

    #[test]
    fn test_begin_scope_claimed_reverse_drop_order() {
        let bump = Bump::<C>::new();
        assert!(!bump.is_borrowed());

        let child1 = bump.begin_scope();
        assert!(!child1.is_borrowed());

        assert!(bump.is_borrowed());

        // this is ok, but not useful
        let child2 = bump.begin_scope();
        assert!(child2.is_borrowed());

        drop(child1);
        drop(child2);

        assert!(!bump.is_borrowed());
    }

    #[test]
    fn test_begin_scope_child_allocates_multiple_chunks() {
        let bump = Bump::<C>::new();
        assert_eq!(bump.chunks().count(), 0);
        assert_eq!(bump.chunks().allocated(), 0);

        {
            let child = bump.begin_scope();
            allocate_another_chunk(&child);
            allocate_another_chunk(&child);
            assert_eq!(child.chunks().count(), 2);

            // parent is borrowed
            assert_eq!(bump.chunks().count(), 0);
            assert_eq!(bump.chunks().allocated(), 0);
        }

        assert_eq!(bump.chunks().count(), 2);
        assert_eq!(bump.chunks().allocated(), 0);
    }

    #[test]
    fn test_begin_scope_already_allocated_allocates_multiple_chunks() {
        let bump = Bump::<C>::new();
        allocate_another_chunk(&bump);
        allocate_another_chunk(&bump);
        assert_eq!(bump.chunks().count(), 2);
        let prev_allocated = bump.allocated();

        {
            let child = bump.begin_scope();
            allocate_another_chunk(&child);
            allocate_another_chunk(&child);
            assert_eq!(child.chunks().count(), 4);

            // parent is borrowed
            assert_eq!(bump.chunks().count(), 0);
            assert_eq!(bump.chunks().allocated(), 0);
        }

        assert_eq!(bump.chunks().count(), 4);
        assert_eq!(bump.chunks().allocated(), prev_allocated);
    }

    #[test]
    fn test_dummy_chunk_isnt_written_to() {
        // Dropping a scope on a borrowed `Bump` mustn't write
        // to the dummy chunk.
        //
        // This would be caught by miri here as it would trigger
        // a data race on the dummy static.

        fn inner() {
            let bump = Bump::<C>::new();
            let scope = bump.begin_scope();
            forget(scope.begin_scope());
            drop(scope.begin_scope());
        }

        std::thread::spawn(inner);
        std::thread::spawn(inner);
    }

    #[test]
    fn test_min_align_doesnt_affect_parent() {
        const MIN_ALIGN_8: BumpConfig = BumpConfigBuilder(C).min_align(8).build();

        let bump = Bump::<C>::new();

        // disalign
        let _b = bump.alloc(0u8).into_ref();
        assert_eq!(bump.allocated(), 1);

        {
            // scope with alignment
            let mut bump = bump.begin_scope().change_config::<MIN_ALIGN_8>();

            // bump pointer got aligned
            assert_eq!(bump.allocated(), 8);

            // bump pointer stays aligned
            _ = bump.alloc(0u8).into_ref();
            assert_eq!(bump.allocated(), 16);

            // after reset too
            bump.reset();
            assert_eq!(bump.allocated(), 8);
        }

        // the drop implementation of the child scope reset
        // the bump pointer without aligning it
        assert_eq!(bump.allocated(), 1);
    }
}
