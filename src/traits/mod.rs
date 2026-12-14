pub(crate) mod bump_allocator;
pub(crate) mod bump_allocator_scope;
pub(crate) mod doc;
pub(crate) mod mut_bump_allocator;
mod raw_bump_allocator;
mod raw_mut_bump_allocator;

pub use bump_allocator::BumpAllocator;
pub use bump_allocator_scope::BumpAllocatorScope;
pub use mut_bump_allocator::MutBumpAllocator;
pub(crate) use raw_bump_allocator::RawBumpAllocator;
pub(crate) use raw_mut_bump_allocator::RawMutBumpAllocator;

use core::alloc::Allocator;

use crate::{Bump, BumpClaimGuard, BumpScope, BumpScopeGuard, Unmanaged, config::BumpConfig};

#[cfg(feature = "std")]
use crate::BumpPoolGuard;

#[allow(unused_imports)]
#[cfg(feature = "alloc")]
use crate::extra;

/// <code>[MutBumpAllocator] + [BumpAllocatorScope]<'a></code>.
#[expect(clippy::missing_safety_doc)]
pub unsafe trait MutBumpAllocatorScope<'a>: MutBumpAllocator + BumpAllocatorScope<'a> {}

unsafe impl<'a, B: MutBumpAllocator + BumpAllocatorScope<'a>> MutBumpAllocatorScope<'a> for B {}

mod bump_allocator_or_unmanaged {
    use core::alloc::Allocator;

    use crate::{Bump, BumpClaimGuard, BumpScope, BumpScopeGuard, Unmanaged, config::BumpConfig};

    #[cfg(feature = "std")]
    use crate::BumpPoolGuard;

    pub(super) trait Sealed {}
    impl<T: Sealed> Sealed for &T {}
    impl<T: Sealed> Sealed for &mut T {}
    impl Sealed for Unmanaged<'_> {}
    impl<const C: BumpConfig, A: Allocator> Sealed for Bump<C, A> {}
    impl<const C: BumpConfig, A: Allocator> Sealed for BumpScope<'_, C, A> {}
    impl<const C: BumpConfig, A: Allocator> Sealed for BumpClaimGuard<'_, '_, C, A> {}
    impl<const C: BumpConfig, A: Allocator> Sealed for BumpScopeGuard<'_, C, A> {}
    #[cfg(feature = "std")]
    impl<const C: BumpConfig, A: Allocator> Sealed for BumpPoolGuard<'_, C, A> {}
}

/// Either a [`BumpAllocator<'_>`] or [`Unmanaged<'_>`].
#[expect(private_bounds, clippy::missing_safety_doc)]
pub unsafe trait BumpAllocatorOrUnmanaged: Allocator + bump_allocator_or_unmanaged::Sealed {}
unsafe impl<T: BumpAllocatorOrUnmanaged> BumpAllocatorOrUnmanaged for &T {}
unsafe impl<T: BumpAllocatorOrUnmanaged> BumpAllocatorOrUnmanaged for &mut T {}
unsafe impl BumpAllocatorOrUnmanaged for Unmanaged<'_> {}
unsafe impl<const C: BumpConfig, A: Allocator> BumpAllocatorOrUnmanaged for Bump<C, A> {}
unsafe impl<const C: BumpConfig, A: Allocator> BumpAllocatorOrUnmanaged for BumpScope<'_, C, A> {}
unsafe impl<const C: BumpConfig, A: Allocator> BumpAllocatorOrUnmanaged for BumpClaimGuard<'_, '_, C, A> {}
unsafe impl<const C: BumpConfig, A: Allocator> BumpAllocatorOrUnmanaged for BumpScopeGuard<'_, C, A> {}
#[cfg(feature = "std")]
unsafe impl<const C: BumpConfig, A: Allocator> BumpAllocatorOrUnmanaged for BumpPoolGuard<'_, C, A> {}

mod bump_allocator_scope_or_unmanaged {
    use core::alloc::Allocator;

    use crate::{Bump, BumpClaimGuard, BumpScope, BumpScopeGuard, Unmanaged, config::BumpConfig};

    #[cfg(feature = "std")]
    use crate::BumpPoolGuard;

