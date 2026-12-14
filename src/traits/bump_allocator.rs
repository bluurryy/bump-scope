use core::alloc::{AllocError, Allocator};

#[cfg(feature = "alloc")]
use core::{ffi::CStr, fmt, mem::MaybeUninit};

#[cfg(feature = "nightly")]
use core::gca;

#[cfg(all(feature = "alloc", feature = "nightly"))]
use core::clone::CloneToUninit;

use crate::{
    Bump, BumpClaimGuard, BumpScope, BumpScopeGuard, Checkpoint,
    config::BumpConfig,
    stats::Stats,
    traits::{BumpAllocatorOrUnmanaged, doc, errors_on_alloc},
    util::transmute_to_same_type,
};

#[cfg(feature = "alloc")]
use crate::{BumpAllocation, bump_allocation::IntoRef, extra::OwnedSlice};

#[cfg(feature = "std")]
use crate::BumpPoolGuard;

#[cfg(feature = "panic-on-alloc")]
use crate::traits::panics_on_alloc;

#[cfg(all(feature = "alloc", feature = "panic-on-alloc"))]
use crate::error_mode::panic_on_err;

#[allow(unused_imports)]
#[cfg(feature = "alloc")]
use crate::extra;

mod sealed {
    use core::alloc::Allocator;

    use crate::{Bump, BumpClaimGuard, BumpScope, BumpScopeGuard, config::BumpConfig, traits::RawBumpAllocator};

    #[cfg(feature = "std")]
    use crate::BumpPoolGuard;

    pub(crate) trait Sealed: RawBumpAllocator + Sized {}

    impl<T: Sealed> Sealed for &T {}
    impl<T: Sealed> Sealed for &mut T {}
    impl<const C: BumpConfig, A: Allocator> Sealed for Bump<C, A> {}
    impl<const C: BumpConfig, A: Allocator> Sealed for BumpScope<'_, C, A> {}
    impl<const C: BumpConfig, A: Allocator> Sealed for BumpScopeGuard<'_, C, A> {}
    impl<const C: BumpConfig, A: Allocator> Sealed for BumpClaimGuard<'_, '_, C, A> {}
    #[cfg(feature = "std")]
    impl<const C: BumpConfig, A: Allocator> Sealed for BumpPoolGuard<'_, C, A> {}
}

/// A bump allocator.
///
/// Provides methods for [`Bump`] and [`BumpScope`].
/// All methods that allocate, have a `try_`-prefixed version that returns a `Result` instead of panicking.
///
/// #### Allocate ...
/// - sized values: [`alloc`], [`alloc_with`], [`alloc_default`], [`alloc_zeroed`]
/// - strings: [`alloc_str`], <code>([mut_](crate::traits::MutBumpAllocator::mut_alloc_fmt))[alloc_fmt](BumpAllocator::alloc_fmt)</code>
/// - c strings: [`alloc_cstr`], [`alloc_cstr_from_str`], <code>([mut_](crate::traits::MutBumpAllocator::mut_alloc_cstr_fmt))[alloc_cstr_fmt](BumpAllocator::alloc_cstr_fmt)</code>
/// - slices: <code>alloc_slice_{[copy](BumpAllocator::alloc_slice_copy), [clone](BumpAllocator::alloc_slice_clone), [move](BumpAllocator::alloc_slice_move), [fill](BumpAllocator::alloc_slice_fill), [fill_with](BumpAllocator::alloc_slice_fill_with)}</code>, [`alloc_zeroed_slice`]
/// - slices from an iterator: [`alloc_iter`], [`alloc_iter_exact`], [`mut_alloc_iter`]
/// - uninitialized values: [`alloc_uninit`], [`alloc_uninit_slice`], [`alloc_uninit_slice_for`]
///   which can then be initialized by the `init*` methods of [`extra`](crate::extra).
/// - results: [`alloc_try_with`], [`mut_alloc_try_with`]
/// - via clone *(nightly only)*: [`alloc_clone`]
///
/// [`Bump`]: crate::Bump
/// [`BumpScope`]: crate::BumpScope
///
/// [`alloc`]: BumpAllocator::alloc
/// [`alloc_with`]: BumpAllocator::alloc_with
/// [`alloc_default`]: BumpAllocator::alloc_default
/// [`alloc_zeroed`]: crate::zerocopy_08::BumpAllocatorExt::alloc_zeroed
///
/// [`alloc_str`]: BumpAllocator::alloc_str
///
/// [`alloc_cstr`]: BumpAllocator::alloc_cstr
/// [`alloc_cstr_from_str`]: BumpAllocator::alloc_cstr_from_str
///
/// [`alloc_zeroed_slice`]: crate::zerocopy_08::BumpAllocatorExt::alloc_zeroed_slice
///
/// [`alloc_iter`]: BumpAllocator::alloc_iter
/// [`alloc_iter_exact`]: BumpAllocator::alloc_iter_exact
/// [`mut_alloc_iter`]: crate::traits::MutBumpAllocator::mut_alloc_iter
///
/// [`alloc_uninit`]: BumpAllocator::alloc_uninit
/// [`alloc_uninit_slice`]: BumpAllocator::alloc_uninit_slice
/// [`alloc_uninit_slice_for`]: BumpAllocator::alloc_uninit_slice_for
///
/// [`alloc_try_with`]: BumpAllocator::alloc_try_with
/// [`mut_alloc_try_with`]: crate::traits::MutBumpAllocator::mut_alloc_try_with
///
/// [`alloc_clone`]: BumpAllocator::alloc_clone
///
/// # Safety
/// This trait provides additional guarantees on top of [`Allocator`] and laxer safety conditions for its methods:
/// - You can call `grow*`, `shrink` and `deallocate` with pointers from a non-[equivalent] `BumpAllocator`.
///   - used for [`extra::box_replace_allocator`] and [`extra::vec_replace_allocator`]
/// - Memory blocks can be split.
///   - used for [`extra::vec_split_off`], [`extra::boxed_slice_split_off`], [`extra::boxed_str_split_off`]
/// - `shrink` never errors unless the new alignment is greater
///
/// [equivalent]: https://doc.rust-lang.org/nightly/std/alloc/trait.Allocator.html#equivalent-allocators
#[expect(private_bounds)]
pub unsafe trait BumpAllocator: Allocator + BumpAllocatorOrUnmanaged + sealed::Sealed {
    /// The bump allocator configuration value.
    const CONFIG: BumpConfig;

