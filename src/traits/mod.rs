pub(crate) mod bump_allocator;
mod raw_bump_allocator;
mod raw_mut_bump_allocator;

pub use bump_allocator::BumpAllocator;
pub(crate) use raw_bump_allocator::RawBumpAllocator;
pub(crate) use raw_mut_bump_allocator::RawMutBumpAllocator;

use core::alloc::Allocator;

#[cfg(feature = "alloc")]
use core::{alloc::AllocError, ffi::CStr, fmt};

#[cfg(feature = "nightly")]
use core::gca;

use crate::{Bump, BumpClaimGuard, BumpScope, BumpScopeGuard, Unmanaged, config::BumpConfig};

#[cfg(feature = "alloc")]
use crate::{BumpAllocation, bump_allocation::IntoRef, extra::box_replace_allocator_unchecked};

#[cfg(all(feature = "alloc", feature = "panic-on-alloc"))]
use crate::error_mode::panic_on_err;

#[cfg(feature = "std")]
use crate::BumpPoolGuard;

#[cfg(feature = "nightly")]
use crate::util::transmute_to_same_type;

#[allow(unused_imports)]
#[cfg(feature = "alloc")]
use crate::extra;

mod mut_bump_allocator_inner {
    use core::alloc::Allocator;

    use crate::{Bump, BumpClaimGuard, BumpScope, BumpScopeGuard, config::BumpConfig, traits::RawMutBumpAllocator};

    #[cfg(feature = "std")]
    use crate::BumpPoolGuard;

    pub(crate) trait Sealed: RawMutBumpAllocator + Sized {}

    impl<T: Sealed> Sealed for &mut T {}
    impl<const C: BumpConfig, A: Allocator> Sealed for Bump<C, A> {}
    impl<const C: BumpConfig, A: Allocator> Sealed for BumpScope<'_, C, A> {}
    impl<const C: BumpConfig, A: Allocator> Sealed for BumpScopeGuard<'_, C, A> {}
    impl<const C: BumpConfig, A: Allocator> Sealed for BumpClaimGuard<'_, '_, C, A> {}
    #[cfg(feature = "std")]
    impl<const C: BumpConfig, A: Allocator> Sealed for BumpPoolGuard<'_, C, A> {}
}

/// Provides optimized `alloc` methods that require exclusive access.
#[expect(private_bounds, clippy::missing_safety_doc)]
pub unsafe trait MutBumpAllocator: BumpAllocator + mut_bump_allocator_inner::Sealed {
    doc::doc_mut_begin_scope! {
        panics_on_alloc

        #[cfg(feature = "nightly")]
        #[cfg(feature = "panic-on-alloc")]
        fn mut_begin_scope(&mut self) -> BumpScopeGuard<'_, gca!(Self::CONFIG), Self::BaseAllocator>;
    }

    doc::doc_mut_begin_scope! {
        errors_on_alloc

        #[cfg(feature = "nightly")]
        fn try_mut_begin_scope(&mut self) -> Result<BumpScopeGuard<'_, gca!(Self::CONFIG), Self::BaseAllocator>, AllocError>;
    }

    doc::doc_scope_by_value! {
        panics_on_alloc

        #[cfg(feature = "nightly")]
        #[cfg(feature = "panic-on-alloc")]
        fn scope_by_value(&mut self) -> BumpScope<'_, gca!(Self::CONFIG), Self::BaseAllocator>;
    }

    doc::doc_scope_by_value! {
        errors_on_alloc

        #[cfg(feature = "nightly")]
        fn try_scope_by_value(&mut self) -> Result<BumpScope<'_, gca!(Self::CONFIG), Self::BaseAllocator>, AllocError>;
    }

    doc::doc_mut_alloc_iter! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn mut_alloc_iter<T>(&mut self, iter: impl IntoIterator<Item = T>) -> BumpAllocation<[T], &Self> {
            let boxed = panic_on_err(self.mut_alloc_box_iter(iter));
            BumpAllocation(boxed)
        }
    }

    doc::doc_mut_alloc_iter! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_mut_alloc_iter<T>(&mut self, iter: impl IntoIterator<Item = T>) -> Result<BumpAllocation<[T], &Self>, AllocError> {
            let boxed = self.mut_alloc_box_iter(iter)?;
            Ok(BumpAllocation(boxed))
        }
    }

    doc::doc_mut_alloc_fmt! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn mut_alloc_fmt(&mut self, args: fmt::Arguments) -> BumpAllocation<str, &Self> {
                            let boxed = panic_on_err(self.mut_alloc_box_fmt(args));
                BumpAllocation(boxed)
        }
    }

    doc::doc_mut_alloc_fmt! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_mut_alloc_fmt(&mut self, args: fmt::Arguments) -> Result<BumpAllocation<str, &Self>, AllocError> {
                            let boxed = self.mut_alloc_box_fmt(args)?;
                Ok(BumpAllocation(boxed))
        }
    }

    doc::doc_mut_alloc_cstr_fmt! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn mut_alloc_cstr_fmt(&mut self, args: fmt::Arguments) -> IntoRef<CStr, &Self> {
            panic_on_err(self.mut_alloc_box_cstr_fmt(args))
        }
    }

    doc::doc_mut_alloc_cstr_fmt! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_mut_alloc_cstr_fmt(&mut self, args: fmt::Arguments) -> Result<IntoRef<CStr, &Self>, AllocError> {
            self.mut_alloc_box_cstr_fmt(args)
        }
    }

    doc::doc_mut_alloc_try_with! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn mut_alloc_try_with<T, E>(&mut self, f: impl FnOnce() -> Result<T, E>) -> Result<BumpAllocation<T, &Self>, E> {
                            let boxed = panic_on_err(self.mut_alloc_box_try_with(f))?;
                Ok(BumpAllocation(boxed))
        }
    }

    doc::doc_mut_alloc_try_with! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_mut_alloc_try_with<T, E>(&mut self, f: impl FnOnce() -> Result<T, E>) -> Result<Result<BumpAllocation<T, &Self>, E>, AllocError> {
                            Ok(match self.mut_alloc_box_try_with(f)? {
                    Ok(boxed) => Ok(BumpAllocation(boxed)),
                    Err(err) => Err(err),
                })
        }
    }
}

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

/// <code>[MutBumpAllocator] + [BumpAllocatorScope]<'a></code>.
#[expect(clippy::missing_safety_doc)]
pub unsafe trait MutBumpAllocatorScope<'a>: MutBumpAllocator + BumpAllocatorScope<'a> {}

