use std::string::{String, ToString};

use crate::common::up_and_down;

up_and_down! {
    const C: BumpConfig = DEFAULT_C;

    #[test]
    fn simple() {
        let bump: Bump<C> = Bump::new();

        bump.alloc_slice_copy(&[0u8; 10]).into_boxu();
        bump.alloc_slice_clone(&[0u8; 10]).into_boxu();
        bump.alloc_slice_fill(10, 0u8).into_boxu();
        bump.alloc_slice_fill_with(10, || 0u8).into_boxu();

        assert_eq!(bump.allocated(), 40);
    }

    #[test]
    fn zst() {
        const ZST_U8: [u8; 0] = [0u8; 0];
        const ZST: [u64; 0] = [0u64; 0];

        let bump: Bump<C> = Bump::new();

        bump.alloc_slice_copy(&[ZST; 10]).into_boxu();
        bump.alloc_slice_clone(&[ZST; 10]).into_boxu();
        bump.alloc_slice_fill(10, ZST).into_boxu();
        bump.alloc_slice_fill_with(10, || ZST).into_boxu();
        bump.alloc_uninit_slice::<[u64; 0]>(10).into_boxu();
        bump.alloc_uninit_slice_for::<[u64; 0], _>(&[ZST_U8; 10]).into_boxu();

        assert_eq!(bump.allocated(), 0);

        // those functions don't even call `allocate`, so no chunk
        // is allocated
        assert_eq!(bump.chunks().count(), 0);
    }

    #[test]
    fn empty() {
        let bump: Bump<C> = Bump::new();

        bump.alloc_slice_copy::<u64>(&[]).into_boxu();
        bump.alloc_slice_clone::<String>(&[]).into_boxu();
        bump.alloc_slice_fill_with(0, || -> String { panic!("should not happen") }).into_boxu();
        bump.alloc_slice_fill(0, 42u64).into_boxu();
        bump.alloc_slice_fill(0, &"hello".to_string()).into_boxu();
        bump.alloc_slice_fill_with(0, String::default).into_boxu();

        assert_eq!(bump.allocated(), 0);
    }

    #[test]
    #[should_panic(expected = "capacity overflow")]
    fn overflow() {
        let bump: Bump<C> = Bump::new();
        bump.alloc_slice_fill_with(usize::MAX, u64::default).into_boxu();
    }

    #[test]
    fn copy_doesnt_clone() {
        thread_local! {
            static CLONES: Cell<usize> = const { Cell::new(0) };
        }

        CLONES.set(0);

        #[derive(Copy)]
        struct Token;

        impl Clone for Token {
            fn clone(&self) -> Self {
                CLONES.set(CLONES.get() + 1);
                Token
            }
        }

        let bump = Bump::<C>::new();

        // sized
        bump.alloc_slice_copy(&[(Token, 0u8); 2]).leak();
        assert_eq!(CLONES.get(), 0);

        // zero-sized
        bump.alloc_slice_copy(&[Token; 2]).leak();
        assert_eq!(CLONES.get(), 0);
    }
}

/// Test the initialization functions with the global allocator, since its magic-ness has
/// implications on stacked-borrows.
#[test]
fn test_on_global() {
    let _ = bump_scope::extra::boxed_slice_init_move(Box::<[u8]>::new_uninit_slice(3), [1, 2, 3]);
    let _ = bump_scope::extra::boxed_slice_init_copy(Box::<[u8]>::new_uninit_slice(3), &[1, 2, 3]);
    let _ = bump_scope::extra::boxed_slice_init_clone(Box::<[u8]>::new_uninit_slice(3), &[1, 2, 3]);
    let _ = bump_scope::extra::boxed_slice_init_fill(Box::<[u8]>::new_uninit_slice(3), 0);
    let _ = bump_scope::extra::boxed_slice_init_fill_with(Box::<[u8]>::new_uninit_slice(3), || 0);
}