    pub(super) trait Sealed {}
    impl<T: Sealed> Sealed for &T {}
    impl<T: Sealed> Sealed for &mut T {}
    impl Sealed for Unmanaged<'_> {}
    impl<const C: BumpConfig, A: Allocator> Sealed for &'_ Bump<C, A> {}
    impl<const C: BumpConfig, A: Allocator> Sealed for &'_ mut Bump<C, A> {}
    impl<const C: BumpConfig, A: Allocator> Sealed for BumpScope<'_, C, A> {}
    impl<const C: BumpConfig, A: Allocator> Sealed for BumpClaimGuard<'_, '_, C, A> {}
    impl<const C: BumpConfig, A: Allocator> Sealed for BumpScopeGuard<'_, C, A> {}
    #[cfg(feature = "std")]
    impl<const C: BumpConfig, A: Allocator> Sealed for BumpPoolGuard<'_, C, A> {}
}

/// Either a [`BumpAllocatorScope<'a>`] or [`Unmanaged<'a>`].
#[expect(private_bounds, clippy::missing_safety_doc)]
pub unsafe trait BumpAllocatorScopeOrUnmanaged<'a>: Allocator + bump_allocator_scope_or_unmanaged::Sealed {}
unsafe impl<'a, T: BumpAllocatorScopeOrUnmanaged<'a>> BumpAllocatorScopeOrUnmanaged<'a> for &T {}
unsafe impl<'a, T: BumpAllocatorScopeOrUnmanaged<'a>> BumpAllocatorScopeOrUnmanaged<'a> for &mut T {}
unsafe impl<'a> BumpAllocatorScopeOrUnmanaged<'a> for Unmanaged<'a> {}
unsafe impl<'a, const C: BumpConfig, A: Allocator> BumpAllocatorScopeOrUnmanaged<'a> for &'a Bump<C, A> {}
unsafe impl<'a, const C: BumpConfig, A: Allocator> BumpAllocatorScopeOrUnmanaged<'a> for &'a mut Bump<C, A> {}
unsafe impl<'a, const C: BumpConfig, A: Allocator> BumpAllocatorScopeOrUnmanaged<'a> for BumpScope<'a, C, A> {}
unsafe impl<'a, const C: BumpConfig, A: Allocator> BumpAllocatorScopeOrUnmanaged<'a> for BumpClaimGuard<'_, 'a, C, A> {}
unsafe impl<'a, const C: BumpConfig, A: Allocator> BumpAllocatorScopeOrUnmanaged<'a> for &'a BumpScopeGuard<'_, C, A> {}
unsafe impl<'a, const C: BumpConfig, A: Allocator> BumpAllocatorScopeOrUnmanaged<'a> for &'a mut BumpScopeGuard<'_, C, A> {}
#[cfg(feature = "std")]
unsafe impl<'a, const C: BumpConfig, A: Allocator> BumpAllocatorScopeOrUnmanaged<'a> for BumpPoolGuard<'a, C, A> {}

macro_rules! impl_traits_imports {
    () => {
        use core::alloc::{AllocError, Allocator};

        #[cfg(feature = "alloc")]
        use core::{ffi::CStr, fmt, mem::MaybeUninit};

        #[cfg(feature = "alloc")]
        #[cfg(feature = "nightly")]
        use core::clone::CloneToUninit;

        use crate::{
            BumpAllocator, BumpAllocatorScope, BumpScope, BumpScopeGuard, Checkpoint, MutBumpAllocator, config::BumpConfig,
            stats::Stats, traits::*, util::transmute_to_same_type,
        };

        #[cfg(feature = "alloc")]
        use crate::{BumpAllocation, bump_allocation::IntoRef, extra::OwnedSlice};

        #[cfg(feature = "panic-on-alloc")]
        use crate::error_mode::panic_on_err;
    };
}

