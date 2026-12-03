use core::{alloc::Allocator, fmt::Debug};

use alloc::alloc::Global;

use bump_scope_core::{
    BumpScopeGuardMut as CoreBumpScopeGuardMut,
    config::{BumpConfig, DEFAULT_BUMP_CONFIG},
};

use crate::{Bump, BumpScope, error_mode::ErrorMode};

/// Returned from [`BumpScope::mut_begin_scope`].
///
/// [`BumpScope::mut_begin_scope`]: crate::BumpScope::mut_begin_scope
#[must_use]
pub struct BumpScopeGuardMut<'a, const C: BumpConfig = DEFAULT_BUMP_CONFIG, A: Allocator = Global> {
    core: CoreBumpScopeGuardMut<'a, C, A>,
}

impl<const C: BumpConfig, A: Allocator> Debug for BumpScopeGuardMut<'_, C, A> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.core.fmt(f)
    }
}

impl<const C: BumpConfig, A: Allocator> Drop for BumpScopeGuardMut<'_, C, A> {
    #[inline(always)]
    fn drop(&mut self) {
        self.reset();
    }
}

impl<'a, const C: BumpConfig, A: Allocator> BumpScopeGuardMut<'a, C, A> {
    #[inline(always)]
    pub(crate) fn from_core(core: CoreBumpScopeGuardMut<'a, C, A>) -> Self {
        Self { core }
    }

    #[inline(always)]
    pub(crate) fn from_bump<E: ErrorMode>(scope: &'a mut Bump<C, A>) -> Result<Self, E> {
        let core = scope.as_mut().mut_begin_scope()?;
        Ok(Self { core })
    }

    #[inline(always)]
    pub(crate) fn from_bump_scope<E: ErrorMode>(scope: &'a mut BumpScope<'_, C, A>) -> Result<Self, E> {
        let core = scope.as_mut().mut_begin_scope()?;
        Ok(Self { core })
    }

    /// Returns the `BumpScope` by value.
    #[inline(always)]
    pub fn scope_by_value(&mut self) -> BumpScope<'_, C, A> {
        self.core.scope_by_value().into()
    }

    /// Frees the memory taken up by allocations made since creation of this bump scope guard.
    #[inline(always)]
    pub fn reset(&mut self) {
        self.core.reset();
    }
}