    /// The allocator used to allocate chunks.
    type BaseAllocator: Allocator;

    doc::doc_begin_scope! {
        panics_on_alloc

        #[cfg(feature = "nightly")]
        #[cfg(feature = "panic-on-alloc")]
        fn begin_scope(&self) -> BumpScopeGuard<'_, gca!(Self::CONFIG), Self::BaseAllocator>;
    }

    doc::doc_begin_scope! {
        errors_on_alloc

        #[cfg(feature = "nightly")]
        fn try_begin_scope(&self) -> Result<BumpScopeGuard<'_, gca!(Self::CONFIG), Self::BaseAllocator>, AllocError>;
    }

    doc::doc_alloc! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc<T>(&self, value: T) -> BumpAllocation<T, &Self> {
            let boxed = panic_on_err(self.alloc_box(value));
            BumpAllocation(boxed)
        }
    }

    doc::doc_alloc! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_alloc<T>(&self, value: T) -> Result<BumpAllocation<T, &Self>, AllocError> {
            let boxed = self.alloc_box(value)?;
            Ok(BumpAllocation(boxed))
        }
    }

    doc::doc_alloc_with! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_with<T>(&self, f: impl FnOnce() -> T) -> BumpAllocation<T, &Self> {
            let boxed = panic_on_err(self.alloc_box_with(f));
            BumpAllocation(boxed)
        }
    }

    doc::doc_alloc_with! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_alloc_with<T>(&self, f: impl FnOnce() -> T) -> Result<BumpAllocation<T, &Self>, AllocError> {
            let boxed = self.alloc_box_with(f)?;
            Ok(BumpAllocation(boxed))
        }
    }

    doc::doc_alloc_default! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_default<T>(&self) -> BumpAllocation<T, &Self>
        where
            T: Default
        {
            let boxed = panic_on_err(self.alloc_box_default());
            BumpAllocation(boxed)
        }
    }

    doc::doc_alloc_default! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_alloc_default<T>(&self) -> Result<BumpAllocation<T, &Self>, AllocError>
        where
            T: Default
        {
            let boxed = self.alloc_box_default()?;
            Ok(BumpAllocation(boxed))
        }
    }

    doc::doc_alloc_clone! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "nightly")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_clone<T>(&self, value: &T) -> BumpAllocation<T, &Self>
        where
            T: CloneToUninit + ?Sized,
        {
            let boxed = panic_on_err(self.alloc_box_clone(value));
            BumpAllocation(boxed)
        }
    }

    doc::doc_alloc_clone! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "nightly")]
        fn try_alloc_clone<T>(&self, value: &T) -> Result<BumpAllocation<T, &Self>, AllocError>
        where
            T: CloneToUninit + ?Sized,
        {
            let boxed = self.alloc_box_clone(value)?;
            Ok(BumpAllocation(boxed))
        }
    }

    doc::doc_alloc_uninit! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_uninit<T>(&self) -> BumpAllocation<MaybeUninit<T>, &Self> {
            let boxed = panic_on_err(self.alloc_box_uninit());
            BumpAllocation(boxed)
        }
    }

    doc::doc_alloc_uninit! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_alloc_uninit<T>(&self) -> Result<BumpAllocation<MaybeUninit<T>, &Self>, AllocError> {
            let boxed = self.alloc_box_uninit()?;
            Ok(BumpAllocation(boxed))
        }
    }

    doc::doc_alloc_slice_move! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_slice_move<T>(&self, slice: impl OwnedSlice<Item = T>) -> BumpAllocation<[T], &Self> {
            let boxed = panic_on_err(self.alloc_box_slice_move(slice));
            BumpAllocation(boxed)
        }
    }

    doc::doc_alloc_slice_move! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_alloc_slice_move<T>(&self, slice: impl OwnedSlice<Item = T>) -> Result<BumpAllocation<[T], &Self>, AllocError> {
            let boxed = self.alloc_box_slice_move(slice)?;
            Ok(BumpAllocation(boxed))
        }
    }

    doc::doc_alloc_slice_copy! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_slice_copy<T>(&self, slice: &[T]) -> BumpAllocation<[T], &Self>
        where
            T: Copy
        {
            let boxed = panic_on_err(self.alloc_box_slice_copy(slice));
            BumpAllocation(boxed)
        }
    }

    doc::doc_alloc_slice_copy! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_alloc_slice_copy<T>(&self, slice: &[T]) -> Result<BumpAllocation<[T], &Self>, AllocError>
        where
            T: Copy
        {
            let boxed = self.alloc_box_slice_copy(slice)?;
            Ok(BumpAllocation(boxed))
        }
    }

    doc::doc_alloc_slice_clone! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_slice_clone<T>(&self, slice: &[T]) -> BumpAllocation<[T], &Self>
        where
            T: Clone
        {
            let boxed = panic_on_err(self.alloc_box_slice_clone(slice));
            BumpAllocation(boxed)
        }
    }

    doc::doc_alloc_slice_clone! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_alloc_slice_clone<T>(&self, slice: &[T]) -> Result<BumpAllocation<[T], &Self>, AllocError>
        where
            T: Clone
        {
            let boxed = self.alloc_box_slice_clone(slice)?;
            Ok(BumpAllocation(boxed))
        }
    }

    doc::doc_alloc_slice_fill! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_slice_fill<T>(&self, len: usize, value: T) -> BumpAllocation<[T], &Self>
        where
            T: Clone
        {
            let boxed = panic_on_err(self.alloc_box_slice_fill(len, value));
            BumpAllocation(boxed)
        }
    }

    doc::doc_alloc_slice_fill! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_alloc_slice_fill<T>(&self, len: usize, value: T) -> Result<BumpAllocation<[T], &Self>, AllocError>
        where
            T: Clone
        {
            let boxed = self.alloc_box_slice_fill(len, value)?;
            Ok(BumpAllocation(boxed))
        }
    }

    doc::doc_alloc_slice_fill_with! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_slice_fill_with<T>(&self, len: usize, f: impl FnMut() -> T) -> BumpAllocation<[T], &Self> {
            let boxed = panic_on_err(self.alloc_box_slice_fill_with(len, f));
            BumpAllocation(boxed)
        }
    }

    doc::doc_alloc_slice_fill_with! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_alloc_slice_fill_with<T>(&self, len: usize, f: impl FnMut() -> T) -> Result<BumpAllocation<[T], &Self>, AllocError> {
            let boxed = self.alloc_box_slice_fill_with(len, f)?;
            Ok(BumpAllocation(boxed))
        }
    }

    doc::doc_alloc_uninit_slice! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_uninit_slice<T>(&self, len: usize) -> BumpAllocation<[MaybeUninit<T>], &Self> {
            let boxed = panic_on_err(self.alloc_box_uninit_slice(len));
            BumpAllocation(boxed)
        }
    }

    doc::doc_alloc_uninit_slice! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_alloc_uninit_slice<T>(&self, len: usize) -> Result<BumpAllocation<[MaybeUninit<T>], &Self>, AllocError> {
            let boxed = self.alloc_box_uninit_slice(len)?;
            Ok(BumpAllocation(boxed))
        }
    }

    doc::doc_alloc_uninit_slice_for! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_uninit_slice_for<T, U>(&self, slice: &[U]) -> BumpAllocation<[MaybeUninit<T>], &Self> {
            let boxed = panic_on_err(self.alloc_box_uninit_slice_for(slice));
            BumpAllocation(boxed)
        }
    }

    doc::doc_alloc_uninit_slice_for! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_alloc_uninit_slice_for<T, U>(&self, slice: &[U]) -> Result<BumpAllocation<[MaybeUninit<T>], &Self>, AllocError> {
            let boxed = self.alloc_box_uninit_slice_for(slice)?;
            Ok(BumpAllocation(boxed))
        }
    }

    doc::doc_alloc_str! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_str(&self, src: &str) -> BumpAllocation<str, &Self> {
            let boxed = panic_on_err(self.alloc_box_str(src));
            BumpAllocation(boxed)
        }
    }

    doc::doc_alloc_str! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_alloc_str(&self, src: &str) -> Result<BumpAllocation<str, &Self>, AllocError> {
            let boxed = self.alloc_box_str(src)?;
            Ok(BumpAllocation(boxed))
        }
    }

    doc::doc_alloc_fmt! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_fmt(&self, args: fmt::Arguments) -> BumpAllocation<str, &Self> {
            let boxed = panic_on_err(self.alloc_box_fmt(args));
            BumpAllocation(boxed)
        }
    }

    doc::doc_alloc_fmt! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_alloc_fmt(&self, args: fmt::Arguments) -> Result<BumpAllocation<str, &Self>, AllocError> {
            let boxed = self.alloc_box_fmt(args)?;
            Ok(BumpAllocation(boxed))
        }
    }

    doc::doc_alloc_cstr! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_cstr(&self, src: &CStr) -> IntoRef<CStr, &Self> {
            panic_on_err(self.alloc_box_cstr(src))
        }
    }

    doc::doc_alloc_cstr! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_alloc_cstr(&self, src: &CStr) -> Result<IntoRef<CStr, &Self>, AllocError> {
            self.alloc_box_cstr(src)
        }
    }

    doc::doc_alloc_cstr_from_str! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_cstr_from_str(&self, src: &str) -> IntoRef<CStr, &Self> {
            panic_on_err(self.alloc_box_cstr_from_str(src))
        }
    }

    doc::doc_alloc_cstr_from_str! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_alloc_cstr_from_str(&self, src: &str) -> Result<IntoRef<CStr, &Self>, AllocError> {
            self.alloc_box_cstr_from_str(src)
        }
    }

    doc::doc_alloc_cstr_fmt! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_cstr_fmt(&self, args: fmt::Arguments) -> IntoRef<CStr, &Self> {
            panic_on_err(self.alloc_box_cstr_fmt(args))
        }
    }

    doc::doc_alloc_cstr_fmt! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_alloc_cstr_fmt(&self, args: fmt::Arguments) -> Result<IntoRef<CStr, &Self>, AllocError> {
            self.alloc_box_cstr_fmt(args)
        }
    }

    doc::doc_alloc_iter! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_iter<T>(&self, iter: impl IntoIterator<Item = T>) -> BumpAllocation<[T], &Self> {
            let boxed = panic_on_err(self.alloc_box_iter(iter));
            BumpAllocation(boxed)
        }
    }

    doc::doc_alloc_iter! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_alloc_iter<T>(&self, iter: impl IntoIterator<Item = T>) -> Result<BumpAllocation<[T], &Self>, AllocError> {
            let boxed = self.alloc_box_iter(iter)?;
            Ok(BumpAllocation(boxed))
        }
    }

    doc::doc_alloc_iter_exact! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_iter_exact<T, I>(&self, iter: impl IntoIterator<Item = T, IntoIter = I>) -> BumpAllocation<[T], &Self>
        where
            I: ExactSizeIterator<Item = T>,
        {
            let boxed = panic_on_err(self.alloc_box_iter_exact(iter));
            BumpAllocation(boxed)
        }
    }

    doc::doc_alloc_iter_exact! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_alloc_iter_exact<T, I>(&self, iter: impl IntoIterator<Item = T, IntoIter = I>) -> Result<BumpAllocation<[T], &Self>, AllocError>
        where
            I: ExactSizeIterator<Item = T>,
        {
            let boxed = self.alloc_box_iter_exact(iter)?;
            Ok(BumpAllocation(boxed))
        }
    }

    doc::doc_alloc_try_with! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_try_with<T, E>(&self, f: impl FnOnce() -> Result<T, E>) -> Result<BumpAllocation<T, &Self>, E> {
            match panic_on_err(self.alloc_box_try_with(f)) {
                Ok(boxed) => Ok(BumpAllocation(boxed)),
                Err(err) => Err(err),
            }
        }
    }

    doc::doc_alloc_try_with! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_alloc_try_with<T, E>(&self, f: impl FnOnce() -> Result<T, E>) -> Result<Result<BumpAllocation<T, &Self>, E>, AllocError> {
            Ok(match self.alloc_box_try_with(f)? {
                Ok(boxed) => Ok(BumpAllocation(boxed)),
                Err(err) => Err(err),
            })
        }
    }

    doc::doc_allocated! {
        fn allocated(&self) -> usize;
    }

    doc::doc_allocated! {
        #[cfg(feature = "nightly")]
        fn stats(&self) -> Stats<'_, gca!(Self::CONFIG)>;
    }

    doc::doc_is_claimed! {
        fn is_claimed(&self) -> bool;
    }

    doc::doc_allocator! {
        #[must_use]
        fn allocator(&self) -> &Self::BaseAllocator;
    }

    doc::doc_reserve! {
        panics_on_alloc

        #[cfg(feature = "panic-on-alloc")]
        fn reserve(&self, additional: usize);
    }

    doc::doc_reserve! {
        errors_on_alloc

        fn try_reserve(&self, additional: usize) -> Result<(), AllocError>;
    }

    doc::doc_checkpoint! {
        #[must_use]
        fn checkpoint(&self) -> Checkpoint;
    }

    doc::doc_reset_to! {
        unsafe fn reset_to(&self, checkpoint: Checkpoint);
    }
}

