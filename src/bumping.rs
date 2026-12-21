#![forbid(unsafe_code)]
#![expect(clippy::needless_pass_by_value, clippy::cast_possible_wrap)]
//! This file intentionally doesn't import anything other than `core`
//! to make it easy to fuzz and debug.

use core::{alloc::Layout, hint::cold_path};

#[inline(always)]
pub(crate) fn unlikely(condition: bool) -> bool {
    if condition {
        cold_path();
    } else {
        // ...
    }

    condition
}

pub(crate) const MIN_CHUNK_ALIGN: usize = 16;

macro_rules! debug_assert_aligned {
    ($addr:expr, $align:expr) => {
        let addr = $addr;
        let align = $align;

        debug_assert!(align.is_power_of_two());
        let is_aligned = addr & (align - 1) == 0;

        debug_assert!(
            is_aligned,
            "expected `{}` ({}) to be aligned to `{}` ({})",
            stringify!($addr),
            addr,
            stringify!($align),
            align,
        );
    };
}

macro_rules! debug_assert_ge {
    ($lhs:expr, $rhs:expr) => {
        let lhs = $lhs;
        let rhs = $rhs;

        debug_assert!(
            lhs >= rhs,
            "expected `{}` ({}) to be greater or equal to `{}` ({})",
            stringify!($lhs),
            lhs,
            stringify!($rhs),
            rhs,
        )
    };
}

macro_rules! debug_assert_le {
    ($lhs:expr, $rhs:expr) => {
        let lhs = $lhs;
        let rhs = $rhs;

        debug_assert!(
            lhs <= rhs,
            "expected `{}` ({}) to be less than or equal to `{}` ({})",
            stringify!($lhs),
            lhs,
            stringify!($rhs),
            rhs,
        )
    };
}

/// Arguments for [`bump_up`], [`bump_down`]
#[derive(Debug)]
pub(crate) struct BumpProps {
    /// The start of the remaining free allocation region.
    ///
    /// This must not be zero.
    pub(crate) start: usize,

    /// The end of the remaining free allocation region.
    ///
    /// This must not be zero.
    pub(crate) end: usize,

    /// The minimum alignment of the bump allocator.
    ///
    /// This must be less or equal to [`MIN_CHUNK_ALIGN`].
    pub(crate) min_align: usize,

    /// The allocation layout.
    pub(crate) layout: Layout,

    /// Whether the allocation layout's alignment is known at compile time.
    ///
    /// This is an optimization hint.
    pub(crate) align_is_const: bool,

    /// Whether the allocation layout's size is known at compile time.
    ///
    /// This is an optimization hint.
    pub(crate) size_is_const: bool,

    /// Whether the allocation layout's size is a multiple of its alignment and that is known at compile time.
    ///
    /// This is an optimization hint. It must only be true if `layout.size() % layout.align() == 0`.
    pub(crate) size_is_multiple_of_align: bool,
}

impl BumpProps {
    #[inline(always)]
    fn debug_assert_valid(&self, up: bool) {
        debug_assert_ne!(self.start, 0);
        debug_assert_ne!(self.end, 0);

        debug_assert!(self.min_align.is_power_of_two());
        debug_assert!(self.min_align <= MIN_CHUNK_ALIGN);

        if self.size_is_multiple_of_align {
            debug_assert_eq!(self.layout.size() % self.layout.align(), 0);
        }

        let is_dummy_chunk = self.start > self.end;

        if is_dummy_chunk {
            debug_assert_eq!(self.start, self.end + 16);
            debug_assert_aligned!(self.start, MIN_CHUNK_ALIGN);
            debug_assert_aligned!(self.end, MIN_CHUNK_ALIGN);
        } else {
            debug_assert_le!(self.start, self.end);

            debug_assert!({
                const MAX: i128 = isize::MAX as i128;
                let size = self.end as i128 - self.start as i128;
                (0..=MAX).contains(&size)
            });

            if up {
                debug_assert_aligned!(self.start, self.min_align);
                debug_assert_aligned!(self.end, MIN_CHUNK_ALIGN);
            } else {
                debug_assert_aligned!(self.start, MIN_CHUNK_ALIGN);
                debug_assert_aligned!(self.end, self.min_align);
            }
        }
    }
}

