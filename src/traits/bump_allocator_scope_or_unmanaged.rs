use core::alloc::Allocator;

use crate::{Bump, Unmanaged, config::BumpConfig};

#[expect(clippy::missing_safety_doc)]
unsafe trait Sealed {}
unsafe impl<T: Sealed> Sealed for &T {}
unsafe impl<T: Sealed> Sealed for &mut T {}

/// Either a [`BumpAllocatorScope<'a>`] or [`Unmanaged<'a>`].
///
/// [`BumpAllocatorScope<'a>`]: crate::traits::BumpAllocatorScope
#[expect(private_bounds, clippy::missing_safety_doc)]
pub unsafe trait BumpAllocatorScopeOrUnmanaged<'a>: Allocator + Sealed {}
unsafe impl<'a, T: BumpAllocatorScopeOrUnmanaged<'a>> BumpAllocatorScopeOrUnmanaged<'a> for &T {}
unsafe impl<'a, T: BumpAllocatorScopeOrUnmanaged<'a>> BumpAllocatorScopeOrUnmanaged<'a> for &mut T {}

unsafe impl Sealed for Unmanaged<'_> {}

unsafe impl<const C: BumpConfig, A: Allocator> Sealed for &Bump<'_, C, A> {}
unsafe impl<const C: BumpConfig, A: Allocator> Sealed for &mut Bump<'_, C, A> {}