unsafe impl<B: MutBumpAllocator> MutBumpAllocator for &mut B {
    #[inline(always)]
    #[cfg(feature = "nightly")]
    #[cfg(feature = "panic-on-alloc")]
    fn mut_begin_scope(&mut self) -> BumpScopeGuard<'_, gca!(Self::CONFIG), Self::BaseAllocator> {
        // SAFETY: it's the same type, the type checker just doesn't know
        unsafe { transmute_to_same_type(B::mut_begin_scope(self)) }
    }

    #[inline(always)]
    #[cfg(feature = "nightly")]
    fn try_mut_begin_scope(&mut self) -> Result<BumpScopeGuard<'_, gca!(Self::CONFIG), Self::BaseAllocator>, AllocError> {
        // SAFETY: it's the same type, the type checker just doesn't know
        unsafe { transmute_to_same_type(B::try_mut_begin_scope(self)) }
    }

    #[inline(always)]
    #[cfg(feature = "nightly")]
    #[cfg(feature = "panic-on-alloc")]
    fn scope_by_value(&mut self) -> BumpScope<'_, gca!(Self::CONFIG), Self::BaseAllocator> {
        // SAFETY: it's the same type, the type checker just doesn't know
        unsafe { transmute_to_same_type(B::scope_by_value(self)) }
    }

    #[inline(always)]
    #[cfg(feature = "nightly")]
    fn try_scope_by_value(&mut self) -> Result<BumpScope<'_, gca!(Self::CONFIG), Self::BaseAllocator>, AllocError> {
        // SAFETY: it's the same type, the type checker just doesn't know
        unsafe { transmute_to_same_type(B::try_scope_by_value(self)) }
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    #[cfg(feature = "panic-on-alloc")]
    fn mut_alloc_iter<T>(&mut self, iter: impl IntoIterator<Item = T>) -> BumpAllocation<[T], &Self> {
        let boxed = B::mut_alloc_iter(self, iter);
        let boxed = unsafe { box_replace_allocator_unchecked(boxed.into_box(), Unmanaged::VALUE).0 };
        let boxed = unsafe { box_replace_allocator_unchecked(boxed, &*self).0 };
        BumpAllocation(boxed)
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn try_mut_alloc_iter<T>(
        &mut self,
        iter: impl IntoIterator<Item = T>,
    ) -> Result<BumpAllocation<[T], &Self>, AllocError> {
        let boxed = B::try_mut_alloc_iter(self, iter)?;
        let boxed = unsafe { box_replace_allocator_unchecked(boxed.into_box(), Unmanaged::VALUE).0 };
        let boxed = unsafe { box_replace_allocator_unchecked(boxed, &*self).0 };
        Ok(BumpAllocation(boxed))
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    #[cfg(feature = "panic-on-alloc")]
    fn mut_alloc_fmt(&mut self, args: fmt::Arguments) -> BumpAllocation<str, &Self> {
        let boxed = B::mut_alloc_fmt(self, args);
        let boxed = unsafe { box_replace_allocator_unchecked(boxed.into_box(), Unmanaged::VALUE).0 };
        let boxed = unsafe { box_replace_allocator_unchecked(boxed, &*self).0 };
        BumpAllocation(boxed)
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn try_mut_alloc_fmt(&mut self, args: fmt::Arguments) -> Result<BumpAllocation<str, &Self>, AllocError> {
        let boxed = B::try_mut_alloc_fmt(self, args)?;
        let boxed = unsafe { box_replace_allocator_unchecked(boxed.into_box(), Unmanaged::VALUE).0 };
        let boxed = unsafe { box_replace_allocator_unchecked(boxed, &*self).0 };
        Ok(BumpAllocation(boxed))
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    #[cfg(feature = "panic-on-alloc")]
    fn mut_alloc_cstr_fmt(&mut self, args: fmt::Arguments) -> IntoRef<CStr, &Self> {
        let boxed = B::mut_alloc_cstr_fmt(self, args);
        let boxed = unsafe { boxed.replace_allocator_unchecked(Unmanaged::VALUE).0 };
        unsafe { boxed.replace_allocator_unchecked(&*self).0 }
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn try_mut_alloc_cstr_fmt(&mut self, args: fmt::Arguments) -> Result<IntoRef<CStr, &Self>, AllocError> {
        let boxed = B::try_mut_alloc_cstr_fmt(self, args)?;
        let boxed = unsafe { boxed.replace_allocator_unchecked(Unmanaged::VALUE).0 };
        Ok(unsafe { boxed.replace_allocator_unchecked(&*self).0 })
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    #[cfg(feature = "panic-on-alloc")]
    fn mut_alloc_try_with<T, E>(&mut self, f: impl FnOnce() -> Result<T, E>) -> Result<BumpAllocation<T, &Self>, E> {
        let boxed = B::mut_alloc_try_with(self, f)?;
        let boxed = unsafe { box_replace_allocator_unchecked(boxed.into_box(), Unmanaged::VALUE).0 };
        let boxed = unsafe { box_replace_allocator_unchecked(boxed, &*self).0 };
        Ok(BumpAllocation(boxed))
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn try_mut_alloc_try_with<T, E>(
        &mut self,
        f: impl FnOnce() -> Result<T, E>,
    ) -> Result<Result<BumpAllocation<T, &Self>, E>, AllocError> {
        let boxed = match B::try_mut_alloc_try_with(self, f)? {
            Ok(boxed) => boxed,
            Err(err) => return Ok(Err(err)),
        };

        let boxed = unsafe { box_replace_allocator_unchecked(boxed.into_box(), Unmanaged::VALUE).0 };
        let boxed = unsafe { box_replace_allocator_unchecked(boxed, &*self).0 };
        Ok(Ok(BumpAllocation(boxed)))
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

macro_rules! impl_mut_bump_allocator_inherent {
    ($impl:item) => {
        /// <br />
        ///
        /// # Methods from [`MutBumpAllocator`]
        ///
        /// Copied here so you don't need to import the trait and don't need a nightly feature for the methods returning `C`.
        ///
        /// <br />
        /// <br />
        $impl
    };
}

macro_rules! impl_mut_bump_allocator_inherent_items {
    ($C:ident, $A:ident) => {
        doc_no_doctest::doc_mut_begin_scope! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "panic-on-alloc")]
            pub fn mut_begin_scope(&mut self) -> BumpScopeGuard<'_, $C, $A> {
                // SAFETY: it's the same type, the type checker just doesn't know
                unsafe { transmute_to_same_type(panic_on_err(self.raw_mut().mut_begin_scope::<!>())) }
            }
        }

        doc_no_doctest::doc_mut_begin_scope! {
            errors_on_alloc

            #[inline(always)]
            pub fn try_mut_begin_scope(&mut self) -> Result<BumpScopeGuard<'_, $C, $A>, AllocError> {
                // SAFETY: it's the same type, the type checker just doesn't know
                unsafe { transmute_to_same_type(self.raw_mut().mut_begin_scope::<AllocError>()) }
            }
        }

        // FIXME: `BumpScopeGuard` doesn't need the `make_allocated`, since it's always allocated (or claimed)
        doc_no_doctest::doc_scope_by_value! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "panic-on-alloc")]
            pub fn scope_by_value(&mut self) -> BumpScope<'_, C, A> {
                // SAFETY: it's the same type, the type checker just doesn't know
                unsafe { transmute_to_same_type(panic_on_err(self.raw_mut().scope_by_value::<!>())) }
            }
        }

        doc_no_doctest::doc_scope_by_value! {
            errors_on_alloc

            #[inline(always)]
            pub fn try_scope_by_value(&mut self) -> Result<BumpScope<'_, C, A>, AllocError> {
                // SAFETY: it's the same type, the type checker just doesn't know
                unsafe { transmute_to_same_type(self.raw_mut().scope_by_value::<AllocError>()) }
            }
        }

        doc_no_doctest::doc_mut_alloc_iter! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn mut_alloc_iter<T>(&mut self, iter: impl IntoIterator<Item = T>) -> BumpAllocation<[T], &Self> {
                <Self as MutBumpAllocator>::mut_alloc_iter(self, iter)
            }
        }

        doc_no_doctest::doc_mut_alloc_iter! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_mut_alloc_iter<T>(&mut self, iter: impl IntoIterator<Item = T>) -> Result<BumpAllocation<[T], &Self>, AllocError> {
                <Self as MutBumpAllocator>::try_mut_alloc_iter(self, iter)
            }
        }

        doc_no_doctest::doc_mut_alloc_fmt! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn mut_alloc_fmt(&mut self, args: fmt::Arguments) -> BumpAllocation<str, &Self> {
                <Self as MutBumpAllocator>::mut_alloc_fmt(self, args)
            }
        }

        doc_no_doctest::doc_mut_alloc_fmt! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_mut_alloc_fmt(&mut self, args: fmt::Arguments) -> Result<BumpAllocation<str, &Self>, AllocError> {
                <Self as MutBumpAllocator>::try_mut_alloc_fmt(self, args)
            }
        }

        doc_no_doctest::doc_mut_alloc_cstr_fmt! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn mut_alloc_cstr_fmt(&mut self, args: fmt::Arguments) -> IntoRef<CStr, &Self> {
                <Self as MutBumpAllocator>::mut_alloc_cstr_fmt(self, args)
            }
        }

        doc_no_doctest::doc_mut_alloc_cstr_fmt! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_mut_alloc_cstr_fmt(&mut self, args: fmt::Arguments) -> Result<IntoRef<CStr, &Self>, AllocError> {
                <Self as MutBumpAllocator>::try_mut_alloc_cstr_fmt(self, args)
            }
        }

        doc_no_doctest::doc_mut_alloc_try_with! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn mut_alloc_try_with<T, E>(&mut self, f: impl FnOnce() -> Result<T, E>) -> Result<BumpAllocation<T, &Self>, E> {
                <Self as MutBumpAllocator>::mut_alloc_try_with(self, f)
            }
        }

        doc_no_doctest::doc_mut_alloc_try_with! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_mut_alloc_try_with<T, E>(&mut self, f: impl FnOnce() -> Result<T, E>) -> Result<Result<BumpAllocation<T, &Self>, E>, AllocError> {
                <Self as MutBumpAllocator>::try_mut_alloc_try_with(self, f)
            }
        }
    };
}

