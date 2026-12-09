use core::{
    alloc::{AllocError, Allocator, Layout},
    fmt,
    ptr::NonNull,
};

use crate::{
    BumpAllocator, BumpScopeGuard, ErrorMode,
    chunk_size::{ChunkSize, ChunkSizeCapacity, ChunkSizeDefault},
    chunk_types::Chunk,
    config::{BumpConfig, DEFAULT_BUMP_CONFIG, config},
    const_default::ConstDefault,
    destructure::destructure,
    error_mode,
    global::Global,
    polyfill::hint::unlikely,
    raw_bump::RawBump,
    stats::Stats,
    util::{const_assert_matches_upwards, transmute_mut, transmute_ref, transmute_value},
};

#[cfg(feature = "panic-on-alloc")]
use crate::error_mode::panic_on_error;

#[allow(unused_imports, reason = "for doc")]
use crate::BumpScope;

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
pub struct Bump<const C: BumpConfig = DEFAULT_BUMP_CONFIG, A: Allocator = Global> {
    raw: RawBump<C, A>,
}

/// # Private methods.
impl<const C: BumpConfig, A: Allocator> Bump<C, A> {
    #[inline(always)]
    pub(crate) fn chunk(&self) -> Chunk<C> {
        self.raw.chunk()
    }

    #[inline(always)]
    pub(crate) fn set_chunk(&self, chunk: Chunk<C>) {
        self.raw.set_chunk(chunk);
    }
}

#[cfg(feature = "panic-on-alloc")]
impl<const C: BumpConfig, A: Allocator + Default> Default for Bump<C, A> {
    /// With [`const_constructible`] this acts like [`const_new`], otherwise it acts like [`new`].
    ///
    /// [`const_constructible`]: crate::config::BumpConfigBuilder::const_constructible
    /// [`new`]: Bump::new
    /// [`const_new`]: Bump::const_new
    #[inline(always)]
    fn default() -> Self {
        if config!(const_constructible) {
            // can't use `Bump::const_new`, since it has a const assertion
            let raw = RawBump::const_new_in(A::default());
            Self { raw }
        } else {
            Bump::new()
        }
    }
}

/// Constructors.
impl<const C: BumpConfig, A: Allocator> Bump<C, A> {
    /// Constructs a new `Bump` without allocating a chunk.
    ///
    /// # Compile-Time Assertions
    /// Fails to compile when not [`const_constructible`].
    ///
    /// # Examples
    ///
    /// ```
    /// type Bump = bump_scope_core::Bump;
    ///
    /// let bump = Bump::const_new();
    /// # _ = bump;
    /// ```
    ///
    /// [`const_constructible`]: crate::config::BumpConfigBuilder::const_constructible
    #[must_use]
    #[expect(private_bounds)]
    pub const fn const_new() -> Self
    where
        A: ConstDefault,
    {
        Bump::const_new_in(A::CONST_DEFAULT)
    }

    /// Constructs a new `Bump` without allocating a chunk.
    ///
    /// # Panics
    /// Panics when not [`const_constructible`].
    ///
    /// # Examples
    /// ```
    /// # extern crate alloc;
    /// use alloc::alloc::Global;
    /// type Bump = bump_scope_core::Bump;
    ///
    /// let bump = Bump::const_new_in(Global);
    /// # _ = bump;
    /// ```
    ///
    /// [`const_constructible`]: crate::config::BumpConfigBuilder::const_constructible
    #[must_use]
    #[inline(always)]
    pub const fn const_new_in(allocator: A) -> Self {
        // FIXME: make this a const assert
        assert!(config!(const_constructible));
        let raw = RawBump::const_new_in(allocator);
        Self { raw }
    }

