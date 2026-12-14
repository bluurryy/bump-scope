use core::alloc::Allocator;

#[cfg(feature = "alloc")]
use core::{
    alloc::Layout,
    ffi::CStr,
    fmt,
    mem::MaybeUninit,
    ptr::{self, NonNull},
};

#[cfg(all(feature = "alloc", feature = "nightly"))]
use core::clone::CloneToUninit;

#[cfg(feature = "alloc")]
use alloc::boxed::Box;

use crate::{Bump, BumpClaimGuard, BumpScope, BumpScopeGuard, config::BumpConfig, traits::BumpAllocatorOrUnmanaged};

#[cfg(feature = "alloc")]
use crate::{
    Checkpoint,
    bump_allocation::IntoRef,
    containers::{BumpString, BumpVec},
    error_mode::ErrorMode,
    extra::{
        OwnedSlice, TakeOwnedSlice, box_from_utf8_unchecked, box_init, box_uninit_zst_slice_in, boxed_slice_init_clone,
        boxed_slice_init_fill, boxed_slice_init_fill_with, imp_vec_into_boxed_slice_without_shrink,
        vec_from_uninit_boxed_slice,
    },
    util::{SizedTypeProperties, ptr_result},
};

#[cfg(feature = "std")]
use crate::BumpPoolGuard;

#[allow(unused_imports)]
#[cfg(feature = "alloc")]
use crate::extra;

#[cfg(feature = "alloc")]
macro_rules! config {
    ($name:ident) => {
        const { crate::config::read::$name(<Self as RawBumpAllocator>::RAW_CONFIG) }
    };
}

/// See [`BumpAllocator`].
///
/// [`BumpAllocator`]: crate::traits::BumpAllocator
#[expect(clippy::missing_safety_doc)]
pub(crate) unsafe trait RawBumpAllocator: BumpAllocatorOrUnmanaged + Allocator + Sized {
    #[cfg(feature = "alloc")]
    const RAW_CONFIG: BumpConfig;

    /// The same as `checkpoint`.
    #[must_use]
    #[cfg(feature = "alloc")]
    fn raw_checkpoint(&self) -> Checkpoint;

    /// The same as `reset_to`.
    #[cfg(feature = "alloc")]
    unsafe fn raw_reset_to(&self, checkpoint: Checkpoint);

    /// A specialized version of [`allocate`](core::alloc::Allocator::allocate).
    ///
    /// Behaves like:
    /// ```
    /// # use core::{alloc::Layout, alloc::{Allocator, AllocError}, ptr::NonNull};
    /// # #[expect(dead_code)]
    /// # trait MyExt: Allocator {
    /// #     unsafe fn my_ext_fn(&self, layout: Layout) -> Result<NonNull<u8>, AllocError> {
    /// Ok(self.allocate(layout)?.cast::<u8>())
    /// #     }
    /// # }
    /// ```
    ///
    /// # Errors
    /// Errors if the allocation fails.
    #[cfg(feature = "alloc")]
    fn raw_alloc<E: ErrorMode>(&self, layout: Layout) -> Result<NonNull<u8>, E>;

    /// A specialized version of [`allocate`](core::alloc::Allocator::allocate).
    ///
    /// Behaves like:
    /// ```
    /// # use core::{alloc::Layout, alloc::{Allocator, AllocError}, ptr::NonNull};
    /// # #[expect(dead_code)]
    /// # trait MyExt: Allocator {
    /// #     unsafe fn my_ext_fn<T>(&self) -> Result<NonNull<T>, AllocError> {
    /// Ok(self.allocate(Layout::new::<T>())?.cast::<T>())
    /// #     }
    /// # }
    /// ```
    ///
    /// # Errors
    /// Errors if the allocation fails.
    #[cfg(feature = "alloc")]
    fn raw_alloc_sized<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E>;

