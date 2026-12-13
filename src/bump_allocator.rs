use core::{
    alloc::{AllocError, Allocator, Layout},
    ptr::NonNull,
};

#[cfg(feature = "alloc")]
use core::{ffi::CStr, fmt, mem::MaybeUninit, ptr};

#[cfg(feature = "nightly")]
use core::gca;

#[cfg(all(feature = "alloc", feature = "nightly"))]
use core::clone::CloneToUninit;

#[cfg(feature = "alloc")]
use alloc::boxed::Box;

use crate::{
    Bump, BumpClaimGuard, BumpScope, BumpScopeGuard, Checkpoint, ErrorMode, Unmanaged, config::BumpConfig, raw_bump::RawBump,
};

#[cfg(feature = "alloc")]
use crate::{
    BumpAllocation,
    bump_allocation::IntoRef,
    containers::{BumpString, BumpVec},
    extra::{
        OwnedSlice, TakeOwnedSlice, box_from_utf8_unchecked, box_init, box_replace_allocator_unchecked,
        box_uninit_zst_slice_in, boxed_slice_init_clone, boxed_slice_init_fill, boxed_slice_init_fill_with,
        imp_vec_into_boxed_slice_without_shrink, vec_from_uninit_boxed_slice,
    },
    util::{SizedTypeProperties, ptr_result},
};

#[cfg(all(feature = "alloc", feature = "panic-on-alloc"))]
use crate::error_mode::panic_on_alloc;

#[cfg(feature = "std")]
use crate::BumpPoolGuard;

#[cfg(feature = "nightly")]
use crate::{stats::Stats, util::transmute_to_same_type};

#[allow(unused_imports)]
#[cfg(feature = "alloc")]
use crate::extra;

pub(crate) trait Sealed: Sized {}

impl<T: Sealed> Sealed for &T {}
impl<T: Sealed> Sealed for &mut T {}
impl<const C: BumpConfig, A: Allocator> Sealed for RawBump<C, A> {}
impl<const C: BumpConfig, A: Allocator> Sealed for Bump<C, A> {}
impl<const C: BumpConfig, A> Sealed for BumpScope<'_, C, A> {}
impl<const C: BumpConfig, A: Allocator> Sealed for BumpScopeGuard<'_, C, A> {}
impl<const C: BumpConfig, A: Allocator> Sealed for BumpClaimGuard<'_, '_, C, A> {}
#[cfg(feature = "std")]
impl<const C: BumpConfig, A: Allocator> Sealed for BumpPoolGuard<'_, C, A> {}

#[cfg(feature = "alloc")]
macro_rules! config {
    ($name:ident) => {
        const { crate::config::read::$name(<Self as BumpAllocator>::CONFIG) }
    };
}

/// A bump allocator.
///
/// Provides methods for [`Bump`] and [`BumpScope`].
/// All methods that allocate, have a `try_`-prefixed version that returns a `Result` instead of panicking.
///
/// #### Allocate ...
/// - sized values: [`alloc`], [`alloc_with`], [`alloc_default`], [`alloc_zeroed`]
/// - strings: [`alloc_str`], <code>([mut_](MutBumpAllocator::mut_alloc_fmt))[alloc_fmt](BumpAllocator::alloc_fmt)</code>
/// - c strings: [`alloc_cstr`], [`alloc_cstr_from_str`], <code>([mut_](MutBumpAllocator::mut_alloc_cstr_fmt))[alloc_cstr_fmt](BumpAllocator::alloc_cstr_fmt)</code>
/// - slices: <code>alloc_slice_{[copy](BumpAllocator::alloc_slice_copy), [clone](BumpAllocator::alloc_slice_clone), [move](BumpAllocator::alloc_slice_move), [fill](BumpAllocator::alloc_slice_fill), [fill_with](BumpAllocator::alloc_slice_fill_with)}</code>, [`alloc_zeroed_slice`]
/// - slices from an iterator: [`alloc_iter`], [`alloc_iter_exact`], [`mut_alloc_iter`]
/// - uninitialized values: [`alloc_uninit`], [`alloc_uninit_slice`], [`alloc_uninit_slice_for`]
///   which can then be initialized by the `init*` methods of [`extra`](crate::extra).
/// - results: [`alloc_try_with`], [`mut_alloc_try_with`]
/// - via clone *(nightly only)*: [`alloc_clone`]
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
/// [`mut_alloc_iter`]: MutBumpAllocator::mut_alloc_iter
///
/// [`alloc_uninit`]: BumpAllocator::alloc_uninit
/// [`alloc_uninit_slice`]: BumpAllocator::alloc_uninit_slice
/// [`alloc_uninit_slice_for`]: BumpAllocator::alloc_uninit_slice_for
///
/// [`alloc_try_with`]: BumpAllocator::alloc_try_with
/// [`mut_alloc_try_with`]: MutBumpAllocator::mut_alloc_try_with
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
pub unsafe trait BumpAllocator: Allocator + BumpAllocatorOrUnmanaged + Sealed {
    /// The bump allocator configuration value.
    const CONFIG: BumpConfig;

    /// The allocator used to allocate chunks.
    type BaseAllocator: Allocator;

    real_doc::doc_begin_scope! {
        panics_on_alloc

        #[cfg(feature = "nightly")]
        #[cfg(feature = "panic-on-alloc")]
        fn begin_scope(&self) -> BumpScopeGuard<'_, gca!(Self::CONFIG), Self::BaseAllocator>;
    }

    real_doc::doc_begin_scope! {
        errors_on_alloc

        #[cfg(feature = "nightly")]
        fn try_begin_scope(&self) -> Result<BumpScopeGuard<'_, gca!(Self::CONFIG), Self::BaseAllocator>, AllocError>;
    }

