/// We are copying the documentation for the trait methods to the type methods.
///
/// When running doctests, we don't want the same test to be run multiple times so we
/// don't add any documentation for the type methods for doctest.
#[cfg(any(doctest, rust_analyzer))]
pub(crate) mod no_doctest {
    macro_rules! no_doc {
        ($item:item) => {
            /// DOCUMENTATION INTENTIONALLY MISSING
            $item
        };
    }
    macro_rules! no_doc_em {
        ($error_mode:ident $item:item) => {
            /// DOCUMENTATION INTENTIONALLY MISSING
            $item
        };
    }

    pub(crate) use no_doc as doc_allocated;
    pub(crate) use no_doc as doc_chunks;
    pub(crate) use no_doc as doc_is_claimed;
    pub(crate) use no_doc as doc_allocator;
    pub(crate) use no_doc as doc_checkpoint;
    pub(crate) use no_doc as doc_reset_to;
    pub(crate) use no_doc as doc_claim;
    pub(crate) use no_doc_em as doc_begin_scope;
    pub(crate) use no_doc_em as doc_mut_begin_scope;
    pub(crate) use no_doc_em as doc_scope_by_value;
    pub(crate) use no_doc_em as doc_reserve;
    pub(crate) use no_doc_em as doc_reserve_layout;
    pub(crate) use no_doc_em as doc_reserve_chunk;
    pub(crate) use no_doc_em as doc_alloc;
    pub(crate) use no_doc_em as doc_alloc_clone;
    pub(crate) use no_doc_em as doc_alloc_cstr;
    pub(crate) use no_doc_em as doc_alloc_cstr_fmt;
    pub(crate) use no_doc_em as doc_alloc_cstr_from_str;
    pub(crate) use no_doc_em as doc_alloc_default;
    pub(crate) use no_doc_em as doc_alloc_fmt;
    pub(crate) use no_doc_em as doc_alloc_iter;
    pub(crate) use no_doc_em as doc_alloc_iter_exact;
    pub(crate) use no_doc_em as doc_alloc_slice_clone;
    pub(crate) use no_doc_em as doc_alloc_slice_copy;
    pub(crate) use no_doc_em as doc_alloc_slice_fill;
    pub(crate) use no_doc_em as doc_alloc_slice_fill_with;
    pub(crate) use no_doc_em as doc_alloc_slice_move;
    pub(crate) use no_doc_em as doc_alloc_str;
    pub(crate) use no_doc_em as doc_alloc_try_with;
    pub(crate) use no_doc_em as doc_alloc_uninit;
    pub(crate) use no_doc_em as doc_alloc_uninit_slice;
    pub(crate) use no_doc_em as doc_alloc_uninit_slice_for;
    pub(crate) use no_doc_em as doc_alloc_with;
    pub(crate) use no_doc_em as doc_greedy_alloc_cstr_fmt;
    pub(crate) use no_doc_em as doc_greedy_alloc_fmt;
    pub(crate) use no_doc_em as doc_greedy_alloc_iter;
    pub(crate) use no_doc_em as doc_greedy_alloc_try_with;
}

#[cfg(not(any(doctest, rust_analyzer)))]
pub(crate) mod no_doctest {
    pub(crate) use super::*;
}

macro_rules! doc_new {
    ($item:item) => {
        /// Constructs a new `Bump`.
        ///
        /// This function is `const` only when the "nightly" feature is enabled.
        ///
        /// # Examples
        ///
        /// ```
        /// use bump_scope::Bump;
        ///
        /// let bump: Bump = Bump::new();
        /// # _ = bump;
        /// ```
        $item
    };
}

#[cfg(feature = "std")]
macro_rules! doc_per_thread_bump_new {
    ($item:item) => {
        /// Constructs a new `PerThreadBump`.
        ///
        /// This function is `const` only when the "nightly" feature is enabled.
        ///
        /// # Examples
        ///
        /// ```
        /// use bump_scope::PerThreadBump;
        ///
        /// let bumps: PerThreadBump = PerThreadBump::new();
        /// # _ = bumps;
        /// ```
        $item
    };
}

