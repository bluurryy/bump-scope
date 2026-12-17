use core::{
    alloc::{AllocError, Allocator, Layout},
    cell::Cell,
    fmt,
    hint::cold_path,
    marker::PhantomData,
    panic::{RefUnwindSafe, UnwindSafe},
    ptr::NonNull,
};

#[cfg(feature = "alloc")]
use core::{ffi::CStr, mem::ManuallyDrop, mem::MaybeUninit, num::NonZeroUsize, ops::Range, ptr};

#[cfg(feature = "alloc")]
#[cfg(feature = "nightly")]
use core::clone::CloneToUninit;

#[cfg(feature = "alloc")]
use alloc::{boxed::Box, vec::Vec};

use crate::{
    Checkpoint, allocator_impl,
    chunk_size::{ChunkLayout, ChunkSize, ChunkSizeCapacity, ChunkSizeDefault},
    chunk_types::{AllocatedChunk, Chunk, ChunkKind},
    chunks::Chunks,
    config::{BumpConfig, DEFAULT_BUMP_CONFIG, config},
    destructure::destructure,
    error_mode::ErrorMode,
    global::Global,
    layout::{CustomLayout, LayoutProps},
    polyfill::hint::unlikely,
    traits::{BumpAllocator, BumpAllocatorScope, BumpAllocatorScopeOrUnmanaged, RawBumpAllocator, doc, errors_on_alloc},
    util::{align_pos, const_assert, const_assert_matches_upwards, transmute_mut, transmute_ref, transmute_value},
};

#[cfg(feature = "alloc")]
use crate::{
    BumpAllocation,
    bump_allocation::IntoRef,
    containers::{BumpString, BumpVec, MutBumpString, MutBumpVec},
    extra::{
        OwnedSlice, TakeOwnedSlice, box_from_utf8_unchecked, box_init, box_uninit_zst_slice_in, boxed_slice_init_clone,
        boxed_slice_init_fill, boxed_slice_init_fill_with, imp_vec_into_boxed_slice_without_shrink,
        vec_from_uninit_boxed_slice,
    },
    layout::{ArrayLayout, SizedLayout},
    util::{SizedTypeProperties, bump_down, ptr_result, up_align_usize_unchecked},
};

#[cfg(feature = "panic-on-alloc")]
use crate::error_mode::panic_on_err;

#[cfg(feature = "alloc")]
use crate::const_default::ConstDefault;

#[cfg(feature = "panic-on-alloc")]
use crate::traits::panics_on_alloc;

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
/// - with `default`, which acts like `const_new_in(A::default())`
///
/// # Allocate ...
/// - sized values: [`alloc`], [`alloc_with`], [`alloc_default`], [`alloc_zeroed`]
/// - strings: [`alloc_str`], <code>([greedy_](crate::Bump::greedy_alloc_fmt))[alloc_fmt](Bump::alloc_fmt)</code>
/// - c strings: [`alloc_cstr`], [`alloc_cstr_from_str`], <code>([greedy_](crate::Bump::greedy_alloc_cstr_fmt))[alloc_cstr_fmt](Bump::alloc_cstr_fmt)</code>
/// - slices: <code>alloc_slice_{[copy](Bump::alloc_slice_copy), [clone](Bump::alloc_slice_clone), [move](Bump::alloc_slice_move), [fill](Bump::alloc_slice_fill), [fill_with](Bump::alloc_slice_fill_with)}</code>, [`alloc_zeroed_slice`]
/// - slices from an iterator: [`alloc_iter`], [`alloc_iter_exact`], [`greedy_alloc_iter`]
/// - uninitialized values: [`alloc_uninit`], [`alloc_uninit_slice`], [`alloc_uninit_slice_for`]
///   which can then be initialized by the `init*` methods of [`extra`](crate::extra).
/// - results: [`alloc_try_with`]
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
/// [`greedy_alloc_iter`]: crate::Bump::greedy_alloc_iter
/// [`alloc_uninit`]: Bump::alloc_uninit
/// [`alloc_uninit_slice`]: Bump::alloc_uninit_slice
/// [`alloc_uninit_slice_for`]: Bump::alloc_uninit_slice_for
/// [`alloc_try_with`]: Bump::alloc_try_with
/// [`alloc_clone`]: Bump::alloc_clone
///
/// # Free memory using ...
/// - scopes: [`begin_scope`]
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
/// [`checkpoint`]: Bump::checkpoint
/// [`reset_to`]: Bump::reset_to
/// [`reset`]: Bump::reset
/// [`reset_to_start`]: Bump::reset_to_start
/// [`change_config`]: Bump::change_config
/// [`ref_change_config`]: Bump::ref_change_config
/// [`mut_change_config`]: Bump::mut_change_config
/// [`default_initial_chunk_size`]: crate::config::BumpConfigBuilder::default_initial_chunk_size
/// [`BumpAllocator`]: crate::traits::BumpAllocator
#[cfg_attr(not(feature = "alloc"), expect(private_interfaces))]
pub struct Bump<'parent, const C: BumpConfig = DEFAULT_BUMP_CONFIG, A: Allocator = Global> {
    pub(crate) chunk: Cell<Chunk<C>>,
    kind: BumpKind<A>,
    marker: PhantomData<&'parent u8>,
}

enum BumpKind<A: Allocator> {
    Owner(BumpOwner<A>),
    Scope(BumpScope<A>),
}

struct BumpOwner<A> {
    allocator: A,
}

/// If we used references, then `Bump<'static, ...>` would force `A`
/// to have a static lifetime.
///
/// We do want to be able to have a static lifetime for the `Owner` variant
/// though. The `Scope` variant will always borrow from an `Owner` or
/// another `Scope`.
struct BumpScope<A> {
    allocator: NonNull<A>,
    parent: NonNull<()>,
    checkpoint: Checkpoint,
}

/// There is no aliasing.
/// Allocated memory blocks stay valid.
// NB: That means you could (unsafely but soundly) allocate a memory block
//     on one thread and later deallocate it on another.
unsafe impl<const C: BumpConfig, A> Send for Bump<'static, C, A> where A: Send + Allocator {}

impl<const C: BumpConfig, A: Allocator + UnwindSafe> UnwindSafe for Bump<'_, C, A> {}
impl<const C: BumpConfig, A: Allocator + RefUnwindSafe> RefUnwindSafe for Bump<'_, C, A> {}

#[cfg(feature = "panic-on-alloc")]
impl<const C: BumpConfig, A: Allocator + Default> Default for Bump<'static, C, A> {
    #[inline(always)]
    fn default() -> Self {
        Self::const_new_in(A::default())
    }
}

