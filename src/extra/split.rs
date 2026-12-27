use core::{
    alloc::Allocator,
    mem,
    ops::{Range, RangeBounds},
    ptr,
};

use alloc::{boxed::Box, vec::Vec};

use crate::{
    extra::{assert_char_boundary, box_empty_slice_in, box_empty_str_in, ptr_from_utf8},
    polyfill,
    traits::BumpAllocatorOrUnmanaged,
    util::SizedTypeProperties,
};

/// Splits the vector in two by removing the specified range.
///
/// Unlike <code>Vec::[split_off](alloc::vec::Vec::split_off)</code> this method
/// **does not allocate** and does not change the order of the elements.
///
/// The excess capacity may end up in either vector.
///
/// # Panics
/// Panics if the starting point is greater than the end point or if the end point is greater than the length of the vector.
///
/// # Complexity
/// This operation takes `O(1)` time if either the range starts at 0, ends at `len`, or is empty.
/// Otherwise it takes `O(min(end, len - start))` time.
///
/// # Examples
/// ```
/// use bump_scope::{Bump, extra::vec_split_off};
/// let bump: Bump = Bump::new();
///
/// let mut vec = Vec::new_in(&bump);
/// vec.extend([1, 2, 3, 4, 5, 6, 7, 8]);
///
/// let front = vec_split_off(&mut vec, ..2);
/// assert_eq!(&*front, [1, 2]);
/// assert_eq!(&*vec, [3, 4, 5, 6, 7, 8]);
///
/// let back = vec_split_off(&mut vec, 4..);
/// assert_eq!(&*back, [7, 8]);
/// assert_eq!(&*vec, [3, 4, 5, 6]);
///
/// let middle = vec_split_off(&mut vec, 1..3);
/// assert_eq!(&*middle, [4, 5]);
/// assert_eq!(&*vec, [3, 6]);
///
/// let rest = vec_split_off(&mut vec, ..);
/// assert_eq!(&*rest, [3, 6]);
/// assert_eq!(&*vec, []);
/// ```
#[inline]
pub fn vec_split_off<T, A>(vec: &mut Vec<T, A>, range: impl RangeBounds<usize>) -> Vec<T, A>
where
    A: BumpAllocatorOrUnmanaged + Clone,
{
    let len = vec.len();
    let Range { start, end } = polyfill::slice::range(range, ..len);

    unsafe {
        if T::IS_ZST {
            let range_len = end - start;
            let remaining_len = len - range_len;

            vec.set_len(remaining_len);

            // capacity of zst vectors is always usize::MAX
            // see https://doc.rust-lang.org/stable/std/vec/struct.Vec.html#method.capacity
            let capacity = usize::MAX;

            return Vec::from_raw_parts_in(ptr::dangling_mut(), range_len, capacity, vec.allocator().clone());
        }

        if end == len {
            return vec_split_off_at(vec, Retain::Lhs, start);
        }

        if start == 0 {
            return vec_split_off_at(vec, Retain::Rhs, end);
        }

        if start == end {
            return Vec::new_in(vec.allocator().clone());
        }

        let head_len = start;
        let tail_len = len - end;

        let range_len = end - start;
        let remaining_len = len - range_len;

        if head_len < tail_len {
            // move the range of elements to split off to the start
            vec.get_unchecked_mut(..end).rotate_right(range_len);

            vec_split_off_at(vec, Retain::Rhs, range_len)
        } else {
            // move the range of elements to split off to the end
            vec.get_unchecked_mut(start..).rotate_left(range_len);

            vec_split_off_at(vec, Retain::Lhs, remaining_len)
        }
    }
}