/// A successful upwards bump allocation. Returned from [`bump_up`].
#[derive(Debug)]
pub(crate) struct BumpUp {
    /// The new position of the bump allocator (the next [`BumpProps::start`]).
    pub(crate) new_pos: usize,

    /// The address of the allocation's pointer.
    pub(crate) ptr: usize,
}

/// Does upwards bump allocation.
///
/// - `end` must be a multiple of [`MIN_CHUNK_ALIGN`]
#[inline(always)]
pub(crate) fn bump_up(props: BumpProps) -> Option<BumpUp> {
    props.debug_assert_valid(true);

    let BumpProps {
        mut start,
        end,
        layout,
        min_align,
        align_is_const,
        size_is_const,
        size_is_multiple_of_align,
    } = props;

    // Used for assertion at the end of the function.
    let original_start = start;

    let mut new_pos;

    if align_is_const && layout.align() <= MIN_CHUNK_ALIGN {
        // Constant, small alignment fast path!

        if layout.align() <= min_align {
            // Alignment is already sufficient.
        } else {
            // REGULAR_CHUNK: Aligning an address that is `<= range.end` with an alignment `<= MIN_CHUNK_ALIGN`
            // can't exceed `range.end` nor overflow as `range.end` is always aligned to `MIN_CHUNK_ALIGN`.
            //
            // DUMMY_CHUNK: `start` is always aligned to `MIN_CHUNK_ALIGN` so this does nothing.
            start = up_align_unchecked(start, layout.align());
        }

        if size_is_const && layout.size() < MIN_CHUNK_ALIGN {
            // When `size < MIN_CHUNK_ALIGN` adding it to `start` can't overflow,
            // as the highest value for `start` would be `end` which is aligned to `MIN_CHUNK_ALIGN`,
            // making it `< (usize::MAX - (MIN_CHUNK_ALIGN - 1))`.
            new_pos = start + layout.size();

            if unlikely(end < new_pos) {
                return None;
            }
        } else {
            // REGULAR_CHUNK: `start` and `end` must be part of the same allocated object.
            // Allocated objects can't have a size greater than `isize::MAX`, so this doesn't overflow.
            //
            // DUMMY_CHUNK: `end - start` will always return `-16`
            let remaining = end.wrapping_sub(start) as isize;

            if unlikely(layout.size() as isize > remaining) {
                return None;
            }

            // Doesn't exceed `end` because of the check above.
            new_pos = start + layout.size();
        }
    } else {
        // Alignment is `> MIN_CHUNK_ALIGN` or not const.

        // `start` and `align` are both nonzero.
        // `aligned_down` is the aligned pointer minus `layout.align()`.
        let aligned_down = (start - 1) & !(layout.align() - 1);

        // `align + size` cannot overflow as per `Layout`'s rules.
        //
        // This could also be a `checked_add`, but we use `saturating_add` to save us a branch.
        // The `if` below will return None if the addition saturated and returned `usize::MAX`.
        new_pos = aligned_down.saturating_add(layout.align() + layout.size());

        // Note that `new_pos` being `usize::MAX` is an invalid value for `new_pos` and we MUST return None.
        // Due to `end` being always aligned to `MIN_CHUNK_ALIGN`, it can't be `usize::MAX`.
        // Thus when `new_pos` is `usize::MAX` this will always return None.
        if unlikely(new_pos > end) {
            return None;
        }

        // Doesn't exceed `end` because `aligned_down + align + size` didn't.
        start = aligned_down + layout.align();
    }

    if (align_is_const && size_is_multiple_of_align && layout.align() >= min_align)
        || (size_is_const && (layout.size() % min_align == 0))
    {
        // We are already aligned to `min_align`.
    } else {
        // Up aligning an address `<= range.end` with an alignment `<= MIN_CHUNK_ALIGN` (which `min_align` is)
        // can't exceed `range.end` and thus also can't overflow.
        new_pos = up_align_unchecked(new_pos, min_align);
    }

    debug_assert_aligned!(start, layout.align());
    debug_assert_aligned!(start, min_align);
    debug_assert_aligned!(new_pos, min_align);
    debug_assert_ne!(new_pos, 0);
    debug_assert_ne!(start, 0);
    debug_assert_le!(start, end);
    debug_assert_ge!(start, original_start);
    debug_assert_ge!(new_pos - start, layout.size());
    debug_assert_le!(new_pos, end);
    debug_assert_ge!(new_pos, start);

    Some(BumpUp { new_pos, ptr: start })
}

