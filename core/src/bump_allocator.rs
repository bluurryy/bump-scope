use core::{
    alloc::{Allocator, Layout},
    ptr::NonNull,
};

use crate::{
    Bump, BumpScope, BumpScopeGuard, BumpScopeGuardMut, Checkpoint, ErrorMode, config::BumpConfig, raw_bump::RawBump,
};

pub(crate) trait Sealed {}

impl<const C: BumpConfig, A: Allocator> Sealed for RawBump<C, A> {}
impl<const C: BumpConfig, A: Allocator> Sealed for Bump<C, A> {}
impl<const C: BumpConfig, A> Sealed for BumpScope<'_, C, A> {}
impl<const C: BumpConfig, A: Allocator> Sealed for BumpScopeGuard<'_, C, A> {}
impl<const C: BumpConfig, A: Allocator> Sealed for BumpScopeGuardMut<'_, C, A> {}

pub(crate) struct Private;

/// TODO
#[expect(private_bounds)]
pub trait BumpAllocator: Sealed {
    /// The bump allocator configuration.
    const CONFIG: BumpConfig;

    /// The allocator used to allocate chunks.
    type BaseAllocator: Allocator;

    /// IMPLEMENTATION DETAIL! DONT USE! NOT SUBJECT TO SEMVER!
    ///
    /// This is used for forwarding all methods to another implementation.
    #[doc(hidden)]
    #[expect(private_interfaces)]
    fn __forward(&self, _: Private) -> &impl BumpAllocator<BaseAllocator = Self::BaseAllocator>;

    /// Returns the amount of allocated bytes.
    /// This includes padding and wasted space due to reallocations.
    ///
    /// Equivalent to `.[stats]\().[allocated]\()`.
    ///
    /// [stats]: BumpScope::stats
    /// [allocated]: crate::stats::Stats::allocated
    #[inline(always)]
    fn allocated(&self) -> usize {
        self.__forward(Private).allocated()
    }

    /// Returns true if the bump allocator is currently [claimed].
    ///
    /// [claimed]: crate::BumpScope::claim
    #[must_use]
    #[inline(always)]
    fn is_claimed(&self) -> bool {
        self.__forward(Private).is_claimed()
    }

    /// Returns a reference to the base allocator.
    #[must_use]
    #[inline(always)]
    fn allocator(&self) -> &Self::BaseAllocator {
        self.__forward(Private).allocator()
    }

    /// Reserves capacity for at least `additional` more bytes to be bump allocated.
    /// The bump allocator may reserve more space to avoid frequent reallocations.
    /// After calling `reserve`, <code>self.[stats][]().[remaining][]()</code> will be greater than or equal to
    /// `additional`. Does nothing if the capacity is already sufficient.
    ///
    /// Note that these bytes are not necessarily in one contiguous region but
    /// might be spread across multiple chunks.
    ///
    /// # Errors
    /// Errors if the allocation fails.
    ///
    /// Errors if the bump allocator is currently [claimed].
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
    /// type Bump = bump_scope_core::Bump<DEFAULT_BUMP_CONFIG, Global>;
    ///
    /// let bump = Bump::new_in(Global)?;
    /// assert!(bump.stats().capacity() < 4096);
    ///
    /// bump.reserve(4096)?;
    /// assert!(bump.stats().capacity() >= 4096);
    /// # Ok::<(), alloc::alloc::AllocError>(())
    /// ```
    ///
    /// [stats]: crate::BumpScope::stats
    /// [remaining]: crate::stats::Stats::remaining
    /// [claimed]: crate::BumpScope::claim
    #[inline(always)]
    fn reserve<E: ErrorMode>(&self, additional: usize) -> Result<(), E> {
        self.__forward(Private).reserve(additional)
    }

    /// Creates a checkpoint of the current bump position.
    ///
    /// The bump position can be reset to this checkpoint with [`reset_to`].
    ///
    /// [`reset_to`]: BumpScope::reset_to
    #[must_use]
    #[inline(always)]
    fn checkpoint(&self) -> Checkpoint {
        self.__forward(Private).checkpoint()
    }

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
    /// [claimed]: crate::BumpScope::claim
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
    /// type Bump = bump_scope_core::Bump<DEFAULT_BUMP_CONFIG, Global>;
    ///
    /// let bump = Bump::new_in(Global)?;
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
    #[inline(always)]
    unsafe fn reset_to(&self, checkpoint: Checkpoint) {
        unsafe { self.__forward(Private).reset_to(checkpoint) };
    }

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
    #[inline(always)]
    fn alloc<E: ErrorMode>(&self, layout: Layout) -> Result<NonNull<u8>, E> {
        self.__forward(Private).alloc(layout)
    }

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
    #[inline(always)]
    fn alloc_sized<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
        self.__forward(Private).alloc_sized()
    }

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
    #[inline(always)]
    fn alloc_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<T>, E> {
        self.__forward(Private).alloc_slice(len)
    }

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
    #[inline(always)]
    fn alloc_slice_for<E: ErrorMode, T>(&self, slice: &[T]) -> Result<NonNull<T>, E> {
        self.__forward(Private).alloc_slice_for(slice)
    }

    /// FIXME: proper documentation
    ///
    /// The allocation takes up as much of the free space of the chunk as possible.
    ///
    /// # Errors
    /// Errors if the allocation fails.
    #[inline(always)]
    fn prepare_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<[T]>, E> {
        self.__forward(Private).prepare_slice(len)
    }

    /// Allocate part of the slice returned from a [`prepare_slice`] call.
    ///
    /// # Safety
    /// - `ptr` and `cap` must form the slice that has been returned from [`prepare_slice`]
    /// - no allocation, grow, shrink or deallocate must have taken place since then
    /// - no resets must have taken place since then
    /// - `len` must be less than or equal to `cap`
    /// - the bump allocator must be [unclaimed] at the time [`prepare_slice`] was called and when calling this function
    ///
    /// [`prepare_slice`]: BumpScope::prepare_slice
    /// [unclaimed]: BumpScope::claim
    #[inline(always)]
    unsafe fn commit_slice<T>(&self, ptr: NonNull<T>, len: usize, cap: usize) -> NonNull<[T]> {
        unsafe { self.__forward(Private).commit_slice(ptr, len, cap) }
    }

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
    #[inline(always)]
    unsafe fn shrink_slice<T>(&self, ptr: NonNull<T>, old_len: usize, new_len: usize) -> Option<NonNull<T>> {
        unsafe { self.__forward(Private).shrink_slice(ptr, old_len, new_len) }
    }

    /// Prepares allocation for an instance of `T` memory.
    ///
    /// This is like [`alloc_sized`], except that it doesn't change the bump pointer.
    ///
    /// # Errors
    /// Errors if the allocation fails.
    ///
    /// [`alloc_sized`]: BumpScope::alloc_sized
    #[inline(always)]
    fn prepare_sized_allocation<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
        self.__forward(Private).prepare_sized_allocation()
    }

    /// Returns the bump pointer.
    #[doc(hidden)]
    #[inline(always)]
    fn pos(&self) -> NonNull<u8> {
        self.__forward(Private).pos()
    }

    /// Sets the bump pointer.
    #[doc(hidden)]
    #[inline(always)]
    unsafe fn set_pos(&self, addr: usize) {
        unsafe { self.__forward(Private).set_pos(addr) };
    }
}
