# Unrest, caverns and dens

How age and activity shape the ground. Code: `src/history.rs`, `src/den.rs`, `src/root.rs`.

## Unrest

- **What it is:** how much each column of ground has been bent lately, 0 (long quiet) upward. `Canvas::restless` gives it as 0 to 1.
- **What raises it:** folding, breaking, slow rising and melt. Ground that slides whole is not stirred; ground that bends is.
- **What lowers it:** every age that passes. It is one more use of the strengthening rule, `adapt`.

What it decides:

| | Long quiet | Restless |
|---|---|---|
| Surface | corners worn round, notches filled with soil | cliffs, beds and breaks kept; wind and rivers take less |
| Breaks | none new | up to three fresh ones, thrown further the more restless |
| Caverns | wide, low rooms | tall, narrow fissures |

## Scale

- A person is `19 * zoom^0.326` cells tall (`person_cells_at`): 8 cells in the vastest worlds and 26 in the closest, so a person is the size of a small rodent beside the land in every world. The view is 1080 cells wide; at the 109 cells of before, no cave in a close world could be large. Wind, snow and sound take their metres from the same function.

## Caverns

- **Spaces open within spaces.** Every space opens two to five smaller ones where its own wall is weakest, and those do the same, down to nooks a third of a person high. The largest are tried first. Halls and nooks each have their own share of the rock, or the largest rooms take it all; a nook starts at the real wall and does not eat back through its hall.
- **Nothing is cut to an outline.** Water eats outward from where it stands, cheapest rock first (`Canvas::eat_outward`), until it has used up its share. Beds, hardness and what dissolves decide the walls, ledges and alcoves (`Canvas::withstands`). Rubble slows it on the floor.
- **Rooms are joined.** Water runs between the large rooms and out to the lowest valley; where more of it goes the way is wider, and never too narrow for a person.
- **What loses its footing falls.** A large piece of land comes down whole and rests on the floor under it (`let_fall`); small ones are cleared. Loose sand and ice slide until they lie at a slope.
- **No hollow a person fits in stays sealed.** After trees and dens, water shut in a hollow finds the weakest rock between it and the open, and leaves a way a person can take (`Canvas::let_shut_water_out`). It goes round living wood where it can. Several hollows share one way when that is cheaper.
- **Nothing is born in a hollow with no way out** (`body.rs`, `shut_in`), judged on the finished ground, so it holds for the closed pockets that feed seeps too.
- `Canvas::explored` measures the largest cave in persons, the share of all cave it holds, what is still sealed, and how much is hall. `--grey` prints it.
- The ground remembers what stood in each hollow (`Canvas::wall`), so beds carry on across the back of a cavern.
- Falling sand chokes a narrow shaft at its mouth. Before, it ran through and stood as a pole in the cavern below.
- Distant hills are drawn whole: `Canvas::solid_inside` fills what is hollow.

## Dens

- Life that lived before the view was taken dug them. A world has 1 to 3 kinds of digger (`Digger`): a growth habit, a bore of a tenth of a person to nine tenths of one, how hard a ground it can dig, how far it goes, and how large its rooms are.
- **Woody stocks** (`root.rs`) stand in about four worlds of five, up to three to a world. A stock is one root network under one to six shoots of different ages.
  - **One rule** (`traffic.rs`): water runs from many tips to every shoot, use eases the way, and wood is as thick as what flows through it. A crown is the same thing upward, from places in the light to the foot.
  - **Size:** from 8 cells up to what the stem can bear (`thickest_borne`): lighter gravity and a hollower stem bear more. The strongest pull bears 240 cells solid; the canvas ends it at 62% of its width. In about half of all worlds one stock is a giant of 90 cells or more, so its trunk leaves the top of the view.
  - **Leaves** stand on the last twigs of growing shoots, one kind to a stock (`small.rs`, `Leaf`). About one stock in seven is bare.
  - **Shoots** are growing, broken off (`Snag`) or fallen. A fallen trunk lies as a stiff log across whatever ground holds it.
  - Dead wood, and the heart of some living wood, rots hollow and has a way in.
- Stocks go down before dens are dug. Only diggers that eat wood (`Digger::eats_wood`) go through it; the rest go round.
- **Warrens** (`warren.rs`) join up the towns of most kinds of digger. Traffic between rooms on several storeys, busy hubs and cavern floors picks the ways: busy ones grow into highways, and several hubs leave rings. Hard ground makes a gallery tight and does not stop it.
- The top of the ground (`Canvas::ground_tops`) leaves wood out, so a crown makes no roof and shows the sky between its branches.
- A den grows by the same rule as the networks (`growth.rs`), from a mouth at the surface, only through ground soft enough, and keeps a wall between itself and other hollows.
- **Each kind has its own pattern.** 2 to 5 kinds live in a world, each with a habit from its whole range: straight or winding, sprawling or deep, and with a strong lattice, square shafts and galleries (`Habit::plumb`). Kinds differ in how many rooms open along the way and in how wide a stretch their town covers.
- **Diggers suit the land:** what a kind can dig comes from the hardness of the ground near the surface there. In harder ground dens are smaller.
- **Half the kinds cling to roots** (`Digger::clings`): they dig close along the bark.
- **All kinds together dig about a fifth of the ground near the surface** (`MOST_OF_THE_GROUND_DUG`), each den sized to what is left. Crumbs left loose are cleared; undercut land is not made to fall, since that brought down hills.
- Small diggers dig many dens and large ones few. Rooms are at the ends. Tunnels wander, swell and pinch, and have trodden floors.
- Worlds of hard rock have none.

## Land far off

The hills behind a world are its own land, drawn smaller (`seen_from_afar`). Hollows shut off from the sky are filled, so no light shows through a cave. Air the sky reaches stays open, under ledges and floating land too. Wood standing above the highest ground in its column is left out; giants with soil on their branches still show as shapes. Loose pieces under 900 cells are dropped.

Ground that sank over dissolved rock is cut dead upright, because it drops column by column. Far land is therefore seen leaning and ragged (`LEAN_OF_FAR_CUTS` in `draw.rs`). The near land still has those upright cuts.
