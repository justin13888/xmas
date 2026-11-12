# snowtree@v1 — notes

Concept: snow falls in the dark but settles only on an invisible tree, which appears flake by flake. Then lights bloom bottom-up, the star kindles, the tree glows, a gust shakes the snow off, and a new tree (height, tiers, lean, droop) begins.
Timeline (loops): reveal 7.5 s → lights 4.5 s → glow 28 s → shake 4 s → rest 2.5 s. Any key (or `Event::Shake`) during lights/glow triggers the shake early.

## Round 1
Looked at: out/snowtree/r0/strip.png (t = 1…13), t = 12 in braille and in half mode.
Better than expected: the reveal reads as "a tree made of snow" immediately; star and lights land within 13 s.
Weak:
1. The reveal is too fast and dotty. Splashes are big round blobs (polka dots); the silhouette is complete by ~3 s and nothing happens from 3 to 7 s.
2. Braille mode: the 2-colours-per-cell limit turns warm glows into blocky mush. Half-block renders the same frame with smooth glows and still-crisp snow edges.
3. Too many lights, too big, too orange: the tree is covered in orbs (kitsch).
Change:
1. Mode → half.
2. Smaller (r 0.9u), weaker (0.35) splashes and a lower stick probability, so the silhouette builds across the full 7.5 s.
3. Half the lights, smaller halos; mostly warm white-gold, some amber, rare red.

## Round 2
Looked at: out/snowtree/r1/strip.png (seeds 1–2), r1/…t013.png.
Better: the lights are calm and sparse now, the star reads, and half mode is smooth.
Weak (overcorrected):
1. The reveal is too weak: by 7 s there's only a faint dotted outline, so the "tree made of snow" payoff is lost.
2. The dark-green pine fill dominates once lit. It reads as a generic clip-art cutout instead of a tree of snow and light.
3. Background snow is dense and uniformly bright, competing with the silhouette.
Change:
1. Middle ground: stick 0.7, splash r 1.1u / 0.45; interior catch 0.12, so needles fill in with texture over time.
2. Pine fill down to a faint ghost (0.35), visible only where lights glow.
3. ~30 % fewer atmospheric flakes, with far flakes dimmer.

## Round 3
Looked at: out/snowtree/r2/strip.png, r2/…t006/t013.png.
Weak:
1. Still too sparse. A flux estimate shows why: ~40 sticky flakes over the tree, taking ~7 s to cross the screen, gives ~6 hits/s, i.e. ~45 hits for the whole reveal. The silhouette needs ~300.
2. Each hit makes a 5-pixel "+" cross. Very visible, not snow-like.
3. The tree is still mostly dark green once lit, not white.
Change:
1. A "builder" snowfall during the reveal: ~150 extra flakes that spawn above the tree and fall a little faster. It reads as the snowfall thickening while the tree forms (~40 hits/s).
2. A hit on a top surface spreads sideways along that branch surface (±3u, following the surface ±1 row): little lines of snow. Interior hits are single grains.
3. Snow shading: brighter surfaces; interior grains a softer blue-white.

## Round 4
Looked at: out/snowtree/r3/strip.png, r3/…t013.png.
Better: the reveal is now readable and progressive. Tier outlines appear piece by piece from 1 s to 7 s, and the builder snowfall reads as "snow thickening".
Weak:
1. Only the outer slopes catch snow (the tiers overlap, so inner tier tops are hidden in the union mask). The result is a thin line drawing with a dark empty body, not a snowy tree.
2. Once lit, the body is a flat dark-green fill.
Change:
1. Branch shelves: 3–5 drooping curves per tier inside the canopy, with small noise gaps, also catch snow (catch 1). Snow builds as layered branches.
2. Pine ghost 0.35 → 0.22.

## Round 5
Looked at: out/snowtree/r4/sheet.png (seeds 1–3 × t = 2…30), r4/…t013.png.
Better: the shelves make it read as a snowy pine with layered branches; reveal → lights → star lands by 13 s; seeds differ (tier count, height, droop, lean).
Weak:
1. Shelf snow is a 1-px dashed line: thin and "dashy" rather than fluffy.
2. The reveal could be a touch denser by 7 s so the 10 s clip lands the silhouette before the lights.
Change:
1. Snow builds up: a deposit on a full surface pixel overflows to the pixel above (snow sits on top), giving 1–2 px soft ridges.
2. Builder flux ×1.3.

## Round 6
Looked at: out/snowtree/r5/sheet.png (incl. the shake at 40.5–47 s); metrics over 50 s.
Better: snow ridges sit on the shelves; the silhouette is clear by 7 s; the full arc lands in 13 s.
Weak (metrics): motion up to 1.6/s, flash 15.7 %: the shake is a violent blizzard, against the brief ("slow, no flashing").
Weak (visual): when a new cycle starts, all builders spawn at once, making a dense band of flakes at the top (t = 47).
Change:
1. Gentle shake: gust 70u → 26u, released snow drifts at 6–20u/s, release spread over 5 s instead of 2.4 s.
2. Builders ramp in over the first 2.5 s of the reveal, spawning across the full height above the tree.
Tooling added this round: `metrics` now reports *when* the worst motion/flash happens. The flash metric is now area-based (luma box-averaged over blocks ≈ 1/30 of the frame width, as in WCAG), so a field of small moving flakes counts as motion, not flashing.
Found: the worst moment was the shake (seed 3, 44.25 s), a cloud of thousands of bright loose grains. Snow now mostly vanishes into the dark; 30 % becomes faint, fast-fading grains.
After: flash max 0.19 %. Motion mean 0.21/s, peak 0.42/s, only during the reveal snowfall (the builders *are* the reveal), so that's an accepted, documented exception.

Verdict: the concept lands. The silhouette builds by 6–9 s, lights bloom bottom-up, and the star kindles at ~12 s. Different trees per seed and per cycle. Idle (28 s glow) is calm, with gentle breathing and an upward shimmer. Weakest point: during the glow phase, the snow shelves are thin and the body is mostly dark green with round lights. Charming, but closer to a conventional tree than the reveal promises.
