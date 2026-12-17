#![cfg(feature = "std")]

use std::alloc::Global;

use bump_scope::Bump;

thread_local! {
    // `new` would only work with nightly features enabled
    static BUMP: Bump = const { Bump::new_in(Global) };
}

fn main() {
    BUMP.with(|bump| {
        let hello = bump.alloc_str("hello").into_ref();
        assert_eq!(bump.allocated(), 5);

        {
            let bump = bump.begin_scope();
            let world = bump.alloc_str("world").into_ref();
            assert_eq!(bump.allocated(), 10);
            println!("{hello} {world}");
        }

        assert_eq!(bump.allocated(), 5);
    });
}
