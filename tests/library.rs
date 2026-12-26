use phylotl::{Moment, Recipe, World};

#[test]
fn a_world_keeps_growing_the_same_after_its_picture_is_taken() {
    let recipe = Recipe::of_seed(11);
    let mut watched = World::grow(&recipe);
    let mut alone = watched.clone();
    for _ in 0..20 { watched.step(); }
    let early = watched.scene(&Moment::default()).picture(0.0);
    assert_eq!(early.pixels.len(), early.wide * early.high);
    for _ in 0..20 { watched.step(); }
    for _ in 0..40 { alone.step(); }
    let late = |w: &World| w.scene(&Moment::default()).picture(0.0).pixels;
    assert!(late(&watched) == late(&alone), "looking at a world changed it");
    assert!(late(&watched) != early.pixels, "twenty ticks of life changed nothing");
}