macro_rules! impl_mut_bump_allocator {
    ($C:ident, $A:ident) => {
        #[inline(always)]
        #[cfg(feature = "nightly")]
        #[cfg(feature = "panic-on-alloc")]
        fn mut_begin_scope(&mut self) -> BumpScopeGuard<'_, core::gca!(<Self as BumpAllocator>::CONFIG), $A> {
            // SAFETY: it's the same type, the type checker just doesn't know
            unsafe { $crate::util::transmute_to_same_type(self.mut_begin_scope()) }
        }

        #[inline(always)]
        #[cfg(feature = "nightly")]
        fn try_mut_begin_scope(
            &mut self,
        ) -> Result<BumpScopeGuard<'_, core::gca!(<Self as BumpAllocator>::CONFIG), $A>, core::alloc::AllocError> {
            // SAFETY: it's the same type, the type checker just doesn't know
            unsafe { $crate::util::transmute_to_same_type(self.try_mut_begin_scope()) }
        }

        #[inline(always)]
        #[cfg(feature = "nightly")]
        #[cfg(feature = "panic-on-alloc")]
        fn scope_by_value(&mut self) -> BumpScope<'_, core::gca!(<Self as BumpAllocator>::CONFIG), $A> {
            // SAFETY: it's the same type, the type checker just doesn't know
            unsafe { $crate::util::transmute_to_same_type(self.scope_by_value()) }
        }

        #[inline(always)]
        #[cfg(feature = "nightly")]
        fn try_scope_by_value(
            &mut self,
        ) -> Result<BumpScope<'_, core::gca!(<Self as BumpAllocator>::CONFIG), $A>, core::alloc::AllocError> {
            // SAFETY: it's the same type, the type checker just doesn't know
            unsafe { $crate::util::transmute_to_same_type(self.try_scope_by_value()) }
        }
    };
}

macro_rules! impl_bump_allocator_scope_inherent {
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

macro_rules! impl_bump_allocator_scope_inherent_items {
    ($C:ident, $A:ident, $lt:lifetime) => {
        doc_no_doctest::doc_claim! {
            #[inline(always)]
            pub fn claim(&self) -> $crate::BumpClaimGuard<'_, $lt, $C, $A> {
                // SAFETY: by implementing `BumpAllocatorScope<'a>` it is
                // guaranteed that allocations stay valid for the lifetime of `'a`
                unsafe { self.raw().claim() }
            }
        }
    };
}

macro_rules! impl_bump_allocator_scope {
    ($C:ident, $A:ident) => {
        #[inline(always)]
        #[cfg(feature = "nightly")]
        fn claim(&self) -> $crate::BumpClaimGuard<'_, 'a, core::gca!(<Self as BumpAllocator>::CONFIG), $A> {
            // SAFETY: it's the same type, the type checker just doesn't know
            unsafe { $crate::util::transmute_to_same_type(self.claim()) }
        }
    };
}

macro_rules! impl_bump_allocator_scope_by_deref {
    ($C:ident, $A:ident) => {
        #[inline(always)]
        #[cfg(feature = "nightly")]
        fn claim(&self) -> $crate::BumpClaimGuard<'_, 'a, core::gca!(<Self as BumpAllocator>::CONFIG), $A> {
            // SAFETY: it's the same type, the type checker just doesn't know
            unsafe { $crate::util::transmute_to_same_type((**self).claim()) }
        }
    };
}

