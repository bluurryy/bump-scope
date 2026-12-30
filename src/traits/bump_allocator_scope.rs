use crate::traits::{BumpAllocator, BumpAllocatorScopeOrUnmanaged};

#[allow(unused_imports)]
#[cfg(feature = "alloc")]
use crate::extra;

/// A bump allocator scope.
///
/// This is a [`BumpAllocator`] which can make allocations that live for the lifetime
/// of `'a` instead of (just) the lifetime of itself.
///
/// ## Not implemented for `&mut Bump`
///
/// This trait isn't and mustn't be implemented for `&mut Bump`, since a
/// `&mut Bump` allows safe calls to [`reset`] and similar methods that could invalidate
/// the allocation during the lifetime of `'a`, provided `'a` is separated from the
/// referent for instance via [`box_replace_allocator`] or [`box_leak`].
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
///
/// [`reset`]: crate::Bump::reset
/// [`box_replace_allocator`]: crate::extra::box_replace_allocator
/// [`box_leak`]: crate::extra::box_leak
#[expect(clippy::missing_safety_doc)]
pub unsafe trait BumpAllocatorScope<'a>: BumpAllocator + BumpAllocatorScopeOrUnmanaged<'a> {}

unsafe impl<'a, B: BumpAllocatorScope<'a>> BumpAllocatorScope<'a> for &B {}
