/// A replacement for [`vec!`] that accepts an optional allocator parameter.
///
/// # Panics
/// If used without `try`, panics on allocation failure.
///
/// # Errors
/// If used with `try`, errors on allocation failure.
///
/// # Examples
///
/// - Create an empty [`Vec`]:
/// ```
/// use bump_scope::{Bump, extra::vec};
///
/// let bump: Bump = Bump::new();
/// let vec: Vec<i32, _> = vec![in &bump];
/// assert!(vec.is_empty());
/// ```
///
/// - Create a [`Vec`] containing a given list of elements:
///
/// ```
/// use bump_scope::{Bump, extra::vec};
///
/// let bump: Bump = Bump::new();
/// let vec = vec![in &bump; 1, 2, 3];
/// assert_eq!(vec[0], 1);
/// assert_eq!(vec[1], 2);
/// assert_eq!(vec[2], 3);
/// ```
///
/// - Create a [`Vec`] from a given element and size:
///
/// ```
/// use bump_scope::{Bump, extra::vec};
///
/// let bump: Bump = Bump::new();
/// let vec = vec![in &bump; 1; 3];
/// assert_eq!(vec, [1, 1, 1]);
/// ```
///
/// [`vec!`]: alloc::vec!
/// [`Vec`]: alloc::vec::Vec
#[doc(hidden)]
#[macro_export]
macro_rules! __vec {
    [in $bump:expr] => {
        $crate::private::alloc::vec::Vec::new_in($bump)
    };
    [in $bump:expr; $($values:expr),* $(,)?] => {
        $crate::__vec_panicking![in $bump; $($values),*]
    };
    [in $bump:expr; $value:expr; $count:expr] => {
        $crate::__vec_panicking![in $bump; $value; $count]
    };
    [try in $bump:expr] => {
        Ok::<_, $crate::private::core::alloc::AllocError>($crate::private::alloc::vec::Vec::new_in($bump))
    };
    [try in $bump:expr; $($values:expr),* $(,)?] => {
        $crate::private::box_try_new_in([$($values),*], $bump).map(|b| <[_]>::into_vec(b))
    };
    [try in $bump:expr; $value:expr; $count:expr] => {
        $crate::private::vec_try_from_elem_in($value, $count, $bump)
    };
    [$($tt:tt)*] => {
        $crate::private::alloc::vec![$($tt)*]
    };
}

#[doc(hidden)]
#[macro_export]
#[cfg(feature = "panic-on-alloc")]
macro_rules! __vec_panicking {
    [in $bump:expr; $($values:expr),* $(,)?] => {
        <[_]>::into_vec($crate::private::alloc::boxed::Box::new_in([$($values),*], $bump))
    };
    [in $bump:expr; $value:expr; $count:expr] => {
        $crate::private::vec_from_elem_in($value, $count, $bump)
    };
}

#[doc(hidden)]
#[macro_export]
#[cfg(not(feature = "panic-on-alloc"))]
macro_rules! __vec_panicking {
    [in $bump:expr; $($values:expr),* $(,)?] => {
        compile_error!("`bump_scope::extra::vec![in $bump; ...]` requires the \"panic-on-alloc\" feature")
    };
    [in $bump:expr; $value:expr; $count:expr] => {
        compile_error!("`bump_scope::extra::vec![in $bump; ...]` requires the \"panic-on-alloc\" feature")
    };
}
