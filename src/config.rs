//! Configure bump allocator parameters.
//!
//! # Example
//!
//! You can configure the bump allocator config with a [`BumpConfigBuilder`]:
//! ```
//! # extern crate alloc;
//! use alloc::alloc::Global;
//! use bump_scope::config::{BumpConfig, BumpConfigBuilder};
//!
//! const MY_CONFIG: BumpConfig = BumpConfigBuilder::new()
//!     .min_align(8)
//!     .upwards(false)
//!     .deallocates(false)
//!     .shrinks(false)
//!     .min_chunk_size(4096)
//!     .build();
//!
//! type Bump<'a> = bump_scope::Bump<'a, MY_CONFIG, Global>;
//!
//! let bump = Bump::new();
//! bump.reserve_chunk(0);
//! assert_eq!(bump.chunks().size(), 4096);
//! # Ok::<(), !>(())
//! ```
#![deny(clippy::cast_possible_truncation)]

#[allow(unused_imports, reason = "for doc")]
use core::alloc::Allocator;
use core::fmt;

/// The const generic type used for configuring the bump allocator.
///
/// See the [module documentation] for more.
///
/// Currently all parameters are packed into an `u128` integer.
/// This is an implementation detail and must not be relied upon.
/// You also mustn't rely on the raw integer value, changes to how
/// the parameters map to the integer are not considered semver-breaking.
///
/// [module documentation]: self
pub type BumpConfig = u128;

/// A type for creating [`BumpConfig`]s.
///
/// You can either start with the default config with `BumpConfigBuilder::new()`,
/// or use an existing config as the base with `BumpConfigBuilder(SOME_CONFIG)`.
///
/// For examples, see the [module documentation].
///
/// [module documentation]: crate::config
pub struct BumpConfigBuilder(pub BumpConfig);

impl BumpConfigBuilder {
    /// Creates a builder based on the [`DEFAULT_BUMP_CONFIG`].
    #[must_use]
    #[expect(clippy::new_without_default, reason = "type is only meant to be used at compile time")]
    pub const fn new() -> Self {
        Self(DEFAULT_BUMP_CONFIG)
    }

    /// Returns the value usable as a const generic for [`Bump`].
    ///
    /// [`Bump`]: crate::Bump
    #[must_use]
    pub const fn build(self) -> BumpConfig {
        self.0
    }
}

macro_rules! if_exists {
    (
        $whatever:ident {
            $($then:tt)*
        } else {
            $($else:tt)*
        }
    ) => {
        $($then)*
    };
    (
        {
            $($then:tt)*
        } else {
            $($else:tt)*
        }
    ) => {
        $($else)*
    };
}

mod safe_cast {
    #![deny(clippy::cast_possible_truncation)]

    macro_rules! safe_cast {
        ($name:ident: $from:ident -> $to:ident) => {
            pub(super) const fn $name(v: $from) -> $to {
                if const { $to::BITS < $from::BITS } {
                    assert!(v <= ($to::MAX as $from));
                }

                v as $to
            }
        };
    }

    macro_rules! known_safe_cast {
        ($name:ident: $from:ident -> $to:ident) => {
            pub(super) const fn $name(v: $from) -> $to {
                const { assert!($to::BITS >= $from::BITS) };
                v as $to
            }
        };
    }

    safe_cast!(u128_as_usize: u128 -> usize);
    known_safe_cast!(u32_as_u128: u32 -> u128);
}

/// We set the msb to 1 so that you can't accidentally write `Bump<4>` expecting it to perhaps mean minimum alignment.
///
/// Or for instance, when changing an `.aligned::<4>(...)` from v2 to a `change_config` in v3, you may forget
/// changing the const generic too. Without this `4` would be valid for `BumpConfig`.
const fn assert_valid_config(config: BumpConfig) {
    assert!((config & (1u128 << 127)) != 0, "invalid bump config");
}

macro_rules! config {
    ($config:path, $name:ident) => {
        const { $crate::config::read::$name($config) }
    };
    ($name:ident) => {
        const { $crate::config::read::$name(C) }
    };
}

pub(crate) use config;

