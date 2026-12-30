#![expect(clippy::manual_assert)]

use std::{
    boxed::Box,
    dbg, format,
    ops::Range,
    string::{String, ToString},
};

use bump_scope::{Unmanaged, config};

use crate::common::{expect_no_panic, up_and_down};

up_and_down! {
    const C: BumpConfig = DEFAULT_C;
    const C_NO_SHRINK: BumpConfig = BumpConfigBuilder(C).shrinks(false).build();
    const C_NO_DEALLOC: BumpConfig = BumpConfigBuilder(C).deallocates(false).build();

    #[test]
    fn shrinks() {
        let bump: Bump<C> = Bump::new();

        // should shrink
        let mut vec = extra::vec![in &bump; 1, 2, 3, 4];
        assert_eq!(bump.allocated(), 4 * 4);
        vec.shrink_to_fit();
        assert_eq!(bump.allocated(), 4 * 4);
        vec.pop();
        vec.shrink_to_fit();
        assert_eq!(bump.allocated(), 3 * 4);
        vec.clear();
        vec.shrink_to_fit();
        assert_eq!(bump.allocated(), 0);
        drop(vec);

        // shouldn't shrink
        let mut vec = extra::vec![in bump.change_config_ref::<C_NO_SHRINK>(); 1, 2, 3, 4];
        assert_eq!(bump.allocated(), 4 * 4);
        vec.shrink_to_fit();
        assert_eq!(bump.allocated(), 4 * 4);
        vec.pop();
        vec.shrink_to_fit();
        assert_eq!(vec.capacity(), 3);
        assert_eq!(bump.allocated(), 4 * 4);

        // Setting the capacity to 0 constitutes a deallocate call, which we didn't disable.
        // However only when downwards bumping can we deallocate the vec because the vec's capacity has been changed to 3.
        // When upwards bumping we check if `bump_pos == ptr + cap` which now isn't true anymore.
        // When downwards bumping we just check `bump_pos == ptr` which is still true, however the allocation
        // is now only 12 bytes, so 4 bytes remain.
        dbg!(vec.len(), vec.capacity());
        vec.clear();
        dbg!(vec.len(), vec.capacity());
        vec.shrink_to_fit();
        dbg!(vec.len(), vec.capacity());
        assert_eq!(vec.capacity(), 0);
        assert_eq!(bump.allocated(), if config::read::upwards(C) {
            16
        } else {
            4
        });
    }

    #[test]
    fn deallocates() {
        let bump: Bump<C> = Bump::new();

        // should deallocate
        let vec = extra::vec![in &bump; 1, 2, 3];
        assert_eq!(bump.allocated(), 3 * 4);
        drop(vec);
        assert_eq!(bump.allocated(), 0);

        // shouldn't deallocate
        let vec = extra::vec![in bump.change_config_ref::<C_NO_DEALLOC>(); 1, 2, 3];
        assert_eq!(bump.allocated(), 3 * 4);
        drop(vec);
        assert_eq!(bump.allocated(), 3 * 4);
    }

    #[test]
    fn into_slice() {
        let bump: Bump<C> = Bump::new();
        let mut vec = extra::vec![in &bump; 1, 2, 3, 4, 5];
        assert_eq!(bump.allocated(), 5 * 4);
        vec.truncate(3);
        let slice = extra::box_into_mut(vec.into_boxed_slice());
        assert_eq!(bump.allocated(), 3 * 4);
        _ = slice;
    }

    #[test]
    fn into_slice_without_shrink() {
        let bump: Bump<C> = Bump::new();
        let mut vec = extra::vec![in &bump; 1, 2, 3, 4, 5];
        assert_eq!(bump.allocated(), 5 * 4);
        vec.truncate(3);
        let slice = extra::box_into_mut(extra::vec_replace_allocator(vec, Unmanaged::VALUE).0.into_boxed_slice());
        assert_eq!(bump.allocated(), 5 * 4);
        _ = slice;
    }

    #[test]
    fn map_same_layout() {
        let elements = [0, 1, 2, 3, 4].map(|i| i.to_string());

        for panic_on in 0..elements.len() + 1 {
            let bump: Bump<C> = Bump::new();

            let result = std::panic::catch_unwind(|| {
                let mut a = Vec::<String, _>::new_in(&bump);
                a.extend(elements.clone());
                assert_eq!(a.capacity(), elements.len());
                assert_eq!(bump.allocated(), size_of::<String>() * elements.len());

                let mut i = 0;
                let b: Vec<Option<String>, _> = extra::vec_map(a, |s| {
                    if i == panic_on {
                        panic!("oh no");
                    }

                    let value = format!("hello: {s}");
                    i += 1;
                    Some(value)
                });
                assert_eq!(b.capacity(), elements.len());
                assert_eq!(bump.allocated(), size_of::<Option<String>>() * elements.len());
            });

            if panic_on == elements.len() {
                expect_no_panic(result);
            } else {
                assert_eq!(*result.unwrap_err().downcast::<&'static str>().unwrap(), "oh no");
            }

            assert_eq!(bump.allocated(), 0);
        }
    }

    #[test]
    fn map_smaller_layout() {
        for panic_on in 0..7 {
            let bump: Bump<C> = Bump::new();

            let result = std::panic::catch_unwind(|| {
                let mut i = 1;
                let mut a = Vec::<String, _>::new_in(&bump);
                a.extend([1, 2, 3, 4, 5, 6].map(|i| i.to_string()));
                assert_eq!(a.capacity(), 6);
                assert_eq!(bump.allocated(), size_of::<String>() * 6);
                let b: Vec<Box<str>, _> = extra::vec_map(a, |s| {
                    if i == panic_on {
                        panic!("oh no");
                    }

                    let value = format!("hello: {s}");
                    i += 1;
                    value.into()
                });
                assert_eq!(b.capacity(), 9); // (6 * 3) / 2
                assert_eq!(bump.allocated(), size_of::<String>() * 6);
                dbg!(b);
            });

            if panic_on == 0 {
                expect_no_panic(result);
            } else {
                assert_eq!(*result.unwrap_err().downcast::<&'static str>().unwrap(), "oh no");
            }

            // The size of 6 Strings and 9 Box<str> happen to be exactly the same, which makes
            // deallocation work.
            assert_eq!(bump.allocated(), 0);
        }
    }

    #[test]
    fn map_bigger_layout() {
        let elements = [0, 1, 2, 3, 4, 5].map(|i| i.to_string().into());

        for panic_on in 0..elements.len() + 1 {
            let bump: Bump<C> = Bump::new();

            let result = std::panic::catch_unwind(|| {
                let mut a = Vec::<Box<str>, _>::new_in(&bump);
                a.extend(elements.clone());
                assert_eq!(a.capacity(), elements.len());
                assert_eq!(bump.allocated(), size_of::<Box<str>>() * elements.len());

                let mut i = 0;
                let b: Vec<String, _> = extra::vec_map(a, |s| {
                    if i == panic_on {
                        panic!("oh no");
                    }

                    let value = format!("hello: {s}");
                    i += 1;
                    value
                });
                assert_eq!(b.capacity(), elements.len());
                assert_eq!(bump.allocated(), size_of::<Box<str>>() * elements.len() + size_of::<String>() * elements.len());
            });

            if panic_on == elements.len() {
                expect_no_panic(result);
            } else {
                assert_eq!(*result.unwrap_err().downcast::<&'static str>().unwrap(), "oh no");
            }

            assert_eq!(
                bump.allocated(),
                size_of::<Box<str>>() * elements.len(),
                "panic_on={panic_on}"
            );
        }
    }

    #[test]
    fn map_to_zst() {
        let elements = [0, 1, 2, 3, 4].map(|i| i.to_string());

        for panic_on in 0..elements.len() + 1 {
            let bump: Bump<C> = Bump::new();

            let result = std::panic::catch_unwind(|| {
                let mut a = Vec::<String, _>::new_in(&bump);
                a.extend(elements.clone());
                assert_eq!(a.capacity(), elements.len());
                assert_eq!(bump.allocated(), size_of::<String>() * elements.len());

                let mut i = 0;
                let b: Vec<(), _> = extra::vec_map(a, |_| {
                    if i == panic_on {
                        panic!("oh no");
                    }

                    i += 1;
                });
                assert_eq!(b.capacity(), usize::MAX);
                assert_eq!(bump.allocated(), 0);
            });

            if panic_on == elements.len() {
                expect_no_panic(result);
            } else {
                assert_eq!(*result.unwrap_err().downcast::<&'static str>().unwrap(), "oh no");
            }

            assert_eq!(bump.allocated(), 0, "panic_on={panic_on}");
        }
    }

    #[test]
    fn map_from_zst() {
        let elements = [(), (), (), (), ()];

        for panic_on in 0..elements.len() + 1 {
            let bump: Bump<C> = Bump::new();

            let result = std::panic::catch_unwind(|| {
                let mut a = Vec::<(), _>::new_in(&bump);
                a.extend(elements);
                assert_eq!(a.capacity(), usize::MAX);
                assert_eq!(bump.allocated(), 0);

                let mut i = 0;
                let b: Vec<String, _> = extra::vec_map(a, |()| {
                    if i == panic_on {
                        panic!("oh no");
                    }

                    i += 1;
                    "hello".into()
                });
                assert_eq!(b.capacity(), elements.len());
                assert_eq!(bump.allocated(), size_of::<String>() * elements.len());
            });

            if panic_on == elements.len() {
                expect_no_panic(result);
            } else {
                assert_eq!(*result.unwrap_err().downcast::<&'static str>().unwrap(), "oh no");
            }

            assert_eq!(bump.allocated(), 0, "panic_on={panic_on}");
        }
    }

    #[test]
    fn map_from_zst_to_zst() {
        let elements = [(), (), (), (), ()];

        for panic_on in 0..elements.len() + 1 {
            let bump: Bump<C> = Bump::new();

            let result = std::panic::catch_unwind(|| {
                let mut a = Vec::<(), _>::new_in(&bump);
                a.extend(elements);
                assert_eq!(a.capacity(), usize::MAX);
                assert_eq!(bump.allocated(), 0);

                let mut i = 0;
                let b: Vec<(), _> = extra::vec_map(a, |()| {
                    if i == panic_on {
                        panic!("oh no");
                    }

                    i += 1;
                });
                assert_eq!(b.capacity(), usize::MAX);
                assert_eq!(bump.allocated(), 0);
            });

            if panic_on == elements.len() {
                expect_no_panic(result);
            } else {
                assert_eq!(*result.unwrap_err().downcast::<&'static str>().unwrap(), "oh no");
            }

            assert_eq!(bump.allocated(), 0, "panic_on={panic_on}");
        }
    }

    #[test]
    fn test_dyn_allocator() {
        fn numbers(range: Range<i32>) -> impl ExactSizeIterator<Item = String> {
            range.map(|i| i.to_string())
        }

        fn test(bump: &Bump) {
            const ITEM_SIZE: usize = size_of::<String>();
            assert_eq!(bump.allocated(), 0);
            let mut vec = Vec::new_in(&bump);
            vec.extend(numbers(1..4));
            assert_eq!(vec, ["1", "2", "3"]);
            assert_eq!(vec.len(), 3);
            assert_eq!(vec.capacity(), 4); // because of minimum capacity
            assert_eq!(bump.allocated(), 4 * ITEM_SIZE);
            vec.reserve_exact(4);
            assert_eq!(vec, ["1", "2", "3"]);
            assert_eq!(vec.len(), 3);
            assert_eq!(vec.capacity(), 7);
            assert_eq!(bump.allocated(), 7 * ITEM_SIZE);
            vec.shrink_to_fit();
            assert_eq!(vec, ["1", "2", "3"]);
            assert_eq!(vec.len(), 3);
            assert_eq!(vec.capacity(), 3);
            assert_eq!(bump.allocated(), 3 * ITEM_SIZE);
            vec.truncate(2);
            assert_eq!(vec, ["1", "2"]);
            assert_eq!(vec.len(), 2);
            assert_eq!(vec.capacity(), 3);
            assert_eq!(bump.allocated(), 3 * ITEM_SIZE);
            vec.shrink_to_fit();
            assert_eq!(vec, ["1", "2"]);
            assert_eq!(vec.len(), 2);
            assert_eq!(vec.capacity(), 2);
            assert_eq!(bump.allocated(), 2 * ITEM_SIZE);
            vec.clear();
            vec.shrink_to_fit();
            assert_eq!(vec.len(), 0);
            assert_eq!(vec.capacity(), 0);
            assert_eq!(bump.allocated(), 0);
            drop(vec);

            let vec = bump.alloc_iter_exact(numbers(1..2)).into_box().into_vec();
            assert_eq!(vec, ["1"]);
            assert_eq!(vec.len(), 1);
            assert_eq!(vec.capacity(), 1);
            assert_eq!(bump.allocated(), ITEM_SIZE );
            drop(vec);

            assert_eq!(bump.allocated(), 0);
        }

        test(&Bump::new());

        {
            let bump = Bump::new();
            let bump = bump.begin_scope();
            test(&bump);
        }
    }

    #[test]
    fn test_macro_doesnt_allocate_for_zst() {
        let bump = Bump::<C>::new();

        // empty
        let _: Vec<i32, _> = extra::vec![in &bump];
        let _: Vec<i32, _> = extra::vec![try in &bump].unwrap();
        let _: Vec<i32, _> = extra::vec![in &bump; 123; 0];
        let _: Vec<i32, _> = extra::vec![try in &bump; 123; 0].unwrap();

        // zsts
        _ = extra::vec![in &bump; (); 3];
        _ = extra::vec![in &bump; (), (), ()];
        _ = extra::vec![try in &bump; (); 3].unwrap();
        _ = extra::vec![try in &bump; (), (), ()].unwrap();

        assert_eq!(bump.chunks().count(), 0);
    }
}
