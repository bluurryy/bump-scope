use crate::traits::{BumpAllocator, BumpAllocatorScopeOrUnmanaged};

#[allow(unused_imports)]
#[cfg(feature = "alloc")]
use crate::extra;

/// A bump allocator scope.
///
/// This is a [`BumpAllocator`] which can make allocations that live for the lifetime
/// of `'a` instead of (just) the lifetime of itself.
///
/// # Examples
/// This function is sound:
/// ```
/// # #![expect(dead_code)]
/// use bump_scope::traits::BumpAllocatorScope;
/// use core::alloc::Layout;
///
/// fn allocate_zeroed_bytes<'a>(allocator: impl BumpAllocatorScope<'a>, len: usize) -> &'a [u8] {
///     let layout = Layout::array::<u8>(len).unwrap();
///     let ptr = allocator.allocate_zeroed(layout).unwrap();
///     unsafe { ptr.as_ref() }
/// }
/// ```
#[expect(clippy::missing_safety_doc)]
pub unsafe trait BumpAllocatorScope<'a>: BumpAllocator + BumpAllocatorScopeOrUnmanaged<'a> {}

unsafe impl<'a, B: BumpAllocatorScope<'a>> BumpAllocatorScope<'a> for &B {}
unsafe impl<'a, B: BumpAllocatorScope<'a>> BumpAllocatorScope<'a> for &mut B {}
