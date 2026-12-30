use alloc::{alloc::Allocator, boxed::Box, fmt, vec::Vec};

use crate::{
    NoDrop, Unmanaged,
    extra::{box_leak, box_replace_allocator, vec_replace_allocator},
    traits::BumpAllocatorScope,
};

/// A `Box` without an allocator, alias for <code>Box<T, [Unmanaged]<'a>></code>.
#[cfg(feature = "alloc")]
pub type BoxU<'a, T> = Box<T, Unmanaged<'a>>;

/// A `Vec` without an allocator, alias for <code>Vec<T, [Unmanaged]<'a>></code>.
#[cfg(feature = "alloc")]
pub type VecU<'a, T> = Vec<T, Unmanaged<'a>>;

/// A bump allocation, returned from one of the `*_alloc_*` methods of [`Bump`].
///
/// This type is meant to be immediately turned into
/// the desired output type using one of its `.into_*()` methods.
///
/// # Examples
/// ```
/// use bump_scope::{Bump, BoxU};
///
/// let bump: Bump = Bump::new();
///
/// let as_ref: &i32 = bump.alloc(123).into_ref();
/// let as_mut: &mut i32 = bump.alloc(123).into_mut();
/// let as_box: Box<i32, &Bump> = bump.alloc(123).into_box();
/// let as_boxu: BoxU<i32> = bump.alloc(123).into_boxu();
/// # _ = as_ref;
/// # _ = as_mut;
/// # _ = as_box;
/// # _ = as_boxu;
/// ```
///
/// [`Bump`]: crate::Bump
#[must_use]
#[repr(transparent)]
pub struct BumpAllocation<T: ?Sized, A: Allocator>(pub(crate) Box<T, A>);

impl<T: fmt::Debug + ?Sized, A: Allocator> fmt::Debug for BumpAllocation<T, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&*self.0, f)
    }
}

impl<T: ?Sized, A: Allocator> BumpAllocation<T, A> {
    /// Returns this bump allocation as a `&T`.
    /// This is only available for [`NoDrop`] types so you don't omit dropping a value for which it matters.
    ///
    /// `!NoDrop` types can still be turned into references with [`leak`](BumpAllocation::leak).
    #[must_use]
    pub fn into_ref<'a>(self) -> &'a T
    where
        T: NoDrop,
        A: BumpAllocatorScope<'a>,
    {
        self.leak()
    }

    /// Returns this bump allocation as a `&mut T`.
    /// This is only available for [`NoDrop`] types so you don't omit dropping a value for which it matters.
    ///
    /// `!NoDrop` types can still be turned into references with [`leak`](BumpAllocation::leak).
    #[must_use]
    pub fn into_mut<'a>(self) -> &'a mut T
    where
        T: NoDrop,
        A: BumpAllocatorScope<'a>,
    {
        self.leak()
    }

    /// Returns this bump allocation as a <code>[Box]\<T, A\></code>.
    ///
    /// # Examples
    ///
    /// ```
    /// use bump_scope::Bump;
    ///
    /// let bump: Bump = Bump::new();
    /// let boxed: Box<i32, &Bump> = bump.alloc(123).into_box();
    ///
    /// assert_eq!(*boxed, 123);
    /// ```
    #[must_use]
    pub fn into_box(self) -> Box<T, A> {
        self.0
    }

    /// Returns this bump allocation as a <code>[BoxU]\<T\></code>.
    ///
    /// The returned `Box` has a zero-sized dummy allocator which doesn't support
    /// allocations. As such `Box` apis that allocate or grow, like
    /// `.clone()` and `.map(...)` will fail.
    ///
    /// The advantage is that this dummy allocator does not take up space in the `Box`.
    ///
    /// # Examples
    ///
    /// ```
    /// use bump_scope::{Bump, BoxU};
    ///
    /// let bump: Bump = Bump::new();
    /// let boxed: BoxU<i32> = bump.alloc(123).into_boxu();
    ///
    /// assert_eq!(*boxed, 123);
    /// ```    
    pub fn into_boxu<'a>(self) -> BoxU<'a, T>
    where
        A: BumpAllocatorScope<'a>,
    {
        box_replace_allocator(self.0, Unmanaged::VALUE).0
    }