/// <br />
///
/// # Constructors
///
/// <br />
/// <br />
impl<const C: BumpConfig, A: Allocator> Bump<'_, C, A> {
    /// Constructs a new `Bump` without allocating a chunk.
    ///
    /// # Examples
    ///
    /// ```
    /// use bump_scope::Bump;
    ///
    /// let bump: Bump = Bump::const_new();
    /// # _ = bump;
    /// ```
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
    /// # Examples
    /// ```
    /// # extern crate alloc;
    /// use alloc::alloc::Global;
    /// use bump_scope::Bump;
    ///
    /// let bump: Bump = Bump::const_new_in(Global);
    /// # _ = bump;
    /// ```
    #[must_use]
    #[inline(always)]
    pub const fn const_new_in(allocator: A) -> Self {
        Self {
            chunk: Cell::new(Chunk::CONST_CONSTRUCTED),
            kind: BumpKind::Owner(BumpOwner { allocator }),
            marker: PhantomData,
        }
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
    /// use bump_scope::Bump;
    ///
    /// let bump: Bump = Bump::new();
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
    /// use bump_scope::Bump;
    ///
    /// let bump: Bump = Bump::new_in(Global);
    /// # _ = bump;
    /// ```
    ///
    /// [with_size_in]: Bump::with_size_in
    /// [default_initial_chunk_size]: crate::config::BumpConfigBuilder::default_initial_chunk_size
    #[must_use]
    #[inline(always)]
    #[cfg(feature = "panic-on-alloc")]
    pub fn new_in(allocator: A) -> Self {
        panic_on_err(Self::new_allocated_in(ChunkSizeDefault, allocator))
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
    /// use bump_scope::Bump;
    ///
    /// let bump: Bump = Bump::try_new()?;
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
    /// use bump_scope::Bump;
    ///
    /// let bump: Bump = Bump::try_new_in(Global)?;
    /// # _ = bump;
    /// # Ok::<(), core::alloc::AllocError>(())
    /// ```
    ///
    /// [try_with_size_in]: Bump::try_with_size_in
    /// [default_initial_chunk_size]: crate::config::BumpConfigBuilder::default_initial_chunk_size
    #[inline(always)]
    pub fn try_new_in(allocator: A) -> Result<Self, AllocError> {
        Self::new_allocated_in(ChunkSizeDefault, allocator)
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
    /// use bump_scope::Bump;
    ///
    /// // `Bump` with a 1 Mebibyte sized chunk
    /// let bump_1mib: Bump = Bump::with_size(1024 * 1024);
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
    /// use bump_scope::Bump;
    ///
    /// // `Bump` with a 1 Mebibyte sized chunk
    /// let bump_1mib: Bump = Bump::with_size_in(1024 * 1024, Global);
    /// # _ = bump_1mib;
    /// ```
    #[must_use]
    #[inline(always)]
    #[cfg(feature = "panic-on-alloc")]
    pub fn with_size_in(size: usize, allocator: A) -> Self {
        panic_on_err(Self::new_allocated_in(ChunkSize(size), allocator))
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
    /// use bump_scope::Bump;
    ///
    /// // `Bump` with a 1 Mebibyte sized chunk
    /// let bump_1mib: Bump = Bump::try_with_size(1024 * 1024)?;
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
    /// use bump_scope::Bump;
    ///
    /// // `Bump` with a 1 Mebibyte sized chunk
    /// let bump_1mib: Bump = Bump::try_with_size_in(1024 * 1024, Global)?;
    /// # _ = bump_1mib;
    /// # Ok::<(), core::alloc::AllocError>(())
    /// ```
    #[inline(always)]
    pub fn try_with_size_in(size: usize, allocator: A) -> Result<Self, AllocError> {
        Self::new_allocated_in(ChunkSize(size), allocator)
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
    /// use bump_scope::Bump;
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
    /// use bump_scope::Bump;
    ///
    /// let layout = Layout::array::<u8>(1234).unwrap();
    /// let bump: Bump = Bump::with_capacity_in(layout, Global);
    /// assert!(bump.chunks().capacity() >= layout.size());
    /// ```
    #[must_use]
    #[inline(always)]
    #[cfg(feature = "panic-on-alloc")]
    pub fn with_capacity_in(layout: Layout, allocator: A) -> Self {
        panic_on_err(Self::new_allocated_in(ChunkSizeCapacity(layout), allocator))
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
    /// use bump_scope::Bump;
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
    /// use bump_scope::Bump;
    ///
    /// let layout = Layout::array::<u8>(1234).unwrap();
    /// let bump: Bump = Bump::try_with_capacity_in(layout, Global)?;
    /// assert!(bump.chunks().capacity() >= layout.size());
    /// # Ok::<(), core::alloc::AllocError>(())
    /// ```
    #[inline(always)]
    pub fn try_with_capacity_in(layout: Layout, allocator: A) -> Result<Self, AllocError> {
        Self::new_allocated_in(ChunkSizeCapacity(layout), allocator)
    }

    #[inline]
    fn new_allocated_in<E: ErrorMode>(chunk_layout: impl ChunkLayout, allocator: A) -> Result<Self, E>
    where
        A: Allocator,
    {
        let allocated = AllocatedChunk::new_first::<E, A>(chunk_layout, &allocator)?;

        Ok(Self {
            chunk: Cell::new(Chunk::from_allocated(allocated)),
            kind: BumpKind::Owner(BumpOwner { allocator }),
            marker: PhantomData,
        })
    }
}

/// <br />
///
/// # Begin child scope
///
/// <br />
/// <br />
impl<const C: BumpConfig, A: Allocator> Bump<'_, C, A> {
    doc::doc_begin_scope! {
        panics_on_alloc

        #[cfg(feature = "panic-on-alloc")]
        pub fn begin_scope(&self) -> Bump<'_, C, A> {
            panic_on_err(self.generic_begin_scope())
        }
    }

    doc::doc_begin_scope! {
        errors_on_alloc

        pub fn try_begin_scope(&self) -> Result<Bump<'_, C, A>, AllocError> {
            self.generic_begin_scope()
        }
    }

    fn generic_begin_scope<E: ErrorMode>(&self) -> Result<Bump<'_, C, A>, E> {
        self.make_allocated()?;

        let scope = Bump {
            chunk: self.chunk.clone(),
            kind: BumpKind::Scope(BumpScope {
                allocator: NonNull::from_ref(self.allocator()),
                parent: NonNull::from_ref(self).cast(),
                checkpoint: self.checkpoint(),
            }),
            marker: PhantomData,
        };

        self.chunk.set(Chunk::CLAIMED);

        Ok(scope)
    }

    #[inline]
    fn make_allocated<E: ErrorMode>(&self) -> Result<(), E> {
        match self.chunk.get().kind() {
            ChunkKind::Claimed => {
                cold_path();
                Err(E::claimed())
            }
            ChunkKind::ConstConstructed => {
                cold_path();
                let allocator = self.allocator();
                let chunk = Chunk::from_allocated(AllocatedChunk::new_first::<E, A>(ChunkSizeDefault, allocator)?);
                self.chunk.set(chunk);
                Ok(())
            }
            ChunkKind::Allocated(_) => Ok(()),
        }
    }
}

/// <br />
///
/// # Alloc methods
///
/// <br />
/// <br />
impl<const C: BumpConfig, A: Allocator> Bump<'_, C, A> {
    doc::doc_alloc! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        pub fn alloc<T>(&self, value: T) -> BumpAllocation<T, &Self> {
            let boxed = panic_on_err(self.alloc_box(value));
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
            let boxed = panic_on_err(self.alloc_box_with(f));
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
            let boxed = panic_on_err(self.alloc_box_default());
            BumpAllocation(boxed)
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
        pub fn alloc_clone<T>(&self, value: &T) -> BumpAllocation<T, &Self>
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
            let boxed = panic_on_err(self.alloc_box_uninit());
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
            let boxed = panic_on_err(self.alloc_box_slice_move(slice));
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
            let boxed = panic_on_err(self.alloc_box_slice_copy(slice));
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
            let boxed = panic_on_err(self.alloc_box_slice_clone(slice));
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
            let boxed = panic_on_err(self.alloc_box_slice_fill(len, value));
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
            let boxed = panic_on_err(self.alloc_box_slice_fill_with(len, f));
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
            let boxed = panic_on_err(self.alloc_box_uninit_slice(len));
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
            let boxed = panic_on_err(self.alloc_box_uninit_slice_for(slice));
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
            let boxed = panic_on_err(self.alloc_box_str(src));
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
            let boxed = panic_on_err(self.alloc_box_fmt(args));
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

    doc::doc_greedy_alloc_fmt! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        pub fn greedy_alloc_fmt(&self, args: fmt::Arguments) -> BumpAllocation<str, &Self> {
            let boxed = panic_on_err(self.greedy_alloc_box_fmt(args));
            BumpAllocation(boxed)
        }
    }

    doc::doc_greedy_alloc_fmt! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        pub fn try_greedy_alloc_fmt(&self, args: fmt::Arguments) -> Result<BumpAllocation<str, &Self>, AllocError> {
            let boxed = self.greedy_alloc_box_fmt(args)?;
            Ok(BumpAllocation(boxed))
        }
    }

    doc::doc_alloc_cstr! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        pub fn alloc_cstr(&self, src: &CStr) -> IntoRef<CStr, &Self> {
            panic_on_err(self.alloc_box_cstr(src))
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
            panic_on_err(self.alloc_box_cstr_from_str(src))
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
            panic_on_err(self.alloc_box_cstr_fmt(args))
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

    doc::doc_greedy_alloc_cstr_fmt! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        pub fn greedy_alloc_cstr_fmt(&mut self, args: fmt::Arguments) -> IntoRef<CStr, &Self> {
            panic_on_err(self.greedy_alloc_box_cstr_fmt(args))
        }
    }

    doc::doc_greedy_alloc_cstr_fmt! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        pub fn try_greedy_alloc_cstr_fmt(&mut self, args: fmt::Arguments) -> Result<IntoRef<CStr, &Self>, AllocError> {
            self.greedy_alloc_box_cstr_fmt(args)
        }
    }

    doc::doc_alloc_iter! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        pub fn alloc_iter<T>(&self, iter: impl IntoIterator<Item = T>) -> BumpAllocation<[T], &Self> {
            let boxed = panic_on_err(self.alloc_box_iter(iter));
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
            let boxed = panic_on_err(self.alloc_box_iter_exact(iter));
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

    doc::doc_greedy_alloc_iter! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        pub fn greedy_alloc_iter<T>(&self, iter: impl IntoIterator<Item = T>) -> BumpAllocation<[T], &Self> {
            let boxed = panic_on_err(self.greedy_alloc_box_iter(iter));
            BumpAllocation(boxed)
        }
    }

    doc::doc_greedy_alloc_iter! {
        errors_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        pub fn try_greedy_alloc_iter<T>(&self, iter: impl IntoIterator<Item = T>) -> Result<BumpAllocation<[T], &Self>, AllocError> {
            let boxed = self.greedy_alloc_box_iter(iter)?;
            Ok(BumpAllocation(boxed))
        }
    }

    doc::doc_alloc_try_with! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "alloc")]
        #[cfg(feature = "panic-on-alloc")]
        pub fn alloc_try_with<T, E>(&self, f: impl FnOnce() -> Result<T, E>) -> Result<BumpAllocation<T, &Self>, E> {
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
        pub fn try_alloc_try_with<T, E>(&self, f: impl FnOnce() -> Result<T, E>) -> Result<Result<BumpAllocation<T, &Self>, E>, AllocError> {
            Ok(match self.alloc_box_try_with(f)? {
                Ok(boxed) => Ok(BumpAllocation(boxed)),
                Err(err) => Err(err),
            })
        }
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box<E: ErrorMode, T>(&self, value: T) -> Result<Box<T, &Self>, E> {
        Ok(box_init(self.alloc_box_uninit()?, value))
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_with<E: ErrorMode, T>(&self, f: impl FnOnce() -> T) -> Result<Box<T, &Self>, E> {
        Ok(box_init(self.alloc_box_uninit()?, f()))
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_default<E: ErrorMode, T: Default>(&self) -> Result<Box<T, &Self>, E> {
        self.alloc_box_with(T::default)
    }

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

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_uninit<E: ErrorMode, T>(&self) -> Result<Box<T, &Self>, E> {
        if T::IS_ZST {
            return unsafe { Ok(Box::from_raw_in(ptr::dangling_mut(), self)) };
        }

        let ptr = self.raw_alloc_sized()?.as_ptr();
        unsafe { Ok(Box::from_raw_in(ptr, self)) }
    }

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

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_slice_clone<E: ErrorMode, T: Clone>(&self, slice: &[T]) -> Result<Box<[T], &Self>, E> {
        Ok(boxed_slice_init_clone(self.alloc_box_uninit_slice_for(slice)?, slice))
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_slice_fill<E: ErrorMode, T: Clone>(&self, len: usize, value: T) -> Result<Box<[T], &Self>, E> {
        Ok(boxed_slice_init_fill(self.alloc_box_uninit_slice(len)?, value))
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_slice_fill_with<E: ErrorMode, T>(&self, len: usize, f: impl FnMut() -> T) -> Result<Box<[T], &Self>, E> {
        Ok(boxed_slice_init_fill_with(self.alloc_box_uninit_slice(len)?, f))
    }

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

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_str<E: ErrorMode>(&self, src: &str) -> Result<Box<str, &Self>, E> {
        let bytes = self.alloc_box_slice_copy(src.as_bytes())?;

        // SAFETY: src is utf8 so this is too
        Ok(unsafe { box_from_utf8_unchecked(bytes) })
    }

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

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_cstr<E: ErrorMode>(&self, src: &CStr) -> Result<IntoRef<CStr, &Self>, E> {
        let (slice, _) = Box::into_raw_with_allocator(self.alloc_box_slice_copy(src.to_bytes_with_nul())?);

        // SAFETY: input is `CStr` so this is too
        let ptr = unsafe { CStr::from_bytes_with_nul_unchecked(&*slice) };

        Ok(unsafe { IntoRef::new(ptr, self) })
    }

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

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn alloc_box_iter<E: ErrorMode, T>(&self, iter: impl IntoIterator<Item = T>) -> Result<Box<[T], &Self>, E> {
        let mut vec = BumpVec::<T, _, E>::new_in(self);
        vec.extend(iter)?;
        Ok(vec.into_boxed_slice())
    }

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

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn greedy_alloc_box_iter<E: ErrorMode, T>(&self, iter: impl IntoIterator<Item = T>) -> Result<Box<[T], &Self>, E> {
        if T::IS_ZST {
            let mut vec = Vec::new_in(self);
            // This won't allocate, so it's fine to use this in the fallible api too.
            vec.extend(iter);
            return Ok(vec.into_boxed_slice());
        }

        let iter = iter.into_iter();
        let capacity = iter.size_hint().0;
        let mut vec = MutBumpVec::new(capacity, self.claim())?;
        vec.extend::<E>(iter)?;
        Ok(vec.into_boxed_slice())
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn greedy_alloc_box_fmt<E: ErrorMode>(&self, args: fmt::Arguments) -> Result<Box<str, &Self>, E> {
        if let Some(string) = args.as_str() {
            return (*self).alloc_box_str(string);
        }

        let vec = MutBumpVec::new(0, self.claim())?;
        let mut string = MutBumpString::from_vec(vec);
        string.write_fmt(args)?;
        Ok(string.into_str())
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn greedy_alloc_box_cstr_fmt<E: ErrorMode>(&self, args: fmt::Arguments) -> Result<IntoRef<CStr, &Self>, E> {
        if let Some(string) = args.as_str() {
            return self.alloc_box_cstr_from_str(string);
        }

        let vec = MutBumpVec::new(0, self.claim())?;
        let mut string = MutBumpString::from_vec(vec);
        string.write_fmt(args)?;
        string.into_cstr()
    }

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
            self.chunk.get().pos().as_ptr()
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
                    let can_shrink = pos == self.chunk.get().pos().as_ptr();

                    if can_shrink {
                        self.reset_to(checkpoint_before_alloc);
                    }

                    error
                }),
            }
        })
    }
}