    /// A specialized version of [`allocate`](core::alloc::Allocator::allocate).
    ///
    /// Behaves like:
    /// ```
    /// # extern crate alloc;
    /// # use core::{alloc::Layout, alloc::Allocator, ptr::NonNull, error::Error};
    /// # use alloc::boxed::Box;
    /// # #[expect(dead_code)]
    /// # trait MyExt: Allocator {
    /// #     unsafe fn my_ext_fn<T>(&self, len: usize) -> Result<NonNull<T>, Box<dyn Error>> {
    /// Ok(self.allocate(Layout::array::<T>(len)?)?.cast::<T>())
    /// #     }
    /// # }
    /// ```
    ///
    /// # Errors
    /// Errors if the allocation fails.
    #[cfg(feature = "alloc")]
    fn raw_alloc_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<T>, E>;

    /// A specialized version of [`allocate`](core::alloc::Allocator::allocate).
    ///
    /// Behaves like:
    /// ```
    /// # use core::{alloc::Layout, alloc::{Allocator, AllocError}, ptr::NonNull};
    /// # #[expect(dead_code)]
    /// # trait MyExt: Allocator {
    /// #     unsafe fn my_ext_fn<T>(&self, slice: &[T]) -> Result<NonNull<T>, AllocError> {
    /// Ok(self.allocate(Layout::for_value(slice))?.cast::<T>())
    /// #     }
    /// # }
    /// ```
    ///
    /// # Errors
    /// Errors if the allocation fails.
    #[cfg(feature = "alloc")]
    fn raw_alloc_slice_for<E: ErrorMode, T>(&self, slice: &[T]) -> Result<NonNull<T>, E>;

    /// FIXME: proper documentation
    ///
    /// The allocation takes up as much of the free space of the chunk as possible.
    ///
    /// # Errors
    /// Errors if the allocation fails.
    #[cfg(feature = "alloc")]
    fn raw_prepare_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<[T]>, E>;

    /// Allocate part of the slice returned from a [`raw_prepare_slice`] call.
    ///
    /// # Safety
    /// - `ptr` and `cap` must form the slice that has been returned from [`raw_prepare_slice`]
    /// - no allocation, grow, shrink or deallocate must have taken place since then
    /// - no resets must have taken place since then
    /// - `len` must be less than or equal to `cap`
    /// - the bump allocator must be [unclaimed] at the time [`raw_prepare_slice`] was called and when calling this function
    ///
    /// [`raw_prepare_slice`]: BumpAllocator::raw_prepare_slice
    /// [unclaimed]: BumpScope::claim
    #[cfg(feature = "alloc")]
    unsafe fn raw_commit_slice<T>(&self, ptr: NonNull<T>, len: usize, cap: usize) -> NonNull<[T]>;

    /// A specialized version of [`shrink`](core::alloc::Allocator::shrink).
    ///
    /// Behaves like the following code except that it returns `None`
    /// when the allocation remains unchanged and the pointer stays valid.
    /// ```
    /// # use core::{alloc::Layout, alloc::Allocator, ptr::NonNull};
    /// # #[expect(dead_code)]
    /// # trait MyExt: Allocator {
    /// #     unsafe fn my_ext_fn<T>(&self, ptr: NonNull<T>, old_len: usize, new_len: usize) -> NonNull<T> {
    /// self.shrink(ptr.cast(),
    ///     Layout::array::<T>(old_len).unwrap_unchecked(),
    ///     Layout::array::<T>(new_len).unwrap_unchecked(),
    /// ).unwrap_unchecked().cast()
    /// #     }
    /// # }
    /// ```
    ///
    /// # Safety
    /// Same safety conditions as for the code above apply.
    ///
    /// [shrink]: core::alloc::Allocator::shrink
    /// [array]: Layout::array
    #[cfg(feature = "alloc")]
    unsafe fn raw_shrink_slice<T>(&self, ptr: NonNull<T>, old_len: usize, new_len: usize) -> Option<NonNull<T>>;

    /// Prepares allocation for an instance of `T` memory.
    ///
    /// This is like [`raw_alloc_sized`], except that it doesn't change the bump pointer.
    ///
    /// # Errors
    /// Errors if the allocation fails.
    ///
    /// [`raw_alloc_sized`]: BumpScope::raw_alloc_sized
    #[cfg(feature = "alloc")]
    fn raw_prepare_sized_allocation<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E>;