/// Splits the boxed slice in two by removing the specified range.
///
/// Unlike <code>Vec::[split_off](alloc::vec::Vec::split_off)</code> this method
/// **does not allocate** and does not change the order of the elements.
///
/// # Panics
/// Panics if the starting point is greater than the end point or if the end point is greater than the length of the vector.
///
/// # Complexity
/// This operation takes `O(1)` time if either the range starts at 0, ends at `len`, or is empty.
/// Otherwise it takes `O(min(end, len - start))` time.
///
/// # Examples
/// ```
/// use bump_scope::{Bump, extra::boxed_slice_split_off};
///
/// let bump: Bump = Bump::new();
///
/// let mut slice = bump.alloc_slice_copy(&[1, 2, 3, 4, 5, 6, 7, 8]).into_boxu();
///
/// let front = boxed_slice_split_off(&mut slice, ..2);
/// assert_eq!(&*front, [1, 2]);
/// assert_eq!(&*slice, [3, 4, 5, 6, 7, 8]);
///
/// let back = boxed_slice_split_off(&mut slice, 4..);
/// assert_eq!(&*back, [7, 8]);
/// assert_eq!(&*slice, [3, 4, 5, 6]);
///
/// let middle = boxed_slice_split_off(&mut slice, 1..3);
/// assert_eq!(&*middle, [4, 5]);
/// assert_eq!(&*slice, [3, 6]);
///
/// let rest = boxed_slice_split_off(&mut slice, ..);
/// assert_eq!(&*rest, [3, 6]);
/// assert_eq!(&*slice, []);
/// ```
#[inline]
pub fn boxed_slice_split_off<T, A>(boxed: &mut Box<[T], A>, range: impl RangeBounds<usize>) -> Box<[T], A>
where
    A: BumpAllocatorOrUnmanaged + Clone,
{
    let len = boxed.len();
    let Range { start, end } = polyfill::slice::range(range, ..len);

    if T::IS_ZST {
        return unsafe { boxed_slice_split_off_at(boxed, Retain::Rhs, end - start) };
    }

    if end == len {
        return unsafe { boxed_slice_split_off_at(boxed, Retain::Lhs, start) };
    }

    if start == 0 {
        return unsafe { boxed_slice_split_off_at(boxed, Retain::Rhs, end) };
    }

    if start == end {
        return box_empty_slice_in(Box::allocator(boxed).clone());
    }

    let head_len = start;
    let tail_len = len - end;

    let range_len = end - start;
    let remaining_len = len - range_len;

    unsafe {
        if head_len < tail_len {
            // move the range of elements to split off to the start
            boxed.get_unchecked_mut(..end).rotate_right(range_len);

            boxed_slice_split_off_at(boxed, Retain::Rhs, end - start)
        } else {
            // move the range of elements to split off to the end
            boxed.get_unchecked_mut(start..).rotate_left(range_len);

            boxed_slice_split_off_at(boxed, Retain::Lhs, remaining_len)
        }
    }
}

/// Splits the boxed string in two by removing the specified range.
///
/// Unlike <code>Vec::[split_off](alloc::vec::Vec::split_off)</code> this method
/// **does not allocate** and does not change the order of the elements.
///
/// # Panics
/// Panics if the starting point is greater than the end point or if the end point is greater than the length of the vector.
///
/// Panics if the starting point or end point does not lie on a [`char`] boundary.
///
/// # Complexity
/// This operation takes `O(1)` time if either the range starts at 0, ends at `len`, or is empty.
/// Otherwise it takes `O(min(end, len - start))` time.
///
/// # Examples
/// ```
/// use bump_scope::{Bump, extra::boxed_str_split_off};
///
/// let bump: Bump = Bump::new();
///
/// let mut string = bump.alloc_str("foobarbazqux").into_boxu();
///
/// let foo = boxed_str_split_off(&mut string, ..3);
/// assert_eq!(&*foo, "foo");
/// assert_eq!(&*string, "barbazqux");
///
/// let qux = boxed_str_split_off(&mut string, 6..);
/// assert_eq!(&*qux, "qux");
/// assert_eq!(&*string, "barbaz");
///
/// let rb = boxed_str_split_off(&mut string, 2..4);
/// assert_eq!(&*rb, "rb");
/// assert_eq!(&*string, "baaz");
///
/// let rest = boxed_str_split_off(&mut string, ..);
/// assert_eq!(&*rest, "baaz");
/// assert_eq!(&*string, "");
/// ```
#[inline]
pub fn boxed_str_split_off<A>(boxed: &mut Box<str, A>, range: impl RangeBounds<usize>) -> Box<str, A>
where
    A: BumpAllocatorOrUnmanaged + Clone,
{
    let len = boxed.len();
    let Range { start, end } = polyfill::slice::range(range, ..len);

    if end == len {
        assert_char_boundary(boxed, start);
        return unsafe { boxed_str_split_off_at(boxed, Retain::Lhs, start) };
    }

    if start == 0 {
        assert_char_boundary(boxed, end);
        return unsafe { boxed_str_split_off_at(boxed, Retain::Rhs, end) };
    }

    assert_char_boundary(boxed, start);

    if start == end {
        return box_empty_str_in(Box::allocator(boxed).clone());
    }

    assert_char_boundary(boxed, end);

    let head_len = start;
    let tail_len = len - end;

    let range_len = end - start;
    let remaining_len = len - range_len;

    unsafe {
        if head_len < tail_len {
            // move the range of elements to split off to the start
            boxed.as_bytes_mut().get_unchecked_mut(..end).rotate_right(range_len);

            boxed_str_split_off_at(boxed, Retain::Rhs, end - start)
        } else {
            // move the range of elements to split off to the end
            boxed.as_bytes_mut().get_unchecked_mut(start..).rotate_left(range_len);

            boxed_str_split_off_at(boxed, Retain::Lhs, remaining_len)
        }
    }
}

