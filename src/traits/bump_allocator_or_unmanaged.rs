use core::alloc::Allocator;

use crate::{Bump, BumpClaimGuard, BumpScope, BumpScopeGuard, Unmanaged, config::BumpConfig};

#[cfg(feature = "std")]
use crate::BumpPoolGuard;

mod sealed {
    #[expect(clippy::missing_safety_doc)]
    pub(super) unsafe trait Sealed {}
    unsafe impl<T: Sealed> Sealed for &T {}
    unsafe impl<T: Sealed> Sealed for &mut T {}
}

/// Either a [`BumpAllocator`] or [`Unmanaged<'_>`].
///
/// [`BumpAllocator`]: crate::traits::BumpAllocator
#[expect(private_bounds, clippy::missing_safety_doc)]
pub unsafe trait BumpAllocatorOrUnmanaged: Allocator + sealed::Sealed {}
unsafe impl<T: BumpAllocatorOrUnmanaged> BumpAllocatorOrUnmanaged for &T {}
unsafe impl<T: BumpAllocatorOrUnmanaged> BumpAllocatorOrUnmanaged for &mut T {}

macro_rules! do_impl {
    ([$($($impl_params:tt)+)?] $ty:ty) => {
        unsafe impl $(<$($impl_params)*>)? sealed::Sealed for $ty {}
        unsafe impl $(<$($impl_params)*>)? BumpAllocatorOrUnmanaged for $ty {}
    };
}

do_impl!([] Unmanaged<'_>);
do_impl!([const C: BumpConfig, A: Allocator] Bump<C, A>);
do_impl!([const C: BumpConfig, A: Allocator] BumpScope<'_, C, A>);
do_impl!([const C: BumpConfig, A: Allocator] BumpScopeGuard<'_, C, A>);
do_impl!([const C: BumpConfig, A: Allocator] BumpClaimGuard<'_, '_, C, A>);

#[cfg(feature = "std")]
do_impl!([const C: BumpConfig, A: Allocator] BumpPoolGuard<'_, C, A>);
