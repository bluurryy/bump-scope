use core::{
    alloc::{AllocError, Allocator, Layout},
    ptr::NonNull,
};

#[cfg(feature = "nightly")]
use core::gca;

use crate::{Bump, BumpClaimGuard, BumpScope, BumpScopeGuard, Checkpoint, ErrorMode, config::BumpConfig, raw_bump::RawBump};

#[cfg(feature = "nightly")]
use crate::{stats::Stats, util::transmute_to_same_type};

pub(crate) trait Sealed {}

impl<T: Sealed> Sealed for &T {}
impl<T: Sealed> Sealed for &mut T {}
impl<const C: BumpConfig, A: Allocator> Sealed for RawBump<C, A> {}
impl<const C: BumpConfig, A: Allocator> Sealed for Bump<C, A> {}
impl<const C: BumpConfig, A> Sealed for BumpScope<'_, C, A> {}
impl<const C: BumpConfig, A: Allocator> Sealed for BumpScopeGuard<'_, C, A> {}
impl<const C: BumpConfig, A: Allocator> Sealed for BumpClaimGuard<'_, '_, C, A> {}

/// TODO
#[expect(private_bounds, clippy::missing_safety_doc)]
pub unsafe trait BumpAllocator: Allocator + Sealed {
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

    real_doc::doc_allocated! {
        fn allocated(&self) -> usize;
    }

    real_doc::doc_allocated! {
        #[cfg(feature = "nightly")]
        fn stats(&self) -> Stats<'_, gca!(Self::CONFIG)>;
    }

    real_doc::doc_is_claimed! {
        #[must_use]
        fn is_claimed(&self) -> bool;
    }