macro_rules! doc_begin_scope {
    ($error_mode:ident $item:item) => {
        /// Creates a new child scope.
        ///
        #[doc = $error_mode!()]
        ///
        /// # Examples
        /// ```
        /// use bump_scope::Bump;
        ///
        /// let bump: Bump = Bump::new();
        ///
        /// {
        ///     let bump = bump.begin_scope();
        ///     bump.alloc_str("Hello, world!").into_ref();
        ///     assert_eq!(bump.allocated(), 13);
        /// }
        ///
        /// assert_eq!(bump.allocated(), 0);
        /// ```
        $item
    };
}

macro_rules! doc_allocated {
    ($item:item) => {
        /// Returns the amount of allocated bytes.
        /// This includes padding and wasted space due to reallocations.
        ///
        /// Equivalent to <code>.[chunks]\().[allocated]\()</code>.
        ///
        /// [chunks]: crate::Bump::chunks
        /// [allocated]: crate::chunks::Chunks::allocated
        $item
    };
}

macro_rules! doc_chunks {
    ($item:item) => {
        /// Returns a type which provides statistics about the memory usage of the bump allocator.
        $item
    };
}

macro_rules! doc_is_claimed {
    ($item:item) => {
        /// TODO
        #[must_use]
        $item
    };
}

macro_rules! doc_allocator {
    ($item:item) => {
        /// Returns a reference to the base allocator.
        $item
    };
}

macro_rules! doc_reserve {
    ($error_mode:ident $item:item) => {
        /// Reserves capacity for at least `additional` more bytes to be bump allocated.
        /// After calling `reserve`, <code>self.[chunks][]().[remaining][]()</code> will be greater than or equal to
        /// `additional`. Does nothing if the capacity is already sufficient.
        ///
        /// Note that these bytes are not necessarily in one contiguous region but
        /// might be spread across multiple chunks.
        ///
        #[doc = $error_mode!()]
        ///
        /// # Examples
        /// ```
        /// use bump_scope::Bump;
        ///
        /// let bump: Bump = Bump::new();
        /// assert!(bump.chunks().capacity() < 4096);
        ///
        /// bump.reserve(4096);
        /// assert!(bump.chunks().capacity() >= 4096);
        /// ```
        ///
        /// [chunks]: crate::Bump::chunks
        /// [remaining]: crate::chunks::Chunks::remaining
        $item
    };
}

macro_rules! doc_reserve_layout {
    ($error_mode:ident $item:item) => {
        /// Reserves capacity for an object of `layout` to be bump allocated.
        /// After a successful `reserve_layout`, an allocation with the same layout is guaranteed to succeed.
        ///
        #[doc = $error_mode!()]
        ///
        /// # Examples
        /// ```
        /// # extern crate alloc;
        /// use core::alloc::{Allocator, Layout};
        /// use bump_scope::Bump;
        ///
        /// # #[expect(dead_code)]
        /// #[repr(align(4096))]
        /// struct Big([u8; 4096]);
        ///
        /// let bump: Bump = Bump::new();
        ///
        /// bump.reserve_layout(Layout::new::<Big>());
        /// assert_eq!(bump.chunks().count(), 1);
        ///
        /// bump.allocate(Layout::new::<Big>()).unwrap();
        /// assert_eq!(bump.chunks().count(), 1);
        /// ```
        $item
    };
}

macro_rules! doc_reserve_chunk {
    ($error_mode:ident $item:item) => {
        /// Reserves a chunk of at least the given size.
        ///
        /// The final chunk layout size may be larger due to rounding upwards and due to a minimum required size.
        ///
        #[doc = $error_mode!()]
        ///
        /// # Examples
        /// ```
        /// use bump_scope::Bump;
        ///
        /// let bump: Bump = Bump::new();
        ///
        /// // `Bump` with a 1 Mebibyte sized chunk
        /// bump.reserve_chunk(1024 * 1024);
        ///
        /// assert_eq!(bump.chunks().count(), 1);
        /// assert_eq!(bump.chunks().size(), 1024 * 1024);
        /// ```
        $item
    };
}

macro_rules! doc_checkpoint {
    ($item:item) => {
        /// Creates a checkpoint of the current bump position.
        ///
        /// The bump position can be reset to this checkpoint with [`reset_to`].
        ///
        /// [`reset_to`]: crate::Bump::reset_to
        $item
    };
}

