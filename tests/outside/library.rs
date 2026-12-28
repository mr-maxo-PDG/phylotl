use phylotl::{Look, Moment, Recipe, World};

#[test]
fn a_world_keeps_growing_the_same_after_its_picture_is_taken() {
    let recipe = Recipe::of_seed(11);
    let mut watched = World::grow(&recipe);
    let mut alone = watched.clone();
    let (early, late, late_alone) = std::thread::scope(|both| {
        let by_itself = both.spawn(|| {
            for _ in 0..40 { alone.step(); }
            alone.scene(&Moment::default()).picture_in(Look::Glass, 0.0).pixels
        });
        for _ in 0..20 { watched.step(); }
        let early = watched.scene(&Moment::default()).picture_in(Look::Glass, 0.0);
        for _ in 0..20 { watched.step(); }
        (early, watched.scene(&Moment::default()).picture_in(Look::Glass, 0.0).pixels, by_itself.join().expect("the world nobody looked at"))
    });
    assert_eq!(early.pixels.len(), early.wide * early.high);
    assert!(late == late_alone, "looking at a world changed it");
    assert!(late != early.pixels, "twenty ticks of life changed nothing");
}
