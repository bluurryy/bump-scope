use core::{
    alloc::{Allocator, Layout},
    ptr::NonNull,
};

use crate::{Bump, BumpClaimGuard, BumpScope, BumpScopeGuard, Checkpoint, ErrorMode, config::BumpConfig, raw_bump::RawBump};

pub(crate) trait Sealed {}

impl<const C: BumpConfig, A: Allocator> Sealed for RawBump<C, A> {}
impl<const C: BumpConfig, A: Allocator> Sealed for Bump<C, A> {}
impl<const C: BumpConfig, A> Sealed for BumpScope<'_, C, A> {}
impl<const C: BumpConfig, A: Allocator> Sealed for BumpScopeGuard<'_, C, A> {}
impl<const C: BumpConfig, A: Allocator> Sealed for BumpClaimGuard<'_, '_, C, A> {}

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
    ($item:item) => {
        /// Reserves capacity for at least `additional` more bytes to be bump allocated.
        /// After calling `reserve`, <code>self.[stats][]().[remaining][]()</code> will be greater than or equal to
        /// `additional`. Does nothing if the capacity is already sufficient.
        ///
        /// Note that these bytes are not necessarily in one contiguous region but
        /// might be spread across multiple chunks.
        ///
        /// # Errors
        /// Errors if the allocation fails.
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
        /// bump.reserve(4096)?;
        /// assert!(bump.stats().capacity() >= 4096);
        /// # Ok::<(), alloc::alloc::AllocError>(())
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
        /// Allocate part of the slice returned from a [`prepare_slice`] call.
        ///
        /// # Safety
        /// - `ptr` and `cap` must form the slice that has been returned from [`prepare_slice`]
        /// - no allocation, grow, shrink or deallocate must have taken place since then
        /// - no resets must have taken place since then
        /// - `len` must be less than or equal to `cap`
        /// - the bump allocator must be [unclaimed] at the time [`prepare_slice`] was called and when calling this function
        ///
        /// [`prepare_slice`]: BumpAllocator::prepare_slice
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
        /// This is like [`alloc_sized`], except that it doesn't change the bump pointer.
        ///
        /// # Errors
        /// Errors if the allocation fails.
        ///
        /// [`alloc_sized`]: BumpScope::alloc_sized
        $item
    };
}

macro_rules! doc_pos {
    ($item:item) => {
        /// Returns the bump pointer.
        $item
    };
}

macro_rules! doc_set_pos {
    ($item:item) => {
        /// Sets the bump pointer.
        $item
    };
}

pub(crate) use doc_alloc;
pub(crate) use doc_alloc_sized;
pub(crate) use doc_alloc_slice;
pub(crate) use doc_alloc_slice_for;
pub(crate) use doc_allocated;
pub(crate) use doc_allocator;
pub(crate) use doc_checkpoint;
pub(crate) use doc_commit_slice;
pub(crate) use doc_is_claimed;
pub(crate) use doc_pos;
pub(crate) use doc_prepare_sized_allocation;
pub(crate) use doc_prepare_slice;
pub(crate) use doc_reserve;
pub(crate) use doc_reset_to;
pub(crate) use doc_set_pos;
pub(crate) use doc_shrink_slice;

/// TODO
#[expect(private_bounds)]
pub trait BumpAllocator: Sealed {
    /// The bump allocator configuration.
    const CONFIG: BumpConfig;

    /// The allocator used to allocate chunks.
    type BaseAllocator: Allocator;

    doc_allocated! {
        fn allocated(&self) -> usize;
    }

    doc_is_claimed! {
        #[must_use]
        fn is_claimed(&self) -> bool;
    }

    doc_allocator! {
        #[must_use]
        fn allocator(&self) -> &Self::BaseAllocator;
    }

    doc_reserve! {
        fn reserve<E: ErrorMode>(&self, additional: usize) -> Result<(), E>;
    }

    doc_checkpoint! {
        #[must_use]
        fn checkpoint(&self) -> Checkpoint;
    }

