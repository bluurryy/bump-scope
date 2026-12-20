//! Bump allocator traits.

mod bump_allocator_or_unmanaged;
mod bump_allocator_scope_or_unmanaged;
mod raw_bump_allocator;

pub(crate) mod bump_allocator;
pub(crate) mod bump_allocator_scope;

pub(crate) use raw_bump_allocator::RawBumpAllocator;

pub use bump_allocator::BumpAllocator;
pub use bump_allocator_or_unmanaged::BumpAllocatorOrUnmanaged;
pub use bump_allocator_scope::BumpAllocatorScope;
pub use bump_allocator_scope_or_unmanaged::BumpAllocatorScopeOrUnmanaged;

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