macro_rules! doc_reset_to {
    ($item:item) => {
        /// Resets the bump position to a previously created checkpoint.
        ///
        /// The memory that has been allocated since then will be reused by future allocations.
        ///
        /// # Safety
        ///
        /// - This method invalidates all memory blocks allocated since creation of this checkpoint.
        /// - The provided checkpoint must have been created by this bump allocator.
        /// - The bump allocator must not have been [`reset`] since creation of this checkpoint.
        ///
        /// [`reset`]: crate::Bump::reset
        ///
        /// # Panics
        /// With `debug_assertions` on, this panics when the checkpoint does not belong to this bump allocator.
        ///
        /// # Examples
        /// ```
        /// use bump_scope::Bump;
        ///
        /// let bump: Bump = Bump::new();
        ///
        /// let checkpoint = bump.checkpoint();
        ///
        /// {
        ///     let hello = bump.alloc_str("hello");
        ///     assert_eq!(bump.allocated(), 5);
        ///     # _ = hello;
        /// }
        ///
        /// unsafe { bump.reset_to(checkpoint); }
        /// assert_eq!(bump.allocated(), 0);
        /// ```
        #[doc(alias = "rollback", alias = "rewind")]
        $item
    };
}

macro_rules! doc_alloc {
    ($error_mode:ident $item:item) => {
        /// Allocate an object.
        ///
        #[doc = $error_mode!()]
        ///
        /// # Examples
        /// ```
        /// use bump_scope::Bump;
        ///
        /// let bump: Bump = Bump::new();
        ///
        /// let allocated = bump.alloc(123).into_boxu();
        /// assert_eq!(*allocated, 123);
        /// ```
        $item
    };
}

macro_rules! doc_alloc_with {
    ($error_mode:ident $item:item) => {
        /// Allocates space for an object, then calls `f` to produce the
        /// value to be put in that place.
        ///
        /// In some cases this could be more performant than `alloc(f())` because it
        /// permits the compiler to directly place `T` in the allocated memory instead of
        /// constructing it on the stack and copying it over.
        ///
        #[doc = $error_mode!()]
        ///
        /// # Examples
        /// ```
        /// use bump_scope::Bump;
        ///
        /// let bump: Bump = Bump::new();
        ///
        /// let allocated = bump.alloc_with(|| 123).into_boxu();
        /// assert_eq!(*allocated, 123);
        /// ```
        $item
    };
}

macro_rules! doc_alloc_default {
    ($error_mode:ident $item:item) => {
        /// Allocate an object with its default value.
        ///
        /// This is equivalent to <code>[alloc_with](Bump::alloc_with)(T::default)</code>.
        ///
        #[doc = $error_mode!()]
        ///
        /// # Examples
        /// ```
        /// use bump_scope::Bump;
        ///
        /// let bump: Bump = Bump::new();
        ///
        /// let allocated = bump.alloc_default::<i32>().into_boxu();
        /// assert_eq!(*allocated, 0);
        /// ```
        $item
    };
}

macro_rules! doc_alloc_clone {
    ($error_mode:ident $item:item) => {
        /// Allocate an object by cloning it.
        ///
        /// Unlike `alloc(value.clone())` this method also works for dynamically-sized types.
        ///
        #[doc = $error_mode!()]
        ///
        /// # Examples
        ///
        /// Allocate a `slice`, `str`, `CStr`, `Path`:
        #[cfg_attr(feature = "nightly", doc = "```")]
        #[cfg_attr(not(feature = "nightly"), doc = "```ignore")]
        /// #![feature(clone_to_uninit)]
        ///
        /// use std::path::Path;
        /// use bump_scope::Bump;
        ///
        /// let bump: Bump = Bump::new();
        ///
        /// let cloned = bump.alloc_clone(&[1, 2, 3]).into_boxu();
        /// assert_eq!(&*cloned, &[1, 2, 3]);
        ///
        /// let cloned = bump.alloc_clone("foo").into_boxu();
        /// assert_eq!(&*cloned, "foo");
        ///
        /// let cloned = bump.alloc_clone(c"foo").into_boxu();
        /// assert_eq!(&*cloned, c"foo");
        ///
        /// let cloned = bump.alloc_clone(Path::new("foo")).into_boxu();
        /// assert_eq!(&*cloned, Path::new("foo"));
        /// ```
        ///
        /// Allocate a trait object:
        #[cfg_attr(feature = "nightly", doc = "```")]
        #[cfg_attr(not(feature = "nightly"), doc = "```ignore")]
        /// #![feature(clone_to_uninit)]
        ///
        /// use core::clone::CloneToUninit;
        /// use bump_scope::Bump;
        ///
        /// trait FnClone: Fn() -> String + CloneToUninit {}
        /// impl<T: ?Sized + Fn() -> String + CloneToUninit> FnClone for T {}
        ///
        /// // the closure references a local variable
        /// let reference = &String::from("Hello,");
        ///
        /// // and owns a string that it will have to clone
        /// let value = String::from("world!");
        ///
        /// let closure = move || format!("{reference} {value}");
        /// let object: &dyn FnClone = &closure;
        ///
        /// assert_eq!(object(), "Hello, world!");
        ///
        /// let bump: Bump = Bump::new();
        /// let object_clone = bump.alloc_clone(object).into_boxu();
        ///
        /// assert_eq!(object_clone(), "Hello, world!");
        /// ```
        $item
    };
}

