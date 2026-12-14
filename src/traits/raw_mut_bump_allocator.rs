use core::alloc::Allocator;

#[cfg(feature = "alloc")]
use core::{ffi::CStr, fmt};

#[cfg(feature = "alloc")]
use alloc::{boxed::Box, vec::Vec};

use crate::{Bump, BumpClaimGuard, BumpScope, BumpScopeGuard, config::BumpConfig, traits::RawBumpAllocator};

#[cfg(feature = "alloc")]
use crate::{
    Unmanaged,
    bump_allocation::IntoRef,
    containers::{MutBumpString, MutBumpVec},
    error_mode::ErrorMode,
    extra::box_replace_allocator_unchecked,
    util::{SizedTypeProperties, down_align_usize, ptr_result, up_align_usize_unchecked},
};

#[cfg(feature = "std")]
use crate::BumpPoolGuard;

#[allow(unused_imports)]
#[cfg(feature = "alloc")]
use crate::extra;

#[cfg(feature = "alloc")]
macro_rules! config {
    ($name:ident) => {
        const { crate::config::read::$name(<Self as RawBumpAllocator>::RAW_CONFIG) }
    };
}

/// See [`MutBumpAllocator`].
#[expect(clippy::missing_safety_doc)]
pub(crate) unsafe trait RawMutBumpAllocator: RawBumpAllocator {
    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn mut_alloc_box_iter<E: ErrorMode, T>(&mut self, iter: impl IntoIterator<Item = T>) -> Result<Box<[T], &Self>, E> {
        if T::IS_ZST {
            let mut vec = Vec::new_in(&*self);
            // This won't allocate, so it's fine to use this in the fallible api too.
            vec.extend(iter);
            return Ok(vec.into_boxed_slice());
        }

        let iter = iter.into_iter();
        let capacity = iter.size_hint().0;
        let mut vec = MutBumpVec::new(capacity, self)?;
        vec.extend::<E>(iter)?;
        Ok(vec.into_boxed_slice())
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn mut_alloc_box_fmt<E: ErrorMode>(&mut self, args: fmt::Arguments) -> Result<Box<str, &Self>, E> {
        if let Some(string) = args.as_str() {
            return (*self).alloc_box_str(string);
        }

        let vec = MutBumpVec::new(0, self)?;
        let mut string = MutBumpString::<_, E>::from_vec(vec);
        string.write_fmt(args)?;
        Ok(string.into_str())
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn mut_alloc_box_cstr_fmt<E: ErrorMode>(&mut self, args: fmt::Arguments) -> Result<IntoRef<CStr, &Self>, E> {
        if let Some(string) = args.as_str() {
            return (*self).alloc_box_cstr_from_str(string);
        }

        let vec = MutBumpVec::new(0, self)?;
        let mut string = MutBumpString::<_, E>::from_vec(vec);
        string.write_fmt(args)?;
        string.into_cstr()
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn mut_alloc_box_try_with<B, T, E>(&mut self, f: impl FnOnce() -> Result<T, E>) -> Result<Result<Box<T, &Self>, E>, B>
    where
        B: ErrorMode,
    {
        if T::IS_ZST {
            return match f() {
                Ok(value) => Ok(Ok(Box::new_in(value, self))),
                Err(error) => Ok(Err(error)),
            };
        }

        let ptr = (*self).raw_prepare_sized_allocation::<B, Result<T, E>>()?.as_ptr();

        Ok(unsafe {
            ptr.write(f());

            // There is no need for `can_shrink` checks, because we have a mutable reference
            // so there's no way anyone else has allocated in `f`.
            match ptr_result(ptr) {
                Ok(value) => Ok({
                    let new_pos = if config!(upwards) {
                        let pos = value.add(1).addr();
                        up_align_usize_unchecked(pos, config!(min_align))
                    } else {
                        let pos = value.addr();
                        down_align_usize(pos, config!(min_align))
                    };

                    // SAFETY: The allocation was successful, so our chunk must be allocated.
                    self.raw_set_pos(new_pos);

                    Box::from_raw_in(value, self)
                }),
                Err(error) => Err(error.read()),
            }
        })
    }
}

unsafe impl<B: RawMutBumpAllocator> RawMutBumpAllocator for &mut B {
    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn mut_alloc_box_iter<E: ErrorMode, T>(&mut self, iter: impl IntoIterator<Item = T>) -> Result<Box<[T], &Self>, E> {
        let boxed = B::mut_alloc_box_iter(self, iter)?;
        let boxed = unsafe { box_replace_allocator_unchecked(boxed, Unmanaged::VALUE).0 };
        let boxed = unsafe { box_replace_allocator_unchecked(boxed, &*self).0 };
        Ok(boxed)
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn mut_alloc_box_fmt<E: ErrorMode>(&mut self, args: fmt::Arguments) -> Result<Box<str, &Self>, E> {
        let boxed = B::mut_alloc_box_fmt(self, args)?;
        let boxed = unsafe { box_replace_allocator_unchecked(boxed, Unmanaged::VALUE).0 };
        let boxed = unsafe { box_replace_allocator_unchecked(boxed, &*self).0 };
        Ok(boxed)
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn mut_alloc_box_cstr_fmt<E: ErrorMode>(&mut self, args: fmt::Arguments) -> Result<IntoRef<CStr, &Self>, E> {
        let boxed = B::mut_alloc_box_cstr_fmt(self, args)?;
        let boxed = unsafe { boxed.replace_allocator_unchecked(Unmanaged::VALUE).0 };
        let boxed = unsafe { boxed.replace_allocator_unchecked(&*self).0 };
        Ok(boxed)
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn mut_alloc_box_try_with<M, T, E>(&mut self, f: impl FnOnce() -> Result<T, E>) -> Result<Result<Box<T, &Self>, E>, M>
    where
        M: ErrorMode,
    {
        let boxed = match B::mut_alloc_box_try_with(self, f)? {
            Ok(boxed) => boxed,
            Err(err) => return Ok(Err(err)),
        };

        let boxed = unsafe { box_replace_allocator_unchecked(boxed, Unmanaged::VALUE).0 };
        let boxed = unsafe { box_replace_allocator_unchecked(boxed, &*self).0 };
        Ok(Ok(boxed))
    }
}

macro_rules! impl_items {
    ($C:ident, $A:ident) => {};
}

unsafe impl<const C: BumpConfig, A: Allocator> RawMutBumpAllocator for Bump<C, A> {
    impl_items!(C, A);
}

unsafe impl<const C: BumpConfig, A: Allocator> RawMutBumpAllocator for BumpScope<'_, C, A> {
    impl_items!(C, A);
}

unsafe impl<const C: BumpConfig, A: Allocator> RawMutBumpAllocator for BumpClaimGuard<'_, '_, C, A> {
    impl_items!(C, A);
}

unsafe impl<const C: BumpConfig, A: Allocator> RawMutBumpAllocator for BumpScopeGuard<'_, C, A> {
    impl_items!(C, A);
}

#[cfg(feature = "std")]
unsafe impl<const C: BumpConfig, A: Allocator> RawMutBumpAllocator for BumpPoolGuard<'_, C, A> {
    impl_items!(C, A);
}
