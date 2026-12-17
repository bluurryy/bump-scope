//! Minimal string implementation for internal usage.
//! Would be replaced by `alloc::String` if that becomes generic over its allocator.
//!
//! For now we add a `ErrorMode` generic, just because it makes for simpler code.

use core::{alloc::Allocator, ffi::CStr, fmt, marker::PhantomData};

use alloc::boxed::Box;

use crate::{
    Bump, bump_allocation::IntoRef, config::BumpConfig, containers::MutBumpVec, error_mode::ErrorMode,
    extra::box_from_utf8_unchecked,
};

#[repr(transparent)]
pub(crate) struct MutBumpString<'bump, 'parent, const C: BumpConfig, A: Allocator, E> {
    vec: MutBumpVec<'bump, 'parent, u8, C, A>,
    marker: PhantomData<fn() -> E>,
}

impl<'bump, 'parent, const C: BumpConfig, A: Allocator, E> MutBumpString<'bump, 'parent, C, A, E>
where
    E: ErrorMode,
{
    pub(crate) fn from_vec(mut vec: MutBumpVec<'bump, 'parent, u8, C, A>) -> Self {
        // no bytes is valid utf8
        vec.clear();

        Self {
            vec,
            marker: PhantomData,
        }
    }

    pub(crate) fn push_str(&mut self, str: &str) -> Result<(), E> {
        self.vec.extend_from_slice(str.as_bytes())
    }

    pub(crate) fn write_fmt(&mut self, args: fmt::Arguments) -> Result<(), E> {
        fmt::Write::write_fmt(self, args).map_err(|_| {
            // Either an allocation failed or the `fmt()` implementor returned an error,
            // in both cases we return an `AllocError`.
            //
            // Note that `fmt()` implementors *should* not return errors (see `std::fmt::Error`).
            // So it's fine to not differentiate from an `AllocError`.
            E::format_trait_error()
        })
    }

    pub(crate) fn into_bytes(self) -> Box<[u8], &'bump Bump<'parent, C, A>> {
        self.vec.into_boxed_slice()
    }

    pub(crate) fn into_str(self) -> Box<str, &'bump Bump<'parent, C, A>> {
        let bytes = self.into_bytes();
        unsafe { box_from_utf8_unchecked(bytes) }
    }

    pub(crate) fn into_cstr(mut self) -> Result<IntoRef<CStr, &'bump Bump<'parent, C, A>>, E> {
        if let Some(nul) = self.vec.iter().position(|&c| c == b'\0') {
            self.vec.truncate(nul + 1);
        } else {
            self.push_str("\0")?;
        }

        let (bytes_with_nul, alloc) = Box::into_raw_with_allocator(self.into_bytes());
        let ptr = unsafe { CStr::from_bytes_with_nul_unchecked(&*bytes_with_nul) };
        Ok(unsafe { IntoRef::new(ptr, alloc) })
    }
}

impl<const C: BumpConfig, A: Allocator, E: ErrorMode> fmt::Write for MutBumpString<'_, '_, C, A, E> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.push_str(s).ok().ok_or(fmt::Error)
    }
}
