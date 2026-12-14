use core::alloc::Allocator;

#[cfg(feature = "nightly")]
use core::gca;

use crate::{
    Bump, BumpClaimGuard, BumpScope, BumpScopeGuard,
    config::BumpConfig,
    traits::{BumpAllocator, BumpAllocatorScopeOrUnmanaged, doc},
};

#[cfg(feature = "std")]
use crate::BumpPoolGuard;

#[cfg(feature = "nightly")]
use crate::util::transmute_to_same_type;

#[allow(unused_imports)]
#[cfg(feature = "alloc")]
use crate::extra;

/// A bump allocator scope.
///
/// This is a [`BumpAllocator`] which can make allocations that live for the lifetime
/// of `'a` instead of (just) the lifetime of itself.
///
/// # Examples
/// This function is sound:
/// ```
/// # #![expect(dead_code)]
/// use bump_scope::traits::BumpAllocatorScope;
/// use core::alloc::Layout;
///
/// fn allocate_zeroed_bytes<'a>(allocator: impl BumpAllocatorScope<'a>, len: usize) -> &'a [u8] {
///     let layout = Layout::array::<u8>(len).unwrap();
///     let ptr = allocator.allocate_zeroed(layout).unwrap();
///     unsafe { ptr.as_ref() }
/// }
/// ```
#[expect(clippy::missing_safety_doc)]
pub unsafe trait BumpAllocatorScope<'a>: BumpAllocator + BumpAllocatorScopeOrUnmanaged<'a> {
    doc::doc_claim! {
        #[cfg(feature = "nightly")]
        fn claim(&self) -> BumpClaimGuard<'_, 'a, gca!(Self::CONFIG), Self::BaseAllocator>;
    }
}

unsafe impl<'a, B: BumpAllocatorScope<'a>> BumpAllocatorScope<'a> for &B {
    #[inline(always)]
    #[cfg(feature = "nightly")]
    fn claim(&self) -> BumpClaimGuard<'_, 'a, gca!(Self::CONFIG), Self::BaseAllocator> {
        // SAFETY: it's the same type, the type checker just doesn't know
        unsafe { transmute_to_same_type(B::claim(self)) }
    }
}
unsafe impl<'a, B: BumpAllocatorScope<'a>> BumpAllocatorScope<'a> for &mut B {
    #[inline(always)]
    #[cfg(feature = "nightly")]
    fn claim(&self) -> BumpClaimGuard<'_, 'a, gca!(Self::CONFIG), Self::BaseAllocator> {
        // SAFETY: it's the same type, the type checker just doesn't know
        unsafe { transmute_to_same_type(B::claim(self)) }
    }
}

macro_rules! impl_inherent {
    ($impl:item) => {
        /// <br />
        ///
        /// # Methods from [`BumpAllocatorScope<'a>`]
        ///
        /// Copied here so you don't need to import the trait and don't need a nightly feature for the methods returning `C`.
        ///
        /// <br />
        /// <br />
        $impl
    };
}

macro_rules! impl_inherent_items {
    ($C:ident, $A:ident, $lt:lifetime) => {
        doc::no_doctest::doc_claim! {
            #[inline(always)]
            pub fn claim(&self) -> $crate::BumpClaimGuard<'_, $lt, $C, $A> {
                // SAFETY: by implementing `BumpAllocatorScope<'a>` it is
                // guaranteed that allocations stay valid for the lifetime of `'a`
                unsafe { self.raw().claim() }
            }
        }
    };
}

macro_rules! impl_items {
    ($C:ident, $A:ident) => {
        #[inline(always)]
        #[cfg(feature = "nightly")]
        fn claim(&self) -> $crate::BumpClaimGuard<'_, 'a, core::gca!(<Self as BumpAllocator>::CONFIG), $A> {
            // SAFETY: it's the same type, the type checker just doesn't know
            unsafe { $crate::util::transmute_to_same_type(self.claim()) }
        }
    };
}

macro_rules! impl_items_by_deref {
    ($C:ident, $A:ident) => {
        #[inline(always)]
        #[cfg(feature = "nightly")]
        fn claim(&self) -> $crate::BumpClaimGuard<'_, 'a, core::gca!(<Self as BumpAllocator>::CONFIG), $A> {
            // SAFETY: it's the same type, the type checker just doesn't know
            unsafe { $crate::util::transmute_to_same_type((**self).claim()) }
        }
    };
}

macro_rules! do_impl {
    ($lt:lifetime => $ty_with_lt:ty) => {
        impl_inherent! {
            impl<$lt, const C: BumpConfig, A: Allocator> $ty_with_lt {
                impl_inherent_items!(C, A, $lt);
            }
        }

        unsafe impl<$lt, const C: BumpConfig, A: Allocator> BumpAllocatorScope<$lt> for $ty_with_lt {
            impl_items!(C, A);
        }
    };
    ($ty:ty) => {
        impl_inherent! {
            impl<const C: BumpConfig, A: Allocator> $ty {
                impl_inherent_items!(C, A, '_);
            }
        }

        unsafe impl<'a, const C: BumpConfig, A: Allocator> BumpAllocatorScope<'a> for &'a $ty {
            impl_items_by_deref!(C, A);
        }

        unsafe impl<'a, const C: BumpConfig, A: Allocator> BumpAllocatorScope<'a> for &'a mut $ty {
            impl_items_by_deref!(C, A);
        }
    };
}

do_impl!(Bump<C, A>);
do_impl!('a => BumpScope<'a, C, A>);
do_impl!(BumpScopeGuard<'_, C, A>);
do_impl!('a => BumpClaimGuard<'_, 'a, C, A>);

#[cfg(feature = "std")]
do_impl!('a => BumpPoolGuard<'a, C, A>);
