use core::{
    alloc::{AllocError, Allocator, Layout},
    cell::Cell,
    fmt,
    ptr::NonNull,
};

use crate::{
    BumpScopeGuard, BumpScopeGuardMut, Checkpoint, ErrorMode,
    base_allocator_storage::BaseAllocatorStorage,
    bump_scope::BumpScope,
    chunk_size::{ChunkLayout, ChunkSize, ChunkSizeCapacity, ChunkSizeDefault},
    chunk_types::{AllocatedChunk, Chunk},
    config::{BumpConfig, config},
    destructure::destructure,
    error_mode,
    polyfill::hint::unlikely,
    raw_bump::RawBump,
    stats::Stats,
    util::{const_assert_matches_upwards, transmute_mut, transmute_ref, transmute_value},
};

/// The bump allocator.
///
/// # Generic parameters
/// - **`C`** — the bump allocator config, see [`config`](crate::config)
/// - **`A`** — the base allocator, defaults to `Global`
///
/// # Constructors
/// - without allocating a chunk: [`const_new_in`]
/// - with the [`default_initial_chunk_size`]: [`new_in`]
/// - with a custom initial chunk size: [`with_size_in`]
/// - with capacity for a layout: [`with_capacity_in`]
///
/// [`const_new_in`]: Bump::const_new_in
/// [`new_in`]: Bump::new_in
/// [`with_size_in`]: Bump::with_size_in
/// [`with_capacity_in`]: Bump::with_capacity_in
///
/// [`default_initial_chunk_size`]: crate::config::BumpConfigBuilder::default_initial_chunk_size
pub struct Bump<const C: BumpConfig, A: Allocator> {
    raw: RawBump<C, A>,
}

/// # Private methods.
impl<const C: BumpConfig, A: Allocator> Bump<C, A> {
    #[inline(always)]
    pub(crate) fn chunk(&self) -> Chunk<C> {
        self.raw.chunk.get()
    }

    #[inline(always)]
    pub(crate) fn set_chunk(&self, chunk: Chunk<C>) {
        self.raw.chunk.set(chunk);
    }
}

/// Constructors.
impl<const C: BumpConfig, A: Allocator> Bump<C, A> {
    /// Constructs a new `Bump` without allocating a chunk.
    ///
    /// # Panics
    /// Panics when not [`const_constructible`].
    ///
    /// # Examples
    /// ```
    /// # extern crate alloc;
    /// use alloc::alloc::Global;
    /// use bump_scope_core::config::DEFAULT_BUMP_CONFIG;
    ///
    /// type Bump = bump_scope_core::Bump<DEFAULT_BUMP_CONFIG, Global>;
    ///
    /// let bump = Bump::const_new_in(Global);
    /// # _ = bump;
    /// ```
    ///
    /// [`const_constructible`]: crate::config::BumpConfigBuilder::const_constructible
    #[inline(always)]
    pub const fn const_new_in(allocator: A) -> Self {
        assert!(config!(const_constructible));

        Self {
            raw: RawBump {
                chunk: Cell::new(Chunk::CONST_CONSTRUCTED),
                allocator: BaseAllocatorStorage::new(allocator),
            },
        }
    }

    /// Constructs a new `Bump` with a default size hint for the first chunk.
    ///
    /// This is equivalent to <code>[with_size_in][]([default_initial_chunk_size], allocator)</code>.
    ///
    /// # Errors
    /// Errors if the allocation fails.
    ///
    /// # Examples
    /// ```
    /// # extern crate alloc;
    /// use alloc::alloc::Global;
    /// use bump_scope_core::config::DEFAULT_BUMP_CONFIG;
    ///
    /// type Bump = bump_scope_core::Bump<DEFAULT_BUMP_CONFIG, Global>;
    ///
    /// let bump = Bump::new_in(Global)?;
    /// # _ = bump;
    /// # Ok::<(), !>(())
    /// ```
    ///
    /// [with_size_in]: Bump::with_size_in
    /// [default_initial_chunk_size]: crate::config::BumpConfigBuilder::default_initial_chunk_size
    #[inline(always)]
    pub fn new_in<E: ErrorMode>(allocator: A) -> Result<Self, E> {
        Self::allocated_new(ChunkSizeDefault, allocator)
    }

