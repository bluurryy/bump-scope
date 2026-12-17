use std::mem;

use bump_scope::{
    Bump,
    config::{BumpConfig, BumpConfigBuilder},
};

use crate::common::InstrumentedAllocator;

#[test]
#[should_panic = "bump allocator has no chunks"]
fn test_panic_change_config_unallocated() {
    const OLD_C: BumpConfig = BumpConfigBuilder::new().const_constructible(true).build();
    const NEW_C: BumpConfig = BumpConfigBuilder::new().const_constructible(false).build();
    let bump: Bump<OLD_C> = Bump::const_new();
    let _: Bump<NEW_C> = bump.change_config();
}

#[test]
#[should_panic = "bump allocator is claimed"]
fn test_panic_change_config_claimed() {
    const OLD_C: BumpConfig = BumpConfigBuilder::new().claimable(true).build();
    const NEW_C: BumpConfig = BumpConfigBuilder::new().claimable(false).build();
    let allocator = InstrumentedAllocator::new();

    let payload = std::panic::catch_unwind(|| {
        let bump: Bump<OLD_C, &InstrumentedAllocator> = Bump::new_in(&allocator);
        mem::forget(bump.begin_scope());
        let _: Bump<NEW_C, &InstrumentedAllocator> = bump.change_config();
    })
    .unwrap_err();

    assert_eq!(allocator.leaks().len(), 1);

    std::panic::resume_unwind(payload);
}