/// <br />
///
/// # Misc
///
/// <br />
/// <br />
impl<const C: BumpConfig, A: Allocator> Bump<'_, C, A> {
    doc::doc_chunks! {
        #[inline]
        #[must_use]
        pub fn chunks(&self) -> Chunks<'_, C> {
            Chunks::from_raw_chunk(self.chunk.get())
        }
    }

    doc::doc_allocated! {
        #[inline(always)]
        pub fn allocated(&self) -> usize {
            self.chunks().allocated()
        }
    }

    doc::doc_allocator! {
        #[inline]
        #[must_use]
        pub fn allocator(&self) -> &A {
            match self.kind {
                // SAFETY: a scope is always created with a valid pointer to the allocator of its live parent
                BumpKind::Scope(ref k) => unsafe { k.allocator.as_ref() },
                BumpKind::Owner(ref k) => &k.allocator,
            }
        }
    }

    doc::doc_is_claimed! {
        #[inline(always)]
        pub fn is_claimed(&self) -> bool {
            self.chunk.get().is_claimed()
        }
    }

    doc::doc_reserve_chunk! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "panic-on-alloc")]
        pub fn reserve_chunk(&self, additional: usize) {
            panic_on_err(self.generic_reserve_chunk::<!>(additional));
        }
    }

    doc::doc_reserve_chunk! {
        errors_on_alloc

        #[inline(always)]
        pub fn try_reserve_chunk(&self, additional: usize) -> Result<(), AllocError> {
            self.generic_reserve_chunk::<AllocError>(additional)
        }
    }

    doc::doc_reserve! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "panic-on-alloc")]
        pub fn reserve(&self, additional: usize) {
            panic_on_err(self.generic_reserve::<!>(additional));
        }
    }

    doc::doc_reserve! {
        errors_on_alloc

        #[inline(always)]
        pub fn try_reserve(&self, additional: usize) -> Result<(), AllocError> {
            self.generic_reserve::<AllocError>(additional)
        }
    }

    // TODO: add more tests
    doc::doc_reserve_layout! {
        panics_on_alloc

        #[inline(always)]
        #[cfg(feature = "panic-on-alloc")]
        pub fn reserve_layout(&self, layout: Layout) {
            panic_on_err(self.generic_reserve_layout::<!>(layout));
        }
    }

    doc::doc_reserve_layout! {
        errors_on_alloc

        #[inline(always)]
        pub fn try_reserve_layout(&self, layout: Layout) -> Result<(), AllocError> {
            self.generic_reserve_layout::<AllocError>(layout)
        }
    }

    #[inline(always)]
    fn generic_reserve<E: ErrorMode>(&self, additional: usize) -> Result<(), E> {
        // The dummy chunks have a negative capacity, so not even zero bytes would be satisfied.
        // Hence, we branch on chunk kind right away instead of checking remaining space.
        match self.chunk.get().kind() {
            ChunkKind::Claimed => Err(E::claimed()),
            ChunkKind::ConstConstructed => {
                let Ok(layout) = Layout::from_size_align(additional, 1) else {
                    return Err(E::capacity_overflow());
                };

                let allocator = self.allocator();
                let size = ChunkSizeCapacity(layout);
                let chunk = AllocatedChunk::new_first::<E, A>(size, allocator)?;
                self.chunk.set(Chunk::from_allocated(chunk));
                Ok(())
            }
            ChunkKind::Allocated(mut chunk) => {
                let mut additional = additional;

                if let Some(rest) = additional.checked_sub(chunk.remaining()) {
                    additional = rest;
                } else {
                    return Ok(());
                }

                while let Some(next) = chunk.next() {
                    chunk = next;

                    if let Some(rest) = additional.checked_sub(chunk.capacity()) {
                        additional = rest;
                    } else {
                        return Ok(());
                    }
                }

                if additional == 0 {
                    return Ok(());
                }

                let Ok(layout) = Layout::from_size_align(additional, 1) else {
                    return Err(E::capacity_overflow());
                };

                AllocatedChunk::new_non_first(ChunkSizeCapacity(layout), chunk, self.allocator()).map(drop)
            }
        }
    }

    #[inline(always)]
    fn generic_reserve_layout<E: ErrorMode>(&self, layout: Layout) -> Result<(), E> {
        // The dummy chunks have a negative capacity, so no layout would be satisfied.
        // Hence, we branch on chunk kind right away instead of checking `chunk.can_fit`.
        match self.chunk.get().kind() {
            ChunkKind::Claimed => Err(E::claimed()),
            ChunkKind::ConstConstructed => {
                let allocator = self.allocator();
                let size = ChunkSizeCapacity(layout);
                let chunk = AllocatedChunk::new_first::<E, A>(size, allocator)?;
                self.chunk.set(Chunk::from_allocated(chunk));
                Ok(())
            }
            ChunkKind::Allocated(mut chunk) => {
                loop {
                    if Chunk::from_allocated(chunk).can_fit(layout) {
                        return Ok(());
                    }

                    let Some(next_chunk) = chunk.next() else {
                        break;
                    };

                    chunk = next_chunk;
                }

                // We have no space for `layout`, so need to allocate a new chunk.
                // The chunk is hereby allocated and connected to the chunk list.
                AllocatedChunk::new_non_first(ChunkSizeCapacity(layout), chunk, self.allocator())?;
                Ok(())
            }
        }
    }

    #[inline(always)]
    fn generic_reserve_chunk<E: ErrorMode>(&self, size: usize) -> Result<(), E> {
        // The dummy chunks have a negative capacity, so no layout would be satisfied.
        // Hence, we branch on chunk kind right away instead of checking `chunk.can_fit`.
        match self.chunk.get().kind() {
            ChunkKind::Claimed => Err(E::claimed()),
            ChunkKind::ConstConstructed => {
                let allocator = self.allocator();
                let size = ChunkSize(size);
                let chunk = AllocatedChunk::new_first::<E, A>(size, allocator)?;
                self.chunk.set(Chunk::from_allocated(chunk));
                Ok(())
            }
            ChunkKind::Allocated(mut chunk) => {
                if chunk.allocated() == 0 && chunk.size().get() >= size {
                    return Ok(());
                }

                while let Some(next_chunk) = chunk.next() {
                    chunk = next_chunk;

                    if chunk.size().get() >= size {
                        return Ok(());
                    }
                }

                // We have no chunk satisfying the `size`, so need to allocate a new chunk.
                // The chunk is hereby allocated and connected to the chunk list.
                AllocatedChunk::new_non_first(ChunkSize(size), chunk, self.allocator())?;
                Ok(())
            }
        }
    }
}

