use core::{
    alloc::{AllocError, Allocator, Layout},
    fmt,
    marker::PhantomData,
    ptr::NonNull,
};

use crate::{
    BumpClaimGuard, BumpScopeGuard, BumpScopeGuardMut, ErrorMode,
    checkpoint::Checkpoint,
    chunk_types::Chunk,
    config::{BumpConfig, config},
    error_mode,
    polyfill::hint::unlikely,
    raw_bump::RawBump,
    stats::Stats,
    util::{const_assert_matches_upwards, transmute_mut, transmute_ref, transmute_value},
};

/// A bump allocation scope.
///
/// [`Bump`] and [`BumpScopeGuardMut`] dereference to this type.
///
/// [`Bump`]: crate::Bump
#[repr(transparent)]
pub struct BumpScope<'a, const C: BumpConfig, A> {
    raw: RawBump<C, A>,
    marker: PhantomData<&'a ()>,
}

impl<const C: BumpConfig, A: Allocator> fmt::Debug for BumpScope<'_, C, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.stats().debug_format("BumpScope", f)
    }
}

/// # Private methods.
impl<'a, const C: BumpConfig, A> BumpScope<'a, C, A> {
    pub(crate) fn from_raw_ref(raw: &'a RawBump<C, A>) -> &'a Self {
        // SAFETY: `BumpScope` is repr transparent over `RawBump`.
        // The lifetime being the one of the reference is always valid.
        unsafe { transmute_ref(raw) }
    }

    pub(crate) fn from_raw_mut(raw: &'a mut RawBump<C, A>) -> &'a mut Self {
        // SAFETY: `BumpScope` is repr transparent over `RawBump`.
        // The lifetime being the one of the reference is always valid.
        unsafe { transmute_mut(raw) }
    }

    #[inline(always)]
    pub(crate) fn chunk(&self) -> Chunk<C> {
        self.raw.chunk.get()
    }

    #[inline(always)]
    pub(crate) fn set_chunk(&self, chunk: Chunk<C>) {
        self.raw.chunk.set(chunk);
    }

    #[inline(always)]
    pub(crate) fn align_to(&self, align: usize) {
        self.raw.align_to(align);
    }
}

/// # Creating child scopes.
impl<'a, const C: BumpConfig, A: Allocator> BumpScope<'a, C, A> {
    /// Creates a new child scope.
    ///
    /// # Errors
    /// Errors on allocation failure.
    ///
    /// # Compile-Time Assertions
    /// Fails to compile when not [`claimable`].
    ///
    /// # Examples
    /// ```
    /// use bump_scope::{Bump, BumpAllocator};
    /// let mut bump: Bump = Bump::new();
    ///
    /// {
    ///     let mut guard = bump.mut_begin_scope();
    ///     let bump = guard.scope_by_value();
    ///     bump.alloc_str("Hello, world!").into_ref();
    ///     assert_eq!(bump.allocated(), 13);
    /// }
    ///
    /// assert_eq!(bump.allocated(), 0);
    /// ```
    ///
    /// [`claimable`]: crate::config::BumpConfigBuilder::claimable
    #[inline(always)]
    pub fn begin_scope<E: ErrorMode>(&self) -> Result<BumpScopeGuard<'_, C, A>, E> {
        self.raw.begin_scope()
    }

    /// Creates a new child scope.
    ///
    /// # Errors
    /// Errors on allocation failure.
    ///
    /// # Compile-Time Assertions
    /// Fails to compile when not [`claimable`].
    ///
    /// # Examples
    /// ```
    /// use bump_scope::{Bump, BumpAllocator};
    /// let mut bump: Bump = Bump::new();
    ///
    /// {
    ///     let mut guard = bump.mut_begin_scope();
    ///     let bump = guard.scope_by_value();
    ///     bump.alloc_str("Hello, world!").into_ref();
    ///     assert_eq!(bump.allocated(), 13);
    /// }
    ///
    /// assert_eq!(bump.allocated(), 0);
    /// ```
    ///
    /// [`claimable`]: crate::config::BumpConfigBuilder::claimable
    #[inline(always)]
    pub fn mut_begin_scope<E: ErrorMode>(&mut self) -> Result<BumpScopeGuardMut<'_, C, A>, E> {
        self.raw.mut_begin_scope()
    }

