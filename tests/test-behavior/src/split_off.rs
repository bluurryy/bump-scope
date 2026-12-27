#![expect(clippy::similar_names)]

use bump_scope::{
    Bump,
    extra::{self, boxed_slice_split_off, boxed_str_split_off, vec_append, vec_split_off},
};

use crate::common::TestWrap;

#[test]
fn test_boxed_slice_split_off_zst() {
    let bump: Bump = Bump::new();

    fn defaults() -> impl Iterator<Item = TestWrap<()>> {
        core::iter::repeat_with(Default::default)
    }

    TestWrap::expect().defaults(5).drops(5).run(|| {
        let mut vec = bump.alloc_iter(defaults().take(5)).into_boxu();
        let rem = boxed_slice_split_off(&mut vec, 3..);
        assert_eq!(vec.len(), 3);
        assert_eq!(rem.len(), 2);
    });

    TestWrap::expect().defaults(5).drops(5).run(|| {
        let mut vec = bump.alloc_iter(defaults().take(5)).into_boxu();
        let rem = boxed_slice_split_off(&mut vec, ..3);
        assert_eq!(vec.len(), 2);
        assert_eq!(rem.len(), 3);
    });

    TestWrap::expect().defaults(5).drops(5).run(|| {
        let mut vec = bump.alloc_iter(defaults().take(5)).into_boxu();
        let rem = boxed_slice_split_off(&mut vec, 1..4);
        assert_eq!(vec.len(), 2);
        assert_eq!(rem.len(), 3);
    });

    TestWrap::expect().defaults(5).drops(5).run(|| {
        let mut vec = bump.alloc_iter(defaults().take(5)).into_boxu();
        let rem = boxed_slice_split_off(&mut vec, ..);
        assert_eq!(vec.len(), 0);
        assert_eq!(rem.len(), 5);
    });
}

#[test]
fn test_vec_split_off_zst() {
    let bump: Bump = Bump::new();

    fn defaults() -> impl Iterator<Item = TestWrap<()>> {
        core::iter::repeat_with(Default::default)
    }

    TestWrap::expect().defaults(5).drops(5).run(|| {
        let mut vec = Vec::with_capacity_in(10, &bump);
        vec.extend(defaults().take(5));
        assert_eq!(vec.capacity(), usize::MAX);
        let rem = vec_split_off(&mut vec, 3..);
        assert_eq!(vec.len(), 3);
        assert_eq!(rem.len(), 2);
        assert_eq!(vec.capacity(), usize::MAX);
        assert_eq!(rem.capacity(), usize::MAX);
    });

    TestWrap::expect().defaults(5).drops(5).run(|| {
        let mut vec = Vec::with_capacity_in(10, &bump);
        vec.extend(defaults().take(5));
        assert_eq!(vec.capacity(), usize::MAX);
        let rem = vec_split_off(&mut vec, ..3);
        assert_eq!(vec.len(), 2);
        assert_eq!(rem.len(), 3);
        assert_eq!(vec.capacity(), usize::MAX);
        assert_eq!(rem.capacity(), usize::MAX);
    });

    TestWrap::expect().defaults(5).drops(5).run(|| {
        let mut vec = Vec::with_capacity_in(10, &bump);
        vec.extend(defaults().take(5));
        assert_eq!(vec.capacity(), usize::MAX);
        let rem = vec_split_off(&mut vec, 1..4);
        assert_eq!(vec.len(), 2);
        assert_eq!(rem.len(), 3);
        assert_eq!(vec.capacity(), usize::MAX);
        assert_eq!(rem.capacity(), usize::MAX);
    });

    TestWrap::expect().defaults(5).drops(5).run(|| {
        let mut vec = Vec::with_capacity_in(10, &bump);
        vec.extend(defaults().take(5));
        assert_eq!(vec.capacity(), usize::MAX);
        let rem = vec_split_off(&mut vec, ..);
        assert_eq!(vec.len(), 0);
        assert_eq!(rem.len(), 5);
        assert_eq!(vec.capacity(), usize::MAX);
        assert_eq!(rem.capacity(), usize::MAX);
    });
}