/// Private utility methods
impl<const C: BumpConfig, A: Allocator> Bump<'_, C, A> {
    #[inline(always)]
    pub(crate) fn align_to(&self, align: usize) {
        assert!(align.is_power_of_two() && align <= 16);

        if align > config!(min_align) {
            // a dummy chunk is always aligned
            if let Some(chunk) = self.chunk.get().as_allocated() {
                let pos = chunk.pos().addr().get();
                let addr = align_pos(config!(upwards), align, pos);
                unsafe { chunk.set_pos_addr(addr) };
            }
        }
    }
}

/// Private alloc methods
impl<const C: BumpConfig, A: Allocator> Bump<'_, C, A> {
    /// Returns a pointer range.
    /// The start and end pointers are aligned.
    /// But `end - start` is *not* a multiple of `size_of::<T>()`.
    /// So `end.offset_from_unsigned(start)` may not be used!
    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn prepare_allocation_range<B: ErrorMode, T>(&self, cap: usize) -> Result<Range<NonNull<T>>, B> {
        let Ok(layout) = ArrayLayout::array::<T>(cap) else {
            return Err(B::capacity_overflow());
        };

        let range = match self.chunk.get().prepare_allocation_range(layout) {
            Some(ptr) => ptr,
            None => self.prepare_allocation_range_in_another_chunk(layout)?,
        };

        Ok(range.start.cast::<T>()..range.end.cast::<T>())
    }

    #[cold]
    #[inline(never)]
    pub(crate) fn alloc_in_another_chunk<E: ErrorMode>(&self, layout: Layout) -> Result<NonNull<u8>, E> {
        unsafe { self.in_another_chunk(CustomLayout(layout), Chunk::alloc) }
    }

    #[cold]
    #[inline(never)]
    #[cfg(feature = "alloc")]
    pub(crate) fn alloc_sized_in_another_chunk<E: ErrorMode, T>(&self) -> Result<NonNull<u8>, E> {
        self.alloc_in_another_chunk(Layout::new::<T>())
    }

    #[cold]
    #[inline(never)]
    #[cfg(feature = "alloc")]
    pub(crate) fn alloc_slice_in_another_chunk<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<u8>, E> {
        let Ok(layout) = Layout::array::<T>(len) else {
            return Err(E::capacity_overflow());
        };

        self.alloc_in_another_chunk(layout)
    }

    #[cold]
    #[inline(never)]
    #[cfg(feature = "alloc")]
    fn prepare_allocation_range_in_another_chunk<E: ErrorMode>(&self, layout: ArrayLayout) -> Result<Range<NonNull<u8>>, E> {
        unsafe { self.in_another_chunk(layout, Chunk::prepare_allocation_range) }
    }

    /// # Safety
    ///
    /// `f` on the new chunk created by `RawChunk::append_for` with the layout `layout` must return `Some`.
    #[inline(always)]
    pub(crate) unsafe fn in_another_chunk<E: ErrorMode, R, L: LayoutProps>(
        &self,
        layout: L,
        mut f: impl FnMut(Chunk<C>, L) -> Option<R>,
    ) -> Result<R, E>
    where
        A: Allocator,
    {
        let new_chunk: AllocatedChunk<C> = match self.chunk.get().kind() {
            ChunkKind::Claimed => Err(E::claimed()),
            ChunkKind::ConstConstructed => {
                let allocator = self.allocator();
                let size = ChunkSizeCapacity(*layout);
                AllocatedChunk::new_first::<E, A>(size, allocator)
            }
            ChunkKind::Allocated(mut chunk) => {
                while let Some(next_chunk) = chunk.next() {
                    chunk = next_chunk;

                    // We don't reset the chunk position when we leave a scope, so we need to do it here.
                    chunk.reset();

                    self.chunk.set(Chunk::from_allocated(chunk));

                    if let Some(ptr) = f(Chunk::from_allocated(chunk), layout) {
                        return Ok(ptr);
                    }
                }

                // there is no chunk that fits, we need a new chunk
                AllocatedChunk::new_non_first(ChunkSizeCapacity(*layout), chunk, self.allocator())
            }
        }?;

        self.chunk.set(Chunk::from_allocated(new_chunk));

        match f(Chunk::from_allocated(new_chunk), layout) {
            Some(ptr) => Ok(ptr),
            _ => {
                // SAFETY: We just appended a chunk for that specific layout, it must have enough space.
                // We don't panic here so we don't produce any panic code when using `try_` apis.
                // We check for that in `test-no-panic`.
                unsafe { core::hint::unreachable_unchecked() }
            }
        }
    }
}