macro_rules! doc_alloc_uninit {
    ($error_mode:ident $item:item) => {
        /// Allocate an uninitialized object.
        ///
        /// You can safely initialize the object with [`box_init`],
        /// `box_zero_init` <sup>[\[1\]](crate::zerocopy_08::box_zero_init) [\[2\]](crate::bytemuck::box_zero_init)</sup>
        /// or unsafely with [`assume_init`].
        ///
        #[doc = $error_mode!()]
        ///
        /// # Examples
        /// Safely:
        /// ```
        /// use bump_scope::{Bump, extra};
        ///
        /// let bump: Bump = Bump::new();
        ///
        /// let uninit = bump.alloc_uninit().into_boxu();
        /// let five = extra::box_init(uninit, 5);
        ///
        /// assert_eq!(*five, 5)
        /// ```
        ///
        /// Unsafely:
        /// ```
        /// use bump_scope::Bump;
        ///
        /// let bump: Bump = Bump::new();
        ///
        /// let mut uninit = bump.alloc_uninit().into_boxu();
        ///
        /// let five = unsafe {
        ///     uninit.write(5);
        ///     uninit.assume_init()
        /// };
        ///
        /// assert_eq!(*five, 5)
        /// ```
        ///
        /// [`assume_init`]: alloc::boxed::Box::assume_init
        /// [`box_init`]: crate::extra::box_init
        $item
    };
}

macro_rules! doc_alloc_slice_move {
    ($error_mode:ident $item:item) => {
        /// Allocate a slice and fill it by moving elements from an existing slice.
        ///
        #[doc = $error_mode!()]
        ///
        /// # Examples
        /// ```
        /// use bump_scope::Bump;
        ///
        /// let bump: Bump = Bump::new();
        ///
        /// // by value
        /// let a = bump.alloc_slice_move([1, 2]).into_boxu();
        /// let b = bump.alloc_slice_move(vec![3, 4]).into_boxu();
        /// let c = bump.alloc_slice_move(bump.alloc_iter(5..=6).into_boxu()).into_boxu();
        ///
        /// // by mutable reference
        /// let mut other = vec![7, 8];
        /// let d = bump.alloc_slice_move(&mut other).into_boxu();
        /// assert!(other.is_empty());
        ///
        /// assert_eq!(&*a, [1, 2]);
        /// assert_eq!(&*b, [3, 4]);
        /// assert_eq!(&*c, [5, 6]);
        /// assert_eq!(&*d, [7, 8]);
        /// ```
        $item
    };
}

macro_rules! doc_alloc_slice_copy {
    ($error_mode:ident $item:item) => {
        /// Allocate a slice and fill it by `Copy`ing elements from an existing slice.
        ///
        #[doc = $error_mode!()]
        ///
        /// # Examples
        /// ```
        /// use bump_scope::Bump;
        ///
        /// let bump: Bump = Bump::new();
        ///
        /// let allocated = bump.alloc_slice_copy(&[1, 2, 3]).into_boxu();
        /// assert_eq!(&*allocated, [1, 2, 3]);
        /// ```
        $item
    };
}

macro_rules! doc_alloc_slice_clone {
    ($error_mode:ident $item:item) => {
        /// Allocate a slice and fill it by `Clone`ing elements from an existing slice.
        ///
        #[doc = $error_mode!()]
        ///
        /// # Examples
        /// ```
        /// use bump_scope::Bump;
        ///
        /// let bump: Bump = Bump::new();
        ///
        /// let allocated = bump.alloc_slice_clone(&[String::from("a"), String::from("b")]).into_boxu();
        /// assert_eq!(&*allocated, [String::from("a"), String::from("b")]);
        /// ```
        $item
    };
}

