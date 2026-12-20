use core::{
    alloc::{AllocError, Allocator, Layout},
    marker::PhantomData,
    ptr::NonNull,
};

#[cfg(all(feature = "alloc", feature = "nightly"))]
use alloc::alloc::AllocatorNightly;

use crate::traits::BumpAllocatorScopeOrUnmanaged;

/// A zero sized dummy allocator.
///
/// It carries only the lifetime for the bump allocation.
///
/// Allocating, growing, and shrinking with a higher alignment will fail,
/// deallocating or shrinking with a smaller or equal alignment will succeed.
///
/// # Examples
///
/// This type is used as the `Allocator` for the `Box` returned from [`BumpAllocation::into_boxu`].
/// It can also be used to "remove" the allocator of an existing `Box` or `Vec` using [`extra::box_replace_allocator`] and [`extra::vec_replace_allocator`]:
///
/// ```
/// use bump_scope::{Bump, extra, Unmanaged, BoxU, VecU};
///
/// let bump: Bump = Bump::new();
///
/// let managed: Box<i32, &Bump> = bump.alloc(42).into_box();
/// let unmanaged: Box<i32, Unmanaged> = extra::box_replace_allocator(managed, Unmanaged::VALUE).0;
/// let _: BoxU<i32> = unmanaged; // you can also use this alias
///
/// let vec: Vec<i32, &Bump> = extra::vec![in &bump; 1, 2, 3];
/// let vecu: Vec<i32, Unmanaged> = extra::vec_replace_allocator(vec, Unmanaged::VALUE).0;
/// let _: VecU<i32> = vecu; // you can also use this alias
/// ```
///
/// [`BumpAllocation::into_boxu`]: crate::BumpAllocation::into_boxu
/// [`extra::box_replace_allocator`]: crate::extra::box_replace_allocator
/// [`extra::vec_replace_allocator`]: crate::extra::vec_replace_allocator
#[non_exhaustive]
#[derive(Default, Debug, Clone, Copy)]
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

#[cfg(all(feature = "alloc", feature = "nightly"))]
impl AllocatorNightly for Unmanaged<'_> {}

unsafe impl<'a> BumpAllocatorScopeOrUnmanaged<'a> for Unmanaged<'a> {}
