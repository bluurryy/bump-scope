use std::vec::Vec;

use rayon::iter::{IntoParallelIterator, ParallelIterator};

use crate::common::up_and_down;
use bump_scope::BumpPool;

up_and_down! {
    const C: BumpConfig = DEFAULT_C;

    #[test]
    fn rayon() {
        if cfg!(miri) {
            // rayon violates strict-provenance :(
            return;
        }

        let mut pool = BumpPool::<C>::new();

        let ints: Vec<&mut usize> = (0..1000usize)
            .into_par_iter()
            .map_init(
                || pool.get(),
                |guard, i| {
                    let bump = guard.get();

                    // do some expensive work
                    bump.alloc(i).into_mut()
                },
            )
            .collect();

        assert!((0..1000usize).eq(ints.iter().map(|i| **i)));

        pool.reset();
    }

    #[test]
    fn scope() {
        let pool = <BumpPool>::new();
        let (sender, receiver) = std::sync::mpsc::sync_channel(10);

        std::thread::scope(|s| {
            s.spawn(|| {
                let guard = pool.get();
                let bump = guard.get();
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