unsafe impl<B: BumpAllocator> BumpAllocator for &B {
    const CONFIG: BumpConfig = B::CONFIG;
    type BaseAllocator = B::BaseAllocator;

    #[inline(always)]
    #[cfg(feature = "nightly")]
    #[cfg(feature = "panic-on-alloc")]
    fn begin_scope(&self) -> BumpScopeGuard<'_, gca!(Self::CONFIG), Self::BaseAllocator> {
        // SAFETY: it's the same type, the type checker just doesn't know
        unsafe { transmute_to_same_type(B::begin_scope(self)) }
    }

    #[inline(always)]
    #[cfg(feature = "nightly")]
    fn try_begin_scope(&self) -> Result<BumpScopeGuard<'_, gca!(Self::CONFIG), Self::BaseAllocator>, AllocError> {
        // SAFETY: it's the same type, the type checker just doesn't know
        unsafe { transmute_to_same_type(B::try_begin_scope(self)) }
    }

    #[inline(always)]
    fn allocated(&self) -> usize {
        B::allocated(self)
    }

    #[inline(always)]
    #[cfg(feature = "nightly")]
    fn stats(&self) -> Stats<'_, gca!(Self::CONFIG)> {
        // SAFETY: it's the same type, the type checker just doesn't know
        unsafe { transmute_to_same_type(B::stats(self)) }
    }

    #[inline(always)]
    fn is_claimed(&self) -> bool {
        B::is_claimed(self)
    }

    #[inline(always)]
    fn allocator(&self) -> &Self::BaseAllocator {
        B::allocator(self)
    }

    #[inline(always)]
    #[cfg(feature = "panic-on-alloc")]
    fn reserve(&self, additional: usize) {
        B::reserve(self, additional);
    }

    #[inline(always)]
    fn try_reserve(&self, additional: usize) -> Result<(), AllocError> {
        B::try_reserve(self, additional)
    }

    #[inline(always)]
    fn checkpoint(&self) -> Checkpoint {
        B::checkpoint(self)
    }

    #[inline(always)]
    unsafe fn reset_to(&self, checkpoint: Checkpoint) {
        unsafe { B::reset_to(self, checkpoint) };
    }
}

