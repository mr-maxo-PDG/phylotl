# The sea

Life in standing water, from silt to the largest swimmer. Code: `sea.rs` (floor, what grows, what drifts), `shoal.rs` (swimmers), `swing.rs` (how a stem follows a push), `touch.rs` (what passes pushes), drawn by `sea_look.rs`. A world without standing water is drawn exactly as before.

## Rules

- **Food decides how much.** A water carries what rain washes into it and what the ground around it gives off. Light falls from above, food rises from the floor and drifts in clouds, and every kind lives on its own mix of the two. So rich seas are crowded and poor ones stay thin.
- **The floor is laid down.** Silt settles in still, deep hollows and leaves steps bare. Fine ground feeds more and holds soft growth; rock holds stony growth.
- **What grows (`Sort`)** is drawn anew for every world: 22 to 27 kinds on floors and walls, 5 that hang from the surface, 16 that drift. No kind has a name. Each has a growth habit, a height (1.1 to 330 cells), how stony it is, how it ends, and what it eats. Each new kind is the one of 16 draws least like those already there.
- **Stands:** kinds spread to the places beside them through `law::adapt`, with crowding, so one kind holds a patch and gives way to the next. Smaller growth rides on larger.
- **Open water:** drifting life runs from many small to few large. Currents and shelter near rock gather the small ones into swarms, and hardly move the large.
- **The far side:** a sea at least 40 cells deep shows three fainter slopes behind it, with their own growth and swimmers.
- **Swimmers** take their form from the soft bodies of the same world. They keep together, seek food, turn from walls and flee what is much larger.

## What covers what

Fish, standing plants and large bodies each have a depth from 0 (far) to 1 (near) and are drawn from far to near, so a fish swims in front of some plants and behind others.

- **Plants:** the back group takes 0.82 x its own luck, the group near the eye 0.82 + 0.18 x luck. What grows on a plant has that plant's depth. The silt on the floor lies between the two groups, at 0.82.
- **Fish:** 1 - luck. A fish or plant deeper in the haze is also farther back.
- **Large bodies** get random depths, handed out in their own order, so they cover each other as they do on land. The light inside a trunk stays behind whatever covers the trunk.
- **In rock:** plants and fish there have depth 1.
- Far slopes and the drifting life of the back stay behind all of this; drifting life near the eye and bubbles stay in front.

## Movement

- **A stem follows late (`Stem`):** its length, thickness and hardness set how quickly it swings by itself, and the water it stands in holds it back. A long soft stem answers a slow swell and hardly notices a quick one. No tip outruns the water that pushes it.
- **What moves the water:** the swell of the wind, less with depth and in closed water, a slow current, and everything that passes: swimmers, walkers and flyers.
- **Rounds:** what drifts, sways and swims is back where it began when the wind comes round, every 8 seconds, or 16 where a walker needs them (`walk.md`). A swimmer or flyer gets there by its own swimming or flight: it heads home in time, or, where rock is in the way, slows down halfway, turns and goes back along its own route. Nothing is pulled.
- **A swimmer's body follows its head (`follow.rs`):** each part passes where the head was, a stiff or deep body cutting the corner a little, so a turn runs down it from head to tail. How tight and how quick a turn may be grows with length. The tail beats in step with the distance swum.
- **What is thin gives way (`brush.rs`):** a passing body pushes the plant parts it touches out of its way, as far as its weight and their stiffness allow; they slip round it, spring back and swing out. A body holds a part no farther aside than its own weight can against that stiffness, however long it stays and however many others touch the same plant. Trunks stand. The same rule bends small growth, hanging strands and leaves on land.

## Sound

Swimmers are heard at each stroke of the tail, larger ones lower and louder, and are held about 3 dB under the loudest water on screen. Bubbles are heard where they reach the surface. `World::swims` and `World::bubbles` in `sound.rs` add them; without either call the picture is the same.

## Known limits

- A large body is tinted by the water only within 60 cells of it, a guess at how far its leaves and caps reach.
- Swimmers of one size go at much the same speed, and large ones turn hardly slower than small ones.
- A plant gives way only to what touches it: the water a swimmer drives ahead of itself is left out.
- In some seas the drifting life moves in step.
- Life is spread rather evenly; there are few dense thickets.
- The heights, shares and speeds are chosen by eye and by the tests; none is taken from a source.
