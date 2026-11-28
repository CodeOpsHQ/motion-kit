//! Kit backgrounds: seamless 16 s loops (clean, and with a rounded frame for screen recordings).
use crate::helpers::*;
use crate::paint::*;
use crate::scene::Els;
use crate::theme::c::*;

/// Rounded frame for screen recordings.
/// Recording area: CSS 180,130 1560x877.5 -> 4K: x=360 y=260 w=3120 h=1755 | 1080p: x=180 y=130 w=1560 h=877
fn frame() -> Els {
    div(180, 130, 1560, 877.5, o().radius(24).bg(BG).shadow(0, 30, 90, 0, rgba(0, 0, 0, 0.7)).shadow(0, 0, 0, 3, LINE))
}

pub fn add(r: &mut Reg) {
    r.add("BG_clean", 16, Els::new());
    r.add("BG_recording_frame", 16, frame());
    // Same frame with a small label (edit the text for each video)
    r.add("BG_recording_frame_labeled", 16, label("CODEOPS HQ") + frame());
}