#[derive(Clone, Copy)]
enum Retain {
    Lhs,
    Rhs,
}

#[inline(always)]
unsafe fn vec_split_off_at<T, A>(vec: &mut Vec<T, A>, retain: Retain, i: usize) -> Vec<T, A>
where
    A: BumpAllocatorOrUnmanaged + Clone,
{
    assert!(!T::IS_ZST, "not handled here, see `vec_split_off`");

    let replacement = Vec::<T, A>::new_in(vec.allocator().clone());
    let (ptr, len, cap, alloc) = Vec::into_raw_parts_with_allocator(mem::replace(vec, replacement));

    unsafe {
        match retain {
            Retain::Lhs => {
                let replacement = Vec::from_raw_parts_in(ptr, i, i, alloc);
                let alloc = Vec::into_raw_parts_with_allocator(mem::replace(vec, replacement)).3;
                Vec::from_raw_parts_in(ptr.add(i), len - i, cap - i, alloc)
            }
            Retain::Rhs => {
                let replacement = Vec::from_raw_parts_in(ptr.add(i), len - i, cap - i, alloc);
                let alloc = Vec::into_raw_parts_with_allocator(mem::replace(vec, replacement)).3;
                Vec::from_raw_parts_in(ptr, i, i, alloc)
            }
        }
    }
}

#[inline(always)]
unsafe fn boxed_slice_split_off_at<T, A>(boxed: &mut Box<[T], A>, retain: Retain, i: usize) -> Box<[T], A>
where
    A: BumpAllocatorOrUnmanaged + Clone,
{
    unsafe fn from_raw<T, A: Allocator>(ptr: *mut T, len: usize, alloc: A) -> Box<[T], A> {
        let slice: *mut [T] = ptr::slice_from_raw_parts_mut(ptr, len);
        unsafe { Box::from_raw_in(slice, alloc) }
    }

    let len = <[T]>::len(boxed);
    let replacement: Box<[T], A> = Box::<[T; 0], A>::new_in([], Box::allocator(boxed).clone());
    let (ptr, alloc) = Box::into_raw_with_allocator(mem::replace(boxed, replacement));
    let ptr = ptr.cast::<T>();

    unsafe {
        match retain {
            Retain::Lhs => {
                let replacement = from_raw(ptr, i, alloc);
                let alloc = Box::into_raw_with_allocator(mem::replace(boxed, replacement)).1;
                from_raw(ptr.add(i), len - i, alloc)
            }
            Retain::Rhs => {
                let replacement = from_raw(ptr.add(i), len - i, alloc);
                let alloc = Box::into_raw_with_allocator(mem::replace(boxed, replacement)).1;
                from_raw(ptr, i, alloc)
            }
        }
    }
}

#[inline(always)]
unsafe fn boxed_str_split_off_at<A>(boxed: &mut Box<str, A>, retain: Retain, i: usize) -> Box<str, A>
where
    A: BumpAllocatorOrUnmanaged + Clone,
{
    unsafe fn from_raw<A: Allocator>(ptr: *mut u8, len: usize, alloc: A) -> Box<str, A> {
        let slice: *mut [u8] = ptr::slice_from_raw_parts_mut(ptr, len);
        let str: *mut str = slice as *mut str;
        unsafe { Box::from_raw_in(str, alloc) }
    }

    let len = <str>::len(boxed);
    let raw = ptr_from_utf8(ptr::slice_from_raw_parts_mut(ptr::dangling_mut(), 0));
    let replacement = unsafe { Box::<str, A>::from_raw_in(raw, Box::allocator(boxed).clone()) };
    let (ptr, alloc) = Box::into_raw_with_allocator(mem::replace(boxed, replacement));
    let ptr = ptr.cast::<u8>();

    unsafe {
        match retain {
            Retain::Lhs => {
                let replacement = from_raw(ptr, i, alloc);
                let alloc = Box::into_raw_with_allocator(mem::replace(boxed, replacement)).1;
                from_raw(ptr.add(i), len - i, alloc)
            }
            Retain::Rhs => {
                let replacement = from_raw(ptr.add(i), len - i, alloc);
                let alloc = Box::into_raw_with_allocator(mem::replace(boxed, replacement)).1;
                from_raw(ptr, i, alloc)
            }
        }
    }
}