    doc_reset_to! {
        unsafe fn reset_to(&self, checkpoint: Checkpoint);
    }

    doc_alloc! {
        fn alloc<E: ErrorMode>(&self, layout: Layout) -> Result<NonNull<u8>, E>;
    }

    doc_alloc_sized! {
        fn alloc_sized<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E>;
    }

    doc_alloc_slice! {
        fn alloc_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<T>, E>;
    }

    doc_alloc_slice_for! {
        fn alloc_slice_for<E: ErrorMode, T>(&self, slice: &[T]) -> Result<NonNull<T>, E>;
    }

    doc_prepare_slice! {
        fn prepare_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<[T]>, E>;
    }

    doc_commit_slice! {
        unsafe fn commit_slice<T>(&self, ptr: NonNull<T>, len: usize, cap: usize) -> NonNull<[T]>;
    }

    doc_shrink_slice! {
        unsafe fn shrink_slice<T>(&self, ptr: NonNull<T>, old_len: usize, new_len: usize) -> Option<NonNull<T>>;
    }

    doc_prepare_sized_allocation! {
        fn prepare_sized_allocation<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E>;
    }

    doc_pos! {
        #[doc(hidden)]
        fn pos(&self) -> NonNull<u8>;
    }

    doc_set_pos! {
        #[doc(hidden)]
        unsafe fn set_pos(&self, addr: usize);
    }
}

macro_rules! impl_bump_allocator_inherent {
    ($impl:item) => {
        const _: () = {
            use core::ptr::NonNull;

            use crate::{Checkpoint, ErrorMode, bump_allocator::*};

            /// # Methods from [`BumpAllocator`]
            ///
            /// Copied here so you don't need to import the trait and don't need a nightly feature for the methods returning `C`.
            $impl
        };
    };
}

macro_rules! impl_bump_allocator_inherent_items {
    ($C:ident, $A:ident, $field:ident) => {
        doc_allocated! {
            #[inline(always)]
            pub fn allocated(&self) -> usize {
                self.$field.allocated()
            }
        }

        doc_is_claimed! {
            #[must_use]
            #[inline(always)]
            pub fn is_claimed(&self) -> bool {
                self.$field.is_claimed()
            }
        }

        doc_allocator! {
            #[must_use]
            #[inline(always)]
            pub fn allocator(&self) -> &$A {
                self.$field.allocator()
            }
        }

        doc_reserve! {
            #[inline(always)]
            #[expect(clippy::missing_errors_doc, reason = "forwards")]
            pub fn reserve<E: ErrorMode>(&self, additional: usize) -> Result<(), E> {
                self.$field.reserve(additional)
            }
        }

        doc_checkpoint! {
            #[must_use]
            #[inline(always)]
            pub fn checkpoint(&self) -> Checkpoint {
                self.$field.checkpoint()
            }
        }

        doc_reset_to! {
            #[inline(always)]
            #[expect(clippy::missing_safety_doc, reason = "forwards")]
            pub unsafe fn reset_to(&self, checkpoint: Checkpoint) {
                unsafe { self.$field.reset_to(checkpoint) };
            }
        }

        doc_alloc! {
            #[inline(always)]
            #[expect(clippy::missing_errors_doc, reason = "forwards")]
            pub fn alloc<E: ErrorMode>(&self, layout: Layout) -> Result<NonNull<u8>, E> {
                self.$field.alloc(layout)
            }
        }

        doc_alloc_sized! {
            #[inline(always)]
            #[expect(clippy::missing_errors_doc, reason = "forwards")]
            pub fn alloc_sized<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
                self.$field.alloc_sized()
            }
        }

        doc_alloc_slice! {
            #[inline(always)]
            #[expect(clippy::missing_errors_doc, reason = "forwards")]
            pub fn alloc_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<T>, E> {
                self.$field.alloc_slice(len)
            }
        }

        doc_alloc_slice_for! {
            #[inline(always)]
            #[expect(clippy::missing_errors_doc, reason = "forwards")]
            pub fn alloc_slice_for<E: ErrorMode, T>(&self, slice: &[T]) -> Result<NonNull<T>, E> {
                self.$field.alloc_slice_for(slice)
            }
        }

        doc_prepare_slice! {
            #[inline(always)]
            #[expect(clippy::missing_errors_doc, reason = "forwards")]
            pub fn prepare_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<[T]>, E> {
                self.$field.prepare_slice(len)
            }
        }

        doc_commit_slice! {
            #[inline(always)]
            #[expect(clippy::missing_safety_doc, reason = "forwards")]
            pub unsafe fn commit_slice<T>(&self, ptr: NonNull<T>, len: usize, cap: usize) -> NonNull<[T]> {
                unsafe { self.$field.commit_slice(ptr, len, cap) }
            }
        }

        doc_shrink_slice! {
            #[inline(always)]
            #[expect(clippy::missing_safety_doc, reason = "forwards")]
            pub unsafe fn shrink_slice<T>(&self, ptr: NonNull<T>, old_len: usize, new_len: usize) -> Option<NonNull<T>> {
                unsafe { self.$field.shrink_slice(ptr, old_len, new_len) }
            }
        }

        doc_prepare_sized_allocation! {
            #[inline(always)]
            #[expect(clippy::missing_errors_doc, reason = "forwards")]
            pub fn prepare_sized_allocation<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
                self.$field.prepare_sized_allocation()
            }
        }

        doc_pos! {
            #[inline(always)]
            pub fn pos(&self) -> NonNull<u8> {
                self.$field.pos()
            }
        }

        doc_set_pos! {
            #[inline(always)]
            #[expect(clippy::missing_safety_doc, reason = "forwards")]
            pub unsafe fn set_pos(&self, addr: usize) {
                unsafe { self.$field.set_pos(addr) };
            }
        }
    };
}

