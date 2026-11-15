# village@v1 — notes

Concept: cabins on three parallax layers of snowy hills. Dusk deepens to night while windows light one by one; chimney smoke bends with the wind; gentle snow. Idle: lights flip occasionally, gusts bend the smoke, a lantern walker every few minutes (scripted at 5 s in the clip).

## Round 1
Looked at: out/village/r0/sheet.png (seeds 1–2 × t = 1…30), r0/…t010.png.
Better: the window-lighting arc works and the dusk → night sky shift reads; smoke bends.
Weak:
1. The hills are bright, flat grey, a large low-contrast area that reads as daytime, not a moonlit night.
2. Cabins sit in even rows of near-identical sprites: clip-art / video-game postcard. Kitsch risk.
3. Nothing between the houses; there's no depth cue apart from scale.
Change:
1. Night-blue snow, much darker, with a thin moonlit crest along each hill line.
2. Varied cabins: roof pitch, two-storey variants, a few skewed spacings.
3. Pines scattered between cabins on every layer (silhouettes, snow-tipped on the near layer).

## Round 2
Looked at: out/village/r1/…t010.png.
Better: it's a night now; the pines give depth and break up the rows; the two-storey cabins add variety.
Weak:
1. The hills are almost flat, so the moonlit crests become straight dashed horizontal lines that read as fences.
2. The pines are thin, like cypresses.
3. Window spill on the snow mixes orange into blue → muddy pink rectangles.
Change:
1. Hill amplitude ×2 at lower frequency; crest alpha 0.5 → 0.22.
2. Pine width ×1.5.
3. Spill smaller and fainter; no ground glow on the far layer.

## Round 3
Looked at: out/village/r2/sheet.png (seeds 1–3 × t = 2, 6, 10, 40), r2/…t010.png. Metrics now within guard-rails (luma ≤ 0.15, lit ~4 %).
Better: rolling hills with thin moonlit crests; layouts differ well across seeds (sparse hamlet vs dense row); the window arc lands by 6–10 s; smoke drifts nicely.
Weak:
1. The upper ~55 % is empty, evenly snowy sky. The frame has no focal point beyond the windows, and it feels generic.
Change:
1. Lift the village (layer bases 0.55 / 0.68 / 0.84) and add a soft, discless moon-glow behind the far ridge (a gradient, not an object), so the sky has light falling toward the houses.
Result (out/village/r3/…s3_t010.png): the village sits higher; the moon-glow gives the sky a soft light source; smoke rises through it. Metrics clean (luma ≤ 0.15, chroma p99 0.055, 1.5 % CPU, 9 KB/frame).

Verdict: pleasant, calm, varied layouts. But as a standalone it's essentially a skyline. Its best ingredients (lit windows, chimney smoke) are small, and the still frame is a gentle postcard rather than a striking image. The brief says: "if it only works as a skyline, fold it into piece 1". Candidate for folding into aurora as an alternate foreground (cabins + smoke under the aurora).

## Archived (2026-11-14)
Lost the selection (ranked 5/6). As a standalone it's a gentle postcard; its best ingredients are small details. Per the brief and the human review, it was **folded into aurora@v2**: about half of all aurora seeds now show a hamlet (cabins, windows lighting during the arc, chimney smoke in the shared wind). Still runnable: `xmas village`.