    /// Returns the bump pointer.
    #[doc(hidden)]
    #[cfg(feature = "alloc")]
    fn raw_pos(&self) -> NonNull<u8>;

    /// Sets the bump pointer.
    #[cfg(feature = "alloc")]
    unsafe fn raw_set_pos(&self, addr: usize);

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box<E: ErrorMode, T>(&self, value: T) -> Result<Box<T, &Self>, E> {
        Ok(box_init(self.alloc_box_uninit()?, value))
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_with<E: ErrorMode, T>(&self, f: impl FnOnce() -> T) -> Result<Box<T, &Self>, E> {
        Ok(box_init(self.alloc_box_uninit()?, f()))
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_default<E: ErrorMode, T: Default>(&self) -> Result<Box<T, &Self>, E> {
        self.alloc_box_with(T::default)
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    #[cfg(feature = "nightly")]
    fn alloc_box_clone<E: ErrorMode, T: CloneToUninit + ?Sized>(&self, value: &T) -> Result<Box<T, &Self>, E> {
        let data = self.raw_alloc(Layout::for_value(value))?;
        let metadata = ptr::metadata(value);

        unsafe {
            value.clone_to_uninit(data.as_ptr());
            let ptr = ptr::from_raw_parts_mut(data.as_ptr(), metadata);
            Ok(Box::from_raw_in(ptr, self))
        }
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_uninit<E: ErrorMode, T>(&self) -> Result<Box<T, &Self>, E> {
        if T::IS_ZST {
            return unsafe { Ok(Box::from_raw_in(ptr::dangling_mut(), self)) };
        }

        let ptr = self.raw_alloc_sized()?.as_ptr();
        unsafe { Ok(Box::from_raw_in(ptr, self)) }
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_slice_move<E: ErrorMode, T>(&self, slice: impl OwnedSlice<Item = T>) -> Result<Box<[T], &Self>, E> {
        unsafe {
            let mut owned_slice = slice.into_take_owned_slice();
            let owned_slice_ref = owned_slice.owned_slice_ref();

            let len = owned_slice_ref.len();
            let src = owned_slice_ref.as_ptr();
            let dst = self.raw_alloc(Layout::for_value(owned_slice_ref))?.as_ptr().cast();
            ptr::copy_nonoverlapping(src, dst, len);

            owned_slice.take_owned_slice();
            Ok(Box::from_raw_in(ptr::slice_from_raw_parts_mut(dst, len), self))
        }
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_slice_copy<E: ErrorMode, T: Copy>(&self, slice: &[T]) -> Result<Box<[T], &Self>, E> {
        if T::IS_ZST {
            return Ok(boxed_slice_init_clone(box_uninit_zst_slice_in(slice.len(), self), slice));
        }

        let len = slice.len();
        let src = slice.as_ptr();
        let dst = self.raw_alloc_slice_for(slice)?.as_ptr();

        unsafe {
            core::ptr::copy_nonoverlapping(src, dst, len);
            Ok(Box::from_raw_in(ptr::slice_from_raw_parts_mut(dst, len), self))
        }
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_slice_clone<E: ErrorMode, T: Clone>(&self, slice: &[T]) -> Result<Box<[T], &Self>, E> {
        Ok(boxed_slice_init_clone(self.alloc_box_uninit_slice_for(slice)?, slice))
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_slice_fill<E: ErrorMode, T: Clone>(&self, len: usize, value: T) -> Result<Box<[T], &Self>, E> {
        Ok(boxed_slice_init_fill(self.alloc_box_uninit_slice(len)?, value))
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_slice_fill_with<E: ErrorMode, T>(&self, len: usize, f: impl FnMut() -> T) -> Result<Box<[T], &Self>, E> {
        Ok(boxed_slice_init_fill_with(self.alloc_box_uninit_slice(len)?, f))
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_uninit_slice<E: ErrorMode, T>(&self, len: usize) -> Result<Box<[MaybeUninit<T>], &Self>, E> {
        if T::IS_ZST {
            return Ok(box_uninit_zst_slice_in(len, self));
        }

        let ptr = self.raw_alloc_slice::<E, MaybeUninit<T>>(len)?.as_ptr();

        unsafe {
            let slice_ptr = ptr::slice_from_raw_parts_mut(ptr, len);
            Ok(Box::from_raw_in(slice_ptr, self))
        }
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_uninit_slice_for<E: ErrorMode, T, U>(&self, slice: &[U]) -> Result<Box<[MaybeUninit<T>], &Self>, E> {
        if U::LAYOUT != T::LAYOUT {
            return self.alloc_box_uninit_slice(slice.len());
        }

        let ptr = self.raw_alloc_slice_for(slice)?.cast::<MaybeUninit<T>>().as_ptr();

        unsafe {
            let slice_ptr = ptr::slice_from_raw_parts_mut(ptr, slice.len());
            Ok(Box::from_raw_in(slice_ptr, self))
        }
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_str<E: ErrorMode>(&self, src: &str) -> Result<Box<str, &Self>, E> {
        let bytes = self.alloc_box_slice_copy(src.as_bytes())?;

        // SAFETY: src is utf8 so this is too
        Ok(unsafe { box_from_utf8_unchecked(bytes) })
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_fmt<E: ErrorMode>(&self, args: fmt::Arguments) -> Result<Box<str, &Self>, E> {
        if let Some(string) = args.as_str() {
            return self.alloc_box_str(string);
        }

        let mut string = BumpString::<_, E>::new_in(self);
        string.write_fmt(args)?;
        Ok(string.into_str())
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_cstr<E: ErrorMode>(&self, src: &CStr) -> Result<IntoRef<CStr, &Self>, E> {
        let (slice, _) = Box::into_raw_with_allocator(self.alloc_box_slice_copy(src.to_bytes_with_nul())?);

        // SAFETY: input is `CStr` so this is too
        let ptr = unsafe { CStr::from_bytes_with_nul_unchecked(&*slice) };

        Ok(unsafe { IntoRef::new(ptr, self) })
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_cstr_from_str<E: ErrorMode>(&self, src: &str) -> Result<IntoRef<CStr, &Self>, E> {
        let src = src.as_bytes();

        if let Some(nul) = src.iter().position(|&c| c == b'\0') {
            let bytes_with_nul = unsafe { src.get_unchecked(..nul + 1) };
            let cstr = unsafe { CStr::from_bytes_with_nul_unchecked(bytes_with_nul) };
            self.alloc_box_cstr(cstr)
        } else {
            // `src` contains no null
            let dst = self.raw_alloc_slice::<E, u8>(src.len() + 1)?;

            unsafe {
                core::ptr::copy_nonoverlapping(src.as_ptr(), dst.as_ptr(), src.len());
                dst.as_ptr().add(src.len()).write(0);

                let bytes = core::slice::from_raw_parts(dst.as_ptr(), src.len() + 1);
                let ptr = CStr::from_bytes_with_nul_unchecked(bytes);

                Ok(IntoRef::new(ptr, self))
            }
        }
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_cstr_fmt<E: ErrorMode>(&self, args: fmt::Arguments) -> Result<IntoRef<CStr, &Self>, E> {
        if let Some(string) = args.as_str() {
            return self.alloc_box_cstr_from_str(string);
        }

        let mut string = BumpString::<_, E>::new_in(self);
        string.write_fmt(args)?;
        string.into_cstr()
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_iter<E: ErrorMode, T>(&self, iter: impl IntoIterator<Item = T>) -> Result<Box<[T], &Self>, E> {
        let mut vec = BumpVec::<T, _, E>::new_in(self);
        vec.extend(iter)?;
        Ok(vec.into_boxed_slice())
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_iter_exact<E, T, I>(&self, iter: impl IntoIterator<Item = T, IntoIter = I>) -> Result<Box<[T], &Self>, E>
    where
        E: ErrorMode,
        I: ExactSizeIterator<Item = T>,
    {
        let iter = iter.into_iter();
        let (len, _) = iter.size_hint();
        let uninit = self.alloc_box_uninit_slice(len)?;
        let mut vec = vec_from_uninit_boxed_slice(uninit);
        // This can't fail due to allocation since `.take(len)` ensures the vec doesn't grow.
        vec.extend(iter.into_iter().take(len));
        let init = imp_vec_into_boxed_slice_without_shrink(vec);
        Ok(init)
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_try_with<M: ErrorMode, T, E>(
        &self,
        f: impl FnOnce() -> Result<T, E>,
    ) -> Result<Result<Box<T, &Self>, E>, M> {
        if T::IS_ZST {
            return match f() {
                Ok(value) => Ok(Ok(Box::new_in(value, self))),
                Err(error) => Ok(Err(error)),
            };
        }

        let checkpoint_before_alloc = self.raw_checkpoint();
        let uninit = self.alloc_box_uninit::<M, Result<T, E>>()?;
        let ptr = Box::into_raw_with_allocator(uninit).0.cast::<Result<T, E>>();

        // When bumping downwards the chunk's position is the same as `ptr`.
        // Using `ptr` is faster so we use that.
        let pos = if config!(upwards) {
            self.raw_pos().as_ptr()
        } else {
            ptr.cast::<u8>()
        };

        Ok(unsafe {
            ptr.write(f());

            match ptr_result(ptr) {
                Ok(value) => Ok(Box::from_raw_in(value, self)),
                Err(error) => Err({
                    let error = error.read();

                    // If `f` made allocations on this bump allocator we can't shrink the allocation.
                    let can_shrink = pos == self.raw_pos().as_ptr();

                    if can_shrink {
                        self.raw_reset_to(checkpoint_before_alloc);
                    }

                    error
                }),
            }
        })
    }
}

unsafe impl<B: RawBumpAllocator> RawBumpAllocator for &B {
    #[cfg(feature = "alloc")]
    const RAW_CONFIG: BumpConfig = B::RAW_CONFIG;

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn raw_checkpoint(&self) -> Checkpoint {
        B::raw_checkpoint(self)
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    unsafe fn raw_reset_to(&self, checkpoint: Checkpoint) {
        unsafe { B::raw_reset_to(self, checkpoint) };
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn raw_alloc<E: ErrorMode>(&self, layout: Layout) -> Result<NonNull<u8>, E> {
        B::raw_alloc::<E>(self, layout)
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn raw_alloc_sized<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
        B::raw_alloc_sized::<E, T>(self)
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn raw_alloc_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<T>, E> {
        B::raw_alloc_slice(self, len)
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn raw_alloc_slice_for<E: ErrorMode, T>(&self, slice: &[T]) -> Result<NonNull<T>, E> {
        B::raw_alloc_slice_for(self, slice)
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn raw_prepare_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<[T]>, E> {
        B::raw_prepare_slice(self, len)
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    unsafe fn raw_commit_slice<T>(&self, ptr: NonNull<T>, len: usize, cap: usize) -> NonNull<[T]> {
        unsafe { B::raw_commit_slice(self, ptr, len, cap) }
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    unsafe fn raw_shrink_slice<T>(&self, ptr: NonNull<T>, old_len: usize, new_len: usize) -> Option<NonNull<T>> {
        unsafe { B::raw_shrink_slice(self, ptr, old_len, new_len) }
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn raw_prepare_sized_allocation<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
        B::raw_prepare_sized_allocation(self)
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn raw_pos(&self) -> NonNull<u8> {
        B::raw_pos(self)
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    unsafe fn raw_set_pos(&self, addr: usize) {
        unsafe { B::raw_set_pos(self, addr) };
    }
}
unsafe impl<B: RawBumpAllocator> RawBumpAllocator for &mut B {
    #[cfg(feature = "alloc")]
    const RAW_CONFIG: BumpConfig = B::RAW_CONFIG;

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn raw_checkpoint(&self) -> Checkpoint {
        B::raw_checkpoint(self)
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    unsafe fn raw_reset_to(&self, checkpoint: Checkpoint) {
        unsafe { B::raw_reset_to(self, checkpoint) };
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn raw_alloc<E: ErrorMode>(&self, layout: Layout) -> Result<NonNull<u8>, E> {
        B::raw_alloc::<E>(self, layout)
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn raw_alloc_sized<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
        B::raw_alloc_sized::<E, T>(self)
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn raw_alloc_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<T>, E> {
        B::raw_alloc_slice(self, len)
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn raw_alloc_slice_for<E: ErrorMode, T>(&self, slice: &[T]) -> Result<NonNull<T>, E> {
        B::raw_alloc_slice_for(self, slice)
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn raw_prepare_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<[T]>, E> {
        B::raw_prepare_slice(self, len)
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    unsafe fn raw_commit_slice<T>(&self, ptr: NonNull<T>, len: usize, cap: usize) -> NonNull<[T]> {
        unsafe { B::raw_commit_slice(self, ptr, len, cap) }
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    unsafe fn raw_shrink_slice<T>(&self, ptr: NonNull<T>, old_len: usize, new_len: usize) -> Option<NonNull<T>> {
        unsafe { B::raw_shrink_slice(self, ptr, old_len, new_len) }
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn raw_prepare_sized_allocation<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
        B::raw_prepare_sized_allocation(self)
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn raw_pos(&self) -> NonNull<u8> {
        B::raw_pos(self)
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    unsafe fn raw_set_pos(&self, addr: usize) {
        unsafe { B::raw_set_pos(self, addr) };
    }
}

macro_rules! impl_items {
    ($C:ident, $A:ident) => {
        #[cfg(feature = "alloc")]
        const RAW_CONFIG: BumpConfig = $C;

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn raw_checkpoint(&self) -> Checkpoint {
            self.raw().checkpoint()
        }

        #[inline(always)]
        #[cfg(feature = "alloc")]
        unsafe fn raw_reset_to(&self, checkpoint: Checkpoint) {
            unsafe { self.raw().reset_to(checkpoint) }
        }

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn raw_alloc<E: ErrorMode>(&self, layout: Layout) -> Result<NonNull<u8>, E> {
            self.raw().raw_alloc(layout)
        }

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn raw_alloc_sized<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
            self.raw().raw_alloc_sized()
        }

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn raw_alloc_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<T>, E> {
            self.raw().raw_alloc_slice(len)
        }

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn raw_alloc_slice_for<E: ErrorMode, T>(&self, slice: &[T]) -> Result<NonNull<T>, E> {
            self.raw().raw_alloc_slice_for(slice)
        }

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn raw_prepare_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<[T]>, E> {
            self.raw().raw_prepare_slice(len)
        }

        #[inline(always)]
        #[cfg(feature = "alloc")]
        unsafe fn raw_commit_slice<T>(&self, ptr: NonNull<T>, len: usize, cap: usize) -> NonNull<[T]> {
            unsafe { self.raw().raw_commit_slice(ptr, len, cap) }
        }

        #[inline(always)]
        #[cfg(feature = "alloc")]
        unsafe fn raw_shrink_slice<T>(&self, ptr: NonNull<T>, old_len: usize, new_len: usize) -> Option<NonNull<T>> {
            unsafe { self.raw().raw_shrink_slice(ptr, old_len, new_len) }
        }

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn raw_prepare_sized_allocation<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
            self.raw().raw_prepare_sized_allocation()
        }

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn raw_pos(&self) -> NonNull<u8> {
            self.raw().raw_pos()
        }

        #[inline(always)]
        #[cfg(feature = "alloc")]
        unsafe fn raw_set_pos(&self, addr: usize) {
            unsafe { self.raw().raw_set_pos(addr) };
        }
    };
}

unsafe impl<const C: BumpConfig, A: Allocator> RawBumpAllocator for Bump<C, A> {
    impl_items!(C, A);
}

unsafe impl<const C: BumpConfig, A: Allocator> RawBumpAllocator for BumpScope<'_, C, A> {
    impl_items!(C, A);
}

unsafe impl<const C: BumpConfig, A: Allocator> RawBumpAllocator for BumpClaimGuard<'_, '_, C, A> {
    impl_items!(C, A);
}

unsafe impl<const C: BumpConfig, A: Allocator> RawBumpAllocator for BumpScopeGuard<'_, C, A> {
    impl_items!(C, A);
}

#[cfg(feature = "std")]
unsafe impl<const C: BumpConfig, A: Allocator> RawBumpAllocator for BumpPoolGuard<'_, C, A> {
    impl_items!(C, A);
}
