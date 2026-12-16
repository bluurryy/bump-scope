use core::{
    alloc::{AllocError, Allocator, Layout},
    fmt,
    panic::{RefUnwindSafe, UnwindSafe},
    ptr::NonNull,
};

use crate::{
    chunk_size::{ChunkSize, ChunkSizeCapacity, ChunkSizeDefault},
    chunk_types::Chunk,
    config::{BumpConfig, DEFAULT_BUMP_CONFIG, config},
    destructure::destructure,
    error_mode,
    global::Global,
    polyfill::hint::unlikely,
    raw_bump::RawBump,
    traits::BumpAllocator,
    util::{const_assert, const_assert_matches_upwards, transmute_mut, transmute_ref, transmute_value},
};

#[cfg(feature = "panic-on-alloc")]
use crate::error_mode::panic_on_err;

#[cfg(feature = "alloc")]
use crate::const_default::ConstDefault;

#[allow(unused_imports, reason = "for doc")]
use crate::BumpScope;

/// The bump allocator.
///
/// # Generic parameters
/// - **`C`** — the bump allocator config, see [`config`]
/// - **`A`** — the base allocator, defaults to `Global`
///
/// # Construct a `Bump`...
/// - without allocating a chunk: <code>[const_new]\([_in][const_new_in])</code>
/// - with the [`default_initial_chunk_size`]: <code>[new]\([_in][new_in])</code>
/// - with a size: <code>[with_size]\([_in][with_size_in])</code>
/// - with a capacity: <code>[with_capacity]\([_in][with_capacity_in])</code>
/// - with `default`, which acts like `const_new` if [`const_constructible`] or `new` if not
///
/// # Allocate ...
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
/// [`alloc`]: Bump::alloc
/// [`alloc_with`]: Bump::alloc_with
/// [`alloc_default`]: Bump::alloc_default
/// [`alloc_zeroed`]: crate::zerocopy_08::BumpAllocatorExt::alloc_zeroed
/// [`alloc_str`]: Bump::alloc_str
/// [`alloc_cstr`]: Bump::alloc_cstr
/// [`alloc_cstr_from_str`]: Bump::alloc_cstr_from_str
/// [`alloc_zeroed_slice`]: crate::zerocopy_08::BumpAllocatorExt::alloc_zeroed_slice
/// [`alloc_iter`]: Bump::alloc_iter
/// [`alloc_iter_exact`]: Bump::alloc_iter_exact
/// [`mut_alloc_iter`]: crate::traits::MutBumpAllocator::mut_alloc_iter
/// [`alloc_uninit`]: Bump::alloc_uninit
/// [`alloc_uninit_slice`]: Bump::alloc_uninit_slice
/// [`alloc_uninit_slice_for`]: Bump::alloc_uninit_slice_for
/// [`alloc_try_with`]: Bump::alloc_try_with
/// [`mut_alloc_try_with`]: Bump::mut_alloc_try_with
/// [`alloc_clone`]: Bump::alloc_clone
///
/// # Free memory using ...
/// - scopes: [`begin_scope`], [`mut_begin_scope`]
/// - checkpoints: [`checkpoint`], [`reset_to`]
/// - full reset: [`reset`], [`reset_to_start`]
///
/// # Change configuration values...
/// - [`change_config`], [`ref_change_config`], [`mut_change_config`]
///
/// [new]: Bump::new
/// [new_in]: Bump::new_in
/// [default]: Bump::default
/// [with_size]: Bump::with_size
/// [with_size_in]: Bump::with_size_in
/// [with_capacity]: Bump::with_capacity
/// [with_capacity_in]: Bump::with_capacity_in
/// [const_new]: Bump::const_new
/// [const_new_in]: Bump::const_new_in
/// [`config`]: crate::config
/// [`begin_scope`]: Bump::begin_scope
/// [`mut_begin_scope`]: Bump::mut_begin_scope
/// [`checkpoint`]: Bump::checkpoint
/// [`reset_to`]: Bump::reset_to
/// [`reset`]: Bump::reset
/// [`reset_to_start`]: Bump::reset_to_start
/// [`change_config`]: Bump::change_config
/// [`ref_change_config`]: Bump::ref_change_config
/// [`mut_change_config`]: Bump::mut_change_config
/// [`default_initial_chunk_size`]: crate::config::BumpConfigBuilder::default_initial_chunk_size
/// [`const_constructible`]: crate::config::BumpConfigBuilder::const_constructible
/// [`BumpAllocator`]: crate::traits::BumpAllocator
#[cfg_attr(not(feature = "alloc"), expect(private_interfaces))]
pub struct Bump<const C: BumpConfig = DEFAULT_BUMP_CONFIG, A: Allocator = Global> {
    raw: RawBump<C, A>,
}

