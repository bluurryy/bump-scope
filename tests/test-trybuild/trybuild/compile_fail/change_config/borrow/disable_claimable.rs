use bump_scope::{
    Bump,
    config::{BumpConfig, BumpConfigBuilder},
};

const IN: BumpConfig = BumpConfigBuilder::new().claimable(true).build();
const OUT: BumpConfig = BumpConfigBuilder::new().claimable(false).build();

fn convert<'a, 'p>(bump: &'a Bump<'p, IN>) -> &'a Bump<'p, OUT> {
    bump.ref_change_config()
}

fn main() {
    let input = Bump::<IN>::new();
    let output = convert(&input);
    let test = output.alloc_str("test").into_ref();
    println!("{test}");
}
