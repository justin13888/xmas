# snowflake@v1 — notes

Concept: an honest physical model. Reiter's local cellular automaton (2005) on a hex grid of radius 80: vapour diffuses (α), receptive cells collect (γ), background density β. The crystal grows for ~14 s (steps per tick adapt to a target radius curve, max 24 steps/tick), turns slowly, holds 5 s, melts from the newest ice inward, and the next flake starts with new parameters. Colour comes from freeze order (new ice white → old ice blue) with faint growth rings. The CA resolution is fixed and independent of the terminal, so a resize never restarts it.

## Round 1
Looked at: out/snowflake/r0/sheet.png (seeds 1–6 × t = 2, 5, 8, 12, 16).
Better than expected: genuinely crystal-like dendrites with side branches; the growth arc reads within 8 s; seeds differ.
Weak:
1. Arms are clipped, both by the frame and by the render bounding box. Bug: in my axial mapping a hex at distance R lies at 1.5R crystal units, not 0.87R, so the scale and extent were wrong.
2. Variety is mostly "stellar dendrite" in different widths; plates/sectored forms don't show up.
Change:
1. Scale so 1.5R spans 46 % of the short side; extent = 1.5 × radius × scale.
2. Render each preset deliberately and widen the parameter table (see round 2).

## Round 2
Looked at: out/snowflake/r1/sheet.png (seeds 1–8 × t = 3, 7, 12), r1/…s7_t012.png (braille, full res); metrics over 8 seeds.
Better: fits the frame now. Two new presets (from a headless probe, `cargo run -p piece-snowflake --example presets -- α,β,γ …`) add broad sectored plates and fern arms. Across 8 seeds: stellar, fern, plate, and star-plate forms. At full res the braille dots show ridges and sector lines, which is beautiful.
Weak:
1. CPU 11.7 % at 100x60 during growth (> 10 %).
Change:
1. CA: padded grid (constant neighbour offsets, no bounds checks), cells pre-sorted by distance (active disc = prefix), receptive flags maintained incrementally. Render: 2 diagonal sub-samples instead of 4. Result: 8.5 % peak (growth only; hold/melt ≈ render cost only).

## Round 3
Looked at: out/snowflake/r2/arc.png (seeds 2, 4 × t = 13…28: hold, melt, gap, regrowth).
Weak:
1. The melt erodes newest-ice-first, so it reads as the growth played backwards (a rewind), not melting.
Change:
1. Melt = the crystal drawn into a layer that blurs progressively (radius ∝ melt) and fades (1 − melt²); thin new tips erode only slightly (≤ 30 % of age).
Result (out/snowflake/r3/melt.png): sharp → soft → dissolving glow → dark → the next seed crystal. Calm.

Verdict: the strongest single still frame of all the attempts, and an honest physical model. Every flake differs (8 jittered presets spanning dendrites, ferns and plates). The 10 s clip shows a dot growing into a full crystal. CPU 8.5 % peak while growing. Note: the "nearly empty" metric warning is the 1.5 s gap between flakes, which is intended.
Round 3b: metrics flagged a flash (5.8 %) at the melt start. Stepping the blur radius 0→1→2 popped whole regions of braille dots. Now a continuous cross-fade from the sharp layer to one fixed-radius blurred copy: flash 0.69 %, motion ≤ 0.13/s.
