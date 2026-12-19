use std::{
    alloc::{AllocError, Layout},
    ptr::NonNull,
};

pub struct Unimplemented;

impl Drop for Unimplemented {
    fn drop(&mut self) {}
}

#[expect(clippy::missing_safety_doc)]
pub unsafe trait Allocator2 {
    fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError>;
    fn allocate_zeroed(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError>;
    unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout);
    unsafe fn grow(&self, ptr: NonNull<u8>, old_layout: Layout, new_layout: Layout) -> Result<NonNull<[u8]>, AllocError>;
    unsafe fn grow_zeroed(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError>;

    unsafe fn shrink(&self, ptr: NonNull<u8>, old_layout: Layout, new_layout: Layout) -> Result<NonNull<[u8]>, AllocError>;
}

unsafe impl<const C: bump_scope::config::BumpConfig> Allocator2 for bump_scope::Bump<'_, C> {
    #[inline(always)]
    fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        core::alloc::Allocator::allocate(self, layout).map_err(|_| AllocError)
    }

    #[inline(always)]
    unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
        unsafe { core::alloc::Allocator::deallocate(self, ptr, layout) }
    }

    #[inline(always)]
    fn allocate_zeroed(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        core::alloc::Allocator::allocate_zeroed(self, layout).map_err(|_| AllocError)
    }

    #[inline(always)]
    unsafe fn grow(&self, ptr: NonNull<u8>, old_layout: Layout, new_layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        unsafe { core::alloc::Allocator::grow(self, ptr, old_layout, new_layout).map_err(|_| AllocError) }
    }

    #[inline(always)]
    unsafe fn grow_zeroed(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        unsafe { core::alloc::Allocator::grow_zeroed(self, ptr, old_layout, new_layout).map_err(|_| AllocError) }
    }

    #[inline(always)]
    unsafe fn shrink(&self, ptr: NonNull<u8>, old_layout: Layout, new_layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        unsafe { core::alloc::Allocator::shrink(self, ptr, old_layout, new_layout).map_err(|_| AllocError) }
    }
}

unsafe impl<const MIN_ALIGN: usize> Allocator2 for bumpalo::Bump<MIN_ALIGN> {
    #[inline(always)]
    fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        allocator_api2_for_bumpalo::alloc::Allocator::allocate(&self, layout).map_err(|_| AllocError)
    }

    #[inline(always)]
    unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
        unsafe { allocator_api2_for_bumpalo::alloc::Allocator::deallocate(&self, ptr, layout) }
    }

    #[inline(always)]
    fn allocate_zeroed(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        allocator_api2_for_bumpalo::alloc::Allocator::allocate_zeroed(&self, layout).map_err(|_| AllocError)
    }

    #[inline(always)]
    unsafe fn grow(&self, ptr: NonNull<u8>, old_layout: Layout, new_layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        unsafe {
            allocator_api2_for_bumpalo::alloc::Allocator::grow(&self, ptr, old_layout, new_layout).map_err(|_| AllocError)
        }
    }

    #[inline(always)]
    unsafe fn grow_zeroed(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        unsafe {
            allocator_api2_for_bumpalo::alloc::Allocator::grow_zeroed(&self, ptr, old_layout, new_layout)
                .map_err(|_| AllocError)
        }
    }

    #[inline(always)]
    unsafe fn shrink(&self, ptr: NonNull<u8>, old_layout: Layout, new_layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        unsafe {
            allocator_api2_for_bumpalo::alloc::Allocator::shrink(&self, ptr, old_layout, new_layout).map_err(|_| AllocError)
        }
    }
}

