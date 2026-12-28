//! The one rule and every rate it runs at. Ground and bodies both strengthen through `adapt`;
//! a second strengthening rule anywhere in this crate means the proof has failed.

/// Conductance after one step of carrying `flux`. `decay` 0 = rock, which never heals.
#[inline]
pub fn adapt(k: f32, flux: f32, gain: f32, gamma: f32, decay: f32) -> f32 {
    let f = flux.max(0.0);
    let driven = if f == 0.0 && gamma > 0.0 {
        0.0
    } else if gamma == 1.0 {
        f
    } else {
        f.powf(gamma)
    };
    (k + gain * driven - decay * k).max(0.0)
}

/// `powi` may round differently from one build to the next, and one lost bit grows a different world.
pub trait Powers { fn sq(self) -> Self; fn cube(self) -> Self; }
impl Powers for f32 {
    #[inline]
    fn sq(self) -> f32 { self * self }
    #[inline]
    fn cube(self) -> f32 { self * self * self }
}

macro_rules! rates {
    ($($(#[$m:meta])* $n:ident = $v:expr),* $(,)?) => {
        #[derive(Clone, Debug)]
        pub struct Rates { $($(#[$m])* pub $n: f32),* }
        impl Default for Rates { fn default() -> Self { Self { $($n: $v),* } } }
        impl Rates {
            pub fn set(&mut self, key: &str, v: f32) -> bool {
                match key { $(stringify!($n) => { self.$n = v; true })* _ => false }
            }
            pub fn list(&self) -> Vec<(&'static str, f32)> { vec![$((stringify!($n), self.$n)),*] }
        }
    };
}

rates! {
    // ground
    open_at = 1.0,
    joint_k = 0.06, parting_k = 0.05, matrix_k = 0.0012,
    drip = 480.0,
    rain_wear = 0.0, frost_wear = 0.0,
    // fields
    water_refill = 0.022, dead_refill = 0.010,
    /// Deepest soil, in cells, on open level ground of the softest rock.
    cover = 24.0,
    /// Share of a stem's girth the same flow gets where tissue has to push ground aside, and how fast a stem flares into it.
    root_girth = 0.16, flare = 0.60,
    /// Threads of decay in the soil: they strengthen on damp dead matter and spread only from where they are.
    web_gain = 0.10, web_decay = 0.02,
    // bodies
    reach = 13.0, clear = 2.6, crew = 6.0, step = 2.0,
    body_gain = 1.2, body_gamma = 1.0, body_decay = 0.05,
    girth = 0.62, load = 0.020,
    light_gain = 0.085, water_gain = 0.090, dead_gain = 1.0,
    upkeep = 0.006, upkeep_r = 0.004, build = 0.16, patience = 26.0,
    /// Parts inside a body: how fast work builds them, how much more work it takes to be twice the size, how fast they waste.
    organ_gain = 0.14, organ_gamma = 0.70, organ_decay = 0.08,
    /// Unsupported run in cells for tissue of stiffness 1.
    stand = 150.0,
    persist = 0.55,
    /// Tissue volume per unit of store; soft tissue swells with what it holds.
    swell = 9.0,
    /// Store per node that soft tissue keeps back from growth.
    keep = 0.30,
    /// Share of the light a node takes that wears off it and falls as dead matter.
    wear = 0.22,
    /// Exchange surface a node opens per unit it takes in: blades in light, hairs in wet ground, feelers on soft tissue.
    fringe_gain = 1.6, fringe_decay = 0.06,
    /// How far tissue in a crack forces it open.
    wedge = 0.0012,
    /// Living skin thinner than a cell, on any surface with light and damp or with food.
    film_gain = 0.08, film_decay = 0.02, film_litter = 0.0006,
    /// Deepest standing water a cave floor holds, in cells.
    pool = 5.0,
    /// Share of the living film a mouth takes per tick.
    graze = 0.30,
    /// Cells a limb runs before it may fork, for reach 0 and for reach 1.
    fork_min = 2.0, fork_max = 20.0,
    /// Pull of soft tissue between its grips, and how hard it pushes itself up off the ground.
    tension = 0.30, lift = 0.09,
    /// Size of a body of size 0 and of size 1, against one whose limbs grow two cells at a time; and what a side shoot keeps of it.
    tiny = 0.34, giant = 11.0, taper = 0.72,
    /// How much less each part costs to keep the larger the body is.
    thrift = 0.45,
    /// Nodes a body stops growing at, for size 0 and for size 1.
    small = 12.0, large = 2400.0,
    /// How fast a soft body packs soil aside into an open burrow.
    dig = 0.010,
    /// Pull of open air on matter-eaters that stand: young shed from height land further off.
    cast = 0.55,
    rooted = 0.62, loosen = 0.15, loosen_decay = 0.02,
    slack = 0.10, limb_gain = 0.24, limb_decay = 0.05, tread = 0.0010,
    jaw_gain = 0.055, jaw_decay = 0.008, guard_gain = 0.16, guard_decay = 0.003,
    hardy_gain = 0.02,
    skin_gain = 0.06, shoot_gain = 0.95, shoot_decay = 0.08, shoot_forks = 0.05,
    sense_gain = 0.06, sense_decay = 0.06, turn_for = 0.05,
    bite = 0.45, fill = 3.5, swells = 0.03,
    /// Ticks an earlier generation lives before it is buried, and how many of it are found again.
    elder = 260.0, fossils = 22.0,
    seed_at = 26.0, seed_cost = 9.0, seed_range = 70.0, drift = 0.12,
}