/// There is no aliasing.
/// Allocated memory blocks stay valid.
// NB: That means you could (unsafely but soundly) allocate a memory block
//     on one thread and later deallocate it on another.
unsafe impl<const C: BumpConfig, A> Send for Bump<C, A> where A: Send + Allocator {}

impl<const C: BumpConfig, A: Allocator + UnwindSafe> UnwindSafe for Bump<C, A> {}
impl<const C: BumpConfig, A: Allocator + RefUnwindSafe> RefUnwindSafe for Bump<C, A> {}

/// Private methods
impl<const C: BumpConfig, A: Allocator> Bump<C, A> {
    #[inline(always)]
    pub(crate) fn raw(&self) -> &RawBump<C, A> {
        &self.raw
    }

    #[inline(always)]
    pub(crate) fn raw_mut(&mut self) -> &mut RawBump<C, A> {
        &mut self.raw
    }

    #[inline(always)]
    pub(crate) fn chunk(&self) -> Chunk<C> {
        self.raw.chunk()
    }

    #[inline(always)]
    pub(crate) fn set_chunk(&self, chunk: Chunk<C>) {
        self.raw.set_chunk(chunk);
    }

    #[inline(always)]
    #[cfg(feature = "std")]
    pub(crate) fn as_scope(&self) -> &BumpScope<'_, C, A> {
        BumpScope::from_raw_ref(&self.raw)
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

/// <br />
///
/// # Constructors
///
/// <br />
/// <br />
impl<const C: BumpConfig, A: Allocator> Bump<C, A> {
    /// Constructs a new `Bump` without allocating a chunk.
    ///
    /// # Compile-Time Assertions
    /// Fails to compile when not [`const_constructible`].
    ///
    /// # Examples
    ///
    /// ```
    /// type Bump = bump_scope::Bump;
    ///
    /// let bump = Bump::const_new();
    /// # _ = bump;
    /// ```
    ///
    /// [`const_constructible`]: crate::config::BumpConfigBuilder::const_constructible
    #[must_use]
    #[expect(private_bounds)]
    #[cfg(feature = "alloc")]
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
    ///
    /// type Bump = bump_scope::Bump;
    ///
    /// let bump = Bump::const_new_in(Global);
    /// # _ = bump;
    /// ```
    ///
    /// [`const_constructible`]: crate::config::BumpConfigBuilder::const_constructible
    #[must_use]
    #[inline(always)]
    pub const fn const_new_in(allocator: A) -> Self {
        const_assert!(config!(const_constructible));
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
    /// type Bump = bump_scope::Bump;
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
    ///
    /// type Bump = bump_scope::Bump;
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
        let raw = panic_on_err(RawBump::new_in(ChunkSizeDefault, allocator));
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
    /// type Bump = bump_scope::Bump;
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
    ///
    /// type Bump = bump_scope::Bump;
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
    /// type Bump = bump_scope::Bump;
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
    ///
    /// type Bump = bump_scope::Bump;
    ///
    /// // `Bump` with a 1 Mebibyte sized chunk
    /// let bump_1mib = Bump::with_size_in(1024 * 1024, Global);
    /// # _ = bump_1mib;
    /// ```
    #[must_use]
    #[inline(always)]
    #[cfg(feature = "panic-on-alloc")]
    pub fn with_size_in(size: usize, allocator: A) -> Self {
        let raw = panic_on_err(RawBump::new_in(ChunkSize(size), allocator));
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
    /// type Bump = bump_scope::Bump;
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
    ///
    /// type Bump = bump_scope::Bump;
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
    /// use core::alloc::Layout;
    ///
    /// type Bump = bump_scope::Bump;
    ///
    /// let layout = Layout::array::<u8>(1234).unwrap();
    /// let bump: Bump = Bump::with_capacity(layout);
    /// assert!(bump.chunks().capacity() >= layout.size());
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
    /// type Bump = bump_scope::Bump;
    ///
    /// let layout = Layout::array::<u8>(1234).unwrap();
    /// let bump: Bump = Bump::with_capacity_in(layout, Global);
    /// assert!(bump.chunks().capacity() >= layout.size());
    /// ```
    #[must_use]
    #[inline(always)]
    #[cfg(feature = "panic-on-alloc")]
    pub fn with_capacity_in(layout: Layout, allocator: A) -> Self {
        let raw = panic_on_err(RawBump::new_in(ChunkSizeCapacity(layout), allocator));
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
    ///
    /// type Bump = bump_scope::Bump;
    ///
    /// let layout = Layout::array::<u8>(1234).unwrap();
    /// let bump: Bump = Bump::try_with_capacity(layout)?;
    /// assert!(bump.chunks().capacity() >= layout.size());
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
    ///
    /// type Bump = bump_scope::Bump;
    ///
    /// let layout = Layout::array::<u8>(1234).unwrap();
    /// let bump: Bump = Bump::try_with_capacity_in(layout, Global)?;
    /// assert!(bump.chunks().capacity() >= layout.size());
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
        self.chunks().debug_format("Bump", f)
    }
}

/// <br />
///
/// # Reset
///
/// <br />
/// <br />
impl<const C: BumpConfig, A: Allocator> Bump<C, A> {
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
    /// use core::alloc::{Allocator, Layout};
    ///
    /// use bump_scope::Bump;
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
    /// # Ok::<(), core::alloc::AllocError>(())
    /// ```
    ///
    /// Detailed behavior:
    ///
    /// ```
    /// use core::alloc::{Allocator, Layout};
    /// use bump_scope::Bump;
    ///
    /// let mut bump: Bump = Bump::with_size(512);
    ///
    /// // won't fit in the first chunk, will be allocated in another chunk
    /// bump.allocate(Layout::new::<[u8; 600]>())?;
    ///
    /// let chunks = bump.chunks().small_to_big().collect::<Vec<_>>();
    /// assert_eq!(chunks.len(), 2);
    /// assert!(chunks[0].size() < chunks[1].size());
    /// assert_eq!(chunks[0].allocated(), 0);
    /// assert_eq!(chunks[1].allocated(), 600);
    /// let last_chunk_size = chunks[1].size();
    ///
    /// bump.reset();
    ///
    /// let chunks = bump.chunks().small_to_big().collect::<Vec<_>>();
    /// assert_eq!(chunks.len(), 1);
    /// assert_eq!(chunks[0].size(), last_chunk_size);
    /// assert_eq!(chunks[0].allocated(), 0);
    /// # Ok::<(), core::alloc::AllocError>(())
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
    /// use bump_scope::Bump;
    ///
    /// let mut scratch_allocator: Bump = Bump::new();
    /// let items = [1, 2, 3];
    ///
    /// for item in items {
    ///     // the scratch allocator is empty
    ///     assert_eq!(scratch_allocator.allocated(), 0);
    ///
    ///     // allocate on scratch allocator...
    ///     let formatted = scratch_allocator.alloc_fmt(format_args!("hello {item}")).into_ref();
    ///
    ///     // do something with `formatted`
    ///     # _ = formatted;
    ///
    ///     // reset the scratch allocator for the next iteration
    ///     scratch_allocator.reset_to_start();
    /// }
    /// ```
    ///
    /// Detailed behavior:
    ///
    /// ```
    /// use core::alloc::{Allocator, Layout};
    /// use bump_scope::Bump;
    ///
    /// let mut bump: Bump = Bump::with_size(512);
    ///
    /// // won't fit in the first chunk, will be allocated in another chunk
    /// bump.allocate(Layout::new::<[u8; 600]>())?;
    ///
    /// let chunks = bump.chunks().small_to_big().collect::<Vec<_>>();
    /// assert_eq!(chunks.len(), 2);
    /// assert!(chunks[0].size() < chunks[1].size());
    /// assert_eq!(chunks[0].allocated(), 0);
    /// assert_eq!(chunks[1].allocated(), 600);
    ///
    /// bump.reset_to_start();
    ///
    /// // we still have two chunks...
    /// assert_eq!(bump.chunks().count(), 2);
    ///
    /// // ... but everything is deallocated
    /// assert_eq!(bump.allocated(), 0);
    ///
    /// // we are back at the first chunk
    /// assert!(bump.chunks().current_chunk().unwrap().prev().is_none());
    /// # Ok::<(), core::alloc::AllocError>(())
    /// ```
    pub fn reset_to_start(&mut self) {
        // SAFETY: by taking a mutable reference to self, we invalidate all memory blocks
        //         see: https://doc.rust-lang.org/nightly/std/alloc/trait.Allocator.html#invalidating-memory-blocks
        unsafe { self.raw.reset_to_start() }
    }
}

/// <br />
///
/// # Change `C: BumpConfig` param
///
/// <br />
/// <br />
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

        if unlikely(!config!(NEW_C, const_constructible) && self.chunks().current_chunk().is_none()) {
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

/// <br />
///
/// # Low level APIs
///
/// <br />
/// <br />
impl<const C: BumpConfig, A: Allocator> Bump<C, A> {
    /// Converts this `Bump` into a raw pointer.
    ///
    /// ```
    /// use core::alloc::{Allocator, Layout};
    /// use bump_scope::Bump;
    ///
    /// let bump: Bump = Bump::new();
    ///
    /// bump.allocate(Layout::new::<[u8; 123]>())?;
    ///
    /// let (ptr, alloc) = bump.into_raw_parts();
    /// let bump: Bump = unsafe { Bump::from_raw_parts(ptr, alloc) };
    ///
    /// bump.allocate(Layout::new::<[u8; 456]>())?;
    /// assert_eq!(bump.allocated(), 123 + 456);
    /// # Ok::<(), core::alloc::AllocError>(())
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
