use core::{alloc::Allocator, marker::PhantomData, ptr::NonNull};

use crate::{Bump, Checkpoint, config::BumpConfig};

/// If we used references, then `Bump<'static, ...>` would force `A`
/// to have a static lifetime.
///
/// We do want to be able to have a static lifetime for the `Owner` variant
/// though. The `Scope` variant will always borrow from a `Bump`.
#[repr(C)]
pub(crate) struct BumpKindScope<'parent, const C: BumpConfig, A> {
    allocator: NonNull<A>,
    parent: NonNull<()>,
    checkpoint: Checkpoint,
    marker: PhantomData<&'parent u8>,
}

impl<'parent, const C: BumpConfig, A: Allocator> BumpKindScope<'parent, C, A> {
    pub(crate) fn new(parent: &'parent Bump<'parent, C, A>) -> Self {
        Self {
            allocator: NonNull::from_ref(parent.allocator()),
            parent: NonNull::from_ref(parent).cast(),
            checkpoint: parent.checkpoint(),
            marker: PhantomData,
        }
    }

    pub(crate) fn allocator(&self) -> &A {
        unsafe { self.allocator.as_ref() }
    }

    pub(crate) fn parent(&self) -> &'parent Bump<'parent, C, A> {
        unsafe { self.parent.cast::<Bump<'parent, C, A>>().as_ref() }
    }

    pub(crate) fn checkpoint(&self) -> Checkpoint {
        self.checkpoint
    }
}