impl<const C: BumpConfig, A: Allocator> Drop for Bump<'_, C, A> {
    fn drop(&mut self) {
        let chunk = *self.chunk.get_mut();

        match self.kind {
            BumpKind::Scope(BumpScope { parent, checkpoint, .. }) => {
                let parent: &'_ Bump<'_, C, A> = unsafe { parent.cast::<Bump<'_, C, A>>().as_ref() };

                // SAFETY: We ensured in the constructor that the scope points to an allocated chunk.
                // An allocated scope cannot become unallocated and we provide no api that would allow
                // a user to "claim" our checkpoint.
                unsafe { parent.reset_to_non_dummy_checkpoint(checkpoint) };
            }
            BumpKind::Owner(BumpOwner { ref allocator }) => {
                let Some(mut chunk) = chunk.as_allocated() else {
                    return;
                };

                while let Some(prev) = chunk.prev() {
                    chunk = prev;
                }

                while let Some(next) = chunk.next() {
                    let ptr = chunk.chunk_start();
                    let layout = chunk.layout();
                    unsafe { allocator.deallocate(ptr, layout) };
                    chunk = next;
                }

                let ptr = chunk.chunk_start();
                let layout = chunk.layout();
                unsafe { allocator.deallocate(ptr, layout) };
            }
        }
    }
}

