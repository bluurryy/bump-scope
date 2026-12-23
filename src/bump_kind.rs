use core::{alloc::Allocator, ptr::NonNull};

use crate::{Bump, Checkpoint, config::BumpConfig};

/// Stores either the data for the owner (the first `Bump`), or a scope
/// created from [`begin_scope`].
///
/// We don't store references, because that would force `A` in `Bump<'static, ...>`
/// to also have a static lifetime.
///
/// We don't store `const C: BumpConfig`, because that would make changing `C` via
/// transmuting a value or reference unsound. If we used `repr(C)` it would be sound,
/// however we wouldn't get niche optimization from the `enum`.
///
/// [`begin_scope`]: Bump::begin_scope
pub(crate) struct BumpKindStorage<A> {
    kind: RawBumpKind<A>,
}

impl<A: Allocator> BumpKindStorage<A> {
    #[inline(always)]
    pub(crate) const fn new_owner(allocator: A) -> Self {
        Self {
            kind: RawBumpKind::Owner { allocator },
        }
    }

    #[inline(always)]
    pub(crate) fn new_scope<'parent, const C: BumpConfig>(parent: &'parent Bump<'parent, C, A>) -> Self {
        Self {
            kind: RawBumpKind::Scope {
                allocator: NonNull::from_ref(parent.allocator()),
                parent: NonNull::from_ref(parent).cast(),
                checkpoint: parent.checkpoint(),
            },
        }
    }

    /// # Safety
    /// Config must be satisfied.
    #[inline(always)]
    pub(crate) unsafe fn get_unchecked<const C: BumpConfig>(&self) -> BumpKind<'_, C, A> {
        match &self.kind {
            RawBumpKind::Owner { allocator } => BumpKind::Owner { allocator },
            RawBumpKind::Scope {
                allocator,
                parent,
                checkpoint,
            } => BumpKind::Scope {
                allocator: unsafe { allocator.as_ref() },
                parent: unsafe { parent.cast().as_ref() },
                checkpoint: *checkpoint,
            },
        }
    }

    /// # Panics
    /// Panics if not an `Owner`.
    pub(crate) fn into_allocator(self) -> A {
        match self.kind {
            RawBumpKind::Owner { allocator } => allocator,
            RawBumpKind::Scope { .. } => unreachable!(),
        }
    }
}
pub(crate) enum BumpKind<'a, const C: BumpConfig, A: Allocator> {
    Owner {
        allocator: &'a A,
    },
    Scope {
        allocator: &'a A,
        parent: &'a Bump<'a, C, A>,
        checkpoint: Checkpoint,
    },
}

enum RawBumpKind<A> {
    Owner {
        allocator: A,
    },
    Scope {
        allocator: NonNull<A>,
        parent: NonNull<()>,
        checkpoint: Checkpoint,
    },
}