    real_doc::doc_allocator! {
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

    real_doc::doc_alloc! {
        fn raw_alloc<E: ErrorMode>(&self, layout: Layout) -> Result<NonNull<u8>, E>;
    }

    real_doc::doc_alloc_sized! {
        fn raw_alloc_sized<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E>;
    }

    real_doc::doc_alloc_slice! {
        fn raw_alloc_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<T>, E>;
    }

    real_doc::doc_alloc_slice_for! {
        fn raw_alloc_slice_for<E: ErrorMode, T>(&self, slice: &[T]) -> Result<NonNull<T>, E>;
    }

    real_doc::doc_prepare_slice! {
        fn raw_prepare_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<[T]>, E>;
    }

    real_doc::doc_commit_slice! {
        unsafe fn raw_commit_slice<T>(&self, ptr: NonNull<T>, len: usize, cap: usize) -> NonNull<[T]>;
    }

    real_doc::doc_shrink_slice! {
        unsafe fn raw_shrink_slice<T>(&self, ptr: NonNull<T>, old_len: usize, new_len: usize) -> Option<NonNull<T>>;
    }

    real_doc::doc_prepare_sized_allocation! {
        fn raw_prepare_sized_allocation<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E>;
    }

    real_doc::doc_pos! {
        fn raw_pos(&self) -> NonNull<u8>;
    }

    real_doc::doc_set_pos! {
        unsafe fn raw_set_pos(&self, addr: usize);
    }
}

/// TODO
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
/// use bump_scope_core::BumpAllocatorScope;
/// use core::alloc::Layout;
///
/// fn allocate_zeroed_bytes<'a>(allocator: impl BumpAllocatorScope<'a>, len: usize) -> &'a [u8] {
///     let layout = Layout::array::<u8>(len).unwrap();
///     let ptr = allocator.allocate_zeroed(layout).unwrap();
///     unsafe { ptr.as_ref() }
/// }
/// ```
#[expect(clippy::missing_safety_doc)]
pub unsafe trait BumpAllocatorScope<'a>: BumpAllocator {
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

macro_rules! impl_bump_allocator_inherent {
    ($impl:item) => {
        const _: () = {
            use core::{alloc::AllocError, ptr::NonNull};

            use crate::{Checkpoint, ErrorMode, bump_allocator::*, stats::Stats, util::transmute_to_same_type};

            #[cfg(feature = "panic-on-alloc")]
            use crate::error_mode::panic_on_alloc;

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

        doc::doc_allocated! {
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
            #[must_use]
            #[inline(always)]
            pub fn is_claimed(&self) -> bool {
                self.raw().is_claimed()
            }
        }

        doc::doc_allocator! {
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

        doc::doc_alloc! {
            #[inline(always)]
            pub fn raw_alloc<E: ErrorMode>(&self, layout: Layout) -> Result<NonNull<u8>, E> {
                self.raw().raw_alloc(layout)
            }
        }

        doc::doc_alloc_sized! {
            #[inline(always)]
            pub fn raw_alloc_sized<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
                self.raw().raw_alloc_sized()
            }
        }

        doc::doc_alloc_slice! {
            #[inline(always)]
            pub fn raw_alloc_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<T>, E> {
                self.raw().raw_alloc_slice(len)
            }
        }

        doc::doc_alloc_slice_for! {
            #[inline(always)]
            pub fn raw_alloc_slice_for<E: ErrorMode, T>(&self, slice: &[T]) -> Result<NonNull<T>, E> {
                self.raw().raw_alloc_slice_for(slice)
            }
        }

        doc::doc_prepare_slice! {
            #[inline(always)]
            pub fn raw_prepare_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<[T]>, E> {
                self.raw().raw_prepare_slice(len)
            }
        }

        doc::doc_commit_slice! {
            #[inline(always)]
            pub unsafe fn raw_commit_slice<T>(&self, ptr: NonNull<T>, len: usize, cap: usize) -> NonNull<[T]> {
                unsafe { self.raw().raw_commit_slice(ptr, len, cap) }
            }
        }

        doc::doc_shrink_slice! {
            #[inline(always)]
            pub unsafe fn raw_shrink_slice<T>(&self, ptr: NonNull<T>, old_len: usize, new_len: usize) -> Option<NonNull<T>> {
                unsafe { self.raw().raw_shrink_slice(ptr, old_len, new_len) }
            }
        }

        doc::doc_prepare_sized_allocation! {
            #[inline(always)]
            pub fn raw_prepare_sized_allocation<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
                self.raw().raw_prepare_sized_allocation()
            }
        }

        doc::doc_pos! {
            #[inline(always)]
            pub fn raw_pos(&self) -> NonNull<u8> {
                self.raw().raw_pos()
            }
        }

        doc::doc_set_pos! {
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

        use crate::{
            BumpAllocator, BumpAllocatorScope, BumpScope, BumpScopeGuard, ErrorMode, MutBumpAllocator, bump_allocator::*,
            config::BumpConfig, util::transmute_to_same_type,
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

    pub(crate) use fake_doc as doc_allocated;
    pub(crate) use fake_doc as doc_stats;
    pub(crate) use fake_doc as doc_is_claimed;
    pub(crate) use fake_doc as doc_allocator;
    pub(crate) use fake_doc as doc_checkpoint;
    pub(crate) use fake_doc as doc_reset_to;
    pub(crate) use fake_doc as doc_alloc;
    pub(crate) use fake_doc as doc_alloc_sized;
    pub(crate) use fake_doc as doc_alloc_slice;
    pub(crate) use fake_doc as doc_alloc_slice_for;
    pub(crate) use fake_doc as doc_prepare_slice;
    pub(crate) use fake_doc as doc_commit_slice;
    pub(crate) use fake_doc as doc_shrink_slice;
    pub(crate) use fake_doc as doc_prepare_sized_allocation;
    pub(crate) use fake_doc as doc_pos;
    pub(crate) use fake_doc as doc_set_pos;
    pub(crate) use fake_doc as doc_claim;
    pub(crate) use fake_doc_err as doc_begin_scope;
    pub(crate) use fake_doc_err as doc_mut_begin_scope;
    pub(crate) use fake_doc_err as doc_scope_by_value;
    pub(crate) use fake_doc_err as doc_reserve;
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
            /// # extern crate alloc;
            /// use alloc::alloc::{Global, Allocator, Layout};
            /// use bump_scope_core::{BumpAllocator, config::DEFAULT_BUMP_CONFIG};
            ///
            /// type Bump = bump_scope_core::Bump;
            ///
            /// let bump = Bump::new();
            ///
            /// {
            ///     let bump = bump.begin_scope();
            ///     bump.allocate(Layout::new::<[u8; 12]>()).unwrap();
            ///     assert_eq!(bump.allocated(), 12);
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
            /// # extern crate alloc;
            ///
            /// use alloc::alloc::{Global, Allocator, Layout};
            /// use bump_scope_core::{BumpAllocator, config::DEFAULT_BUMP_CONFIG};
            ///
            /// type Bump = bump_scope_core::Bump;
            ///
            /// let mut bump = Bump::new();
            ///
            /// {
            ///     let bump = bump.mut_begin_scope();
            ///     bump.allocate(Layout::new::<[u8; 12]>()).unwrap();
            ///     assert_eq!(bump.allocated(), 12);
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
            /// # extern crate alloc;
            /// use alloc::alloc::Global;
            ///
            /// use bump_scope_core::{
            ///     BumpAllocator,
            ///     config::DEFAULT_BUMP_CONFIG,
            /// };
            ///
            /// type Bump = bump_scope_core::Bump;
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
            ///
            /// ```
            /// # extern crate alloc;
            /// use alloc::alloc::{Allocator, Global, Layout};
            ///
            /// use bump_scope_core::{
            ///     BumpAllocator,
            ///     config::DEFAULT_BUMP_CONFIG,
            /// };
            ///
            /// type Bump = bump_scope_core::Bump;
            ///
            /// let bump = Bump::new();
            ///
            /// let checkpoint = bump.checkpoint();
            ///
            /// {
            ///     let hello = bump.allocate(Layout::new::<[u8; 5]>())?;
            ///     assert_eq!(bump.allocated(), 5);
            ///     # _ = hello;
            /// }
            ///
            /// unsafe { bump.reset_to(checkpoint); }
            /// assert_eq!(bump.allocated(), 0);
            /// # Ok::<(), alloc::alloc::AllocError>(())
            /// ```
            #[doc(alias = "rollback", alias = "rewind")]
            $item
        };
    }

    macro_rules! doc_alloc {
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

    macro_rules! doc_alloc_sized {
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

    macro_rules! doc_alloc_slice {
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

    macro_rules! doc_alloc_slice_for {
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

    macro_rules! doc_prepare_slice {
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

    macro_rules! doc_commit_slice {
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

    macro_rules! doc_shrink_slice {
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

    macro_rules! doc_prepare_sized_allocation {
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

    macro_rules! doc_pos {
        ($item:item) => {
            /// Returns the bump pointer.
            #[doc(hidden)]
            $item
        };
    }

    macro_rules! doc_set_pos {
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

    pub(crate) use doc_alloc;
    pub(crate) use doc_alloc_sized;
    pub(crate) use doc_alloc_slice;
    pub(crate) use doc_alloc_slice_for;
    pub(crate) use doc_allocated;
    pub(crate) use doc_allocator;
    pub(crate) use doc_begin_scope;
    pub(crate) use doc_checkpoint;
    pub(crate) use doc_claim;
    pub(crate) use doc_commit_slice;
    pub(crate) use doc_is_claimed;
    pub(crate) use doc_mut_begin_scope;
    pub(crate) use doc_pos;
    pub(crate) use doc_prepare_sized_allocation;
    pub(crate) use doc_prepare_slice;
    pub(crate) use doc_reserve;
    pub(crate) use doc_reset_to;
    pub(crate) use doc_scope_by_value;
    pub(crate) use doc_set_pos;
    pub(crate) use doc_shrink_slice;
    pub(crate) use doc_stats;
}
