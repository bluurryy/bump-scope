use core::{
    alloc::Allocator,
    ops::{Deref, DerefMut},
};

use crate::{
    BumpScope,
    chunk_types::Chunk,
    config::{BumpConfig, config},
};

/// Returned from [`BumpScope::claim`].
#[repr(C)] // we put the hot field at the start
#[must_use]
pub struct BumpClaimGuard<'b, 'a, const C: BumpConfig, A: Allocator> {
    claimant: BumpScope<'a, C, A>,
    original: &'b BumpScope<'a, C, A>,
}

impl<const C: BumpConfig, A: Allocator> Drop for BumpClaimGuard<'_, '_, C, A> {
    #[inline(always)]
    fn drop(&mut self) {
        self.original.set_chunk(self.claimant.chunk());
    }
}

impl<'a, const C: BumpConfig, A: Allocator> Deref for BumpClaimGuard<'_, 'a, C, A> {
    type Target = BumpScope<'a, C, A>;

    #[inline(always)]
    fn deref(&self) -> &Self::Target {
        &self.claimant
    }
}

impl<const C: BumpConfig, A: Allocator> DerefMut for BumpClaimGuard<'_, '_, C, A> {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.claimant
    }
}

impl<'b, 'a, const C: BumpConfig, A: Allocator> BumpClaimGuard<'b, 'a, C, A> {
    #[inline(always)]
    pub(crate) fn new(original: &'b BumpScope<'a, C, A>) -> Self {
        assert!(config!(claimable), "`claim` is only available when `claimable` is enabled");

        if original.chunk().is_claimed() {
            already_claimed();
        }

        let claimant = unsafe { original.clone_unchecked() };

        original.set_chunk(Chunk::CLAIMED);

        Self { claimant, original }
    }
}

#[cold]
#[cfg_attr(not(panic = "immediate-abort"), inline(never))]
fn already_claimed() {
    panic!("bump allocator is already claimed");
}