    real_doc::doc_alloc! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc<T>(&self, value: T) -> BumpAllocation<T, &Self> {
            let boxed = panic_on_alloc(self.alloc_box(value));
            BumpAllocation(boxed)
        }
    }

    real_doc::doc_alloc! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_alloc<T>(&self, value: T) -> Result<BumpAllocation<T, &Self>, AllocError> {
            let boxed = self.alloc_box(value)?;
            Ok(BumpAllocation(boxed))
        }
    }

    real_doc::doc_alloc_with! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_with<T>(&self, f: impl FnOnce() -> T) -> BumpAllocation<T, &Self> {
            let boxed = panic_on_alloc(self.alloc_box_with(f));
            BumpAllocation(boxed)
        }
    }

    real_doc::doc_alloc_with! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_alloc_with<T>(&self, f: impl FnOnce() -> T) -> Result<BumpAllocation<T, &Self>, AllocError> {
            let boxed = self.alloc_box_with(f)?;
            Ok(BumpAllocation(boxed))
        }
    }

    real_doc::doc_alloc_default! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_default<T>(&self) -> BumpAllocation<T, &Self>
        where
            T: Default
        {
            self.alloc_with(T::default)
        }
    }

    real_doc::doc_alloc_default! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_alloc_default<T>(&self) -> Result<BumpAllocation<T, &Self>, AllocError>
        where
            T: Default
        {
            self.try_alloc_with(T::default)
        }
    }

    real_doc::doc_alloc_clone! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "nightly")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_clone<T>(&self, value: &T) -> BumpAllocation<T, &Self>
        where
            T: CloneToUninit + ?Sized,
        {
            let boxed = panic_on_alloc(self.alloc_box_clone(value));
            BumpAllocation(boxed)
        }
    }

    real_doc::doc_alloc_clone! {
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

    real_doc::doc_alloc_uninit! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_uninit<T>(&self) -> BumpAllocation<MaybeUninit<T>, &Self> {
            let boxed = panic_on_alloc(self.alloc_box_uninit());
            BumpAllocation(boxed)
        }
    }

    real_doc::doc_alloc_uninit! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_alloc_uninit<T>(&self) -> Result<BumpAllocation<MaybeUninit<T>, &Self>, AllocError> {
            let boxed = self.alloc_box_uninit()?;
            Ok(BumpAllocation(boxed))
        }
    }

    real_doc::doc_alloc_slice_move! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_slice_move<T>(&self, slice: impl OwnedSlice<Item = T>) -> BumpAllocation<[T], &Self> {
            let boxed = panic_on_alloc(self.alloc_box_slice_move(slice));
            BumpAllocation(boxed)
        }
    }

    real_doc::doc_alloc_slice_move! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_alloc_slice_move<T>(&self, slice: impl OwnedSlice<Item = T>) -> Result<BumpAllocation<[T], &Self>, AllocError> {
            let boxed = self.alloc_box_slice_move(slice)?;
            Ok(BumpAllocation(boxed))
        }
    }

    real_doc::doc_alloc_slice_copy! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_slice_copy<T>(&self, slice: &[T]) -> BumpAllocation<[T], &Self>
        where
            T: Copy
        {
            let boxed = panic_on_alloc(self.alloc_box_slice_copy(slice));
            BumpAllocation(boxed)
        }
    }

    real_doc::doc_alloc_slice_copy! {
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

    real_doc::doc_alloc_slice_clone! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_slice_clone<T>(&self, slice: &[T]) -> BumpAllocation<[T], &Self>
        where
            T: Clone
        {
            let boxed = panic_on_alloc(self.alloc_box_slice_clone(slice));
            BumpAllocation(boxed)
        }
    }

    real_doc::doc_alloc_slice_clone! {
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

    real_doc::doc_alloc_slice_fill! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_slice_fill<T>(&self, len: usize, value: T) -> BumpAllocation<[T], &Self>
        where
            T: Clone
        {
            let boxed = panic_on_alloc(self.alloc_box_slice_fill(len, value));
            BumpAllocation(boxed)
        }
    }

    real_doc::doc_alloc_slice_fill! {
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

    real_doc::doc_alloc_slice_fill_with! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_slice_fill_with<T>(&self, len: usize, f: impl FnMut() -> T) -> BumpAllocation<[T], &Self> {
            let boxed = panic_on_alloc(self.alloc_box_slice_fill_with(len, f));
            BumpAllocation(boxed)
        }
    }

    real_doc::doc_alloc_slice_fill_with! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_alloc_slice_fill_with<T>(&self, len: usize, f: impl FnMut() -> T) -> Result<BumpAllocation<[T], &Self>, AllocError> {
            let boxed = self.alloc_box_slice_fill_with(len, f)?;
            Ok(BumpAllocation(boxed))
        }
    }

    real_doc::doc_alloc_uninit_slice! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_uninit_slice<T>(&self, len: usize) -> BumpAllocation<[MaybeUninit<T>], &Self> {
            let boxed = panic_on_alloc(self.alloc_box_uninit_slice(len));
            BumpAllocation(boxed)
        }
    }

    real_doc::doc_alloc_uninit_slice! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_alloc_uninit_slice<T>(&self, len: usize) -> Result<BumpAllocation<[MaybeUninit<T>], &Self>, AllocError> {
            let boxed = self.alloc_box_uninit_slice(len)?;
            Ok(BumpAllocation(boxed))
        }
    }

    real_doc::doc_alloc_uninit_slice_for! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_uninit_slice_for<T, U>(&self, slice: &[U]) -> BumpAllocation<[MaybeUninit<T>], &Self> {
            let boxed = panic_on_alloc(self.alloc_box_uninit_slice_for(slice));
            BumpAllocation(boxed)
        }
    }

    real_doc::doc_alloc_uninit_slice_for! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_alloc_uninit_slice_for<T, U>(&self, slice: &[U]) -> Result<BumpAllocation<[MaybeUninit<T>], &Self>, AllocError> {
            let boxed = self.alloc_box_uninit_slice_for(slice)?;
            Ok(BumpAllocation(boxed))
        }
    }

    real_doc::doc_alloc_str! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_str(&self, src: &str) -> BumpAllocation<str, &Self> {
            let boxed = panic_on_alloc(self.alloc_box_str(src));
            BumpAllocation(boxed)
        }
    }

    real_doc::doc_alloc_str! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_alloc_str(&self, src: &str) -> Result<BumpAllocation<str, &Self>, AllocError> {
            let boxed = self.alloc_box_str(src)?;
            Ok(BumpAllocation(boxed))
        }
    }

    real_doc::doc_alloc_fmt! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_fmt(&self, args: fmt::Arguments) -> BumpAllocation<str, &Self> {
            let boxed = panic_on_alloc(self.alloc_box_fmt(args));
            BumpAllocation(boxed)
        }
    }

    real_doc::doc_alloc_fmt! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_alloc_fmt(&self, args: fmt::Arguments) -> Result<BumpAllocation<str, &Self>, AllocError> {
            let boxed = self.alloc_box_fmt(args)?;
            Ok(BumpAllocation(boxed))
        }
    }

    real_doc::doc_alloc_cstr! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_cstr(&self, src: &CStr) -> IntoRef<CStr, &Self> {
            panic_on_alloc(self.alloc_box_cstr(src))
        }
    }

    real_doc::doc_alloc_cstr! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_alloc_cstr(&self, src: &CStr) -> Result<IntoRef<CStr, &Self>, AllocError> {
            self.alloc_box_cstr(src)
        }
    }

    real_doc::doc_alloc_cstr_from_str! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_cstr_from_str(&self, src: &str) -> IntoRef<CStr, &Self> {
            panic_on_alloc(self.alloc_box_cstr_from_str(src))
        }
    }

    real_doc::doc_alloc_cstr_from_str! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_alloc_cstr_from_str(&self, src: &str) -> Result<IntoRef<CStr, &Self>, AllocError> {
            self.alloc_box_cstr_from_str(src)
        }
    }

    real_doc::doc_alloc_cstr_fmt! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_cstr_fmt(&self, args: fmt::Arguments) -> IntoRef<CStr, &Self> {
            panic_on_alloc(self.alloc_box_cstr_fmt(args))
        }
    }

    real_doc::doc_alloc_cstr_fmt! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_alloc_cstr_fmt(&self, args: fmt::Arguments) -> Result<IntoRef<CStr, &Self>, AllocError> {
            self.alloc_box_cstr_fmt(args)
        }
    }

    real_doc::doc_alloc_iter! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_iter<T>(&self, iter: impl IntoIterator<Item = T>) -> BumpAllocation<[T], &Self> {
            let boxed = panic_on_alloc(self.alloc_box_iter(iter));
            BumpAllocation(boxed)
        }
    }

    real_doc::doc_alloc_iter! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_alloc_iter<T>(&self, iter: impl IntoIterator<Item = T>) -> Result<BumpAllocation<[T], &Self>, AllocError> {
            let boxed = self.alloc_box_iter(iter)?;
            Ok(BumpAllocation(boxed))
        }
    }

    real_doc::doc_alloc_iter_exact! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_iter_exact<T, I>(&self, iter: impl IntoIterator<Item = T, IntoIter = I>) -> BumpAllocation<[T], &Self>
        where
            I: ExactSizeIterator<Item = T>,
        {
            let boxed = panic_on_alloc(self.alloc_box_iter_exact(iter));
            BumpAllocation(boxed)
        }
    }

    real_doc::doc_alloc_iter_exact! {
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

    real_doc::doc_alloc_try_with! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn alloc_try_with<T, E>(&self, f: impl FnOnce() -> Result<T, E>) -> Result<BumpAllocation<T, &Self>, E> {
            match panic_on_alloc(self.alloc_box_try_with(f)) {
                Ok(boxed) => Ok(BumpAllocation(boxed)),
                Err(err) => Err(err),
            }
        }
    }

    real_doc::doc_alloc_try_with! {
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

    /// TODO
    #[expect(clippy::missing_errors_doc)]
    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box<E: ErrorMode, T>(&self, value: T) -> Result<Box<T, &Self>, E> {
        Ok(box_init(self.alloc_box_uninit()?, value))
    }

    /// TODO
    #[expect(clippy::missing_errors_doc)]
    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_with<E: ErrorMode, T>(&self, f: impl FnOnce() -> T) -> Result<Box<T, &Self>, E> {
        Ok(box_init(self.alloc_box_uninit()?, f()))
    }

    /// TODO
    #[expect(clippy::missing_errors_doc)]
    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_default<E: ErrorMode, T: Default>(&self) -> Result<Box<T, &Self>, E> {
        self.alloc_box_with(T::default)
    }

    /// TODO
    #[expect(clippy::missing_errors_doc)]
    #[inline(always)]
    #[cfg(feature = "alloc")]
    #[cfg(feature = "nightly")]
    fn alloc_box_clone<E: ErrorMode, T: CloneToUninit + ?Sized>(&self, value: &T) -> Result<Box<T, &Self>, E> {
        let data = self.raw_alloc(Layout::for_value(value))?;
        let metadata = ptr::metadata(value);

        unsafe {
            value.clone_to_uninit(data.as_ptr());
            let ptr = ptr::from_raw_parts_mut(data.as_ptr(), metadata);
            Ok(Box::from_raw_in(ptr, self))
        }
    }

    /// TODO
    #[expect(clippy::missing_errors_doc)]
    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_uninit<E: ErrorMode, T>(&self) -> Result<Box<T, &Self>, E> {
        if T::IS_ZST {
            return unsafe { Ok(Box::from_raw_in(ptr::dangling_mut(), self)) };
        }

        let ptr = self.raw_alloc_sized()?.as_ptr();
        unsafe { Ok(Box::from_raw_in(ptr, self)) }
    }

    /// TODO
    #[expect(clippy::missing_errors_doc)]
    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_slice_move<E: ErrorMode, T>(&self, slice: impl OwnedSlice<Item = T>) -> Result<Box<[T], &Self>, E> {
        unsafe {
            let mut owned_slice = slice.into_take_owned_slice();
            let owned_slice_ref = owned_slice.owned_slice_ref();

            let len = owned_slice_ref.len();
            let src = owned_slice_ref.as_ptr();
            let dst = self.raw_alloc(Layout::for_value(owned_slice_ref))?.as_ptr().cast();
            ptr::copy_nonoverlapping(src, dst, len);

            owned_slice.take_owned_slice();
            Ok(Box::from_raw_in(ptr::slice_from_raw_parts_mut(dst, len), self))
        }
    }

    /// TODO
    #[expect(clippy::missing_errors_doc)]
    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_slice_copy<E: ErrorMode, T: Copy>(&self, slice: &[T]) -> Result<Box<[T], &Self>, E> {
        if T::IS_ZST {
            return Ok(boxed_slice_init_clone(box_uninit_zst_slice_in(slice.len(), self), slice));
        }

        let len = slice.len();
        let src = slice.as_ptr();
        let dst = self.raw_alloc_slice_for(slice)?.as_ptr();

        unsafe {
            core::ptr::copy_nonoverlapping(src, dst, len);
            Ok(Box::from_raw_in(ptr::slice_from_raw_parts_mut(dst, len), self))
        }
    }

    /// TODO
    #[expect(clippy::missing_errors_doc)]
    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_slice_clone<E: ErrorMode, T: Clone>(&self, slice: &[T]) -> Result<Box<[T], &Self>, E> {
        Ok(boxed_slice_init_clone(self.alloc_box_uninit_slice_for(slice)?, slice))
    }

    /// TODO
    #[expect(clippy::missing_errors_doc)]
    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_slice_fill<E: ErrorMode, T: Clone>(&self, len: usize, value: T) -> Result<Box<[T], &Self>, E> {
        Ok(boxed_slice_init_fill(self.alloc_box_uninit_slice(len)?, value))
    }

    /// TODO
    #[expect(clippy::missing_errors_doc)]
    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_slice_fill_with<E: ErrorMode, T>(&self, len: usize, f: impl FnMut() -> T) -> Result<Box<[T], &Self>, E> {
        Ok(boxed_slice_init_fill_with(self.alloc_box_uninit_slice(len)?, f))
    }

    /// TODO
    #[expect(clippy::missing_errors_doc)]
    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_uninit_slice<E: ErrorMode, T>(&self, len: usize) -> Result<Box<[MaybeUninit<T>], &Self>, E> {
        if T::IS_ZST {
            return Ok(box_uninit_zst_slice_in(len, self));
        }

        let ptr = self.raw_alloc_slice::<E, MaybeUninit<T>>(len)?.as_ptr();

        unsafe {
            let slice_ptr = ptr::slice_from_raw_parts_mut(ptr, len);
            Ok(Box::from_raw_in(slice_ptr, self))
        }
    }

    /// TODO
    #[expect(clippy::missing_errors_doc)]
    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_uninit_slice_for<E: ErrorMode, T, U>(&self, slice: &[U]) -> Result<Box<[MaybeUninit<T>], &Self>, E> {
        if U::LAYOUT != T::LAYOUT {
            return self.alloc_box_uninit_slice(slice.len());
        }

        let ptr = self.raw_alloc_slice_for(slice)?.cast::<MaybeUninit<T>>().as_ptr();

        unsafe {
            let slice_ptr = ptr::slice_from_raw_parts_mut(ptr, slice.len());
            Ok(Box::from_raw_in(slice_ptr, self))
        }
    }

    /// TODO
    #[expect(clippy::missing_errors_doc)]
    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_str<E: ErrorMode>(&self, src: &str) -> Result<Box<str, &Self>, E> {
        let bytes = self.alloc_box_slice_copy(src.as_bytes())?;

        // SAFETY: src is utf8 so this is too
        Ok(unsafe { box_from_utf8_unchecked(bytes) })
    }

    /// TODO
    #[expect(clippy::missing_errors_doc)]
    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_fmt<E: ErrorMode>(&self, args: fmt::Arguments) -> Result<Box<str, &Self>, E> {
        if let Some(string) = args.as_str() {
            return self.alloc_box_str(string);
        }

        let mut string = BumpString::<_, E>::new_in(self);
        string.write_fmt(args)?;
        Ok(string.into_str())
    }

    /// TODO
    #[expect(clippy::missing_errors_doc)]
    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_cstr<E: ErrorMode>(&self, src: &CStr) -> Result<IntoRef<CStr, &Self>, E> {
        let (slice, _) = Box::into_raw_with_allocator(self.alloc_box_slice_copy(src.to_bytes_with_nul())?);

        // SAFETY: input is `CStr` so this is too
        let ptr = unsafe { CStr::from_bytes_with_nul_unchecked(&*slice) };

        Ok(unsafe { IntoRef::new(ptr, self) })
    }

    /// TODO
    #[expect(clippy::missing_errors_doc)]
    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_cstr_from_str<E: ErrorMode>(&self, src: &str) -> Result<IntoRef<CStr, &Self>, E> {
        let src = src.as_bytes();

        if let Some(nul) = src.iter().position(|&c| c == b'\0') {
            let bytes_with_nul = unsafe { src.get_unchecked(..nul + 1) };
            let cstr = unsafe { CStr::from_bytes_with_nul_unchecked(bytes_with_nul) };
            self.alloc_box_cstr(cstr)
        } else {
            // `src` contains no null
            let dst = self.raw_alloc_slice::<E, u8>(src.len() + 1)?;

            unsafe {
                core::ptr::copy_nonoverlapping(src.as_ptr(), dst.as_ptr(), src.len());
                dst.as_ptr().add(src.len()).write(0);

                let bytes = core::slice::from_raw_parts(dst.as_ptr(), src.len() + 1);
                let ptr = CStr::from_bytes_with_nul_unchecked(bytes);

                Ok(IntoRef::new(ptr, self))
            }
        }
    }

    /// TODO
    #[expect(clippy::missing_errors_doc)]
    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_cstr_fmt<E: ErrorMode>(&self, args: fmt::Arguments) -> Result<IntoRef<CStr, &Self>, E> {
        if let Some(string) = args.as_str() {
            return self.alloc_box_cstr_from_str(string);
        }

        let mut string = BumpString::<_, E>::new_in(self);
        string.write_fmt(args)?;
        string.into_cstr()
    }

    /// TODO
    #[expect(clippy::missing_errors_doc)]
    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_iter<E: ErrorMode, T>(&self, iter: impl IntoIterator<Item = T>) -> Result<Box<[T], &Self>, E> {
        let mut vec = BumpVec::<T, _, E>::new_in(self);
        vec.extend(iter)?;
        Ok(vec.into_boxed_slice())
    }

    /// TODO
    #[expect(clippy::missing_errors_doc)]
    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_iter_exact<E, T, I>(&self, iter: impl IntoIterator<Item = T, IntoIter = I>) -> Result<Box<[T], &Self>, E>
    where
        E: ErrorMode,
        I: ExactSizeIterator<Item = T>,
    {
        let iter = iter.into_iter();
        let (len, _) = iter.size_hint();
        let uninit = self.alloc_box_uninit_slice(len)?;
        let mut vec = vec_from_uninit_boxed_slice(uninit);
        // This can't fail due to allocation since `.take(len)` ensures the vec doesn't grow.
        vec.extend(iter.into_iter().take(len));
        let init = imp_vec_into_boxed_slice_without_shrink(vec);
        Ok(init)
    }

    /// TODO
    #[expect(clippy::missing_errors_doc)]
    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_try_with<M: ErrorMode, T, E>(
        &self,
        f: impl FnOnce() -> Result<T, E>,
    ) -> Result<Result<Box<T, &Self>, E>, M> {
        if T::IS_ZST {
            return match f() {
                Ok(value) => Ok(Ok(Box::new_in(value, self))),
                Err(error) => Ok(Err(error)),
            };
        }

        let checkpoint_before_alloc = self.checkpoint();
        let uninit = self.alloc_box_uninit::<M, Result<T, E>>()?;
        let ptr = Box::into_raw_with_allocator(uninit).0.cast::<Result<T, E>>();

        // When bumping downwards the chunk's position is the same as `ptr`.
        // Using `ptr` is faster so we use that.
        let pos = if config!(upwards) {
            self.raw_pos().as_ptr()
        } else {
            ptr.cast::<u8>()
        };

        Ok(unsafe {
            ptr.write(f());

            match ptr_result(ptr) {
                Ok(value) => Ok(Box::from_raw_in(value, self)),
                Err(error) => Err({
                    let error = error.read();

                    // If `f` made allocations on this bump allocator we can't shrink the allocation.
                    let can_shrink = pos == self.raw_pos().as_ptr();

                    if can_shrink {
                        self.reset_to(checkpoint_before_alloc);
                    }

                    error
                }),
            }
        })
    }

    real_doc::doc_raw_allocated! {
        fn allocated(&self) -> usize;
    }

    real_doc::doc_raw_allocated! {
        #[cfg(feature = "nightly")]
        fn stats(&self) -> Stats<'_, gca!(Self::CONFIG)>;
    }

    real_doc::doc_is_claimed! {
        fn is_claimed(&self) -> bool;
    }

    real_doc::doc_raw_allocator! {
        #[must_use]
        fn allocator(&self) -> &Self::BaseAllocator;
    }

    real_doc::doc_reserve! {
        panics_on_alloc

        #[cfg(feature = "panic-on-alloc")]
        fn reserve(&self, additional: usize);
    }

    real_doc::doc_reserve! {
        errors_on_alloc

        fn try_reserve(&self, additional: usize) -> Result<(), AllocError>;
    }

    real_doc::doc_checkpoint! {
        #[must_use]
        fn checkpoint(&self) -> Checkpoint;
    }

    real_doc::doc_reset_to! {
        unsafe fn reset_to(&self, checkpoint: Checkpoint);
    }

    real_doc::doc_raw_alloc! {
        fn raw_alloc<E: ErrorMode>(&self, layout: Layout) -> Result<NonNull<u8>, E>;
    }

    real_doc::doc_raw_alloc_sized! {
        fn raw_alloc_sized<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E>;
    }

    real_doc::doc_raw_alloc_slice! {
        fn raw_alloc_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<T>, E>;
    }

    real_doc::doc_raw_alloc_slice_for! {
        fn raw_alloc_slice_for<E: ErrorMode, T>(&self, slice: &[T]) -> Result<NonNull<T>, E>;
    }

    real_doc::doc_raw_prepare_slice! {
        fn raw_prepare_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<[T]>, E>;
    }

    real_doc::doc_raw_commit_slice! {
        unsafe fn raw_commit_slice<T>(&self, ptr: NonNull<T>, len: usize, cap: usize) -> NonNull<[T]>;
    }

    real_doc::doc_raw_shrink_slice! {
        unsafe fn raw_shrink_slice<T>(&self, ptr: NonNull<T>, old_len: usize, new_len: usize) -> Option<NonNull<T>>;
    }

    real_doc::doc_raw_prepare_sized_allocation! {
        fn raw_prepare_sized_allocation<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E>;
    }

    real_doc::doc_raw_pos! {
        fn raw_pos(&self) -> NonNull<u8>;
    }

    real_doc::doc_raw_set_pos! {
        unsafe fn raw_set_pos(&self, addr: usize);
    }
}