unsafe impl<B: BumpAllocator> BumpAllocator for &mut B {
    const CONFIG: BumpConfig = B::CONFIG;
    type BaseAllocator = B::BaseAllocator;

    #[inline(always)]
    #[cfg(feature = "nightly")]
    #[cfg(feature = "panic-on-alloc")]
    fn begin_scope(&self) -> BumpScopeGuard<'_, gca!(Self::CONFIG), Self::BaseAllocator> {
        // SAFETY: it's the same type, the type checker just doesn't know
        unsafe { transmute_to_same_type(B::begin_scope(self)) }
    }

    #[inline(always)]
    #[cfg(feature = "nightly")]
    fn try_begin_scope(&self) -> Result<BumpScopeGuard<'_, gca!(Self::CONFIG), Self::BaseAllocator>, AllocError> {
        // SAFETY: it's the same type, the type checker just doesn't know
        unsafe { transmute_to_same_type(B::try_begin_scope(self)) }
    }

    #[inline(always)]
    fn allocated(&self) -> usize {
        B::allocated(self)
    }

    #[inline(always)]
    #[cfg(feature = "nightly")]
    fn stats(&self) -> Stats<'_, gca!(Self::CONFIG)> {
        // SAFETY: it's the same type, the type checker just doesn't know
        unsafe { transmute_to_same_type(B::stats(self)) }
    }

    #[inline(always)]
    fn is_claimed(&self) -> bool {
        B::is_claimed(self)
    }

    #[inline(always)]
    fn allocator(&self) -> &Self::BaseAllocator {
        B::allocator(self)
    }

    #[inline(always)]
    #[cfg(feature = "panic-on-alloc")]
    fn reserve(&self, additional: usize) {
        B::reserve(self, additional);
    }

    #[inline(always)]
    fn try_reserve(&self, additional: usize) -> Result<(), AllocError> {
        B::try_reserve(self, additional)
    }

    #[inline(always)]
    fn checkpoint(&self) -> Checkpoint {
        B::checkpoint(self)
    }

    #[inline(always)]
    unsafe fn reset_to(&self, checkpoint: Checkpoint) {
        unsafe { B::reset_to(self, checkpoint) };
    }
}

