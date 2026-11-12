# Decisions log

Newest at the bottom. Format: **date: decision.** Why.

## 2026-11-11: Scaffold

- **Attempts are versioned modules, not crates.** `pieces/<name>/attempts/vN/piece.rs` is included into the piece crate with `#[path]` and registered as `name@vN`. One crate per piece (as the brief asks) without N× compile units. Every attempt stays runnable and diffable (`xtask diffsheet aurora@v1 aurora@v2`).
- **Piece trait: `draw(&self)` and a fixed 60 Hz tick.** The brief's `update(fixed_dt)` is kept, but `dt` is a constant inside `Tick { tick, dt }`. Rendering at `--fps` uses an accumulator; the recorder steps exactly 2 ticks per 30 fps frame, so live and recorded output are the same function of the tick count. `draw(&self)` can't mutate state, so screenshots and re-renders are free of side effects. Added `resize(size)`, and `on_event(Event)` instead of a raw key, so recordings can script `Shake` / `Trigger("…")`.
- **One shared encoder (WYSIWYG).** `Canvas` (RGBA f32 sub-pixels) → `encode` (half / braille / ascii) → `CellFrame` (char, fg, bg). The terminal diff renderer and the headless rasterizer both consume `CellFrame`, so the PNGs used for critique are exactly what a terminal shows, including the 256-colour fallback.
- **Rasterizer draws block and braille cells geometrically.** It needs no font for those modes: crisp pixel-art look, identical on every machine. The embedded JetBrains Mono (OFL, licence at `crates/recorder/assets/fonts/OFL.txt`) is used only for ASCII-mode glyphs, contact-sheet labels, and title overlays.
- **Golden tests compare within a tolerance, not by exact hash.** `sin`/`exp`/`powf` come from the platform libm and differ in the last ulp between glibc and macOS, so exact hashes would make cross-OS CI flaky. Goldens are small 8-bit PNGs compared within ≤ 2/255 per channel and ≤ 0.1 % differing pixels; the exact hash is printed for same-machine refactor checks.
- **Dependencies.** crossterm (terminal), libc (SIGTERM/SIGHUP; already a transitive dependency of crossterm), png (instead of `image`, which pulls in a dozen codecs), fontdue (font rasterizing), and toml + serde for sequence files, in the recorder only (hand-parsing TOML isn't worth the bugs). CLI argument parsing is hand-rolled. No clap.
- **Anti-banding.** Dark gradients band badly after Instagram re-encodes. The rasterizer adds ±0.5 LSB blue-noise-like dither when quantizing to 8 bit. The x264 settings `-preset slow -crf 16 -profile:v high -pix_fmt yuv420p -movflags +faststart` keep enough bits for IG to start from.
- **Camera = viewport, no zoom.** Zooming breaks the cell grid and the pixel-art look. A clip can render the piece at a larger virtual size and pan an eased viewport over it.
- **Branch.** Work happens on `master` with local commits only (user decision).
