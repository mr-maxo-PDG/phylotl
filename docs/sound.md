# How the patch makes sound

Nothing is recorded and no sound is chosen. Whatever moves makes the sound its size, stuff and motion give; the place between it and the ear shapes it.

- **Source** (`sound.rs`): a thing the world already holds. Pitch, rate and strength come from its size, load and flow.
- **Wind** (`wind.rs`): one function of place and time. It bends the drawn stems and drives the heard leaves, so a gust is one gust.
- **Motion** (`motion.rs`): how fast each drawn part moves, 20 looks a second. Leaves are heard by the speed of the branches that bear them, and only then.
- **Leaves** are single contacts, more of them the faster the branch moves, over a quiet smooth layer (4%). A plant with few leaves makes few contacts, so one hearing of it says little about its branch: the test hears each plant several times and judges the average.
- **Bodies are heard only when they are drawn moving.** A foot or belly sounds as it lands (`Body::touches`), from the walk that is drawn; water, leaves, loose ground and rock each answer in their own way. What stands and sways is heard rubbing by its drawn speed.
- **Pulses:** one heart leads each body and its swell runs through the whole of it (`Body::throb`). It is heard only if the widest part swells over half a cell: a low thump, and, for a body large in the picture, small bubbles squeezed above 300 Hz, so small speakers carry it.
- **Seeps** drip when their drop is drawn landing (`Exit::dripping`).
- **Rain** (`Rainfall` in `sound.rs`): harder rain has larger, faster and more drops. What they strike sets the pitch: water rings, rock ticks, soil thuds, a larger leaf sounds lower. It lands only under open sky. Snow is silent.
- **Flyers** (`fly.rs`): lines that live on light in the dark, fruit, running water and the dead. Ways to food strengthen by `adapt`; crowds are what that leaves.
- **Breaks:** when a sealed wall gives, each event the film writes (`b<seed>_breaks.txt`, see `sealed.md`) is a source where it happens. Rock thuds lower the larger the piece, what runs out bubbles by how much runs, and food running along the threads is a soft low swell that fades as they empty.
- **The picture is the stage** (`Shown`): the listener stands a little back from it. What is drawn is heard, what is off the screen is far quieter, and a thing leaving the picture fades.
- **Sorts** (`SORTS`): the name, the most voices and the source width of each sort stand in one row. `balance` closes half of the gap in loudness between sorts, never lifts what is not seen, and lets separate events stand out.
- **Ear** (`ear.rs`): the way sound takes round rock, what rock takes from it, and how the place rings.
- **Tone** (`tone.rs`): noise through moving filters, dying rings, air bubbles.

Units: cells for places and sizes, metres after `metres_per_cell`, seconds, beats a second. `Wind.force` 1 is a fresh breeze.

Traps:

- Leaves of unlike sizes stay apart in the sum. One mean pitch for all of them is nobody's, and sounds like a machine.
- Kin are born nearly one size. Without growth by feeding, a line of flyers hums one note.
- Voices are summed in one order whatever the threads do, or two runs differ in their last bits.
- No delay between the two ears: on one speaker they would cancel each other.
- A looped wind turns a whole number of times in its round, or the picture jumps where it starts again.
- Smooth noise that rises and falls with the gusts is heard as surf. Leaves are mostly single taps, and a trickle mostly bubbles.
- The breeze swelled 26 dB with one gust and was heard as surf. Over half of its loudness is now steady.
- A breeze held steady in pitch as well, from fourteen unrelated noises, was heard as rain. The gust now moves the pitch far more than the loudness, a few places share it as it passes, and each tone is filtered twice (`howl`) so that no hiss is left above it.
- A light wind was once played nearly as loud as a fresh one: halving it took off 1.8 dB, and it was heard as too intense for the picture. Loudness now climbs steeply with wind speed, narrow edges need more wind to sing, and `level` leaves most of a quiet place quiet. A fresh breeze is the reference; levelling every place to one loudness undoes all of this.
- Quieting the wind alone leaves the flyers on top of it. Compare the stems (`--stems`) after changing one.
- Many deep footfalls at once were a sudden roar. A stretch far louder than the usual is eased (`ease_of_sudden_swells`); an even sound is left as it was.
- Chance swells laid over the wind hide it. As strong as the gusts, they made leaves sound apart from the branches.
- Loudness and place are ramped between looks; corners in them are heard as clicks.
- Limits kept in a list beside the names shifted by one when a sort was removed, and flyers got another sort's limit. They now stand in one row with the name.
- A break with too few voices lost its later events. That also moved the usual loudness, so the easing turned the whole break down.

`--sound SECONDS --breaks FILE` hears a break from its list; `--shown LEFT,TOP,WIDE,HIGH` hears a part of the picture. The run says how much of the loudness comes from things drawn, from the wind and from things not seen.