    /// Creates a checkpoint of the current bump position.
    ///
    /// The bump position can be reset to this checkpoint with [`reset_to`].
    ///
    /// [`reset_to`]: BumpScope::reset_to
    #[must_use]
    #[inline(always)]
    pub fn checkpoint(&self) -> Checkpoint {
        self.raw.checkpoint()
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
    /// use bump_scope::{Bump, BumpAllocator};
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
    #[inline(always)]
    pub unsafe fn reset_to(&self, checkpoint: Checkpoint) {
        unsafe { self.raw.reset_to(checkpoint) };
    }

    /// Converts this `&mut BumpScope` into an owned `BumpScope`.
    ///
    /// Allocates a chunk if none has been allocated yet.
    ///
    /// This can be used to remove an indirection and allow
    /// for more config conversions via [`change_config`].
    ///
    /// # Errors
    /// Errors if the allocation fails.
    ///
    /// [`change_config`]: BumpScope::change_config
    /// [`mut_change_config`]: BumpScope::mut_change_config
    #[inline]
    pub fn by_value<E: ErrorMode>(&mut self) -> Result<BumpScope<'_, C, A>, E> {
        self.raw.make_allocated::<E>()?;

        // SAFETY: bump scope now points to an allocated chunk
        Ok(unsafe { self.by_value_unchecked() })
    }

    /// # Safety
    ///
    /// This bump scope must point to an allocated chunk.
    #[inline]
    pub(crate) unsafe fn by_value_unchecked(&mut self) -> BumpScope<'_, C, A> {
        debug_assert!(self.stats().current_chunk().is_some());
        unsafe { self.clone_unchecked() }
    }

    /// # Safety
    ///
    /// The caller must ensure that `self` isn't used while the clone is usable.
    #[inline]
    pub(crate) unsafe fn clone_unchecked(&self) -> BumpScope<'a, C, A> {
        Self {
            raw: unsafe { self.raw.clone_unchecked() },
            marker: PhantomData,
        }
    }
}

/// # Claim.
impl<'a, const C: BumpConfig, A: Allocator> BumpScope<'a, C, A> {
    /// Claims exclusive access to the bump allocator from a shared reference.
    ///
    /// This makes it possible to enter scopes while a there are still outstanding
    /// references to that bump allocator.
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
    /// # Examples
    /// ```
    /// use bump_scope::{Bump, extra};
    ///
    /// let bump: Bump = Bump::new();
    /// let vec1: Vec<u8, _> = extra::vec![in &bump; 1, 2, 3];
    /// let vec2: Vec<u8, _> = extra::vec![in &bump; 4, 5, 6];
    ///
    /// bump.claim().scoped(|bump| {
    ///     // ...
    ///     # _ = bump;
    /// });
    ///
    /// assert_eq!(vec1, [1, 2, 3]);
    /// assert_eq!(vec2, [4, 5, 6]);
    /// ```
    ///
    /// [`claimable`]: crate::config::BumpConfigBuilder::claimable
    pub fn claim(&self) -> BumpClaimGuard<'_, 'a, C, A> {
        BumpClaimGuard::new(self)
    }

    /// Returns true if the bump allocator is currently [claimed].
    ///
    /// [claimed]: crate::BumpScope::claim
    #[must_use]
    #[inline(always)]
    pub fn is_claimed(&self) -> bool {
        self.chunk().is_claimed()
    }
}

/// # Miscellaneous.
impl<'a, const C: BumpConfig, A: Allocator> BumpScope<'a, C, A> {
    /// Returns the amount of allocated bytes.
    /// This includes padding and wasted space due to reallocations.
    ///
    /// Equivalent to `.[stats]\().[allocated]\()`.
    ///
    /// [stats]: BumpScope::stats
    /// [allocated]: crate::stats::Stats::allocated
    #[inline]
    pub fn allocated(&self) -> usize {
        self.stats().allocated()
    }