/// Does downwards bump allocation.
#[inline(always)]
pub(crate) fn bump_down(props: BumpProps) -> Option<usize> {
    props.debug_assert_valid(false);

    let BumpProps {
        start,
        mut end,
        layout,
        min_align,
        align_is_const,
        size_is_const,
        size_is_multiple_of_align,
    } = props;

    // Used for assertions only.
    let original_end = end;

    // This variables is meant to be computed at compile time.
    let needs_aligning = {
        // The bump pointer must end up aligned to the layout's alignment.
        //
        // Manual alignment for the layout's alignment can be elided
        // if the layout's size is a multiple of its alignment
        // and its alignment is less or equal to the minimum alignment.
        let can_elide_aligning_for_layout = size_is_multiple_of_align && align_is_const && layout.align() <= min_align;

        // The bump pointer must end up aligned to the minimum alignment again.
        //
        // Manual alignment for the minimum alignment can be elided if:
        // - the layout's size is a multiple of its alignment
        //   and its alignment is greater or equal to the minimum alignment
        // - the layout's size is a multiple of the minimum alignment
        //
        // In either case the bump pointer will end up inherently aligned when the pointer
        // is bumped downwards by the layout's size.
        let can_elide_aligning_for_min_align = {
            let due_to_layout_align = size_is_multiple_of_align && align_is_const && layout.align() >= min_align;
            let due_to_layout_size = size_is_const && (layout.size() % min_align == 0);
            due_to_layout_align || due_to_layout_size
        };

        let can_elide_aligning = can_elide_aligning_for_layout && can_elide_aligning_for_min_align;

        !can_elide_aligning
    };

    if size_is_const && layout.size() <= MIN_CHUNK_ALIGN {
        // When `size <= MIN_CHUNK_ALIGN` subtracting it from `end` can't overflow, as the lowest value for `end` would be `start` which is aligned to `MIN_CHUNK_ALIGN`,
        // thus its address can't be smaller than it.
        end -= layout.size();

        if needs_aligning {
            // At this point layout's align is const, because we assume `size_is_const` implies `align_is_const`.
            // That means `max` is evaluated at compile time, so we don't bother having different cases for either alignment.
            end = down_align(end, layout.align().max(min_align));
        }

        if unlikely(end < start) {
            return None;
        }
    } else if align_is_const && layout.align() <= MIN_CHUNK_ALIGN {
        // Constant, small alignment fast path!

        // REGULAR_CHUNK: `start` and `end` must be part of the same allocated object.
        // Allocated objects can't have a size greater than `isize::MAX`, so this doesn't overflow.
        //
        // DUMMY_CHUNK: `end - start` will always return `-16`
        let remaining = end.wrapping_sub(start) as isize;

        if unlikely(layout.size() as isize > remaining) {
            return None;
        }

        // Doesn't overflow because of the check above.
        end -= layout.size();

        if needs_aligning {
            // Down aligning an address `>= range.start` with an alignment `<= MIN_CHUNK_ALIGN` (which `layout.align()` is)
            // can't exceed `range.start`, and thus also can't overflow.
            end = down_align(end, layout.align().max(min_align));
        }
    } else {
        // Alignment is `> MIN_CHUNK_ALIGN` or not const.

        // This could also be a `checked_sub`, but we use `saturating_sub` to save us a branch.
        // The `if` below will return None if the subtraction saturated and returned `0`.
        end = end.saturating_sub(layout.size());
        end = down_align(end, layout.align().max(min_align));

        // Note that `end` being `0` is an invalid value for `end` and we MUST return None.
        // Due to `start` being `NonNull`, it can't be `0`.
        // Thus when `end` is `0` this will always return None.
        if unlikely(end < start) {
            return None;
        }
    }

    debug_assert_aligned!(end, layout.align());
    debug_assert_aligned!(end, min_align);
    debug_assert_ne!(end, 0);
    debug_assert_ge!(end, start);
    debug_assert_ge!(original_end - end, layout.size());

    Some(end)
}

#[inline(always)]
const fn down_align(addr: usize, align: usize) -> usize {
    debug_assert!(align.is_power_of_two());
    let mask = align - 1;
    addr & !mask
}

/// Doesn't check for overflow.
#[inline(always)]
const fn up_align_unchecked(addr: usize, align: usize) -> usize {
    debug_assert!(align.is_power_of_two());
    let mask = align - 1;
    (addr + mask) & !mask
}

