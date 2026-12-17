use core::{alloc::Layout, fmt};

use crate::{
    chunk_size_config::ChunkSizeConfig,
    chunk_types::AllocatedChunk,
    config::{BumpConfig, config},
};

/// See [`ChunkSizeConfig::align_size`].
pub(crate) const fn align_allocation_size<const C: BumpConfig>(size: usize) -> usize {
    Constants::<C>::CONFIG.align_size(size)
}

macro_rules! attempt {
    ($expr:expr) => {
        match $expr {
            Some(some) => some,
            None => return None,
        }
    };
}

pub(crate) trait ChunkLayout: Copy + fmt::Debug {
    fn to_hint<const C: BumpConfig>(self) -> Option<ChunkSize>;
    fn layout<const C: BumpConfig>(self) -> Option<Layout>;
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ChunkSizeDefault;

impl ChunkLayout for ChunkSizeDefault {
    fn to_hint<const C: BumpConfig>(self) -> Option<ChunkSize> {
        Some(ChunkSize(config!(default_initial_chunk_size)))
    }

    fn layout<const C: BumpConfig>(self) -> Option<Layout> {
        Some(Constants::<C>::DEFAULT_LAYOUT)
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ChunkSize(pub(crate) usize);

impl ChunkSize {
    pub(crate) const fn max(self, other: Self) -> Self {
        if self.0 > other.0 { self } else { other }
    }
}

impl ChunkLayout for ChunkSize {
    fn to_hint<const C: BumpConfig>(self) -> Option<ChunkSize> {
        Some(self)
    }

    fn layout<const C: BumpConfig>(self) -> Option<Layout> {
        let config = Constants::<C>::CONFIG;
        let hint = self.0;
        let size = attempt!(config.calc_layout_size(hint)).get();
        let align = AllocatedChunk::<C>::HEADER_LAYOUT.align();
        Layout::from_size_align(size, align).ok()
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ChunkSizeCapacity(pub(crate) Layout);

impl ChunkLayout for ChunkSizeCapacity {
    fn to_hint<const C: BumpConfig>(self) -> Option<ChunkSize> {
        Some(ChunkSize(attempt!(Constants::<C>::CONFIG.calc_size_from_capacity(self.0))))
    }

    fn layout<const C: BumpConfig>(self) -> Option<Layout> {
        self.to_hint::<C>()?.layout::<C>()
    }
}

pub(crate) struct Constants<const C: BumpConfig>;

impl<const C: BumpConfig> Constants<C> {
    pub(crate) const CONFIG: ChunkSizeConfig = ChunkSizeConfig {
        up: config!(upwards),
        chunk_header_layout: AllocatedChunk::<C>::HEADER_LAYOUT,
    };

    const DEFAULT_LAYOUT: Layout = {
        let size = match Self::CONFIG.calc_layout_size(config!(default_initial_chunk_size)) {
            Some(some) => some.get(),
            None => panic!("failed to calculate minimum chunk size"),
        };

        match Layout::from_size_align(size, AllocatedChunk::<C>::HEADER_LAYOUT.align()) {
            Ok(ok) => ok,
            Err(_) => panic!("failed to calculate minimum chunk layout"),
        }
    };
}