    /// Constructs a new `Bump` with a size for the first chunk.
    ///
    /// If you want to ensure a specific capacity, use [`with_capacity_in`](Self::with_capacity_in) instead.
    ///
    /// The layout size that is finally requested from the base allocator may be larger due to alignment and because
    /// we currently round it up to either the next power of two or the next multiple of `0x1000`, whichever is smaller.
    ///
    /// If the base allocator returns a memory block that is larger than requested, then the chunk will use the extra space.
    ///
    /// **Disclaimer:** The way in which the chunk layout is calculated might change.
    /// Such a change is not considered semver breaking.
    ///
    /// # Errors
    /// Errors if the allocation fails.
    ///
    /// # Examples
    /// ```
    /// # extern crate alloc;
    /// use alloc::alloc::Global;
    /// use bump_scope_core::config::DEFAULT_BUMP_CONFIG;
    ///
    /// type Bump = bump_scope_core::Bump<DEFAULT_BUMP_CONFIG, Global>;
    ///
    /// // `Bump` with a 1 Mebibyte sized chunk
    /// let bump_1mib = Bump::with_size_in(1024 * 1024, Global)?;
    /// # _ = bump_1mib;
    /// # Ok::<(), !>(())
    /// ```
    #[inline(always)]
    pub fn with_size_in<E: ErrorMode>(size: usize, allocator: A) -> Result<Self, E> {
        Self::allocated_new(ChunkSize(size), allocator)
    }

    /// Constructs a new `Bump` with at least enough space for `layout`.
    ///
    /// To construct a `Bump` with a size hint use <code>[with_size_in](Bump::with_size_in)</code> instead.
    ///
    /// # Errors
    /// Errors if the allocation fails.
    ///
    /// # Examples
    /// ```
    /// # extern crate alloc;
    /// use alloc::alloc::{Global, Layout};
    /// use bump_scope_core::config::DEFAULT_BUMP_CONFIG;
    ///
    /// type Bump = bump_scope_core::Bump<DEFAULT_BUMP_CONFIG, Global>;
    ///
    /// let layout = Layout::array::<u8>(1234).unwrap();
    /// let bump: Bump = Bump::with_capacity_in(layout, Global)?;
    /// assert!(bump.stats().capacity() >= layout.size());
    /// # Ok::<(), !>(())
    /// ```
    #[inline(always)]
    pub fn with_capacity_in<E: ErrorMode>(layout: Layout, allocator: A) -> Result<Self, E> {
        Self::allocated_new(ChunkSizeCapacity(layout), allocator)
    }

    #[inline(always)]
    fn allocated_new<E: ErrorMode>(size: impl ChunkLayout, allocator: A) -> Result<Self, E> {
        Ok(Self {
            raw: RawBump {
                chunk: Cell::new(Chunk::from_allocated(AllocatedChunk::new_first::<E, A>(size, &allocator)?)),
                allocator: BaseAllocatorStorage::new(allocator),
            },
        })
    }
}

impl<const C: BumpConfig, A: Allocator> Drop for Bump<C, A> {
    fn drop(&mut self) {
        let Some(mut chunk) = self.chunk().as_allocated() else {
            return;
        };

        while let Some(prev) = chunk.prev() {
            chunk = prev;
        }

        while let Some(next) = chunk.next() {
            let ptr = chunk.chunk_start();
            let layout = chunk.layout();
            unsafe { self.allocator().deallocate(ptr, layout) };
            chunk = next;
        }

        let ptr = chunk.chunk_start();
        let layout = chunk.layout();
        unsafe { self.allocator().deallocate(ptr, layout) };
    }
}

impl<const C: BumpConfig, A: Allocator> fmt::Debug for Bump<C, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.stats().debug_format("Bump", f)
    }
}