macro_rules! doc_alloc_slice_fill {
    ($error_mode:ident $item:item) => {
        /// Allocate a slice and fill it with elements by cloning `value`.
        ///
        #[doc = $error_mode!()]
        ///
        /// # Examples
        /// ```
        /// use bump_scope::Bump;
        ///
        /// let bump: Bump = Bump::new();
        ///
        /// let allocated = bump.alloc_slice_fill(3, "ho").into_boxu();
        /// assert_eq!(&*allocated, ["ho", "ho", "ho"]);
        /// ```
        $item
    };
}

macro_rules! doc_alloc_slice_fill_with {
    ($error_mode:ident $item:item) => {
        /// Allocates a slice by fill it with elements returned by calling a closure repeatedly.
        ///
        /// This method uses a closure to create new values. If you'd rather
        /// [`Clone`] a given value, use [`alloc_slice_fill`]. If you want to use the [`Default`]
        /// trait to generate values, you can pass [`Default::default`] as the
        /// argument.
        ///
        #[doc = $error_mode!()]
        ///
        /// # Examples
        /// ```
        /// use bump_scope::Bump;
        ///
        /// let bump: Bump = Bump::new();
        ///
        /// let allocated = bump.alloc_slice_fill_with::<i32>(3, Default::default).into_boxu();
        /// assert_eq!(&*allocated, [0, 0, 0]);
        /// ```
        ///
        /// [`alloc_slice_fill`]: Bump::alloc_slice_fill
        $item
    };
}

macro_rules! doc_alloc_uninit_slice {
    ($error_mode:ident $item:item) => {
        /// Allocate an uninitialized object slice.
        ///
        /// You can safely initialize the object with
        /// [`boxed_slice_init_fill`],
        /// [`boxed_slice_init_fill_with`],
        /// [`boxed_slice_init_clone`],
        /// `box_zero_init_slice` <sup>[\[1\]](crate::zerocopy_08::box_zero_init_slice) [\[2\]](crate::bytemuck::box_zero_init_slice)</sup>
        /// or unsafely with [`assume_init`].
        ///
        #[doc = $error_mode!()]
        ///
        /// # Examples
        /// Safely:
        /// ```
        /// use bump_scope::{Bump, extra::boxed_slice_init_copy};
        ///
        /// let bump: Bump = Bump::new();
        ///
        /// let uninit = bump.alloc_uninit_slice(3).into_boxu();
        /// let values = boxed_slice_init_copy(uninit, &[1, 2, 3]);
        ///
        /// assert_eq!(&*values, [1, 2, 3])
        /// ```
        ///
        /// Unsafely:
        /// ```
        /// use bump_scope::Bump;
        ///
        /// let bump: Bump = Bump::new();
        ///
        /// let mut uninit = bump.alloc_uninit_slice(3).into_boxu();
        ///
        /// let values = unsafe {
        ///     uninit[0].write(1);
        ///     uninit[1].write(2);
        ///     uninit[2].write(3);
        ///
        ///     uninit.assume_init()
        /// };
        ///
        /// assert_eq!(*values, [1, 2, 3]);
        /// ```
        ///
        /// [`assume_init`]: alloc::boxed::Box::assume_init
        /// [`boxed_slice_init_fill`]: crate::extra::boxed_slice_init_fill
        /// [`boxed_slice_init_fill_with`]: crate::extra::boxed_slice_init_fill_with
        /// [`boxed_slice_init_clone`]: crate::extra::boxed_slice_init_clone
        $item
    };
}

macro_rules! doc_alloc_uninit_slice_for {
    ($error_mode:ident $item:item) => {
        /// Allocate an uninitialized object slice.
        ///
        /// You can safely initialize the object with
        /// [`boxed_slice_init_fill`],
        /// [`boxed_slice_init_fill_with`],
        /// [`boxed_slice_init_clone`],
        /// `box_zero_init_slice` <sup>[\[1\]](crate::zerocopy_08::box_zero_init_slice) [\[2\]](crate::bytemuck::box_zero_init_slice)</sup>
        /// or unsafely with [`assume_init`].
        ///
        /// When the layouts of `T` and `U` are the same, this avoids checking for a valid `Layout` since the given slice can provide a valid one.
        /// Otherwise it falls back to [`alloc_uninit_slice`].
        ///
        #[doc = $error_mode!()]
        ///
        /// # Examples
        /// ```
        /// use bump_scope::Bump;
        /// let bump: Bump = Bump::new();
        ///
        /// let slice: &[u32] = &[1, 2, 3];
        /// let uninit_slice = bump.alloc_uninit_slice_for::<char, _>(slice).into_boxu();
        /// assert_eq!(uninit_slice.len(), 3);
        /// ```
        ///
        /// [`alloc_uninit_slice`]: crate::Bump::alloc_uninit_slice
        /// [`assume_init`]: alloc::boxed::Box::assume_init
        /// [`boxed_slice_init_fill`]: crate::extra::boxed_slice_init_fill
        /// [`boxed_slice_init_fill_with`]: crate::extra::boxed_slice_init_fill_with
        /// [`boxed_slice_init_clone`]: crate::extra::boxed_slice_init_clone
        $item
    };
}

