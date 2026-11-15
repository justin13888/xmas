# Zig spike (excluded from the workspace and CI)

The Reiter snow-crystal CA from `pieces/snowflake`, ported line-for-line to Zig 0.17.1, built as a C-ABI static library by `build.zig`, and linked from Rust (`rust/`).

```sh
cd experiments/zig
mise install                       # Zig 0.17.1 + cargo-zigbuild 0.24.1 (pinned in mise.toml)
mise exec -- zig build test        # Zig unit test (six-fold symmetry)
cd rust && mise exec -- cargo run --release --bin compare   # Rust vs Zig: identical output? timings
```

Verdict and numbers: [docs/zig.md](../../docs/zig.md).