macro_rules! impl_traits {
    (
        impl<const C: BumpConfig, A: Allocator> $ty:ty;
    ) => {
        const _: () = {
            $crate::traits::impl_traits_imports!();

            $crate::traits::bump_allocator::impl_inherent! {
                impl<const C: BumpConfig, A: Allocator> $ty {
                    $crate::traits::bump_allocator::impl_inherent_items!(C, A);
                }
            }

            unsafe impl<const C: BumpConfig, A: Allocator> BumpAllocator for $ty {
                $crate::traits::bump_allocator::impl_items!(C, A);
            }

            $crate::traits::mut_bump_allocator::impl_inherent! {
                impl<const C: BumpConfig, A: Allocator> $ty {
                    $crate::traits::mut_bump_allocator::impl_inherent_items!(C, A);
                }
            }

            unsafe impl<const C: BumpConfig, A: Allocator> MutBumpAllocator for $ty {
                $crate::traits::mut_bump_allocator::impl_items!(C, A);
            }

            $crate::traits::bump_allocator_scope::impl_inherent! {
                impl<const C: BumpConfig, A: Allocator> $ty {
                    $crate::traits::bump_allocator_scope::impl_inherent_items!(C, A, '_);
                }
            }

            unsafe impl<'a, const C: BumpConfig, A: Allocator> BumpAllocatorScope<'a> for &'a $ty {
                $crate::traits::bump_allocator_scope::impl_items_by_deref!(C, A);
            }

            unsafe impl<'a, const C: BumpConfig, A: Allocator> BumpAllocatorScope<'a> for &'a mut $ty {
                $crate::traits::bump_allocator_scope::impl_items_by_deref!(C, A);
            }
        };
    };
    (
        impl<const C: BumpConfig, A: Allocator> $ty:ty;
        impl<$lt:lifetime, const C: BumpConfig, A: Allocator> $ty_with_lt:ty;
    ) => {
        const _: () = {
            $crate::traits::impl_traits_imports!();

            $crate::traits::bump_allocator::impl_inherent! {
                impl<const C: BumpConfig, A: Allocator> $ty {
                    $crate::traits::bump_allocator::impl_inherent_items!(C, A);
                }
            }

            unsafe impl<const C: BumpConfig, A: Allocator> BumpAllocator for $ty {
                $crate::traits::bump_allocator::impl_items!(C, A);
            }

            $crate::traits::mut_bump_allocator::impl_inherent! {
                impl<const C: BumpConfig, A: Allocator> $ty {
                    $crate::traits::mut_bump_allocator::impl_inherent_items!(C, A);
                }
            }

            unsafe impl<const C: BumpConfig, A: Allocator> MutBumpAllocator for $ty {
                $crate::traits::mut_bump_allocator::impl_items!(C, A);
            }

            $crate::traits::bump_allocator_scope::impl_inherent! {
                impl<$lt, const C: BumpConfig, A: Allocator> $ty_with_lt {
                    $crate::traits::bump_allocator_scope::impl_inherent_items!(C, A, $lt);
                }
            }

            unsafe impl<$lt, const C: BumpConfig, A: Allocator> BumpAllocatorScope<$lt> for $ty_with_lt {
                $crate::traits::bump_allocator_scope::impl_items!(C, A);
            }
        };
    };
}

pub(crate) use impl_traits;
pub(crate) use impl_traits_imports;

#[cfg(feature = "panic-on-alloc")]
macro_rules! panics_on_alloc {
    () => {
        " # Panics\n Panics on allocation failure."
    };
}

#[cfg(feature = "panic-on-alloc")]
pub(crate) use panics_on_alloc;

macro_rules! errors_on_alloc {
    () => {
        " # Errors\n Errors on allocation failure."
    };
}

pub(crate) use errors_on_alloc;

macro_rules! assert_implements {
    ([$($what:tt)*] $($ty:ty)*) => {
        #[cfg(test)]
        const _: () = {
            use crate::config::DEFAULT_BUMP_CONFIG as C;

            #[allow(dead_code)]
            type A = crate::Unmanaged<'static>;
            #[allow(dead_code)]
            type Bump = crate::Bump<C, A>;
            #[allow(dead_code)]
            type BumpScope<'a> = crate::BumpScope<'a, C, A>;
            #[allow(clippy::extra_unused_lifetimes)]
            const fn implements<'a, What: $($what)*>() {}
            $(
                #[allow(clippy::mut_mut)]
                implements::<$ty>();
            )*
        };
    };
}

assert_implements! {
    [BumpAllocator]

    Bump
    &Bump
    &&Bump
    &mut Bump
    &mut &mut Bump

    BumpScope
    &BumpScope
    &&BumpScope
    &mut BumpScope
    &mut &mut BumpScope
}

assert_implements! {
    [BumpAllocatorScope<'a>]

    &Bump
    &&Bump
    &mut Bump
    &mut &mut Bump

    BumpScope
    &BumpScope
    &&BumpScope
    &mut BumpScope
    &mut &mut BumpScope
}

assert_implements! {
    [MutBumpAllocator]

    Bump
    &mut Bump
    &mut &mut Bump

    BumpScope
    &mut BumpScope
    &mut &mut BumpScope
}

assert_implements! {
    [MutBumpAllocatorScope<'a>]

    &mut Bump
    &mut &mut Bump

    BumpScope
    &mut BumpScope
    &mut &mut BumpScope
}
