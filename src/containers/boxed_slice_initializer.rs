use core::{
    alloc::Allocator,
    mem::{ManuallyDrop, MaybeUninit, forget},
    ptr,
};

use alloc::boxed::Box;

use crate::{destructure::destructure, util::SizedTypeProperties};

/// Allows for initializing a `Box<[MaybeUninit<T>], A>` by pushing values.
/// On drop, this will drop the values that have been pushed so far.
pub(crate) struct BoxedSliceInitializer<T, A: Allocator> {
    pos: *mut T,
    end: *mut T, // if T is a ZST this is ptr + len

    slice: *mut [MaybeUninit<T>],
    allocator: ManuallyDrop<A>,
}

impl<T, A: Allocator> Drop for BoxedSliceInitializer<T, A> {
    fn drop(&mut self) {
        // Drop the elements that have been initialized so far.
        unsafe {
            let to_drop_len = self.init_len();
            let to_drop = ptr::slice_from_raw_parts_mut(self.start_mut(), to_drop_len);
            to_drop.drop_in_place();
        }

        // Deallocate the slice via reconstructing the `Box`.
        //
        // SAFETY: the given arguments come from a `into_raw_with_allocator` call
        unsafe { drop(Box::from_raw_in(self.slice, ManuallyDrop::take(&mut self.allocator))) };
    }
}

impl<T, A: Allocator> BoxedSliceInitializer<T, A> {
    #[inline(always)]
    pub(crate) fn new(boxed: Box<[MaybeUninit<T>], A>) -> Self {
        let (slice, allocator) = Box::into_raw_with_allocator(boxed);

        let len = slice.len();
        let pos = slice.cast::<T>();

        let end = if T::IS_ZST {
            pos.wrapping_byte_add(len)
        } else {
            unsafe { pos.add(len) }
        };

        Self {
            pos,
            end,
            slice,
            allocator: ManuallyDrop::new(allocator),
        }
    }

    #[inline(always)]
    fn start(&self) -> *const T {
        self.slice.cast()
    }

    #[inline(always)]
    fn start_mut(&mut self) -> *mut T {
        self.slice.cast()
    }

    #[inline(always)]
    fn init_len(&self) -> usize {
        if T::IS_ZST {
            self.pos.addr().wrapping_sub(self.start().addr())
        } else {
            unsafe { self.pos.cast_const().offset_from_unsigned(self.start()) }
        }
    }

    #[inline(always)]
    #[expect(unused)]
    fn len(&self) -> usize {
        if T::IS_ZST {
            self.end.addr().wrapping_sub(self.start().addr())
        } else {
            unsafe { self.end.offset_from_unsigned(self.start()) }
        }
    }

    #[inline(always)]
    pub(crate) fn is_full(&self) -> bool {
        self.pos == self.end
    }

    #[inline(always)]
    #[expect(unused)]
    pub(crate) fn push(&mut self, value: T) {
        self.push_with(|| value);
    }

    #[inline(always)]
    pub(crate) fn push_with(&mut self, f: impl FnOnce() -> T) {
        assert!(!self.is_full());
        unsafe { self.push_unchecked(f()) }
    }

    #[inline(always)]
    pub(crate) unsafe fn push_unchecked(&mut self, value: T) {
        debug_assert!(!self.is_full());

        unsafe {
            if T::IS_ZST {
                forget(value);
                self.pos = self.pos.wrapping_byte_add(1);
            } else {
                self.pos.write(value);
                self.pos = self.pos.add(1);
            }
        }
    }

    #[inline(always)]
    pub(crate) fn into_init(self) -> Box<[T], A> {
        assert!(self.is_full());
        unsafe { self.into_init_unchecked() }
    }

    /// # Safety
    ///
    /// `self.is_full()` must be `true`
    #[inline(always)]
    pub(crate) unsafe fn into_init_unchecked(self) -> Box<[T], A> {
        debug_assert!(self.is_full());
        destructure!(let Self { slice, allocator } = self);
        let allocator = ManuallyDrop::into_inner(allocator);

        // SAFETY: the given arguments come from a `into_raw_with_allocator` call
        let uninit = unsafe { Box::from_raw_in(slice, allocator) };

        // SAFETY: per the safety conditions we initialized all elements
        unsafe { Box::<[MaybeUninit<T>], A>::assume_init(uninit) }
    }
}