macro_rules! doc_alloc_str {
    ($error_mode:ident $item:item) => {
        /// Allocate a `str`.
        ///
        #[doc = $error_mode!()]
        ///
        /// # Examples
        /// ```
        /// use bump_scope::Bump;
        ///
        /// let bump: Bump = Bump::new();
        ///
        /// let allocated = bump.alloc_str("Hello, world!").into_ref();
        /// assert_eq!(allocated, "Hello, world!");
        /// ```
        $item
    };
}

macro_rules! doc_alloc_fmt {
    ($error_mode:ident $item:item) => {
        /// Allocate a `str` from format arguments.
        ///
        /// # Config
        /// When shrinking is turned off using [`shrinks(false)`][shrinks] then this may allocate
        /// more space than necessary.
        ///
        /// [shrinks]: crate::config::BumpConfigBuilder::shrinks
        ///
        #[doc = $error_mode!()]
        ///
        /// # Panics
        /// This technically panics if the `fmt()` implementation returned an Error,
        /// but since [`fmt()` implementors should only error when writing to the stream fails](core::fmt::Error),
        /// that should be equivalent to an allocation failure.
        ///
        /// # Examples
        /// ```
        /// use bump_scope::Bump;
        ///
        /// let bump: Bump = Bump::new();
        ///
        /// let one = 1;
        /// let two = 2;
        /// let string = bump.alloc_fmt(format_args!("{one} + {two} = {}", one + two)).into_ref();
        ///
        /// assert_eq!(string, "1 + 2 = 3");
        /// ```
        $item
    };
}

macro_rules! doc_alloc_cstr {
    ($error_mode:ident $item:item) => {
        /// Allocate a `CStr`.
        ///
        #[doc = $error_mode!()]
        ///
        /// # Examples
        /// ```
        /// use bump_scope::Bump;
        ///
        /// let bump: Bump = Bump::new();
        ///
        /// let allocated = bump.alloc_cstr(c"Hello, world!").into_ref();
        /// assert_eq!(allocated, c"Hello, world!");
        /// ```
        $item
    };
}

macro_rules! doc_alloc_cstr_from_str {
    ($error_mode:ident $item:item) => {
        /// Allocate a `CStr` from a `str`.
        ///
        /// If `src` contains a `'\0'` then the `CStr` will stop at the first `'\0'`.
        ///
        #[doc = $error_mode!()]
        ///
        /// # Examples
        /// ```
        /// use bump_scope::Bump;
        ///
        /// let bump: Bump = Bump::new();
        ///
        /// let allocated = bump.alloc_cstr_from_str("Hello, world!").into_ref();
        /// assert_eq!(allocated, c"Hello, world!");
        ///
        /// let allocated = bump.alloc_cstr_from_str("abc\0def").into_ref();
        /// assert_eq!(allocated, c"abc");
        /// ```
        $item
    };
}

macro_rules! doc_alloc_cstr_fmt {
    ($error_mode:ident $item:item) => {
        /// Allocate a `CStr` from format arguments.
        ///
        /// If the string contains a `'\0'` then the `CStr` will stop at the first `'\0'`.
        ///
        /// # Config
        /// When shrinking is turned off using [`shrinks(false)`][shrinks] then this may allocate
        /// more space than necessary.
        ///
        /// [shrinks]: crate::config::BumpConfigBuilder::shrinks
        ///
        #[doc = $error_mode!()]
        ///
        /// # Panics
        /// This technically panics if the `fmt()` implementation returned an Error,
        /// but since [`fmt()` implementors should only error when writing to the stream fails](core::fmt::Error),
        /// that should be equivalent to an allocation failure.
        ///
        /// # Examples
        /// ```
        /// use bump_scope::Bump;
        ///
        /// let bump: Bump = Bump::new();
        ///
        /// let one = 1;
        /// let two = 2;
        /// let string = bump.alloc_cstr_fmt(format_args!("{one} + {two} = {}", one + two)).into_ref();
        /// assert_eq!(string, c"1 + 2 = 3");
        ///
        /// let one = bump.alloc_cstr_fmt(format_args!("{one}\0{two}")).into_ref();
        /// assert_eq!(one, c"1");
        /// ```
        $item
    };
}