/// # Create child scopes.
impl<const C: BumpConfig, A: Allocator> Bump<C, A> {
    /// See [`BumpScope::begin_scope`].
    #[inline(always)]
    #[expect(clippy::missing_errors_doc, reason = "forwarding")]
    pub fn begin_scope<E: ErrorMode>(&self) -> Result<BumpScopeGuard<'_, C, A>, E> {
        self.raw.begin_scope()
    }

    /// See [`BumpScope::mut_begin_scope`].
    #[inline(always)]
    #[expect(clippy::missing_errors_doc, reason = "forwarding")]
    pub fn mut_begin_scope<E: ErrorMode>(&mut self) -> Result<BumpScopeGuardMut<'_, C, A>, E> {
        self.raw.mut_begin_scope()
    }

    /// See [`BumpScope::checkpoint`].
    #[must_use]
    #[inline(always)]
    pub fn checkpoint(&self) -> Checkpoint {
        self.raw.checkpoint()
    }

    /// See [`BumpScope::reset_to`].
    #[inline(always)]
    #[expect(clippy::missing_safety_doc)]
    pub unsafe fn reset_to(&self, checkpoint: Checkpoint) {
        unsafe { self.raw.reset_to(checkpoint) };
    }

    /// Resets this bump allocator and deallocates all but the largest chunk.
    ///
    /// This deallocates all allocations at once by resetting
    /// the bump pointer to the start of the retained chunk.
    ///
    /// For a version of this function that doesn't deallocate chunks, see [`reset_to_start`].
    ///
    /// [`reset_to_start`]: Self::reset_to_start
    ///
    /// # Examples
    ///
    /// Basic usage:
    ///
    /// ```
    /// use bump_scope::{Bump, BumpAllocator};
    ///
    /// let mut scratch_allocator: Bump = Bump::new();
    /// let items = [1, 2, 3];
    ///
    /// for item in items {
    ///     // the scratch allocator is empty
    ///     assert_eq!(scratch_allocator.allocated(), 0);
    ///
    ///     // allocate on scratch allocator...
    ///     let _ = scratch_allocator.alloc_fmt(format_args!("hello {item}"));
    ///
    ///     // reset the scratch allocator for the next iteration
    ///     scratch_allocator.reset();
    /// }
    /// ```
    ///
    /// Detailed behavior:
    ///
    /// ```
    /// use bump_scope::{Bump, BumpAllocator};
    ///
    /// let mut bump: Bump = Bump::with_size(512);
    ///
    /// // won't fit in the first chunk, will be allocated in another chunk
    /// bump.alloc_uninit_slice::<u8>(600).into_ref();
    ///
    /// let chunks = bump.stats().small_to_big().collect::<Vec<_>>();
    /// assert_eq!(chunks.len(), 2);
    /// assert!(chunks[0].size() < chunks[1].size());
    /// assert_eq!(chunks[0].allocated(), 0);
    /// assert_eq!(chunks[1].allocated(), 600);
    /// let last_chunk_size = chunks[1].size();
    ///
    /// bump.reset();
    ///
    /// let chunks = bump.stats().small_to_big().collect::<Vec<_>>();
    /// assert_eq!(chunks.len(), 1);
    /// assert_eq!(chunks[0].size(), last_chunk_size);
    /// assert_eq!(chunks[0].allocated(), 0);
    /// ```
    pub fn reset(&mut self) {
        let Some(mut chunk) = self.chunk().as_allocated() else {
            return;
        };

        // go to the first chunk
        while let Some(prev) = chunk.prev() {
            chunk = prev;
        }

        // deallocate all chunks except the last
        while let Some(next) = chunk.next() {
            let ptr = chunk.chunk_start();
            let layout = chunk.layout();
            unsafe { self.allocator().deallocate(ptr, layout) };
            chunk = next;
        }

        chunk.mut_clear_prev();
        chunk.reset();
        self.set_chunk(Chunk::from_allocated(chunk));
    }

    /// Resets this bump allocator.
    ///
    /// This deallocates all allocations at once by resetting
    /// the bump pointer to the start of the first chunk.
    ///
    /// For a version of this function that also deallocates chunks, see [`reset`].
    ///
    /// [`reset`]: Self::reset
    ///
    /// # Examples
    ///
    /// Basic usage:
    ///
    /// ```
    /// use bump_scope::{Bump, BumpAllocator};
    ///
    /// let mut scratch_allocator: Bump = Bump::new();
    /// let items = [1, 2, 3];
    ///
    /// for item in items {
    ///     // the scratch allocator is empty
    ///     assert_eq!(scratch_allocator.allocated(), 0);
    ///
    ///     // allocate on scratch allocator...
    ///     let _ = scratch_allocator.alloc_fmt(format_args!("hello {item}"));
    ///
    ///     // reset the scratch allocator for the next iteration
    ///     scratch_allocator.reset_to_start();
    /// }
    /// ```
    ///
    /// Detailed behavior:
    ///
    /// ```
    /// use bump_scope::{Bump, BumpAllocator};
    ///
    /// let mut bump: Bump = Bump::with_size(512);
    ///
    /// // won't fit in the first chunk, will be allocated in another chunk
    /// bump.alloc_uninit_slice::<u8>(600).into_ref();
    ///
    /// let chunks = bump.stats().small_to_big().collect::<Vec<_>>();
    /// assert_eq!(chunks.len(), 2);
    /// assert!(chunks[0].size() < chunks[1].size());
    /// assert_eq!(chunks[0].allocated(), 0);
    /// assert_eq!(chunks[1].allocated(), 600);
    ///
    /// bump.reset_to_start();
    ///
    /// // we still have two chunks...
    /// assert_eq!(bump.stats().count(), 2);
    ///
    /// // ... but everything is deallocated
    /// assert_eq!(bump.allocated(), 0);
    ///
    /// // we are back at the first chunk
    /// assert!(bump.stats().current_chunk().unwrap().prev().is_none());
    /// ```
    pub fn reset_to_start(&mut self) {
        // SAFETY: by taking a mutable reference to self, we invalidate all memory blocks
        //         see: https://doc.rust-lang.org/nightly/std/alloc/trait.Allocator.html#invalidating-memory-blocks
        unsafe { self.raw.reset_to_start() }
    }
}

