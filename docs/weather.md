# Weather over a patch (`src/weather.rs`, `day.rs`)

One rule, as in the ground: a difference drives a flow, and the flow changes the difference. Sun heats land and sea unevenly, heat moves air, air carries water, water falls and wets ground, wet ground heats differently.

- **Where:** a ring of 96 places, 60 km each, at one latitude. The patch sits at `Region::home`. Steps are half an hour.
- **Held in each place:** heat of ground and of air beyond what the sky alone gives, wind, vapour, cloud, soil water, lying snow. Water is in mm over the place.
- **From outside:** the sky (`docs/sky.md`), and fronts that travel round the ring, since one latitude cannot make its own. Nothing else.
- **Seasons** are not a setting. They follow from the planet's tilt, so a world without tilt has none.
- **Make one:** `Weather::start(seed, Region::born(seed, wet), hour)`, then `.until(&sky, hour)`. `Day::born` settles 40 days first and turns the result into light, cloud, rain, snow and wind for the picture.

Run: `--season 0..1 --time SHARE_OF_DAY_PAST_NOON --weather any|clear|cloud|rain|snow|moon`. `--weather` searches nearby days for one the world really has, and says when none came. `--climate` prints the day without growing the world.

A year shapes the world (`climate.rs`): before anything grows, the year is watched in eight parts.

- **Growth:** wet soil of the season sets what water gives, and warmth sets how fast film grows; 40 ticks are a year. Bodies answer warmth each in their own way, below.
- **Rock** (`Ground::wear`): rain gathers downhill and wears open rock through `adapt`; frost breaks steep, cracked faces; loose rock settles where the slope gives out. Both start at rate 0 in `Rates` and are set by the climate.
- **Landforms** (`Climate::latest_age`): climate drives the last age of deep history. Runoff cuts valleys, cold with snowfall lays ice, dry ground with little rain is worn by wind; a mild year adds no age.
- `--unweathered` leaves the year out, for comparison.

Standing water freezes (`Weather::freeze_standing_water`): ice thickens slower the thicker it is, and melts by the degree. Sea ice reflects sunlight, seals the water off and lets the surface cool faster, so a sea under ice stays colder and gives less water. `floating_ice` in `draw.rs` draws it on open water. Each view starts from open water 40 days before, so ice older than that is missing.

Traps:

- Drying must cost the ground exactly the heat that cloud gives back. At 0.6 of it, hot wet worlds heated themselves to 88 C.
- Hard rain lets its heat go high up, out of the low air (`heat_kept_low`). Without that a storm on a hot world feeds itself: 130 mm an hour.
- `beam` and the sun's height set the light; the eye opens in the dark (`EYE_OPENS`), so night is not black.

## Life and temperature (`warmth.rs`)

Each line is born with a temperature it works best at (`Traits::warm`, -2 to 52 C) and a range it can stand (`Traits::range`).

- **Vigour:** falls off away from the best temperature, sooner on the hot side. A narrow range is strong at its best, a wide one is weaker and lasts further out. Vigour scales what a body takes in and what it spends.
- **Dormant:** below a vigour of 0.10 a body stops feeding, growing and moving, and spends 0.05 of its upkeep.
- **Hardened:** hardship builds `Body::hardy` through `adapt`. It widens the range, lays up fat, shortens growth in the air and thickens the skin.
- **Shelter:** caves and ground stay at the mean of the year.
- **Founders:** 14 to 30 lines, more in vaster land, tiny to giant, each suited to some part of the local year.
- **At home** (`at_home`): each line does best in one of six habitats, light, shade, water, cave floor, cave roof or cracks, and in some stretches of land more than others.
- **The rarest** (`seed_the_rarest`): the largest hall holds one large glowing body of the kind least like the rest, with small partners of one kind round it.

The ends of the scale follow life on Earth, where many-celled life completes its cycle from about -2 C and nothing with a cell nucleus above 60 C (Clarke 2014, doi 10.1017/S1473550413000438). The widths, and the trade of strength for range, are tuned; studies disagree on that trade.

Known limits: shadows still fall from one fixed side; snow does not lie on bodies; a full overcast looks streaky; the later wear of open rock lowers land more than it shapes it; the warmth numbers are tuned to our world, not derived.
