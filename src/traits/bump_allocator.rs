use core::alloc::Allocator;

use crate::{
    Bump, Checkpoint,
    config::BumpConfig,
    doc,
    traits::{BumpAllocatorOrUnmanaged, RawBumpAllocator},
};

#[allow(unused_imports)]
#[cfg(feature = "alloc")]
use crate::extra;

#[expect(clippy::missing_safety_doc)]
unsafe trait Sealed: RawBumpAllocator + Sized {}
unsafe impl<T: Sealed> Sealed for &T {}
unsafe impl<T: Sealed> Sealed for &mut T {}

/// A bump allocator.
///
/// # Safety
/// This trait provides additional guarantees on top of [`Allocator`] and laxer safety conditions for its methods:
/// - You can call `grow*`, `shrink` and `deallocate` with pointers from a non-[equivalent] `BumpAllocator`.
///   - used for [`extra::box_replace_allocator`] and [`extra::vec_replace_allocator`]
/// - Memory blocks can be split.
///   - used for [`extra::vec_split_off`], [`extra::boxed_slice_split_off`], [`extra::boxed_str_split_off`]
/// - `shrink` never errors unless the new alignment is greater
///
/// [equivalent]: https://doc.rust-lang.org/nightly/std/alloc/trait.Allocator.html#equivalent-allocators
#[expect(private_bounds)]
pub unsafe trait BumpAllocator: Allocator + BumpAllocatorOrUnmanaged + Sealed {
    doc::no_doctest::doc_checkpoint! {
        #[must_use]
        fn checkpoint(&self) -> Checkpoint;
    }

    doc::no_doctest::doc_reset_to! {
        unsafe fn reset_to(&self, checkpoint: Checkpoint);
    }
}

unsafe impl<B: BumpAllocator> BumpAllocator for &B {
    #[inline(always)]
    fn checkpoint(&self) -> Checkpoint {
        B::checkpoint(self)
    }

    #[inline(always)]
    unsafe fn reset_to(&self, checkpoint: Checkpoint) {
        unsafe { B::reset_to(self, checkpoint) };
    }
}

unsafe impl<B: BumpAllocator> BumpAllocator for &mut B {
    #[inline(always)]
    fn checkpoint(&self) -> Checkpoint {
        B::checkpoint(self)
    }

    #[inline(always)]
    unsafe fn reset_to(&self, checkpoint: Checkpoint) {
        unsafe { B::reset_to(self, checkpoint) };
    }
}

unsafe impl<const C: BumpConfig, A: Allocator> Sealed for Bump<'_, C, A> {}