macro_rules! impl_bump_allocator {
    ($C:ident, $A:ident) => {
        const CONFIG: BumpConfig = $C;
        type BaseAllocator = $A;

        #[inline(always)]
        fn allocated(&self) -> usize {
            self.allocated()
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
        fn reserve<E: ErrorMode>(&self, additional: usize) -> Result<(), E> {
            self.reserve(additional)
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
        fn alloc<E: ErrorMode>(&self, layout: Layout) -> Result<NonNull<u8>, E> {
            self.alloc(layout)
        }

        #[inline(always)]
        fn alloc_sized<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
            self.alloc_sized()
        }

        #[inline(always)]
        fn alloc_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<T>, E> {
            self.alloc_slice(len)
        }

        #[inline(always)]
        fn alloc_slice_for<E: ErrorMode, T>(&self, slice: &[T]) -> Result<NonNull<T>, E> {
            self.alloc_slice_for(slice)
        }

        #[inline(always)]
        fn prepare_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<[T]>, E> {
            self.prepare_slice(len)
        }

        #[inline(always)]
        unsafe fn commit_slice<T>(&self, ptr: NonNull<T>, len: usize, cap: usize) -> NonNull<[T]> {
            unsafe { self.commit_slice(ptr, len, cap) }
        }

        #[inline(always)]
        unsafe fn shrink_slice<T>(&self, ptr: NonNull<T>, old_len: usize, new_len: usize) -> Option<NonNull<T>> {
            unsafe { self.shrink_slice(ptr, old_len, new_len) }
        }

        #[inline(always)]
        fn prepare_sized_allocation<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
            self.prepare_sized_allocation()
        }

        #[inline(always)]
        fn pos(&self) -> NonNull<u8> {
            self.pos()
        }

        #[inline(always)]
        unsafe fn set_pos(&self, addr: usize) {
            unsafe { self.set_pos(addr) };
        }
    };
}

pub(crate) use impl_bump_allocator;
pub(crate) use impl_bump_allocator_inherent;
pub(crate) use impl_bump_allocator_inherent_items;
