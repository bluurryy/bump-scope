use core::{alloc::Layout, fmt, ops::Deref};

#[cfg(feature = "alloc")]
use core::alloc::LayoutError;

pub(crate) trait LayoutProps: Deref<Target = Layout> + Copy {
    const ALIGN_IS_CONST: bool;
    const SIZE_IS_CONST: bool;
    const SIZE_IS_MULTIPLE_OF_ALIGN: bool;
}

#[derive(Clone, Copy)]
#[cfg(feature = "alloc")]
pub(crate) struct SizedLayout(Layout);

#[cfg(feature = "alloc")]
impl LayoutProps for SizedLayout {
    const ALIGN_IS_CONST: bool = true;
    const SIZE_IS_CONST: bool = true;
    const SIZE_IS_MULTIPLE_OF_ALIGN: bool = true;
}

#[cfg(feature = "alloc")]
impl SizedLayout {
    #[inline(always)]
    pub(crate) const fn new<T>() -> Self {
        Self(Layout::new::<T>())
    }

    #[inline(always)]
    pub(crate) const fn increase_align(self, align: usize) -> Result<Self, LayoutError> {
        match self.0.align_to(align) {
            Ok(ok) => Ok(Self(ok.pad_to_align())),
            Err(err) => Err(err),
        }
    }
}

#[cfg(feature = "alloc")]
impl Deref for SizedLayout {
    type Target = Layout;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[derive(Clone, Copy)]
pub(crate) struct ArrayLayout(Layout);

impl LayoutProps for ArrayLayout {
    const ALIGN_IS_CONST: bool = true;
    const SIZE_IS_CONST: bool = false;
    const SIZE_IS_MULTIPLE_OF_ALIGN: bool = true;
}

impl ArrayLayout {
    #[inline(always)]
    #[cfg(feature = "alloc")]
    pub(crate) fn for_value<T>(value: &[T]) -> Self {
        Self(Layout::for_value(value))
    }

    #[inline(always)]
    #[cfg(feature = "alloc")]
    pub(crate) fn array<T>(len: usize) -> Result<Self, LayoutError> {
        Ok(Self(Layout::array::<T>(len)?))
    }

    #[inline(always)]
    #[expect(dead_code)]
    pub(crate) const fn from_layout(layout: Layout) -> Result<Self, ArrayLayoutError> {
        if layout.size().is_multiple_of(layout.align()) {
            Ok(ArrayLayout(layout))
        } else {
            Err(ArrayLayoutError)
        }
    }

    #[inline(always)]
    #[expect(dead_code)]
    pub(crate) const fn from_size_align(size: usize, align: usize) -> Result<Self, ArrayLayoutError> {
        match Layout::from_size_align(size, align) {
            Ok(layout) => Self::from_layout(layout),
            Err(_) => Err(ArrayLayoutError),
        }
    }
}

impl Deref for ArrayLayout {
    type Target = Layout;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

// Implements [`LayoutProps`] for a custom [`Layout`].
//
// Note that `LayoutProps` is intentionally not implemented for `Layout`
// to make it explicit that a custom layout is used there instead of an
// [`ArrayLayout`] or [`SizedLayout`].
#[derive(Clone, Copy)]
pub(crate) struct CustomLayout(pub(crate) Layout);

impl LayoutProps for CustomLayout {
    const ALIGN_IS_CONST: bool = false;
    const SIZE_IS_CONST: bool = false;
    const SIZE_IS_MULTIPLE_OF_ALIGN: bool = false;
}

impl Deref for CustomLayout {
    type Target = Layout;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[expect(dead_code)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct ArrayLayoutError;

impl fmt::Display for ArrayLayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("invalid parameters to ArrayLayout constructor")
    }
}
