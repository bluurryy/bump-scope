use bump_scope::Bump;

use crate::common::up_and_down;

up_and_down! {
    const C: BumpConfig = DEFAULT_C;

    #[test]
    fn unallocated() {
        let bump = Bump::<C>::const_new();
        assert_eq!(bump.chunks().count(), 0);
        assert_eq!(bump.chunks().size(), 0);
        assert_eq!(bump.chunks().capacity(), 0);
        assert_eq!(bump.allocated(), 0);
        assert_eq!(bump.chunks().remaining(), 0);
    }
}
