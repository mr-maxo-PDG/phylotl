<img src="docs/media/icon.png" alt="Phylotl icon: a golden root splitting around a glowing crystal and joining again" width="160">

# Phylotl

Phylotl grows whole worlds from one rule: **flow builds structure, and structure changes flow.**

Give it a seed. It lays down rock, opens caves, grows plants, networks and animals, runs a year of weather over them, and draws the result as a cutaway picture. It has no lists of species, biomes or tree types.

![A cutaway world: a wide cavern of yellow and grey crystals, with roots hanging in from above and thin networks running through the rock](docs/media/world_473.webp)

| `--seed 5` | `--seed 811` | `--seed 405` |
|---|---|---|
| ![Violet and yellow networks spread under dark bristling trees on an open skyline](docs/media/world_5.webp) | ![A giant tree with roots deep in folded green rock](docs/media/world_811.webp) | ![Dark giant trees with crimson leaves, rooted in layered rock](docs/media/world_405.webp) |

All four were grown with `--ticks 150`; the top one is `--seed 473`.

It is written in Rust with no dependencies, and runs on the CPU from the command line.

**Status:** early and changing fast. The same seed will grow a different world in later versions.

## Try it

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
| `--season 0..1 --time 0..1` | time of year, and time of day counted from noon |
| `--weather clear\|cloud\|rain\|snow\|moon` | look for a nearby day with this weather |
| `--rates` | list every rate the world runs at |
| `--set rate=value` | change one rate |
| `--shapes` | also draw the animals as outlines, and a sheet of growth habits |
| `--grey` | draw only the shape of the land (fast) |
| `--frames N` | also write N frames of a looping clip |
| `--sound SECONDS` | also write the sound of the world (experimental) |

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
| [Small life, trails and seeps](docs/small.md) | `small.rs`, `crawl.rs`, `seep.rs` |
| [Walking, body shape, plant stands, shed leaves, senses and hunting](docs/walk.md) | `walk.rs`, `skin.rs`, `stand.rs`, `shed.rs`, `hunt.rs` |
| [The sky](docs/sky.md) | `sky.rs` |
| [Weather, and life in heat and cold](docs/weather.md) | `weather.rs`, `climate.rs`, `warmth.rs` |
| [Sound, experimental](docs/sound.md) | `sound.rs`, `ear.rs`, `tone.rs` |

## Use it in your own project

- **To change what grows,** start with `--rates` and `--set`, then `src/law.rs`.
- **To change the look,** replace `src/draw.rs` and `src/miniature.rs`. They only read the finished world.
- **As a library:** not yet. It is one program for now, and it cannot load a world description from a file.

## Tests

```sh
cargo test --release
```

One test holds the project to its promise: the same seed must give the same picture.

## License

[Apache License 2.0](LICENSE). See [NOTICE](NOTICE). You may use, change and sell work built on it under those terms.
