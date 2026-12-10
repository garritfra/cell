# Benchmarks

Benchmarks live in `crates/cell-sheet-core/benches/core.rs` and use
[criterion](https://github.com/bheisler/criterion.rs).

## Running

```sh
# Full suite
cargo bench -p cell-sheet-core

# Single benchmark by name
cargo bench -p cell-sheet-core -- csv_load_100k
```

HTML reports are written to `target/criterion/` after each run.

## Suite

| Benchmark | What it measures |
|---|---|
| `csv_load_100k` | `read_csv` on a 100 000-row × 26-col in-memory CSV |
| `formula_recalc_10k` | `recalculate` on 10 000 independent formula cells (each `=A{n}+1`); stresses topological sort and eval throughput |
| `formula_recalc_10k_warm` | Repeated recalculation of the same sheet, without sheet clones or their destruction |
| `formula_setup_10k` | Parse, cache, and register dependencies for 10 000 formulas with the same relative structure |
| `mark_dirty_chain` | BFS dirty propagation on a 1 000-cell linear dependency chain |
| `recalculate_wide_dag` | Topological sort on 1 000 cells all referencing a single source cell |
| `range_sum_10k` | `SUM(A1:A10000)` parse and evaluation |
| `range_dependencies/register/{rows}` | Register `SUM(A1:A{rows})` in a new sheet and dependency graph |
| `range_dependencies/mark_dirty_disjoint/{count}` | Propagate one edit with `count` disjoint rectangular ranges in the reverse index |

## Results

Fill in this table locally after running the suite. Include your machine
spec and the date so results are comparable across PRs.

| Benchmark | Mean | Machine | Date |
|---|---|---|---|
| csv_load_100k | 444 ms | Apple M4 Pro / macOS 26.4.1 | 2026-04-28 |
| formula_recalc_10k | 5.78 ms | Apple M4 Pro / macOS 26.4.1 | 2026-04-28 |
| mark_dirty_chain | 74.9 µs | Apple M4 Pro / macOS 26.4.1 | 2026-04-28 |
| recalculate_wide_dag | 438 µs | Apple M4 Pro / macOS 26.4.1 | 2026-04-28 |
| range_sum_10k | 594 µs | Apple M4 Pro / macOS 26.4.1 | 2026-04-28 |

## AST cache comparison

Measurements on 2026-12-10 used an Apple M4 Pro with 24 GB RAM and macOS 27.2.1.
These measurements predate the merge of first-class range dependencies from `main`.
The table shows Criterion estimates and confidence intervals.

| Implementation | `formula_recalc_10k` |
|---|---|
| Original parser on each recalculation | 4.92 ms (4.86–4.96 ms) |
| Per-cell cache without shape reuse | 3.38 ms (3.21–3.55 ms) |
| Structural cache | 3.53 ms (2.95–4.36 ms) |

The per-cell experiment disabled shape matching in `FormulaCache::intern`.
It kept the other cache bookkeeping, so it does not represent a minimal `Box<Expr>` implementation.
The original run used 10 samples and a two-second measurement window.
The per-cell run used 20 samples and three seconds.
The structural run used 30 samples and five seconds.

The cached intervals overlap. These runs do not establish an additional speed benefit from shape reuse.
The structural cache instead reduces retained ASTs for copied formulas.
A regression test confirms that 10 000 translated `=A{n}*B{n}` formulas retain one AST.
This count does not measure total memory use. Each formula still needs its raw text and cache bookkeeping.

The structural run also measured:

| Benchmark | Estimate | Confidence interval |
|---|---|---|
| `formula_recalc_10k_warm` | 2.54 ms | 2.36–2.86 ms |
| `formula_setup_10k` | 10.52 ms | 9.50–11.83 ms |
| `recalculate_wide_dag` | 258 µs | 250–270 µs |

For comparison, the original `recalculate_wide_dag` run measured 406 µs (404–407 µs).
Several cached runs had large outliers. Repeat these measurements before you use small differences to choose an implementation.

```sh
cargo bench -p cell-sheet-core --bench core -- 'formula_recalc_10k|formula_setup_10k|recalculate_wide_dag' --sample-size 30 --warm-up-time 2 --measurement-time 5
```

## First-class range dependencies

The graph stores each range as one dependency edge and one reverse-index node.
The reverse index uses an AVL tree with two-dimensional bounds for each subtree.
Insertions and removals take O(log n) time for n range edges.
Point queries skip subtrees whose bounds do not contain the changed cell.
Queries can still take O(n) time when many subtree bounds overlap the query position.

Topological sorting queries the index at formula positions only.
It does not enumerate the cells inside ranges.
Overlapping ranges and direct references count each formula predecessor once.
Formula evaluation still visits range cells and is unchanged.

The dirty-propagation benchmark resets the affected formula before each edit.
Thus, each iteration includes propagation rather than a return from an already-dirty formula.

Local measurements on Apple M4 Pro / macOS 27.2.1, 2026-12-10:

| Range rows | Expanded graph: registration | First-class range: registration |
|---|---|---|
| 1,000 | 97.8 µs | 638 ns |
| 10,000 | 819 µs | 700 ns |
| 100,000 | 10.8 ms | 648 ns |

| Disjoint ranges | First-class range: dirty propagation |
|---|---|
| 1,000 | 106 ns |
| 10,000 | 116 ns |
| 100,000 | 126 ns |

These are local point estimates, not CI thresholds.
The expanded baseline used 10 samples and a one-second measurement period.
The first-class range run used 30 samples and a two-second measurement period.
Both runs used a one-second warm-up period.

Run the range benchmarks:

```sh
cargo bench -p cell-sheet-core --bench core -- range_dependencies --sample-size 30 --measurement-time 2 --warm-up-time 1
```
