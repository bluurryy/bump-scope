use core::ptr::NonNull;

pub(crate) const DUMMY_POS: NonNull<u8> =
    NonNull::new((&raw const DUMMY_MEMORY_REGION.dummy_pos).cast_mut().cast::<u8>()).unwrap();
pub(crate) const DUMMY_POS_MINUS_16: NonNull<u8> = unsafe { DUMMY_POS.byte_sub(16) };
pub(crate) const DUMMY_POS_PLUS_16: NonNull<u8> = unsafe { DUMMY_POS.byte_add(16) };

#[repr(C, align(16))]
struct DummyMemoryRegionSlot([u8; 16]);

impl DummyMemoryRegionSlot {
    const fn new() -> Self {
        Self([0; _])
    }
}

#[repr(C, align(64))]
struct DummyMemoryRegion {
    dummy_pos_minus_16: DummyMemoryRegionSlot,
    dummy_pos: DummyMemoryRegionSlot,
}

static DUMMY_MEMORY_REGION: DummyMemoryRegion = DummyMemoryRegion {
    dummy_pos_minus_16: DummyMemoryRegionSlot::new(),
    dummy_pos: DummyMemoryRegionSlot::new(),
};
