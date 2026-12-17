use core::alloc::Allocator;

use crate::{Bump, Unmanaged, config::BumpConfig};

#[expect(clippy::missing_safety_doc)]
unsafe trait Sealed {}
unsafe impl<T: Sealed> Sealed for &T {}
unsafe impl<T: Sealed> Sealed for &mut T {}

/// Either a [`BumpAllocator`] or [`Unmanaged<'_>`].
///
/// [`BumpAllocator`]: crate::traits::BumpAllocator
#[expect(private_bounds, clippy::missing_safety_doc)]
pub unsafe trait BumpAllocatorOrUnmanaged: Allocator + Sealed {}
unsafe impl<T: BumpAllocatorOrUnmanaged> BumpAllocatorOrUnmanaged for &T {}
unsafe impl<T: BumpAllocatorOrUnmanaged> BumpAllocatorOrUnmanaged for &mut T {}

unsafe impl Sealed for Unmanaged<'_> {}
unsafe impl BumpAllocatorOrUnmanaged for Unmanaged<'_> {}

unsafe impl<const C: BumpConfig, A: Allocator> Sealed for Bump<'_, C, A> {}
unsafe impl<const C: BumpConfig, A: Allocator> BumpAllocatorOrUnmanaged for Bump<'_, C, A> {}
