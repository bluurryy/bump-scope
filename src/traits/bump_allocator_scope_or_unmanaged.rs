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

/// Either a [`BumpAllocatorScope<'a>`] or [`Unmanaged<'a>`].
///
/// [`BumpAllocatorScope<'a>`]: crate::traits::BumpAllocatorScope
#[expect(private_bounds, clippy::missing_safety_doc)]
pub unsafe trait BumpAllocatorScopeOrUnmanaged<'a>: Allocator + sealed::Sealed {}
unsafe impl<'a, T: BumpAllocatorScopeOrUnmanaged<'a>> BumpAllocatorScopeOrUnmanaged<'a> for &T {}
unsafe impl<'a, T: BumpAllocatorScopeOrUnmanaged<'a>> BumpAllocatorScopeOrUnmanaged<'a> for &mut T {}

macro_rules! do_impl {
    ([$($impl_params:tt)*] $ty:ty) => {
        unsafe impl <'a, $($impl_params)*> sealed::Sealed for $ty {}
        unsafe impl <'a, $($impl_params)*> BumpAllocatorScopeOrUnmanaged<'a> for $ty {}
    };
}

do_impl!([] Unmanaged<'_>);
do_impl!([const C: BumpConfig, A: Allocator] &'a Bump<C, A>);
do_impl!([const C: BumpConfig, A: Allocator] &'a mut Bump<C, A>);
do_impl!([const C: BumpConfig, A: Allocator] BumpScope<'a, C, A>);
do_impl!([const C: BumpConfig, A: Allocator] &'a BumpScopeGuard<'_, C, A>);
do_impl!([const C: BumpConfig, A: Allocator] &'a mut BumpScopeGuard<'_, C, A>);
do_impl!([const C: BumpConfig, A: Allocator] BumpClaimGuard<'_, 'a, C, A>);

#[cfg(feature = "std")]
do_impl!([const C: BumpConfig, A: Allocator] BumpPoolGuard<'a, C, A>);
