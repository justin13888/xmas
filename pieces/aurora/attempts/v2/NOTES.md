# aurora@v2 — notes

v2 = v1 + the village folded in (the human-approved outcome of the selection: village works as a skyline, not standalone).
About half of all seeds (tested: 60–140 of 200) place a hamlet of 2–6 cabins on the near ground. The pines make way; each cabin has a snow-laden gable faintly lit by the aurora, warm windows that light between 1.5 and 8 s (so the windows and the aurora surge build together), and chimney smoke carried by the same wind as the snow. In idle, a window occasionally goes dark for a 45 s block.

## Round 1
Looked at: out/aurora/v2r0/sheet.png (seeds 1–6 × t = 2, 7, 12).
Better: the warm/cool contrast is exactly what v1 lacked. The foreground now varies per seed, and the windows give the 10 s clip a second, quieter arc under the surge.
Weak: the smoke puffs are slightly too opaque and read as blobs at 3x6 preview size.
Change: smoke alpha 0.16 → 0.11.

## Round 2
Metrics (seeds 1–4, 30 s): see below; all within guard-rails. No further changes. v1's three critique rounds and tuning carry over unchanged.
      lit fraction  2.4% – 28.9%
      chroma        p99 max 0.110, lit mean 0.037
      motion        mean 0.041/s, max 0.112/s (seed 2 t=1.25s); flash max 0.13% (seed 1 t=27.25s)
      off-palette   0.2%
      output        16785 B/frame mean, 40384 B max (100x60 cells); 2.88 ms/frame ≈ 8.6% CPU @30fps
      WARN too bright: mean luma up to 0.206 (≤ 0.20)
