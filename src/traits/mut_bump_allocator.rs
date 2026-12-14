use core::alloc::{AllocError, Allocator};

#[cfg(feature = "alloc")]
use core::{ffi::CStr, fmt};

#[cfg(feature = "nightly")]
use core::gca;

use crate::{
    Bump, BumpClaimGuard, BumpScope, BumpScopeGuard,
    traits::{BumpAllocator, BumpConfig, doc, errors_on_alloc},
    util::transmute_to_same_type,
};

#[cfg(feature = "alloc")]
use crate::{BumpAllocation, Unmanaged, bump_allocation::IntoRef, extra::box_replace_allocator_unchecked};

#[cfg(feature = "std")]
use crate::BumpPoolGuard;

#[cfg(feature = "alloc")]
#[cfg(feature = "panic-on-alloc")]
use crate::error_mode::panic_on_err;

#[cfg(feature = "panic-on-alloc")]
use crate::traits::panics_on_alloc;

mod sealed {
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
pub unsafe trait MutBumpAllocator: BumpAllocator + sealed::Sealed {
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

macro_rules! impl_inherent {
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

macro_rules! impl_inherent_items {
    ($C:ident, $A:ident) => {
        doc::no_doctest::doc_mut_begin_scope! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "panic-on-alloc")]
            pub fn mut_begin_scope(&mut self) -> BumpScopeGuard<'_, $C, $A> {
                // SAFETY: it's the same type, the type checker just doesn't know
                unsafe { transmute_to_same_type(panic_on_err(self.raw_mut().mut_begin_scope::<!>())) }
            }
        }

        doc::no_doctest::doc_mut_begin_scope! {
            errors_on_alloc

            #[inline(always)]
            pub fn try_mut_begin_scope(&mut self) -> Result<BumpScopeGuard<'_, $C, $A>, AllocError> {
                // SAFETY: it's the same type, the type checker just doesn't know
                unsafe { transmute_to_same_type(self.raw_mut().mut_begin_scope::<AllocError>()) }
            }
        }

        // FIXME: `BumpScopeGuard` doesn't need the `make_allocated`, since it's always allocated (or claimed)
        doc::no_doctest::doc_scope_by_value! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "panic-on-alloc")]
            pub fn scope_by_value(&mut self) -> BumpScope<'_, C, A> {
                // SAFETY: it's the same type, the type checker just doesn't know
                unsafe { transmute_to_same_type(panic_on_err(self.raw_mut().scope_by_value::<!>())) }
            }
        }

        doc::no_doctest::doc_scope_by_value! {
            errors_on_alloc

            #[inline(always)]
            pub fn try_scope_by_value(&mut self) -> Result<BumpScope<'_, C, A>, AllocError> {
                // SAFETY: it's the same type, the type checker just doesn't know
                unsafe { transmute_to_same_type(self.raw_mut().scope_by_value::<AllocError>()) }
            }
        }

        doc::no_doctest::doc_mut_alloc_iter! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn mut_alloc_iter<T>(&mut self, iter: impl IntoIterator<Item = T>) -> BumpAllocation<[T], &Self> {
                <Self as MutBumpAllocator>::mut_alloc_iter(self, iter)
            }
        }

        doc::no_doctest::doc_mut_alloc_iter! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_mut_alloc_iter<T>(&mut self, iter: impl IntoIterator<Item = T>) -> Result<BumpAllocation<[T], &Self>, AllocError> {
                <Self as MutBumpAllocator>::try_mut_alloc_iter(self, iter)
            }
        }

        doc::no_doctest::doc_mut_alloc_fmt! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn mut_alloc_fmt(&mut self, args: fmt::Arguments) -> BumpAllocation<str, &Self> {
                <Self as MutBumpAllocator>::mut_alloc_fmt(self, args)
            }
        }

        doc::no_doctest::doc_mut_alloc_fmt! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_mut_alloc_fmt(&mut self, args: fmt::Arguments) -> Result<BumpAllocation<str, &Self>, AllocError> {
                <Self as MutBumpAllocator>::try_mut_alloc_fmt(self, args)
            }
        }

        doc::no_doctest::doc_mut_alloc_cstr_fmt! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn mut_alloc_cstr_fmt(&mut self, args: fmt::Arguments) -> IntoRef<CStr, &Self> {
                <Self as MutBumpAllocator>::mut_alloc_cstr_fmt(self, args)
            }
        }

        doc::no_doctest::doc_mut_alloc_cstr_fmt! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_mut_alloc_cstr_fmt(&mut self, args: fmt::Arguments) -> Result<IntoRef<CStr, &Self>, AllocError> {
                <Self as MutBumpAllocator>::try_mut_alloc_cstr_fmt(self, args)
            }
        }

        doc::no_doctest::doc_mut_alloc_try_with! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn mut_alloc_try_with<T, E>(&mut self, f: impl FnOnce() -> Result<T, E>) -> Result<BumpAllocation<T, &Self>, E> {
                <Self as MutBumpAllocator>::mut_alloc_try_with(self, f)
            }
        }

        doc::no_doctest::doc_mut_alloc_try_with! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_mut_alloc_try_with<T, E>(&mut self, f: impl FnOnce() -> Result<T, E>) -> Result<Result<BumpAllocation<T, &Self>, E>, AllocError> {
                <Self as MutBumpAllocator>::try_mut_alloc_try_with(self, f)
            }
        }
    };
}

macro_rules! impl_items {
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

macro_rules! do_impl {
    ($ty:ty) => {
        impl_inherent! {
            impl<const C: BumpConfig, A: Allocator> $ty {
                impl_inherent_items!(C, A);
            }
        }

        unsafe impl<const C: BumpConfig, A: Allocator> MutBumpAllocator for $ty {
            impl_items!(C, A);
        }
    };
}

do_impl!(Bump<C, A>);
do_impl!(BumpScope<'_, C, A>);
do_impl!(BumpScopeGuard<'_, C, A>);
do_impl!(BumpClaimGuard<'_, '_, C, A>);

#[cfg(feature = "std")]
do_impl!(BumpPoolGuard<'_, C, A>);
