# Zig feasibility spike

Time-boxed. Question: is Zig a net win for this project, either (a) for writing effects or (b) for cross-compiling release binaries via `cargo-zigbuild`?

**Pinned:** Zig **0.17.1** (the latest stable on 2026-11-14), cargo-zigbuild **0.24.1**, both in `experiments/zig/mise.toml`. `build.zig.zon` also sets `minimum_zig_version = "0.17.1"`. The spike lives in `experiments/zig/`, which is excluded from the workspace (`exclude = ["experiments"]`) and from CI.

## (a) An effect in Zig: the Reiter snowflake CA

`experiments/zig/src/reiter.zig` is a line-for-line port of the optimised Rust `Crystal` (padded hex grid, distance-sorted cells, incremental receptive flags), exported through a C ABI (`xz_new`, `xz_step`, `xz_radius`, `xz_frozen_at`, `xz_free`). `build.zig` builds a static library. A separate Rust crate (`experiments/zig/rust`) runs `zig build` from `build.rs`, links the archive, wraps it safely, and has a `compare` binary.

| | Rust (in-tree) | Zig 0.17.1 |
|---|---|---|
| Lines (CA only) | 128 | 174 (+26 `build.zig`, +20 `build.rs`, +39 FFI wrapper) |
| Output | — | **bit-identical** `frozen_at` on 4 parameter sets × 1500 steps |
| CPU time, 4 × 1500 steps (`perf stat -r 5`, task-clock) | 474 ms ± 1.2 % | 436 ms ± 1.5 % (**−8 %**) |
| Code size | — | `xz_step` 2.1 KB + `xz_new` 1.9 KB of text; the 2.2 MB archive is mostly bundled compiler_rt, which the linker drops |
| Cold build | part of the normal `cargo build` | **299 s wall / 103 s CPU** (empty global cache: builds the build runner + compiler_rt; host at load ≈ 90) |
| Warm build | — | 0.08 s (cached) |
| Tooling | rustfmt, clippy, tests, goldens | `zig build test`; a second toolchain to pin, install and cache in CI |

Compile errors hit (the spike's "API churn" counter):

1. `build.zig.zon`: **invalid fingerprint**. Since 0.14 the package manifest needs a `fingerprint` that Zig derives from the package name; the compiler prints the value to use. This is packaging churn, not code.
2. Link failure (`R_X86_64_64 … recompile with -fPIC`): Rust links PIE executables, so the Zig module needs `.pic = true`. This is integration, not churn.

Zero errors in the Zig source itself. The 0.15+ APIs I wrote against (`std.ArrayList(T)` with `.empty` and per-call allocators, `b.addLibrary` + `b.createModule`, `std.mem.sort`) held in 0.17.1. Note the obvious risk: I deliberately avoided `std.io` (the area that churned hardest in 0.15) because the effect needs no I/O. A spike that touched files or the terminal would likely have hit more.

### Verdict (a): **no-go**

- The win is real but small: −8 % CPU on a kernel that's ~1 ms/frame. The snowflake's frame time is dominated by drawing (it was 7:1 draw:update before optimisation), so this buys ≈ 1 % of a core.
- The costs are structural: a second pinned toolchain, a `build.rs` that shells out to it, a 5-minute cold build per CI cache miss, `unsafe` FFI, two copies of the algorithm to keep in sync, and a pre-1.0 package format that already broke the manifest once.
- Bit-identical output is a nice finding: the same float operations in the same order give the same results across the two compilers. Nothing in this repo needs a second language to get it, though.

The spike stays in `experiments/zig/` for reference. Nothing in the default build depends on it.

## (b) cargo-zigbuild for release cross-compilation

CROSS_RESULTS

## Overall

**No-go for Zig as an effect language. GO_LINE**