impl<const C: BumpConfig, A: Allocator> fmt::Debug for Bump<'_, C, A> {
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
impl<const C: BumpConfig, A: Allocator> Bump<'_, C, A> {
    doc::doc_checkpoint! {
        #[must_use]
        #[inline(always)]
        pub fn checkpoint(&self) -> Checkpoint {
            Checkpoint::new(self.chunk.get())
        }
    }

    doc::doc_reset_to! {
        #[inline]
        pub unsafe fn reset_to(&self, checkpoint: Checkpoint) {
            let is_dummy_checkpoint = checkpoint.chunk.is_dummy::<C>();

            if unlikely(is_dummy_checkpoint) {
                unsafe { self.reset_to_dummy_checkpoint(checkpoint) }
            } else {
                unsafe { self.reset_to_non_dummy_checkpoint(checkpoint) }
            }
        }
    }

    /// Resets the bump allocator and deallocates all but the largest chunk
    /// **iff** this is the root `Bump`, otherwise it resets to the position at
    /// the start of the scope without deallocating chunks.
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
    /// let mut bump: Bump = Bump::with_size(1024);
    ///
    /// // won't fit in the first chunk, will be allocated in another chunk
    /// bump.allocate(Layout::new::<[u8; 1400]>())?;
    ///
    /// let chunks = bump.chunks().small_to_big().collect::<Vec<_>>();
    /// assert_eq!(chunks.len(), 2);
    /// assert!(chunks[0].size() < chunks[1].size());
    /// assert_eq!(chunks[0].allocated(), 0);
    /// assert_eq!(chunks[1].allocated(), 1400);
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
        match self.kind {
            BumpKind::Owner(BumpOwner { ref allocator }) => {
                let Some(mut chunk) = self.chunk.get().as_allocated() else {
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
                    unsafe { allocator.deallocate(ptr, layout) };
                    chunk = next;
                }

                chunk.mut_clear_prev();
                chunk.reset();
                self.chunk.set(Chunk::from_allocated(chunk));
            }
            BumpKind::Scope(BumpScope { checkpoint, .. }) => unsafe { self.reset_to_non_dummy_checkpoint(checkpoint) },
        }
    }

    /// Resets this bump allocator.
    ///
    /// This deallocates all allocations at once by resetting
    /// the bump pointer to the start of the scope, or to the
    /// very start when this is the root `Bump`.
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
    /// let mut bump: Bump = Bump::with_size(1024);
    ///
    /// // won't fit in the first chunk, will be allocated in another chunk
    /// bump.allocate(Layout::new::<[u8; 1400]>())?;
    ///
    /// let chunks = bump.chunks().small_to_big().collect::<Vec<_>>();
    /// assert_eq!(chunks.len(), 2);
    /// assert!(chunks[0].size() < chunks[1].size());
    /// assert_eq!(chunks[0].allocated(), 0);
    /// assert_eq!(chunks[1].allocated(), 1400);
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
    /// assert!(bump.chunks().current().unwrap().prev().is_none());
    /// # Ok::<(), core::alloc::AllocError>(())
    /// ```
    pub fn reset_to_start(&mut self) {
        // SAFETY: by taking a mutable reference we invalidate all allocated memory blocks
        unsafe { self.reset_to_start_unchecked() };
    }

    /// # Safety
    /// There must be no valid memory blocks allocated on this allocator.
    unsafe fn reset_to_start_unchecked(&self) {
        match self.kind {
            BumpKind::Owner { .. } => {
                let Some(mut chunk) = self.chunk.get().as_allocated() else {
                    return;
                };

                while let Some(prev) = chunk.prev() {
                    chunk = prev;
                }

                chunk.reset();

                self.chunk.set(Chunk::from_allocated(chunk));
            }
            BumpKind::Scope(BumpScope { checkpoint, .. }) => unsafe { self.reset_to_non_dummy_checkpoint(checkpoint) },
        }
    }

    /// # Safety
    ///
    /// All safety conditions of `reset_to` must be satisfied.
    /// As well as `checkpoint.chunk.is_dummy()` must be false.
    #[cfg_attr(not(debug_assertions), inline(always))]
    pub(crate) unsafe fn reset_to_non_dummy_checkpoint(&self, checkpoint: Checkpoint) {
        debug_assert!(!checkpoint.chunk.is_dummy::<C>());

        // Check if the checkpoint belongs to this bump allocator.
        #[cfg(debug_assertions)]
        if !self.chunk.get().is_claimed() {
            let chunk = self
                .chunks()
                .small_to_big()
                .find(|chunk| chunk.as_ptr().addr() == checkpoint.chunk.as_ptr().addr())
                .expect("this checkpoint does not refer to any chunk in this bump allocator");

            let start = chunk.content_start().addr().get();
            let end = chunk.content_end().addr().get();
            let addr = checkpoint.address.get();

            assert!(
                addr >= start && addr <= end,
                "checkpoint address is not in the chunk's content range"
            );
        }

        unsafe {
            // Reset the chunk position of the checkpoint chunk.
            let ptr = checkpoint.chunk.as_ptr().with_addr(checkpoint.address).cast();
            AllocatedChunk::<C>::from_ptr(checkpoint.chunk.as_ptr()).set_pos(ptr);
            self.chunk.set(Chunk::from_ptr(checkpoint.chunk.as_ptr()));
        }
    }

    /// # Safety
    ///
    /// All safety conditions of `reset_to` must be satisfied.
    /// As well as `checkpoint.chunk.is_dummy()` must be true.
    #[cold]
    #[inline(never)]
    unsafe fn reset_to_dummy_checkpoint(&self, checkpoint: Checkpoint) {
        debug_assert!(checkpoint.chunk.is_dummy::<C>());

        if unlikely(checkpoint.chunk.is_claimed::<C>()) {
            // We do nothing if the checkpoint is claimed.
            // This state is reachable in safe code when a `BumpClaimGuard` is forgotten.
            return;
        }

        // Now the chunk must be const constructed, because it is the only dummy chunk
        // variant other than "claimed".
        debug_assert!(checkpoint.chunk.is_const_constructed::<C>());

        // If the checkpoint was created when the bump allocator had no allocated chunk
        // then the chunk pointer will point to the const constructed chunk.
        //
        // In such cases we reset the bump pointer to the very start of the very first chunk.
        //
        // SAFETY: nothing is allocated
        unsafe { self.reset_to_start_unchecked() };
    }
}

