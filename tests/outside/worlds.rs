use std::process::Command;

#[test]
fn a_spring_at_the_foot_of_the_map_stays_inside_it() {
    let grown = Command::new(env!("CARGO_BIN_EXE_phylotl")).args(["--seed", "7", "--ticks", "1", "--tell", "--out", env!("CARGO_TARGET_TMPDIR")]).output().expect("phylotl runs");
    assert!(grown.status.success(), "{}", String::from_utf8_lossy(&grown.stderr));
}