#[cfg(kani)]
#[kani::proof]
fn bumping_upwards() {
    let layout: Layout = match Layout::from_size_align(kani::any(), kani::any()) {
        Ok(ok) => ok,
        Err(_) => {
            kani::assume(false);
            unreachable!();
        }
    };

    // We can be dealing with a genuine chunk, allocated from the base allocator
    // or a dummy chunk with a negative capacity.
    //
    // The address, `pos` and `end` values of the dummy chunks are chosen so they
    // satisfy the invariants assumed here.
    let is_dummy_chunk: bool = kani::any();

    // The bump pointer.
    let start: usize = kani::any();

    // The end of the chunk content range (and chunk proper).
    let end: usize = kani::any();

    // The chunk header at the start of the memory block has an alignment of 16 and mustn't be null.
    // So the start address, coming after the header is > 16.
    //
    // For the dummy chunk, `start` is chosen to be non-null and aligned to 16,
    // ensuring an address >= 16.
    kani::assume(start >= 16);

    // The chunk end must always be a multiple of 16. For the allocated chunk this is ensured by aligning
    // the chunk size to 16 making the end aligned by the virtue of the chunk pointer also being aligned.
    //
    // For the dummy chunk, `end` is chosen to be non-null and aligned to 16,
    // ensuring an address >= 16.
    kani::assume(end != 0);
    kani::assume(end % 16 == 0);

    if is_dummy_chunk {
        // This is so chosen for the dummy chunks.
        kani::assume(start == end - 16);
    } else {
        kani::assume(start <= end);

        // Valid allocations can't be > isize::MAX
        kani::assume((end - start) <= isize::MAX as usize);
    }

    let min_align = any_min_align();

    // The bump pointer must always be aligned to `min_align`.
    kani::assume(start % min_align == 0);

    let align_is_const: bool = kani::any();
    let size_is_const: bool = kani::any();
    let size_is_multiple_of_align: bool = kani::any();

    if size_is_multiple_of_align {
        kani::assume(layout.size() % layout.align() == 0);
    }

    let props = BumpProps {
        start,
        end,
        min_align,
        layout,
        align_is_const,
        size_is_const,
        size_is_multiple_of_align,
    };

    bump_up(props);
}

#[cfg(kani)]
#[kani::proof]
fn bumping_downwards() {
    let layout: Layout = match Layout::from_size_align(kani::any(), kani::any()) {
        Ok(ok) => ok,
        Err(_) => {
            kani::assume(false);
            unreachable!();
        }
    };

    // We can be dealing with a genuine chunk, allocated from the base allocator
    // or a dummy chunk with a negative capacity.
    //
    // The address, `pos` and `end` values of the dummy chunks are chosen so they
    // satisfy the invariants assumed here.
    let is_dummy_chunk: bool = kani::any();

    // The start of the chunk content range (and chunk proper).
    let start: usize = kani::any();

    // The bump pointer.
    let end: usize = kani::any();

    // The alignment of the chunk header (16) is chosen as the memory block's alignment.
    kani::assume(start.is_multiple_of(16));

    // The chunk header mustn't be a null pointer.
    kani::assume(start != 0);

    // The chunk end is greater or equal than the start, ensuring non-null.
    kani::assume(end != 0);

    if is_dummy_chunk {
        // This is so chosen for the dummy chunks.
        kani::assume(start - 16 == end);
    } else {
        kani::assume(start <= end);

        // Valid allocations can't be > isize::MAX
        kani::assume((end - start) <= isize::MAX as usize);
    }

    let min_align = any_min_align();

    // The bump pointer must always be aligned to `min_align`.
    kani::assume(end % min_align == 0);

    let align_is_const: bool = kani::any();
    let size_is_const: bool = kani::any();
    let size_is_multiple_of_align: bool = kani::any();

    if size_is_multiple_of_align {
        kani::assume(layout.size() % layout.align() == 0);
    }

    let props = BumpProps {
        start,
        end,
        min_align,
        layout,
        align_is_const,
        size_is_const,
        size_is_multiple_of_align,
    };

    bump_down(props);
}

#[cfg(kani)]
fn any_min_align() -> usize {
    let min_align: usize = kani::any();
    kani::assume(min_align <= 16);
    kani::assume(min_align.is_power_of_two());
    min_align
}
