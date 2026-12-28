# How bodies let go of the ground and walk

Every body starts as a growth. No code says animal: some free themselves, and what they become follows from the rules below. Code: `walk.rs`. Rates: `rates!` in `law.rs`.

- **Letting go:** a body weighs what it takes in where it stands against what a mouth would find on fresh ground near by. The difference goes through `adapt` into `loose`; at 1 it is free. Tissue stiffer than `rooted` is never drawn out of the ground. Young of a free body start free.
- **Way:** the middle of a body follows the line that lies one ride height off the ground, over floors, walls and roofs. The larger the body, the more level the ground must be (`Body::grip`). The trunk follows where the head has been.
- **Legs:** a pair grows wherever the trunk would sag between supports. Soft or heavy trunks need many, stiff ones few; softer than `slack` has no legs and moves in one of the manners below. Water bears the weight, so swimmers have none. Each pair stands under the middle of the weight it carries.
- **Manners** (`Manner`): the habits that shape plants decide. Strong coil closes a soft body into a ring that rolls. Spread shortens it to a bulb on boneless arms. Beat sets the waves along a crawler, from one tall loop to many ripples. Lift rears the front of a legged body.
- **Leg length:** walking lengthens a leg through `adapt`. Longer legs raise the body, and the neck in front of the first pair grows with that height, since the mouth must reach the ground.
- **Eating:** the mouth takes food from the ground it passes over (`bite`) until it holds `fill` times what the body needs, then the body stops. It walks on if others stand there.
- **Growing:** fed past its needs, a body is built larger throughout (`swells`), so young are small and old are large. What starves leaves its matter on the ground where it fell.
- **Steps:** a foot stays where it is put for 0.62 of each step, and the two of a pair take turns. The far one is drawn darker. A body with legs or arms turns round along its own way: the head doubles back and the rest follows through the same bend. Crawlers and rings back up instead. A crawler with no room either way draws itself in by 0.15 of its length and stretches out again, once in four seconds. Both numbers and the habit are made up, after the stride of an earthworm.

## Each walker's own round

- **Rule:** a clip repeats, so a walker must turn round twice and be back where it began. A turn costs about one body length of walking. A body with limbs that is awake and does not swim gets 8 seconds; if its walk does not fit, it is planned again with 16, and keeps those if it fits then (`Life::set_out_each_in_its_own_round`).
- **Rest:** a walk leaves time for at least one of the body's own steps at rest (`rest_that_leaves_time_to_turn`). That length is a choice, not taken from a source.
- **World:** its round is as long as its longest walker's (`Scene::seconds`). Wind, fish, flyers and drops take that round; a walker on 8 seconds goes twice.
- **Program:** in a world of 16 seconds, `--frames` and `--sound` give twice the pictures and seconds asked for. `--break` keeps 8 seconds. Code that calls `World::grow(..).scene(..)` asks for it with `Moment::each_walks_its_own_round`, which is off by default.
- **Still standing:** bodies that would need more than 16 seconds, and those without room.
- **Trap:** a round that is not a whole number of 8 seconds does not close, because the drift in `sea_look.rs` counts in eights.

## Body shape (`skin.rs`)

A body is not a tube. What flows through each part shapes it there, all through `adapt`.

- **Long or round:** travelling draws a body out (`stretch`), and feeding in one place leaves it short and round.
- **Back and belly** thicken apart from each other (`Node::back`, `Node::belly`). Muscle rises over the legs that bear weight, most over the front ones. Fat makes a hump, the gut fills the belly, soft tissue sags. The neck stays narrow, and the head widens with jaw and eyes.
- **Sprouts:** the skin sprouts where something passes through it: light on bodies that live on light, breath on bodies thick for their skin, thrust on swimmers, and bites. A sprout lengthens with its flow, forks when it has reached its length, and shares its flow unevenly between the two.
- **What a line does with it:** the habits in `Form` set how many sprouts, how far between forks, the angle, the curl and the lean. Where `cut` is low, skin spans the forks. Gill trees, crests, sails, antlers and shaggy backs are all this one rule.
- **Outline:** habits also bead the trunk or roughen it.