macro_rules! impl_inherent {
    ($impl:item) => {
        /// <br />
        ///
        /// # Methods from [`BumpAllocator`]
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
        doc::no_doctest::doc_begin_scope! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "panic-on-alloc")]
            pub fn begin_scope(&self) -> BumpScopeGuard<'_, $C, $A> {
                // SAFETY: it's the same type, the type checker just doesn't know
                unsafe { transmute_to_same_type(panic_on_err(self.raw().begin_scope::<!>())) }
            }
        }

        doc::no_doctest::doc_begin_scope! {
            errors_on_alloc

            #[inline(always)]
            pub fn try_begin_scope(&self) -> Result<BumpScopeGuard<'_, $C, $A>, AllocError> {
                // SAFETY: it's the same type, the type checker just doesn't know
                unsafe { transmute_to_same_type(self.raw().begin_scope::<AllocError>()) }
            }
        }

        doc::no_doctest::doc_alloc! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc<T>(&self, value: T) -> BumpAllocation<T, &Self> {
                <Self as BumpAllocator>::alloc(self, value)
            }
        }

        doc::no_doctest::doc_alloc! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc<T>(&self, value: T) -> Result<BumpAllocation<T, &Self>, AllocError> {
                <Self as BumpAllocator>::try_alloc(self, value)
            }
        }

        doc::no_doctest::doc_alloc_with! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc_with<T>(&self, f: impl FnOnce() -> T) -> BumpAllocation<T, &Self> {
                <Self as BumpAllocator>::alloc_with(self, f)
            }
        }

        doc::no_doctest::doc_alloc_with! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_with<T>(&self, f: impl FnOnce() -> T) -> Result<BumpAllocation<T, &Self>, AllocError> {
                <Self as BumpAllocator>::try_alloc_with(self, f)
            }
        }

        doc::no_doctest::doc_alloc_default! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc_default<T>(&self) -> BumpAllocation<T, &Self>
            where
                T: Default
            {
                <Self as BumpAllocator>::alloc_default(self)
            }
        }

        doc::no_doctest::doc_alloc_default! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_default<T>(&self) -> Result<BumpAllocation<T, &Self>, AllocError>
            where
                T: Default
            {
                <Self as BumpAllocator>::try_alloc_default(self)
            }
        }

        doc::no_doctest::doc_alloc_clone! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "nightly")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc_clone<T>(&self, value: &T) -> BumpAllocation<T, &Self>
            where
                T: CloneToUninit + ?Sized,
            {
                <Self as BumpAllocator>::alloc_clone(self, value)
            }
        }

        doc::no_doctest::doc_alloc_clone! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "nightly")]
            pub fn try_alloc_clone<T>(&self, value: &T) -> Result<BumpAllocation<T, &Self>, AllocError>
            where
                T: CloneToUninit + ?Sized,
            {
                <Self as BumpAllocator>::try_alloc_clone(self, value)
            }
        }

        doc::no_doctest::doc_alloc_uninit! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc_uninit<T>(&self) -> BumpAllocation<MaybeUninit<T>, &Self> {
                <Self as BumpAllocator>::alloc_uninit(self)
            }
        }

        doc::no_doctest::doc_alloc_uninit! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_uninit<T>(&self) -> Result<BumpAllocation<MaybeUninit<T>, &Self>, AllocError> {
                <Self as BumpAllocator>::try_alloc_uninit(self)
            }
        }

        doc::no_doctest::doc_alloc_slice_move! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc_slice_move<T>(&self, slice: impl OwnedSlice<Item = T>) -> BumpAllocation<[T], &Self> {
                <Self as BumpAllocator>::alloc_slice_move(self, slice)
            }
        }

        doc::no_doctest::doc_alloc_slice_move! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_slice_move<T>(&self, slice: impl OwnedSlice<Item = T>) -> Result<BumpAllocation<[T], &Self>, AllocError> {
                <Self as BumpAllocator>::try_alloc_slice_move(self, slice)
            }
        }

        doc::no_doctest::doc_alloc_slice_copy! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc_slice_copy<T>(&self, slice: &[T]) -> BumpAllocation<[T], &Self>
            where
                T: Copy
            {
                <Self as BumpAllocator>::alloc_slice_copy(self, slice)
            }
        }

        doc::no_doctest::doc_alloc_slice_copy! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_slice_copy<T>(&self, slice: &[T]) -> Result<BumpAllocation<[T], &Self>, AllocError>
            where
                T: Copy
            {
                <Self as BumpAllocator>::try_alloc_slice_copy(self, slice)
            }
        }

        doc::no_doctest::doc_alloc_slice_clone! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc_slice_clone<T>(&self, slice: &[T]) -> BumpAllocation<[T], &Self>
            where
                T: Clone
            {
                <Self as BumpAllocator>::alloc_slice_clone(self, slice)
            }
        }

        doc::no_doctest::doc_alloc_slice_clone! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_slice_clone<T>(&self, slice: &[T]) -> Result<BumpAllocation<[T], &Self>, AllocError>
            where
                T: Clone
            {
                <Self as BumpAllocator>::try_alloc_slice_clone(self, slice)
            }
        }

        doc::no_doctest::doc_alloc_slice_fill! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc_slice_fill<T>(&self, len: usize, value: T) -> BumpAllocation<[T], &Self>
            where
                T: Clone
            {
                <Self as BumpAllocator>::alloc_slice_fill(self, len, value)
            }
        }

        doc::no_doctest::doc_alloc_slice_fill! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_slice_fill<T>(&self, len: usize, value: T) -> Result<BumpAllocation<[T], &Self>, AllocError>
            where
                T: Clone
            {
                <Self as BumpAllocator>::try_alloc_slice_fill(self, len, value)
            }
        }

        doc::no_doctest::doc_alloc_slice_fill_with! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc_slice_fill_with<T>(&self, len: usize, f: impl FnMut() -> T) -> BumpAllocation<[T], &Self> {
                <Self as BumpAllocator>::alloc_slice_fill_with(self, len, f)
            }
        }

        doc::no_doctest::doc_alloc_slice_fill_with! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_slice_fill_with<T>(&self, len: usize, f: impl FnMut() -> T) -> Result<BumpAllocation<[T], &Self>, AllocError> {
                <Self as BumpAllocator>::try_alloc_slice_fill_with(self, len, f)
            }
        }

        doc::no_doctest::doc_alloc_uninit_slice! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc_uninit_slice<T>(&self, len: usize) -> BumpAllocation<[MaybeUninit<T>], &Self> {
                <Self as BumpAllocator>::alloc_uninit_slice(self, len)
            }
        }

        doc::no_doctest::doc_alloc_uninit_slice! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_uninit_slice<T>(&self, len: usize) -> Result<BumpAllocation<[MaybeUninit<T>], &Self>, AllocError> {
                <Self as BumpAllocator>::try_alloc_uninit_slice(self, len)
            }
        }

        doc::no_doctest::doc_alloc_uninit_slice_for! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc_uninit_slice_for<T, U>(&self, slice: &[U]) -> BumpAllocation<[MaybeUninit<T>], &Self> {
                <Self as BumpAllocator>::alloc_uninit_slice_for(self, slice)
            }
        }

        doc::no_doctest::doc_alloc_uninit_slice_for! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_uninit_slice_for<T, U>(&self, slice: &[U]) -> Result<BumpAllocation<[MaybeUninit<T>], &Self>, AllocError> {
                <Self as BumpAllocator>::try_alloc_uninit_slice_for(self, slice)
            }
        }

        doc::no_doctest::doc_alloc_str! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc_str(&self, src: &str) -> BumpAllocation<str, &Self> {
                <Self as BumpAllocator>::alloc_str(self, src)
            }
        }

        doc::no_doctest::doc_alloc_str! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_str(&self, src: &str) -> Result<BumpAllocation<str, &Self>, AllocError> {
                <Self as BumpAllocator>::try_alloc_str(self, src)
            }
        }

        doc::no_doctest::doc_alloc_fmt! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc_fmt(&self, args: fmt::Arguments) -> BumpAllocation<str, &Self> {
                <Self as BumpAllocator>::alloc_fmt(self, args)
            }
        }

        doc::no_doctest::doc_alloc_fmt! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_fmt(&self, args: fmt::Arguments) -> Result<BumpAllocation<str, &Self>, AllocError> {
                <Self as BumpAllocator>::try_alloc_fmt(self, args)
            }
        }

        doc::no_doctest::doc_alloc_cstr! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc_cstr(&self, src: &CStr) -> IntoRef<CStr, &Self> {
                <Self as BumpAllocator>::alloc_cstr(self, src)
            }
        }

        doc::no_doctest::doc_alloc_cstr! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_cstr(&self, src: &CStr) -> Result<IntoRef<CStr, &Self>, AllocError> {
                <Self as BumpAllocator>::try_alloc_cstr(self, src)
            }
        }

        doc::no_doctest::doc_alloc_cstr_from_str! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc_cstr_from_str(&self, src: &str) -> IntoRef<CStr, &Self> {
                <Self as BumpAllocator>::alloc_cstr_from_str(self, src)
            }
        }

        doc::no_doctest::doc_alloc_cstr_from_str! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_cstr_from_str(&self, src: &str) -> Result<IntoRef<CStr, &Self>, AllocError> {
                <Self as BumpAllocator>::try_alloc_cstr_from_str(self, src)
            }
        }

        doc::no_doctest::doc_alloc_cstr_fmt! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc_cstr_fmt(&self, args: fmt::Arguments) -> IntoRef<CStr, &Self> {
                <Self as BumpAllocator>::alloc_cstr_fmt(self, args)
            }
        }

        doc::no_doctest::doc_alloc_cstr_fmt! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_cstr_fmt(&self, args: fmt::Arguments) -> Result<IntoRef<CStr, &Self>, AllocError> {
                <Self as BumpAllocator>::try_alloc_cstr_fmt(self, args)
            }
        }

        doc::no_doctest::doc_alloc_iter! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc_iter<T>(&self, iter: impl IntoIterator<Item = T>) -> BumpAllocation<[T], &Self> {
                <Self as BumpAllocator>::alloc_iter(self, iter)
            }
        }

        doc::no_doctest::doc_alloc_iter! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_iter<T>(&self, iter: impl IntoIterator<Item = T>) -> Result<BumpAllocation<[T], &Self>, AllocError> {
                <Self as BumpAllocator>::try_alloc_iter(self, iter)
            }
        }

        doc::no_doctest::doc_alloc_iter_exact! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc_iter_exact<T, I>(&self, iter: impl IntoIterator<Item = T, IntoIter = I>) -> BumpAllocation<[T], &Self>
            where
                I: ExactSizeIterator<Item = T>,
            {
                <Self as BumpAllocator>::alloc_iter_exact(self, iter)
            }
        }

        doc::no_doctest::doc_alloc_iter_exact! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_iter_exact<T, I>(&self, iter: impl IntoIterator<Item = T, IntoIter = I>) -> Result<BumpAllocation<[T], &Self>, AllocError>
            where
                I: ExactSizeIterator<Item = T>,
            {
                <Self as BumpAllocator>::try_alloc_iter_exact(self, iter)
            }
        }

        doc::no_doctest::doc_alloc_try_with! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc_try_with<T, E>(&self, f: impl FnOnce() -> Result<T, E>) -> Result<BumpAllocation<T, &Self>, E> {
                <Self as BumpAllocator>::alloc_try_with(self, f)
            }
        }

        doc::no_doctest::doc_alloc_try_with! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_try_with<T, E>(&self, f: impl FnOnce() -> Result<T, E>) -> Result<Result<BumpAllocation<T, &Self>, E>, AllocError> {
                <Self as BumpAllocator>::try_alloc_try_with(self, f)
            }
        }

        doc::no_doctest::doc_allocated! {
            #[inline(always)]
            pub fn allocated(&self) -> usize {
                self.raw().allocated()
            }
        }

        doc::no_doctest::doc_stats! {
            #[inline(always)]
            pub fn stats(&self) -> Stats<'_, $C> {
                self.raw().stats()
            }
        }

        doc::no_doctest::doc_is_claimed! {
            #[inline(always)]
            pub fn is_claimed(&self) -> bool {
                self.raw().is_claimed()
            }
        }

        doc::no_doctest::doc_allocator! {
            #[must_use]
            #[inline(always)]
            pub fn allocator(&self) -> &$A {
                self.raw().allocator()
            }
        }

        doc::no_doctest::doc_reserve! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "panic-on-alloc")]
            pub fn reserve(&self, additional: usize) {
                panic_on_err(self.raw().reserve::<!>(additional))
            }
        }

        doc::no_doctest::doc_reserve! {
            errors_on_alloc

            #[inline(always)]
            pub fn try_reserve(&self, additional: usize) -> Result<(), AllocError> {
                self.raw().reserve::<AllocError>(additional)
            }
        }

        doc::no_doctest::doc_checkpoint! {
            #[must_use]
            #[inline(always)]
            pub fn checkpoint(&self) -> Checkpoint {
                self.raw().checkpoint()
            }
        }

        doc::no_doctest::doc_reset_to! {
            #[inline(always)]
            pub unsafe fn reset_to(&self, checkpoint: Checkpoint) {
                unsafe { self.raw().reset_to(checkpoint) };
            }
        }
    };
}

