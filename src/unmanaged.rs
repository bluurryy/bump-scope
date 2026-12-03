use core::{
    alloc::{AllocError, Allocator, Layout},
    marker::PhantomData,
    ptr::NonNull,
};

#[cfg(feature = "nightly")]
use alloc::alloc::AllocatorNightly;
use bump_scope_core::{
    Checkpoint,
    config::{BumpConfig, DEFAULT_BUMP_CONFIG},
};

use crate::{
    BumpAllocator, BumpAllocatorScope,
    error_mode::ErrorMode,
    traits::{BumpAllocatorPrivate, CoreBumpScopeTrait},
};

/// A zero sized dummy allocator.
///
/// It carries only the lifetime for the bump allocation.
///
/// Allocating, growing and shrinking with a higher alignment will fail,
/// deallocating or shrinking with a smaller or equal alignment will succeed.
#[non_exhaustive]
#[derive(Debug, Clone, Copy)]
pub struct Unmanaged<'a>(PhantomData<&'a ()>);

impl Unmanaged<'_> {
    /// The only way to create an instance of [`Unmanaged`].
    pub const VALUE: Self = Self(PhantomData);
}

unsafe impl Allocator for Unmanaged<'_> {
    fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        _ = layout;
        Err(AllocError)
    }

    fn allocate_zeroed(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        _ = layout;
        Err(AllocError)
    }

    unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
        _ = (ptr, layout);
    }

    unsafe fn grow(&self, ptr: NonNull<u8>, old_layout: Layout, new_layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        _ = (ptr, old_layout, new_layout);
        Err(AllocError)
    }

    unsafe fn grow_zeroed(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        _ = (ptr, old_layout, new_layout);
        Err(AllocError)
    }

    unsafe fn shrink(&self, ptr: NonNull<u8>, old_layout: Layout, new_layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        if new_layout.align() <= old_layout.align() {
            Ok(NonNull::slice_from_raw_parts(ptr, new_layout.size()))
        } else {
            Err(AllocError)
        }
    }
}

#[cfg(feature = "nightly")]
impl AllocatorNightly for Unmanaged<'_> {}

impl CoreBumpScopeTrait for Unmanaged<'_> {
    fn allocated(&self) -> usize {
        0
    }

    fn is_claimed(&self) -> bool {
        false
    }

    fn checkpoint(&self) -> Checkpoint {
        Checkpoint::INVALID
    }

    unsafe fn reset_to(&self, _: Checkpoint) {
        // nothing to do
    }

    fn pos(&self) -> NonNull<u8> {
        NonNull::dangling()
    }

    unsafe fn set_pos(&self, _: usize) {
        // nothing to do
    }

    fn reserve<E: ErrorMode>(&self, _: usize) -> Result<(), E> {
        Err(E::unmanaged())
    }

    fn alloc<E: ErrorMode>(&self, _: Layout) -> Result<NonNull<u8>, E> {
        Err(E::unmanaged())
    }

    fn alloc_sized<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
        Err(E::unmanaged())
    }

    fn alloc_slice<E: ErrorMode, T>(&self, _: usize) -> Result<NonNull<T>, E> {
        Err(E::unmanaged())
    }

    fn alloc_slice_for<E: ErrorMode, T>(&self, _: &[T]) -> Result<NonNull<T>, E> {
        Err(E::unmanaged())
    }

    unsafe fn shrink_slice<T>(&self, _: NonNull<T>, _: usize, _: usize) -> Option<NonNull<T>> {
        None
    }

    fn prepare_slice<E: ErrorMode, T>(&self, _: usize) -> Result<NonNull<[T]>, E> {
        Err(E::unmanaged())
    }

    fn prepare_sized_allocation<E: ErrorMode, T>(&self) -> Result<NonNull<T>, E> {
        Err(E::unmanaged())
    }

    unsafe fn commit_slice<T>(&self, _: NonNull<T>, _: usize, _: usize) -> NonNull<[T]> {
        NonNull::slice_from_raw_parts(NonNull::dangling(), 0)
    }
}

impl BumpAllocatorPrivate for Unmanaged<'_> {
    const CONFIG_PRIVATE: BumpConfig = DEFAULT_BUMP_CONFIG;

    fn core(&self) -> &impl CoreBumpScopeTrait {
        self
    }
}

unsafe impl BumpAllocator for Unmanaged<'_> {
    const CONFIG: BumpConfig = DEFAULT_BUMP_CONFIG;
    type BaseAllocator = Self;

    #[inline]
    fn allocator(&self) -> &Self::BaseAllocator {
        &Unmanaged(PhantomData)
    }
}

unsafe impl<'a> BumpAllocatorScope<'a> for Unmanaged<'a> {}
