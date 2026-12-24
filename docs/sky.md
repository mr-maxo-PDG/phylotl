# The sky over a patch (`src/sky.rs`)

One rule: globes circle globes. A star, a planet and a moon differ only in mass and in what they circle, so a wider sky is more globes, not more code.

- **Units:** hours, radians, and Earth's mass and radius. Directions are `[east, up, north]`. Hour 0 is a noon.
- **Make one:** `Sky::born(seed, star, gravity)`. `star` (0 red to 1 blue) and `gravity` (1 is ours) come from `Land`, so sky and ground agree.
- **Ask it:** `sky.at(hour, latitude)` for the sun, light, heat and tide; `sky.seen(hour, latitude)` for moons and other planets; `sky.when(season, share_of_day_past_noon)` for the hour of, say, a winter dusk. Season 0 is the day the sun crosses north over the equator; 0.25 is northern midsummer.
- **Order of `globes`:** the star, then the world, then moons and other planets.

What 1 means: `sunlight` and `skylight`, our sun overhead with no air; `moonlight` and `Seen::bright`, our full moon; `tide`, our moon overhead; `air`, our own.

- `beam` is only the share of red, green and blue that the air lets through. Multiply it by the star's colour.
- `day_mean_celsius` is that warmth without the swing of day and night; `docs/weather.md` starts from it. The deep sea holds 0.4 of it at the mean of the year.
- `heat_celsius` is at sea level, before weather. It lags the sun because ground and air keep some of the past sun.

Known limits: our own poles come out near -7 C, as ice does not feed back; warmth is tuned to our world, not derived; no world is locked with one face to its star; only moons cause eclipses.