/// <br />
///
/// # Change `C: BumpConfig` param
///
/// <br />
/// <br />
impl<'parent, const C: BumpConfig, A: Allocator> Bump<'parent, C, A> {
    /// Changes this `Bump`'s `C: BumpConfig` parameter.
    ///
    /// With this method you can:
    /// - toggle [`shrinks`]
    /// - toggle [`deallocates`]
    /// - change [`min_align`]
    ///
    /// # Compile-Time Assertions
    /// - Fails to compile if [`upwards`] changes
    ///
    /// [`shrinks`]: crate::config::BumpConfigBuilder::shrinks
    /// [`deallocates`]: crate::config::BumpConfigBuilder::deallocates
    /// [`upwards`]: crate::config::BumpConfigBuilder::upwards
    /// [`min_align`]: crate::config::BumpConfigBuilder::min_align
    /// [is_claimed]: Bump::is_claimed
    #[inline]
    pub fn change_config<const NEW_C: BumpConfig>(self) -> Bump<'parent, NEW_C, A> {
        const_assert_matches_upwards::<C, NEW_C>();
        self.align_to(config!(NEW_C, min_align));
        unsafe { transmute_value(self) }
    }

    /// Changes this `&BumpScope`'s `C: BumpConfig` parameter.
    ///
    /// With this method you can:
    /// - toggle [`shrinks`]
    /// - toggle [`deallocates`]
    ///
    /// # Compile-Time Assertions
    /// - Fails to compile if [`upwards`] changes
    /// - Fails to compile if [`min_align`] changes
    ///
    /// [`shrinks`]: crate::config::BumpConfigBuilder::shrinks
    /// [`deallocates`]: crate::config::BumpConfigBuilder::deallocates
    /// [`upwards`]: crate::config::BumpConfigBuilder::upwards
    /// [`min_align`]: crate::config::BumpConfigBuilder::min_align
    #[inline]
    pub fn ref_change_config<const NEW_C: BumpConfig>(&self) -> &Bump<'parent, NEW_C, A> {
        const_assert_matches_upwards::<C, NEW_C>();

        const_assert!(
            config!(NEW_C, min_align) == config!(min_align),
            "can't change `min_align` using `ref_change_config`"
        );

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
    /// - Fails to compile if [`min_align`] decreases
    ///
    /// [`shrinks`]: crate::config::BumpConfigBuilder::shrinks
    /// [`deallocates`]: crate::config::BumpConfigBuilder::deallocates
    /// [`upwards`]: crate::config::BumpConfigBuilder::upwards
    /// [`min_align`]: crate::config::BumpConfigBuilder::min_align
    #[inline]
    pub fn mut_change_config<const NEW_C: BumpConfig>(&mut self) -> &mut Bump<'parent, NEW_C, A> {
        const_assert_matches_upwards::<C, NEW_C>();

        const_assert!(
            config!(NEW_C, min_align) >= config!(min_align),
            "can't decrease `min_align` using `mut_change_config`"
        );

        self.align_to(config!(NEW_C, min_align));

        unsafe { transmute_mut(self) }
    }
}

/// <br />
///
/// # Low level APIs
///
/// <br />
/// <br />
impl<const C: BumpConfig, A: Allocator> Bump<'static, C, A> {
    /// Converts this `Bump` into a raw pointer.
    ///
    /// # Panics
    /// Panics when called on a scope and not the owner.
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
        destructure!(let Self { chunk, kind } = self);

        let BumpKind::Owner(BumpOwner { allocator }) = kind else {
            panic_expected_owner();
        };

        let ptr = chunk.into_inner().as_ptr();

        (ptr, allocator)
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
            chunk: Cell::new(unsafe { Chunk::from_ptr(ptr.cast()) }),
            kind: BumpKind::Owner(BumpOwner { allocator }),
            marker: PhantomData,
        }
    }
}

#[cfg(feature = "alloc")]
pub(crate) struct BumpClaimGuard<'bump, 'parent, const C: BumpConfig, A: Allocator> {
    /// A claimant isn't actually a scope, so we don't want a reset when it drops,
    /// we currently model a claimant this way, with an invalid checkpoint, so we
    /// don't have to add another `BumpKind`. The advantage here is also that
    /// The compiler knows statically that drop is a noop for the claimant.
    claimant: ManuallyDrop<Bump<'bump, C, A>>,
    original: &'bump Bump<'parent, C, A>,
}

#[cfg(feature = "alloc")]
impl<'bump, 'parent, const C: BumpConfig, A: Allocator> BumpClaimGuard<'bump, 'parent, C, A> {
    pub(crate) fn claimant(&self) -> &Bump<'bump, C, A> {
        &self.claimant
    }

    pub(crate) fn unclaim(self) -> &'bump Bump<'parent, C, A> {
        // drop will do the actual unclaiming
        self.original
    }
}

#[cfg(feature = "alloc")]
impl<const C: BumpConfig, A: Allocator> Drop for BumpClaimGuard<'_, '_, C, A> {
    #[inline(always)]
    fn drop(&mut self) {
        self.original.chunk.set(self.claimant.chunk.get());
    }
}

#[cfg(feature = "alloc")]
impl<'parent, const C: BumpConfig, A: Allocator> Bump<'parent, C, A> {
    fn claim(&self) -> BumpClaimGuard<'_, 'parent, C, A> {
        if self.is_claimed() {
            already_claimed();
        }

        let claimant = Bump {
            chunk: self.chunk.clone(),
            kind: BumpKind::Scope(BumpScope {
                allocator: NonNull::from_ref(self.allocator()),
                parent: NonNull::from_ref(self).cast(),
                checkpoint: Checkpoint::INVALID,
            }),
            marker: PhantomData,
        };

        self.chunk.set(Chunk::CLAIMED);

        BumpClaimGuard {
            claimant: ManuallyDrop::new(claimant),
            original: self,
        }
    }
}

#[cfg(feature = "alloc")]
unsafe impl<const C: BumpConfig, A: Allocator> Allocator for BumpClaimGuard<'_, '_, C, A> {
    #[inline(always)]
    fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        self.claimant.allocate(layout)
    }

    #[inline(always)]
    unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
        unsafe { self.claimant.deallocate(ptr, layout) };
    }

    #[inline(always)]
    fn allocate_zeroed(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        self.claimant.allocate_zeroed(layout)
    }

    #[inline(always)]
    unsafe fn grow(&self, ptr: NonNull<u8>, old_layout: Layout, new_layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        unsafe { self.claimant.grow(ptr, old_layout, new_layout) }
    }

    #[inline(always)]
    unsafe fn grow_zeroed(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        unsafe { self.claimant.grow_zeroed(ptr, old_layout, new_layout) }
    }

    #[inline(always)]
    unsafe fn shrink(&self, ptr: NonNull<u8>, old_layout: Layout, new_layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        unsafe { self.claimant.shrink(ptr, old_layout, new_layout) }
    }
}

#[cold]
#[cfg(feature = "alloc")]
#[cfg_attr(not(panic = "immediate-abort"), inline(never))]
fn already_claimed() {
    panic!("bump allocator is already claimed");
}

#[cold]
#[inline(never)]
fn panic_expected_owner() -> ! {
    panic!("expected `Bump` to be an owner, but it is a child scope created by `begin_scope`")
}