macro_rules! bit_fields {
    (
        $(#[$mod_fields_attr:meta])* $mod_fields_vis:vis mod $mod_fields:ident;
        $(#[$mod_read_attr:meta])* $mod_read_vis:vis mod $mod_read:ident;
        $(#[$const_default_attr:meta])* $const_default_vis:vis const $const_default:ident;

        $(
            $(#[$attr:meta])*
            $name:ident: $ty:ty {
                default: $default:expr,
                bits: $bits:literal,
                encode: |$en_val:ident| $en_expr:expr,
                decode: |$de_val:ident| $de_expr:expr,
                $(
                    validate: |$vl_val:ident| $vl_expr:expr,
                    validate_message: $vl_msg:literal,
                )?
            }
        )*
    ) => {
        $(#[$mod_fields_attr])*
        $mod_fields_vis mod $mod_fields {
            bit_fields!(
                @iter bit_offset = 1;

                $($name: $ty {
                    default: $default,
                    bits: $bits,
                    encode: |$en_val| $en_expr,
                    decode: |$de_val| $de_expr,
                    $(
                        validate: |$vl_val| $vl_expr,
                        validate_message: $vl_msg,
                    )?
                })*
            );
        }

        $(#[$mod_read_attr])*
        $mod_read_vis mod $mod_read {
            use super::{BumpConfig, assert_valid_config, $mod_fields};

            $(
                #[doc = concat!(
                    "Reads the [`", stringify!($name), "`] parameter.\n",
                    "\n",
                    "[`", stringify!($name), "`]: crate::config::BumpConfigBuilder::", stringify!($name)
                )]
                #[must_use]
                pub const fn $name(config: BumpConfig) -> $ty {
                    assert_valid_config(config);
                    $mod_fields::$name::decode(config)
                }
            )*
        }

        $(#[$const_default_attr])*
        ///
        /// The configuration values are:
        $(#[doc = concat!("- [`", stringify!($name), "`]\\: ", $default)])*
        ///
        $(#[doc = concat!("[`", stringify!($name), "`]: BumpConfigBuilder::", stringify!($name))])*
        $const_default_vis const $const_default: BumpConfig = BumpConfigBuilder(1u128 << 127)
            $(.$name($default))*
            .build();

        impl BumpConfigBuilder {
            $(
                #[doc = concat!("*default: **", stringify!($default), "***\n\n")]
                $(#[$attr])*
                #[must_use]
                pub const fn $name(mut self, value: $ty) -> Self {
                    self.0 = $mod_fields::$name::encode(self.0, value);
                    self
                }
            )*
        }

        impl fmt::Debug for BumpConfigBuilder {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_struct("BumpConfigBuilder")
                    $(.field(stringify!($name), &$mod_read::$name(self.0)))*
                    .finish()
            }
        }
    };
    (@iter bit_offset = $offset:expr;) => {};
    (@iter
        bit_offset = $offset:expr;
        $name:ident: $ty:ty {
            default: $default:expr,
            bits: $bits:literal,
            encode: |$en_val:ident| $en_expr:expr,
            decode: |$de_val:ident| $de_expr:expr,
            $(
                validate: |$vl_val:ident| $vl_expr:expr,
                validate_message: $vl_msg:literal,
            )?
        }
        $($rest:tt)*
    ) => {
        pub(crate) mod $name {
            #[allow(unused_imports)]
            use super::super::safe_cast::*;

            pub(super) const BITS: u32 = $bits;
            pub(super) const OFFSET: u32 = $offset;
            const SHIFT: u32 = 128 - OFFSET - BITS;
            const MASK: u128 = ((1 << BITS) - 1) << SHIFT;

            const fn write(bits: u128, value: u128) -> u128 {
                // the value must only set bits within the mask
                assert!(value & !((1 << BITS) - 1) == 0, "too many bits used for value");

                let inherited = bits & !MASK;
                let overwrite = value << SHIFT;
                inherited | overwrite
            }

            const fn read(bits: u128) -> u128 {
                (bits & MASK) >> SHIFT
            }

            #[warn(clippy::as_conversions)]
            pub(crate) const fn encode(bits: u128, $en_val: $ty) -> u128 {
                if_exists!($($vl_val)? {
                    assert_valid($en_val);
                } else {});

                let value_bits = $en_expr;
                write(bits, value_bits)
            }

            #[warn(clippy::as_conversions)]
            pub(crate) const fn decode(bits: u128) -> $ty {
                let $de_val = read(bits);

                if_exists!($($vl_val)? {{
                    let result = $de_expr;
                    assert_valid(result);
                    result
                }} else {
                    $de_expr
                })
            }

            #[cfg(kani)]
            pub(crate) const fn try_decode(bits: u128) -> Option<$ty> {
                let $de_val = read(bits);

                if_exists!($($vl_val)? {{
                    let result = $de_expr;
                    if is_valid(result) {
                        Some(result)
                    } else {
                        None
                    }
                }} else {
                    Some($de_expr)
                })
            }

            $(
                pub(crate) const fn is_valid($vl_val: $ty) -> bool {
                    $vl_expr
                }

                pub(crate) const fn assert_valid(value: $ty) {
                    assert!(is_valid(value), concat!(stringify!($name), " ", $vl_msg));
                }
            )?
        }

        bit_fields!(
            @iter bit_offset = super::$name::OFFSET + super::$name::BITS;
            $($rest)*
        );
    };
}

bit_fields! {
    mod fields;

    /// Read configuration parameters.
    pub mod read;

    /// The default bump allocator configuration.
    pub const DEFAULT_BUMP_CONFIG;

    /// Sets the alignment the bump pointer maintains when doing allocations.
    ///
    /// Allocations are slightly faster when `align <= min_align`.
    ///
    /// Allocation sizes are rounded up to the next multiple of `min_align`,
    /// so allocations can take up more space with a higher `min_align`.
    ///
    /// For the performance impact see [benches].
    ///
    /// [benches]: https://github.com/bluurryy/bump-scope/tree/main/benches
    min_align: usize {
        default: 1,
        bits: 3,
        encode: |v| u32_as_u128(v.highest_one().expect("due to validation, min_align is not zero")),
        decode: |v| u128_as_usize(1 << v),
        validate: |v| v.is_power_of_two() && v <= 16,
        validate_message: "must be a power of two <= 16",
    }

    /// Sets the bump direction.
    ///
    /// Bumping upwards has the advantage that the most recent allocation can be grown and shrunk in place.
    /// This benefits growable collections as well as `alloc_iter(_mut)` and `alloc_fmt(_mut)`.
    ///
    /// Bumping downwards can be done in less instructions.
    ///
    /// For the performance impact see [benches].
    ///
    /// [benches]: https://github.com/bluurryy/bump-scope/tree/main/benches
    upwards: bool {
        default: true,
        bits: 1,
        encode: |v| if v { 1 } else { 0 },
        decode: |v| v != 0,
    }

    /// Enables deallocation.
    ///
    /// When this is `false`, [`Allocator::deallocate`] does not free memory.
    deallocates: bool {
        default: true,
        bits: 1,
        encode: |v| if v { 1 } else { 0 },
        decode: |v| v != 0,
    }

    /// Enables shrinking.
    ///
    /// When this is `false`, [`Allocator::shrink`] does not free memory.
    /// Calling `shrink` with a new layout of a greater alignment may still reallocate.
    shrinks: bool {
        default: true,
        bits: 1,
        encode: |v| if v { 1 } else { 0 },
        decode: |v| v != 0,
    }

    /// Sets the minimum chunk size.
    min_chunk_size: usize {
        default: 1024,
        bits: 6,
        encode: |v| u32_as_u128(v.highest_one().expect("due to validation, min_chunk_size is not zero")),
        decode: |v| u128_as_usize(1 << v),
        validate: |v| v.is_power_of_two(),
        validate_message: "must be a power of two",
    }
}

#[test]
#[rustfmt::skip]
#[cfg(target_pointer_width = "64")]
fn test_roundtrip() {
    for min_align in [1, 2, 4, 8, 16] {
    for upwards in [false, true] {
    for deallocates in [false, true] {
    for shrinks in [false, true] {
    for min_chunk_size in (0u64..(1 << 6)).map(|i| 1 << i) {

        let config = BumpConfigBuilder::new()
            .min_align(min_align)
            .upwards(upwards)
            .deallocates(deallocates)
            .shrinks(shrinks)
            .min_chunk_size(min_chunk_size)
            .build();

        // std::println!("{config:0128b}");
        // std::println!("{:?}", BumpConfigBuilder(config));

        assert_eq!(min_align, read::min_align(config));
        assert_eq!(upwards, read::upwards(config));
        assert_eq!(deallocates, read::deallocates(config));
        assert_eq!(shrinks, read::shrinks(config));
        assert_eq!(min_chunk_size, read::min_chunk_size(config));

    }}}}}
}

#[cfg(kani)]
#[kani::proof]
fn verify_roundtrip() {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct BumpConfigStruct {
        min_align: usize,
        upwards: bool,
        deallocates: bool,
        shrinks: bool,
        min_chunk_size: usize,
    }

    impl BumpConfigStruct {
        fn new(c: BumpConfig) -> Option<Self> {
            Some(Self {
                min_align: fields::min_align::try_decode(c)?,
                upwards: fields::upwards::try_decode(c)?,
                deallocates: fields::deallocates::try_decode(c)?,
                shrinks: fields::shrinks::try_decode(c)?,
                min_chunk_size: fields::min_chunk_size::try_decode(c)?,
            })
        }

        fn encode(self) -> BumpConfig {
            BumpConfigBuilder::new()
                .min_align(self.min_align)
                .upwards(self.upwards)
                .deallocates(self.deallocates)
                .shrinks(self.shrinks)
                .min_chunk_size(self.min_chunk_size)
                .build()
        }
    }

    let raw: BumpConfig = kani::any();

    let Some(original) = BumpConfigStruct::new(raw) else {
        kani::assume(false);
        unreachable!();
    };

    let encoded = original.encode();
    let decoded = BumpConfigStruct::new(encoded).unwrap();
    let reencoded = decoded.encode();

    assert_eq!(original, decoded);
    assert_eq!(encoded, reencoded);
}
