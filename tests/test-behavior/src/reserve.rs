use std::alloc::{Allocator, Layout};

use bump_scope::{
    Bump,
    config::{BumpConfig, BumpConfigBuilder},
};

use crate::common::up_and_down;

#[test]
fn test_reserve() {
    // Create a bump allocator with two chunks.
    //
    // The first chunk is the current chunk with 3 allocated bytes.
    //
    // The second chunk has its bump pointer at its end, making it return `0` from `remaining`.
    // This `remaining` property is meaningless for non-current chunks and the second chunk's
    // whole capacity must be subtracted from the amount of bytes to reserve.
    const C: BumpConfig = BumpConfigBuilder::new().build();

    let bump = Bump::<C>::new();
    assert_eq!(bump.chunks().count(), 0);

    // allocate the first chunk and fill it
    bump.reserve(1);
    assert_eq!(bump.chunks().count(), 1);

    // allocate 3 bytes
    bump.allocate(Layout::new::<[u8; 3]>()).unwrap();
    let checkpoint = bump.checkpoint();

    // fill the first chunk
    bump.allocate(Layout::array::<u8>(bump.chunks().current().unwrap().remaining()).unwrap())
        .unwrap();
    assert_eq!(bump.chunks().count(), 1);
    assert_eq!(bump.chunks().remaining(), 0);

    // allocate the second chunk
    bump.reserve(1);
    assert_eq!(bump.chunks().count(), 2);

    // fill the second chunk
    bump.allocate(Layout::array::<u8>(bump.chunks().big_to_small().next().unwrap().remaining()).unwrap())
        .unwrap();
    assert_eq!(bump.chunks().count(), 2);
    assert_eq!(bump.chunks().remaining(), 0);

    // reset to the checkpoint when 3 bytes are allocated on the first chunk
    unsafe { bump.reset_to(checkpoint) };

    // reserving `remaining` bytes should not allocate another chunk
    let remaining = bump.chunks().remaining();
    bump.reserve(remaining);
    assert_eq!(bump.chunks().count(), 2);

    // reserving `remaining + 1` bytes should allocate another chunk
    bump.reserve(remaining + 1);
    assert_eq!(bump.chunks().count(), 3);
}

up_and_down! {
    const C: BumpConfig = DEFAULT_C;
    const NO_MIN_SIZE: BumpConfig = BumpConfigBuilder(C).min_chunk_size(1).build();

    #[test]
    fn test_reserve_layout_init() {
        let bump = Bump::<NO_MIN_SIZE>::new();
        bump.reserve_layout(Layout::new::<[u8; 1000]>());
        assert_eq!(bump.chunks().count(), 1);
        assert!(bump.chunks().capacity() > 1000);
    }

    #[test]
    fn test_reserve_layout_satisfied() {
        let bump = Bump::<NO_MIN_SIZE>::new();
        bump.reserve_chunk(2048);
        assert_eq!(bump.chunks().count(), 1);
        bump.reserve_layout(Layout::new::<[u8; 1000]>());
        assert_eq!(bump.chunks().count(), 1);
    }

    #[test]
    fn test_reserve_layout_satisfied_in_next_chunk() {
        let bump = Bump::<NO_MIN_SIZE>::new();
        bump.reserve_chunk(512);
        assert_eq!(bump.chunks().count(), 1);
        assert!(bump.chunks().capacity() < 1000);
        bump.reserve_chunk(2048);
        assert_eq!(bump.chunks().count(), 2);
        assert!(bump.chunks().capacity() > 1000);

        {
            // Move the bump pointer in the second chunk, so there is no space for 1000 bytes
            // but once the scope ends the bump pointer is back in the first chunk and
            // the position of next chunks mustn't matter.
            let scope = bump.begin_scope();
            scope.allocate(Layout::new::<[u8; 1536]>()).unwrap();
            assert!(bump.chunks().remaining() < 1000);
        }

        // we are back at the first chunk
        assert!(bump.chunks().current().unwrap().prev().is_none());

        // this should be satisfied by the second chunk
        bump.reserve_layout(Layout::new::<[u8; 1000]>());
        assert_eq!(bump.chunks().count(), 2);
    }
}
