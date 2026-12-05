use bump_scope::{Bump, BumpAllocator};

#[expect(unused_assignments)]
fn escape_closure(bump: &mut Bump) {
    let mut escapee = None;

    {
        let bump = bump.mut_begin_scope();
        escapee = Some(bump.alloc("escape?").into_ref());
    }

    dbg!(escapee);
}

fn main() {}