unsafe impl Allocator2 for blink_alloc::Blink {
    #[inline(always)]
    fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        allocator_api2_for_blink_alloc::alloc::Allocator::allocate(self.allocator(), layout).map_err(|_| AllocError)
    }

    #[inline(always)]
    unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
        unsafe { allocator_api2_for_blink_alloc::alloc::Allocator::deallocate(self.allocator(), ptr, layout) }
    }

    #[inline(always)]
    fn allocate_zeroed(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        allocator_api2_for_blink_alloc::alloc::Allocator::allocate_zeroed(self.allocator(), layout).map_err(|_| AllocError)
    }

    #[inline(always)]
    unsafe fn grow(&self, ptr: NonNull<u8>, old_layout: Layout, new_layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        unsafe {
            allocator_api2_for_blink_alloc::alloc::Allocator::grow(self.allocator(), ptr, old_layout, new_layout)
                .map_err(|_| AllocError)
        }
    }

    #[inline(always)]
    unsafe fn grow_zeroed(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        unsafe {
            allocator_api2_for_blink_alloc::alloc::Allocator::grow_zeroed(self.allocator(), ptr, old_layout, new_layout)
                .map_err(|_| AllocError)
        }
    }

    #[inline(always)]
    unsafe fn shrink(&self, ptr: NonNull<u8>, old_layout: Layout, new_layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        unsafe {
            allocator_api2_for_blink_alloc::alloc::Allocator::shrink(self.allocator(), ptr, old_layout, new_layout)
                .map_err(|_| AllocError)
        }
    }
}

#[expect(clippy::mut_from_ref)]
pub trait BumpAllocator2: Allocator2 {
    type Checkpoint;
    type BeginScope<'a>
    where
        Self: 'a;

    fn new() -> Self;
    fn with_capacity(capacity: usize) -> Self;
    fn alloc<T>(&self, value: T) -> &mut T;
    fn try_alloc<T>(&self, value: T) -> Option<&mut T>;
    fn alloc_slice_copy<T: Copy>(&self, value: &[T]) -> &mut [T];
    fn try_alloc_slice_copy<T: Copy>(&self, value: &[T]) -> Option<&mut [T]>;
    fn reset(&mut self);

    fn checkpoint(&self) -> Self::Checkpoint;
    #[expect(clippy::missing_safety_doc)]
    unsafe fn reset_to(&self, checkpoint: Self::Checkpoint);

    fn begin_scope(&self) -> Self::BeginScope<'_>;
}

impl<const C: bump_scope::config::BumpConfig> BumpAllocator2 for bump_scope::Bump<'_, C> {
    type Checkpoint = bump_scope::Checkpoint;
    type BeginScope<'a>
        = bump_scope::Bump<'a, C>
    where
        Self: 'a;

    #[inline(always)]
    fn new() -> Self {
        ::bump_scope::Bump::new()
    }

    #[inline(always)]
    fn with_capacity(capacity: usize) -> Self {
        let bump = ::bump_scope::Bump::new();
        bump.reserve(capacity);
        bump
    }

    #[inline(always)]
    fn alloc<T>(&self, value: T) -> &mut T {
        self.alloc(value).leak()
    }

    #[inline(always)]
    fn try_alloc<T>(&self, value: T) -> Option<&mut T> {
        match self.try_alloc(value) {
            Ok(value) => Some(value.leak()),
            Err(_) => None,
        }
    }

    #[inline(always)]
    fn alloc_slice_copy<T: Copy>(&self, value: &[T]) -> &mut [T] {
        self.alloc_slice_copy(value).into_mut()
    }

    #[inline(always)]
    fn try_alloc_slice_copy<T: Copy>(&self, value: &[T]) -> Option<&mut [T]> {
        match self.try_alloc_slice_copy(value) {
            Ok(value) => Some(value.into_mut()),
            Err(_) => None,
        }
    }

    #[inline(always)]
    fn reset(&mut self) {
        self.reset();
    }

    #[inline(always)]
    fn checkpoint(&self) -> Self::Checkpoint {
        self.checkpoint()
    }

    #[inline(always)]
    unsafe fn reset_to(&self, checkpoint: Self::Checkpoint) {
        unsafe { self.reset_to(checkpoint) }
    }

    #[inline(always)]
    fn begin_scope(&self) -> Self::BeginScope<'_> {
        self.begin_scope()
    }
}

impl<const MIN_ALIGN: usize> BumpAllocator2 for bumpalo::Bump<MIN_ALIGN> {
    type Checkpoint = Unimplemented;
    type BeginScope<'a>
        = Unimplemented
    where
        Self: 'a;

