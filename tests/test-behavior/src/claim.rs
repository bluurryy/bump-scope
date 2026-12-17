use std::mem::forget;

use crate::common::up_and_down;

up_and_down! {
    const C: BumpConfig = DEFAULT_C;
    const CONST_CONSTRUCTIBLE: BumpConfig = BumpConfigBuilder(C).const_constructible(true).build();

    #[test]
    fn claim_const_constructed() {
        let bump = Bump::<CONST_CONSTRUCTIBLE>::const_new();
        assert_eq!(bump.chunks().count(), 0);
        let claimant = bump.begin_scope();
        assert!(bump.is_claimed());
        assert_eq!(bump.chunks().count(), 0);
        assert_eq!(claimant.chunks().count(), 1);
        claimant.reserve(1);
        assert_eq!(bump.chunks().count(), 0);
        assert_eq!(claimant.chunks().count(), 1);
        drop(claimant);
        assert_eq!(bump.chunks().count(), 1);
    }

    #[test]
    fn scope_by_value_on_claimed() {
        let bump = Bump::<CONST_CONSTRUCTIBLE>::const_new();

        {
            let bump = bump.begin_scope();
            assert_eq!(bump.chunks().count(), 1);
            forget(bump.begin_scope());
            assert!(bump.is_claimed());
        }
    }

    #[test]
    fn begin_scope() {
        let bump = Bump::<C>::new();

        let vec1: Vec<u8, _> = extra::vec![in &bump; 1, 2, 3];
        let vec2: Vec<u8, _> = extra::vec![in &bump; 4, 5, 6];

        assert_eq!(bump.allocated(), 6);

        {
            let bump = bump.begin_scope();

            let mut both = Vec::new_in(&bump);
            both.extend(vec1.iter().copied());
            both.extend(vec2.iter().copied());
            assert_eq!(both, [1, 2, 3, 4, 5, 6]);
            assert_eq!(bump.allocated(), 6 + both.capacity());
        }

        assert_eq!(bump.allocated(), 6);
    }

    #[test]
    fn enter_scope_on_claimed() {
        fn inner() {
            let bump = Bump::<C>::new();
            let scope = bump.begin_scope();
            forget(scope.begin_scope());

            {
                let _guard = scope.begin_scope();
                // this will call `reset_to` with a checkpoint from the claimed dummy chunk
                // this mustn't try to actually reset within the claimed chunk as that would trigger a data race here
            }
        }

        std::thread::spawn(inner);
        std::thread::spawn(inner);
    }

    #[test]
    fn exit_scope_on_claimed() {
        fn inner() {
            let bump = Bump::<C>::new();

            {
                let scope = bump.begin_scope();
                forget(scope.begin_scope());
                // this will call `reset_to` on a claimed bump allocator
                // that should be fine, the bump allocator is thereby reclaimed
            }

            assert!(!bump.is_claimed());
        }

        std::thread::spawn(inner);
        std::thread::spawn(inner);
    }
}
