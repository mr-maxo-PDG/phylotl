# How the patch grows and lights crystals

A crystal is a mix of stuffs, and the mix sets both its light and its shape. No crystal type is named or drawn by hand.

- **Per stuff** (`GLASS` in `history.rs`, in the order of `STUFF`): `bends_light` is the refractive index; `darkens_per_cell` is how fast depth takes the colours it does not own. A mix takes the share-weighted mean.
- **Lattice** (`lattice.rs`): a stuff has faces at set angles, and each face has a speed. A crystal is the shape its slowest faces leave, so each stuff has its own: prisms, cut-corner squares, leaning blocks, six-sided plates, squares, eight-faced, steep double pyramids. Each world shifts the speeds a little.
- **Feeding** (`Fed`): fed slowly a crystal has flat faces; faster, its edges outrun its middle and it turns stepped and hollow; faster still it branches along its own angles.
- **Caves:** in two worlds of five the hollows grow crystal late on, and it never takes more than 45% of the room it stands in.
- **Mirror:** `((n - 1) / (n + 1))²` of the light comes back from a face, from the same `bends_light`.
- **Room:** a cluster looks straight out from its wall. Much room gives few, long, clear crystals; little gives many small ones with `milk` 1.
- **Light** (`crystal` in `draw.rs`): what stands behind, shifted by the bend, dimmed by depth, veiled by milk, then mirror, face shade and glint. A stuff that darkens fast reads as metal.

Where the numbers come from: the indices of salt and ice, and the habits of salt (cubes, hollow when grown fast) and quartz (prisms), were looked up. All other face angles and speeds are estimates. That crowded growth is milky is a design choice, not a sourced fact.

Traps:

- `kind` strips clay and carbon from crystals and cuts iron to 0.6. At 0.1, dark metallic crystals could hardly ever form.
- Own glow is kept for shut-in places. By day it makes every crystal look like neon.
- What stands behind (cave walls, and what shows through water or crystal) is read from a point aside (`seen_aside` in `draw.rs`). Near an edge of the world the step aside has to shrink, or one column repeats as streaks. From open space it must never read a crystal or ice that stands in front, or the wall shows a dark copy of it.
