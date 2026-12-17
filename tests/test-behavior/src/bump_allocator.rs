use std::alloc::{Allocator as _, Layout};

use bump_scope::Bump;

/// Checks that a bigger chunk is correctly allocated when the current chunk is not largest one
#[test]
fn alloc_chunks() {
    let a: Bump = Bump::new();

    assert_eq!(a.chunks().count(), 0);
    a.reserve_chunk(0);
    assert_eq!(a.chunks().count(), 1);

    {
        let a = a.begin_scope();
        // alloc is large enough to require an additional chunk
        _ = a.allocate(Layout::array::<u8>(1 << 11).unwrap());
        assert_eq!(a.chunks().count(), 2);
    }

    {
        let a = a.begin_scope();
        // alloc is larger than the existing chunks and requires a third chunk to be allocated
        _ = a.allocate(Layout::array::<u8>(1 << 12).unwrap());
        assert_eq!(a.chunks().count(), 3);
    }
}
