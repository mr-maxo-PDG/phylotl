use phylotl::{Moment, Recipe, World};

const PICTURES: usize = 60;
const TICKS_BETWEEN_PICTURES: usize = 4;

fn main() -> std::io::Result<()> {
    let seed = std::env::args().nth(1).map_or(405, |s| s.parse().expect("a seed is a whole number"));
    let dir = std::path::Path::new("out").join(format!("grow_{seed}"));
    std::fs::create_dir_all(&dir)?;

    let mut world = World::grow(&Recipe::of_seed(seed));
    for k in 0..PICTURES {
        let picture = world.scene(&Moment::default()).picture(0.0);
        std::fs::write(dir.join(format!("{k:03}.png")), picture.png())?;
        for _ in 0..TICKS_BETWEEN_PICTURES { world.step(); }
    }
    println!("{PICTURES} pictures in {}", dir.display());
    Ok(())
}