    /// Returns a type which provides statistics about the memory usage of the bump allocator.
    #[must_use]
    #[inline(always)]
    pub fn stats(&self) -> Stats<'a, C> {
        Stats::from_raw_chunk(self.chunk())
    }

    /// Returns a reference to the base allocator.
    #[must_use]
    #[inline(always)]
    pub fn allocator(&self) -> &A {
        &self.raw.allocator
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
    /// use bump_scope_core::Bump;
    ///
    /// let bump: Bump = Bump::new();
    /// assert!(bump.stats().capacity() < 4096);
    ///
    /// bump.reserve(4096);
    /// assert!(bump.stats().capacity() >= 4096);
    /// ```
    ///
    /// [stats]: crate::BumpScope::stats
    /// [remaining]: crate::stats::Stats::remaining
    /// [claimed]: crate::BumpScope::claim
    #[inline(always)]
    pub fn reserve<E: ErrorMode>(&self, additional: usize) -> Result<(), E> {
        self.raw.reserve(additional)
    }
}

/// # Specialized allocation methods.
impl<const C: BumpConfig, A: Allocator> BumpScope<'_, C, A> {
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
    pub fn alloc<E: ErrorMode>(&self, layout: Layout) -> Result<NonNull<u8>, E> {
        self.raw.alloc(layout)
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
    pub fn alloc_sized<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
        self.raw.alloc_sized()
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
    pub fn alloc_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<T>, E> {
        self.raw.alloc_slice(len)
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
    pub fn alloc_slice_for<E: ErrorMode, T>(&self, slice: &[T]) -> Result<NonNull<T>, E> {
        self.raw.alloc_slice_for(slice)
    }

    /// FIXME: proper documentation
    ///
    /// The allocation takes up as much of the free space of the chunk as possible.
    ///
    /// # Errors
    /// Errors if the allocation fails.
    #[inline(always)]
    pub fn prepare_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<[T]>, E> {
        self.raw.prepare_slice(len)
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
    pub unsafe fn commit_slice<T>(&self, ptr: NonNull<T>, len: usize, cap: usize) -> NonNull<[T]> {
        unsafe { self.raw.commit_slice(ptr, len, cap) }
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
    pub unsafe fn shrink_slice<T>(&self, ptr: NonNull<T>, old_len: usize, new_len: usize) -> Option<NonNull<T>> {
        unsafe { self.raw.shrink_slice(ptr, old_len, new_len) }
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
    pub fn prepare_sized_allocation<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
        self.raw.prepare_sized_allocation()
    }
}

/// # Change config.
impl<'a, const C: BumpConfig, A: Allocator> BumpScope<'a, C, A> {
    pub(crate) unsafe fn change_config_unchecked<const NEW_C: BumpConfig>(self) -> BumpScope<'a, NEW_C, A> {
        unsafe { transmute_value(self) }
    }

    /// Changes this `BumpScope`'s `C: BumpConfig` parameter.
    ///
    /// With this method you can:
    /// - toggle [`shrinks`]
    /// - toggle [`deallocates`]
    /// - toggle [`claimable`] *(see panics below)*
    /// - toggle [`const_constructible`]
    /// - increase [`min_align`]
    ///
    /// # Panics
    /// - Panics if [`claimable`] becomes false and <code>self.[is_claimed]\()</code>
    ///
    /// # Compile-Time Assertions
    /// - Fails to compile if [`upwards`] changes
    /// - Fails to compile if [`min_align`] decreases
    ///
    /// [`shrinks`]: crate::config::BumpConfigBuilder::shrinks
    /// [`deallocates`]: crate::config::BumpConfigBuilder::deallocates
    /// [`upwards`]: crate::config::BumpConfigBuilder::upwards
    /// [`min_align`]: crate::config::BumpConfigBuilder::min_align
    /// [`claimable`]: crate::config::BumpConfigBuilder::claimable
    /// [`const_constructible`]: crate::config::BumpConfigBuilder::const_constructible
    /// [is_claimed]: crate::BumpScope::is_claimed
    #[inline]
    pub fn change_config<const NEW_C: BumpConfig>(self) -> BumpScope<'a, NEW_C, A> {
        const_assert_matches_upwards::<C, NEW_C>();

        if unlikely(!config!(NEW_C, claimable) && self.is_claimed()) {
            error_mode::panic::claimed();
        }

        const {
            assert!(
                config!(NEW_C, min_align) >= config!(min_align),
                "can't decrease `min_align` using `change_config`"
            );
        }

        // No need to check const_constructible, a scope by value must have only been created
        // with an allocated chunk. See `by_value`.

        self.raw.align_to(config!(NEW_C, min_align));

        unsafe { self.change_config_unchecked() }
    }

    /// Changes this `&BumpScope`'s `C: BumpConfig` parameter.
    ///
    /// With this method you can:
    /// - toggle [`shrinks`]
    /// - toggle [`deallocates`]
    /// - disable [`const_constructible`] *(see panics below)*
    ///
    /// # Panics
    /// - Panics if [`const_constructible`] becomes false and `self` has no chunks
    ///
    /// # Compile-Time Assertions
    /// - Fails to compile if [`upwards`] changes
    /// - Fails to compile if [`claimable`] changes
    /// - Fails to compile if [`min_align`] changes
    ///
    /// [`shrinks`]: crate::config::BumpConfigBuilder::shrinks
    /// [`deallocates`]: crate::config::BumpConfigBuilder::deallocates
    /// [`upwards`]: crate::config::BumpConfigBuilder::upwards
    /// [`claimable`]: crate::config::BumpConfigBuilder::claimable
    /// [`const_constructible`]: crate::config::BumpConfigBuilder::const_constructible
    /// [`min_align`]: crate::config::BumpConfigBuilder::min_align
    #[inline]
    pub fn ref_change_config<const NEW_C: BumpConfig>(&self) -> &BumpScope<'a, NEW_C, A> {
        self.raw.assert_valid_ref_change_config::<NEW_C>();
        unsafe { transmute_ref(self) }
    }

    /// Changes this `&mut BumpScope`'s `C: BumpConfig` parameter.
    ///
    /// With this method you can:
    /// - toggle [`shrinks`]
    /// - toggle [`deallocates`]
    /// - increase [`min_align`]
    ///
    /// # Compile-Time Assertions
    /// - Fails to compile if [`upwards`] changes
    /// - Fails to compile if [`claimable`] changes
    /// - Fails to compile if [`const_constructible`] changes
    /// - Fails to compile if [`min_align`] decreases
    ///
    /// [`shrinks`]: crate::config::BumpConfigBuilder::shrinks
    /// [`deallocates`]: crate::config::BumpConfigBuilder::deallocates
    /// [`upwards`]: crate::config::BumpConfigBuilder::upwards
    /// [`claimable`]: crate::config::BumpConfigBuilder::claimable
    /// [`const_constructible`]: crate::config::BumpConfigBuilder::const_constructible
    /// [`min_align`]: crate::config::BumpConfigBuilder::min_align
    #[inline]
    pub fn mut_change_config<const NEW_C: BumpConfig>(&mut self) -> &mut BumpScope<'a, NEW_C, A> {
        self.raw.assert_valid_mut_change_config::<NEW_C>();
        unsafe { transmute_mut(self) }
    }

    /// Calls `f` on a child scope with a new config.
    ///
    /// # Compile-Time Assertions
    /// - Fails to compile if [`upwards`] changes
    ///
    /// # Errors
    /// - Errors if the allocation fails
    ///
    /// [`upwards`]: crate::config::BumpConfigBuilder::upwards
    /// [`claimable`]: crate::config::BumpConfigBuilder::claimable
    /// [claimed]: crate::BumpScope::is_claimed
    /// [`const_constructible`]: crate::config::BumpConfigBuilder::const_constructible
    ///
    /// # Examples
    ///
    /// ```
    /// use bump_scope::{Bump, BumpAllocator, config::{BumpConfig, BumpConfigBuilder}};
    ///
    /// const CONFIG_MIN_ALIGN_8: BumpConfig = BumpConfigBuilder::new()
    ///     .min_align(8)
    ///     .build();
    ///
    /// let mut bump: Bump = Bump::new();
    ///
    /// // bump starts off by being aligned to 16
    /// assert!(bump.stats().bump_position().unwrap().addr().get() % 16 == 0);
    ///
    /// // allocate one byte
    /// bump.alloc(1u8).into_ref();
    ///
    /// // now the bump is only aligned to 1
    /// // (if our `MIN_ALIGN` was higher, it would be that)
    /// assert!(bump.stats().bump_position().unwrap().addr().get() % 2 == 1);
    /// assert_eq!(bump.allocated(), 1);
    ///
    /// bump.scoped_with_config::<CONFIG_MIN_ALIGN_8, ()>(|bump| {
    ///    // in here, the bump will have the specified minimum alignment of 8
    ///    assert!(bump.stats().bump_position().unwrap().addr().get() % 8 == 0);
    ///    assert_eq!(bump.allocated(), 8);
    ///
    ///    // allocating a value with its size being a multiple of 8 will no longer have
    ///    // to align the bump pointer before allocation
    ///    bump.alloc(1u64).into_ref();
    ///    assert!(bump.stats().bump_position().unwrap().addr().get() % 8 == 0);
    ///    assert_eq!(bump.allocated(), 16);
    ///    
    ///    // allocating a value smaller than the minimum alignment must align the bump pointer
    ///    // after the allocation, resulting in some wasted space
    ///    bump.alloc(1u8).into_ref();
    ///    assert!(bump.stats().bump_position().unwrap().addr().get() % 8 == 0);
    ///    assert_eq!(bump.allocated(), 24);
    /// });
    ///
    /// assert_eq!(bump.allocated(), 1);
    /// ```
    ///
    /// [claimed]: crate::BumpScope::claim
    #[inline(always)]
    pub fn scoped_with_config<const NEW_C: BumpConfig, E: ErrorMode, R>(
        &mut self,
        f: impl FnOnce(BumpScope<'_, NEW_C, A>) -> R,
    ) -> Result<R, E> {
        self.raw.scoped_with_config(f)
    }
}

