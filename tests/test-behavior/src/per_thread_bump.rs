use std::vec::Vec;

use rayon::iter::{IntoParallelIterator, ParallelIterator};

use crate::common::up_and_down;
use bump_scope::PerThreadBump;

up_and_down! {
    const C: BumpConfig = DEFAULT_C;

    #[test]
    #[cfg_attr(miri, ignore = "rayon violates strict-provenance :(")]
    fn rayon() {
        let mut bumps = PerThreadBump::<C>::new();

        let ints: Vec<&mut usize> = (0..1000usize)
            .into_par_iter()
            .map_init(
                || bumps.get(),
                |bump, i| {
                    // do some expensive work
                    bump.alloc(i).into_mut()
                },
            )
            .collect();

        assert!((0..1000usize).eq(ints.iter().map(|i| **i)));

        bumps.reset();
    }

    #[test]
    fn scope() {
        let bumps = PerThreadBump::<C>::new();
        let (sender, receiver) = std::sync::mpsc::sync_channel(10);

        std::thread::scope(|s| {
            s.spawn(|| {
                let bump = bumps.get();
                let string = bump.alloc_str("Hello").into_ref();
                sender.send(string).unwrap();
                drop(sender);
            });

            s.spawn(|| {
                for string in receiver {
                    assert_eq!(string, "Hello");
                }
            });
        });
    }
}