/// # Claim.
impl<const C: BumpConfig, A: Allocator> Bump<C, A> {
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
impl<const C: BumpConfig, A: Allocator> Bump<C, A> {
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
    pub fn stats(&self) -> Stats<'_, C> {
        Stats::from_raw_chunk(self.chunk())
    }

    /// Returns a reference to the base allocator.
    #[must_use]
    #[inline(always)]
    pub fn allocator(&self) -> &A {
        &self.raw.allocator
    }

    /// See [`BumpScope::reserve`].
    #[inline(always)]
    #[expect(clippy::missing_errors_doc, reason = "forwarding")]
    pub fn reserve<E: ErrorMode>(&self, additional: usize) -> Result<(), E> {
        self.raw.reserve(additional)
    }
}

/// # Change config.
impl<const C: BumpConfig, A: Allocator> Bump<C, A> {
    /// Changes this `Bump`'s `C: BumpConfig` parameter.
    ///
    /// With this method you can:
    /// - toggle [`shrinks`]
    /// - toggle [`deallocates`]
    /// - toggle [`claimable`] *(see panics below)*
    /// - toggle [`const_constructible`] *(see panics below)*
    /// - change [`min_align`]
    ///
    /// # Panics
    /// - Panics if [`claimable`] becomes false and <code>self.[is_claimed]\()</code>
    /// - Panics if [`const_constructible`] becomes false and `self` has no chunks
    ///
    /// # Compile-Time Assertions
    /// - Fails to compile if [`upwards`] changes
    ///
    /// [`shrinks`]: crate::config::BumpConfigBuilder::shrinks
    /// [`deallocates`]: crate::config::BumpConfigBuilder::deallocates
    /// [`upwards`]: crate::config::BumpConfigBuilder::upwards
    /// [`claimable`]: crate::config::BumpConfigBuilder::claimable
    /// [`const_constructible`]: crate::config::BumpConfigBuilder::const_constructible
    /// [`min_align`]: crate::config::BumpConfigBuilder::min_align
    /// [is_claimed]: crate::Bump::is_claimed
    #[inline]
    pub fn change_config<const NEW_C: BumpConfig>(self) -> Bump<NEW_C, A> {
        const_assert_matches_upwards::<C, NEW_C>();

        if unlikely(!config!(NEW_C, claimable) && self.is_claimed()) {
            error_mode::panic::claimed();
        }

        if unlikely(!config!(NEW_C, const_constructible) && self.stats().current_chunk().is_none()) {
            error_mode::panic::unallocated();
        }

        self.raw.align_to(config!(NEW_C, min_align));

        unsafe { transmute_value(self) }
    }

    /// See [`BumpScope::ref_change_config`].
    #[inline]
    pub fn ref_change_config<const NEW_C: BumpConfig>(&self) -> &Bump<NEW_C, A> {
        self.raw.assert_valid_ref_change_config::<NEW_C>();
        unsafe { transmute_ref(self) }
    }

    /// See [`BumpScope::mut_change_config`].
    #[inline]
    pub fn mut_change_config<const NEW_C: BumpConfig>(&mut self) -> &mut Bump<NEW_C, A> {
        self.raw.assert_valid_mut_change_config::<NEW_C>();
        unsafe { transmute_mut(self) }
    }