    #[inline(always)]
    fn new() -> Self {
        // NOTE: `with_min_align` is faster than `new`
        bumpalo::Bump::with_min_align()
    }

    #[inline(always)]
    fn with_capacity(capacity: usize) -> Self {
        bumpalo::Bump::with_min_align_and_capacity(capacity)
    }

    #[inline(always)]
    fn alloc<T>(&self, value: T) -> &mut T {
        self.alloc(value)
    }

    #[inline(always)]
    fn try_alloc<T>(&self, value: T) -> Option<&mut T> {
        self.try_alloc(value).ok()
    }

    #[inline(always)]
    fn alloc_slice_copy<T: Copy>(&self, value: &[T]) -> &mut [T] {
        self.alloc_slice_copy(value)
    }

    #[inline(always)]
    fn try_alloc_slice_copy<T: Copy>(&self, value: &[T]) -> Option<&mut [T]> {
        self.try_alloc_slice_copy(value).ok()
    }

    #[inline(always)]
    fn reset(&mut self) {
        self.reset();
    }

    #[inline(always)]
    fn checkpoint(&self) -> Self::Checkpoint {
        Unimplemented
    }

    #[inline(always)]
    unsafe fn reset_to(&self, checkpoint: Self::Checkpoint) {
        _ = checkpoint;
    }

    #[inline(always)]
    fn begin_scope(&self) -> Self::BeginScope<'_> {
        Unimplemented
    }
}

impl BumpAllocator2 for blink_alloc::Blink {
    type Checkpoint = Unimplemented;
    type BeginScope<'a>
        = Unimplemented
    where
        Self: 'a;

    #[inline(always)]
    fn new() -> Self {
        blink_alloc::Blink::new()
    }

    #[inline(always)]
    fn with_capacity(capacity: usize) -> Self {
        let this = blink_alloc::Blink::with_chunk_size(capacity);
        // Blink does not allocate a chunk on creation.
        // We allocate here to make sure a chunk is allocated to make it fair.
        _ = this.allocator().allocate(Layout::new::<[u64; 2]>()).ok();
        this
    }

    #[inline(always)]
    fn alloc<T>(&self, value: T) -> &mut T {
        self.put_no_drop(value)
    }

    #[inline(always)]
    fn try_alloc<T>(&self, value: T) -> Option<&mut T> {
        self.emplace_no_drop().try_value(value).ok()
    }

    #[inline(always)]
    fn alloc_slice_copy<T: Copy>(&self, value: &[T]) -> &mut [T] {
        self.copy_slice(value)
    }

    #[inline(always)]
    fn try_alloc_slice_copy<T: Copy>(&self, value: &[T]) -> Option<&mut [T]> {
        self.try_copy_slice(value)
    }

    #[inline(always)]
    fn reset(&mut self) {
        self.reset();
    }

    #[inline(always)]
    fn checkpoint(&self) -> Self::Checkpoint {
        Unimplemented
    }

    #[inline(always)]
    unsafe fn reset_to(&self, checkpoint: Self::Checkpoint) {
        _ = checkpoint;
    }

    #[inline(always)]
    fn begin_scope(&self) -> Self::BeginScope<'_> {
        Unimplemented
    }
}

/// For wrapping the bump allocator implementations, so we can call the trait methods
/// easily without getting overwritten by inherent methods or leading to disambiguities.
pub struct Newtype<B: BumpAllocator2>(B);

impl<B: BumpAllocator2> Newtype<B> {
    #[inline(always)]
    #[expect(dead_code)]
    fn new() -> Self {
        Newtype(B::new())
    }

    #[inline(always)]
    fn with_capacity(capacity: usize) -> Self {
        Newtype(B::with_capacity(capacity))
    }

    #[inline(always)]
    fn alloc<T>(&self, value: T) -> &mut T {
        B::alloc(&self.0, value)
    }

    #[inline(always)]
    fn try_alloc<T>(&self, value: T) -> Option<&mut T> {
        B::try_alloc(&self.0, value)
    }

    #[inline(always)]
    fn alloc_slice_copy<T: Copy>(&self, value: &[T]) -> &mut [T] {
        B::alloc_slice_copy(&self.0, value)
    }

