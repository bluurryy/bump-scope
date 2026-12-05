use bump_scope::{BumpAllocator, BumpScope};

#[expect(unused_assignments)]
fn escape_closure(bump: &BumpScope) {
    let mut escapee = None;

    {
        let bump = bump.begin_scope();
        escapee = Some(bump.alloc("escape?").into_ref());
    }

    dbg!(escapee);
}

fn main() {}
