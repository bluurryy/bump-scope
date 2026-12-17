use std::mem::forget;

use crate::common::up_and_down;

up_and_down! {
    const C: BumpConfig = DEFAULT_C;

    #[test]
    fn test_reset() {
        let bump: Bump<C> = Bump::new();

        // basic
        {
            let mut bump = bump.begin_scope();
            bump.alloc_uninit::<[u8; 3]>().leak();
            assert_eq!(bump.allocated(), 3);
            bump.reset();
            assert_eq!(bump.allocated(), 0);
        }

        assert_eq!(bump.allocated(), 0);

        // scope allocated another chunk
        {
            let mut bump = bump.begin_scope();
            allocate_another_chunk(&bump, 3);
            let first_chunk = bump.chunks().small_to_big().next().unwrap().capacity();
            assert_eq!(bump.allocated(), first_chunk + 3);
            bump.reset();
            assert_eq!(bump.allocated(), 0);
        }

        assert_eq!(bump.allocated(), 0);

        // scope was claimed
        {
            let mut bump = bump.begin_scope();
            forget(bump.begin_scope());
            assert!(bump.is_claimed());
            bump.reset();
            assert!(!bump.is_claimed());
        }

        assert_eq!(bump.allocated(), 0);
    }

    #[test]
    fn test_drop() {
        let bump: Bump<C> = Bump::new();

        // basic
        {
            let bump = bump.begin_scope();
            bump.alloc_uninit::<[u8; 3]>().leak();
            assert_eq!(bump.allocated(), 3);
        }

        assert_eq!(bump.allocated(), 0);

        // scope allocated another chunk
        {
            let bump = bump.begin_scope();
            allocate_another_chunk(&bump, 3);
            let first_chunk = bump.chunks().small_to_big().next().unwrap().capacity();
            assert_eq!(bump.allocated(), first_chunk + 3);
        }

        assert_eq!(bump.allocated(), 0);

        // scope was claimed
        {
            let bump = bump.begin_scope();
            forget(bump.begin_scope());
        }

        assert!(!bump.is_claimed());
        assert_eq!(bump.allocated(), 0);
    }
}
