//! Traits that allow you to be generic over bump allocator types.
//!
//! You should only need these traits when you are writing code generic over `Bump*` allocator types
//! since all the methods of these traits are also available as inherent methods on their implementers.
//!
//! Methods that return const generic types, like [`begin_scope`] are only available with the nightly feature,
//! but they are still available as inherent methods.
//!
//! [`begin_scope`]: BumpAllocator::begin_scope

mod bump_allocator_or_unmanaged;
mod bump_allocator_scope_or_unmanaged;
mod mut_bump_allocator_scope;
mod raw_bump_allocator;
mod raw_mut_bump_allocator;

pub(crate) mod bump_allocator;
pub(crate) mod bump_allocator_scope;
pub(crate) mod doc;
pub(crate) mod mut_bump_allocator;

pub(crate) use raw_bump_allocator::RawBumpAllocator;
pub(crate) use raw_mut_bump_allocator::RawMutBumpAllocator;

pub use bump_allocator::BumpAllocator;
pub use bump_allocator_or_unmanaged::BumpAllocatorOrUnmanaged;
pub use bump_allocator_scope::BumpAllocatorScope;
pub use bump_allocator_scope_or_unmanaged::BumpAllocatorScopeOrUnmanaged;
pub use mut_bump_allocator::MutBumpAllocator;
pub use mut_bump_allocator_scope::MutBumpAllocatorScope;

use crate::config::BumpConfig;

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
            type Bump = crate::Bump<C, A>;
            #[allow(dead_code)]
            type BumpScope<'a> = crate::BumpScope<'a, C, A>;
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

    BumpScope
    &BumpScope
    &&BumpScope
    &mut BumpScope
    &mut &mut BumpScope
}

assert_implements! {
    [BumpAllocatorScope<'a>]

    &Bump
    &&Bump
    &mut Bump
    &mut &mut Bump

    BumpScope
    &BumpScope
    &&BumpScope
    &mut BumpScope
    &mut &mut BumpScope
}

assert_implements! {
    [MutBumpAllocator]

    Bump
    &mut Bump
    &mut &mut Bump

    BumpScope
    &mut BumpScope
    &mut &mut BumpScope
}

assert_implements! {
    [MutBumpAllocatorScope<'a>]

    &mut Bump
    &mut &mut Bump

    BumpScope
    &mut BumpScope
    &mut &mut BumpScope
}