    /// Constructs a new `Bump` with a default size hint for the first chunk.
    ///
    /// This is equivalent to <code>[with_size][]([default_initial_chunk_size], allocator)</code>.
    ///
    /// # Errors
    /// Errors if the allocation fails.
    ///
    /// # Examples
    /// ```
    /// # extern crate alloc;
    /// type Bump = bump_scope_core::Bump;
    ///
    /// let bump = Bump::new();
    /// # _ = bump;
    /// ```
    ///
    /// [with_size]: Bump::with_size
    /// [default_initial_chunk_size]: crate::config::BumpConfigBuilder::default_initial_chunk_size
    #[must_use]
    #[inline(always)]
    #[cfg(feature = "panic-on-alloc")]
    pub fn new() -> Self
    where
        A: Default,
    {
        Bump::new_in(A::default())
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
    /// type Bump = bump_scope_core::Bump;
    ///
    /// let bump = Bump::new_in(Global);
    /// # _ = bump;
    /// ```
    ///
    /// [with_size_in]: Bump::with_size_in
    /// [default_initial_chunk_size]: crate::config::BumpConfigBuilder::default_initial_chunk_size
    #[must_use]
    #[inline(always)]
    #[cfg(feature = "panic-on-alloc")]
    pub fn new_in(allocator: A) -> Self {
        let raw = panic_on_error(RawBump::new_in(ChunkSizeDefault, allocator));
        Self { raw }
    }

    /// Constructs a new `Bump` with a default size hint for the first chunk.
    ///
    /// This is equivalent to <code>[try_with_size][]([default_initial_chunk_size], allocator)</code>.
    ///
    /// # Errors
    /// Errors if the allocation fails.
    ///
    /// # Examples
    /// ```
    /// # extern crate alloc;
    /// type Bump = bump_scope_core::Bump;
    ///
    /// let bump = Bump::try_new()?;
    /// # _ = bump;
    /// # Ok::<(), core::alloc::AllocError>(())
    /// ```
    ///
    /// [try_with_size]: Bump::try_with_size
    /// [default_initial_chunk_size]: crate::config::BumpConfigBuilder::default_initial_chunk_size
    #[inline(always)]
    pub fn try_new() -> Result<Self, AllocError>
    where
        A: Default,
    {
        Bump::try_new_in(A::default())
    }

    /// Constructs a new `Bump` with a default size hint for the first chunk.
    ///
    /// This is equivalent to <code>[try_with_size_in][]([default_initial_chunk_size], allocator)</code>.
    ///
    /// # Errors
    /// Errors if the allocation fails.
    ///
    /// # Examples
    /// ```
    /// # extern crate alloc;
    /// use alloc::alloc::Global;
    /// type Bump = bump_scope_core::Bump;
    ///
    /// let bump = Bump::try_new_in(Global)?;
    /// # _ = bump;
    /// # Ok::<(), core::alloc::AllocError>(())
    /// ```
    ///
    /// [try_with_size_in]: Bump::try_with_size_in
    /// [default_initial_chunk_size]: crate::config::BumpConfigBuilder::default_initial_chunk_size
    #[inline(always)]
    pub fn try_new_in(allocator: A) -> Result<Self, AllocError> {
        let raw = RawBump::new_in(ChunkSizeDefault, allocator)?;
        Ok(Self { raw })
    }

    /// Constructs a new `Bump` with a size for the first chunk.
    ///
    /// If you want to ensure a specific capacity, use [`with_capacity`](Self::with_capacity) instead.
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
    /// type Bump = bump_scope_core::Bump;
    ///
    /// // `Bump` with a 1 Mebibyte sized chunk
    /// let bump_1mib = Bump::with_size(1024 * 1024);
    /// # _ = bump_1mib;
    /// ```
    #[must_use]
    #[inline(always)]
    #[cfg(feature = "panic-on-alloc")]
    pub fn with_size(size: usize) -> Self
    where
        A: Default,
    {
        Bump::with_size_in(size, A::default())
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
    /// type Bump = bump_scope_core::Bump;
    ///
    /// // `Bump` with a 1 Mebibyte sized chunk
    /// let bump_1mib = Bump::with_size_in(1024 * 1024, Global);
    /// # _ = bump_1mib;
    /// ```
    #[must_use]
    #[inline(always)]
    #[cfg(feature = "panic-on-alloc")]
    pub fn with_size_in(size: usize, allocator: A) -> Self {
        let raw = panic_on_error(RawBump::new_in(ChunkSize(size), allocator));
        Self { raw }
    }

    /// Constructs a new `Bump` with a size for the first chunk.
    ///
    /// If you want to ensure a specific capacity, use [`try_with_capacity`](Self::try_with_capacity) instead.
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
    /// type Bump = bump_scope_core::Bump;
    ///
    /// // `Bump` with a 1 Mebibyte sized chunk
    /// let bump_1mib = Bump::try_with_size(1024 * 1024)?;
    /// # _ = bump_1mib;
    /// # Ok::<(), core::alloc::AllocError>(())
    /// ```
    #[inline(always)]
    pub fn try_with_size(size: usize) -> Result<Self, AllocError>
    where
        A: Default,
    {
        Bump::try_with_size_in(size, A::default())
    }

    /// Constructs a new `Bump` with a size for the first chunk.
    ///
    /// If you want to ensure a specific capacity, use [`try_with_capacity_in`](Self::try_with_capacity_in) instead.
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
    /// type Bump = bump_scope_core::Bump;
    ///
    /// // `Bump` with a 1 Mebibyte sized chunk
    /// let bump_1mib = Bump::try_with_size_in(1024 * 1024, Global)?;
    /// # _ = bump_1mib;
    /// # Ok::<(), core::alloc::AllocError>(())
    /// ```
    #[inline(always)]
    pub fn try_with_size_in(size: usize, allocator: A) -> Result<Self, AllocError> {
        let raw = RawBump::new_in(ChunkSize(size), allocator)?;
        Ok(Self { raw })
    }

    /// Constructs a new `Bump` with at least enough space for `layout`.
    ///
    /// To construct a `Bump` with a size hint use <code>[with_size](Bump::with_size)</code> instead.
    ///
    /// # Errors
    /// Errors if the allocation fails.
    ///
    /// # Examples
    /// ```
    /// # extern crate alloc;
    /// use core::alloc::Layout;
    /// type Bump = bump_scope_core::Bump;
    ///
    /// let layout = Layout::array::<u8>(1234).unwrap();
    /// let bump: Bump = Bump::with_capacity(layout);
    /// assert!(bump.stats().capacity() >= layout.size());
    /// ```
    #[must_use]
    #[inline(always)]
    #[cfg(feature = "panic-on-alloc")]
    pub fn with_capacity(layout: Layout) -> Self
    where
        A: Default,
    {
        Bump::with_capacity_in(layout, A::default())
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
    /// use alloc::alloc::{Layout, Global};
    /// type Bump = bump_scope_core::Bump;
    ///
    /// let layout = Layout::array::<u8>(1234).unwrap();
    /// let bump: Bump = Bump::with_capacity_in(layout, Global);
    /// assert!(bump.stats().capacity() >= layout.size());
    /// ```
    #[must_use]
    #[inline(always)]
    #[cfg(feature = "panic-on-alloc")]
    pub fn with_capacity_in(layout: Layout, allocator: A) -> Self {
        let raw = panic_on_error(RawBump::new_in(ChunkSizeCapacity(layout), allocator));
        Self { raw }
    }

    /// Constructs a new `Bump` with at least enough space for `layout`.
    ///
    /// To construct a `Bump` with a size hint use <code>[try_with_size](Bump::try_with_size)</code> instead.
    ///
    /// # Errors
    /// Errors if the allocation fails.
    ///
    /// # Examples
    /// ```
    /// use core::alloc::Layout;
    /// type Bump = bump_scope_core::Bump;
    ///
    /// let layout = Layout::array::<u8>(1234).unwrap();
    /// let bump: Bump = Bump::try_with_capacity(layout)?;
    /// assert!(bump.stats().capacity() >= layout.size());
    /// # Ok::<(), core::alloc::AllocError>(())
    /// ```
    #[inline(always)]
    pub fn try_with_capacity(layout: Layout) -> Result<Self, AllocError>
    where
        A: Default,
    {
        Bump::try_with_capacity_in(layout, A::default())
    }

    /// Constructs a new `Bump` with at least enough space for `layout`.
    ///
    /// To construct a `Bump` with a size hint use <code>[try_with_size_in](Bump::try_with_size_in)</code> instead.
    ///
    /// # Errors
    /// Errors if the allocation fails.
    ///
    /// # Examples
    /// ```
    /// # extern crate alloc;
    /// use alloc::alloc::{Layout, Global};
    /// type Bump = bump_scope_core::Bump;
    ///
    /// let layout = Layout::array::<u8>(1234).unwrap();
    /// let bump: Bump = Bump::try_with_capacity_in(layout, Global)?;
    /// assert!(bump.stats().capacity() >= layout.size());
    /// # Ok::<(), core::alloc::AllocError>(())
    /// ```
    #[inline(always)]
    pub fn try_with_capacity_in(layout: Layout, allocator: A) -> Result<Self, AllocError> {
        let raw = RawBump::new_in(ChunkSizeCapacity(layout), allocator)?;
        Ok(Self { raw })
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
    pub fn mut_begin_scope<E: ErrorMode>(&mut self) -> Result<BumpScopeGuard<'_, C, A>, E> {
        self.raw.mut_begin_scope()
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
    /// let mut scratch_allocator: Bump = Bump::new();
    /// let items = [1, 2, 3];
    ///
    /// for item in items {
    ///     // the scratch allocator is empty
    ///     assert_eq!(scratch_allocator.allocated(), 0);
    ///
    ///     # let layout = Layout::new::<u8>();
    ///     // allocate on scratch allocator...
    ///     let _ = scratch_allocator.allocate(layout)?;
    ///
    ///     // reset the scratch allocator for the next iteration
    ///     scratch_allocator.reset();
    /// }
    /// # Ok::<(), alloc::alloc::AllocError>(())
    /// ```
    ///
    /// Detailed behavior:
    ///
    /// ```
    /// # extern crate alloc;
    /// use alloc::alloc::{Allocator, Layout};
    /// use bump_scope_core::BumpAllocator;
    ///
    /// type Bump = bump_scope_core::Bump;
    ///
    /// let mut bump: Bump = Bump::with_size(512);
    ///
    /// // won't fit in the first chunk, will be allocated in another chunk
    /// bump.allocate(Layout::new::<[u8; 600]>())?;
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
    /// # Ok::<(), alloc::alloc::AllocError>(())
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
    /// let mut scratch_allocator: Bump = Bump::new();
    /// let items = [1, 2, 3];
    ///
    /// for item in items {
    ///     // the scratch allocator is empty
    ///     assert_eq!(scratch_allocator.allocated(), 0);
    ///
    ///     # let layout = Layout::new::<u8>();
    ///     // allocate on scratch allocator...
    ///     let _ = scratch_allocator.allocate(layout)?;
    ///
    ///     // reset the scratch allocator for the next iteration
    ///     scratch_allocator.reset_to_start();
    /// }
    /// # Ok::<(), alloc::alloc::AllocError>(())
    /// ```
    ///
    /// Detailed behavior:
    ///
    /// ```
    /// # extern crate alloc;
    /// use alloc::alloc::{Allocator, Layout};
    /// use bump_scope_core::BumpAllocator;
    ///
    /// type Bump = bump_scope_core::Bump;
    ///
    /// let mut bump: Bump = Bump::with_size(512);
    ///
    /// // won't fit in the first chunk, will be allocated in another chunk
    /// bump.allocate(Layout::new::<[u8; 600]>())?;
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
    /// # Ok::<(), alloc::alloc::AllocError>(())
    /// ```
    pub fn reset_to_start(&mut self) {
        // SAFETY: by taking a mutable reference to self, we invalidate all memory blocks
        //         see: https://doc.rust-lang.org/nightly/std/alloc/trait.Allocator.html#invalidating-memory-blocks
        unsafe { self.raw.reset_to_start() }
    }
}

/// # Miscellaneous.
impl<const C: BumpConfig, A: Allocator> Bump<C, A> {
    /// Returns a type which provides statistics about the memory usage of the bump allocator.
    #[must_use]
    #[inline(always)]
    pub fn stats(&self) -> Stats<'_, C> {
        Stats::from_raw_chunk(self.chunk())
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
    /// [is_claimed]: BumpAllocator::is_claimed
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
}

/// # Very low level apis.
impl<const C: BumpConfig, A: Allocator> Bump<C, A> {
    /// Converts this `Bump` into a raw pointer.
    ///
    /// ```
    /// # extern crate alloc;
    /// use alloc::alloc::{Global, Allocator, Layout};
    /// use bump_scope_core::{BumpAllocator, config::DEFAULT_BUMP_CONFIG};
    ///
    /// type Bump = bump_scope_core::Bump;
    ///
    /// let bump = Bump::new();
    ///
    /// bump.allocate(Layout::new::<[u8; 123]>())?;
    ///
    /// let (ptr, alloc) = bump.into_raw_parts();
    /// let bump: Bump = unsafe { Bump::from_raw_parts(ptr, alloc) };
    ///
    /// bump.allocate(Layout::new::<[u8; 456]>())?;
    /// assert_eq!(bump.allocated(), 123 + 456);
    /// # Ok::<(), alloc::alloc::AllocError>(())
    /// ```
    #[inline]
    #[must_use]
    pub fn into_raw_parts(self) -> (NonNull<()>, A) {
        destructure!(let Self { raw } = self);
        // SAFETY: this method was made for us
        unsafe { raw.into_raw_parts() }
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
        // SAFETY: this method was made for us
        let raw = unsafe { RawBump::from_raw_parts(ptr, allocator) };
        Self { raw }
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

impl<const C: BumpConfig, A: Allocator> BumpAllocator for Bump<C, A> {
    type BaseAllocator = A;
    const CONFIG: BumpConfig = C;

    #[inline(always)]
    fn allocated(&self) -> usize {
        self.raw.allocated()
    }

    #[inline(always)]
    fn is_claimed(&self) -> bool {
        self.raw.is_claimed()
    }

    #[inline(always)]
    fn allocator(&self) -> &Self::BaseAllocator {
        self.raw.allocator()
    }

    #[inline(always)]
    fn reserve<E: ErrorMode>(&self, additional: usize) -> Result<(), E> {
        self.raw.reserve(additional)
    }

    #[inline(always)]
    fn checkpoint(&self) -> crate::Checkpoint {
        self.raw.checkpoint()
    }

    #[inline(always)]
    unsafe fn reset_to(&self, checkpoint: crate::Checkpoint) {
        unsafe { self.raw.reset_to(checkpoint) };
    }

    #[inline(always)]
    fn alloc<E: ErrorMode>(&self, layout: Layout) -> Result<NonNull<u8>, E> {
        self.raw.alloc(layout)
    }

    #[inline(always)]
    fn alloc_sized<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
        self.raw.alloc_sized()
    }

    #[inline(always)]
    fn alloc_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<T>, E> {
        self.raw.alloc_slice(len)
    }

    #[inline(always)]
    fn alloc_slice_for<E: ErrorMode, T>(&self, slice: &[T]) -> Result<NonNull<T>, E> {
        self.raw.alloc_slice_for(slice)
    }

    #[inline(always)]
    fn prepare_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<[T]>, E> {
        self.raw.prepare_slice(len)
    }

    #[inline(always)]
    unsafe fn commit_slice<T>(&self, ptr: NonNull<T>, len: usize, cap: usize) -> NonNull<[T]> {
        unsafe { self.raw.commit_slice(ptr, len, cap) }
    }

    #[inline(always)]
    unsafe fn shrink_slice<T>(&self, ptr: NonNull<T>, old_len: usize, new_len: usize) -> Option<NonNull<T>> {
        unsafe { self.raw.shrink_slice(ptr, old_len, new_len) }
    }

    #[inline(always)]
    fn prepare_sized_allocation<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
        self.raw.prepare_sized_allocation()
    }

    #[inline(always)]
    fn pos(&self) -> NonNull<u8> {
        self.raw.pos()
    }

    #[inline(always)]
    unsafe fn set_pos(&self, addr: usize) {
        unsafe { self.raw.set_pos(addr) };
    }
}
