#[test]
#[cfg_attr(miri, ignore = "rayon violates strict-provenance :(")]
fn test_rayon() {
    use bump_scope::PerThreadBump;
    use rayon::prelude::{IntoParallelIterator, ParallelIterator};

    let mut bumps: PerThreadBump = PerThreadBump::new();

    let strings: Vec<&str> = (0..1000)
        .into_par_iter()
        .map_init(
            || bumps.get(),
            |bump, i| {
                // do some expensive work
                bump.alloc_fmt(format_args!("{i}")).into_ref()
            },
        )
        .collect();

    dbg!(&strings);

    bumps.reset();

    // memory of the strings is freed, trying to access `strings` will result in a lifetime error
    // dbg!(&strings);
}
