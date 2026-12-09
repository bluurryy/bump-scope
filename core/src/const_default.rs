use alloc::alloc::Global;

/// Temporary solution for [`Bump::const_new`] until we have `const Default`.
#[diagnostic::on_unimplemented(
    message = "`const_new` can only be called with a `Global`",
    label = "allocator type not supported",
    note = "You can still const-construct a `Bump` using `const_new_in`"
)]
pub(crate) trait ConstDefault {
    const CONST_DEFAULT: Self;
}

impl ConstDefault for Global {
    const CONST_DEFAULT: Self = Self;
}
