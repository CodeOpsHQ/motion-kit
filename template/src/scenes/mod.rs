//! Scene registry. Add a new file here (e.g. `myvideo.rs`) with an `add(r)` function and call it below.
mod kit;
mod podman;

use crate::helpers::Reg;
use crate::scene::Scene;

pub fn all() -> Vec<Scene> {
    let mut r = Reg::default();
    podman::add(&mut r);
    kit::add(&mut r);
    r.0
}
