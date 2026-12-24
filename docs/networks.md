# Networks under the land (`net.rs`, `growth.rs`)

A world holds 3 to 6 thread-bodies. Each is a kind of its own, drawn far apart from the others, and takes ground the others left.

## Cords

- **Ground it likes** (`Tastes`): cave walls, loose soil, cracks, whole rock, wood. Some kinds live along roots and trunks, others keep to the soil.
- **Surfacing** (`places_to_surface`): each kind sends one to seven ways up to open ground or a water bed, where it already lies shallow, and fruits there. Those fruit bodies are 7 to 130 cells tall, small ones far more often.
- **Gathering** (`gathers`): the power on flow in `adapt`. Low spreads the traffic over many cords, high gathers it into few.
- **Hubs:** flow that always runs to one place leaves a tree; flow that shifts between several leaves loops.
- **Winds:** how uneven the ground feels, from straight runs to wandering ones.
- **Drawn taut** (`drawn_taut`): cords settle toward their neighbours by what they carry, so none keeps the steps of the grid.

## Threads at the food

`growth::grow` adds one site at a time where the field around the body is steepest, to a power, `greed`. The field is the sum of ln(distance) over all sites, so no grid shows.

- **Greed:** 0 a mat, middle a bush, high a spike.
- **Stiffness and curl:** how far a thread keeps its heading, and which way it winds.
- **Lattice:** a pull to 3, 4 or 6 directions, for ladders and crystal-like fans.
- **Sinks:** down into tassels, or up.
- **Pulses:** feeding that comes and goes leaves knots.
- **Joins:** threads that meet may fuse into a mesh.
- **Stout, taper, many small:** thick or thin, how width is shared at a fork, many tufts or few great ones.

`--shapes` also writes `n<seed>.png`, 24 habits drawn at random in black.

Sources: greed as the power on the field, [Hastings 2001](https://arxiv.org/abs/cond-mat/0103312); loops from shifting flow, [Corson 2009](https://arxiv.org/pdf/0905.4947).

Known limits: fans are drawn, but do not feed the network or take from the ground; the networks do not yet change once grown.

## Food seen moving

`flow.rs` measures, along the cords, how many seconds every place lies from the thickest cord of its network. Meals travel that distance from the tips to the thick heart, faster in thick cords and brighter there too. The rate is set so a whole number of meals fits one film round, so a film closes on itself. It changes only the picture: what the network carries was already decided when it grew.