/// Provides optimized `alloc` methods that require exclusive access.
#[expect(clippy::missing_safety_doc)]
pub unsafe trait MutBumpAllocator: BumpAllocator {
    real_doc::doc_mut_begin_scope! {
        panics_on_alloc

        #[cfg(feature = "nightly")]
        #[cfg(feature = "panic-on-alloc")]
        fn mut_begin_scope(&mut self) -> BumpScopeGuard<'_, gca!(Self::CONFIG), Self::BaseAllocator>;
    }

    real_doc::doc_mut_begin_scope! {
        errors_on_alloc

        #[cfg(feature = "nightly")]
        fn try_mut_begin_scope(&mut self) -> Result<BumpScopeGuard<'_, gca!(Self::CONFIG), Self::BaseAllocator>, AllocError>;
    }

    real_doc::doc_scope_by_value! {
        panics_on_alloc

        #[cfg(feature = "nightly")]
        #[cfg(feature = "panic-on-alloc")]
        fn scope_by_value(&mut self) -> BumpScope<'_, gca!(Self::CONFIG), Self::BaseAllocator>;
    }

    real_doc::doc_scope_by_value! {
        errors_on_alloc

        #[cfg(feature = "nightly")]
        fn try_scope_by_value(&mut self) -> Result<BumpScope<'_, gca!(Self::CONFIG), Self::BaseAllocator>, AllocError>;
    }

    real_doc::doc_mut_alloc_iter! {
        panics_on_alloc

        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn mut_alloc_iter<T>(&mut self, iter: impl IntoIterator<Item = T>) -> BumpAllocation<[T], &Self>;
    }

    real_doc::doc_mut_alloc_iter! {
        errors_on_alloc

        #[cfg(feature = "alloc")]
        fn try_mut_alloc_iter<T>(&mut self, iter: impl IntoIterator<Item = T>) -> Result<BumpAllocation<[T], &Self>, AllocError>;
    }

    real_doc::doc_mut_alloc_fmt! {
        panics_on_alloc

        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn mut_alloc_fmt(&mut self, args: fmt::Arguments) -> BumpAllocation<str, &Self>;
    }

    real_doc::doc_mut_alloc_fmt! {
        errors_on_alloc

        #[cfg(feature = "alloc")]
        fn try_mut_alloc_fmt(&mut self, args: fmt::Arguments) -> Result<BumpAllocation<str, &Self>, AllocError>;
    }

    real_doc::doc_mut_alloc_cstr_fmt! {
        panics_on_alloc

        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn mut_alloc_cstr_fmt(&mut self, args: fmt::Arguments) -> IntoRef<CStr, &Self>;
    }

    real_doc::doc_mut_alloc_cstr_fmt! {
        errors_on_alloc

        #[cfg(feature = "alloc")]
        fn try_mut_alloc_cstr_fmt(&mut self, args: fmt::Arguments) -> Result<IntoRef<CStr, &Self>, AllocError>;
    }

