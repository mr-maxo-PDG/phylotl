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

A body, the wood and each network are trees of vessels (`vessel.rs`). `flow.rs` lays them out; `miniature::meals` draws them.

- **What passes:** places that make food and places that want it are balanced over each tree, widest vessels first. A vessel carries what the places beyond it make or want, so forks add up and direction follows from the balance.
- **Speed:** the inside of a vessel settles by `law::adapt` on what passes, so a busy vessel is wider and also faster.
- **Beat:** follows from how long food takes to cross the tree, to the power 0.6. Small trees beat fast, large ones slowly. The length of a film has no say, so a film of the flow does not close on itself.
- **Fine vessels run steady:** where a beat would travel only a few cells, its swing fades (`swing_left`).
- **Body to network:** `flow::join` grows a cord from root ends and fruit feet to a cord nearby (`Net::grow_toward`). It leaves the way the root points and runs in along the cord. Joined trees keep beats that divide, and a meal leaves the body as it enters the network.
- **Crossing over** (`Flow::cross_over`): the vein opens toward the foot, no wider than the cord it meets. The cord first carries on the body's own beat and colour, and takes on the network's over at most 26 cells. A guest tints a cord by no more than its share of what the cord carries.
- **Inside flesh:** one main vein and side veins that lean, fork and thin toward the skin, laid out in the body's own measure, so they ride with it. In wood the light follows the rings.

The joining cords are grown after life has run. They change the picture, not what a body or network has already eaten.

## Parts let go

`shed.rs` treats a leaf as one case of a part a body can shed (`Part`: outline, length, width, thickness, density, hue, cut). Blades, pods, sprig tips and the down of fruits are others.

- **One blade** (`blade.rs`): the blade on the plant and the one that falls have the same outline, size and ink. Sprig heads fall as the head the sprig bears.
- **When:** a limb lets go of a share of the blades it bears, more the worse its place is supplied; ripe pods and down at a set rate. Leaves and heads falling and lying together never exceed what their bearer bore.
- **Where:** only where such a part is drawn, and from where the limb has swayed to.
- **How it comes down:** a leaf's weight follows its area, so a large one falls no faster than a small one of the same stuff. Each has its own weight and glide. A thin plate swings, a heavier one tumbles, a bead drops, down drifts, dry tissue floats.
- **After:** it lies on what it met, dries there and fades.

Known limit: a plant is drawn with all its blades while some of them fall.
