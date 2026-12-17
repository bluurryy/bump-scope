//! TODO: traits

mod bump_allocator_or_unmanaged;
mod bump_allocator_scope_or_unmanaged;
mod raw_bump_allocator;

pub(crate) mod bump_allocator;
pub(crate) mod bump_allocator_scope;
pub(crate) mod doc;

pub(crate) use raw_bump_allocator::RawBumpAllocator;

pub use bump_allocator::BumpAllocator;
pub use bump_allocator_or_unmanaged::BumpAllocatorOrUnmanaged;
pub use bump_allocator_scope::BumpAllocatorScope;
pub use bump_allocator_scope_or_unmanaged::BumpAllocatorScopeOrUnmanaged;

#[cfg(feature = "panic-on-alloc")]
macro_rules! panics_on_alloc {
    () => {
        " # Panics\n Panics on allocation failure."
    };
}

#[cfg(feature = "panic-on-alloc")]
pub(crate) use panics_on_alloc;

macro_rules! errors_on_alloc {
    () => {
        " # Errors\n Errors on allocation failure."
    };
}

pub(crate) use errors_on_alloc;

macro_rules! assert_implements {
    ([$($what:tt)*] $($ty:ty)*) => {
        #[cfg(test)]
        const _: () = {
            use crate::config::DEFAULT_BUMP_CONFIG as C;

            #[allow(dead_code)]
            type A = crate::Unmanaged<'static>;
            #[allow(dead_code)]
            type Bump = crate::Bump<'static, C, A>;
            #[allow(clippy::extra_unused_lifetimes)]
            const fn implements<'a, What: $($what)*>() {}
            $(
                #[allow(clippy::mut_mut)]
                implements::<$ty>();
            )*
        };
    };
}

assert_implements! {
    [BumpAllocator]

    Bump
    &Bump
    &&Bump
    &mut Bump
    &mut &mut Bump
}

assert_implements! {
    [BumpAllocatorScope<'a>]

    &Bump
    &&Bump
    &mut Bump
    &mut &mut Bump
}
