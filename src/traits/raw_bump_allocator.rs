use core::{
    alloc::{Allocator, Layout},
    ptr::NonNull,
};

#[cfg(feature = "alloc")]
#[cfg(any(feature = "bytemuck", feature = "zerocopy-08"))]
use core::{mem::MaybeUninit, ptr};

#[cfg(feature = "alloc")]
#[cfg(any(feature = "bytemuck", feature = "zerocopy-08"))]
use alloc::boxed::Box;

use crate::{error_mode::ErrorMode, traits::BumpAllocatorOrUnmanaged};

#[cfg(feature = "alloc")]
#[cfg(any(feature = "bytemuck", feature = "zerocopy-08"))]
use crate::{extra::box_uninit_zst_slice_in, util::SizedTypeProperties};

#[allow(unused_imports)]
#[cfg(feature = "alloc")]
use crate::extra;

/// See [`BumpAllocator`].
///
/// [`BumpAllocator`]: crate::traits::BumpAllocator
#[expect(clippy::missing_safety_doc)]
pub(crate) unsafe trait RawBumpAllocator: BumpAllocatorOrUnmanaged + Allocator + Sized {
    #[inline(always)]
    #[cfg(feature = "alloc")]
    #[cfg(any(feature = "bytemuck", feature = "zerocopy-08"))]
    fn alloc_box_uninit<E: ErrorMode, T>(&self) -> Result<Box<T, &Self>, E> {
        if T::IS_ZST {
            return unsafe { Ok(Box::from_raw_in(ptr::dangling_mut(), self)) };
        }

        let ptr = self.raw_alloc_sized()?.as_ptr();
        unsafe { Ok(Box::from_raw_in(ptr, self)) }
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    #[cfg(any(feature = "bytemuck", feature = "zerocopy-08"))]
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
    /// - the bump allocator must be *unclaimed* at the time [`raw_prepare_slice`] was called and when calling this function
    ///
    /// [`raw_prepare_slice`]: BumpAllocator::raw_prepare_slice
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
}

unsafe impl<B: RawBumpAllocator> RawBumpAllocator for &B {
    #[inline(always)]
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
        B::raw_prepare_slice::<E, T>(self, len)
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
}
unsafe impl<B: RawBumpAllocator> RawBumpAllocator for &mut B {
    #[inline(always)]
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
        B::raw_prepare_slice::<E, T>(self, len)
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
}