macro_rules! doc_alloc_iter {
    ($error_mode:ident $item:item) => {
        /// Allocate elements of an iterator into a slice.
        ///
        /// # Config
        /// When shrinking is turned off using [`shrinks(false)`][shrinks] then this may allocate
        /// more space than necessary.
        ///
        /// [shrinks]: crate::config::BumpConfigBuilder::shrinks
        ///
        #[doc = $error_mode!()]
        ///
        /// # Examples
        /// ```
        /// use bump_scope::Bump;
        ///
        /// let bump: Bump = Bump::new();
        ///
        /// let slice = bump.alloc_iter([1, 2, 3]).into_boxu();
        /// assert_eq!(&*slice, [1, 2, 3]);
        /// ```
        $item
    };
}

macro_rules! doc_alloc_iter_exact {
    ($error_mode:ident $item:item) => {
        /// Allocate elements of an `ExactSizeIterator` into a slice.
        ///
        #[doc = $error_mode!()]
        ///
        /// # Examples
        /// ```
        /// use bump_scope::Bump;
        ///
        /// let bump: Bump = Bump::new();
        ///
        /// let slice = bump.alloc_iter_exact([1, 2, 3]).into_boxu();
        /// assert_eq!(&*slice, [1, 2, 3]);
        /// ```
        $item
    };
}

macro_rules! doc_alloc_try_with {
    ($error_mode:ident $item:item) => {
        /// Allocates the result of `f` in the bump allocator, then moves `E` out of it and deallocates the space it took up.
        ///
        /// This can be more performant than allocating `T` after the fact, as `Result<T, E>` may be constructed in the bump allocators memory instead of on the stack and then copied over.
        ///
        #[doc = $error_mode!()]
        ///
        /// # Errors
        /// Errors if the closure errors.
        ///
        /// # Examples
        /// ```
        /// use bump_scope::Bump;
        ///
        /// let bump: Bump = Bump::new();
        ///
        /// let result = bump.alloc_try_with(|| -> Result<i32, i32> { Ok(123) });
        /// assert_eq!(bump.allocated(), size_of::<Result<i32, i32>>());
        /// assert_eq!(*result.unwrap().into_boxu(), 123);
        /// ```
        /// ```
        /// use bump_scope::Bump;
        ///
        /// let bump: Bump = Bump::new();
        ///
        /// let result = bump.alloc_try_with(|| -> Result<i32, i32> { Err(123) });
        /// assert_eq!(bump.allocated(), 0);
        /// assert_eq!(result.unwrap_err(), 123);
        /// ```
        $item
    };
}

macro_rules! doc_greedy_alloc_iter {
    ($error_mode:ident $item:item) => {
        /// Allocate elements of an iterator into a slice.
        ///
        /// This function is designed as a performance improvement over [`alloc_iter`].
        /// By taking `self` as `&mut`, it can use the entire remaining chunk space as the capacity
        /// for the temporary vector used for the allocation. As a result, that vector rarely needs to grow.
        ///
        /// However during this call the bump allocator is *claimed*, meaning no other
        /// allocations will succeed.
        ///
        #[doc = $error_mode!()]
        ///
        /// # Examples
        /// ```
        /// use bump_scope::Bump;
        ///
        /// let mut bump: Bump = Bump::new();
        ///
        /// let slice = bump.greedy_alloc_iter([1, 2, 3]).into_ref();
        /// assert_eq!(slice, [1, 2, 3]);
        /// ```
        ///
        /// [`alloc_iter`]: Bump::alloc_iter
        $item
    };
}

