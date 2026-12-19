# Benchmarks

This crate contains micro-benchmarks to compare `bump-scope`'s up- and downwards allocator and other bump allocator crates. Take these benchmarks with a grain of salt. A smaller number of instructions or branches does not necessarily mean better performance for your application. We benchmark instructions and branches instead of wall-clock time to get consistent, precise and faster results.

We keep track of the generated assembly at [bluurryy/bump-scope-inspect-asm](https://github.com/bluurryy/bump-scope-inspect-asm).

## Results

The benchmarks results in the tables below are shown in the format "instructions executed | branches executed".

<!-- spellchecker:off because the commit hash may get flagged -->

These are the results of a benchmark run with <!-- version start -->`rustc 1.100.1 (20ddd0171 2026-11-25)` on `x86_64-unknown-linux-musl` using `LLVM version 23.1.5`<!-- version end -->.

We compare the following bump allocator crates:
- **bump-scope** <!-- bump-scope-version start -->3.0.0-dev<!-- bump-scope-version end -->
- **bumpalo** <!-- bumpalo-version start -->3.20.4<!-- bumpalo-version end -->
- **blink-alloc** <!-- blink-alloc-version start -->0.4.0<!-- blink-alloc-version end -->

<!-- spellchecker:on -->

### Allocation

The following cases benchmark allocating a value or a slice of values (not necessarily using the `Allocator` api).

The `*_aligned` cases use a bump allocator with a sufficient minimum alignment for the allocated type, eliminating the need to align the bump pointer for the allocation.

The `*_overaligned` cases use a bump allocator with a minimum alignment greater than the alignment of the type being allocated, eliminating the need to align the bump pointer for the allocation but requiring to round up the allocation size to keep the bump pointer aligned.

<!-- alloc table start -->

| name                         | bump-scope (up) | bump-scope (down) | bumpalo   | blink-alloc |
|------------------------------|-----------------|-------------------|-----------|-------------|
| alloc_u8                     | 10 \| 1         | 10 \| 1           | 10 \| 1   | 14 \| 3     |
| alloc_u8_overaligned         | 10 \| 1         | 10 \| 1           | 12 \| 1   | — [^1]      |
| alloc_u32                    | 12 \| 1         | 11 \| 1           | 14 \| 2   | 16 \| 3     |
| alloc_u32_aligned            | 10 \| 1         | 10 \| 1           | 12 \| 1   | — [^1]      |
| alloc_u32_overaligned        | 10 \| 1         | 10 \| 1           | 12 \| 1   | — [^1]      |
| alloc_big_struct             | 21 \| 1         | 20 \| 1           | 21 \| 2   | 23 \| 3     |
| alloc_big_struct_aligned     | 19 \| 1         | 19 \| 1           | 19 \| 1   | — [^1]      |
| alloc_big_struct_overaligned | 19 \| 1         | 19 \| 1           | 19 \| 1   | — [^1]      |
| alloc_u8_slice               | 37 \| 8         | 38 \| 8           | 40 \| 9   | 39 \| 10    |
| alloc_u8_slice_overaligned   | 39 \| 8         | 38 \| 8           | 41 \| 9   | — [^1]      |
| alloc_u32_slice              | 54 \| 17        | 57 \| 17          | 61 \| 19  | 60 \| 19    |
| alloc_u32_slice_aligned      | 52 \| 17        | 56 \| 17          | 59 \| 18  | — [^1]      |
| alloc_u32_slice_overaligned  | 54 \| 17        | 53 \| 17          | 57 \| 18  | — [^1]      |

<!-- alloc table end -->

The benchmark cases above use the infallible api, panicking if allocating a new chunk from the base allocator fails.

<details>
<summary>Expand this section to see the benchmarks for the fallible api.</summary>

<!-- try alloc table start -->

| name                             | bump-scope (up) | bump-scope (down) | bumpalo   | blink-alloc |
|----------------------------------|-----------------|-------------------|-----------|-------------|
| try_alloc_u8                     | 10 \| 1         | 10 \| 1           | 10 \| 1   | 14 \| 3     |
| try_alloc_u8_overaligned         | 10 \| 1         | 10 \| 1           | 12 \| 1   | — [^1]      |
| try_alloc_u32                    | 12 \| 1         | 11 \| 1           | 14 \| 2   | 16 \| 3     |
| try_alloc_u32_aligned            | 10 \| 1         | 10 \| 1           | 12 \| 1   | — [^1]      |
| try_alloc_u32_overaligned        | 10 \| 1         | 10 \| 1           | 12 \| 1   | — [^1]      |
| try_alloc_big_struct             | 21 \| 1         | 20 \| 1           | 21 \| 2   | 23 \| 3     |
| try_alloc_big_struct_aligned     | 19 \| 1         | 19 \| 1           | 19 \| 1   | — [^1]      |
| try_alloc_big_struct_overaligned | 19 \| 1         | 19 \| 1           | 19 \| 1   | — [^1]      |
| try_alloc_u8_slice               | 37 \| 8         | 38 \| 8           | 41 \| 9   | 39 \| 10    |
| try_alloc_u8_slice_overaligned   | 39 \| 8         | 38 \| 8           | 42 \| 9   | — [^1]      |
| try_alloc_u32_slice              | 54 \| 17        | 57 \| 17          | 61 \| 19  | 56 \| 19    |
| try_alloc_u32_slice_aligned      | 52 \| 17        | 56 \| 17          | 59 \| 18  | — [^1]      |
| try_alloc_u32_slice_overaligned  | 54 \| 17        | 53 \| 17          | 57 \| 18  | — [^1]      |

<!-- try alloc table end -->

</details>

### Allocator API

The following cases benchmark the `Allocator` trait implementations. 

<!-- allocator_api table start -->

| name                      | bump-scope (up) | bump-scope (down) | bumpalo  | blink-alloc |
|---------------------------|-----------------|-------------------|----------|-------------|
| allocate                  | 14 \| 1         | 11 \| 1           | 12 \| 2  | 14 \| 3     |
| grow_same_align           | 19 \| 2         | 18 \| 2           | 24 \| 2  | 18 \| 4     |
| grow_smaller_align        | 19 \| 2         | 18 \| 2           | 24 \| 2  | 18 \| 4     |
| grow_larger_align         | 19 \| 2         | 18 \| 2           | 16 \| 2  | 18 \| 3     |
| shrink_same_align [^2]    | 11 \| 2         | 13 \| 2           | 12 \| 1  | 5 \| 1      |
| shrink_smaller_align [^2] | 11 \| 2         | 13 \| 2           | 12 \| 1  | 5 \| 1      |
| shrink_larger_align [^2]  | 11 \| 2         | 13 \| 2           | 5 \| 1   | 18 \| 3     |
| deallocate                | 6 \| 1          | 6 \| 1            | 7 \| 1   | 6 \| 2      |
| deallocate_non_last       | 5 \| 1          | 4 \| 1            | 5 \| 1   | 6 \| 2      |

<!-- allocator_api table end -->

The allocator api benchmarks above use a statically known `Layout`. Consumers of allocators don't necessarily use their allocator in a way that makes the `Layout` or even just the alignment statically known to the `Allocator` methods. For instance `Vec::push` doesn't[^3].

If the layout is not statically known then the compiler can not do as many optimizations:

<!-- black_box_allocator_api table start -->

| name                                | bump-scope (up) | bump-scope (down) | bumpalo   | blink-alloc |
|-------------------------------------|-----------------|-------------------|-----------|-------------|
| black_box_allocate                  | 15 \| 1         | 12 \| 1           | 29 \| 5   | 19 \| 3     |
| black_box_grow_same_align           | 25 \| 2         | 58 \| 10          | 84 \| 15  | 31 \| 6     |
| black_box_grow_smaller_align        | 25 \| 2         | 58 \| 10          | 88 \| 15  | 31 \| 6     |
| black_box_grow_larger_align         | 25 \| 2         | 58 \| 10          | 66 \| 13  | 60 \| 11    |
| black_box_shrink_same_align [^2]    | 13 \| 2         | 56 \| 10          | 52 \| 10  | 23 \| 3     |
| black_box_shrink_smaller_align [^2] | 13 \| 2         | 50 \| 8           | 46 \| 8   | 23 \| 3     |
| black_box_shrink_larger_align [^2]  | 13 \| 2         | 56 \| 10          | 15 \| 2   | 60 \| 11    |
| black_box_deallocate                | 6 \| 1          | 6 \| 1            | 7 \| 1    | 6 \| 2      |
| black_box_deallocate_non_last       | 5 \| 1          | 4 \| 1            | 5 \| 1    | 6 \| 2      |

<!-- black_box_allocator_api table end -->

### Scopes, Checkpoints, Reset

- **`create_scope`** —  constructs a scope (`bump-scope`'s `begin_scope()`)
- **`drop_scope`** —  drops a scope (dropping a `Bump` created by `bump-scope`'s `begin_scope()`)
- **`checkpoint`** —  constructs a checkpoint
- **`reset_to`** —  resets to a given checkpoint
- **`reset`** —  resets the bump allocator after allocating a `u32`

<!-- scopes table start -->

| name         | bump-scope (up) | bump-scope (down) | bumpalo  | blink-alloc |
|--------------|-----------------|-------------------|----------|-------------|
| create_scope | 14 \| 0         | 14 \| 0           | —        | —           |
| drop_scope   | 12 \| 3         | 12 \| 3           | —        | —           |
| checkpoint   | 3 \| 0          | 3 \| 0            | —        | —           |
| reset_to     | 7 \| 2          | 7 \| 2            | —        | —           |
| reset        | 28 \| 5         | 27 \| 5           | 23 \| 2  | 26 \| 3     |

<!-- scopes table end -->

[^1]: `blink-alloc` does not support setting a minimum alignment
[^2]: the shrink implementations differ a lot, `bump-scope` always tries to shrink the allocation, `bumpalo` only shrinks if it can do so with a `copy_nonoverlapping` and `blink-alloc` does not shrink allocations unless required due to alignment
[^3]: tested here: <https://github.com/bluurryy/is-layout-statically-known-to-allocator>

## Reproducing

Install [Valgrind] and [gungraun-runner].

Then run the benchmark and update the tables with
```sh
cargo +stable bench --bench bench -- --save-summary=json --parallel
cargo +stable run
```

[Valgrind]: https://gungraun.github.io/gungraun/latest/html/installation/prerequisites.html
[gungraun-runner]: https://gungraun.github.io/gungraun/latest/html/installation/gungraun.html#installation-of-the-benchmark-runner