#[test]
fn test_boxed_slice_split_off() {
    let bump: Bump = Bump::new();

    {
        let mut vec = bump.alloc_slice_copy(&['a', 'b', 'c', 'd', 'e']).into_boxu();
        let rem = boxed_slice_split_off(&mut vec, 3..);
        assert_eq!(&*vec, ['a', 'b', 'c']);
        assert_eq!(&*rem, ['d', 'e']);
    }

    {
        let mut vec = bump.alloc_slice_copy(&['a', 'b', 'c', 'd', 'e']).into_boxu();
        let rem = boxed_slice_split_off(&mut vec, ..3);
        assert_eq!(&*vec, ['d', 'e']);
        assert_eq!(&*rem, ['a', 'b', 'c']);
    }

    {
        let mut vec = bump.alloc_slice_copy(&['a', 'b', 'c', 'd', 'e']).into_boxu();
        let rem = boxed_slice_split_off(&mut vec, 1..4);
        assert_eq!(&*vec, ['a', 'e']);
        assert_eq!(&*rem, ['b', 'c', 'd']);
    }

    {
        let mut vec = bump.alloc_slice_copy(&['a', 'b', 'c', 'd', 'e']).into_boxu();
        let rem = boxed_slice_split_off(&mut vec, ..);
        assert_eq!(&*vec, []);
        assert_eq!(&*rem, ['a', 'b', 'c', 'd', 'e']);
    }
}

#[test]
fn test_vec_split_off() {
    let bump: Bump = Bump::new();

    {
        let mut vec = Vec::<char, _>::with_capacity_in(10, &bump);
        vec_append(&mut vec, ['a', 'b', 'c', 'd', 'e']);
        let rem = vec_split_off(&mut vec, 3..);
        assert_eq!(vec, ['a', 'b', 'c']);
        assert_eq!(rem, ['d', 'e']);
        assert_eq!(vec.capacity(), 3);
        assert_eq!(rem.capacity(), 7);
    }

    {
        let mut vec = Vec::<char, _>::with_capacity_in(10, &bump);
        vec_append(&mut vec, ['a', 'b', 'c', 'd', 'e']);
        let rem = vec_split_off(&mut vec, ..3);
        assert_eq!(vec, ['d', 'e']);
        assert_eq!(rem, ['a', 'b', 'c']);
        assert_eq!(vec.capacity(), 7);
        assert_eq!(rem.capacity(), 3);
    }

    {
        let mut vec = Vec::<char, _>::with_capacity_in(10, &bump);
        vec_append(&mut vec, ['a', 'b', 'c', 'd', 'e']);
        let rem = vec_split_off(&mut vec, 1..4);
        assert_eq!(vec, ['a', 'e']);
        assert_eq!(rem, ['b', 'c', 'd']);
        assert_eq!(vec.capacity(), 2);
        assert_eq!(rem.capacity(), 8);
    }

    {
        let mut vec = Vec::<char, _>::with_capacity_in(10, &bump);
        vec_append(&mut vec, ['a', 'b', 'c', 'd', 'e']);
        let rem = vec_split_off(&mut vec, ..);
        assert_eq!(vec, []);
        assert_eq!(rem, ['a', 'b', 'c', 'd', 'e']);
        assert_eq!(vec.capacity(), 0);
        assert_eq!(rem.capacity(), 10);
    }
}

#[test]
fn test_boxed_str_split_off() {
    let bump: Bump = Bump::new();

    {
        let mut vec = bump.alloc_str("abcde").into_boxu();
        let rem = boxed_str_split_off(&mut vec, 3..);
        assert_eq!(&*vec, "abc");
        assert_eq!(&*rem, "de");
    }

    {
        let mut vec = bump.alloc_str("abcde").into_boxu();
        let rem = boxed_str_split_off(&mut vec, ..3);
        assert_eq!(&*vec, "de");
        assert_eq!(&*rem, "abc");
    }

    {
        let mut vec = bump.alloc_str("abcde").into_boxu();
        let rem = boxed_str_split_off(&mut vec, 1..4);
        assert_eq!(&*vec, "ae");
        assert_eq!(&*rem, "bcd");
    }

    {
        let mut vec = bump.alloc_str("abcde").into_boxu();
        let rem = boxed_str_split_off(&mut vec, ..);
        assert_eq!(&*vec, "");
        assert_eq!(&*rem, "abcde");
    }
}