    /// See [`BumpScope::scoped_with_config`].
    #[inline(always)]
    #[expect(clippy::missing_errors_doc, reason = "forwarding")]
    pub fn scoped_with_config<const NEW_C: BumpConfig, E: ErrorMode, R>(
        &mut self,
        f: impl FnOnce(BumpScope<'_, NEW_C, A>) -> R,
    ) -> Result<R, E> {
        self.raw.scoped_with_config::<NEW_C, E, R>(f)
    }
}

/// # Specialized allocation methods.
impl<const C: BumpConfig, A: Allocator> Bump<C, A> {
    /// See [`BumpScope::alloc`].
    #[inline(always)]
    #[expect(clippy::missing_errors_doc, reason = "forwarding")]
    pub fn alloc<E: ErrorMode>(&self, layout: Layout) -> Result<NonNull<u8>, E> {
        self.raw.alloc(layout)
    }

    /// See [`BumpScope::alloc_sized`].
    #[inline(always)]
    #[expect(clippy::missing_errors_doc, reason = "forwarding")]
    pub fn alloc_sized<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
        self.raw.alloc_sized()
    }

    /// See [`BumpScope::alloc_slice`].
    #[inline(always)]
    #[expect(clippy::missing_errors_doc, reason = "forwarding")]
    pub fn alloc_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<T>, E> {
        self.raw.alloc_slice(len)
    }

    /// See [`BumpScope::alloc_slice_for`].
    #[inline(always)]
    #[expect(clippy::missing_errors_doc, reason = "forwarding")]
    pub fn alloc_slice_for<E: ErrorMode, T>(&self, slice: &[T]) -> Result<NonNull<T>, E> {
        self.raw.alloc_slice_for(slice)
    }

    /// See [`BumpScope::prepare_slice`].
    #[inline(always)]
    #[expect(clippy::missing_errors_doc, reason = "forwarding")]
    pub fn prepare_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<[T]>, E> {
        self.raw.prepare_slice(len)
    }

    /// See [`BumpScope::commit_slice`].
    #[inline(always)]
    #[expect(clippy::missing_safety_doc, reason = "forwarding")]
    pub unsafe fn commit_slice<T>(&self, ptr: NonNull<T>, len: usize, cap: usize) -> NonNull<[T]> {
        unsafe { self.raw.commit_slice(ptr, len, cap) }
    }

    /// See [`BumpScope::shrink_slice`].
    #[inline(always)]
    #[expect(clippy::missing_safety_doc, reason = "forwarding")]
    pub unsafe fn shrink_slice<T>(&self, ptr: NonNull<T>, old_len: usize, new_len: usize) -> Option<NonNull<T>> {
        unsafe { self.raw.shrink_slice(ptr, old_len, new_len) }
    }

    /// See [`BumpScope::prepare_sized_allocation`].
    #[inline(always)]
    #[expect(clippy::missing_errors_doc, reason = "forwarding")]
    pub fn prepare_sized_allocation<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
        self.raw.prepare_sized_allocation()
    }
}

/// # Very low level apis.
impl<const C: BumpConfig, A: Allocator> Bump<C, A> {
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

    /// Converts this `Bump` into a raw pointer.
    ///
    /// ```
    /// use bump_scope::{Bump, BumpAllocator};
    /// let bump: Bump = Bump::new();
    ///
    /// bump.alloc_str("Hello, ").into_ref();
    ///
    /// let (ptr, alloc) = bump.into_raw_parts();
    /// let bump: Bump = unsafe { Bump::from_raw_parts(ptr, alloc) };
    ///
    /// bump.alloc_str("World!").into_ref();
    /// # assert_eq!(bump.allocated(), 13);
    /// ```
    #[inline]
    #[must_use]
    pub fn into_raw_parts(self) -> (NonNull<()>, A) {
        destructure!(let Self { raw } = self);
        destructure!(let RawBump<C, A> { chunk, allocator } = raw);
        let ptr = chunk.get().as_ptr();
        // SAFETY: `Bump` does store the base allocator
        let alloc = unsafe { allocator.into_inner() };
        (ptr, alloc)
    }

    /// Converts the raw pointer that was created with [`into_raw_parts`] back into a `Bump`.
    ///
    /// # Safety
    /// - `ptr` and `allocator` must come from the same call to [`into_raw_parts`].
    /// - This function must only be called once with this `ptr`.
    /// - The config must match the original one.
    ///
    /// [`into_raw_parts`]: Bump::into_raw_parts
    #[inline]
    #[must_use]
    pub unsafe fn from_raw_parts(ptr: NonNull<()>, allocator: A) -> Self {
        Self {
            raw: RawBump {
                chunk: Cell::new(unsafe { Chunk::from_ptr(ptr.cast()) }),
                allocator: BaseAllocatorStorage::new(allocator),
            },
        }
    }
}

unsafe impl<const C: BumpConfig, A: Allocator> Allocator for Bump<C, A> {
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