`--shapes` draws the largest walkers of a world as black outlines and in colour. Judge a body by its outline first.

## Plants above ground

The networks' `Habit` (`growth.rs`) also grows stems, one habit to a line. Greed decides how surely the best-lit tip is the next to grow, from low spreading mats to spires. Curl winds them, a sinking habit droops, a lattice squares their turns, stout sets their girth. Only the joining habit is not used above ground.

## Stands (`stand.rs`)

- **Seed:** a plant that lives on light in the open sheds seed from its crown. A seed falls while the wind carries it sideways: farther from a tall parent, in a strong wind, for a light seed, and where gravity is weak.
- **Taking root:** only where it first touches ground it can enter, in the open, with light, and with room beside what stands there.
- **Age:** three generations are laid down before the first tick, up to five young to a parent. Each is as much smaller than its parent as it is younger, so a stand runs from old to young, mostly downwind.
- Plants that breed later (`Life::breed`) shed seed the same way. Bodies that walk, live on dead matter or live in caves do not.

## Sensing (`Body::sense`)

- **What is sensed:** the difference between the food ahead and the food behind. An eye reaches far but needs light; a feeler reaches a little way anywhere. When it is clearly better behind, the body turns round.
- **What grows:** each sense goes through `adapt` with what it tells. A feeler counts only what the eye missed, and is used more in the dark. So bodies in the light have eyes, and those in caves have long feelers and next to no eyes.
- **Shape:** the habit that makes one wide leaf or many small ones (`blade`) makes one large eye or several small ones.

## Eating each other (`hunt.rs`)

- **Who can eat whom:** a body whose `strength` (size and jaw) beats the other's `toughness` (size, stiffness and guard). Never its own kin, told by likeness of traits.
- **What grows:** a jaw by eating flesh, a guard of spines by being bitten, both through `adapt`; young inherit most of both. A strong jaw is poor at grazing, so diet follows what there is.
- **Hunting:** only when hungry, rarely until the jaw has grown. The quarry runs from a hunter it can sense. A hunter stops when full, gives up after 7 rounds without a bite, rests 18, and never hunts on its last stores.
- **What is taken:** the quarry's store, by the square of the difference in size, until it dies and falls. The rest feeds the ground.

The rates are tuned by eye and by the tests; none is taken from a source. The share of a step on the ground is an estimate.

Traps:

- A free body eats along its way. Fed only where it stops, nearly all starve.
- What moving earns (`strain`) and what a mouth takes (`graze`) must share `MOUTHFUL`, or bodies free themselves to starve, or never do.
- Without `girth_held`, stores gather in the middle and every body is a ball.
- A body keeps the side it faces at the end of its course, so an earlier stretch of a clip must count turns back from the last. Counted from the first, backs point into the ground.
- Halfway through a turn the parts lie on top of each other, so which way is up cannot be read from their order. It is blended from the poses before and after.
- A body boxed in must stand, or it turns on the spot for ever.
- Feet are replanted while a body turns, so the test for planted feet leaves turns out.

- A ring turns by where it is, not by how far it has gone, or it flips over when it turns back.
- A ring faces the ground with the back of its lowest part, so the test for backs leaves rings out.

Known gaps: a clip shows bodies walking and feeding, but no chase, since hunts happen only while the world grows. None goes back to being rooted. Limbs are plain rods with no feet. Clips do not end where they began. Bodies pass through each other and through trees.

## Shed leaves

A plant sheds more leaves the more light it takes (`shed.rs`). Each leaf falls, is carried by the same wind that bends the plants, and rests a moment where it lands. Worn matter lands downwind too (`where_wear_lands`, used by `body.rs`), so what feeds the ground lies on the lee side of a plant.

A gust travels, and a leaf blown as fast as the gust stays in it, so leaves once piled up into upright columns. A leaf is now always slower than the slowest gust (`MOST_OF_A_GUSTS_SPEED`), and each leaf takes its own share of the wind.
