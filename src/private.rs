#[cfg(feature = "alloc")]
use core::{
    alloc::{AllocError, Allocator, Layout},
    ptr,
};

#[cfg(feature = "alloc")]
use alloc::{boxed::Box, vec::Vec};

pub extern crate core;

#[cfg(feature = "alloc")]
pub extern crate alloc;

#[cfg(feature = "panic-on-alloc")]
pub use crate::error_mode::panic::{capacity_overflow, format_trait_error};

#[cfg(feature = "alloc")]
pub fn box_try_new_in<T, A>(value: T, alloc: A) -> Result<Box<T, A>, AllocError>
where
    A: Allocator,
{
    let layout = Layout::new::<T>();

    let ptr: *mut T = if layout.size() == 0 {
        ptr::dangling_mut()
    } else {
        let slice = alloc.allocate(layout)?;
        slice.as_ptr().cast::<T>()
    };

    unsafe {
        ptr.write(value);
        Ok(Box::from_raw_in(ptr, alloc))
    }
}

#[cfg(feature = "alloc")]
#[cfg(feature = "panic-on-alloc")]
pub fn vec_repeat_in<T, A>(value: T, count: usize, alloc: A) -> Vec<T, A>
where
    T: Clone,
    A: Allocator,
{
    cfg_select! {
        feature = "nightly" => Vec::repeat_in(value, count, alloc),
        _ => {
            let mut vec = Vec::new_in(alloc);
            vec.reserve_exact(count);
            vec.extend(core::iter::repeat_n(value, count));
            vec
        }
    }
}

#[cfg(feature = "alloc")]
pub fn vec_try_repeat_in<T, A>(value: T, count: usize, alloc: A) -> Result<Vec<T, A>, AllocError>
where
    T: Clone,
    A: Allocator,
{
    let mut vec = Vec::new_in(alloc);
    vec.try_reserve_exact(count).map_err(|_| AllocError)?;
    vec.extend(core::iter::repeat_n(value, count));
    Ok(vec)
}