    real_doc::doc_mut_alloc_try_with! {
        panics_on_alloc

        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn mut_alloc_try_with<T, E>(&mut self, f: impl FnOnce() -> Result<T, E>) -> Result<BumpAllocation<T, &Self>, E>;
    }

    real_doc::doc_mut_alloc_try_with! {
        errors_on_alloc

        #[cfg(feature = "alloc")]
        fn try_mut_alloc_try_with<T, E>(&mut self, f: impl FnOnce() -> Result<T, E>) -> Result<Result<BumpAllocation<T, &Self>, E>, AllocError>;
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
    real_doc::doc_claim! {
        #[cfg(feature = "nightly")]
        fn claim(&self) -> BumpClaimGuard<'_, 'a, gca!(Self::CONFIG), Self::BaseAllocator>;
    }
}

/// <code>[MutBumpAllocator] + [BumpAllocatorScope]<'a></code>.
#[expect(clippy::missing_safety_doc)]
pub unsafe trait MutBumpAllocatorScope<'a>: MutBumpAllocator + BumpAllocatorScope<'a> {}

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

    #[inline(always)]
    fn raw_alloc<E: ErrorMode>(&self, layout: Layout) -> Result<NonNull<u8>, E> {
        B::raw_alloc::<E>(self, layout)
    }