unsafe impl<const C: BumpConfig, A: Allocator> Allocator for Bump<'_, C, A> {
    #[inline(always)]
    fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        allocator_impl::allocate(self, layout)
    }

    #[inline(always)]
    unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
        unsafe { allocator_impl::deallocate(self, ptr, layout) };
    }

    #[inline(always)]
    fn allocate_zeroed(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        let ptr = self.allocate(layout)?;
        // SAFETY: `alloc` returns a valid memory block
        unsafe { ptr.cast::<u8>().write_bytes(0, ptr.len()) }
        Ok(ptr)
    }

    #[inline(always)]
    unsafe fn grow(&self, ptr: NonNull<u8>, old_layout: Layout, new_layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        unsafe { allocator_impl::grow(self, ptr, old_layout, new_layout) }
    }

    #[inline(always)]
    unsafe fn grow_zeroed(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        unsafe { allocator_impl::grow_zeroed(self, ptr, old_layout, new_layout) }
    }

    #[inline(always)]
    unsafe fn shrink(&self, ptr: NonNull<u8>, old_layout: Layout, new_layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        unsafe { allocator_impl::shrink(self, ptr, old_layout, new_layout) }
    }
}

unsafe impl<const C: BumpConfig, A: Allocator> RawBumpAllocator for Bump<'_, C, A> {
    #[inline(always)]
    fn raw_alloc<E: ErrorMode>(&self, layout: Layout) -> Result<NonNull<u8>, E> {
        match self.chunk.get().alloc(CustomLayout(layout)) {
            Some(ptr) => Ok(ptr),
            None => self.alloc_in_another_chunk(layout),
        }
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn raw_alloc_sized<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
        let layout = const {
            match SizedLayout::new::<T>().increase_align(config!(min_align)) {
                Ok(ok) => ok,
                Err(_) => panic!("failed to construct sized layout with min_align"),
            }
        };

        match self.chunk.get().alloc(layout) {
            Some(ptr) => Ok(ptr.cast()),
            None => match self.alloc_sized_in_another_chunk::<E, T>() {
                Ok(ptr) => Ok(ptr.cast()),
                Err(err) => Err(err),
            },
        }
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn raw_alloc_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<T>, E> {
        let Ok(layout) = ArrayLayout::array::<T>(len) else {
            return Err(E::capacity_overflow());
        };

        match self.chunk.get().alloc(layout) {
            Some(ptr) => Ok(ptr.cast()),
            None => match self.alloc_slice_in_another_chunk::<E, T>(len) {
                Ok(ptr) => Ok(ptr.cast()),
                Err(err) => Err(err),
            },
        }
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn raw_alloc_slice_for<E: ErrorMode, T>(&self, slice: &[T]) -> Result<NonNull<T>, E> {
        let layout = ArrayLayout::for_value(slice);

        match self.chunk.get().alloc(layout) {
            Some(ptr) => Ok(ptr.cast()),
            None => match self.alloc_slice_in_another_chunk::<E, T>(slice.len()) {
                Ok(ptr) => Ok(ptr.cast()),
                Err(err) => Err(err),
            },
        }
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn raw_prepare_slice<E: ErrorMode, T>(&self, len: usize) -> Result<NonNull<[T]>, E> {
        let range = self.prepare_allocation_range::<E, T>(len)?;

        // NB: We can't use `offset_from_unsigned`, because the size is not a multiple of `T`'s.
        let cap = unsafe { range.end.byte_offset_from_unsigned(range.start) } / T::SIZE;

        let ptr = if config!(upwards) {
            range.start
        } else {
            unsafe { range.end.sub(cap) }
        };

        Ok(NonNull::slice_from_raw_parts(ptr, cap))
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    unsafe fn raw_commit_slice<T>(&self, ptr: NonNull<T>, len: usize, cap: usize) -> NonNull<[T]> {
        unsafe {
            // SAFETY: successful `spec_prepare_slice` guarantees an allocated chunk
            let chunk = self.chunk.get().as_allocated_unchecked();
            let end = ptr.add(len);

            if config!(upwards) {
                chunk.set_pos_addr_and_align_from(end.addr().get(), T::ALIGN);
                NonNull::slice_from_raw_parts(ptr, len)
            } else {
                let dst_end = ptr.add(cap);
                let dst = dst_end.sub(len);
                ptr.copy_to(dst, len);
                chunk.set_pos_addr_and_align_from(dst.addr().get(), T::ALIGN);
                NonNull::slice_from_raw_parts(dst, len)
            }
        }
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    unsafe fn raw_shrink_slice<T>(&self, ptr: NonNull<T>, old_len: usize, new_len: usize) -> Option<NonNull<T>> {
        if !config!(shrinks) {
            return None;
        }

        let old_ptr = ptr.cast::<u8>();
        let old_size = old_len * T::SIZE; // we already allocated that amount so this can't overflow
        let new_size = new_len * T::SIZE; // its less than the capacity so this can't overflow

        // Adapted from `Allocator::shrink`.
        unsafe {
            let chunk = self.chunk.get();

            let is_last = if config!(upwards) {
                old_ptr.as_ptr().add(old_size) == chunk.pos().as_ptr()
            } else {
                old_ptr == chunk.pos()
            };

            // if that's not the last allocation, there is nothing we can do
            if !is_last {
                return None;
            }

            // `is_last` is true, which guarantees a non-dummy, see `allocator_impl::is_last`
            let chunk = chunk.as_allocated_unchecked();

            if config!(upwards) {
                let end = old_ptr.addr().get() + new_size;

                // Up-aligning a pointer inside a chunk by `MIN_ALIGN` never overflows.
                let new_pos = up_align_usize_unchecked(end, config!(min_align));

                chunk.set_pos_addr(new_pos);
                Some(old_ptr.cast())
            } else {
                let old_addr = old_ptr.addr();
                let old_addr_old_end = NonZeroUsize::new_unchecked(old_addr.get() + old_size);

                let new_addr = bump_down(old_addr_old_end, new_size, T::ALIGN.max(config!(min_align)));
                let new_addr = NonZeroUsize::new_unchecked(new_addr);
                let new_ptr = old_ptr.with_addr(new_addr);

                old_ptr.copy_to(new_ptr, new_size);

                chunk.set_pos(new_ptr);
                Some(new_ptr.cast())
            }
        }
    }
}

unsafe impl<const C: BumpConfig, A: Allocator> BumpAllocator for Bump<'_, C, A> {
    #[inline(always)]
    fn checkpoint(&self) -> Checkpoint {
        self.checkpoint()
    }

    #[inline(always)]
    unsafe fn reset_to(&self, checkpoint: Checkpoint) {
        unsafe { self.reset_to(checkpoint) };
    }
}

unsafe impl<'a, const C: BumpConfig, A: Allocator> BumpAllocatorScope<'a> for &'a Bump<'_, C, A> {}
unsafe impl<'a, const C: BumpConfig, A: Allocator> BumpAllocatorScope<'a> for &'a mut Bump<'_, C, A> {}

unsafe impl<'a, const C: BumpConfig, A: Allocator> BumpAllocatorScopeOrUnmanaged<'a> for &'a Bump<'_, C, A> {}
unsafe impl<'a, const C: BumpConfig, A: Allocator> BumpAllocatorScopeOrUnmanaged<'a> for &'a mut Bump<'_, C, A> {}