/// # Very low level apis.
impl<const C: BumpConfig, A: Allocator> BumpScope<'_, C, A> {
    /// Returns the bump pointer.
    #[doc(hidden)]
    #[inline(always)]
    pub fn pos(&self) -> NonNull<u8> {
        self.chunk().pos()
    }

    /// Sets the bump pointer.
    #[doc(hidden)]
    #[inline(always)]
    pub unsafe fn set_pos(&self, addr: usize) {
        // SAFETY: callee must guarantee that the chunk is allocated
        unsafe { self.chunk().as_allocated_unchecked().set_pos_addr(addr) };
    }
}

unsafe impl<const C: BumpConfig, A: Allocator> Allocator for BumpScope<'_, C, A> {
    #[inline(always)]
    fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        self.raw.allocate(layout)
    }

    #[inline(always)]
    unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
        unsafe { self.raw.deallocate(ptr, layout) };
    }

    #[inline(always)]
    fn allocate_zeroed(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        self.raw.allocate_zeroed(layout)
    }

    #[inline(always)]
    unsafe fn grow(&self, ptr: NonNull<u8>, old_layout: Layout, new_layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        unsafe { self.raw.grow(ptr, old_layout, new_layout) }
    }

    #[inline(always)]
    unsafe fn grow_zeroed(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        unsafe { self.raw.grow_zeroed(ptr, old_layout, new_layout) }
    }

    #[inline(always)]
    unsafe fn shrink(&self, ptr: NonNull<u8>, old_layout: Layout, new_layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        unsafe { self.raw.shrink(ptr, old_layout, new_layout) }
    }
}