    #[inline(always)]
    fn raw_alloc_sized<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
        B::raw_alloc_sized::<E, T>(self)
    }

    #[inline(always)]
    fn raw_alloc_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<T>, E> {
        B::raw_alloc_slice(self, len)
    }

    #[inline(always)]
    fn raw_alloc_slice_for<E: ErrorMode, T>(&self, slice: &[T]) -> Result<NonNull<T>, E> {
        B::raw_alloc_slice_for(self, slice)
    }

    #[inline(always)]
    fn raw_prepare_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<[T]>, E> {
        B::raw_prepare_slice(self, len)
    }

    #[inline(always)]
    unsafe fn raw_commit_slice<T>(&self, ptr: NonNull<T>, len: usize, cap: usize) -> NonNull<[T]> {
        unsafe { B::raw_commit_slice(self, ptr, len, cap) }
    }

    #[inline(always)]
    unsafe fn raw_shrink_slice<T>(&self, ptr: NonNull<T>, old_len: usize, new_len: usize) -> Option<NonNull<T>> {
        unsafe { B::raw_shrink_slice(self, ptr, old_len, new_len) }
    }

    #[inline(always)]
    fn raw_prepare_sized_allocation<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
        B::raw_prepare_sized_allocation(self)
    }

    #[inline(always)]
    fn raw_pos(&self) -> NonNull<u8> {
        B::raw_pos(self)
    }

    #[inline(always)]
    unsafe fn raw_set_pos(&self, addr: usize) {
        unsafe { B::raw_set_pos(self, addr) };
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

    #[inline(always)]
    fn raw_alloc<E: ErrorMode>(&self, layout: Layout) -> Result<NonNull<u8>, E> {
        B::raw_alloc::<E>(self, layout)
    }

    #[inline(always)]
    fn raw_alloc_sized<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
        B::raw_alloc_sized::<E, T>(self)
    }

    #[inline(always)]
    fn raw_alloc_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<T>, E> {
        B::raw_alloc_slice(self, len)
    }

    #[inline(always)]
    fn raw_alloc_slice_for<E: ErrorMode, T>(&self, slice: &[T]) -> Result<NonNull<T>, E> {
        B::raw_alloc_slice_for(self, slice)
    }

    #[inline(always)]
    fn raw_prepare_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<[T]>, E> {
        B::raw_prepare_slice(self, len)
    }

    #[inline(always)]
    unsafe fn raw_commit_slice<T>(&self, ptr: NonNull<T>, len: usize, cap: usize) -> NonNull<[T]> {
        unsafe { B::raw_commit_slice(self, ptr, len, cap) }
    }

    #[inline(always)]
    unsafe fn raw_shrink_slice<T>(&self, ptr: NonNull<T>, old_len: usize, new_len: usize) -> Option<NonNull<T>> {
        unsafe { B::raw_shrink_slice(self, ptr, old_len, new_len) }
    }

    #[inline(always)]
    fn raw_prepare_sized_allocation<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
        B::raw_prepare_sized_allocation(self)
    }

    #[inline(always)]
    fn raw_pos(&self) -> NonNull<u8> {
        B::raw_pos(self)
    }

    #[inline(always)]
    unsafe fn raw_set_pos(&self, addr: usize) {
        unsafe { B::raw_set_pos(self, addr) };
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

macro_rules! impl_bump_allocator_inherent {
    ($impl:item) => {
        const _: () = {
            use core::{alloc::AllocError, ptr::NonNull};

            #[cfg(feature = "alloc")]
            use core::{ffi::CStr, fmt, mem::MaybeUninit, ptr};

            #[cfg(all(feature = "alloc", feature = "nightly"))]
            use core::clone::CloneToUninit;

            #[cfg(feature = "alloc")]
            use alloc::boxed::Box;

            use crate::{Checkpoint, ErrorMode, bump_allocator::*, stats::Stats, util::transmute_to_same_type};

            #[cfg(feature = "panic-on-alloc")]
            use crate::error_mode::panic_on_alloc;

            #[cfg(feature = "alloc")]
            use crate::{
                BumpAllocation,
                bump_allocation::IntoRef,
                containers::{BumpString, BumpVec},
                extra::{
                    OwnedSlice, TakeOwnedSlice, box_from_utf8_unchecked, box_init, box_uninit_zst_slice_in,
                    boxed_slice_init_clone, boxed_slice_init_fill, boxed_slice_init_fill_with,
                    imp_vec_into_boxed_slice_without_shrink, vec_from_uninit_boxed_slice,
                },
                util::{SizedTypeProperties, ptr_result},
            };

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
    };
}

macro_rules! impl_bump_allocator_inherent_items {
    ($C:ident, $A:ident) => {
        doc::doc_begin_scope! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "panic-on-alloc")]
            pub fn begin_scope(&self) -> BumpScopeGuard<'_, $C, $A> {
                // SAFETY: it's the same type, the type checker just doesn't know
                unsafe { transmute_to_same_type(panic_on_alloc(self.raw().begin_scope::<!>())) }
            }
        }

        doc::doc_begin_scope! {
            errors_on_alloc

            #[inline(always)]
            pub fn try_begin_scope(&self) -> Result<BumpScopeGuard<'_, $C, $A>, AllocError> {
                // SAFETY: it's the same type, the type checker just doesn't know
                unsafe { transmute_to_same_type(self.raw().begin_scope::<AllocError>()) }
            }
        }

        doc::doc_alloc! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc<T>(&self, value: T) -> BumpAllocation<T, &Self> {
                let boxed = panic_on_alloc(self.alloc_box(value));
                BumpAllocation(boxed)
            }
        }

        doc::doc_alloc! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc<T>(&self, value: T) -> Result<BumpAllocation<T, &Self>, AllocError> {
                let boxed = self.alloc_box(value)?;
                Ok(BumpAllocation(boxed))
            }
        }

        doc::doc_alloc_with! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc_with<T>(&self, f: impl FnOnce() -> T) -> BumpAllocation<T, &Self> {
                let boxed = panic_on_alloc(self.alloc_box_with(f));
                BumpAllocation(boxed)
            }
        }

        doc::doc_alloc_with! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_with<T>(&self, f: impl FnOnce() -> T) -> Result<BumpAllocation<T, &Self>, AllocError> {
                let boxed = self.alloc_box_with(f)?;
                Ok(BumpAllocation(boxed))
            }
        }

        doc::doc_alloc_default! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc_default<T>(&self) -> BumpAllocation<T, &Self>
            where
                T: Default
            {
                self.alloc_with(T::default)
            }
        }

        doc::doc_alloc_default! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_default<T>(&self) -> Result<BumpAllocation<T, &Self>, AllocError>
            where
                T: Default
            {
                self.try_alloc_with(T::default)
            }
        }

        doc::doc_alloc_clone! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "nightly")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc_clone<T>(&self, value: &T) -> BumpAllocation<T, &Self>
            where
                T: CloneToUninit + ?Sized,
            {
                let boxed = panic_on_alloc(self.alloc_box_clone(value));
                BumpAllocation(boxed)
            }
        }

        doc::doc_alloc_clone! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "nightly")]
            pub fn try_alloc_clone<T>(&self, value: &T) -> Result<BumpAllocation<T, &Self>, AllocError>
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
            pub fn alloc_uninit<T>(&self) -> BumpAllocation<MaybeUninit<T>, &Self> {
                let boxed = panic_on_alloc(self.alloc_box_uninit());
                BumpAllocation(boxed)
            }
        }

        doc::doc_alloc_uninit! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_uninit<T>(&self) -> Result<BumpAllocation<MaybeUninit<T>, &Self>, AllocError> {
                let boxed = self.alloc_box_uninit()?;
                Ok(BumpAllocation(boxed))
            }
        }

        doc::doc_alloc_slice_move! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc_slice_move<T>(&self, slice: impl OwnedSlice<Item = T>) -> BumpAllocation<[T], &Self> {
                let boxed = panic_on_alloc(self.alloc_box_slice_move(slice));
                BumpAllocation(boxed)
            }
        }

        doc::doc_alloc_slice_move! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_slice_move<T>(&self, slice: impl OwnedSlice<Item = T>) -> Result<BumpAllocation<[T], &Self>, AllocError> {
                let boxed = self.alloc_box_slice_move(slice)?;
                Ok(BumpAllocation(boxed))
            }
        }

        doc::doc_alloc_slice_copy! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc_slice_copy<T>(&self, slice: &[T]) -> BumpAllocation<[T], &Self>
            where
                T: Copy
            {
                let boxed = panic_on_alloc(self.alloc_box_slice_copy(slice));
                BumpAllocation(boxed)
            }
        }

        doc::doc_alloc_slice_copy! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_slice_copy<T>(&self, slice: &[T]) -> Result<BumpAllocation<[T], &Self>, AllocError>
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
            pub fn alloc_slice_clone<T>(&self, slice: &[T]) -> BumpAllocation<[T], &Self>
            where
                T: Clone
            {
                let boxed = panic_on_alloc(self.alloc_box_slice_clone(slice));
                BumpAllocation(boxed)
            }
        }

        doc::doc_alloc_slice_clone! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_slice_clone<T>(&self, slice: &[T]) -> Result<BumpAllocation<[T], &Self>, AllocError>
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
            pub fn alloc_slice_fill<T>(&self, len: usize, value: T) -> BumpAllocation<[T], &Self>
            where
                T: Clone
            {
                let boxed = panic_on_alloc(self.alloc_box_slice_fill(len, value));
                BumpAllocation(boxed)
            }
        }

        doc::doc_alloc_slice_fill! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_slice_fill<T>(&self, len: usize, value: T) -> Result<BumpAllocation<[T], &Self>, AllocError>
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
            pub fn alloc_slice_fill_with<T>(&self, len: usize, f: impl FnMut() -> T) -> BumpAllocation<[T], &Self> {
                let boxed = panic_on_alloc(self.alloc_box_slice_fill_with(len, f));
                BumpAllocation(boxed)
            }
        }

        doc::doc_alloc_slice_fill_with! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_slice_fill_with<T>(&self, len: usize, f: impl FnMut() -> T) -> Result<BumpAllocation<[T], &Self>, AllocError> {
                let boxed = self.alloc_box_slice_fill_with(len, f)?;
                Ok(BumpAllocation(boxed))
            }
        }

        doc::doc_alloc_uninit_slice! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc_uninit_slice<T>(&self, len: usize) -> BumpAllocation<[MaybeUninit<T>], &Self> {
                let boxed = panic_on_alloc(self.alloc_box_uninit_slice(len));
                BumpAllocation(boxed)
            }
        }

        doc::doc_alloc_uninit_slice! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_uninit_slice<T>(&self, len: usize) -> Result<BumpAllocation<[MaybeUninit<T>], &Self>, AllocError> {
                let boxed = self.alloc_box_uninit_slice(len)?;
                Ok(BumpAllocation(boxed))
            }
        }

        doc::doc_alloc_uninit_slice_for! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc_uninit_slice_for<T, U>(&self, slice: &[U]) -> BumpAllocation<[MaybeUninit<T>], &Self> {
                let boxed = panic_on_alloc(self.alloc_box_uninit_slice_for(slice));
                BumpAllocation(boxed)
            }
        }

        doc::doc_alloc_uninit_slice_for! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_uninit_slice_for<T, U>(&self, slice: &[U]) -> Result<BumpAllocation<[MaybeUninit<T>], &Self>, AllocError> {
                let boxed = self.alloc_box_uninit_slice_for(slice)?;
                Ok(BumpAllocation(boxed))
            }
        }

        doc::doc_alloc_str! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc_str(&self, src: &str) -> BumpAllocation<str, &Self> {
                let boxed = panic_on_alloc(self.alloc_box_str(src));
                BumpAllocation(boxed)
            }
        }

        doc::doc_alloc_str! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_str(&self, src: &str) -> Result<BumpAllocation<str, &Self>, AllocError> {
                let boxed = self.alloc_box_str(src)?;
                Ok(BumpAllocation(boxed))
            }
        }

        doc::doc_alloc_fmt! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc_fmt(&self, args: fmt::Arguments) -> BumpAllocation<str, &Self> {
                let boxed = panic_on_alloc(self.alloc_box_fmt(args));
                BumpAllocation(boxed)
            }
        }

        doc::doc_alloc_fmt! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_fmt(&self, args: fmt::Arguments) -> Result<BumpAllocation<str, &Self>, AllocError> {
                let boxed = self.alloc_box_fmt(args)?;
                Ok(BumpAllocation(boxed))
            }
        }

        doc::doc_alloc_cstr! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc_cstr(&self, src: &CStr) -> IntoRef<CStr, &Self> {
                panic_on_alloc(self.alloc_box_cstr(src))
            }
        }

        doc::doc_alloc_cstr! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_cstr(&self, src: &CStr) -> Result<IntoRef<CStr, &Self>, AllocError> {
                self.alloc_box_cstr(src)
            }
        }

        doc::doc_alloc_cstr_from_str! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc_cstr_from_str(&self, src: &str) -> IntoRef<CStr, &Self> {
                panic_on_alloc(self.alloc_box_cstr_from_str(src))
            }
        }

        doc::doc_alloc_cstr_from_str! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_cstr_from_str(&self, src: &str) -> Result<IntoRef<CStr, &Self>, AllocError> {
                self.alloc_box_cstr_from_str(src)
            }
        }

        doc::doc_alloc_cstr_fmt! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc_cstr_fmt(&self, args: fmt::Arguments) -> IntoRef<CStr, &Self> {
                panic_on_alloc(self.alloc_box_cstr_fmt(args))
            }
        }

        doc::doc_alloc_cstr_fmt! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_cstr_fmt(&self, args: fmt::Arguments) -> Result<IntoRef<CStr, &Self>, AllocError> {
                self.alloc_box_cstr_fmt(args)
            }
        }

        doc::doc_alloc_iter! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc_iter<T>(&self, iter: impl IntoIterator<Item = T>) -> BumpAllocation<[T], &Self> {
                let boxed = panic_on_alloc(self.alloc_box_iter(iter));
                BumpAllocation(boxed)
            }
        }

        doc::doc_alloc_iter! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_iter<T>(&self, iter: impl IntoIterator<Item = T>) -> Result<BumpAllocation<[T], &Self>, AllocError> {
                let boxed = self.alloc_box_iter(iter)?;
                Ok(BumpAllocation(boxed))
            }
        }

        doc::doc_alloc_iter_exact! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn alloc_iter_exact<T, I>(&self, iter: impl IntoIterator<Item = T, IntoIter = I>) -> BumpAllocation<[T], &Self>
            where
                I: ExactSizeIterator<Item = T>,
            {
                let boxed = panic_on_alloc(self.alloc_box_iter_exact(iter));
                BumpAllocation(boxed)
            }
        }

        doc::doc_alloc_iter_exact! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_iter_exact<T, I>(&self, iter: impl IntoIterator<Item = T, IntoIter = I>) -> Result<BumpAllocation<[T], &Self>, AllocError>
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
            pub fn alloc_try_with<T, E>(&self, f: impl FnOnce() -> Result<T, E>) -> Result<BumpAllocation<T, &Self>, E> {
                match panic_on_alloc(self.alloc_box_try_with(f)) {
                    Ok(boxed) => Ok(BumpAllocation(boxed)),
                    Err(err) => Err(err),
                }
            }
        }

        doc::doc_alloc_try_with! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_alloc_try_with<T, E>(&self, f: impl FnOnce() -> Result<T, E>) -> Result<Result<BumpAllocation<T, &Self>, E>, AllocError> {
                Ok(match self.alloc_box_try_with(f)? {
                    Ok(boxed) => Ok(BumpAllocation(boxed)),
                    Err(err) => Err(err),
                })
            }
        }

        /// TODO
        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn alloc_box<E: ErrorMode, T>(&self, value: T) -> Result<Box<T, &Self>, E> {
            Ok(box_init(self.alloc_box_uninit()?, value))
        }

        /// TODO
        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn alloc_box_with<E: ErrorMode, T>(&self, f: impl FnOnce() -> T) -> Result<Box<T, &Self>, E> {
            Ok(box_init(self.alloc_box_uninit()?, f()))
        }

        /// TODO
        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "nightly")]
        fn alloc_box_clone<E: ErrorMode, T: CloneToUninit + ?Sized>(&self, value: &T) -> Result<Box<T, &Self>, E> {
            let data = self.raw_alloc(Layout::for_value(value))?;
            let metadata = ptr::metadata(value);

            unsafe {
                value.clone_to_uninit(data.as_ptr());
                let ptr = ptr::from_raw_parts_mut(data.as_ptr(), metadata);
                Ok(Box::from_raw_in(ptr, self))
            }
        }

        /// TODO
        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn alloc_box_uninit<E: ErrorMode, T>(&self) -> Result<Box<T, &Self>, E> {
            if T::IS_ZST {
                return unsafe { Ok(Box::from_raw_in(ptr::dangling_mut(), self)) };
            }

            let ptr = self.raw_alloc_sized()?.as_ptr();
            unsafe { Ok(Box::from_raw_in(ptr, self)) }
        }

        /// TODO
        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn alloc_box_slice_move<E: ErrorMode, T>(&self, slice: impl OwnedSlice<Item = T>) -> Result<Box<[T], &Self>, E> {
            unsafe {
                let mut owned_slice = slice.into_take_owned_slice();
                let owned_slice_ref = owned_slice.owned_slice_ref();

                let len = owned_slice_ref.len();
                let src = owned_slice_ref.as_ptr();
                let dst = self.raw_alloc(Layout::for_value(owned_slice_ref))?.as_ptr().cast();
                ptr::copy_nonoverlapping(src, dst, len);

                owned_slice.take_owned_slice();
                Ok(Box::from_raw_in(ptr::slice_from_raw_parts_mut(dst, len), self))
            }
        }

        /// TODO
        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn alloc_box_slice_copy<E: ErrorMode, T: Copy>(&self, slice: &[T]) -> Result<Box<[T], &Self>, E> {
            if T::IS_ZST {
                return Ok(boxed_slice_init_clone(box_uninit_zst_slice_in(slice.len(), self), slice));
            }

            let len = slice.len();
            let src = slice.as_ptr();
            let dst = self.raw_alloc_slice_for(slice)?.as_ptr();

            unsafe {
                core::ptr::copy_nonoverlapping(src, dst, len);
                Ok(Box::from_raw_in(ptr::slice_from_raw_parts_mut(dst, len), self))
            }
        }

        /// TODO
        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn alloc_box_slice_clone<E: ErrorMode, T: Clone>(&self, slice: &[T]) -> Result<Box<[T], &Self>, E> {
            Ok(boxed_slice_init_clone(self.alloc_box_uninit_slice_for(slice)?, slice))
        }

        /// TODO
        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn alloc_box_slice_fill<E: ErrorMode, T: Clone>(&self, len: usize, value: T) -> Result<Box<[T], &Self>, E> {
            Ok(boxed_slice_init_fill(self.alloc_box_uninit_slice(len)?, value))
        }

        /// TODO
        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn alloc_box_slice_fill_with<E: ErrorMode, T>(&self, len: usize, f: impl FnMut() -> T) -> Result<Box<[T], &Self>, E> {
            Ok(boxed_slice_init_fill_with(self.alloc_box_uninit_slice(len)?, f))
        }

        /// TODO
        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn alloc_box_uninit_slice<E: ErrorMode, T>(&self, len: usize) -> Result<Box<[MaybeUninit<T>], &Self>, E> {
            if T::IS_ZST {
                return Ok(box_uninit_zst_slice_in(len, self));
            }

            let ptr = self.raw_alloc_slice::<E, MaybeUninit<T>>(len)?.as_ptr();

            unsafe {
                let slice_ptr = ptr::slice_from_raw_parts_mut(ptr, len);
                Ok(Box::from_raw_in(slice_ptr, self))
            }
        }

        /// TODO
        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn alloc_box_uninit_slice_for<E: ErrorMode, T, U>(&self, slice: &[U]) -> Result<Box<[MaybeUninit<T>], &Self>, E> {
            if U::LAYOUT != T::LAYOUT {
                return self.alloc_box_uninit_slice(slice.len());
            }

            let ptr = self.raw_alloc_slice_for(slice)?.cast::<MaybeUninit<T>>().as_ptr();

            unsafe {
                let slice_ptr = ptr::slice_from_raw_parts_mut(ptr, slice.len());
                Ok(Box::from_raw_in(slice_ptr, self))
            }
        }

        /// TODO
        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn alloc_box_str<E: ErrorMode>(&self, src: &str) -> Result<Box<str, &Self>, E> {
            let bytes = self.alloc_box_slice_copy(src.as_bytes())?;

            // SAFETY: src is utf8 so this is too
            Ok(unsafe { box_from_utf8_unchecked(bytes) })
        }

        /// TODO
        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn alloc_box_fmt<E: ErrorMode>(&self, args: fmt::Arguments) -> Result<Box<str, &Self>, E> {
            if let Some(string) = args.as_str() {
                return self.alloc_box_str(string);
            }

            let mut string = BumpString::<_, E>::new_in(self);
            string.write_fmt(args)?;
            Ok(string.into_str())
        }

        /// TODO
        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn alloc_box_cstr<E: ErrorMode>(&self, src: &CStr) -> Result<IntoRef<CStr, &Self>, E> {
            let (slice, _) = Box::into_raw_with_allocator(self.alloc_box_slice_copy(src.to_bytes_with_nul())?);

            // SAFETY: input is `CStr` so this is too
            let ptr = unsafe { CStr::from_bytes_with_nul_unchecked(&*slice) };

            Ok(unsafe { IntoRef::new(ptr, self) })
        }

        /// TODO
        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn alloc_box_cstr_from_str<E: ErrorMode>(&self, src: &str) -> Result<IntoRef<CStr, &Self>, E> {
            let src = src.as_bytes();

            if let Some(nul) = src.iter().position(|&c| c == b'\0') {
                let bytes_with_nul = unsafe { src.get_unchecked(..nul + 1) };
                let cstr = unsafe { CStr::from_bytes_with_nul_unchecked(bytes_with_nul) };
                self.alloc_box_cstr(cstr)
            } else {
                // `src` contains no null
                let dst = self.raw_alloc_slice::<E, u8>(src.len() + 1)?;

                unsafe {
                    core::ptr::copy_nonoverlapping(src.as_ptr(), dst.as_ptr(), src.len());
                    dst.as_ptr().add(src.len()).write(0);

                    let bytes = core::slice::from_raw_parts(dst.as_ptr(), src.len() + 1);
                    let ptr = CStr::from_bytes_with_nul_unchecked(bytes);

                    Ok(IntoRef::new(ptr, self))
                }
            }
        }

        /// TODO
        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn alloc_box_cstr_fmt<E: ErrorMode>(&self, args: fmt::Arguments) -> Result<IntoRef<CStr, &Self>, E> {
            if let Some(string) = args.as_str() {
                return self.alloc_box_cstr_from_str(string);
            }

            let mut string = BumpString::<_, E>::new_in(self);
            string.write_fmt(args)?;
            string.into_cstr()
        }

        /// TODO
        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn alloc_box_iter<E: ErrorMode, T>(&self, iter: impl IntoIterator<Item = T>) -> Result<Box<[T], &Self>, E> {
            let mut vec = BumpVec::<T, _, E>::new_in(self);
            vec.extend(iter)?;
            Ok(vec.into_boxed_slice())
        }

        /// TODO
        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn alloc_box_iter_exact<E, T, I>(&self, iter: impl IntoIterator<Item = T, IntoIter = I>) -> Result<Box<[T], &Self>, E>
        where
            E: ErrorMode,
            I: ExactSizeIterator<Item = T>,
        {
            let iter = iter.into_iter();
            let (len, _) = iter.size_hint();
            let uninit = self.alloc_box_uninit_slice(len)?;
            let mut vec = vec_from_uninit_boxed_slice(uninit);
            // This can't fail due to allocation since `.take(len)` ensures the vec doesn't grow.
            vec.extend(iter.into_iter().take(len));
            let init = imp_vec_into_boxed_slice_without_shrink(vec);
            Ok(init)
        }

        /// TODO
        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn alloc_box_try_with<M: ErrorMode, T, E>(
            &self,
            f: impl FnOnce() -> Result<T, E>,
        ) -> Result<Result<Box<T, &Self>, E>, M> {
            if T::IS_ZST {
                return match f() {
                    Ok(value) => Ok(Ok(Box::new_in(value, self))),
                    Err(error) => Ok(Err(error)),
                };
            }

            let checkpoint_before_alloc = self.checkpoint();
            let uninit = self.alloc_box_uninit::<M, Result<T, E>>()?;
            let ptr = Box::into_raw_with_allocator(uninit).0.cast::<Result<T, E>>();

            // When bumping downwards the chunk's position is the same as `ptr`.
            // Using `ptr` is faster so we use that.
            let pos = if config!(upwards) {
                self.raw_pos().as_ptr()
            } else {
                ptr.cast::<u8>()
            };

            Ok(unsafe {
                ptr.write(f());

                match ptr_result(ptr) {
                    Ok(value) => Ok(Box::from_raw_in(value, self)),
                    Err(error) => Err({
                        let error = error.read();

                        // If `f` made allocations on this bump allocator we can't shrink the allocation.
                        let can_shrink = pos == self.raw_pos().as_ptr();

                        if can_shrink {
                            self.reset_to(checkpoint_before_alloc);
                        }

                        error
                    }),
                }
            })
        }

        doc::doc_raw_allocated! {
            #[inline(always)]
            pub fn allocated(&self) -> usize {
                self.raw().allocated()
            }
        }

        doc::doc_stats! {
            #[inline(always)]
            pub fn stats(&self) -> Stats<'_, $C> {
                self.raw().stats()
            }
        }

        doc::doc_is_claimed! {
            #[inline(always)]
            pub fn is_claimed(&self) -> bool {
                self.raw().is_claimed()
            }
        }

        doc::doc_raw_allocator! {
            #[must_use]
            #[inline(always)]
            pub fn allocator(&self) -> &$A {
                self.raw().allocator()
            }
        }

        doc::doc_reserve! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "panic-on-alloc")]
            pub fn reserve(&self, additional: usize) {
                panic_on_alloc(self.raw().reserve::<!>(additional))
            }
        }

        doc::doc_reserve! {
            errors_on_alloc

            #[inline(always)]
            pub fn try_reserve(&self, additional: usize) -> Result<(), AllocError> {
                self.raw().reserve::<AllocError>(additional)
            }
        }

        doc::doc_checkpoint! {
            #[must_use]
            #[inline(always)]
            pub fn checkpoint(&self) -> Checkpoint {
                self.raw().checkpoint()
            }
        }

        doc::doc_reset_to! {
            #[inline(always)]
            pub unsafe fn reset_to(&self, checkpoint: Checkpoint) {
                unsafe { self.raw().reset_to(checkpoint) };
            }
        }

        doc::doc_raw_alloc! {
            #[inline(always)]
            pub fn raw_alloc<E: ErrorMode>(&self, layout: Layout) -> Result<NonNull<u8>, E> {
                self.raw().raw_alloc(layout)
            }
        }

        doc::doc_raw_alloc_sized! {
            #[inline(always)]
            pub fn raw_alloc_sized<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
                self.raw().raw_alloc_sized()
            }
        }

        doc::doc_raw_alloc_slice! {
            #[inline(always)]
            pub fn raw_alloc_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<T>, E> {
                self.raw().raw_alloc_slice(len)
            }
        }

        doc::doc_raw_alloc_slice_for! {
            #[inline(always)]
            pub fn raw_alloc_slice_for<E: ErrorMode, T>(&self, slice: &[T]) -> Result<NonNull<T>, E> {
                self.raw().raw_alloc_slice_for(slice)
            }
        }

        doc::doc_raw_prepare_slice! {
            #[inline(always)]
            pub fn raw_prepare_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<[T]>, E> {
                self.raw().raw_prepare_slice(len)
            }
        }

        doc::doc_raw_commit_slice! {
            #[inline(always)]
            pub unsafe fn raw_commit_slice<T>(&self, ptr: NonNull<T>, len: usize, cap: usize) -> NonNull<[T]> {
                unsafe { self.raw().raw_commit_slice(ptr, len, cap) }
            }
        }

        doc::doc_raw_shrink_slice! {
            #[inline(always)]
            pub unsafe fn raw_shrink_slice<T>(&self, ptr: NonNull<T>, old_len: usize, new_len: usize) -> Option<NonNull<T>> {
                unsafe { self.raw().raw_shrink_slice(ptr, old_len, new_len) }
            }
        }

        doc::doc_raw_prepare_sized_allocation! {
            #[inline(always)]
            pub fn raw_prepare_sized_allocation<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
                self.raw().raw_prepare_sized_allocation()
            }
        }

        doc::doc_raw_pos! {
            #[inline(always)]
            pub fn raw_pos(&self) -> NonNull<u8> {
                self.raw().raw_pos()
            }
        }

        doc::doc_raw_set_pos! {
            #[inline(always)]
            pub unsafe fn raw_set_pos(&self, addr: usize) {
                unsafe { self.raw().raw_set_pos(addr) };
            }
        }
    };
}

