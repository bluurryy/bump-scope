use core::{alloc::Allocator, fmt, num::NonZeroUsize};

use crate::{BumpScope, ErrorMode, config::BumpConfig, raw_bump::RawBump};

/// Returned from [`BumpScope::mut_begin_scope`].
///
/// [`BumpScope::mut_begin_scope`]: crate::BumpScope::mut_begin_scope
#[repr(C)] // we put the hot field at the start
#[must_use]
pub struct BumpScopeGuardMut<'a, const C: BumpConfig, A: Allocator> {
    parent: &'a mut RawBump<C, A>,

    // The `scope` already stores the parent chunk, so here we only
    // need to store the address within that chunk.
    checkpoint: NonZeroUsize,
}

impl<const C: BumpConfig, A: Allocator> Drop for BumpScopeGuardMut<'_, C, A> {
    #[inline(always)]
    fn drop(&mut self) {
        self.reset();
    }
}

impl<const C: BumpConfig, A: Allocator> fmt::Debug for BumpScopeGuardMut<'_, C, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.parent.stats().debug_format("BumpScopeGuardMut", f)
    }
}

impl<'a, const C: BumpConfig, A: Allocator> BumpScopeGuardMut<'a, C, A> {
    #[inline(always)]
    pub(crate) fn new<E: ErrorMode>(parent: &'a mut RawBump<C, A>) -> Result<Self, E> {
        parent.make_allocated::<E>()?;
        let checkpoint = parent.chunk().pos().addr();
        Ok(Self { parent, checkpoint })
    }

    /// Returns the `BumpScope` by value.
    #[inline(always)]
    pub fn scope_by_value(&mut self) -> BumpScope<'_, C, A> {
        let parent = BumpScope::from_raw_mut(&mut *self.parent);

        // SAFETY: We ensured in the constructor that the scope points to an allocated chunk.
        // An allocated scope cannot become unallocated and we provide no api that would allow
        // a user to claim our scope.
        unsafe { parent.by_value_unchecked() }
    }

    /// Frees the memory taken up by allocations made since creation of this bump scope guard.
    #[inline(always)]
    pub fn reset(&mut self) {
        // SAFETY: We ensured in the constructor that the scope points to an allocated chunk.
        // An allocated scope cannot become unallocated and we provide no api that would allow
        // a user to claim our scope.
        self.parent.chunk().set_pos(self.checkpoint);
    }
}
