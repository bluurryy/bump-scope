use crate::traits::{BumpAllocatorScope, MutBumpAllocator};

/// <code>[MutBumpAllocator] + [BumpAllocatorScope]<'a></code>.
#[expect(clippy::missing_safety_doc)]
pub unsafe trait MutBumpAllocatorScope<'a>: MutBumpAllocator + BumpAllocatorScope<'a> {}

unsafe impl<'a, B: MutBumpAllocator + BumpAllocatorScope<'a>> MutBumpAllocatorScope<'a> for B {}
