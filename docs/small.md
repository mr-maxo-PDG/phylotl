# Small life, trails and seeps

Life far smaller than a person, on every surface, and the water that feeds it. Code: `src/small.rs`, `src/crawl.rs`, `src/seep.rs`, drawn by `src/miniature.rs`.

## Small growth

- **Sorts:** 11 to 19 in a world, each with a growth habit, a height (0.9 to 13 cells, small ones more often), a tip (bare, bead, blade, cap or star), and what it lives on: soil, rock or wood, light or dark, wet or dry, in air or under water.
- **Every home is wanted:** the first ten sorts are given homes in turn (`HOMES`), so dark rock and bark are never left empty for want of a taker.
- **Patches** come from the strengthening rule (`spread`, through `adapt`): a sort grows where its food is and its own kind stands beside it, and all sorts share the room on a spot.
- Some sorts hang and do best on ceilings; the rest stand and do best on floors.

## Trails

- One to five lines of crawlers live in a world, 0.8 to 5.6 cells long. Traffic between a nest and the patches it feeds on picks their trails (`traffic.rs`), over any surface and across bark.
- What is lower than the walkers is worn away along a trail (`wear_down`). They carry home a piece in the colour of the patch.

## Seeps

- **Pockets:** 2 to 10 are tried in a world, closed hollows in the rock above a cavern, most of them small. A world with no dry cavern has none.
- **Colour:** the fluid takes most of its colour from the rock round its pocket, so two pockets in one world differ.
- **Cracks:** the easiest ways from the pocket to the ceiling, by cracks first. Use widens them (`traffic.rs`), so many small ways gather into a few. They stain the rock round them.
- **Films** (`creep`): water let out at a ceiling creeps to a lower place on it, or runs down the wall. It never ends higher than it began.
- **Drops** swell where a film hangs lowest, fall at the world's own gravity and splash. Films that meet make one stronger drip.
- **`Seep::fed`** is how much a place gets: at the drip, along the film and where the drops land. It sets how damp cave rock is and how much food lies on it. Hanging sorts grow large at the ceiling and standing ones where it lands.
- A pocket must stay closed. What opens hollows for walkers works on the canvas, before pockets are made.

## Curtains and pools

Damp spreads along a ceiling from everywhere a seep creeps or drips, further where more flows (`curtain.rs`, `damp_ceiling`). Strands hang where it is damp, in tufts. They are longest where it is wettest and never fill more than a set share of the room below. A strand takes part of its colour from the water that feeds it.

A pocket starts at one point and eats outwards through whichever rock gives way first (`seep.rs`, `withstands`): soft and soluble rock before hard rock, along open cracks, and sideways more easily than up or down. It stops at the area it was drawn. Most areas are small and a few are large. It keeps a cover of solid rock on every side and never eats roots, so its outline follows the rock it sits in. The starting point is guessed anywhere in the view. When the guesses miss, it is drawn at random from the places that have thick rock over a dry cave ceiling.

It drains a little for every exit it feeds, so fluid stands at a level line with air above. The fluid is bright at that line and darkens with depth, with the back wall showing through (`miniature.rs`, `pools`). It throws its colour on the rock around it, most strongly just above the line.

## Where a living thing's random numbers come from

Every attempt at placing something, and every living thing that grows, draws from numbers of its own, keyed to the attempt or to the place where it stands (`rng.rs`, `of_place`). Never key them to a position in a list, and never let many placements share one running stream: one more plant would then move everything placed after it, anywhere in the world. A crawler line takes its nest and meals from all plants in an order of luck keyed to where each plant stands (`crawl.rs`, `in_order_of_luck`), so only a luckier new plant or a lost one changes its trails. Root networks still answer to changes far off, because they settle over the whole world at once.