#[test]
#[should_panic = "index is not on a char boundary"]
fn test_boxed_str_split_off_panic_front() {
    let bump: Bump = Bump::new();
    let mut string = bump.alloc_str("❤️❤️❤️").into_boxu();
    boxed_str_split_off(&mut string, 1..);
}

#[test]
#[should_panic = "index is not on a char boundary"]
fn test_boxed_str_split_off_panic_back() {
    let bump: Bump = Bump::new();
    let mut string = bump.alloc_str("❤️❤️❤️").into_boxu();
    let len = string.len();
    boxed_str_split_off(&mut string, ..len - 1);
}

#[test]
#[should_panic = "index is not on a char boundary"]
fn test_boxed_str_split_off_panic_middle_start() {
    let bump: Bump = Bump::new();
    let mut string = bump.alloc_str("❤️❤️❤️").into_boxu();
    let len = string.len();
    boxed_str_split_off(&mut string, (len / 3) + 1..(len / 3) * 2);
}

#[test]
#[should_panic = "index is not on a char boundary"]
fn test_boxed_str_split_off_panic_middle_end() {
    let bump: Bump = Bump::new();
    let mut string = bump.alloc_str("❤️❤️❤️").into_boxu();
    let len = string.len();
    boxed_str_split_off(&mut string, (len / 3)..(len / 3) * 2 - 1);
}

#[test]
#[should_panic = "index is not on a char boundary"]
fn test_boxed_str_split_off_panic_middle_same() {
    let bump: Bump = Bump::new();
    let mut string = bump.alloc_str("❤️❤️❤️").into_boxu();
    let len = string.len();
    boxed_str_split_off(&mut string, (len / 3) * 2 + 1..(len / 3) * 2 + 1);
}

#[test]
fn test_vec_compare_to_std() {
    let bump: Bump = Bump::new();

    let mut std = extra::vec!['a', 'b', 'c', 'd', 'e'];
    let mut bmp = extra::vec![in &bump; 'a', 'b', 'c', 'd', 'e'];

    let std_off = std.split_off(2);
    let bmp_off = vec_split_off(&mut bmp, 2..);

    assert_eq!(&*std, &*bmp);
    assert_eq!(&*std_off, &*bmp_off);
    assert_eq!(&*std, ['a', 'b']);
    assert_eq!(&*std_off, ['c', 'd', 'e']);
}

#[test]
fn test_boxed_str_compare_to_std() {
    let bump: Bump = Bump::new();

    let mut std = String::from("abcde");
    let mut bmp = bump.alloc_str("abcde").into_boxu();

    let std_off = std.split_off(2);
    let bmp_off = boxed_str_split_off(&mut bmp, 2..);

    assert_eq!(&*std, &*bmp);
    assert_eq!(&*std_off, &*bmp_off);
    assert_eq!(&*std, "ab");
    assert_eq!(&*std_off, "cde");
}

#[test]
fn test_vec_provenance_rhs() {
    let bump: Bump = Bump::new();
    let mut vec = bump.alloc_slice_copy(&[1u8, 2]).into_vec();
    let _ = vec_split_off(&mut vec, 2..);

    vec.push(3);
    assert_eq!(&*vec, &[1, 2, 3]);
}

#[test]
fn test_slice_provenance_rhs() {
    let bump: Bump = Bump::new();
    let mut boxed = bump.alloc_slice_copy(&[1u8, 2]).into_box();
    let _ = boxed_slice_split_off(&mut boxed, 2..);

    let mut vec = boxed.into_vec();
    vec.push(3);
    assert_eq!(&*vec, &[1, 2, 3]);
}

#[test]
fn test_str_provenance_rhs() {
    let bump: Bump = Bump::new();
    let mut boxed = bump.alloc_str("\x01\x02").into_box();
    let _ = boxed_str_split_off(&mut boxed, 2..);

    let mut vec = Box::<[u8], _>::from(boxed).into_vec();
    vec.push(3);
    assert_eq!(&*vec, &[1, 2, 3]);
}