pub(crate) use impl_bump_allocator_scope;
pub(crate) use impl_bump_allocator_scope_by_deref;
pub(crate) use impl_bump_allocator_scope_inherent;
pub(crate) use impl_bump_allocator_scope_inherent_items;
pub(crate) use impl_mut_bump_allocator;
pub(crate) use impl_mut_bump_allocator_inherent;
pub(crate) use impl_mut_bump_allocator_inherent_items;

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

            impl_mut_bump_allocator_inherent! {
                impl<const C: BumpConfig, A: Allocator> $ty {
                    impl_mut_bump_allocator_inherent_items!(C, A);
                }
            }

            unsafe impl<const C: BumpConfig, A: Allocator> MutBumpAllocator for $ty {
                impl_mut_bump_allocator!(C, A);
            }

            impl_bump_allocator_scope_inherent! {
                impl<const C: BumpConfig, A: Allocator> $ty {
                    impl_bump_allocator_scope_inherent_items!(C, A, '_);
                }
            }

            unsafe impl<'a, const C: BumpConfig, A: Allocator> BumpAllocatorScope<'a> for &'a $ty {
                impl_bump_allocator_scope_by_deref!(C, A);
            }

            unsafe impl<'a, const C: BumpConfig, A: Allocator> BumpAllocatorScope<'a> for &'a mut $ty {
                impl_bump_allocator_scope_by_deref!(C, A);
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

            impl_mut_bump_allocator_inherent! {
                impl<const C: BumpConfig, A: Allocator> $ty {
                    impl_mut_bump_allocator_inherent_items!(C, A);
                }
            }

            unsafe impl<const C: BumpConfig, A: Allocator> MutBumpAllocator for $ty {
                impl_mut_bump_allocator!(C, A);
            }

            impl_bump_allocator_scope_inherent! {
                impl<$lt, const C: BumpConfig, A: Allocator> $ty_with_lt {
                    impl_bump_allocator_scope_inherent_items!(C, A, $lt);
                }
            }

            unsafe impl<$lt, const C: BumpConfig, A: Allocator> BumpAllocatorScope<$lt> for $ty_with_lt {
                impl_bump_allocator_scope!(C, A);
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

/// We are copying the documentation for the trait methods to the type methods.
///
/// When running doctests, we don't want the same test to be run multiple times so we
/// don't add any documentation for the type methods for doctest.
#[cfg(doctest)]
pub(crate) mod doc_no_doctest {
    macro_rules! no_doc {
        ($item:item) => {
            /// DOCUMENTATION INTENTIONALLY MISSING
            $item
        };
    }
    macro_rules! no_doc_em {
        ($error_mode:ident $item:item) => {
            /// DOCUMENTATION INTENTIONALLY MISSING
            $item
        };
    }

    pub(crate) use no_doc as doc_allocated;
    pub(crate) use no_doc as doc_stats;
    pub(crate) use no_doc as doc_is_claimed;
    pub(crate) use no_doc as doc_allocator;
    pub(crate) use no_doc as doc_checkpoint;
    pub(crate) use no_doc as doc_reset_to;
    pub(crate) use no_doc as doc_claim;
    pub(crate) use no_doc_em as doc_begin_scope;
    pub(crate) use no_doc_em as doc_mut_begin_scope;
    pub(crate) use no_doc_em as doc_scope_by_value;
    pub(crate) use no_doc_em as doc_reserve;
    pub(crate) use no_doc_em as doc_alloc;
    pub(crate) use no_doc_em as doc_alloc_clone;
    pub(crate) use no_doc_em as doc_alloc_cstr;
    pub(crate) use no_doc_em as doc_alloc_cstr_fmt;
    pub(crate) use no_doc_em as doc_alloc_cstr_from_str;
    pub(crate) use no_doc_em as doc_alloc_default;
    pub(crate) use no_doc_em as doc_alloc_fmt;
    pub(crate) use no_doc_em as doc_alloc_iter;
    pub(crate) use no_doc_em as doc_alloc_iter_exact;
    pub(crate) use no_doc_em as doc_alloc_slice_clone;
    pub(crate) use no_doc_em as doc_alloc_slice_copy;
    pub(crate) use no_doc_em as doc_alloc_slice_fill;
    pub(crate) use no_doc_em as doc_alloc_slice_fill_with;
    pub(crate) use no_doc_em as doc_alloc_slice_move;
    pub(crate) use no_doc_em as doc_alloc_str;
    pub(crate) use no_doc_em as doc_alloc_try_with;
    pub(crate) use no_doc_em as doc_alloc_uninit;
    pub(crate) use no_doc_em as doc_alloc_uninit_slice;
    pub(crate) use no_doc_em as doc_alloc_uninit_slice_for;
    pub(crate) use no_doc_em as doc_alloc_with;
    pub(crate) use no_doc_em as doc_mut_alloc_cstr_fmt;
    pub(crate) use no_doc_em as doc_mut_alloc_fmt;
    pub(crate) use no_doc_em as doc_mut_alloc_iter;
    pub(crate) use no_doc_em as doc_mut_alloc_try_with;
}

#[cfg(not(doctest))]
pub(crate) mod doc_no_doctest {
    pub(crate) use super::doc::*;
}

pub(crate) mod doc {
    macro_rules! doc_begin_scope {
        ($error_mode:ident $item:item) => {
            /// Creates a new child scope.
            ///
            #[doc = $error_mode!()]
            ///
            /// # Compile-Time Assertions
            /// Fails to compile when not [`claimable`].
            ///
            /// # Examples
            /// ```
            /// use bump_scope::Bump;
            ///
            /// let bump: Bump = Bump::new();
            ///
            /// {
            ///     let bump = bump.begin_scope();
            ///     bump.alloc_str("Hello, world!").into_ref();
            ///     assert_eq!(bump.allocated(), 13);
            /// }
            ///
            /// assert_eq!(bump.allocated(), 0);
            /// ```
            ///
            /// [`claimable`]: crate::config::BumpConfigBuilder::claimable
            $item
        };
    }

    macro_rules! doc_mut_begin_scope {
        ($error_mode:ident $item:item) => {
            /// Creates a new child scope from a mutable bump allocator.
            ///
            /// Compared to [`begin_scope`], this doesn't need to internally [claim] the bump allocator,
            /// avoiding an operation.
            ///
            /// It's not always possible to use this method over [`begin_scope`] though since, by
            /// taking a mutable reference, it doesn't allow for any other existing references to
            /// the bump allocator.
            ///
            #[doc = $error_mode!()]
            ///
            /// # Safety
            /// Despite taking `&mut`, this method does not invalidate memory blocks.
            ///
            /// # Examples
            /// ```
            /// use bump_scope::Bump;
            ///
            /// let mut bump: Bump = Bump::new();
            ///
            /// {
            ///     let bump = bump.mut_begin_scope();
            ///     bump.alloc_str("Hello, world!").into_ref();
            ///     assert_eq!(bump.allocated(), 13);
            /// }
            ///
            /// assert_eq!(bump.allocated(), 0);
            /// ```
            ///
            /// [`begin_scope`]: BumpScope::begin_scope
            /// [claim]: BumpScope::claim
            /// [`claimable`]: crate::config::BumpConfigBuilder::claimable
            $item
        };
    }

    macro_rules! doc_scope_by_value {
        ($error_mode:ident $item:item) => {
            /// Converts this `&mut BumpScope` into an owned `BumpScope`.
            ///
            /// Allocates a chunk if none has been allocated yet.
            ///
            /// This can be used to remove an indirection and allow
            /// for more config conversions via [`change_config`].
            ///
            #[doc = $error_mode!()]
            ///
            /// [`change_config`]: BumpScope::change_config
            /// [`mut_change_config`]: BumpScope::mut_change_config
            $item
        };
    }

    macro_rules! doc_allocated {
        ($item:item) => {
            /// Returns the amount of allocated bytes.
            /// This includes padding and wasted space due to reallocations.
            ///
            /// Equivalent to <code>.[stats]\().[allocated]\()</code>.
            ///
            /// [stats]: crate::BumpScope::stats
            /// [allocated]: crate::stats::Stats::allocated
            $item
        };
    }

    macro_rules! doc_stats {
        ($item:item) => {
            /// Returns a type which provides statistics about the memory usage of the bump allocator.
            $item
        };
    }

    macro_rules! doc_is_claimed {
        ($item:item) => {
            /// Returns true if the bump allocator is currently [claimed].
            ///
            /// [claimed]: crate::BumpScope::claim
            #[must_use]
            $item
        };
    }

    macro_rules! doc_allocator {
        ($item:item) => {
            /// Returns a reference to the base allocator.
            $item
        };
    }

    macro_rules! doc_reserve {
        ($error_mode:ident $item:item) => {
            /// Reserves capacity for at least `additional` more bytes to be bump allocated.
            /// After calling `reserve`, <code>self.[stats][]().[remaining][]()</code> will be greater than or equal to
            /// `additional`. Does nothing if the capacity is already sufficient.
            ///
            /// Note that these bytes are not necessarily in one contiguous region but
            /// might be spread across multiple chunks.
            ///
            #[doc = $error_mode!()]
            ///
            /// # Examples
            /// ```
            /// type Bump = bump_scope::Bump;
            ///
            /// let bump = Bump::new();
            /// assert!(bump.stats().capacity() < 4096);
            ///
            /// bump.reserve(4096);
            /// assert!(bump.stats().capacity() >= 4096);
            /// ```
            ///
            /// [stats]: crate::BumpScope::stats
            /// [remaining]: crate::stats::Stats::remaining
            $item
        };
    }

    macro_rules! doc_checkpoint {
        ($item:item) => {
            /// Creates a checkpoint of the current bump position.
            ///
            /// The bump position can be reset to this checkpoint with [`reset_to`].
            ///
            /// [`reset_to`]: crate::BumpScope::reset_to
            $item
        };
    }

    macro_rules! doc_reset_to {
        ($item:item) => {
            /// Resets the bump position to a previously created checkpoint.
            ///
            /// The memory that has been allocated since then will be reused by future allocations.
            ///
            /// # Safety
            ///
            /// - This method invalidates all memory blocks allocated since creation of this checkpoint.
            /// - The provided checkpoint must have been created by this bump allocator.
            /// - The bump allocator must not have been [`reset`] since creation of this checkpoint.
            /// - The checkpoint must not have been created by a bump allocator with no chunks when self is neither [`const_constructible`] nor [`claimable`].
            ///
            /// [`reset`]: crate::Bump::reset
            /// [`const_constructible`]: crate::config::BumpConfigBuilder::const_constructible
            /// [`claimable`]: crate::config::BumpConfigBuilder::claimable
            ///
            /// # Panics
            /// With `debug_assertions` on, this panics when the checkpoint does not belong to this bump allocator.
            ///
            /// # Examples
            /// ```
            /// type Bump = bump_scope::Bump;
            ///
            /// let bump: Bump = Bump::new();
            ///
            /// let checkpoint = bump.checkpoint();
            ///
            /// {
            ///     let hello = bump.alloc_str("hello");
            ///     assert_eq!(bump.allocated(), 5);
            ///     # _ = hello;
            /// }
            ///
            /// unsafe { bump.reset_to(checkpoint); }
            /// assert_eq!(bump.allocated(), 0);
            /// ```
            #[doc(alias = "rollback", alias = "rewind")]
            $item
        };
    }

    macro_rules! doc_claim {
        ($item:item) => {
            /// Claims exclusive access to the bump allocator from a shared reference.
            ///
            /// This makes it possible to call methods requiring a mutable reference to a bump allocator.
            ///
            /// The `claim` call replaces this allocator with a dummy allocator while the returned `BumpClaimGuard`
            /// is live. This dummy allocator errors on `allocate` / `grow`, does nothing on `deallocate` / `shrink` and
            /// reports an empty bump allocator from the `stats` api.
            ///
            /// # Panics
            /// Panics if the bump allocator is already claimed.
            ///
            /// # Compile-Time Assertions
            /// Fails to compile when not [`claimable`].
            ///
            /// [`claimable`]: crate::config::BumpConfigBuilder::claimable
            $item
        };
    }

    macro_rules! doc_alloc {
        ($error_mode:ident $item:item) => {
            /// Allocate an object.
            ///
            #[doc = $error_mode!()]
            ///
            /// # Examples
            /// ```
            /// use bump_scope::Bump;
            ///
            /// let bump: Bump = Bump::new();
            ///
            /// let allocated = bump.alloc(123).into_boxu();
            /// assert_eq!(*allocated, 123);
            /// ```
            $item
        };
    }

    macro_rules! doc_alloc_with {
        ($error_mode:ident $item:item) => {
            /// Allocates space for an object, then calls `f` to produce the
            /// value to be put in that place.
            ///
            /// In some cases this could be more performant than `alloc(f())` because it
            /// permits the compiler to directly place `T` in the allocated memory instead of
            /// constructing it on the stack and copying it over.
            ///
            #[doc = $error_mode!()]
            ///
            /// # Examples
            /// ```
            /// use bump_scope::Bump;
            ///
            /// let bump: Bump = Bump::new();
            ///
            /// let allocated = bump.alloc_with(|| 123).into_boxu();
            /// assert_eq!(*allocated, 123);
            /// ```
            $item
        };
    }

    macro_rules! doc_alloc_default {
        ($error_mode:ident $item:item) => {
            /// Allocate an object with its default value.
            ///
            /// This is equivalent to <code>[alloc_with](BumpAllocator::alloc_with)(T::default)</code>.
            ///
            #[doc = $error_mode!()]
            ///
            /// # Examples
            /// ```
            /// use bump_scope::Bump;
            ///
            /// let bump: Bump = Bump::new();
            ///
            /// let allocated = bump.alloc_default::<i32>().into_boxu();
            /// assert_eq!(*allocated, 0);
            /// ```
            $item
        };
    }

    macro_rules! doc_alloc_clone {
        ($error_mode:ident $item:item) => {
            /// Allocate an object by cloning it.
            ///
            /// Unlike `alloc(value.clone())` this method also works for dynamically-sized types.
            ///
            #[doc = $error_mode!()]
            ///
            /// # Examples
            ///
            /// Allocate a `slice`, `str`, `CStr`, `Path`:
            #[cfg_attr(feature = "nightly", doc = "```")]
            #[cfg_attr(not(feature = "nightly"), doc = "```ignore")]
            /// #![feature(clone_to_uninit)]
            ///
            /// use std::path::Path;
            /// use bump_scope::Bump;
            ///
            /// let bump: Bump = Bump::new();
            ///
            /// let cloned = bump.alloc_clone(&[1, 2, 3]).into_boxu();
            /// assert_eq!(&*cloned, &[1, 2, 3]);
            ///
            /// let cloned = bump.alloc_clone("foo").into_boxu();
            /// assert_eq!(&*cloned, "foo");
            ///
            /// let cloned = bump.alloc_clone(c"foo").into_boxu();
            /// assert_eq!(&*cloned, c"foo");
            ///
            /// let cloned = bump.alloc_clone(Path::new("foo")).into_boxu();
            /// assert_eq!(&*cloned, Path::new("foo"));
            /// ```
            ///
            /// Allocate a trait object:
            #[cfg_attr(feature = "nightly", doc = "```")]
            #[cfg_attr(not(feature = "nightly"), doc = "```ignore")]
            /// #![feature(clone_to_uninit)]
            ///
            /// use core::clone::CloneToUninit;
            /// use bump_scope::Bump;
            ///
            /// trait FnClone: Fn() -> String + CloneToUninit {}
            /// impl<T: ?Sized + Fn() -> String + CloneToUninit> FnClone for T {}
            ///
            /// // the closure references a local variable
            /// let reference = &String::from("Hello,");
            ///
            /// // and owns a string that it will have to clone
            /// let value = String::from("world!");
            ///
            /// let closure = move || format!("{reference} {value}");
            /// let object: &dyn FnClone = &closure;
            ///
            /// assert_eq!(object(), "Hello, world!");
            ///
            /// let bump: Bump = Bump::new();
            /// let object_clone = bump.alloc_clone(object).into_boxu();
            ///
            /// assert_eq!(object_clone(), "Hello, world!");
            /// ```
            $item
        };
    }

    macro_rules! doc_alloc_uninit {
        ($error_mode:ident $item:item) => {
            /// Allocate an uninitialized object.
            ///
            /// You can safely initialize the object with [`box_init`],
            /// `box_zero_init` <sup>[\[1\]](crate::zerocopy_08::box_zero_init) [\[2\]](crate::bytemuck::box_zero_init)</sup>
            /// or unsafely with [`assume_init`].
            ///
            #[doc = $error_mode!()]
            ///
            /// # Examples
            /// Safely:
            /// ```
            /// use bump_scope::{Bump, extra};
            ///
            /// let bump: Bump = Bump::new();
            ///
            /// let uninit = bump.alloc_uninit().into_boxu();
            /// let five = extra::box_init(uninit, 5);
            ///
            /// assert_eq!(*five, 5)
            /// ```
            ///
            /// Unsafely:
            /// ```
            /// use bump_scope::Bump;
            ///
            /// let bump: Bump = Bump::new();
            ///
            /// let mut uninit = bump.alloc_uninit().into_boxu();
            ///
            /// let five = unsafe {
            ///     uninit.write(5);
            ///     uninit.assume_init()
            /// };
            ///
            /// assert_eq!(*five, 5)
            /// ```
            ///
            /// [`assume_init`]: alloc::boxed::Box::assume_init
            /// [`box_init`]: crate::extra::box_init
            $item
        };
    }

    macro_rules! doc_alloc_slice_move {
        ($error_mode:ident $item:item) => {
            /// Allocate a slice and fill it by moving elements from an existing slice.
            ///
            #[doc = $error_mode!()]
            ///
            /// # Examples
            /// ```
            /// use bump_scope::Bump;
            ///
            /// let bump: Bump = Bump::new();
            ///
            /// // by value
            /// let a = bump.alloc_slice_move([1, 2]).into_boxu();
            /// let b = bump.alloc_slice_move(vec![3, 4]).into_boxu();
            /// let c = bump.alloc_slice_move(bump.alloc_iter(5..=6).into_boxu()).into_boxu();
            ///
            /// // by mutable reference
            /// let mut other = vec![7, 8];
            /// let d = bump.alloc_slice_move(&mut other).into_boxu();
            /// assert!(other.is_empty());
            ///
            /// assert_eq!(&*a, [1, 2]);
            /// assert_eq!(&*b, [3, 4]);
            /// assert_eq!(&*c, [5, 6]);
            /// assert_eq!(&*d, [7, 8]);
            /// ```
            $item
        };
    }

    macro_rules! doc_alloc_slice_copy {
        ($error_mode:ident $item:item) => {
            /// Allocate a slice and fill it by `Copy`ing elements from an existing slice.
            ///
            #[doc = $error_mode!()]
            ///
            /// # Examples
            /// ```
            /// use bump_scope::Bump;
            ///
            /// let bump: Bump = Bump::new();
            ///
            /// let allocated = bump.alloc_slice_copy(&[1, 2, 3]).into_boxu();
            /// assert_eq!(&*allocated, [1, 2, 3]);
            /// ```
            $item
        };
    }

    macro_rules! doc_alloc_slice_clone {
        ($error_mode:ident $item:item) => {
            /// Allocate a slice and fill it by `Clone`ing elements from an existing slice.
            ///
            #[doc = $error_mode!()]
            ///
            /// # Examples
            /// ```
            /// use bump_scope::Bump;
            ///
            /// let bump: Bump = Bump::new();
            ///
            /// let allocated = bump.alloc_slice_clone(&[String::from("a"), String::from("b")]).into_boxu();
            /// assert_eq!(&*allocated, [String::from("a"), String::from("b")]);
            /// ```
            $item
        };
    }

    macro_rules! doc_alloc_slice_fill {
        ($error_mode:ident $item:item) => {
            /// Allocate a slice and fill it with elements by cloning `value`.
            ///
            #[doc = $error_mode!()]
            ///
            /// # Examples
            /// ```
            /// use bump_scope::Bump;
            ///
            /// let bump: Bump = Bump::new();
            ///
            /// let allocated = bump.alloc_slice_fill(3, "ho").into_boxu();
            /// assert_eq!(&*allocated, ["ho", "ho", "ho"]);
            /// ```
            $item
        };
    }

    macro_rules! doc_alloc_slice_fill_with {
        ($error_mode:ident $item:item) => {
            /// Allocates a slice by fill it with elements returned by calling a closure repeatedly.
            ///
            /// This method uses a closure to create new values. If you'd rather
            /// [`Clone`] a given value, use [`alloc_slice_fill`](BumpAllocator::alloc_slice_fill). If you want to use the [`Default`]
            /// trait to generate values, you can pass [`Default::default`] as the
            /// argument.
            ///
            #[doc = $error_mode!()]
            ///
            /// # Examples
            /// ```
            /// use bump_scope::Bump;
            ///
            /// let bump: Bump = Bump::new();
            ///
            /// let allocated = bump.alloc_slice_fill_with::<i32>(3, Default::default).into_boxu();
            /// assert_eq!(&*allocated, [0, 0, 0]);
            /// ```
            $item
        };
    }

    macro_rules! doc_alloc_uninit_slice {
        ($error_mode:ident $item:item) => {
            /// Allocate an uninitialized object slice.
            ///
            /// You can safely initialize the object with
            /// [`boxed_slice_init_fill`],
            /// [`boxed_slice_init_fill_with`],
            /// [`boxed_slice_init_clone`],
            /// `box_zero_init_slice` <sup>[\[1\]](crate::zerocopy_08::box_zero_init_slice) [\[2\]](crate::bytemuck::box_zero_init_slice)</sup>
            /// or unsafely with [`assume_init`].
            ///
            #[doc = $error_mode!()]
            ///
            /// # Examples
            /// Safely:
            /// ```
            /// use bump_scope::{Bump, extra::boxed_slice_init_copy};
            ///
            /// let bump: Bump = Bump::new();
            ///
            /// let uninit = bump.alloc_uninit_slice(3).into_boxu();
            /// let values = boxed_slice_init_copy(uninit, &[1, 2, 3]);
            ///
            /// assert_eq!(&*values, [1, 2, 3])
            /// ```
            ///
            /// Unsafely:
            /// ```
            /// use bump_scope::Bump;
            ///
            /// let bump: Bump = Bump::new();
            ///
            /// let mut uninit = bump.alloc_uninit_slice(3).into_boxu();
            ///
            /// let values = unsafe {
            ///     uninit[0].write(1);
            ///     uninit[1].write(2);
            ///     uninit[2].write(3);
            ///
            ///     uninit.assume_init()
            /// };
            ///
            /// assert_eq!(*values, [1, 2, 3]);
            /// ```
            ///
            /// [`assume_init`]: alloc::boxed::Box::assume_init
            /// [`boxed_slice_init_fill`]: crate::extra::boxed_slice_init_fill
            /// [`boxed_slice_init_fill_with`]: crate::extra::boxed_slice_init_fill_with
            /// [`boxed_slice_init_clone`]: crate::extra::boxed_slice_init_clone
            $item
        };
    }

    macro_rules! doc_alloc_uninit_slice_for {
        ($error_mode:ident $item:item) => {
            /// Allocate an uninitialized object slice.
            ///
            /// You can safely initialize the object with
            /// [`boxed_slice_init_fill`],
            /// [`boxed_slice_init_fill_with`],
            /// [`boxed_slice_init_clone`],
            /// `box_zero_init_slice` <sup>[\[1\]](crate::zerocopy_08::box_zero_init_slice) [\[2\]](crate::bytemuck::box_zero_init_slice)</sup>
            /// or unsafely with [`assume_init`].
            ///
            /// When the layouts of `T` and `U` are the same, this avoids checking for a valid `Layout` since the given slice can provide a valid one.
            /// Otherwise it falls back to [`alloc_uninit_slice`].
            ///
            #[doc = $error_mode!()]
            ///
            /// # Examples
            /// ```
            /// use bump_scope::Bump;
            /// let bump: Bump = Bump::new();
            ///
            /// let slice: &[u32] = &[1, 2, 3];
            /// let uninit_slice = bump.alloc_uninit_slice_for::<char, _>(slice).into_boxu();
            /// assert_eq!(uninit_slice.len(), 3);
            /// ```
            ///
            /// [`alloc_uninit_slice`]: crate::BumpAllocator::alloc_uninit_slice
            /// [`assume_init`]: alloc::boxed::Box::assume_init
            /// [`boxed_slice_init_fill`]: crate::extra::boxed_slice_init_fill
            /// [`boxed_slice_init_fill_with`]: crate::extra::boxed_slice_init_fill_with
            /// [`boxed_slice_init_clone`]: crate::extra::boxed_slice_init_clone
            $item
        };
    }

    macro_rules! doc_alloc_str {
        ($error_mode:ident $item:item) => {
            /// Allocate a `str`.
            ///
            #[doc = $error_mode!()]
            ///
            /// # Examples
            /// ```
            /// use bump_scope::Bump;
            ///
            /// let bump: Bump = Bump::new();
            ///
            /// let allocated = bump.alloc_str("Hello, world!").into_ref();
            /// assert_eq!(allocated, "Hello, world!");
            /// ```
            $item
        };
    }

    macro_rules! doc_alloc_fmt {
        ($error_mode:ident $item:item) => {
            /// Allocate a `str` from format arguments.
            ///
            /// If you have a `&mut self` you can use [`mut_alloc_fmt`](crate::MutBumpAllocator::mut_alloc_fmt)
            /// instead for better performance.
            ///
            /// # Config
            /// When shrinking is turned off using [`shrinks(false)`][shrinks] then this may allocate
            /// more space than necessary.
            ///
            /// [shrinks]: crate::config::BumpConfigBuilder::shrinks
            ///
            #[doc = $error_mode!()]
            ///
            /// # Panics
            /// This technically panics if the `fmt()` implementation returned an Error,
            /// but since [`fmt()` implementors should only error when writing to the stream fails](core::fmt::Error),
            /// that should be equivalent to an allocation failure.
            ///
            /// # Examples
            /// ```
            /// use bump_scope::Bump;
            ///
            /// let bump: Bump = Bump::new();
            ///
            /// let one = 1;
            /// let two = 2;
            /// let string = bump.alloc_fmt(format_args!("{one} + {two} = {}", one + two)).into_ref();
            ///
            /// assert_eq!(string, "1 + 2 = 3");
            /// ```
            $item
        };
    }

    macro_rules! doc_alloc_cstr {
        ($error_mode:ident $item:item) => {
            /// Allocate a `CStr`.
            ///
            #[doc = $error_mode!()]
            ///
            /// # Examples
            /// ```
            /// use bump_scope::Bump;
            ///
            /// let bump: Bump = Bump::new();
            ///
            /// let allocated = bump.alloc_cstr(c"Hello, world!").into_ref();
            /// assert_eq!(allocated, c"Hello, world!");
            /// ```
            $item
        };
    }

    macro_rules! doc_alloc_cstr_from_str {
        ($error_mode:ident $item:item) => {
            /// Allocate a `CStr` from a `str`.
            ///
            /// If `src` contains a `'\0'` then the `CStr` will stop at the first `'\0'`.
            ///
            #[doc = $error_mode!()]
            ///
            /// # Examples
            /// ```
            /// use bump_scope::Bump;
            ///
            /// let bump: Bump = Bump::new();
            ///
            /// let allocated = bump.alloc_cstr_from_str("Hello, world!").into_ref();
            /// assert_eq!(allocated, c"Hello, world!");
            ///
            /// let allocated = bump.alloc_cstr_from_str("abc\0def").into_ref();
            /// assert_eq!(allocated, c"abc");
            /// ```
            $item
        };
    }

    macro_rules! doc_alloc_cstr_fmt {
        ($error_mode:ident $item:item) => {
            /// Allocate a `CStr` from format arguments.
            ///
            /// If the string contains a `'\0'` then the `CStr` will stop at the first `'\0'`.
            ///
            /// If you have a `&mut self` you can use [`mut_alloc_cstr_fmt`](crate::MutBumpAllocator::mut_alloc_cstr_fmt)
            /// instead for better performance.
            ///
            /// # Config
            /// When shrinking is turned off using [`shrinks(false)`][shrinks] then this may allocate
            /// more space than necessary.
            ///
            /// [shrinks]: crate::config::BumpConfigBuilder::shrinks
            ///
            #[doc = $error_mode!()]
            ///
            /// # Panics
            /// This technically panics if the `fmt()` implementation returned an Error,
            /// but since [`fmt()` implementors should only error when writing to the stream fails](core::fmt::Error),
            /// that should be equivalent to an allocation failure.
            ///
            /// # Examples
            /// ```
            /// use bump_scope::Bump;
            ///
            /// let bump: Bump = Bump::new();
            ///
            /// let one = 1;
            /// let two = 2;
            /// let string = bump.alloc_cstr_fmt(format_args!("{one} + {two} = {}", one + two)).into_ref();
            /// assert_eq!(string, c"1 + 2 = 3");
            ///
            /// let one = bump.alloc_cstr_fmt(format_args!("{one}\0{two}")).into_ref();
            /// assert_eq!(one, c"1");
            /// ```
            $item
        };
    }

    macro_rules! doc_alloc_iter {
        ($error_mode:ident $item:item) => {
            /// Allocate elements of an iterator into a slice.
            ///
            /// If you have a `&mut self` you can get somewhat better performance by using [`mut_alloc_iter`].
            ///
            /// # Config
            /// When shrinking is turned off using [`shrinks(false)`][shrinks] then this may allocate
            /// more space than necessary.
            ///
            /// [shrinks]: crate::config::BumpConfigBuilder::shrinks
            ///
            #[doc = $error_mode!()]
            ///
            /// # Examples
            /// ```
            /// use bump_scope::Bump;
            ///
            /// let bump: Bump = Bump::new();
            ///
            /// let slice = bump.alloc_iter([1, 2, 3]).into_boxu();
            /// assert_eq!(&*slice, [1, 2, 3]);
            /// ```
            ///
            /// [`mut_alloc_iter`]: crate::MutBumpAllocator::mut_alloc_iter
            $item
        };
    }

    macro_rules! doc_alloc_iter_exact {
        ($error_mode:ident $item:item) => {
            /// Allocate elements of an `ExactSizeIterator` into a slice.
            ///
            #[doc = $error_mode!()]
            ///
            /// # Examples
            /// ```
            /// use bump_scope::Bump;
            ///
            /// let bump: Bump = Bump::new();
            ///
            /// let slice = bump.alloc_iter_exact([1, 2, 3]).into_boxu();
            /// assert_eq!(&*slice, [1, 2, 3]);
            /// ```
            $item
        };
    }

    macro_rules! doc_alloc_try_with {
        ($error_mode:ident $item:item) => {
            /// Allocates the result of `f` in the bump allocator, then moves `E` out of it and deallocates the space it took up.
            ///
            /// This can be more performant than allocating `T` after the fact, as `Result<T, E>` may be constructed in the bump allocators memory instead of on the stack and then copied over.
            ///
            /// There is also [`mut_alloc_try_with`], optimized for a mutable reference.
            ///
            #[doc = $error_mode!()]
            ///
            /// # Errors
            /// Errors if the closure errors.
            ///
            /// # Examples
            /// ```
            /// use bump_scope::Bump;
            ///
            /// let bump: Bump = Bump::new();
            ///
            /// let result = bump.alloc_try_with(|| -> Result<i32, i32> { Ok(123) });
            /// assert_eq!(bump.allocated(), size_of::<Result<i32, i32>>());
            /// assert_eq!(*result.unwrap().into_boxu(), 123);
            /// ```
            /// ```
            /// use bump_scope::Bump;
            ///
            /// let bump: Bump = Bump::new();
            ///
            /// let result = bump.alloc_try_with(|| -> Result<i32, i32> { Err(123) });
            /// assert_eq!(bump.allocated(), 0);
            /// assert_eq!(result.unwrap_err(), 123);
            /// ```
            ///
            /// [`mut_alloc_try_with`]: crate::MutBumpAllocator::mut_alloc_try_with
            $item
        };
    }

    macro_rules! doc_mut_alloc_iter {
        ($error_mode:ident $item:item) => {
            /// Allocate elements of an iterator into a slice.
            ///
            /// This function is designed as a performance improvement over [`alloc_iter`].
            /// By taking `self` as `&mut`, it can use the entire remaining chunk space as the capacity
            /// for the temporary vector used for the allocation. As a result, that vector rarely needs to grow.
            ///
            #[doc = $error_mode!()]
            ///
            /// # Examples
            /// ```
            /// use bump_scope::Bump;
            ///
            /// let mut bump: Bump = Bump::new();
            ///
            /// let slice = bump.mut_alloc_iter([1, 2, 3]).into_ref();
            /// assert_eq!(slice, [1, 2, 3]);
            /// ```
            ///
            /// [`alloc_iter`]: BumpAllocator::alloc_iter
            $item
        };
    }

    macro_rules! doc_mut_alloc_fmt {
        ($error_mode:ident $item:item) => {
            /// Allocate a `str` from format arguments.
            ///
            /// This function is designed as a performance improvement over [`alloc_fmt`].
            /// By taking `self` as `&mut`, it can use the entire remaining chunk space as the capacity
            /// for the temporary string buffer used for the allocation. As a result, that string buffer rarely needs to grow.
            ///
            #[doc = $error_mode!()]
            ///
            /// # Panics
            /// This technically panics if the `fmt()` implementation returned an Error,
            /// but since [`fmt()` implementors should only error when writing to the stream fails](core::fmt::Error),
            /// that should be equivalent to an allocation failure.
            ///
            /// # Examples
            /// ```
            /// use bump_scope::Bump;
            ///
            /// let mut bump: Bump = Bump::new();
            ///
            /// let one = 1;
            /// let two = 2;
            /// let string = bump.mut_alloc_fmt(format_args!("{one} + {two} = {}", one + two)).into_ref();
            ///
            /// assert_eq!(string, "1 + 2 = 3");
            /// ```
            ///
            /// [`alloc_fmt`]: BumpAllocator::alloc_fmt
            $item
        };
    }

    macro_rules! doc_mut_alloc_cstr_fmt {
        ($error_mode:ident $item:item) => {
            /// Allocate a `CStr` from format arguments.
            ///
            /// If the string contains a `'\0'` then the `CStr` will stop at the first `'\0'`.
            ///
            /// This function is designed as a performance improvement over [`alloc_cstr_fmt`].
            /// By taking `self` as `&mut`, it can use the entire remaining chunk space as the capacity
            /// for the temporary string buffer used for the allocation. As a result, that string buffer rarely needs to grow.
            ///
            #[doc = $error_mode!()]
            ///
            /// # Panics
            /// This technically panics if the `fmt()` implementation returned an Error,
            /// but since [`fmt()` implementors should only error when writing to the stream fails](core::fmt::Error),
            /// that should be equivalent to an allocation failure.
            ///
            /// # Examples
            /// ```
            /// use bump_scope::Bump;
            ///
            /// let mut bump: Bump = Bump::new();
            ///
            /// let one = 1;
            /// let two = 2;
            /// let string = bump.mut_alloc_cstr_fmt(format_args!("{one} + {two} = {}", one + two)).into_ref();
            /// assert_eq!(string, c"1 + 2 = 3");
            ///
            /// let one = bump.mut_alloc_cstr_fmt(format_args!("{one}\0{two}")).into_ref();
            /// assert_eq!(one, c"1");
            /// ```
            ///
            /// [`alloc_cstr_fmt`]: BumpAllocator::alloc_cstr_fmt
            $item
        };
    }

    macro_rules! doc_mut_alloc_try_with {
        ($error_mode:ident $item:item) => {
            /// Allocates the result of `f` in the bump allocator, then moves `E` out of it and deallocates the space it took up.
            ///
            /// This can be more performant than allocating `T` after the fact, as `Result<T, E>` may be constructed in the bump allocators memory instead of on the stack and then copied over.
            ///
            /// This is just like [`alloc_try_with`], but optimized for a mutable reference.
            ///
            #[doc = $error_mode!()]
            ///
            /// # Errors
            /// Errors if the closure errors.
            ///
            /// # Examples
            #[cfg_attr(feature = "nightly", doc = "```")]
            #[cfg_attr(not(feature = "nightly"), doc = "```ignore")]
            /// #![feature(offset_of_enum)]
            /// use core::mem::offset_of;
            /// use bump_scope::Bump;
            ///
            /// let mut bump: Bump = Bump::new();
            ///
            /// {
            ///     let mut guard = bump.mut_begin_scope();
            ///     let mut bump = guard.scope_by_value();
            ///     let result = bump.mut_alloc_try_with(|| -> Result<i32, i32> { Ok(123) }).map(|a| a.into_boxu());
            ///     assert_eq!(bump.allocated(), offset_of!(Result<i32, i32>, Ok.0) + size_of::<i32>());
            ///     assert_eq!(*result.unwrap(), 123);
            /// }
            /// ```
            /// ```
            /// use bump_scope::Bump;
            ///
            /// let mut bump: Bump = Bump::new();
            ///
            /// {
            ///     let mut guard = bump.mut_begin_scope();
            ///     let mut bump = guard.scope_by_value();
            ///     let result = bump.mut_alloc_try_with(|| -> Result<i32, i32> { Err(123) }).map(|a| a.into_boxu());
            ///     assert_eq!(bump.allocated(), 0);
            ///     assert_eq!(result.unwrap_err(), 123);
            /// }
            /// ```
            ///
            /// [`alloc_try_with`]: BumpAllocator::alloc_try_with
            $item
        };
    }

    pub(crate) use doc_alloc;
    pub(crate) use doc_alloc_clone;
    pub(crate) use doc_alloc_cstr;
    pub(crate) use doc_alloc_cstr_fmt;
    pub(crate) use doc_alloc_cstr_from_str;
    pub(crate) use doc_alloc_default;
    pub(crate) use doc_alloc_fmt;
    pub(crate) use doc_alloc_iter;
    pub(crate) use doc_alloc_iter_exact;
    pub(crate) use doc_alloc_slice_clone;
    pub(crate) use doc_alloc_slice_copy;
    pub(crate) use doc_alloc_slice_fill;
    pub(crate) use doc_alloc_slice_fill_with;
    pub(crate) use doc_alloc_slice_move;
    pub(crate) use doc_alloc_str;
    pub(crate) use doc_alloc_try_with;
    pub(crate) use doc_alloc_uninit;
    pub(crate) use doc_alloc_uninit_slice;
    pub(crate) use doc_alloc_uninit_slice_for;
    pub(crate) use doc_alloc_with;
    pub(crate) use doc_allocated;
    pub(crate) use doc_allocator;
    pub(crate) use doc_begin_scope;
    pub(crate) use doc_checkpoint;
    pub(crate) use doc_claim;
    pub(crate) use doc_is_claimed;
    pub(crate) use doc_mut_alloc_cstr_fmt;
    pub(crate) use doc_mut_alloc_fmt;
    pub(crate) use doc_mut_alloc_iter;
    pub(crate) use doc_mut_alloc_try_with;
    pub(crate) use doc_mut_begin_scope;
    pub(crate) use doc_reserve;
    pub(crate) use doc_reset_to;
    pub(crate) use doc_scope_by_value;
    pub(crate) use doc_stats;
}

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
