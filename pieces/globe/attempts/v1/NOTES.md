# globe@v1 — notes

Concept: glossy baubles (diffuse shading, rotating gold cap, specular glint) drop into a snow globe, bounce and settle in the bowl (engine circle physics + a spherical container constraint), while snow swirls in liquid drag. Any key, or every 45–70 s, shakes the globe (scripted at 8 s in the clip).
The brief predicted: "likely to lose". Judge it honestly against a replay test.

## Round 1
Looked at: out/globe/r0/sheet.png (seeds 1–2 × t = 1…25), r0/…t007.png.
Better: the physics is convincing (bounces, stacking, rolling caps); the glass rim and highlight read as a sphere.
Weak:
1. The snow never settles (sinks too slowly), so the shake has nothing to reveal. Snow is everywhere at all times.
2. The settled-snow drift renders as a hard white arc around the baubles.
3. 7–11 small baubles pile up like a gumball machine (kitsch). The warm bokeh is a muddy brown blob.
Change:
1. Snow sinks ~2.5× faster and comes to rest on the bowl, so the globe clears between shakes.
2. Drift: a soft, dim mound (snow at 35 %) instead of a white arc.
3. 4–7 larger baubles; bokeh tiny and faint.

## Round 2
Looked at: out/globe/r1/sheet.png (seeds 1–3 × t = 3…40).
Better: fewer, larger baubles read as ornaments, not gumballs; the globe clears between shakes.
Weak:
1. The bright white arc isn't the drift. It's settled motes pinned on the clamp circle, drawn as a hard line.
2. The scripted shake at 8 s barely registers: snow can't re-suspend (it's clamped), and the bauble kick is damped within frames.
3. The two bokeh dots now read as dust inside the glass.
Change:
1. Motes that reach the bottom come to rest and join the drift. The mound height ∝ settled count (soft, dim); they aren't drawn individually.
2. A shake re-suspends every settled mote (a visible flurry), and the bauble kick is ×1.6.
3. No bokeh.

## Round 3
Looked at: out/globe/r2/shake.png (seeds 1–2 × t = 7.9…20). Tooling fix this round: `frames`/`sheet`/`diffsheet` now replay `Meta::clip_events` by default (`--no-events` to disable), so sheets show exactly what the recorded clip shows. Before this, the scripted 8 s shake was invisible in sheets.
Better: the shake is now a real event. Baubles fly and tumble, the drift lifts into a swirling vortex (curl noise), and everything resettles within ~12 s. Metrics clean (luma ≤ 0.12, 1.4 % CPU).
Replay test (honest):
- First viewing: the drop and shake are fun, physical, tactile.
- Second viewing: same structure every time (drop → pile → shake → pile). Seeds only change colours and pile order. Nothing new to discover.
- Idle: a static still life between shakes, and an *automatic* shake every ~60 s is a jolt, the opposite of calm.
- Still frame: "ornaments in a glass bowl" is closer to a product shot / kitsch than to the brief's quiet night.

Verdict: loses, as predicted. Keep it archived as an interactive toy (`xmas globe`), not as a promoted piece.

## Archived (2026-11-14)
Lost the selection (ranked 6/6): it fails the replay test, its idle is a static still life with jolting auto-shakes, and it carries a kitsch risk. Still runnable as an interactive toy: `xmas globe` (any key shakes).
