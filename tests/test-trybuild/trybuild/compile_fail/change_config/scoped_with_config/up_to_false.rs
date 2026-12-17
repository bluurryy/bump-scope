use bump_scope::{
    Bump,
    config::{BumpConfig, BumpConfigBuilder},
};

compile_error!("TODO");

const IN: BumpConfig = BumpConfigBuilder::new().upwards(true).build();
const OUT: BumpConfig = BumpConfigBuilder::new().upwards(false).build();

fn main() {
    let input = Bump::<IN>::new();
    input.begin_scope().with_config::<OUT, ()>(|_| ());
}
