//! Stuff that is missing from the stable's std.
#![expect(clippy::pedantic)]

pub(crate) mod hint;
pub(crate) mod non_null;

#[cfg(feature = "alloc")]
pub(crate) mod slice;
