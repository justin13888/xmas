# fireplace@v1 — notes

Concept: a stone hearth in a dark room, built to be left burning. Procedural flames: scrolling, domain-warped noise inside a per-column height envelope, through a heat ramp (ember → orange → amber → pale core). Logs with breathing ember cracks, a coal bed, buoyant sparks, and room light from a smoothed flicker term (never strobes).
Arc: embers → flames catch (~5–7 s) → scripted pop at 6.5 s → the room warms. Idle: intensity drifts over minutes, pops every 10–40 s, a log settles every ~3–5 min (spark shower + flare).

## Round 1
Looked at: out/fireplace/r0/strip.png (t = 1…20), r0/…t010.png.
Better: the kindling arc reads clearly; the brick surround and mantle are cosy.
Weak:
1. A blown-out pale bar at the flame base (heat saturates below the base line) hides the logs entirely. Flames are drawn on top of the logs.
2. Flames are cloud-like blobs: noise is isotropic, so there are no tongues.
3. The top 45 % of the portrait frame is flat, lit brown: dead space with no focal contrast.
Change:
1. Heat → 0 below the log line. Draw order: flames → logs (dark silhouettes with glowing cracks) → coals in front.
2. Flame noise stretched vertically (×3) with sharper falloff, so tongues detach.
3. Darker room (stronger falloff). A small window above the mantle shows the cool night with slow snow, a warm/cool contrast (palette + night blue, 7 colours).

## Round 2
Looked at: out/fireplace/r1/…t010.png.
Better: real flame tongues; logs read as dark shapes in front; the window adds a lovely cool counterpoint and depth.
Weak:
1. Window snow is too dense and bright, so it competes with the fire. The window blue is a bit loud.
2. The wall is a flat brown haze with no texture and no falloff into the corners.
3. The logs are dark slabs; nothing says "round log".
Change:
1. Window snow ÷2 and dimmer; window blue darker.
2. Wall: subtle plaster noise and a vignette toward the corners.
3. A warm rim light along each log's upper edge, ∝ fire light.

## Round 3
Looked at: out/fireplace/r2/sheet.png (seeds 1–3 × t = 2…30), r2/…t012.png.
Better: cosy and warm; tongues lick up with sparks; the log rim light reads; the room falls off into dark corners; the window snow is quiet.
Weak:
1. Seeds look nearly identical, and the window snow is *exactly* the same in every seed (unseeded hash), a determinism-with-no-variety bug.
2. The mantle shelf is empty: a long dark line with nothing to catch the light.
Change:
1. Seed the window snow; seeded window width and stone warmth.
2. 1–3 seeded mantle objects (a lit candle with a tiny flame, a jar with a pine sprig, a small vase), as silhouettes rim-lit from below.
Result (out/fireplace/r3): seeds differ in mantle objects (candle / sprig jar / vase), window width, stone warmth, and log layout. Metrics all within guard-rails: mean luma ≤ 0.10, lit chroma 0.084 (fire is the most saturated piece, still under 0.09), motion ≤ 0.11/s, 3.8 % CPU, 22 KB/frame.

Verdict: very good to leave running: calm, warm, never repeats exactly; pops and settles keep it alive. The single still frame is cosy but conventional ("a fireplace"). Less surprising than snowflake or aurora, and the 10 s arc (kindling) is gentle rather than striking.
