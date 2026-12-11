use core::alloc::{AllocError, Layout};

/// This is just `Result::into_ok` but with a name to match our use case.
#[inline(always)]
#[cfg(feature = "panic-on-alloc")]
pub(crate) fn panic_on_alloc<T>(result: Result<T, !>) -> T {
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
/// # extern crate alloc;
/// use alloc::alloc::{Global, Layout};
///
/// use bump_scope_core::{
///     BumpAllocator,
///     config::{BumpConfig, BumpConfigBuilder, DEFAULT_BUMP_CONFIG},
/// };
///
/// type Bump = bump_scope_core::Bump;
///
/// let bump = Bump::const_new_in(Global);
/// let layout = Layout::new::<u8>();
///
/// let ptr = match bump.raw_alloc::<!>(layout) {
///     Ok(ok) => ok,
/// };
///
/// // in rust version 1.101.0 you'll be able to write `into_ok`
/// #[cfg(feature = "nightly")]
/// let ptr = bump.raw_alloc::<!>(layout).into_ok();
/// ```
#[expect(private_bounds)]
pub trait ErrorMode: Sealed {}
impl ErrorMode for AllocError {}
impl ErrorMode for ! {}

pub(crate) trait Sealed {
    fn capacity_overflow() -> Self;
    fn allocation(layout: Layout) -> Self;
    fn claimed() -> Self;
}

impl Sealed for AllocError {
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
}

impl Sealed for ! {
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
}

pub(crate) mod panic {
    use core::alloc::Layout;

    #[cold]
    #[cfg_attr(not(panic = "immediate-abort"), inline(never))]
    pub(crate) fn capacity_overflow() -> ! {
        panic!("capacity overflow");
    }

    #[cold]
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
}
