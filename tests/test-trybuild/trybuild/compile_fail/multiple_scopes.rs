use bump_scope::{Bump, BumpAllocator, BumpScope};

#[expect(unused_assignments)]
fn multiple_scopes(bump: &mut Bump) {
    fn use_scope<'a>(scope: BumpScope<'a>) -> &'a str {
        scope.alloc_str("foo").into_ref()
    }

    let mut guard = bump.mut_begin_scope();

    let a = use_scope(guard.scope_by_value());
    let b = use_scope(guard.scope_by_value());

    dbg!(a);
    dbg!(b);
}

fn main() {}
