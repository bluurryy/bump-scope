use bump_scope::Bump;

fn main() {
    let bump = Bump::<1>::new();
    _ = bump.alloc_str("hello");
}
