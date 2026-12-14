#[cfg(feature = "nightly")]
use core::gca;

use crate::{BumpAllocator, BumpAllocatorScopeOrUnmanaged, traits::doc};

#[cfg(feature = "nightly")]
use crate::{BumpClaimGuard, util::transmute_to_same_type};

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
/// use bump_scope::BumpAllocatorScope;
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

pub(crate) use impl_inherent;
pub(crate) use impl_inherent_items;
pub(crate) use impl_items;
pub(crate) use impl_items_by_deref;