    #[inline(always)]
    fn try_alloc_slice_copy<T: Copy>(&self, value: &[T]) -> Option<&mut [T]> {
        B::try_alloc_slice_copy(&self.0, value)
    }

    #[inline(always)]
    fn begin_scope(&self) -> B::BeginScope<'_> {
        B::begin_scope(&self.0)
    }

    #[inline(always)]
    fn reset(&mut self) {
        B::reset(&mut self.0);
    }

    #[inline(always)]
    fn checkpoint(&self) -> B::Checkpoint {
        B::checkpoint(&self.0)
    }

    #[inline(always)]
    unsafe fn reset_to(&self, checkpoint: B::Checkpoint) {
        unsafe { B::reset_to(&self.0, checkpoint) };
    }

    #[inline(always)]
    fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        B::allocate(&self.0, layout)
    }

    #[inline(always)]
    #[expect(dead_code)]
    fn allocate_zeroed(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        B::allocate_zeroed(&self.0, layout)
    }

    #[inline(always)]
    unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
        unsafe { B::deallocate(&self.0, ptr, layout) }
    }

    #[inline(always)]
    unsafe fn grow(&self, ptr: NonNull<u8>, old_layout: Layout, new_layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        unsafe { B::grow(&self.0, ptr, old_layout, new_layout) }
    }

    #[inline(always)]
    #[expect(dead_code)]
    unsafe fn grow_zeroed(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        unsafe { B::grow_zeroed(&self.0, ptr, old_layout, new_layout) }
    }

    #[inline(always)]
    unsafe fn shrink(&self, ptr: NonNull<u8>, old_layout: Layout, new_layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        unsafe { B::shrink(&self.0, ptr, old_layout, new_layout) }
    }
}

mod create_bump_by_library {
    macro_rules! bump_scope {
        ($min_align:literal, $upwards:literal) => {
            use ::bump_scope::config::{BumpConfig, BumpConfigBuilder};

            const C: BumpConfig = BumpConfigBuilder::new()
                .upwards($upwards)
                .min_align($min_align)
                .build();

            pub type Bump = Newtype<bump_scope::Bump<'static, C>>;

            #[allow(dead_code)]
            pub type Checkpoint = bump_scope::Checkpoint;

            #[allow(dead_code)]
            pub type BeginScope<'a> = bump_scope::Bump<'a, C>;
        };
    }

    macro_rules! bump_scope_up {
        ($min_align:literal) => {
            $crate::create_bump_by_library::bump_scope!($min_align, true);
        };
    }

    macro_rules! bump_scope_down {
        ($min_align:literal) => {
            $crate::create_bump_by_library::bump_scope!($min_align, false);
        };
    }

    macro_rules! bumpalo {
        ($min_align:literal) => {
            pub type Bump = Newtype<bumpalo::Bump<$min_align>>;

            #[allow(dead_code)]
            pub type Checkpoint = Unimplemented;

            #[allow(dead_code)]
            pub type BeginScope = Unimplemented;
        };
    }

    macro_rules! blink_alloc {
        ($min_align:literal) => {
            pub type Bump = Newtype<blink_alloc::Blink>;

            #[allow(dead_code)]
            pub type Checkpoint = Unimplemented;

            #[allow(dead_code)]
            pub type BeginScope = Unimplemented;
        };
    }

    pub(crate) use blink_alloc;
    pub(crate) use bump_scope;
    pub(crate) use bump_scope_down;
    pub(crate) use bump_scope_up;
    pub(crate) use bumpalo;
}

