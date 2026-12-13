use core::alloc::{AllocError, Layout};

#[cfg(feature = "alloc")]
use alloc::{alloc::Allocator, vec::Vec};

/// This is just `Result::into_ok` but with a name to match our use case.
#[inline(always)]
#[cfg(feature = "panic-on-alloc")]
pub(crate) fn panic_on_err<T>(result: Result<T, !>) -> T {
    match result {
        Ok(ok) => ok,
    }
}

/// The error mode for allocations.
///
/// This is either [`AllocError`] or [`!`](prim@never). When choosing `!`,
/// the allocation method will panic on allocation failure instead of returning an error.
///
/// # Examples
///
/// Infallible aka panicking allocation.
/// ```
/// use core::alloc::Layout;
///
/// type Bump = bump_scope::Bump;
///
/// let bump = Bump::const_new();
/// let layout = Layout::new::<u8>();
///
/// let ptr = match bump.raw_alloc::<!>(layout) {
///     Ok(ok) => ok,
/// };
/// # _ = ptr;
///
/// // in rust version 1.101.0 you'll be able to write `into_ok`
/// #[cfg(feature = "nightly")]
/// let ptr = bump.raw_alloc::<!>(layout).into_ok();
/// # _ = ptr;
/// ```
#[expect(private_bounds)]
pub trait ErrorMode: Sealed {}

impl ErrorMode for AllocError {}

#[cfg(feature = "panic-on-alloc")]
impl ErrorMode for ! {}

pub(crate) trait Sealed: Sized {
    #[cfg(feature = "alloc")]
    const FALLIBLE: bool;
    fn capacity_overflow() -> Self;
    fn allocation(layout: Layout) -> Self;
    fn claimed() -> Self;
    #[cfg(feature = "alloc")]
    fn format_trait_error() -> Self;
    #[cfg(feature = "alloc")]
    fn vec_reserve<T, A: Allocator>(vec: &mut Vec<T, A>, additional: usize) -> Result<(), Self>;
    #[cfg(feature = "alloc")]
    fn vec_reserve_if_fallible<T, A: Allocator>(vec: &mut Vec<T, A>, additional: usize) -> Result<(), Self>;
}

impl Sealed for AllocError {
    #[cfg(feature = "alloc")]
    const FALLIBLE: bool = true;

    #[inline(always)]
    fn capacity_overflow() -> Self {
        Self
    }

    #[inline(always)]
    fn allocation(_: Layout) -> Self {
        Self
    }

    #[inline(always)]
    fn claimed() -> Self {
        Self
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn format_trait_error() -> Self {
        Self
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn vec_reserve<T, A: Allocator>(vec: &mut Vec<T, A>, additional: usize) -> Result<(), Self> {
        vec.try_reserve(additional).map_err(|_| AllocError)
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn vec_reserve_if_fallible<T, A: Allocator>(vec: &mut Vec<T, A>, additional: usize) -> Result<(), Self> {
        vec.try_reserve(additional).map_err(|_| AllocError)
    }
}

#[cfg(feature = "panic-on-alloc")]
impl Sealed for ! {
    #[cfg(feature = "alloc")]
    const FALLIBLE: bool = false;

    #[inline(always)]
    fn capacity_overflow() -> Self {
        panic::capacity_overflow()
    }

    #[inline(always)]
    fn allocation(layout: Layout) -> Self {
        panic::allocation(layout)
    }

    #[inline(always)]
    fn claimed() -> Self {
        panic::claimed()
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn format_trait_error() -> Self {
        panic::format_trait_error()
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn vec_reserve<T, A: Allocator>(vec: &mut Vec<T, A>, additional: usize) -> Result<(), Self> {
        vec.reserve(additional);
        Ok(())
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    fn vec_reserve_if_fallible<T, A: Allocator>(vec: &mut Vec<T, A>, additional: usize) -> Result<(), Self> {
        _ = (vec, additional);
        Ok(())
    }
}

pub(crate) mod panic {
    #[cfg(feature = "panic-on-alloc")]
    use core::alloc::Layout;

    #[cold]
    #[doc(hidden)]
    #[cfg(feature = "panic-on-alloc")]
    #[cfg_attr(not(panic = "immediate-abort"), inline(never))]
    pub fn capacity_overflow() -> ! {
        panic!("capacity overflow");
    }

    #[cold]
    #[cfg(feature = "panic-on-alloc")]
    #[cfg_attr(not(panic = "immediate-abort"), inline(never))]
    pub(crate) fn allocation(layout: Layout) -> ! {
        cfg_select! {
            feature = "alloc" => alloc::alloc::handle_alloc_error(layout),
            _ => {
                _ = layout;
                panic!("allocation failed")
            }
        }
    }

    #[cold]
    #[cfg_attr(not(panic = "immediate-abort"), inline(never))]
    pub(crate) fn claimed() -> ! {
        panic!("bump allocator is claimed");
    }

    #[cold]
    #[cfg_attr(not(panic = "immediate-abort"), inline(never))]
    pub(crate) fn unallocated() -> ! {
        panic!("bump allocator has no chunks");
    }

    #[cold]
    #[doc(hidden)]
    #[cfg(feature = "alloc")]
    #[cfg(feature = "panic-on-alloc")]
    #[cfg_attr(not(panic = "immediate-abort"), inline(never))]
    pub const fn format_trait_error() -> ! {
        panic!("formatting trait implementation returned an error");
    }
}