macro_rules! impl_bump_allocator {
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

        #[inline(always)]
        fn raw_alloc<E: ErrorMode>(&self, layout: Layout) -> Result<NonNull<u8>, E> {
            self.raw_alloc(layout)
        }

        #[inline(always)]
        fn raw_alloc_sized<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
            self.raw_alloc_sized()
        }

        #[inline(always)]
        fn raw_alloc_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<T>, E> {
            self.raw_alloc_slice(len)
        }

        #[inline(always)]
        fn raw_alloc_slice_for<E: ErrorMode, T>(&self, slice: &[T]) -> Result<NonNull<T>, E> {
            self.raw_alloc_slice_for(slice)
        }

        #[inline(always)]
        fn raw_prepare_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<[T]>, E> {
            self.raw_prepare_slice(len)
        }

        #[inline(always)]
        unsafe fn raw_commit_slice<T>(&self, ptr: NonNull<T>, len: usize, cap: usize) -> NonNull<[T]> {
            unsafe { self.raw_commit_slice(ptr, len, cap) }
        }

        #[inline(always)]
        unsafe fn raw_shrink_slice<T>(&self, ptr: NonNull<T>, old_len: usize, new_len: usize) -> Option<NonNull<T>> {
            unsafe { self.raw_shrink_slice(ptr, old_len, new_len) }
        }

        #[inline(always)]
        fn raw_prepare_sized_allocation<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
            self.raw_prepare_sized_allocation()
        }

        #[inline(always)]
        fn raw_pos(&self) -> NonNull<u8> {
            self.raw_pos()
        }

        #[inline(always)]
        unsafe fn raw_set_pos(&self, addr: usize) {
            unsafe { self.raw_set_pos(addr) };
        }
    };
}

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
        doc::doc_mut_begin_scope! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "panic-on-alloc")]
            pub fn mut_begin_scope(&mut self) -> BumpScopeGuard<'_, $C, $A> {
                // SAFETY: it's the same type, the type checker just doesn't know
                unsafe { transmute_to_same_type(panic_on_alloc(self.raw_mut().mut_begin_scope::<!>())) }
            }
        }

        doc::doc_mut_begin_scope! {
            errors_on_alloc

            #[inline(always)]
            pub fn try_mut_begin_scope(&mut self) -> Result<BumpScopeGuard<'_, $C, $A>, AllocError> {
                // SAFETY: it's the same type, the type checker just doesn't know
                unsafe { transmute_to_same_type(self.raw_mut().mut_begin_scope::<AllocError>()) }
            }
        }

        // FIXME: `BumpScopeGuard` doesn't need the `make_allocated`, since it's always allocated (or claimed)
        doc::doc_scope_by_value! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "panic-on-alloc")]
            pub fn scope_by_value(&mut self) -> BumpScope<'_, C, A> {
                // SAFETY: it's the same type, the type checker just doesn't know
                unsafe { transmute_to_same_type(panic_on_alloc(self.raw_mut().scope_by_value::<!>())) }
            }
        }

        doc::doc_scope_by_value! {
            errors_on_alloc

            #[inline(always)]
            pub fn try_scope_by_value(&mut self) -> Result<BumpScope<'_, C, A>, AllocError> {
                // SAFETY: it's the same type, the type checker just doesn't know
                unsafe { transmute_to_same_type(self.raw_mut().scope_by_value::<AllocError>()) }
            }
        }

        doc::doc_mut_alloc_iter! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn mut_alloc_iter<T>(&mut self, iter: impl IntoIterator<Item = T>) -> BumpAllocation<[T], &Self> {
                let boxed = panic_on_alloc(self.mut_alloc_box_iter(iter));
                BumpAllocation(boxed)
            }
        }

        doc::doc_mut_alloc_iter! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_mut_alloc_iter<T>(&mut self, iter: impl IntoIterator<Item = T>) -> Result<BumpAllocation<[T], &Self>, AllocError> {
                let boxed = self.mut_alloc_box_iter(iter)?;
                Ok(BumpAllocation(boxed))
            }
        }

        doc::doc_mut_alloc_fmt! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn mut_alloc_fmt(&mut self, args: fmt::Arguments) -> BumpAllocation<str, &Self> {
                let boxed = panic_on_alloc(self.mut_alloc_box_fmt(args));
                BumpAllocation(boxed)
            }
        }

        doc::doc_mut_alloc_fmt! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_mut_alloc_fmt(&mut self, args: fmt::Arguments) -> Result<BumpAllocation<str, &Self>, AllocError> {
                let boxed = self.mut_alloc_box_fmt(args)?;
                Ok(BumpAllocation(boxed))
            }
        }

        doc::doc_mut_alloc_cstr_fmt! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn mut_alloc_cstr_fmt(&mut self, args: fmt::Arguments) -> IntoRef<CStr, &Self> {
                panic_on_alloc(self.mut_alloc_box_cstr_fmt(args))
            }
        }

        doc::doc_mut_alloc_cstr_fmt! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_mut_alloc_cstr_fmt(&mut self, args: fmt::Arguments) -> Result<IntoRef<CStr, &Self>, AllocError> {
                self.mut_alloc_box_cstr_fmt(args)
            }
        }

        doc::doc_mut_alloc_try_with! {
            panics_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            #[cfg(feature = "panic-on-alloc")]
            pub fn mut_alloc_try_with<T, E>(&mut self, f: impl FnOnce() -> Result<T, E>) -> Result<BumpAllocation<T, &Self>, E> {
                let boxed = panic_on_alloc(self.mut_alloc_box_try_with(f))?;
                Ok(BumpAllocation(boxed))
            }
        }

        doc::doc_mut_alloc_try_with! {
            errors_on_alloc

            #[inline(always)]
            #[cfg(feature = "alloc")]
            pub fn try_mut_alloc_try_with<T, E>(&mut self, f: impl FnOnce() -> Result<T, E>) -> Result<Result<BumpAllocation<T, &Self>, E>, AllocError> {
                Ok(match self.mut_alloc_box_try_with(f)? {
                    Ok(boxed) => Ok(BumpAllocation(boxed)),
                    Err(err) => Err(err),
                })
            }
        }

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

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn mut_alloc_iter<T>(&mut self, iter: impl IntoIterator<Item = T>) -> BumpAllocation<[T], &Self> {
            self.mut_alloc_iter(iter)
        }

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_mut_alloc_iter<T>(
            &mut self,
            iter: impl IntoIterator<Item = T>,
        ) -> Result<BumpAllocation<[T], &Self>, AllocError> {
            self.try_mut_alloc_iter(iter)
        }

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn mut_alloc_fmt(&mut self, args: fmt::Arguments) -> BumpAllocation<str, &Self> {
            self.mut_alloc_fmt(args)
        }

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_mut_alloc_fmt(&mut self, args: fmt::Arguments) -> Result<BumpAllocation<str, &Self>, AllocError> {
            self.try_mut_alloc_fmt(args)
        }

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn mut_alloc_cstr_fmt(&mut self, args: fmt::Arguments) -> IntoRef<CStr, &Self> {
            self.mut_alloc_cstr_fmt(args)
        }

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_mut_alloc_cstr_fmt(&mut self, args: fmt::Arguments) -> Result<IntoRef<CStr, &Self>, AllocError> {
            self.try_mut_alloc_cstr_fmt(args)
        }

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        fn mut_alloc_try_with<T, E>(&mut self, f: impl FnOnce() -> Result<T, E>) -> Result<BumpAllocation<T, &Self>, E> {
            self.mut_alloc_try_with(f)
        }

        #[inline(always)]
        #[cfg(feature = "alloc")]
        fn try_mut_alloc_try_with<T, E>(
            &mut self,
            f: impl FnOnce() -> Result<T, E>,
        ) -> Result<Result<BumpAllocation<T, &Self>, E>, AllocError> {
            self.try_mut_alloc_try_with(f)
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
        doc::doc_claim! {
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

pub(crate) use impl_bump_allocator;
pub(crate) use impl_bump_allocator_inherent;
pub(crate) use impl_bump_allocator_inherent_items;
pub(crate) use impl_bump_allocator_scope;
pub(crate) use impl_bump_allocator_scope_by_deref;
pub(crate) use impl_bump_allocator_scope_inherent;
pub(crate) use impl_bump_allocator_scope_inherent_items;
pub(crate) use impl_mut_bump_allocator;
pub(crate) use impl_mut_bump_allocator_inherent;
pub(crate) use impl_mut_bump_allocator_inherent_items;

macro_rules! impl_traits_imports {
    () => {
        use core::{
            alloc::{AllocError, Allocator, Layout},
            ptr::NonNull,
        };

        #[cfg(feature = "alloc")]
        use core::{ffi::CStr, fmt};

        #[cfg(feature = "alloc")]
        use alloc::{boxed::Box, vec::Vec};

        use crate::{
            BumpAllocator, BumpAllocatorScope, BumpScope, BumpScopeGuard, ErrorMode, MutBumpAllocator, bump_allocator::*,
            config::BumpConfig, util::transmute_to_same_type,
        };

        #[cfg(feature = "alloc")]
        use crate::{
            BumpAllocation,
            bump_allocation::IntoRef,
            config::config,
            containers::{MutBumpString, MutBumpVec},
            util::{SizedTypeProperties, down_align_usize, ptr_result, up_align_usize_unchecked},
        };

        #[cfg(feature = "panic-on-alloc")]
        use crate::error_mode::panic_on_alloc;
    };
}

macro_rules! impl_traits {
    (
        impl<const C: BumpConfig, A: Allocator> $ty:ty;
    ) => {
        const _: () = {
            $crate::bump_allocator::impl_traits_imports!();

            impl_bump_allocator_inherent! {
                impl<const C: BumpConfig, A: Allocator> $ty {
                    impl_bump_allocator_inherent_items!(C, A);
                }
            }

            unsafe impl<const C: BumpConfig, A: Allocator> BumpAllocator for $ty {
                impl_bump_allocator!(C, A);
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
            $crate::bump_allocator::impl_traits_imports!();

            impl_bump_allocator_inherent! {
                impl<const C: BumpConfig, A: Allocator> $ty {
                    impl_bump_allocator_inherent_items!(C, A);
                }
            }

            unsafe impl<const C: BumpConfig, A: Allocator> BumpAllocator for $ty {
                impl_bump_allocator!(C, A);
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
pub(crate) mod doc {
    macro_rules! fake_doc {
        ($item:item) => {
            /// DOCUMENTATION INTENTIONALLY MISSING
            $item
        };
    }
    macro_rules! fake_doc_err {
        ($error_mode:ident $item:item) => {
            /// DOCUMENTATION INTENTIONALLY MISSING
            $item
        };
    }

    pub(crate) use fake_doc as doc_raw_allocated;
    pub(crate) use fake_doc as doc_stats;
    pub(crate) use fake_doc as doc_is_claimed;
    pub(crate) use fake_doc as doc_raw_allocator;
    pub(crate) use fake_doc as doc_checkpoint;
    pub(crate) use fake_doc as doc_reset_to;
    pub(crate) use fake_doc as doc_raw_alloc;
    pub(crate) use fake_doc as doc_raw_alloc_sized;
    pub(crate) use fake_doc as doc_raw_alloc_slice;
    pub(crate) use fake_doc as doc_raw_alloc_slice_for;
    pub(crate) use fake_doc as doc_raw_prepare_slice;
    pub(crate) use fake_doc as doc_raw_commit_slice;
    pub(crate) use fake_doc as doc_raw_shrink_slice;
    pub(crate) use fake_doc as doc_raw_prepare_sized_allocation;
    pub(crate) use fake_doc as doc_raw_pos;
    pub(crate) use fake_doc as doc_raw_set_pos;
    pub(crate) use fake_doc as doc_claim;
    pub(crate) use fake_doc_err as doc_begin_scope;
    pub(crate) use fake_doc_err as doc_mut_begin_scope;
    pub(crate) use fake_doc_err as doc_scope_by_value;
    pub(crate) use fake_doc_err as doc_reserve;
    pub(crate) use fake_doc_err as doc_alloc;
    pub(crate) use fake_doc_err as doc_alloc_clone;
    pub(crate) use fake_doc_err as doc_alloc_cstr;
    pub(crate) use fake_doc_err as doc_alloc_cstr_fmt;
    pub(crate) use fake_doc_err as doc_alloc_cstr_from_str;
    pub(crate) use fake_doc_err as doc_alloc_default;
    pub(crate) use fake_doc_err as doc_alloc_fmt;
    pub(crate) use fake_doc_err as doc_alloc_iter;
    pub(crate) use fake_doc_err as doc_alloc_iter_exact;
    pub(crate) use fake_doc_err as doc_alloc_slice_clone;
    pub(crate) use fake_doc_err as doc_alloc_slice_copy;
    pub(crate) use fake_doc_err as doc_alloc_slice_fill;
    pub(crate) use fake_doc_err as doc_alloc_slice_fill_with;
    pub(crate) use fake_doc_err as doc_alloc_slice_move;
    pub(crate) use fake_doc_err as doc_alloc_str;
    pub(crate) use fake_doc_err as doc_alloc_try_with;
    pub(crate) use fake_doc_err as doc_alloc_uninit;
    pub(crate) use fake_doc_err as doc_alloc_uninit_slice;
    pub(crate) use fake_doc_err as doc_alloc_uninit_slice_for;
    pub(crate) use fake_doc_err as doc_alloc_with;
    pub(crate) use fake_doc_err as doc_mut_alloc_cstr_fmt;
    pub(crate) use fake_doc_err as doc_mut_alloc_fmt;
    pub(crate) use fake_doc_err as doc_mut_alloc_iter;
    pub(crate) use fake_doc_err as doc_mut_alloc_try_with;
}

#[cfg(not(doctest))]
pub(crate) mod doc {
    pub(crate) use super::real_doc::*;
}

pub(crate) mod real_doc {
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

    macro_rules! doc_raw_allocated {
        ($item:item) => {
            /// Returns the amount of allocated bytes.
            /// This includes padding and wasted space due to reallocations.
            ///
            /// Equivalent to <code>.[stats]\().[allocated]\()</code>.
            ///
            /// [stats]: BumpScope::stats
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

    macro_rules! doc_raw_allocator {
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
            /// [`reset_to`]: BumpScope::reset_to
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

    macro_rules! doc_raw_alloc {
        ($item:item) => {
            /// A specialized version of [`allocate`](core::alloc::Allocator::allocate).
            ///
            /// Behaves like:
            /// ```
            /// # use core::{alloc::Layout, alloc::{Allocator, AllocError}, ptr::NonNull};
            /// # #[expect(dead_code)]
            /// # trait MyExt: Allocator {
            /// #     unsafe fn my_ext_fn(&self, layout: Layout) -> Result<NonNull<u8>, AllocError> {
            /// Ok(self.allocate(layout)?.cast::<u8>())
            /// #     }
            /// # }
            /// ```
            ///
            /// # Errors
            /// Errors if the allocation fails.
            $item
        };
    }

    macro_rules! doc_raw_alloc_sized {
        ($item:item) => {
            /// A specialized version of [`allocate`](core::alloc::Allocator::allocate).
            ///
            /// Behaves like:
            /// ```
            /// # use core::{alloc::Layout, alloc::{Allocator, AllocError}, ptr::NonNull};
            /// # #[expect(dead_code)]
            /// # trait MyExt: Allocator {
            /// #     unsafe fn my_ext_fn<T>(&self) -> Result<NonNull<T>, AllocError> {
            /// Ok(self.allocate(Layout::new::<T>())?.cast::<T>())
            /// #     }
            /// # }
            /// ```
            ///
            /// # Errors
            /// Errors if the allocation fails.
            $item
        };
    }

    macro_rules! doc_raw_alloc_slice {
        ($item:item) => {
            /// A specialized version of [`allocate`](core::alloc::Allocator::allocate).
            ///
            /// Behaves like:
            /// ```
            /// # extern crate alloc;
            /// # use core::{alloc::Layout, alloc::Allocator, ptr::NonNull, error::Error};
            /// # use alloc::boxed::Box;
            /// # #[expect(dead_code)]
            /// # trait MyExt: Allocator {
            /// #     unsafe fn my_ext_fn<T>(&self, len: usize) -> Result<NonNull<T>, Box<dyn Error>> {
            /// Ok(self.allocate(Layout::array::<T>(len)?)?.cast::<T>())
            /// #     }
            /// # }
            /// ```
            ///
            /// # Errors
            /// Errors if the allocation fails.
            $item
        };
    }

    macro_rules! doc_raw_alloc_slice_for {
        ($item:item) => {
            /// A specialized version of [`allocate`](core::alloc::Allocator::allocate).
            ///
            /// Behaves like:
            /// ```
            /// # use core::{alloc::Layout, alloc::{Allocator, AllocError}, ptr::NonNull};
            /// # #[expect(dead_code)]
            /// # trait MyExt: Allocator {
            /// #     unsafe fn my_ext_fn<T>(&self, slice: &[T]) -> Result<NonNull<T>, AllocError> {
            /// Ok(self.allocate(Layout::for_value(slice))?.cast::<T>())
            /// #     }
            /// # }
            /// ```
            ///
            /// # Errors
            /// Errors if the allocation fails.
            $item
        };
    }

    macro_rules! doc_raw_prepare_slice {
        ($item:item) => {
            /// FIXME: proper documentation
            ///
            /// The allocation takes up as much of the free space of the chunk as possible.
            ///
            /// # Errors
            /// Errors if the allocation fails.
            $item
        };
    }

    macro_rules! doc_raw_commit_slice {
        ($item:item) => {
            /// Allocate part of the slice returned from a [`raw_prepare_slice`] call.
            ///
            /// # Safety
            /// - `ptr` and `cap` must form the slice that has been returned from [`raw_prepare_slice`]
            /// - no allocation, grow, shrink or deallocate must have taken place since then
            /// - no resets must have taken place since then
            /// - `len` must be less than or equal to `cap`
            /// - the bump allocator must be [unclaimed] at the time [`raw_prepare_slice`] was called and when calling this function
            ///
            /// [`raw_prepare_slice`]: BumpAllocator::raw_prepare_slice
            /// [unclaimed]: BumpScope::claim
            $item
        };
    }

    macro_rules! doc_raw_shrink_slice {
        ($item:item) => {
            /// A specialized version of [`shrink`](core::alloc::Allocator::shrink).
            ///
            /// Behaves like the following code except that it returns `None`
            /// when the allocation remains unchanged and the pointer stays valid.
            /// ```
            /// # use core::{alloc::Layout, alloc::Allocator, ptr::NonNull};
            /// # #[expect(dead_code)]
            /// # trait MyExt: Allocator {
            /// #     unsafe fn my_ext_fn<T>(&self, ptr: NonNull<T>, old_len: usize, new_len: usize) -> NonNull<T> {
            /// self.shrink(ptr.cast(),
            ///     Layout::array::<T>(old_len).unwrap_unchecked(),
            ///     Layout::array::<T>(new_len).unwrap_unchecked(),
            /// ).unwrap_unchecked().cast()
            /// #     }
            /// # }
            /// ```
            ///
            /// # Safety
            /// Same safety conditions as for the code above apply.
            ///
            /// [shrink]: core::alloc::Allocator::shrink
            /// [array]: Layout::array
            $item
        };
    }

    macro_rules! doc_raw_prepare_sized_allocation {
        ($item:item) => {
            /// Prepares allocation for an instance of `T` memory.
            ///
            /// This is like [`raw_alloc_sized`], except that it doesn't change the bump pointer.
            ///
            /// # Errors
            /// Errors if the allocation fails.
            ///
            /// [`raw_alloc_sized`]: BumpScope::raw_alloc_sized
            $item
        };
    }

    macro_rules! doc_raw_pos {
        ($item:item) => {
            /// Returns the bump pointer.
            #[doc(hidden)]
            $item
        };
    }

    macro_rules! doc_raw_set_pos {
        ($item:item) => {
            /// Sets the bump pointer.
            #[doc(hidden)]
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
            /// or unsafely with [`assume_init`](Box::assume_init).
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
            /// or unsafely with [`assume_init`](Box::assume_init).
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
            /// or unsafely with [`assume_init`](Box::assume_init).
            ///
            /// When the layouts of `T` and `U` are the same, this avoids checking for a valid `Layout` since the given slice can provide a valid one.
            /// Otherwise it falls back to [`alloc_uninit_slice`](BumpAllocator::alloc_uninit_slice).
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
            /// If you have a `&mut self` you can use [`mut_alloc_fmt`](MutBumpAllocator::mut_alloc_fmt)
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
            /// If you have a `&mut self` you can use [`mut_alloc_cstr_fmt`](MutBumpAllocator::mut_alloc_cstr_fmt)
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
            /// [`mut_alloc_iter`]: MutBumpAllocator::mut_alloc_iter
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
            /// [`mut_alloc_try_with`]: MutBumpAllocator::mut_alloc_try_with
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
    pub(crate) use doc_begin_scope;
    pub(crate) use doc_checkpoint;
    pub(crate) use doc_claim;
    pub(crate) use doc_is_claimed;
    pub(crate) use doc_mut_alloc_cstr_fmt;
    pub(crate) use doc_mut_alloc_fmt;
    pub(crate) use doc_mut_alloc_iter;
    pub(crate) use doc_mut_alloc_try_with;
    pub(crate) use doc_mut_begin_scope;
    pub(crate) use doc_raw_alloc;
    pub(crate) use doc_raw_alloc_sized;
    pub(crate) use doc_raw_alloc_slice;
    pub(crate) use doc_raw_alloc_slice_for;
    pub(crate) use doc_raw_allocated;
    pub(crate) use doc_raw_allocator;
    pub(crate) use doc_raw_commit_slice;
    pub(crate) use doc_raw_pos;
    pub(crate) use doc_raw_prepare_sized_allocation;
    pub(crate) use doc_raw_prepare_slice;
    pub(crate) use doc_raw_set_pos;
    pub(crate) use doc_raw_shrink_slice;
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