macro_rules! impl_items {
    ($C:ident, $A:ident) => {
        const CONFIG: BumpConfig = $C;
        type BaseAllocator = $A;

        #[inline(always)]
        #[cfg(feature = "nightly")]
        #[cfg(feature = "panic-on-alloc")]
        fn begin_scope(&self) -> BumpScopeGuard<'_, core::gca!(<Self as BumpAllocator>::CONFIG), $A> {
            // SAFETY: it's the same type, the type checker just doesn't know
            unsafe { $crate::util::transmute_to_same_type(self.begin_scope()) }
        }

        #[inline(always)]
        #[cfg(feature = "nightly")]
        fn try_begin_scope(
            &self,
        ) -> Result<BumpScopeGuard<'_, core::gca!(<Self as BumpAllocator>::CONFIG), $A>, AllocError> {
            // SAFETY: it's the same type, the type checker just doesn't know
            unsafe { $crate::util::transmute_to_same_type(self.try_begin_scope()) }
        }

        #[inline(always)]
        fn allocated(&self) -> usize {
            self.allocated()
        }

        #[inline(always)]
        #[cfg(feature = "nightly")]
        fn stats(&self) -> $crate::stats::Stats<'_, core::gca!(<Self as BumpAllocator>::CONFIG)> {
            // SAFETY: it's the same type, the type checker just doesn't know
            unsafe { $crate::util::transmute_to_same_type(self.stats()) }
        }

        #[inline(always)]
        fn is_claimed(&self) -> bool {
            self.is_claimed()
        }

        #[inline(always)]
        fn allocator(&self) -> &A {
            self.allocator()
        }

        #[inline(always)]
        #[cfg(feature = "panic-on-alloc")]
        fn reserve(&self, additional: usize) {
            self.reserve(additional)
        }

        #[inline(always)]
        fn try_reserve(&self, additional: usize) -> Result<(), core::alloc::AllocError> {
            self.try_reserve(additional)
        }

        #[inline(always)]
        fn checkpoint(&self) -> crate::Checkpoint {
            self.checkpoint()
        }

        #[inline(always)]
        unsafe fn reset_to(&self, checkpoint: crate::Checkpoint) {
            unsafe { self.reset_to(checkpoint) };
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

        unsafe impl<const C: BumpConfig, A: Allocator> BumpAllocator for $ty {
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