macro_rules! benches_library {
    (
        $library:ident

        $name:ident {
            min_align($min_align:literal)
            wrap($run_f:ident) {
                $($wrap:tt)*
            }
            $run_label:ident $({$($generics:tt)+})? ($($param:ident: $param_ty:ty),*) $(-> $ret:ty)? {
                $($run:tt)*
            }
        }
    ) => {
        pastey::paste! {
            #[allow(mismatched_lifetime_syntaxes)]
            mod [<$name _ $library _impl>] {
                crate::create_bump_by_library::$library!($min_align);

                #[allow(unused_imports)]
                use crate::*;

                const _: () = {
                    // just for language server coloring
                    #[expect(dead_code)]
                    fn $run_label() {}
                };

                #[inline(never)]
                #[unsafe(no_mangle)]
                pub fn [<entry_bench_ $name _ $library>]$(<$($generics)*>)?($($param: $param_ty),*) $(-> $ret)? {
                    $($run)*
                }

                #[inline(never)]
                pub fn [<bench_ $name _ $library>](f: $(for<$($generics)*>)? fn($($param_ty),*) $(-> $ret)?) {
                    let $run_f = |$($param),*| {
                        _ = std::hint::black_box(f($(std::hint::black_box($param)),*));
                    };

                    $($wrap)*
                }
            }

            pub use [<$name _ $library _impl>]::[<entry_bench_ $name _ $library>];
            pub use [<$name _ $library _impl>]::[<bench_ $name _ $library>];
        }
    };
}

macro_rules! benches {
    ($($name:ident { $($content:tt)* })*) => {
        pastey::paste! {
            $(
                const _: () = {
                    // just for language server coloring
                    mod $name {}
                };

                benches_library! {
                    bump_scope_up $name { $($content)* }
                }

                benches_library! {
                    bump_scope_down $name { $($content)* }
                }

                benches_library! {
                    bumpalo $name { $($content)* }
                }

                benches_library! {
                    blink_alloc $name { $($content)* }
                }
            )*
        }
    };
}

pub struct BigStruct(#[expect(dead_code)] [u64; 7]);

const U8_SLICE: &[u8] = &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17];
const U32_SLICE: &[u32] = &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17];

impl BigStruct {
    fn new() -> Self {
        Self([0; 7])
    }
}