    /// Returns this bump allocation as a raw pointer.
    ///
    /// The pointer will be properly aligned and non-null.
    pub fn into_raw(self) -> *mut T {
        Box::into_raw_with_allocator(self.0).0
    }

    /// Returns this bump allocation as a `&mut T`.
    /// `T` won't be dropped which may leak resources.
    ///
    /// If `T` is [`NoDrop`], prefer to call [`into_mut`] to signify that nothing gets leaked.
    ///
    /// [`into_mut`]: BumpAllocation::into_mut
    ///
    /// # Examples
    ///
    /// ```
    /// use bump_scope::{Bump, BumpAllocation};
    ///
    /// let bump: Bump = Bump::new();
    ///
    /// let boxed_slice_of_slices: BumpAllocation<[&mut [i32]], _> = bump.alloc_iter_exact((0..3).map(|_| {
    ///     bump.alloc_slice_fill_with(3, Default::default).into_mut()
    /// }));
    ///
    /// // `&mut T` don't implement `NoDrop` currently because a blanket implementation
    /// // for `&mut T` would conflict with the blanket implementation for `T: Copy`
    /// // (see https://github.com/rust-lang/rust/issues/149650)
    /// // so we need to use `leak`
    /// let slice_of_slices: &mut [&mut [i32]] = boxed_slice_of_slices.leak();
    /// # _ = slice_of_slices;
    /// ```
    pub fn leak<'a>(self) -> &'a mut T
    where
        A: BumpAllocatorScope<'a>,
    {
        box_leak(self.0)
    }
}

impl<T, A: Allocator> BumpAllocation<[T], A> {
    /// Returns this bump allocation as a <code>[Vec]\<T, A\></code>.
    ///
    /// # Examples
    ///
    /// ```
    /// use bump_scope::Bump;
    ///
    /// let bump: Bump = Bump::new();
    /// let vec: Vec<i32, &Bump> = bump.alloc_slice_move([1, 2, 3]).into_vec();
    ///
    /// assert_eq!(&vec, &[1, 2, 3]);
    /// ```
    pub fn into_vec(self) -> Vec<T, A> {
        self.into_box().into_vec()
    }

    /// Returns this bump allocation as a <code>[VecU]\<T\></code>.
    ///
    /// The returned `Vec` has a zero-sized dummy allocator which doesn't support
    /// allocations. As such `Vec` apis that allocate or grow, like
    /// `push` and `extend` will fail.
    ///
    /// # Examples
    ///
    /// ```
    /// use bump_scope::{Bump, VecU};
    ///
    /// let bump: Bump = Bump::new();
    /// let vec: VecU<i32> = bump.alloc_slice_move([1, 2, 3]).into_vecu();
    ///
    /// assert_eq!(&vec, &[1, 2, 3]);
    /// ```
    pub fn into_vecu<'a>(self) -> VecU<'a, T>
    where
        A: BumpAllocatorScope<'a>,
    {
        vec_replace_allocator(self.into_vec(), Unmanaged::VALUE).0
    }
}

/// A bump allocation that can **only** be turned into a shared reference.
///
/// The only method you can call on this type is `.into_ref()`.
///
/// This type is only used for `CStr` allocation apis.
/// It is intended to be replaced with `BumpAllocation` once std apis
/// around `CStr` get more powerful.
#[must_use = "call `.into_ref()`"]
pub struct IntoRef<T: ?Sized, A> {
    ptr: *const T,
    #[expect(dead_code)]
    alloc: A,
}

impl<T: ?Sized, A> IntoRef<T, A> {
    pub(crate) unsafe fn new(ptr: *const T, alloc: A) -> Self {
        Self { ptr, alloc }
    }
}

impl<'a, T: ?Sized, A> IntoRef<T, A>
where
    A: BumpAllocatorScope<'a>,
{
    /// Returns this bump allocation as a `&T`.
    pub fn into_ref(self) -> &'a T
    where
        T: NoDrop,
    {
        unsafe { &*self.ptr }
    }
}
