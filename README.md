<img src="docs/media/icon.png" alt="Phylotl icon: crimson leaves on a giant tree, cut from world 405" width="160">

# Phylotl

> **This repository is a mirror.** All development happens in Petri Dish Games' internal repository, which runs on [Nucleus](https://github.com/mr-maxo-PDG/nucleus).

Phylotl is a Rust library that grows whole worlds. Most of what grows in them follows one rule: **flow builds structure, and structure changes flow.**

Give it a seed. It lays down rock, opens caves, grows plants, networks and animals, and runs a year of weather over them. You can step the world forward, read everything in it, and draw it at any moment. It has no lists of species, biomes or tree types.

![A moving picture of a living world: light runs through violet and yellow networks under dark bristling trees, against far mountains](docs/media/living_5.webp)

![A cutaway world: a wide cavern of gold and grey crystals, with roots hanging in from above and pink networks running through the rock](docs/media/world_473.webp)

| `--seed 405` | `--seed 405 --look glass` |
|---|---|
| ![Dark giant trees with crimson leaves, rooted in layered rock](docs/media/world_405.webp) | ![The same world as stained glass: green trees and pink leaves in front of a glass sun](docs/media/glass_405.webp) |

All of these were grown with `--ticks 150`. The moving one is `--seed 5` and the wide one is `--seed 473`. The icon is a piece of world 405.

It has no dependencies and runs on the CPU. There is also a command line program for making pictures, clips and sound without writing code.

**Status:** early and changing fast.

- The same seed will grow a different world in later versions, so pin a version if you need the same one back.
- Every world is 1080 by 630 cells for now.
- It draws pictures one at a time. It does not draw live in a window yet.
- It cannot load a world description from a file yet.
- This is not intended to be used by itself. You will have to wire it in to your own engines for whatever purpose you need.

## Use it as a library

```sh
cargo add phylotl --git https://github.com/mr-maxo-PDG/phylotl
```

```rust
use phylotl::{Moment, Recipe, World};

fn main() -> std::io::Result<()> {
    let mut recipe = Recipe::of_seed(405);
    recipe.land.set("wet", 0.9);

    let mut world = World::grow(&recipe);
    for _ in 0..150 { world.step(); }

    let scene = world.scene(&Moment::default());
    std::fs::write("world.png", scene.picture(0.0).png())
}
```

| Part | What it is |
|---|---|
| `Recipe` | everything that decides a world: seed, land, rates, how many bodies |
| `World` | the land and the life on it: `ground`, `life`, `rates`. `step()` lives one tick |
| `Moment` | when to look: season, time of day, weather |
| `Scene` | the world caught at that moment, with its wind and flyers. It is a copy, so looking never changes the world |
| `Look` | another way to draw the same world: `scene.picture_in(Look::Glass, 0.0)` is stained glass |
| `Picture` | plain RGB pixels, `wide` and `high`, or `png()` |

[`examples/grow.rs`](examples/grow.rs) steps a world and draws it 60 times: `cargo run --release --example grow -- 5`.

Build with `--release`. Growing a world and drawing it once took about half a minute on a busy desktop PC.

## Use it from the command line

You need [Rust](https://rustup.rs).

```sh
cargo run --release -- --seed 405 --ticks 150 --out out
```

This writes `out/s405.png` and prints what the world is made of and what lives in it. Change the seed to get another world.

| Option | What it does |
|---|---|
| `--seed N` | which world |
| `--ticks T` | how long life grows (1000 if left out) |
| `--out DIR` | where files go |
| `--land wet=0.9,pull=0.2,star=0.7` | set rain, gravity and the star's colour, each 0 to 1 |
| `--then 200:wet=0.1` | after that, change the weather and let life go on for 200 more steps |
| `--look glass` | draw in stained glass |
| `--season 0..1 --time 0..1` | time of year, and time of day counted from noon |
| `--weather clear\|cloud\|rain\|snow\|moon` | look for a nearby day with this weather |
| `--rates` | list every rate the world runs at |
| `--set rate=value` | change one rate |
| `--grey` | draw only the shape of the land (fast) |
| `--frames N` | also write N frames of a looping clip, or twice as many in a world whose slowest walker needs a longer loop |
| `--map` | also write a map of what is where (the red channel is the kind of thing, green and blue are the creature's number) and a table of the creatures |
| `--sound SECONDS` | also write the sound of the world, twice as long in the same case (experimental) |

## How it works

Whatever carries flow gets stronger, and whatever does not wastes away. That is one function, `adapt` in [`src/law.rs`](src/law.rs). Many things use it:

- **Rock:** water widens the ways it already takes.
- **Bodies:** a limb thickens with what it carries. An organ grows with the work it does.
- **Networks and roots:** traffic between places picks the paths.
- **Animals:** a body that would feed better elsewhere works itself loose from the ground. Legs grow where its trunk would sag.

What a world is made of follows the same idea. Rock is mixed from nine stuffs, and its hardness, colour and crystals come from the mix. Each world draws its own order of geological events.

| Read about | Code |
|---|---|
| [Land, caverns, dens and giant trees](docs/land.md) | `history.rs`, `den.rs`, `root.rs`, `warren.rs` |
| [Crystals](docs/crystal.md) | `lattice.rs` |
| [Networks under the land](docs/networks.md) | `net.rs`, `growth.rs`, `flow.rs` |
| [Life in standing water](docs/sea.md) | `sea.rs`, `shoal.rs`, `swing.rs`, `touch.rs` |
| [Small life, trails, seeps and hanging curtains](docs/small.md) | `small.rs`, `crawl.rs`, `seep.rs`, `curtain.rs` |
| [Walking, body shape, plant stands, shed leaves, senses and hunting](docs/walk.md) | `walk.rs`, `skin.rs`, `stand.rs`, `shed.rs`, `hunt.rs` |
| [Caves sealed in the rock](docs/sealed.md) | `sealed.rs` |
| [The sky](docs/sky.md) | `sky.rs` |
| [Weather, and life in heat and cold](docs/weather.md) | `weather.rs`, `climate.rs`, `warmth.rs` |
| [Sound, experimental](docs/sound.md) | `sound.rs`, `ear.rs`, `tone.rs` |

The library starts in [`src/world.rs`](src/world.rs).

## Change it

- **To change what grows,** start with `--rates` and `--set`, then `src/law.rs`.
- **To change the look,** start with `src/draw.rs`, which paints the default look. To add a look beside it, use `src/look.rs`; `src/glass.rs` is an example, and it only reads the finished world.

## Tests

```sh
cargo test --release
```

One test holds the project to its promise: the same seed must give the same picture.

## License

[Apache License 2.0](LICENSE). See [NOTICE](NOTICE). You may use, change and sell work built on it under those terms.

If you make something with it, a line like "Made with Phylotl by Petri Dish Games" and a link back here would mean a lot. That part is a request, not a condition. The name Phylotl and its icon stay with Petri Dish Games.