benches! {
    alloc_u8 {
        min_align(1)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            run(&bump, 42);
        }
        run(bump: &Bump, value: u8) -> &u8 {
            bump.alloc(value)
        }
    }

    alloc_u8_overaligned {
        min_align(8)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            run(&bump, 42);
        }
        run(bump: &Bump, value: u8) -> &u8 {
            bump.alloc(value)
        }
    }

    try_alloc_u8 {
        min_align(1)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            run(&bump, 42);
        }
        run(bump: &Bump, value: u8) -> Option<&mut u8> {
            bump.try_alloc(value)
        }
    }

    try_alloc_u8_overaligned {
        min_align(8)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            run(&bump, 42);
        }
        run(bump: &Bump, value: u8) -> Option<&mut u8> {
            bump.try_alloc(value)
        }
    }

    alloc_u32 {
        min_align(1)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            run(&bump, 42);
        }
        run(bump: &Bump, value: u32) -> &u32 {
            bump.alloc(value)
        }
    }

    alloc_u32_aligned {
        min_align(4)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            run(&bump, 42);
        }
        run(bump: &Bump, value: u32) -> &mut u32 {
            bump.alloc(value)
        }
    }

    alloc_u32_overaligned {
        min_align(8)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            run(&bump, 42);
        }
        run(bump: &Bump, value: u32) -> &mut u32 {
            bump.alloc(value)
        }
    }

    try_alloc_u32 {
        min_align(1)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            run(&bump, 42);
        }
        run(bump: &Bump, value: u32) -> Option<&mut u32> {
            bump.try_alloc(value)
        }
    }

    try_alloc_u32_aligned {
        min_align(4)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            run(&bump, 42);
        }
        run(bump: &Bump, value: u32) -> Option<&mut u32> {
            bump.try_alloc(value)
        }
    }

    try_alloc_u32_overaligned {
        min_align(8)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            run(&bump, 42);
        }
        run(bump: &Bump, value: u32) -> Option<&mut u32> {
            bump.try_alloc(value)
        }
    }

    alloc_big_struct {
        min_align(1)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            run(&bump, BigStruct::new());
        }
        run(bump: &Bump, value: BigStruct) -> &mut BigStruct {
            bump.alloc(value)
        }
    }

    alloc_big_struct_aligned {
        min_align(8)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            run(&bump, BigStruct::new());
        }
        run(bump: &Bump, value: BigStruct) -> &mut BigStruct {
            bump.alloc(value)
        }
    }

    alloc_big_struct_overaligned {
        min_align(16)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            run(&bump, BigStruct::new());
        }
        run(bump: &Bump, value: BigStruct) -> &mut BigStruct {
            bump.alloc(value)
        }
    }

    try_alloc_big_struct {
        min_align(1)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            run(&bump, BigStruct::new());
        }
        run(bump: &Bump, value: BigStruct) -> Option<&mut BigStruct> {
            bump.try_alloc(value)
        }
    }

    try_alloc_big_struct_aligned {
        min_align(8)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            run(&bump, BigStruct::new());
        }
        run(bump: &Bump, value: BigStruct) -> Option<&mut BigStruct> {
            bump.try_alloc(value)
        }
    }

    try_alloc_big_struct_overaligned {
        min_align(16)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            run(&bump, BigStruct::new());
        }
        run(bump: &Bump, value: BigStruct) -> Option<&mut BigStruct> {
            bump.try_alloc(value)
        }
    }

    alloc_u32_slice {
        min_align(1)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            run(&bump, U32_SLICE);
        }
        run {'a} (bump: &'a Bump, value: &[u32]) -> &'a mut [u32] {
            bump.alloc_slice_copy(value)
        }
    }

    alloc_u32_slice_aligned {
        min_align(4)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            run(&bump, U32_SLICE);
        }
        run {'a} (bump: &'a Bump, value: &[u32]) -> &'a mut [u32] {
            bump.alloc_slice_copy(value)
        }
    }

    alloc_u32_slice_overaligned {
        min_align(8)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            run(&bump, U32_SLICE);
        }
        run {'a} (bump: &'a Bump, value: &[u32]) -> &'a mut [u32] {
            bump.alloc_slice_copy(value)
        }
    }

    try_alloc_u32_slice {
        min_align(1)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            run(&bump, U32_SLICE);
        }
        run {'a} (bump: &'a Bump, value: &[u32]) -> Option<&'a mut [u32]> {
            bump.try_alloc_slice_copy(value)
        }
    }

    try_alloc_u32_slice_aligned {
        min_align(4)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            run(&bump, U32_SLICE);
        }
        run {'a} (bump: &'a Bump, value: &[u32]) -> Option<&'a mut [u32]> {
            bump.try_alloc_slice_copy(value)
        }
    }

    try_alloc_u32_slice_overaligned {
        min_align(8)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            run(&bump, U32_SLICE);
        }
        run {'a} (bump: &'a Bump, value: &[u32]) -> Option<&'a mut [u32]> {
            bump.try_alloc_slice_copy(value)
        }
    }

    alloc_u8_slice {
        min_align(1)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            run(&bump, U8_SLICE);
        }
        run {'a} (bump: &'a Bump, value: &[u8]) -> &'a mut [u8] {
            bump.alloc_slice_copy(value)
        }
    }

    alloc_u8_slice_overaligned {
        min_align(8)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            run(&bump, U8_SLICE);
        }
        run {'a} (bump: &'a Bump, value: &[u8]) -> &'a mut [u8] {
            bump.alloc_slice_copy(value)
        }
    }

    try_alloc_u8_slice {
        min_align(1)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            run(&bump, U8_SLICE);
        }
        run {'a} (bump: &'a Bump, value: &[u8]) -> Option<&'a mut [u8]> {
            bump.try_alloc_slice_copy(value)
        }
    }

    try_alloc_u8_slice_overaligned {
        min_align(8)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            run(&bump, U8_SLICE);
        }
        run {'a} (bump: &'a Bump, value: &[u8]) -> Option<&'a mut [u8]> {
            bump.try_alloc_slice_copy(value)
        }
    }

    allocate {
        min_align(1)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            run(&bump);
        }
        run(bump: &Bump) -> Result<NonNull<[u8]>, AllocError> {
            bump.allocate(Layout::new::<u32>())
        }
    }

    grow_same_align {
        min_align(1)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            let ptr = bump.allocate(Layout::new::<u32>()).unwrap().cast::<u8>();
            run(&bump, ptr);
        }
        run(bump: &Bump, ptr: NonNull<u8>) ->  Result<NonNull<[u8]>, AllocError> {
            unsafe { bump.grow(ptr, Layout::new::<u32>(), Layout::new::<[u32; 2]>()) }
        }
    }

    grow_smaller_align {
        min_align(1)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            let ptr = bump.allocate(Layout::new::<u32>()).unwrap().cast::<u8>();
            run(&bump, ptr);
        }
        run(bump: &Bump, ptr: NonNull<u8>) ->  Result<NonNull<[u8]>, AllocError> {
            unsafe { bump.grow(ptr, Layout::new::<u32>(), Layout::new::<[u16; 4]>()) }
        }
    }

    grow_larger_align {
        min_align(1)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            let ptr = bump.allocate(Layout::new::<u32>()).unwrap().cast::<u8>();
            run(&bump, ptr);
        }
        run(bump: &Bump, ptr: NonNull<u8>) ->  Result<NonNull<[u8]>, AllocError> {
            unsafe { bump.grow(ptr, Layout::new::<u32>(), Layout::new::<u64>()) }
        }
    }

    shrink_same_align {
        min_align(1)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            let ptr = bump.allocate(Layout::new::<[u32; 2]>()).unwrap().cast::<u8>();
            run(&bump, ptr);
        }
        run(bump: &Bump, ptr: NonNull<u8>) ->  Result<NonNull<[u8]>, AllocError> {
            unsafe { bump.shrink(ptr, Layout::new::<[u32; 2]>(), Layout::new::<u32>()) }
        }
    }

    shrink_smaller_align {
        min_align(1)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            let ptr = bump.allocate(Layout::new::<u32>()).unwrap().cast::<u8>();
            run(&bump, ptr);
        }
        run(bump: &Bump, ptr: NonNull<u8>) ->  Result<NonNull<[u8]>, AllocError> {
            unsafe { bump.shrink(ptr, Layout::new::<u32>(), Layout::new::<u16>()) }
        }
    }

    shrink_larger_align {
        min_align(1)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            let ptr = bump.allocate(Layout::new::<[u16; 4]>()).unwrap().cast::<u8>();
            run(&bump, ptr);
        }
        run(bump: &Bump, ptr: NonNull<u8>) ->  Result<NonNull<[u8]>, AllocError> {
            unsafe { bump.shrink(ptr, Layout::new::<[u16; 4]>(), Layout::new::<u32>()) }
        }
    }

    deallocate {
        min_align(1)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            let ptr = bump.allocate(Layout::new::<u32>()).unwrap().cast::<u8>();
            run(&bump, ptr);
        }
        run(bump: &Bump, ptr: NonNull<u8>) {
            unsafe { bump.deallocate(ptr, Layout::new::<u32>()) }
        }
    }

    deallocate_non_last {
        min_align(1)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            let ptr = bump.allocate(Layout::new::<u32>()).unwrap().cast::<u8>();
            bump.allocate(Layout::new::<u32>()).unwrap();
            run(&bump, ptr);
        }
        run(bump: &Bump, ptr: NonNull<u8>) {
            unsafe { bump.deallocate(ptr, Layout::new::<u32>()) }
        }
    }

    black_box_allocate {
        min_align(1)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            run(&bump, Layout::new::<u32>());
        }
        run(bump: &Bump, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
            bump.allocate(layout)
        }
    }

    black_box_grow_same_align {
        min_align(1)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            let ptr = bump.allocate(Layout::new::<u32>()).unwrap().cast::<u8>();
            run(&bump, ptr, Layout::new::<u32>(), Layout::new::<[u32; 2]>());
        }
        run(bump: &Bump, ptr: NonNull<u8>, old: Layout, new: Layout) ->  Result<NonNull<[u8]>, AllocError> {
            unsafe { bump.grow(ptr, old, new) }
        }
    }

    black_box_grow_smaller_align {
        min_align(1)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            let ptr = bump.allocate(Layout::new::<u32>()).unwrap().cast::<u8>();
            run(&bump, ptr, Layout::new::<u32>(), Layout::new::<[u16; 4]>());
        }
        run(bump: &Bump, ptr: NonNull<u8>, old: Layout, new: Layout) ->  Result<NonNull<[u8]>, AllocError> {
            unsafe { bump.grow(ptr, old, new) }
        }
    }

    black_box_grow_larger_align {
        min_align(1)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            let ptr = bump.allocate(Layout::new::<u32>()).unwrap().cast::<u8>();
            run(&bump, ptr, Layout::new::<u32>(), Layout::new::<u64>());
        }
        run(bump: &Bump, ptr: NonNull<u8>, old: Layout, new: Layout) ->  Result<NonNull<[u8]>, AllocError> {
            unsafe { bump.grow(ptr, old, new) }
        }
    }

    black_box_shrink_same_align {
        min_align(1)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            let ptr = bump.allocate(Layout::new::<[u32; 2]>()).unwrap().cast::<u8>();
            run(&bump, ptr, Layout::new::<[u32; 2]>(), Layout::new::<u32>());
        }
        run(bump: &Bump, ptr: NonNull<u8>, old: Layout, new: Layout) ->  Result<NonNull<[u8]>, AllocError> {
            unsafe { bump.shrink(ptr, old, new) }
        }
    }

    black_box_shrink_smaller_align {
        min_align(1)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            let ptr = bump.allocate(Layout::new::<u32>()).unwrap().cast::<u8>();
            run(&bump, ptr, Layout::new::<u32>(), Layout::new::<u16>());
        }
        run(bump: &Bump, ptr: NonNull<u8>, old: Layout, new: Layout) ->  Result<NonNull<[u8]>, AllocError> {
            unsafe { bump.shrink(ptr, old, new) }
        }
    }

    black_box_shrink_larger_align {
        min_align(1)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            let ptr = bump.allocate(Layout::new::<[u16; 4]>()).unwrap().cast::<u8>();
            run(&bump, ptr, Layout::new::<[u16; 4]>(), Layout::new::<u32>());
        }
        run(bump: &Bump, ptr: NonNull<u8>, old: Layout, new: Layout) ->  Result<NonNull<[u8]>, AllocError> {
            unsafe { bump.shrink(ptr, old, new) }
        }
    }

    black_box_deallocate {
        min_align(1)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            let ptr = bump.allocate(Layout::new::<u32>()).unwrap().cast::<u8>();
            run(&bump, ptr, Layout::new::<u32>());
        }
        run(bump: &Bump, ptr: NonNull<u8>, layout: Layout) {
            unsafe { bump.deallocate(ptr, layout) }
        }
    }

    black_box_deallocate_non_last {
        min_align(1)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            let ptr = bump.allocate(Layout::new::<u32>()).unwrap().cast::<u8>();
            bump.allocate(Layout::new::<u32>()).unwrap();
            run(&bump, ptr, Layout::new::<u32>());
        }
        run(bump: &Bump, ptr: NonNull<u8>, layout: Layout) {
            unsafe { bump.deallocate(ptr, layout) }
        }
    }

    reset {
        min_align(1)
        wrap(run) {
            let mut bump = Bump::with_capacity(1024);
            bump.allocate(Layout::new::<u32>()).unwrap();
            run(&mut bump);
        }
        run(bump: &mut Bump) {
            bump.reset();
        }
    }

    create_scope {
        min_align(1)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            run(&bump);
        }
        run(bump: &Bump) -> BeginScope {
            bump.begin_scope()
        }
    }

    drop_scope {
        min_align(1)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            let scope = bump.begin_scope();
            run(scope);
        }
        run(scope: BeginScope) {
            drop(scope)
        }
    }

    checkpoint {
        min_align(1)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            run(&bump);
        }
        run(bump: &Bump) -> Checkpoint {
            bump.checkpoint()
        }
    }

    reset_to {
        min_align(1)
        wrap(run) {
            let bump = Bump::with_capacity(1024);
            let checkpoint = bump.checkpoint();
            run(&bump, checkpoint);
        }
        run(bump: &Bump, checkpoint: Checkpoint) {
            unsafe { bump.reset_to(checkpoint) }
        }
    }
}
