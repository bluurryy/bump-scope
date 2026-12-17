use std::fmt;

use crate::common::up_and_down;

up_and_down! {
    const C: BumpConfig = DEFAULT_C;

    #[test]
    fn nothing() {
        struct Nothing;

        impl fmt::Display for Nothing {
            fn fmt(&self, _: &mut fmt::Formatter<'_>) -> fmt::Result {
                Ok(())
            }
        }

        let bump: Bump<C> = Bump::new();

        bump.alloc_fmt(format_args!("{Nothing}")).into_boxu();
        bump.greedy_alloc_fmt(format_args!("{Nothing}")).into_boxu();

        assert_eq!(bump.allocated(), 0);
    }

    #[test]
    fn nothing_extra() {
        let bump: Bump<C> = Bump::new();
        let string = bump.alloc_fmt(format_args!("ext{Nothing}ra")).into_box();
        assert_eq!(&*string, "extra");
        assert_eq!(bump.allocated(), 5);
        drop(string);
        assert_eq!(bump.allocated(), 0);
    }

    #[test]
    fn nothing_extra_mut() {
        let bump: Bump<C> = Bump::new();
        let string = bump.greedy_alloc_fmt(format_args!("ext{Nothing}ra")).into_box();
        assert_eq!(&*string, "extra");
        assert_eq!(Box::allocator(&string).allocated(), 5);
        drop(string);
        assert_eq!(bump.allocated(), 0);
    }

    #[test]
    fn three() {
        let bump: Bump<C> = Bump::new();
        let string = bump.alloc_fmt(format_args!("{}", 3.1)).into_box();
        assert_eq!(&*string, "3.1");
        assert_eq!(bump.allocated(), 3);
        drop(string);
        assert_eq!(bump.allocated(), 0);
    }

    #[test]
    fn three_mut() {
        let bump: Bump<C> = Bump::new();
        let string = bump.greedy_alloc_fmt(format_args!("{}", 3.1)).into_box();
        assert_eq!(&*string, "3.1");
        assert_eq!(Box::allocator(&string).allocated(), 3);
        drop(string);
        assert_eq!(bump.allocated(), 0);
    }

    #[test]
    #[should_panic = "formatting trait implementation returned an error"]
    fn trait_panic() {
        let bump: Bump<C> = Bump::new();
        bump.alloc_fmt(format_args!("{ErrorsOnFmt}")).into_boxu();
    }

    #[test]
    #[should_panic = "formatting trait implementation returned an error"]
    fn trait_panic_greedy() {
        let bump: Bump<C> = Bump::new();
        bump.greedy_alloc_fmt(format_args!("{ErrorsOnFmt}")).into_boxu();
    }

}

struct Nothing;

impl fmt::Display for Nothing {
    fn fmt(&self, _: &mut fmt::Formatter<'_>) -> fmt::Result {
        Ok(())
    }
}

struct ErrorsOnFmt;

impl fmt::Display for ErrorsOnFmt {
    fn fmt(&self, _: &mut fmt::Formatter<'_>) -> fmt::Result {
        Err(fmt::Error)
    }
}