macro_rules! doc_greedy_alloc_fmt {
    ($error_mode:ident $item:item) => {
        /// Allocate a `str` from format arguments.
        ///
        /// This function is designed as a performance improvement over [`alloc_fmt`].
        /// By taking `self` as `&mut`, it can use the entire remaining chunk space as the capacity
        /// for the temporary string buffer used for the allocation. As a result, that buffer rarely needs to grow.
        ///
        /// However during this call the bump allocator is *claimed*, meaning no other
        /// allocations will succeed.
        ///
        #[doc = $error_mode!()]
        ///
        /// # Panics
        /// This technically panics if the `fmt()` implementation returned an Error,
        /// but since [`fmt()` implementors should only error when writing to the stream fails](core::fmt::Error),
        /// that should be equivalent to an allocation failure.
        ///
        /// # Examples
        /// ```
        /// use bump_scope::Bump;
        ///
        /// let mut bump: Bump = Bump::new();
        ///
        /// let one = 1;
        /// let two = 2;
        /// let string = bump.greedy_alloc_fmt(format_args!("{one} + {two} = {}", one + two)).into_ref();
        ///
        /// assert_eq!(string, "1 + 2 = 3");
        /// ```
        ///
        /// [`alloc_fmt`]: Bump::alloc_fmt
        $item
    };
}

macro_rules! doc_greedy_alloc_cstr_fmt {
    ($error_mode:ident $item:item) => {
        /// Allocate a `CStr` from format arguments.
        ///
        /// If the string contains a `'\0'` then the `CStr` will stop at the first `'\0'`.
        ///
        /// This function is designed as a performance improvement over [`alloc_cstr_fmt`].
        /// By taking `self` as `&mut`, it can use the entire remaining chunk space as the capacity
        /// for the temporary string buffer used for the allocation. As a result, that buffer rarely needs to grow.
        ///
        /// However during this call the bump allocator is *claimed*, meaning no other
        /// allocations will succeed.
        ///
        #[doc = $error_mode!()]
        ///
        /// # Panics
        /// This technically panics if the `fmt()` implementation returned an Error,
        /// but since [`fmt()` implementors should only error when writing to the stream fails](core::fmt::Error),
        /// that should be equivalent to an allocation failure.
        ///
        /// # Examples
        /// ```
        /// use bump_scope::Bump;
        ///
        /// let mut bump: Bump = Bump::new();
        ///
        /// let one = 1;
        /// let two = 2;
        /// let string = bump.greedy_alloc_cstr_fmt(format_args!("{one} + {two} = {}", one + two)).into_ref();
        /// assert_eq!(string, c"1 + 2 = 3");
        ///
        /// let one = bump.greedy_alloc_cstr_fmt(format_args!("{one}\0{two}")).into_ref();
        /// assert_eq!(one, c"1");
        /// ```
        ///
        /// [`alloc_cstr_fmt`]: Bump::alloc_cstr_fmt
        $item
    };
}

pub(crate) use doc_alloc;
pub(crate) use doc_alloc_clone;
pub(crate) use doc_alloc_cstr;
pub(crate) use doc_alloc_cstr_fmt;
pub(crate) use doc_alloc_cstr_from_str;
pub(crate) use doc_alloc_default;
pub(crate) use doc_alloc_fmt;
pub(crate) use doc_alloc_iter;
pub(crate) use doc_alloc_iter_exact;
pub(crate) use doc_alloc_slice_clone;
pub(crate) use doc_alloc_slice_copy;
pub(crate) use doc_alloc_slice_fill;
pub(crate) use doc_alloc_slice_fill_with;
pub(crate) use doc_alloc_slice_move;
pub(crate) use doc_alloc_str;
pub(crate) use doc_alloc_try_with;
pub(crate) use doc_alloc_uninit;
pub(crate) use doc_alloc_uninit_slice;
pub(crate) use doc_alloc_uninit_slice_for;
pub(crate) use doc_alloc_with;
pub(crate) use doc_allocated;
pub(crate) use doc_allocator;
pub(crate) use doc_begin_scope;
pub(crate) use doc_checkpoint;
pub(crate) use doc_chunks;
pub(crate) use doc_greedy_alloc_cstr_fmt;
pub(crate) use doc_greedy_alloc_fmt;
pub(crate) use doc_greedy_alloc_iter;
pub(crate) use doc_is_claimed;
pub(crate) use doc_new;
pub(crate) use doc_reserve;
pub(crate) use doc_reserve_chunk;
pub(crate) use doc_reserve_layout;
pub(crate) use doc_reset_to;

#[cfg(feature = "std")]
pub(crate) use doc_per_thread_bump_new;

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
