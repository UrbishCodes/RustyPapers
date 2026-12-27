//! Rusty: the RustyPapers crab. Painted per frame with egui, no sprites, no textures.
//!
//! The crab is the logo, point for point. Every shape below was flattened from
//! `rustypapers-icon.svg` (same paths, same gradients, same colours) and
//! triangulated, so the idle pose matches the logo exactly at any scale.
//! Fills are vertex-coloured meshes (gradients come from vertex colours).
//! Outlines are anti-aliased strokes.
//!
//! Wiring (unchanged from the previous version):
//!     let mut mascot = Mascot::new(session.pets, now);   // launch greeting: Excited 2s
//!     mascot.enabled = settings.show_mascot;
//!     mascot.update(ctx);                                // once per frame, before drawing
//!     mascot.show_docked(ui);                            // inside the sidebar bottom panel
//!     mascot.show_floating(ctx);                         // end of update()
//!     session.pets = mascot.pets;                        // persist on save
//!
//! Hooks: see `integration_notes` at the bottom.
//!
//! Clipping fix: the crab paints on its own Foreground layer, so later panels
//! (central panel, thumbnails) can no longer paint over its claws, page or legs.

use egui::{
    pos2, vec2, Align2, Area, Color32, FontId, Id, LayerId, Mesh, Order, Painter, Pos2, Rect,
    Sense, Shape, Stroke, Ui, Vec2,
};
use std::f32::consts::PI;
use std::time::Duration;

// Palette: identical to rustypapers-icon.svg
const INK: Color32 = Color32::from_rgb(0x2A, 0x0E, 0x08);
const LEG_A: Color32 = Color32::from_rgb(0xE4, 0x44, 0x1A);
const LEG_B: Color32 = Color32::from_rgb(0xDA, 0x3C, 0x16);
const CREST_C: Color32 = Color32::from_rgb(0xFF, 0x5F, 0x23);
const PAPER: Color32 = Color32::from_rgb(0xFB, 0xF5, 0xEC);
const FOLD_C: Color32 = Color32::from_rgb(0xC9, 0xBB, 0xB0);
const BADGE_C: Color32 = Color32::from_rgb(0xDD, 0x2D, 0x1A);
const TONGUE_C: Color32 = Color32::from_rgb(0xF0, 0x60, 0x4A);
const PAGE_LINE_C: Color32 = Color32::from_rgb(0xC7, 0xB9, 0xB1);
const SPARK: Color32 = Color32::from_rgb(0xF6, 0x87, 0x0B);
const GROUND: Color32 = Color32::from_rgb(0xDC, 0xC9, 0xBD);
const RED: Color32 = Color32::from_rgb(0xE5, 0x39, 0x35);
const TEAR: Color32 = Color32::from_rgb(0x9A, 0xD1, 0xF5);

const SHELL_STOPS: [(f32, [u8; 3]); 3] = [
    (0.0, [0xF2, 0x52, 0x20]),
    (0.55, [0xE5, 0x43, 0x1A]),
    (1.0, [0xB2, 0x2C, 0x10]),
];
const CLAW_STOPS: [(f32, [u8; 3]); 3] = [
    (0.0, [0xEE, 0x4B, 0x1B]),
    (0.6, [0xE0, 0x41, 0x1A]),
    (1.0, [0xBC, 0x30, 0x12]),
];

/// Click rect. Only this area is interactive; everything else is untouched.
/// Wide enough for the whole logo pose (crab + raised page).
const SIZE: Vec2 = Vec2::new(140.0, 104.0);
const SLEEP_AFTER: f64 = 45.0;
/// How far the body sinks while peeking (moodboard "Peeking / Hiding"):
/// crest and eyes above the dock's bottom edge, everything else behind
/// it. The edge is the mask — never clip the top, that chops the crest.
const PEEK_DROP: f32 = 36.0;
/// Claw angle (radians) when it is not holding the page.
const CLAW_DOWN: f32 = 1.7;
/// Scroll-sway: scrolling the PDF makes Rusty crab-walk sideways.
/// Lateral offset is a damped spring back to dock centre; impulses
/// come from Event::Scroll. Max sidestep in points.
const SWAY_MAX: f32 = 20.0;
const SWAY_K: f32 = 90.0;
const SWAY_C: f32 = 13.0;
/// Neglected: no pets for this long (app active) and Rusty does
/// his grumpy sideways crawl, then sits at home huffing.
const NEGLECT_AFTER: f64 = 240.0;
/// Grumpy sitting before he digs off to visit the cursor.
const GRUMPY_BEFORE_DIG: f64 = 45.0;
/// Fun digging-teleport timer while idle (at most this often).
const DIG_EVERY: f64 = 330.0;
/// Claw prop cycle interval.
const PROP_EVERY: f64 = 40.0;
/// Adaptive repaint: full rate only while something is actually
/// animating; idle breathing/blinking ticks slowly; unfocused or
/// disabled requests nothing at all. (Was: unconditional 50ms =
/// 20fps full-window redraw, ~11% of a core at idle.)
const REPAINT_ACTIVE_MS: u64 = 50;
const REPAINT_IDLE_MS: u64 = 250;
const REPAINT_ASLEEP_MS: u64 = 333;
/// Hard cap on live hearts. A pet spawns 6; under rapid petting the
/// oldest are recycled so the pile (and per-frame draw cost) stays
/// bounded no matter how forcefully Rusty is petted.
const HEARTS_CAP: usize = 30;
/// Unit heart outline (width 1, height ~0.90, bbox centred on the
/// origin), sampled from the classic parametric heart curve. Hearts
/// are drawn as a triangle-fan mesh scaled to size — NEVER as a text
/// glyph: the old `FontId::proportional(size)` heart had a
/// continuously varying size (20-38pt x pop x grow, per heart per
/// frame), so every distinct float size rasterised a fresh glyph
/// into egui's font atlas, growing it and forcing texture re-uploads
/// throughout a petting burst (the 200->400MB RAM jump, lag spikes
/// and freeze-after-stopping report). A scaled mesh touches no font.
/// The outline is star-shaped w.r.t. the origin (all fan cross
/// products share a sign — unit-tested), so the fan is exact.
const HEART_OUTLINE: [[f32; 2]; 28] = [
    [0.0000, -0.2356],
    [0.0055, -0.2663],
    [0.0408, -0.3410],
    [0.1212, -0.4175],
    [0.2390, -0.4519],
    [0.3657, -0.4209],
    [0.4633, -0.3300],
    [0.5000, -0.2044],
    [0.4633, -0.0713],
    [0.3657, 0.0535],
    [0.2390, 0.1673],
    [0.1212, 0.2720],
    [0.0408, 0.3632],
    [0.0055, 0.4281],
    [0.0000, 0.4519],
    [-0.0055, 0.4281],
    [-0.0408, 0.3632],
    [-0.1212, 0.2720],
    [-0.2390, 0.1673],
    [-0.3657, 0.0535],
    [-0.4633, -0.0713],
    [-0.5000, -0.2044],
    [-0.4633, -0.3300],
    [-0.3657, -0.4209],
    [-0.2390, -0.4519],
    [-0.1212, -0.4175],
    [-0.0408, -0.3410],
    [-0.0055, -0.2663],
];

/// Claw props. The PDF is home base: it returns between every
/// other prop, so it stays the most frequent (brand).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Prop {
    Pdf,
    Rose,
    Ball,
    Coffee,
    Star,
    Balloon,
    IceCream,
}
const PROP_SEQ: [Prop; 12] = [
    Prop::Pdf,
    Prop::Rose,
    Prop::Pdf,
    Prop::Ball,
    Prop::Pdf,
    Prop::Coffee,
    Prop::Pdf,
    Prop::Star,
    Prop::Pdf,
    Prop::Balloon,
    Prop::Pdf,
    Prop::IceCream,
];

/// Scripted behaviours layered over moods.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Routine {
    None,
    /// Neglected sideways crawl out and back.
    Walk,
    /// Sitting at home, grumpy, huffing.
    Grumpy,
    /// Dig down, pop up near the cursor, visit, dig back home.
    Dig,
}
/// Shoulder of the raised claw, in logo space.
const SHOULDER: [f32; 2] = [930.0, 498.0];

// ---------------------------------------------------------------------------
// Logo geometry (generated from rustypapers-icon.svg; do not hand-edit)
// ---------------------------------------------------------------------------

struct Part {
    v: &'static [[f32; 2]],
    t: &'static [u16],
}

impl Part {
    fn bbox(&self) -> [f32; 4] {
        let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for p in self.v {
            b[0] = b[0].min(p[0]);
            b[1] = b[1].min(p[1]);
            b[2] = b[2].max(p[0]);
            b[3] = b[3].max(p[1]);
        }
        b
    }
}

const P_LEG1: Part = Part {
    v: &[
        [424.0, 592.0],
        [414.2, 601.9],
        [406.1, 611.3],
        [399.6, 620.2],
        [394.4, 628.8],
        [390.2, 637.0],
        [386.8, 645.0],
        [384.0, 652.8],
        [381.4, 660.5],
        [378.8, 668.2],
        [376.0, 676.0],
        [365.6, 666.4],
        [358.5, 655.9],
        [354.3, 644.7],
        [352.8, 633.0],
        [354.0, 621.0],
        [357.6, 609.0],
        [363.3, 597.3],
        [371.1, 586.1],
        [380.8, 575.6],
        [392.0, 566.0],
    ],
    t: &[
        20, 0, 1, 20, 1, 2, 20, 2, 3, 20, 3, 4, 20, 4, 5, 20, 5, 6, 20, 6, 7, 20, 7, 8, 20, 8, 9,
        20, 9, 10, 20, 10, 11, 20, 11, 12, 20, 12, 13, 20, 13, 14, 20, 14, 15, 20, 15, 16, 20, 16,
        17, 20, 17, 18, 18, 19, 20,
    ],
};
const P_LEG2: Part = Part {
    v: &[
        [468.0, 612.0],
        [469.1, 619.0],
        [469.9, 625.5],
        [470.4, 631.7],
        [470.6, 637.6],
        [470.5, 643.2],
        [470.0, 648.7],
        [469.1, 654.1],
        [467.9, 659.4],
        [466.2, 664.7],
        [464.0, 670.0],
        [457.0, 666.5],
        [450.5, 662.0],
        [444.6, 656.6],
        [439.5, 650.4],
        [435.2, 643.5],
        [432.0, 636.0],
        [430.0, 628.0],
        [429.2, 619.6],
        [429.8, 610.9],
        [432.0, 602.0],
    ],
    t: &[
        20, 0, 1, 20, 1, 2, 20, 2, 3, 20, 3, 4, 20, 4, 5, 20, 5, 6, 20, 6, 7, 20, 7, 8, 20, 8, 9,
        20, 9, 10, 20, 10, 11, 20, 11, 12, 20, 12, 13, 20, 13, 14, 20, 14, 15, 20, 15, 16, 20, 16,
        17, 20, 17, 18, 18, 19, 20,
    ],
};
const P_LEG3: Part = Part {
    v: &[
        [902.0, 566.0],
        [907.8, 582.5],
        [911.8, 598.2],
        [914.2, 612.9],
        [915.0, 626.6],
        [914.0, 639.0],
        [911.4, 650.0],
        [907.0, 659.3],
        [901.0, 666.9],
        [893.4, 672.5],
        [884.0, 676.0],
        [885.9, 662.9],
        [886.7, 650.0],
        [886.7, 637.4],
        [885.7, 624.9],
        [884.0, 612.5],
        [881.6, 600.3],
        [878.5, 588.1],
        [874.8, 576.0],
        [870.6, 564.0],
        [866.0, 552.0],
    ],
    t: &[
        20, 0, 1, 20, 1, 2, 20, 2, 3, 20, 3, 4, 20, 4, 5, 20, 5, 6, 6, 7, 8, 6, 8, 9, 6, 9, 10, 6,
        10, 11, 6, 11, 12, 6, 12, 13, 6, 13, 14, 6, 14, 15, 6, 15, 16, 6, 16, 17, 6, 17, 18, 6, 18,
        19, 6, 19, 20,
    ],
};
const P_LEG4: Part = Part {
    v: &[
        [930.0, 512.0],
        [946.0, 518.7],
        [960.3, 527.6],
        [972.7, 538.6],
        [983.2, 551.1],
        [991.5, 565.0],
        [997.5, 579.8],
        [1001.1, 595.3],
        [1002.2, 611.0],
        [1000.5, 626.7],
        [996.0, 642.0],
        [993.5, 647.6],
        [991.0, 652.5],
        [988.4, 656.7],
        [985.7, 660.1],
        [983.0, 662.8],
        [980.3, 664.6],
        [977.6, 665.7],
        [975.0, 665.9],
        [972.5, 665.4],
        [970.0, 664.0],
        [968.5, 654.0],
        [966.4, 644.3],
        [963.8, 634.9],
        [960.5, 625.8],
        [956.8, 617.0],
        [952.4, 608.4],
        [947.6, 600.0],
        [942.2, 591.9],
        [936.4, 583.9],
        [930.0, 576.0],
    ],
    t: &[
        30, 0, 1, 30, 1, 2, 30, 2, 3, 30, 3, 4, 30, 4, 5, 30, 5, 6, 30, 6, 7, 30, 7, 8, 30, 8, 9,
        30, 9, 10, 30, 10, 11, 11, 12, 13, 11, 13, 14, 11, 14, 15, 11, 15, 16, 11, 16, 17, 11, 17,
        18, 11, 18, 19, 11, 19, 20, 11, 20, 21, 11, 21, 22, 11, 22, 23, 11, 23, 24, 11, 24, 25, 11,
        25, 26, 11, 26, 27, 11, 27, 28, 11, 28, 29, 11, 29, 30,
    ],
};
const P_CREST: Part = Part {
    v: &[
        [426.0, 478.0],
        [412.0, 416.0],
        [448.0, 399.0],
        [430.0, 370.0],
        [471.0, 360.0],
        [462.0, 329.0],
        [505.0, 326.0],
        [506.0, 294.0],
        [548.0, 299.0],
        [559.0, 268.0],
        [599.0, 280.0],
        [619.0, 252.0],
        [654.0, 270.0],
        [682.0, 246.0],
        [710.0, 270.0],
        [745.0, 252.0],
        [765.0, 280.0],
        [805.0, 268.0],
        [816.0, 299.0],
        [858.0, 294.0],
        [859.0, 326.0],
        [902.0, 329.0],
        [893.0, 360.0],
        [934.0, 370.0],
        [916.0, 399.0],
        [952.0, 416.0],
        [945.0, 480.0],
        [690.0, 520.0],
    ],
    t: &[
        27, 0, 1, 27, 1, 2, 27, 2, 3, 27, 3, 4, 27, 4, 5, 27, 5, 6, 27, 6, 7, 27, 7, 8, 27, 8, 9,
        27, 9, 10, 27, 10, 11, 27, 11, 12, 27, 12, 13, 27, 13, 14, 27, 14, 15, 27, 15, 16, 27, 16,
        17, 27, 17, 18, 27, 18, 19, 27, 19, 20, 27, 20, 21, 27, 21, 22, 27, 22, 23, 27, 23, 24, 27,
        24, 25, 25, 26, 27,
    ],
};
const P_BODY: Part = Part {
    v: &[
        [432.0, 482.0],
        [439.6, 452.1],
        [452.5, 423.9],
        [470.3, 397.7],
        [492.4, 373.9],
        [518.5, 352.8],
        [548.1, 334.7],
        [580.7, 320.0],
        [615.8, 309.1],
        [653.1, 302.3],
        [692.0, 300.0],
        [729.6, 302.4],
        [764.3, 309.2],
        [796.2, 320.3],
        [825.2, 335.3],
        [851.4, 354.0],
        [874.6, 376.0],
        [894.9, 401.1],
        [912.2, 429.0],
        [926.6, 459.4],
        [938.0, 492.0],
        [932.9, 503.3],
        [925.4, 514.4],
        [915.7, 525.2],
        [904.0, 535.7],
        [890.4, 545.9],
        [875.1, 555.6],
        [858.2, 565.0],
        [840.0, 573.9],
        [820.5, 582.2],
        [800.0, 590.0],
        [768.0, 572.0],
        [650.0, 582.0],
        [628.0, 602.0],
        [590.0, 572.0],
        [569.1, 563.9],
        [548.4, 555.9],
        [528.4, 547.8],
        [509.3, 539.6],
        [491.5, 531.1],
        [475.2, 522.3],
        [460.8, 513.1],
        [448.6, 503.4],
        [438.9, 493.0],
    ],
    t: &[
        43, 0, 1, 43, 1, 2, 43, 2, 3, 43, 3, 4, 43, 4, 5, 43, 5, 6, 43, 6, 7, 43, 7, 8, 43, 8, 9,
        43, 9, 10, 43, 10, 11, 43, 11, 12, 43, 12, 13, 43, 13, 14, 43, 14, 15, 43, 15, 16, 43, 16,
        17, 43, 17, 18, 43, 18, 19, 43, 19, 20, 43, 20, 21, 43, 21, 22, 43, 22, 23, 43, 23, 24, 43,
        24, 25, 43, 25, 26, 43, 26, 27, 43, 27, 28, 43, 28, 29, 29, 30, 31, 43, 29, 31, 43, 31, 32,
        32, 33, 34, 43, 32, 34, 43, 34, 35, 43, 35, 36, 43, 36, 37, 43, 37, 38, 43, 38, 39, 43, 39,
        40, 43, 40, 41, 41, 42, 43,
    ],
};
const P_HILITE: Part = Part {
    v: &[
        [440.0, 470.0],
        [451.1, 444.0],
        [466.0, 420.0],
        [484.5, 398.3],
        [506.4, 379.0],
        [531.2, 362.2],
        [558.8, 348.2],
        [588.7, 337.0],
        [620.8, 328.8],
        [654.7, 323.7],
        [690.0, 322.0],
        [673.0, 328.1],
        [652.7, 335.9],
        [629.9, 345.7],
        [605.4, 357.9],
        [580.0, 372.8],
        [554.6, 390.7],
        [530.1, 412.0],
        [507.3, 437.1],
        [487.0, 466.3],
        [470.0, 500.0],
    ],
    t: &[
        20, 0, 1, 20, 1, 2, 20, 2, 3, 20, 3, 4, 20, 4, 5, 5, 6, 7, 5, 7, 8, 5, 8, 9, 5, 9, 10, 5,
        10, 11, 5, 11, 12, 5, 12, 13, 5, 13, 14, 5, 14, 15, 5, 15, 16, 5, 16, 17, 5, 17, 18, 5, 18,
        19, 5, 19, 20,
    ],
};
const P_SHADOW: Part = Part {
    v: &[
        [560.0, 535.0],
        [568.1, 537.4],
        [576.5, 539.5],
        [585.2, 541.4],
        [594.2, 543.0],
        [603.4, 544.3],
        [613.0, 545.3],
        [622.8, 546.1],
        [632.9, 546.6],
        [643.3, 546.7],
        [654.1, 546.6],
        [665.1, 546.1],
        [676.5, 545.4],
        [688.2, 544.3],
        [700.2, 542.9],
        [712.5, 541.1],
        [725.2, 539.0],
        [738.2, 536.6],
        [751.5, 533.8],
        [765.2, 530.6],
        [779.3, 527.1],
        [793.7, 523.2],
        [808.4, 518.9],
        [823.5, 514.2],
        [839.0, 509.1],
        [854.9, 503.6],
        [871.2, 497.7],
        [887.8, 491.4],
        [904.8, 484.7],
        [922.2, 477.6],
        [931.6, 473.6],
        [938.0, 492.0],
        [932.9, 503.3],
        [925.4, 514.4],
        [915.7, 525.2],
        [904.0, 535.7],
        [890.4, 545.9],
        [875.1, 555.6],
        [858.2, 565.0],
        [840.0, 573.9],
        [820.5, 582.2],
        [800.0, 590.0],
        [768.0, 572.0],
        [650.0, 582.0],
        [628.0, 602.0],
        [590.0, 572.0],
        [569.1, 563.9],
        [560.0, 560.4],
    ],
    t: &[
        47, 0, 1, 47, 1, 2, 47, 2, 3, 47, 3, 4, 47, 4, 5, 47, 5, 6, 47, 6, 7, 47, 7, 8, 47, 8, 9,
        47, 9, 10, 47, 10, 11, 47, 11, 12, 47, 12, 13, 47, 13, 14, 29, 30, 31, 28, 29, 31, 27, 28,
        31, 26, 27, 31, 25, 26, 31, 24, 25, 31, 23, 24, 31, 22, 23, 31, 21, 22, 31, 20, 21, 31, 19,
        20, 31, 18, 19, 31, 18, 31, 32, 17, 18, 32, 16, 17, 32, 16, 32, 33, 15, 16, 33, 14, 15, 33,
        14, 33, 34, 47, 14, 34, 47, 34, 35, 47, 35, 36, 47, 36, 37, 47, 37, 38, 47, 38, 39, 39, 40,
        41, 39, 41, 42, 47, 39, 42, 47, 42, 43, 43, 44, 45, 47, 43, 45, 45, 46, 47,
    ],
};
const P_ARM_L: Part = Part {
    v: &[
        [356.0, 506.0],
        [359.3, 498.1],
        [364.4, 491.4],
        [370.9, 485.8],
        [378.7, 481.3],
        [387.5, 478.0],
        [397.2, 475.9],
        [407.5, 475.0],
        [418.2, 475.4],
        [429.1, 477.1],
        [440.0, 480.0],
        [432.0, 548.0],
        [423.0, 547.8],
        [414.1, 547.1],
        [405.4, 545.9],
        [397.0, 544.3],
        [389.0, 542.2],
        [381.5, 539.8],
        [374.5, 536.9],
        [368.2, 533.7],
        [362.7, 530.0],
        [358.0, 526.0],
    ],
    t: &[
        21, 0, 1, 21, 1, 2, 21, 2, 3, 21, 3, 4, 21, 4, 5, 21, 5, 6, 21, 6, 7, 21, 7, 8, 21, 8, 9,
        21, 9, 10, 21, 10, 11, 21, 11, 12, 21, 12, 13, 21, 13, 14, 21, 14, 15, 21, 15, 16, 21, 16,
        17, 21, 17, 18, 21, 18, 19, 19, 20, 21,
    ],
};
const P_CLAW_L: Part = Part {
    v: &[
        [428.0, 504.0],
        [430.6, 495.3],
        [435.8, 488.4],
        [443.2, 483.4],
        [452.6, 480.1],
        [463.8, 478.8],
        [476.2, 479.2],
        [489.8, 481.6],
        [504.2, 485.8],
        [519.0, 492.0],
        [534.0, 500.0],
        [546.1, 508.0],
        [557.1, 516.4],
        [567.0, 525.1],
        [575.6, 534.0],
        [582.8, 543.0],
        [588.4, 552.0],
        [592.5, 560.9],
        [594.9, 569.6],
        [595.4, 578.0],
        [594.0, 586.0],
        [584.2, 581.8],
        [574.1, 577.6],
        [564.0, 573.7],
        [553.9, 570.3],
        [544.2, 567.5],
        [535.1, 565.6],
        [526.7, 564.6],
        [519.2, 564.9],
        [512.9, 566.7],
        [508.0, 570.0],
        [515.9, 577.5],
        [525.1, 584.3],
        [535.1, 590.5],
        [545.6, 596.2],
        [556.2, 601.5],
        [566.8, 606.4],
        [576.7, 611.1],
        [585.8, 615.5],
        [593.7, 619.8],
        [600.0, 624.0],
        [594.4, 632.0],
        [586.1, 639.0],
        [575.6, 644.9],
        [563.3, 649.6],
        [549.5, 653.0],
        [534.6, 655.0],
        [519.1, 655.4],
        [503.2, 654.1],
        [487.4, 651.0],
        [472.0, 646.0],
        [459.7, 638.9],
        [449.2, 629.9],
        [440.4, 619.0],
        [433.5, 606.4],
        [428.2, 592.2],
        [424.8, 576.7],
        [423.0, 560.0],
        [423.0, 542.2],
        [424.6, 523.5],
    ],
    t: &[
        59, 0, 1, 59, 1, 2, 59, 2, 3, 59, 3, 4, 59, 4, 5, 59, 5, 6, 59, 6, 7, 59, 7, 8, 59, 8, 9,
        59, 9, 10, 59, 10, 11, 59, 11, 12, 59, 12, 13, 59, 13, 14, 59, 14, 15, 59, 15, 16, 59, 16,
        17, 59, 17, 18, 59, 18, 19, 19, 20, 21, 19, 21, 22, 19, 22, 23, 59, 19, 23, 59, 23, 24, 59,
        24, 25, 59, 25, 26, 59, 26, 27, 59, 27, 28, 59, 28, 29, 59, 29, 30, 59, 30, 31, 59, 31, 32,
        59, 32, 33, 36, 37, 38, 35, 36, 38, 35, 38, 39, 35, 39, 40, 34, 35, 40, 34, 40, 41, 33, 34,
        41, 59, 33, 41, 59, 41, 42, 59, 42, 43, 59, 43, 44, 59, 44, 45, 59, 45, 46, 59, 46, 47, 59,
        47, 48, 59, 48, 49, 59, 49, 50, 59, 50, 51, 59, 51, 52, 59, 52, 53, 59, 53, 54, 59, 54, 55,
        59, 55, 56, 59, 56, 57, 57, 58, 59,
    ],
};
const P_CLAW_R: Part = Part {
    v: &[
        [928.0, 498.0],
        [936.1, 490.8],
        [942.5, 483.6],
        [947.4, 476.3],
        [950.8, 469.1],
        [952.8, 461.8],
        [953.5, 454.4],
        [953.1, 446.9],
        [951.6, 439.4],
        [949.2, 431.7],
        [946.0, 424.0],
        [938.5, 414.0],
        [931.7, 403.3],
        [925.8, 392.0],
        [920.8, 380.2],
        [916.8, 368.0],
        [913.9, 355.6],
        [912.3, 343.1],
        [912.0, 330.6],
        [913.2, 318.2],
        [916.0, 306.0],
        [920.5, 295.6],
        [926.6, 287.4],
        [933.9, 281.3],
        [942.0, 277.5],
        [950.8, 276.0],
        [959.6, 276.9],
        [968.3, 280.3],
        [976.5, 286.2],
        [983.9, 294.8],
        [990.0, 306.0],
        [991.7, 311.3],
        [993.2, 316.3],
        [994.5, 321.1],
        [995.8, 325.7],
        [997.0, 330.0],
        [998.2, 334.1],
        [999.5, 337.9],
        [1000.8, 341.5],
        [1002.3, 344.9],
        [1004.0, 348.0],
        [1009.8, 342.2],
        [1016.2, 337.9],
        [1022.9, 335.2],
        [1029.8, 334.0],
        [1036.5, 334.2],
        [1042.9, 336.0],
        [1048.7, 339.3],
        [1053.6, 344.1],
        [1057.5, 350.3],
        [1060.0, 358.0],
        [1060.7, 361.5],
        [1061.4, 364.7],
        [1062.3, 367.7],
        [1063.4, 370.5],
        [1064.5, 373.0],
        [1065.8, 375.3],
        [1067.1, 377.3],
        [1068.6, 379.1],
        [1070.3, 380.7],
        [1072.0, 382.0],
        [1083.1, 381.2],
        [1092.2, 384.4],
        [1099.1, 391.0],
        [1103.8, 400.1],
        [1106.0, 411.2],
        [1105.6, 423.6],
        [1102.3, 436.6],
        [1096.1, 449.4],
        [1086.7, 461.4],
        [1074.0, 472.0],
        [1061.4, 479.2],
        [1047.9, 485.3],
        [1033.5, 490.2],
        [1018.6, 494.1],
        [1003.2, 497.0],
        [987.7, 498.9],
        [972.3, 499.9],
        [957.0, 500.1],
        [942.2, 499.4],
    ],
    t: &[
        79, 0, 1, 79, 1, 2, 79, 2, 3, 79, 3, 4, 10, 11, 12, 10, 12, 13, 10, 13, 14, 10, 14, 15, 10,
        15, 16, 10, 16, 17, 10, 17, 18, 9, 10, 18, 9, 18, 19, 9, 19, 20, 8, 9, 20, 8, 20, 21, 8,
        21, 22, 7, 8, 22, 7, 22, 23, 7, 23, 24, 7, 24, 25, 6, 7, 25, 6, 25, 26, 6, 26, 27, 6, 27,
        28, 5, 6, 28, 5, 28, 29, 5, 29, 30, 5, 30, 31, 5, 31, 32, 4, 5, 32, 4, 32, 33, 79, 4, 33,
        79, 33, 34, 79, 34, 35, 79, 35, 36, 79, 36, 37, 79, 37, 38, 79, 38, 39, 79, 39, 40, 79, 40,
        41, 79, 41, 42, 79, 42, 43, 79, 43, 44, 79, 44, 45, 79, 45, 46, 79, 46, 47, 79, 47, 48, 79,
        48, 49, 79, 49, 50, 79, 50, 51, 79, 51, 52, 79, 52, 53, 79, 53, 54, 79, 54, 55, 79, 55, 56,
        79, 56, 57, 79, 57, 58, 79, 58, 59, 79, 59, 60, 79, 60, 61, 79, 61, 62, 79, 62, 63, 79, 63,
        64, 79, 64, 65, 79, 65, 66, 79, 66, 67, 79, 67, 68, 79, 68, 69, 79, 69, 70, 79, 70, 71, 79,
        71, 72, 79, 72, 73, 79, 73, 74, 79, 74, 75, 79, 75, 76, 79, 76, 77, 77, 78, 79,
    ],
};
const P_MOUTH: Part = Part {
    v: &[
        [674.0, 460.0],
        [681.2, 458.5],
        [688.3, 457.2],
        [695.4, 456.1],
        [702.5, 455.2],
        [709.5, 454.5],
        [716.5, 454.0],
        [723.4, 453.7],
        [730.3, 453.6],
        [737.2, 453.7],
        [744.0, 454.0],
        [743.7, 461.0],
        [742.8, 467.6],
        [741.3, 473.8],
        [739.2, 479.6],
        [736.5, 485.0],
        [733.2, 490.0],
        [729.3, 494.6],
        [724.8, 498.8],
        [719.7, 502.6],
        [714.0, 506.0],
        [707.5, 504.1],
        [701.5, 501.6],
        [696.1, 498.5],
        [691.3, 494.8],
        [687.0, 490.5],
        [683.3, 485.6],
        [680.1, 480.1],
        [677.5, 474.0],
        [675.5, 467.3],
    ],
    t: &[
        29, 0, 1, 29, 1, 2, 29, 2, 3, 29, 3, 4, 29, 4, 5, 29, 5, 6, 29, 6, 7, 29, 7, 8, 29, 8, 9,
        29, 9, 10, 29, 10, 11, 29, 11, 12, 29, 12, 13, 29, 13, 14, 29, 14, 15, 29, 15, 16, 29, 16,
        17, 29, 17, 18, 29, 18, 19, 29, 19, 20, 29, 20, 21, 29, 21, 22, 29, 22, 23, 29, 23, 24, 29,
        24, 25, 29, 25, 26, 29, 26, 27, 27, 28, 29,
    ],
};
const P_TONGUE: Part = Part {
    v: &[
        [690.0, 488.0],
        [694.4, 485.5],
        [698.7, 483.5],
        [703.0, 482.1],
        [707.3, 481.3],
        [711.5, 481.0],
        [715.7, 481.3],
        [719.8, 482.1],
        [723.9, 483.5],
        [728.0, 485.5],
        [732.0, 488.0],
        [728.8, 491.0],
        [725.6, 493.6],
        [722.4, 495.8],
        [719.2, 497.6],
        [716.0, 499.0],
        [712.8, 500.0],
        [709.6, 500.6],
        [706.4, 500.8],
        [703.2, 500.6],
        [700.0, 500.0],
    ],
    t: &[
        20, 0, 1, 20, 1, 2, 20, 2, 3, 20, 3, 4, 20, 4, 5, 20, 5, 6, 20, 6, 7, 20, 7, 8, 20, 8, 9,
        20, 9, 10, 20, 10, 11, 20, 11, 12, 20, 12, 13, 20, 13, 14, 20, 14, 15, 20, 15, 16, 20, 16,
        17, 20, 17, 18, 18, 19, 20,
    ],
};
const P_PAGE: Part = Part {
    v: &[
        [990.9, 65.9],
        [1126.4, 86.6],
        [1178.3, 157.3],
        [1143.5, 384.6],
        [940.8, 353.6],
        [984.1, 70.9],
        [984.9, 68.4],
        [986.3, 66.7],
        [988.3, 65.9],
    ],
    t: &[
        8, 0, 1, 8, 1, 2, 8, 2, 3, 8, 3, 4, 8, 4, 5, 8, 5, 6, 6, 7, 8,
    ],
};
const P_FOLD: Part = Part {
    v: &[
        [1126.4, 86.6],
        [1178.3, 157.3],
        [1125.1, 141.1],
        [1122.3, 139.2],
        [1120.4, 136.8],
        [1119.6, 133.8],
        [1119.7, 130.1],
    ],
    t: &[6, 0, 1, 6, 1, 2, 6, 2, 3, 6, 3, 4, 4, 5, 6],
};
const P_BADGE: Part = Part {
    v: &[
        [1151.1, 169.3],
        [1154.7, 170.5],
        [1157.8, 172.7],
        [1160.0, 175.7],
        [1161.2, 179.3],
        [1161.2, 183.0],
        [1151.5, 246.3],
        [1150.4, 249.8],
        [1148.2, 252.9],
        [1145.1, 255.1],
        [1141.6, 256.3],
        [1137.8, 256.3],
        [988.6, 233.5],
        [985.0, 232.3],
        [981.9, 230.1],
        [979.7, 227.1],
        [978.5, 223.6],
        [978.5, 219.8],
        [988.2, 156.5],
        [989.3, 153.0],
        [991.5, 149.9],
        [994.5, 147.7],
        [998.1, 146.5],
        [1001.9, 146.5],
    ],
    t: &[
        23, 0, 1, 23, 1, 2, 23, 2, 3, 23, 3, 4, 23, 4, 5, 23, 5, 6, 23, 6, 7, 23, 7, 8, 23, 8, 9,
        23, 9, 10, 23, 10, 11, 23, 11, 12, 23, 12, 13, 23, 13, 14, 23, 14, 15, 23, 15, 16, 23, 16,
        17, 23, 17, 18, 23, 18, 19, 23, 19, 20, 23, 20, 21, 21, 22, 23,
    ],
};
const BODY_TOP: &[[f32; 2]] = &[
    [432.0, 482.0],
    [439.6, 452.1],
    [452.5, 423.9],
    [470.3, 397.7],
    [492.4, 373.9],
    [518.5, 352.8],
    [548.1, 334.7],
    [580.7, 320.0],
    [615.8, 309.1],
    [653.1, 302.3],
    [692.0, 300.0],
    [729.6, 302.4],
    [764.3, 309.2],
    [796.2, 320.3],
    [825.2, 335.3],
    [851.4, 354.0],
    [874.6, 376.0],
    [894.9, 401.1],
    [912.2, 429.0],
    [926.6, 459.4],
    [938.0, 492.0],
];
const BODY_BOT: &[[f32; 2]] = &[
    [938.0, 492.0],
    [932.9, 503.3],
    [925.4, 514.4],
    [915.7, 525.2],
    [904.0, 535.7],
    [890.4, 545.9],
    [875.1, 555.6],
    [858.2, 565.0],
    [840.0, 573.9],
    [820.5, 582.2],
    [800.0, 590.0],
    [768.0, 572.0],
    [650.0, 582.0],
    [628.0, 602.0],
    [590.0, 572.0],
    [569.1, 563.9],
    [548.4, 555.9],
    [528.4, 547.8],
    [509.3, 539.6],
    [491.5, 531.1],
    [475.2, 522.3],
    [460.8, 513.1],
    [448.6, 503.4],
    [438.9, 493.0],
    [432.0, 482.0],
];
const GLYPH_P0: &[[f32; 2]] = &[[1017.6, 172.2], [1011.1, 214.7]];
const GLYPH_P1: &[[f32; 2]] = &[
    [1016.9, 174.6],
    [1028.8, 176.4],
    [1038.1, 181.4],
    [1040.5, 188.8],
    [1036.0, 195.2],
    [1025.6, 197.2],
    [1013.7, 195.3],
];
const GLYPH_D0: &[[f32; 2]] = &[[1060.4, 181.2], [1054.6, 218.8]];
const GLYPH_D1: &[[f32; 2]] = &[
    [1060.4, 181.2],
    [1072.2, 183.1],
    [1083.4, 189.3],
    [1089.0, 199.3],
    [1087.3, 210.1],
    [1079.0, 218.0],
    [1066.5, 220.6],
    [1054.6, 218.8],
];
const GLYPH_F0: &[[f32; 2]] = &[[1111.2, 186.5], [1104.7, 229.0]];
const GLYPH_F1: &[[f32; 2]] = &[[1110.9, 188.5], [1135.6, 192.2]];
const GLYPH_F2: &[[f32; 2]] = &[[1107.9, 207.7], [1126.7, 210.6]];
const PAGE_LINE0: &[[f32; 2]] = &[[979.2, 268.5], [1102.7, 287.4]];
const PAGE_LINE1: &[[f32; 2]] = &[[974.9, 296.1], [1088.6, 313.5]];
const BB_X0: f32 = 307.0;
const BB_Y0: f32 = 57.9;
const BB_W: f32 = 879.3;
const BB_H: f32 = 626.1;

// Eye layout in logo space: centre, radii, big highlight, small highlight.
struct EyeSpec {
    c: [f32; 2],
    r: [f32; 2],
    h1: [f32; 2],
    h2: [f32; 2],
    /// +1 for the left eye, -1 for the right eye (mirrors lid slopes).
    side: f32,
}
const EYES: [EyeSpec; 2] = [
    EyeSpec {
        c: [610.0, 446.0],
        r: [38.0, 47.0],
        h1: [607.0, 428.0],
        h2: [624.0, 462.0],
        side: 1.0,
    },
    EyeSpec {
        c: [801.0, 430.0],
        r: [37.0, 48.0],
        h1: [798.0, 409.0],
        h2: [815.0, 444.0],
        side: -1.0,
    },
];

// ---------------------------------------------------------------------------
// Public API (unchanged)
// ---------------------------------------------------------------------------

/// Where Rusty lives. Bottom = docked bottom-centre of the window,
/// peeking up from the bottom edge (the default/start position).
/// Sidebar = docked in the left panel's bottom area.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Placement {
    Bottom,
    Sidebar,
    /// Floating at a screen position (top-left of the click rect).
    Free(Pos2),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mood {
    Idle,
    Reading,
    Searching,
    Found,
    NotFound,
    Snip,
    Excited,
    Working,
    Confused,
    Dizzy,
    Sleepy,
    Asleep,
    Happy,
    /// Neglected: drooped lids, frown, claws crossed, huffs.
    Grumpy,
}

impl Mood {
    /// Moods where the raised claw keeps holding the PDF page.
    fn holds_page(self) -> bool {
        matches!(
            self,
            Mood::Idle
                | Mood::Reading
                | Mood::Searching
                | Mood::Found
                | Mood::Excited
                | Mood::Happy
                | Mood::Snip
        )
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Event {
    SearchStart,
    /// `true` when the search returned at least one hit.
    SearchDone(bool),
    /// Signed scroll delta. Sign gives direction.
    Scroll(f32),
    /// Zoom factor. `8.0` means 800%.
    Zoom(f32),
    Highlight,
    TabChange,
    ThemeDark,
    /// OCR started: Rusty gets his laptop out (Working) until OcrDone.
    OcrStart,
    /// Long-running work (e.g. a global scan still running). Refreshable:
    /// repeated events extend Working without restarting its animation.
    Working,
    /// Process exit code. `0` triggers Excited.
    OcrDone(i32),
    Error,
    /// Any key or click. Wakes Asleep, resets the idle timer.
    Input,
}

struct Heart {
    pos: Pos2,
    born: f64,
    /// Heart width in points (mesh scale). Petting spawns a varied
    /// burst, not one size.
    size: f32,
    /// Horizontal drift while rising, points per second.
    drift: f32,
    /// Rise delay so the burst staggers instead of moving as one block.
    delay: f32,
}

/// ADR-124: hit rect shrunk to the opaque body (central 60%
/// width); bottom dock also only the visible strip. Transparent
/// peek/side areas pass clicks through to scrub/status beneath.
pub fn mascot_hit_rect(rect: Rect, bottom_dock: bool, reveal: f32) -> Rect {
    let w = rect.width() * 0.6;
    let x0 = rect.center().x - w / 2.0;
    let (y0, y1) = if bottom_dock {
        let h = 44.0 + (rect.height() - 44.0) * reveal.clamp(0.0, 1.0);
        (rect.max.y - h, rect.max.y)
    } else {
        (rect.min.y, rect.max.y)
    };
    Rect::from_min_max(pos2(x0, y0), pos2(x0 + w, y1))
}

pub struct Mascot {
    pub enabled: bool,
    pub pets: u32,
    /// Hide to a peeking strip when idle. Default on.
    pub peek: bool,
    pub placement: Placement,
    mood: Mood,
    now: f64,
    reveal: f32,
    /// Smoothed angle of the raised claw (0 = holding the page up).
    claw_ang: f32,
    hovered: bool,
    sidebar_rect: Option<Rect>,
    /// When the current timed mood expires.
    until: f64,
    /// When the current mood started. Drives transitions.
    since: f64,
    last_input: f64,
    last_scroll: f64,
    scroll_dir: f32,
    blink_at: f64,
    blink_next: f64,
    hearts: Vec<Heart>,
    /// When Rusty was last petted; drives the squash/wiggle/blush reaction.
    pet_at: f64,
    /// Direction to lean while being petted (-1 left, +1 right).
    pet_lean: f32,
    /// Scroll-sway lateral offset (points) and its spring velocity.
    sway_x: f32,
    sway_vel: f32,
    /// Scuttle phase for legs/bob while sidestepping.
    sway_phase: f32,
    sway_last: f64,
    /// Last pet time (neglect timer; launch counts as attention).
    last_pet: f64,
    prop_idx: usize,
    prop_next: f64,
    routine: Routine,
    routine_start: f64,
    /// Dig destination offset from home rect centre to cursor.
    dig_offset: Vec2,
    last_rect: Option<Rect>,
    cursor: Option<Pos2>,
    fun_next: f64,
    /// App sets this in fullscreen: routines don't start.
    pub suppressed: bool,
    /// True while the user is dragging Rusty (full-rate repaint).
    dragging: bool,
    /// Last update() timestamp; long gaps (unfocused/minimized)
    /// freeze the mascot clock instead of firing timers on return.
    last_update: f64,
}

impl Mascot {
    /// Starts in Excited for 2s (pairs with the "Restored N tabs" toast).
    pub fn new(pets: u32, now: f64) -> Self {
        let mut m = Self {
            enabled: true,
            pets,
            peek: true,
            placement: Placement::Bottom,
            mood: Mood::Idle,
            now,
            // Fully revealed for the launch greeting; update() sinks
            // him to the peek pose once the greeting ends (if peek on).
            reveal: 1.0,
            claw_ang: 0.0,
            hovered: false,
            sidebar_rect: None,
            until: now,
            since: now,
            last_input: now,
            last_scroll: f64::NEG_INFINITY,
            scroll_dir: 0.0,
            blink_at: f64::NEG_INFINITY,
            blink_next: now + 3.0,
            // Pre-sized to the cap: petting never reallocates.
            hearts: Vec::with_capacity(HEARTS_CAP),
            pet_at: f64::NEG_INFINITY,
            pet_lean: 0.0,
            sway_x: 0.0,
            sway_vel: 0.0,
            sway_phase: 0.0,
            sway_last: now,
            last_pet: now,
            prop_idx: 0,
            prop_next: now + PROP_EVERY,
            routine: Routine::None,
            routine_start: now,
            dig_offset: Vec2::ZERO,
            last_rect: None,
            cursor: None,
            fun_next: now + DIG_EVERY,
            suppressed: false,
            dragging: false,
            last_update: now,
        };
        m.set(Mood::Excited, now, 2.0);
        m
    }

    pub fn mood(&self) -> Mood {
        self.mood
    }

    fn set(&mut self, mood: Mood, t: f64, dur: f64) {
        self.mood = mood;
        self.since = t;
        self.until = t + dur;
    }

    /// Settings toggle. Turning off disables every mascot function:
    /// update/show/notify/pet all early-return, no timers advance,
    /// no repaint is ever requested. Turning back on resets the
    /// timers so neglected/dig/sleep don't fire instantly from
    /// stale timestamps, and Rusty greets briefly.
    pub fn set_enabled(&mut self, on: bool, t: f64) {
        if on && !self.enabled {
            self.routine = Routine::None;
            self.hearts.clear();
            self.sway_x = 0.0;
            self.sway_vel = 0.0;
            self.dragging = false;
            self.hovered = false;
            self.reveal = 1.0;
            self.last_pet = t;
            self.last_input = t;
            self.last_update = t;
            self.fun_next = t + DIG_EVERY;
            self.prop_next = t + PROP_EVERY;
            self.blink_next = t + 3.0;
            self.set(Mood::Excited, t, 2.0);
        }
        self.enabled = on;
    }

    pub fn notify(&mut self, ev: Event, t: f64) {
        if !self.enabled {
            return;
        }
        self.last_input = t;

        // Wake-on-input: only Input clears Asleep. Other events are ignored while asleep.
        if matches!(ev, Event::Input) {
            if self.mood == Mood::Asleep {
                self.set(Mood::Idle, t, 0.0);
            }
            return;
        }
        if self.mood == Mood::Asleep {
            return;
        }

        match ev {
            Event::SearchStart => self.set(Mood::Searching, t, 3.0),
            Event::SearchDone(found) => {
                if found {
                    self.set(Mood::Found, t, 2.0);
                } else {
                    self.set(Mood::NotFound, t, 2.5);
                }
            }
            Event::Scroll(dy) => {
                if dy != 0.0 {
                    // Crab-walk: scrolling sidesteps Rusty. Scrolling
                    // down through the document (dy < 0 in egui delta
                    // terms) steps right, scrolling up steps left.
                    // Asleep never reaches here (early return above);
                    // Sleepy barely stirs, Working sways gently at
                    // the laptop.
                    let scale = match self.mood {
                        Mood::Sleepy => 0.25,
                        Mood::Working => 0.35,
                        _ => 1.0,
                    };
                    self.sway_vel += sway_impulse(dy, scale);
                    if matches!(self.mood, Mood::Idle | Mood::Reading) {
                        self.mood = Mood::Reading;
                        self.scroll_dir = dy.signum();
                        self.last_scroll = t;
                        self.since = t;
                    }
                }
            }
            Event::Zoom(z) => {
                if z > 8.0 {
                    self.set(Mood::Dizzy, t, 2.25);
                }
            }
            Event::Highlight => self.set(Mood::Snip, t, 0.7),
            Event::TabChange => self.set(Mood::Excited, t, 1.6),
            Event::ThemeDark => self.set(Mood::Sleepy, t, 2.0),
            Event::OcrStart | Event::Working => {
                if self.mood == Mood::Working {
                    // Extend without restarting the typing animation.
                    self.until = self.until.max(t + 4.0);
                } else {
                    self.set(Mood::Working, t, 4.0);
                }
            }
            Event::OcrDone(code) => {
                if code == 0 {
                    self.set(Mood::Excited, t, 1.6);
                }
            }
            Event::Error => self.set(Mood::Confused, t, 2.5),
            Event::Input => {}
        }
    }

    /// Click on Rusty: counts a pet and he reacts properly — ^^ eyes,
    /// squash-and-stretch bounce, wiggle, deep blush, claws up, and a
    /// burst of big varied hearts. Repeated pets keep the energy up.
    pub fn pet(&mut self, t: f64, at: Pos2) {
        if !self.enabled {
            return;
        }
        self.pets += 1;
        self.pet_at = t;
        self.last_pet = t;
        // Petting breaks any routine immediately (grumpy included).
        self.routine = Routine::None;
        self.fun_next = self.fun_next.max(t + 120.0);
        // Lean toward the click side; alternate a little so rapid pets wiggle.
        self.pet_lean = if self.pets.is_multiple_of(2) {
            -1.0
        } else {
            1.0
        };
        self.set(Mood::Happy, t, 1.6);
        // Recycle the oldest hearts BEFORE the burst so the Vec
        // never exceeds its pre-sized capacity (push-then-drain
        // reallocates once the pile passes the cap).
        if self.hearts.len() + 6 > HEARTS_CAP {
            let excess = self.hearts.len() + 6 - HEARTS_CAP;
            self.hearts.drain(..excess);
        }
        // Deterministic pseudo-random burst: 6 hearts, 20-38pt, staggered.
        for k in 0..6 {
            let seed = (self.pets as f32 * 12.9898 + k as f32 * 78.233).sin() * 43758.547;
            let frac = seed.fract().abs();
            let spread = (k as f32 - 2.5) * 13.0 + (frac - 0.5) * 10.0;
            self.hearts.push(Heart {
                pos: at + vec2(spread, -6.0 - frac * 14.0),
                born: t,
                size: 20.0 + frac * 18.0,
                drift: spread * 0.55,
                delay: k as f32 * 0.07,
            });
        }
    }

    /// Petting reaction envelope: 0 at rest, peaks shortly after a pet,
    /// decays smoothly over ~0.9s. Drives squash, bounce, blush, claws.
    fn pet_k(&self, t: f64) -> f32 {
        let age = (t - self.pet_at) as f32;
        if !(0.0..0.95).contains(&age) {
            return 0.0;
        }
        let attack = (age / 0.12).min(1.0);
        let decay = 1.0 - ((age - 0.12) / 0.83).clamp(0.0, 1.0);
        attack * decay * decay
    }

    fn tick(&mut self, t: f64) {
        if self.mood != Mood::Asleep && t - self.last_input >= SLEEP_AFTER {
            self.mood = Mood::Asleep;
        }
        match self.mood {
            Mood::Asleep => {}
            Mood::Reading => {
                if t - self.last_scroll > 1.2 {
                    self.mood = Mood::Idle;
                }
            }
            _ => {
                if t >= self.until {
                    self.mood = Mood::Idle;
                }
            }
        }
        // Blink scheduler: pseudo-random 3-5s, suppressed while asleep.
        if self.mood != Mood::Asleep && t >= self.blink_next {
            self.blink_at = t;
            self.blink_next = t + 3.0 + (t * 7.0).fract() * 2.0;
        }
    }

    /// Freeze the mascot clock across a long gap (window unfocused
    /// or minimized): shift every timer forward by the gap so
    /// neglected/dig/sleep don't fire the moment focus returns.
    fn shift_timers(&mut self, gap: f64) {
        self.until += gap;
        self.since += gap;
        self.last_input += gap;
        self.last_pet += gap;
        self.prop_next += gap;
        self.routine_start += gap;
        self.fun_next += gap;
        self.blink_next += gap;
        if self.blink_at.is_finite() {
            self.blink_at += gap;
        }
        if self.pet_at.is_finite() {
            self.pet_at += gap;
        }
        if self.last_scroll.is_finite() {
            self.last_scroll += gap;
        }
        for h in &mut self.hearts {
            h.born += gap;
        }
    }

    /// Is anything visibly moving right now? Drives full-rate
    /// repaint; everything else idles on the slow tick.
    fn is_animating(&self, t: f64, reveal_target: f32, claw_target: f32) -> bool {
        self.dragging
            || self.routine != Routine::None
            || !self.hearts.is_empty()
            || self.pet_k(t) > 0.0
            || self.sway_x.abs() > 0.1
            || self.sway_vel.abs() > 1.0
            || (self.reveal - reveal_target).abs() > 0.01
            || (self.claw_ang - claw_target).abs() > 0.01
            || t - self.blink_at < 0.12
            || (PROP_SEQ[self.prop_idx] != Prop::Pdf
                && self.reveal > 0.5
                && self.mood != Mood::Asleep)
            || matches!(
                self.mood,
                Mood::Reading
                    | Mood::Searching
                    | Mood::Found
                    | Mood::NotFound
                    | Mood::Snip
                    | Mood::Excited
                    | Mood::Working
                    | Mood::Confused
                    | Mood::Dizzy
                    | Mood::Sleepy
                    | Mood::Happy
                    | Mood::Grumpy
            )
    }

    /// Call once per frame, before drawing.
    pub fn update(&mut self, ctx: &egui::Context) {
        if !self.enabled {
            return;
        }
        let t = ctx.input(|i| i.time);
        self.now = t;

        // Unfocused/minimized: freeze everything, request nothing.
        // egui repaints on focus return; the gap shift below then
        // resumes timers exactly where they left off.
        let focused = ctx.input(|i| i.focused && !i.viewport().minimized.unwrap_or(false));
        if t - self.last_update > 2.0 {
            self.shift_timers(t - self.last_update);
        }
        self.last_update = t;
        if !focused {
            self.hovered = false;
            return;
        }

        // Any click or key counts as activity.
        let active = ctx.input(|i| {
            i.pointer.any_click()
                || i.events
                    .iter()
                    .any(|e| matches!(e, egui::Event::Key { pressed: true, .. }))
        });
        if active {
            self.notify(Event::Input, t);
        }

        self.tick(t);
        self.cursor = ctx.pointer_hover_pos();
        self.routines(t);

        // Peek: reveal when hovered or when something is happening.
        let busy = !matches!(self.mood, Mood::Idle | Mood::Asleep) || self.routine != Routine::None;
        let target = if !self.peek || self.hovered || busy {
            1.0
        } else {
            0.0
        };
        self.reveal += (target - self.reveal) * 0.3;

        // The raised claw lowers when it has no page to hold, and while
        // peeking: the moodboard peek has no page poking over the edge.
        let claw_target = if self.mood == Mood::Grumpy {
            // Right claw folded down across the body (crossed arms).
            1.15
        } else if self.mood == Mood::Confused && target > 0.0 {
            // Raised claw comes in to the cheek (moodboard "Confused").
            0.55
        } else if self.mood.holds_page() && target > 0.0 {
            0.0
        } else {
            CLAW_DOWN
        };
        self.claw_ang += (claw_target - self.claw_ang) * 0.25;

        // Scroll-sway spring: sidestep decays back to dock centre.
        let dt = ((t - self.sway_last) as f32).clamp(0.0, 0.05);
        self.sway_last = t;
        let (x, v) = sway_step(self.sway_x, self.sway_vel, dt);
        self.sway_x = x;
        self.sway_vel = v;
        self.sway_phase += self.sway_vel.abs() * dt * 0.55;

        self.hearts.retain(|h| t - h.born < 1.7);

        // Adaptive repaint: full rate while animating, slow tick
        // for idle breathing/blinking (scheduled onto the next
        // blink so it never gets skipped by the slow tick).
        let delay = if self.is_animating(t, target, claw_target) {
            Duration::from_millis(REPAINT_ACTIVE_MS)
        } else {
            idle_repaint_delay(
                self.mood == Mood::Asleep,
                self.blink_next - t,
                self.blink_at + 0.12 - t,
            )
        };
        ctx.request_repaint_after(delay);
    }

    /// Neglected walk/grumpy, digging teleport, prop cycling.
    /// Triggers: no pet for NEGLECT_AFTER while Idle/Reading ->
    /// Walk (6s) -> Grumpy (huffing at home) -> after
    /// GRUMPY_BEFORE_DIG more seconds, Dig to the cursor. A fun
    /// Dig also fires on its own every DIG_EVERY while idle.
    /// Never while asleep, suppressed (fullscreen), or hidden.
    fn routines(&mut self, t: f64) {
        // Prop cycling pauses during routines; PDF resumes after.
        if self.routine == Routine::None && t >= self.prop_next {
            self.prop_idx = (self.prop_idx + 1) % PROP_SEQ.len();
            self.prop_next = t + PROP_EVERY;
        }
        match self.routine {
            Routine::None => {
                if self.suppressed || !matches!(self.mood, Mood::Idle | Mood::Reading) {
                    return;
                }
                if t - self.last_pet >= NEGLECT_AFTER {
                    self.routine = Routine::Walk;
                    self.routine_start = t;
                } else if t >= self.fun_next && self.cursor.is_some() {
                    self.start_dig(t);
                }
            }
            Routine::Walk => {
                self.sway_phase += 0.22;
                if t - self.routine_start >= 6.0 {
                    self.routine = Routine::Grumpy;
                    self.routine_start = t;
                    self.set(Mood::Grumpy, t, 9999.0);
                }
            }
            Routine::Grumpy => {
                if t - self.routine_start >= GRUMPY_BEFORE_DIG
                    && self.cursor.is_some()
                    && !self.suppressed
                {
                    self.start_dig(t);
                }
            }
            Routine::Dig => {
                if t - self.routine_start >= DIG_TOTAL {
                    self.routine = Routine::None;
                    self.last_pet = t; // visit counts as attention
                    self.fun_next = t + DIG_EVERY;
                    self.set(Mood::Idle, t, 0.0);
                }
            }
        }
    }

    fn start_dig(&mut self, t: f64) {
        if let (Some(cursor), Some(rect)) = (self.cursor, self.last_rect) {
            self.dig_offset = cursor - rect.center();
            self.routine = Routine::Dig;
            self.routine_start = t;
            self.set(Mood::Excited, t, DIG_TOTAL);
        } else {
            self.fun_next = t + 60.0;
        }
    }

    /// Current routine pose: (offset from home, sink 0..1, digging).
    fn routine_pose(&self, t: f64) -> (Vec2, f32, bool) {
        let e = (t - self.routine_start) as f32;
        match self.routine {
            Routine::None | Routine::Grumpy => (Vec2::ZERO, 0.0, false),
            Routine::Walk => (vec2(walk_x(e), 0.0), 0.0, false),
            Routine::Dig => {
                let (sink, at_target, digging) = dig_pose(e);
                let off = if at_target {
                    self.dig_offset
                } else {
                    Vec2::ZERO
                };
                (off, sink, digging)
            }
        }
    }

    /// Keep the sidebar bounds fresh while floating, so dropping
    /// Rusty back over the sidebar re-docks him. (Wiring helper the
    /// app calls when placement is Free; show_docked records the
    /// rect itself while docked.)
    pub fn note_sidebar_rect(&mut self, rect: Rect) {
        self.sidebar_rect = Some(rect);
    }

    /// Docked copy, drawn inside the left panel. Call from a bottom panel in the sidebar.
    pub fn show_docked(&mut self, ui: &mut Ui) {
        self.sidebar_rect = Some(ui.max_rect());
        if !self.enabled || self.placement != Placement::Sidebar {
            return;
        }
        let screen = ui.ctx().content_rect();
        let (rect, _) = ui.allocate_exact_size(SIZE, Sense::hover());
        self.render(ui, rect, screen);
    }

    /// Overlay copy, drawn over the window: floating when Free,
    /// bottom-centre dock when Bottom (rect bottom = window bottom,
    /// so peek sinks him behind the window's bottom edge and hover
    /// reveals him upward over the scrub/status area).
    pub fn show_floating(&mut self, ctx: &egui::Context) {
        if !self.enabled {
            return;
        }
        let screen = ctx.content_rect();
        let pos = match self.placement {
            Placement::Free(pos) => pos,
            Placement::Bottom => bottom_dock_pos(screen),
            Placement::Sidebar => return,
        };
        Area::new(Id::unique("rusty_mascot"))
            .fixed_pos(pos)
            .order(Order::Foreground)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(SIZE, Sense::hover());
                self.render(ui, rect, screen);
            });
    }

    /// Overlay at an explicit position (ADR-117 start screen:
    /// bottom-right with margin). Returns the rect used.
    pub fn show_at(&mut self, ctx: &egui::Context, pos: Pos2) -> Rect {
        let screen = ctx.content_rect();
        let rect = Rect::from_min_size(pos, SIZE);
        if self.enabled {
            Area::new(Id::unique("rusty_mascot_start"))
                .fixed_pos(pos)
                .order(Order::Foreground)
                .show(ctx, |ui| {
                    let (r, _) = ui.allocate_exact_size(SIZE, Sense::hover());
                    self.render(ui, r, screen);
                });
        }
        rect
    }

    /// Shared interaction + paint for both placements.
    fn render(&mut self, ui: &mut Ui, rect: Rect, screen: Rect) {
        self.last_rect = Some(rect);
        let clip_top = self.clip_top(rect);
        // Hit area: whole rect docked/floating (hovering the peeking
        // head must reveal). Bottom dock: only the visible strip at
        // the window's bottom edge, growing as he rises — the scrub
        // track and status controls behind him stay clickable.
        let hit = mascot_hit_rect(rect, self.placement == Placement::Bottom, self.reveal);

        // Same id in both placements so a drag keeps its grip when it detaches.
        let resp = ui
            .interact(hit, Id::unique("rusty_hit"), Sense::click_and_drag())
            .on_hover_text("Rusty: click to pet, drag to move");
        self.hovered = resp.hovered();

        self.dragging = resp.dragged();
        if resp.dragged() {
            let delta = resp.drag_delta();
            self.placement = match self.placement {
                Placement::Sidebar | Placement::Bottom => Placement::Free(rect.min + delta),
                Placement::Free(p) => Placement::Free(clamp_to(p + delta, screen)),
            };
        }
        if resp.drag_stopped() {
            if let Placement::Free(p) = self.placement {
                let centre = p + SIZE * 0.5;
                if near_bottom_dock(centre, screen) {
                    // Dropped near bottom centre: re-dock there.
                    self.placement = Placement::Bottom;
                } else if let Some(sb) = self.sidebar_rect {
                    // Dropped over the sidebar: dock again.
                    if sb.contains(centre) {
                        self.placement = Placement::Sidebar;
                    }
                }
            }
        }
        if resp.clicked() {
            let at = resp.interact_pointer_pos().unwrap_or(rect.center());
            let now = self.now;
            self.pet(now, at);
        }

        let resp = resp.context_menu(|ui| {
            if ui.button("Dock to bottom").clicked() {
                self.placement = Placement::Bottom;
                ui.close();
            }
            if ui.button("Dock to sidebar").clicked() {
                self.placement = Placement::Sidebar;
                ui.close();
            }
            ui.checkbox(&mut self.peek, "Peek when idle");
        });
        let _ = resp;

        // Own Foreground layer: panels drawn later can never cover or clip the crab.
        let full = ui
            .ctx()
            .layer_painter(LayerId::new(Order::Foreground, Id::unique("rusty_paint")));
        let pointer = ui.ctx().pointer_hover_pos();
        self.draw(&full, rect, screen, self.now, pointer, clip_top);
    }

    /// Top edge of the clip area. Peeking sinks the body behind the
    /// rect's bottom edge (draw() clips there); the head above the edge
    /// is never clipped. Slack covers bounce and the raised page.
    fn clip_top(&self, rect: Rect) -> f32 {
        rect.min.y - 12.0
    }

    fn draw(
        &self,
        full: &Painter,
        rect: Rect,
        screen: Rect,
        t: f64,
        pointer: Option<Pos2>,
        clip_top: f32,
    ) {
        let ts = t as f32;
        let m = self.mood;
        let asleep = m == Mood::Asleep;
        let bouncy = matches!(m, Mood::Found | Mood::Excited | Mood::Happy);

        // Routine pose (neglected walk / digging teleport).
        let (mut routine_off, sink, digging) = self.routine_pose(t);
        // Keep the visit inside the window.
        routine_off.x = routine_off
            .x
            .clamp(screen.min.x - rect.min.x, screen.max.x - rect.max.x);
        routine_off.y = routine_off
            .y
            .clamp(screen.min.y - rect.min.y, screen.max.y - rect.max.y);
        let ground_y = rect.max.y + routine_off.y;
        // Clip: sides get slack for claws/sway/routine travel;
        // bottom cuts legs while peeking, and masks the body
        // below the ground line while digging.
        let clip_bottom = if digging || sink > 0.0 {
            ground_y - 2.0
        } else {
            rect.max.y + routine_off.y + 8.0 * self.reveal
        };
        let clip = Rect::from_min_max(
            pos2(
                (rect.min.x + routine_off.x).min(rect.min.x) - 6.0 - SWAY_MAX,
                clip_top.min(rect.min.y + routine_off.y - 12.0),
            ),
            pos2(
                (rect.max.x + routine_off.x).max(rect.max.x) + 6.0 + SWAY_MAX,
                clip_bottom,
            ),
        );
        let p = &full.with_clip_rect(clip);

        // Logo -> screen scale. Bottom-centre aligned inside the rect.
        let s = (SIZE.x / BB_W).min(SIZE.y / BB_H);
        let base = rect.min + vec2((SIZE.x - BB_W * s) * 0.5, SIZE.y - BB_H * s);
        let peek_shift = PEEK_DROP * (1.0 - self.reveal);

        // Body motion
        let mut dy = if asleep {
            1.2 * (ts * 0.8).sin()
        } else {
            2.0 * (ts * 1.6).sin()
        };
        if bouncy {
            dy -= 6.0 * (ts * 9.0).sin().abs();
        }
        let pet_k = self.pet_k(t);
        let pet_age = (t - self.pet_at) as f32;
        let sway = if m == Mood::Dizzy {
            2.4 * (ts * 11.0).sin()
        } else if pet_k > 0.0 {
            // Wiggle + lean into the petting hand.
            self.pet_lean * 3.2 * pet_k + 2.6 * pet_k * (pet_age * 26.0).sin()
        } else {
            0.0
        };
        if pet_k > 0.0 {
            // Extra happy bounce on top of the Happy bob.
            dy -= 7.0 * pet_k * (pet_age * 14.0).sin().abs();
        }
        // Scroll-sway: scuttle bob while sidestepping.
        let sway_act = if self.routine == Routine::Walk {
            0.85
        } else {
            (self.sway_vel.abs() / 140.0).clamp(0.0, 1.0)
        };
        dy -= 2.4 * sway_act * self.sway_phase.sin().abs();
        let sway = sway + self.sway_x;

        let ground_tf = Tf::new(base + routine_off + vec2(self.sway_x * 0.85, 0.0), s);
        // Squash-and-stretch: wider + shorter at peak pet, anchored at the
        // ground line so feet stay planted.
        let (squash, stretch_x) = pet_squash(pet_k, pet_age);
        // Lean into the sidestep direction, pivoting at the feet.
        let lean = (self.sway_vel * 0.00045).clamp(-0.06, 0.06);
        let tf = Tf::squashed(
            base + routine_off
                + vec2(
                    sway,
                    dy + peek_shift + sink * 88.0 + BB_H * s * (1.0 - squash),
                ),
            s * stretch_x,
            s * squash,
        )
        .rot([680.0, 665.0], lean);

        // Ground shadow: fixed, never bobs.
        p.add(Shape::ellipse_filled(
            ground_tf.at([680.0, 662.0]),
            vec2(365.0 * s, 22.0 * s),
            GROUND,
        ));

        // Digging hole + flying dirt at the ground line.
        if digging || sink > 0.0 {
            let hole_c = pos2(rect.center().x + routine_off.x, ground_y - 3.0);
            p.add(Shape::ellipse_filled(
                hole_c,
                vec2(52.0, 10.0),
                Color32::from_rgb(0x3A, 0x2A, 0x1E),
            ));
            p.add(Shape::ellipse_filled(
                hole_c,
                vec2(38.0, 7.0),
                Color32::from_rgb(0x1E, 0x14, 0x0E),
            ));
            if digging {
                for k in 0..14 {
                    let seed = (k as f32 * 37.7).sin().abs();
                    let ph = (ts * 2.2 + seed).fract();
                    let dir = if k % 2 == 0 { -1.0 } else { 1.0 };
                    let pos = hole_c
                        + vec2(
                            dir * (14.0 + 44.0 * ph) * (0.5 + seed),
                            -34.0 * ph * (1.0 - ph) * 2.2,
                        );
                    p.add(Shape::circle_filled(
                        pos,
                        2.0 + 2.4 * seed,
                        Color32::from_rgb(0x6B, 0x4A, 0x2E),
                    ));
                }
            }
        }

        // Legs, crest, body. While sidestepping the leg pairs
        // scuttle in antiphase (crab-walk).
        for (i, (part, col)) in [
            (&P_LEG1, LEG_A),
            (&P_LEG2, LEG_A),
            (&P_LEG3, LEG_B),
            (&P_LEG4, LEG_B),
        ]
        .iter()
        .enumerate()
        {
            let ph = self.sway_phase + if i % 2 == 0 { 0.0 } else { PI };
            let ltf = Tf {
                o: tf.o + vec2(3.5 * sway_act * ph.sin(), -2.0 * sway_act * ph.cos().abs()),
                ..tf
            };
            fill_part(p, &ltf, part, |_, _| *col);
            stroke_poly(p, &ltf, part.v, 13.0, INK, true);
        }
        fill_part(p, &tf, &P_CREST, |_, _| CREST_C);
        stroke_poly(p, &tf, P_CREST.v, 12.0, INK, true);

        fill_part(p, &tf, &P_BODY, |v, bb| grad(v, bb, 0.25, &SHELL_STOPS));
        stroke_poly(
            p,
            &tf,
            BODY_TOP,
            5.0,
            Color32::from_rgba_unmultiplied(0x2A, 0x0E, 0x08, 90),
            false,
        );
        let hi = Color32::from_rgba_unmultiplied(0xF2, 0x58, 0x2A, 140);
        let sh = Color32::from_rgba_unmultiplied(0xA5, 0x26, 0x0C, 140);
        fill_part(p, &tf, &P_HILITE, |_, _| hi);
        fill_part(p, &tf, &P_SHADOW, |_, _| sh);
        stroke_poly(p, &tf, BODY_BOT, 13.0, INK, false);

        // Cheeks + mouth sit below the peek edge; gate them until Rusty
        // has risen enough that the edge no longer slices his face.
        if self.reveal > 0.05 {
            // Sniffing the rose deepens the blush too.
            let blush = if PROP_SEQ[self.prop_idx] == Prop::Rose && self.routine == Routine::None {
                self.pet_k(t).max(0.55)
            } else {
                self.pet_k(t)
            };
            let cheek =
                Color32::from_rgba_unmultiplied(0xFF, 0x6E, 0x52, (140.0 + 100.0 * blush) as u8);
            for c in [[572.0, 488.0], [842.0, 478.0]] {
                p.add(Shape::ellipse_filled(
                    tf.at(c),
                    vec2((26.0 + 12.0 * blush) * s, (15.0 + 7.0 * blush) * s),
                    cheek,
                ));
            }
        }

        // Eyes
        self.draw_eyes(p, &tf, t, pointer);

        // Mouth
        if self.reveal > 0.05 {
            self.draw_mouth(p, &tf);
        }

        // Left arm + big claw. While petted it lifts and waves too,
        // so both claws go up (right claw waves via `wave` below).
        let pet_lift = if pet_k > 0.0 {
            -0.22 * pet_k + 0.10 * pet_k * (pet_age * 18.0).sin()
        } else if m == Mood::Grumpy {
            0.55 // left claw folded across too: arms crossed
        } else {
            0.0
        };
        let ltf = tf.rot([430.0, 560.0], pet_lift);
        fill_part(p, &ltf, &P_ARM_L, |_, _| LEG_A);
        stroke_poly(p, &ltf, P_ARM_L.v, 13.0, INK, true);
        fill_part(p, &ltf, &P_CLAW_L, |v, bb| grad(v, bb, 0.3, &CLAW_STOPS));
        stroke_poly(p, &ltf, P_CLAW_L.v, 13.0, INK, true);
        let hl = Color32::from_rgba_unmultiplied(0xFF, 0x7A, 0x4A, 150);
        let hl_pts: Vec<[f32; 2]> = (0..=10)
            .map(|k| {
                let u = k as f32 / 10.0;
                let v = 1.0 - u;
                // Quadratic approximation of the SVG highlight stroke.
                [
                    v * v * 440.0 + 2.0 * v * u * 500.0 + u * u * 574.0,
                    v * v * 580.0 + 2.0 * v * u * 655.0 + u * u * 640.0,
                ]
            })
            .collect();
        stroke_poly(p, &ltf, &hl_pts, 6.0, hl, false);

        // Right claw + PDF page: they swing together about the shoulder.
        let wave = match m {
            Mood::Excited | Mood::Found => 0.10 * (ts * 8.0).sin(),
            Mood::Happy => (0.10 + 0.16 * pet_k) * (ts * 11.0).sin(),
            Mood::Snip => 0.04 * (ts * 18.0).sin(),
            Mood::Working => 0.05 * (ts * 13.0).sin(), // typing tap
            _ => 0.0,
        };
        let ang = self.claw_ang + wave;
        let ctf = tf.rot(SHOULDER, ang);
        if digging {
            self.draw_shovel(p, &tf, ts);
        } else if m.holds_page() && self.claw_ang < 0.6 {
            match PROP_SEQ[self.prop_idx] {
                Prop::Pdf => self.draw_page(p, &ctf),
                prop => self.draw_prop(p, &ctf, prop, ts),
            }
        }
        fill_part(p, &ctf, &P_CLAW_R, |v, bb| grad(v, bb, 0.3, &CLAW_STOPS));
        stroke_poly(p, &ctf, P_CLAW_R.v, 13.0, INK, true);

        // Working/Busy: grey laptop in front, claw tapping the keyboard
        // (moodboard "Working / Busy").
        if m == Mood::Working {
            self.draw_laptop(p, &tf, ts);
        }

        // Sparks (as in the logo); they pulse when happy.
        if matches!(
            m,
            Mood::Idle | Mood::Happy | Mood::Excited | Mood::Found | Mood::Snip
        ) {
            let k = if matches!(m, Mood::Found | Mood::Excited) {
                1.0 + 0.25 * (ts * 9.0).sin()
            } else {
                1.0
            };
            let st = Stroke::new((17.0 * s).max(1.6), SPARK);
            let a0 = tf.at([896.0, 98.0]);
            let a1 = tf.at([896.0 + 28.0 * k, 98.0 + 30.0 * k]);
            let b0 = tf.at([868.0, 150.0]);
            let b1 = tf.at([868.0 + 40.0 * k, 150.0 + 12.0 * k]);
            p.add(Shape::line_segment([a0, a1], st));
            p.add(Shape::line_segment([b0, b1], st));
        }

        // Confetti while celebrating
        if m == Mood::Found {
            let cols = [
                SPARK,
                RED,
                Color32::from_rgb(0x5B, 0x8C, 0xE0),
                Color32::from_rgb(0x6A, 0xA8, 0x4F),
            ];
            for k in 0..12 {
                let ph = ((ts * 0.9 + k as f32 * 0.37) % 1.0).abs();
                let x = 380.0 + k as f32 * 66.0;
                let y = 120.0 + 520.0 * ph;
                let rot = ts * 3.0 + k as f32;
                let (sn, cs) = rot.sin_cos();
                let h = 11.0;
                let corners = [[-h, -h], [h, -h], [h, h], [-h, h]];
                let pts: Vec<Pos2> = corners
                    .iter()
                    .map(|c| tf.at([x + c[0] * cs - c[1] * sn, y + c[0] * sn + c[1] * cs]))
                    .collect();
                p.add(Shape::convex_polygon(pts, cols[k % 4], Stroke::NONE));
            }
        }

        // Confused / dizzy: question mark over the head
        if matches!(m, Mood::Dizzy | Mood::Confused) {
            full.text(
                tf.at([905.0, 175.0]) + vec2(0.0, 3.0 * (ts * 5.0).sin()),
                Align2::CENTER_CENTER,
                "?",
                FontId::proportional(30.0),
                INK,
            );
        }

        // Peek edge: the clean horizontal line Rusty hides behind
        // (moodboard). Fades out as he rises clear of it.
        if self.reveal < 0.98 {
            let a = ((1.0 - self.reveal) * 170.0) as u8;
            let edge = Color32::from_rgba_unmultiplied(0x2A, 0x0E, 0x08, a);
            full.add(Shape::line_segment(
                [
                    pos2(rect.min.x - 6.0, rect.max.y),
                    pos2(rect.max.x + 6.0, rect.max.y),
                ],
                Stroke::new(1.5, edge),
            ));
        }

        // Hearts: big varied burst, staggered pop-in, rise + drift + fade.
        // Not clipped.
        for h in &self.hearts {
            let age = (t - h.born) as f32 - h.delay;
            if age < 0.0 {
                continue;
            }
            let life = 1.45;
            let a = (1.0 - age / life).clamp(0.0, 1.0);
            // Pop in fast, settle, slight grow while rising.
            let pop = (age / 0.14).min(1.0);
            let pop = 1.0 + 0.45 * (1.0 - pop) * (1.0 - pop);
            let wobble = 3.0 * (age * 7.0 + h.size).sin();
            let pos = h.pos + vec2(h.drift * age + wobble, -46.0 * age);
            let size = h.size * pop * (1.0 + 0.12 * age);
            // Mesh hearts, no font (see HEART_OUTLINE): a slightly
            // larger white heart behind as the soft halo so hearts
            // read on any background, then the red heart itself.
            draw_heart(
                full,
                pos + vec2(0.0, 1.5),
                size * 1.18,
                with_alpha(Color32::WHITE, a * 0.75),
            );
            draw_heart(full, pos, size, with_alpha(RED, a));
        }

        // Grumpy huffs: little grey puffs from the mouth.
        if m == Mood::Grumpy {
            let ph = ((ts % 2.4) / 2.4).clamp(0.0, 1.0);
            if ph < 0.45 {
                let a = (1.0 - ph / 0.45) * 0.55;
                for k in 0..3 {
                    let pos = tf.at([736.0, 492.0])
                        + vec2(
                            10.0 + 26.0 * ph + k as f32 * 7.0,
                            -6.0 * ph - k as f32 * 3.0,
                        );
                    full.add(Shape::circle_filled(
                        pos,
                        3.0 + 5.0 * ph + k as f32,
                        with_alpha(Color32::from_rgb(0x9A, 0x94, 0x8C), a),
                    ));
                }
            }
        }

        // Z's while asleep. Not clipped.
        if asleep {
            for k in 0..2 {
                let ph = ((ts + k as f32 * 0.8) % 1.6) / 1.6;
                let pos = tf.at([800.0 + 60.0 * k as f32, 250.0]) + vec2(0.0, -10.0 * ph);
                // Quantised to 3 sizes: a continuously varying
                // FontId size rasterises a new glyph into the font
                // atlas every frame (same bug as the old hearts).
                let z_size = if ph < 1.0 / 3.0 {
                    12.0
                } else if ph < 2.0 / 3.0 {
                    15.0
                } else {
                    18.0
                };
                full.text(
                    pos,
                    Align2::CENTER_CENTER,
                    "z",
                    FontId::proportional(z_size),
                    with_alpha(INK, 1.0 - ph),
                );
            }
        }
    }

    /// Grey laptop for Working/Busy (moodboard): screen with a soft glow
    /// and logo dot, keyboard base, claw tapping on the keys.
    fn draw_laptop(&self, p: &Painter, tf: &Tf, ts: f32) {
        let shell = Color32::from_rgb(0x5A, 0x5E, 0x66);
        let shell_dark = Color32::from_rgb(0x3E, 0x42, 0x4A);
        let screen_c = Color32::from_rgb(0xD8, 0xE2, 0xEC);
        let poly = |pts: &[[f32; 2]], fill: Color32| {
            let v: Vec<Pos2> = pts.iter().map(|q| tf.at(*q)).collect();
            p.add(Shape::convex_polygon(v, fill, Stroke::NONE));
            stroke_poly(p, tf, pts, 12.0, INK, true);
        };
        // Screen (slightly trapezoidal, leaning back) + inner glow panel.
        poly(
            &[
                [452.0, 452.0],
                [788.0, 424.0],
                [812.0, 636.0],
                [468.0, 656.0],
            ],
            shell,
        );
        poly(
            &[
                [482.0, 478.0],
                [762.0, 452.0],
                [782.0, 612.0],
                [496.0, 630.0],
            ],
            screen_c,
        );
        // Code-ish lines on the screen, scrolling gently.
        let line_c = Color32::from_rgb(0x8A, 0x9B, 0xB0);
        for k in 0..4 {
            let y = 500.0 + k as f32 * 30.0 + 4.0 * (ts * 3.0 + k as f32).sin();
            let w = 150.0 + ((k * 67) % 90) as f32;
            stroke_poly(
                p,
                tf,
                &[[516.0, y], [516.0 + w, y - 6.0]],
                10.0,
                line_c,
                false,
            );
        }
        // Keyboard base.
        poly(
            &[
                [438.0, 656.0],
                [830.0, 634.0],
                [884.0, 682.0],
                [396.0, 700.0],
            ],
            shell_dark,
        );
        // Claw tapping the keyboard: small rust ellipse bouncing on the keys.
        let tap = (ts * 13.0).sin().abs();
        let claw_c = tf.at([760.0, 640.0 - 16.0 * tap]);
        p.add(Shape::ellipse_filled(
            claw_c,
            vec2(52.0 * tf.s, 34.0 * tf.s),
            LEG_A,
        ));
        p.add(Shape::ellipse_stroke(
            claw_c,
            vec2(52.0 * tf.s, 34.0 * tf.s),
            Stroke::new((11.0 * tf.s).max(1.2), INK),
        ));
    }

    /// Shovel in the raised claw while digging: wooden handle,
    /// steel blade, chopping swing.
    fn draw_shovel(&self, p: &Painter, tf: &Tf, ts: f32) {
        let chop = 0.35 * (ts * 9.0).sin();
        let stf = tf.rot(SHOULDER, chop);
        // Handle from claw down-forward, blade at the end.
        stroke_poly(
            p,
            &stf,
            &[[905.0, 470.0], [1010.0, 640.0]],
            26.0,
            Color32::from_rgb(0x9A, 0x6B, 0x3F),
            false,
        );
        let blade = [
            [972.0, 618.0],
            [1052.0, 640.0],
            [1036.0, 724.0],
            [986.0, 752.0],
            [946.0, 690.0],
        ];
        let pts: Vec<Pos2> = blade.iter().map(|q| stf.at(*q)).collect();
        p.add(Shape::convex_polygon(
            pts,
            Color32::from_rgb(0x8E, 0x97, 0xA3),
            Stroke::NONE,
        ));
        stroke_poly(p, &stf, &blade, 11.0, INK, true);
        // Grip knob.
        p.add(Shape::circle_filled(
            stf.at([898.0, 458.0]),
            17.0 * stf.s,
            Color32::from_rgb(0x7A, 0x52, 0x2E),
        ));
    }

    /// Claw props beyond the PDF, each with a small play animation.
    /// Drawn in logo space around where the page sits.
    fn draw_prop(&self, p: &Painter, tf: &Tf, prop: Prop, ts: f32) {
        let c = [1010.0, 300.0];
        match prop {
            Prop::Pdf => {}
            Prop::Rose => {
                // Stem down to the claw, leaf, layered bloom; he
                // sniffs it (blush handled in draw()).
                let sway = 8.0 * (ts * 1.8).sin();
                stroke_poly(
                    p,
                    tf,
                    &[
                        [952.0, 470.0],
                        [990.0 + sway * 0.4, 360.0],
                        [c[0] + sway, c[1] + 40.0],
                    ],
                    13.0,
                    Color32::from_rgb(0x3E, 0x7D, 0x3A),
                    false,
                );
                let leaf = ellipse_poly([958.0, 398.0], [44.0, 18.0], 14);
                let pts: Vec<Pos2> = leaf.iter().map(|q| tf.at(*q)).collect();
                p.add(Shape::convex_polygon(
                    pts,
                    Color32::from_rgb(0x4C, 0x9A, 0x48),
                    Stroke::NONE,
                ));
                for (r, col) in [
                    (72.0, Color32::from_rgb(0xC2, 0x18, 0x3A)),
                    (52.0, Color32::from_rgb(0xE0, 0x2A, 0x4E)),
                    (32.0, Color32::from_rgb(0xF2, 0x5A, 0x78)),
                ] {
                    p.add(Shape::circle_filled(
                        tf.at([c[0] + sway, c[1]]),
                        r * tf.s,
                        col,
                    ));
                }
                p.add(Shape::circle_stroke(
                    tf.at([c[0] + sway, c[1]]),
                    72.0 * tf.s,
                    Stroke::new((10.0 * tf.s).max(1.2), INK),
                ));
                // Sniff sparkles.
                for k in 0..3 {
                    let ph = (ts * 1.4 + k as f32 * 0.33).fract();
                    p.add(Shape::circle_filled(
                        tf.at([c[0] - 60.0 + k as f32 * 34.0, c[1] - 84.0 - 22.0 * ph]),
                        (5.0 + 4.0 * ph) * tf.s,
                        with_alpha(Color32::from_rgb(0xF2, 0x8A, 0xB0), 1.0 - ph),
                    ));
                }
            }
            Prop::Ball => {
                // Beach ball bouncing on the claw.
                let bounce = -46.0 * (ts * 3.4).sin().abs();
                let bc = [c[0], c[1] + bounce];
                let cols = [
                    Color32::from_rgb(0xE5, 0x39, 0x35),
                    Color32::WHITE,
                    Color32::from_rgb(0x2E, 0x7D, 0xC9),
                    Color32::from_rgb(0xF5, 0xB0, 0x2E),
                ];
                for (i, col) in cols.iter().enumerate() {
                    let a0 = i as f32 * PI * 0.5 + ts * 1.2;
                    let mut pts = vec![tf.at(bc)];
                    for k in 0..=8 {
                        let a = a0 + (k as f32 / 8.0) * PI * 0.5;
                        pts.push(tf.at([bc[0] + 86.0 * a.cos(), bc[1] + 86.0 * a.sin()]));
                    }
                    p.add(Shape::convex_polygon(pts, *col, Stroke::NONE));
                }
                p.add(Shape::circle_stroke(
                    tf.at(bc),
                    86.0 * tf.s,
                    Stroke::new((11.0 * tf.s).max(1.2), INK),
                ));
                p.add(Shape::circle_filled(tf.at(bc), 16.0 * tf.s, Color32::WHITE));
            }
            Prop::Coffee => {
                // Takeaway cup with rising steam.
                let cup = [
                    [948.0, 268.0],
                    [1072.0, 268.0],
                    [1052.0, 452.0],
                    [968.0, 452.0],
                ];
                let pts: Vec<Pos2> = cup.iter().map(|q| tf.at(*q)).collect();
                p.add(Shape::convex_polygon(pts, PAPER, Stroke::NONE));
                stroke_poly(p, tf, &cup, 11.0, INK, true);
                let sleeve = [
                    [958.0, 330.0],
                    [1062.0, 330.0],
                    [1056.0, 404.0],
                    [964.0, 404.0],
                ];
                let pts: Vec<Pos2> = sleeve.iter().map(|q| tf.at(*q)).collect();
                p.add(Shape::convex_polygon(
                    pts,
                    Color32::from_rgb(0xB0, 0x7A, 0x4E),
                    Stroke::NONE,
                ));
                stroke_poly(
                    p,
                    tf,
                    &[[940.0, 268.0], [1080.0, 268.0]],
                    20.0,
                    Color32::from_rgb(0x5A, 0x3A, 0x26),
                    false,
                );
                for k in 0..2 {
                    let x = 986.0 + k as f32 * 48.0;
                    let pts: Vec<[f32; 2]> = (0..=10)
                        .map(|i| {
                            let u = i as f32 / 10.0;
                            [
                                x + 12.0 * (u * 5.0 + ts * 3.0 + k as f32).sin(),
                                238.0 - 74.0 * u,
                            ]
                        })
                        .collect();
                    stroke_poly(
                        p,
                        tf,
                        &pts,
                        9.0,
                        with_alpha(Color32::from_rgb(0xB8, 0xB2, 0xA8), 0.8),
                        false,
                    );
                }
            }
            Prop::Star => {
                // Gold star, slow spin + twinkle.
                let rot = ts * 0.9;
                let tw = 1.0 + 0.08 * (ts * 4.0).sin();
                let mut pts = Vec::new();
                for i in 0..10 {
                    let a = rot + i as f32 * PI / 5.0 - PI * 0.5;
                    let r = if i % 2 == 0 { 96.0 } else { 42.0 } * tw;
                    pts.push(tf.at([c[0] + r * a.cos(), c[1] + r * a.sin()]));
                }
                p.add(Shape::convex_polygon(
                    pts,
                    Color32::from_rgb(0xF5, 0xB0, 0x2E),
                    Stroke::NONE,
                ));
                let outline: Vec<[f32; 2]> = (0..10)
                    .map(|i| {
                        let a = rot + i as f32 * PI / 5.0 - PI * 0.5;
                        let r = if i % 2 == 0 { 96.0 } else { 42.0 } * tw;
                        [c[0] + r * a.cos(), c[1] + r * a.sin()]
                    })
                    .collect();
                stroke_poly(p, tf, &outline, 10.0, INK, true);
            }
            Prop::Balloon => {
                // Balloon bobbing on a string down to the claw.
                let bob = 16.0 * (ts * 1.6).sin();
                let bc = [c[0] + 10.0 * (ts * 1.1).sin(), c[1] - 40.0 + bob];
                let string: Vec<[f32; 2]> = (0..=12)
                    .map(|i| {
                        let u = i as f32 / 12.0;
                        [
                            952.0 + (bc[0] - 952.0) * u + 16.0 * (u * 6.0 + ts * 2.0).sin() * u,
                            470.0 + (bc[1] + 104.0 - 470.0) * u,
                        ]
                    })
                    .collect();
                stroke_poly(p, tf, &string, 6.0, INK, false);
                p.add(Shape::ellipse_filled(
                    tf.at(bc),
                    vec2(82.0 * tf.s, 100.0 * tf.s),
                    Color32::from_rgb(0x7A, 0x4E, 0xC9),
                ));
                p.add(Shape::ellipse_stroke(
                    tf.at(bc),
                    vec2(82.0 * tf.s, 100.0 * tf.s),
                    Stroke::new((10.0 * tf.s).max(1.2), INK),
                ));
                p.add(Shape::ellipse_filled(
                    tf.at([bc[0] - 30.0, bc[1] - 38.0]),
                    vec2(20.0 * tf.s, 32.0 * tf.s),
                    with_alpha(Color32::WHITE, 0.55),
                ));
            }
            Prop::IceCream => {
                // Cone with two scoops, tiny drip.
                let cone = [[942.0, 348.0], [1078.0, 348.0], [1010.0, 540.0]];
                let pts: Vec<Pos2> = cone.iter().map(|q| tf.at(*q)).collect();
                p.add(Shape::convex_polygon(
                    pts,
                    Color32::from_rgb(0xD9, 0x9A, 0x55),
                    Stroke::NONE,
                ));
                stroke_poly(p, tf, &cone, 10.0, INK, true);
                for (cc, r, col) in [
                    ([1010.0, 300.0], 78.0, Color32::from_rgb(0xF2, 0x8A, 0xB0)),
                    ([1010.0, 208.0], 58.0, Color32::from_rgb(0xFF, 0xF3, 0xE0)),
                ] {
                    p.add(Shape::circle_filled(tf.at(cc), r * tf.s, col));
                    p.add(Shape::circle_stroke(
                        tf.at(cc),
                        r * tf.s,
                        Stroke::new((10.0 * tf.s).max(1.2), INK),
                    ));
                }
                let drip = (ts * 0.7).fract();
                p.add(Shape::circle_filled(
                    tf.at([1064.0, 330.0 + 60.0 * drip]),
                    (9.0 * (1.0 - drip * 0.5)) * tf.s,
                    with_alpha(Color32::from_rgb(0xF2, 0x8A, 0xB0), 1.0 - drip),
                ));
            }
        }
    }

    fn draw_page(&self, p: &Painter, tf: &Tf) {
        fill_part(p, tf, &P_PAGE, |_, _| PAPER);
        stroke_poly(p, tf, P_PAGE.v, 13.0, INK, true);
        fill_part(p, tf, &P_FOLD, |_, _| FOLD_C);
        stroke_poly(p, tf, P_FOLD.v, 10.0, INK, true);
        fill_part(p, tf, &P_BADGE, |_, _| BADGE_C);
        for g in [
            GLYPH_P0, GLYPH_P1, GLYPH_D0, GLYPH_D1, GLYPH_F0, GLYPH_F1, GLYPH_F2,
        ] {
            stroke_poly(p, tf, g, 11.0, Color32::WHITE, false);
        }
        stroke_poly(p, tf, PAGE_LINE0, 13.0, PAGE_LINE_C, false);
        stroke_poly(p, tf, PAGE_LINE1, 13.0, PAGE_LINE_C, false);
    }

    fn draw_eyes(&self, p: &Painter, tf: &Tf, t: f64, pointer: Option<Pos2>) {
        let ts = t as f32;
        let m = self.mood;
        let asleep = m == Mood::Asleep;
        let blinking = !asleep && t - self.blink_at < 0.12;
        let k = ((t - self.since) / 0.4).clamp(0.0, 1.0) as f32;

        // Look toward the pointer (logo units, max ~7), plus mood offsets.
        let mid = tf.at([705.0, 438.0]);
        let mut look = pointer
            .map(|pp| {
                let d = pp - mid;
                d / d.length().max(1.0) * 7.0
            })
            .unwrap_or(Vec2::ZERO);
        if m == Mood::Searching {
            look.x += 8.0 * (ts * 6.0).sin();
        }
        if m == Mood::Reading {
            look.x += 8.0 * self.scroll_dir;
        }
        if m == Mood::Working {
            look.y += 6.0; // eyes on the laptop screen
            look.x += 3.0 * (ts * 4.0).sin(); // scanning lines of code
        }
        let look = vec2(look.x.clamp(-9.0, 9.0), look.y.clamp(-7.0, 7.0));

        for e in EYES.iter() {
            let cx = e.c[0];
            let cy = e.c[1];

            // Closed shapes. Petting gets happy ^^ eyes too.
            let petted = self.pet_k(t) > 0.25;
            if asleep || blinking || m == Mood::Found || petted {
                let up = if (m == Mood::Found || petted) && !asleep && !blinking {
                    -1.0
                } else {
                    1.0
                };
                let amp = if asleep {
                    14.0
                } else if blinking {
                    0.0
                } else {
                    16.0
                };
                let pts: Vec<[f32; 2]> = (0..=10)
                    .map(|i| {
                        let u = i as f32 / 10.0;
                        [cx - 34.0 + 68.0 * u, cy + up * amp * (PI * u).sin()]
                    })
                    .collect();
                stroke_poly(p, tf, &pts, 10.0, INK, false);
                continue;
            }

            if m == Mood::Dizzy {
                let pts: Vec<[f32; 2]> = (0..48)
                    .map(|i| {
                        let u = i as f32 / 47.0;
                        let a = u * 4.0 * PI + ts * 6.0;
                        let r = 4.0 + 30.0 * u;
                        [cx + r * a.cos(), cy + r * a.sin()]
                    })
                    .collect();
                stroke_poly(p, tf, &pts, 7.0, INK, false);
                continue;
            }

            // Lid: closure fraction and slope per mood.
            let (lid, slope) = match m {
                Mood::Sleepy => (0.15 + 0.4 * k, 0.0),
                Mood::Searching => (0.30, 0.35 * e.side),
                Mood::NotFound => (0.18, -0.30 * e.side),
                // Focused on the laptop screen.
                Mood::Working => (0.12, 0.10 * e.side),
                // Worried: lids droop toward the middle.
                Mood::Confused => (0.10, -0.38 * e.side),
                // Grumpy: heavy drooped lids, angled in.
                Mood::Grumpy => (0.34, -0.42 * e.side),
                _ => (0.0, 0.0),
            };
            let ex = cx + look.x * 0.5;
            let ey = cy + look.y * 0.5;
            let mut ell = ellipse_poly([ex, ey], [e.r[0] + 4.0, e.r[1] + 4.0], 28);
            let y0 = ey - e.r[1] + lid * 2.0 * e.r[1];
            if lid > 0.0 {
                ell = clip_below(&ell, ex, y0, slope);
            }
            if ell.len() >= 3 {
                let pts: Vec<Pos2> = ell.iter().map(|q| tf.at(*q)).collect();
                p.add(Shape::convex_polygon(pts, INK, Stroke::NONE));
            }
            if lid > 0.0 && (slope != 0.0 || m == Mood::Sleepy) {
                let a = [ex - e.r[0] - 8.0, y0 + slope * (-e.r[0] - 8.0)];
                let b = [ex + e.r[0] + 8.0, y0 + slope * (e.r[0] + 8.0)];
                stroke_poly(p, tf, &[a, b], 9.0, INK, false);
            }
            // Highlights (only where the lid leaves room)
            for (h, r) in [(e.h1, 14.0f32), (e.h2, 6.0f32)] {
                let hx = h[0] + look.x * 0.9;
                let hy = h[1] + look.y * 0.9;
                if hy - r >= y0 + slope * (hx - ex) {
                    p.add(Shape::circle_filled(
                        tf.at([hx, hy]),
                        r * tf.s,
                        Color32::WHITE,
                    ));
                }
            }
            // Tear when sad
            if m == Mood::NotFound && e.side > 0.0 {
                let ty = ey + e.r[1] * 0.55 + 14.0 * ((t - self.since) as f32 * 1.5).min(1.0);
                p.add(Shape::circle_filled(
                    tf.at([ex - 14.0, ty]),
                    6.0 * tf.s,
                    TEAR,
                ));
            }
        }
    }

    fn draw_mouth(&self, p: &Painter, tf: &Tf) {
        let m = self.mood;
        let line = |pts: &[[f32; 2]]| stroke_poly(p, tf, pts, 8.0, INK, false);
        match m {
            Mood::Idle | Mood::Excited | Mood::Happy | Mood::Found | Mood::Snip => {
                // The logo's open smile with tongue.
                fill_part(p, tf, &P_MOUTH, |_, _| INK);
                stroke_poly(p, tf, P_MOUTH.v, 8.0, INK, true);
                fill_part(p, tf, &P_TONGUE, |_, _| TONGUE_C);
            }
            Mood::Reading => {
                let pts = quad([684.0, 478.0], [709.0, 500.0], [734.0, 478.0], 10);
                line(&pts);
            }
            Mood::Searching | Mood::Sleepy | Mood::Working => {
                line(&[[684.0, 488.0], [734.0, 488.0]]);
            }
            Mood::Confused => {
                // Small worried wobble, offset toward the raised claw.
                let pts: Vec<[f32; 2]> = (0..=12)
                    .map(|i| {
                        let u = i as f32 / 12.0;
                        [688.0 + 46.0 * u, 494.0 + 5.0 * (u * 2.0 * PI).sin()]
                    })
                    .collect();
                line(&pts);
            }
            Mood::NotFound => {
                let pts = quad([682.0, 502.0], [709.0, 470.0], [736.0, 502.0], 10);
                line(&pts);
            }
            Mood::Grumpy => {
                // Flat, downturned grumble line.
                let pts = quad([682.0, 498.0], [709.0, 482.0], [736.0, 498.0], 10);
                line(&pts);
            }
            Mood::Dizzy => {
                let pts: Vec<[f32; 2]> = (0..=12)
                    .map(|i| {
                        let u = i as f32 / 12.0;
                        [682.0 + 54.0 * u, 488.0 + 6.0 * (u * 3.0 * PI).sin()]
                    })
                    .collect();
                line(&pts);
            }
            Mood::Asleep => {
                let pts = ellipse_poly([709.0, 490.0], [9.0, 8.0], 16);
                stroke_poly(p, tf, &pts, 7.0, INK, true);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Painting helpers
// ---------------------------------------------------------------------------

/// Logo-space -> screen transform, with an optional rotation about a pivot.
#[derive(Clone, Copy)]
struct Tf {
    o: Pos2,
    s: f32,
    /// Vertical scale; differs from `s` only during petting squash.
    sy: f32,
    pivot: [f32; 2],
    ang: f32,
}

impl Tf {
    fn new(o: Pos2, s: f32) -> Self {
        Self {
            o,
            s,
            sy: s,
            pivot: [0.0, 0.0],
            ang: 0.0,
        }
    }

    fn squashed(o: Pos2, sx: f32, sy: f32) -> Self {
        Self {
            o,
            s: sx,
            sy,
            pivot: [0.0, 0.0],
            ang: 0.0,
        }
    }

    fn rot(self, pivot: [f32; 2], ang: f32) -> Self {
        Self { pivot, ang, ..self }
    }

    fn at(&self, p: [f32; 2]) -> Pos2 {
        let (mut x, mut y) = (p[0], p[1]);
        if self.ang != 0.0 {
            let (sn, cs) = self.ang.sin_cos();
            let dx = x - self.pivot[0];
            let dy = y - self.pivot[1];
            x = self.pivot[0] + dx * cs - dy * sn;
            y = self.pivot[1] + dx * sn + dy * cs;
        }
        pos2(
            self.o.x + (x - BB_X0) * self.s,
            self.o.y + (y - BB_Y0) * self.sy,
        )
    }
}

/// Fill a triangulated part. `color(vertex, part_bbox)` gives each vertex colour.
fn fill_part(p: &Painter, tf: &Tf, part: &Part, color: impl Fn([f32; 2], [f32; 4]) -> Color32) {
    let bb = part.bbox();
    let mut mesh = Mesh::default();
    for v in part.v {
        mesh.colored_vertex(tf.at(*v), color(*v, bb));
    }
    for tri in part.t.chunks(3) {
        mesh.add_triangle(tri[0] as u32, tri[1] as u32, tri[2] as u32);
    }
    p.add(Shape::mesh(mesh));
}

/// Stroke a polyline. `w` is in logo units; never thinner than 1.2 px.
fn stroke_poly(p: &Painter, tf: &Tf, pts: &[[f32; 2]], w: f32, color: Color32, closed: bool) {
    let v: Vec<Pos2> = pts.iter().map(|q| tf.at(*q)).collect();
    let stroke = Stroke::new((w * tf.s).max(1.2), color);
    if closed {
        p.add(Shape::closed_line(v, stroke));
    } else {
        p.add(Shape::line(v, stroke));
    }
}

/// Linear gradient over a part's bounding box (SVG objectBoundingBox, from (0,0) to (gx,1)).
fn grad(v: [f32; 2], bb: [f32; 4], gx: f32, stops: &[(f32, [u8; 3]); 3]) -> Color32 {
    let u = (v[0] - bb[0]) / (bb[2] - bb[0]).max(1.0);
    let w = (v[1] - bb[1]) / (bb[3] - bb[1]).max(1.0);
    let t = ((u * gx + w) / (gx * gx + 1.0)).clamp(0.0, 1.0);
    for i in 0..2 {
        let (a, ca) = stops[i];
        let (b, cb) = stops[i + 1];
        if t <= b {
            let k = ((t - a) / (b - a)).clamp(0.0, 1.0);
            return Color32::from_rgb(
                lerp_u8(ca[0], cb[0], k),
                lerp_u8(ca[1], cb[1], k),
                lerp_u8(ca[2], cb[2], k),
            );
        }
    }
    let c = stops[2].1;
    Color32::from_rgb(c[0], c[1], c[2])
}

fn lerp_u8(a: u8, b: u8, k: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * k)
        .round()
        .clamp(0.0, 255.0) as u8
}

fn ellipse_poly(c: [f32; 2], r: [f32; 2], n: usize) -> Vec<[f32; 2]> {
    (0..n)
        .map(|i| {
            let a = i as f32 * 2.0 * PI / n as f32;
            [c[0] + r[0] * a.cos(), c[1] + r[1] * a.sin()]
        })
        .collect()
}

/// Keep the part of a convex polygon on or below the line `y = y0 + k * (x - cx)`.
/// Screen y grows downward, so "below" is larger y.
fn clip_below(pts: &[[f32; 2]], cx: f32, y0: f32, k: f32) -> Vec<[f32; 2]> {
    let f = |p: [f32; 2]| p[1] - (y0 + k * (p[0] - cx));
    let n = pts.len();
    let mut out = Vec::with_capacity(n + 2);
    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        let fa = f(a);
        let fb = f(b);
        if fa >= 0.0 {
            out.push(a);
        }
        if (fa >= 0.0) != (fb >= 0.0) {
            let t = fa / (fa - fb);
            out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }
    out
}

/// Quadratic Bezier sampled into points.
fn quad(a: [f32; 2], ctrl: [f32; 2], b: [f32; 2], n: usize) -> Vec<[f32; 2]> {
    (0..=n)
        .map(|i| {
            let u = i as f32 / n as f32;
            let v = 1.0 - u;
            [
                v * v * a[0] + 2.0 * v * u * ctrl[0] + u * u * b[0],
                v * v * a[1] + 2.0 * v * u * ctrl[1] + u * u * b[1],
            ]
        })
        .collect()
}

/// Idle repaint delay: slow tick for breathing, but wake exactly
/// for the next blink (and its end) so blinks aren't skipped.
/// `blink_in`/`blink_ends_in` are seconds from now; non-positive or
/// non-finite values mean "no blink scheduled".
fn idle_repaint_delay(asleep: bool, blink_in: f64, blink_ends_in: f64) -> Duration {
    let cap = if asleep {
        REPAINT_ASLEEP_MS
    } else {
        REPAINT_IDLE_MS
    } as f64;
    let mut ms = cap;
    for secs in [blink_in, blink_ends_in] {
        if secs.is_finite() && secs > 0.0 {
            ms = ms.min(secs * 1000.0);
        }
    }
    Duration::from_millis(ms.clamp(16.0, cap) as u64)
}

/// Squash-and-stretch factors for the petting reaction: (vertical,
/// horizontal). Before the first pet `pet_at` is NEG_INFINITY, so
/// `pet_age` is infinite and `cos(inf)` is NaN — and 0.0 * NaN is
/// still NaN, which poisoned the whole body transform and left only
/// the ground shadow visible until the first click. Guard the wave
/// on a live reaction so the resting factors are exactly (1, 1).
fn pet_squash(pet_k: f32, pet_age: f32) -> (f32, f32) {
    let wave = if pet_k > 0.0 {
        (pet_age * 14.0).cos()
    } else {
        0.0
    };
    (1.0 - 0.10 * pet_k * wave, 1.0 + 0.07 * pet_k * wave)
}

/// Velocity kick from one scroll event. `dy` is egui scroll delta
/// (negative scrolling down through the document -> step right).
/// Clamped so trackpad floods and page jumps can't launch him.
fn sway_impulse(dy: f32, scale: f32) -> f32 {
    (-dy).clamp(-80.0, 80.0) * 2.2 * scale
}

/// One spring step for the scroll-sway offset: damped oscillation
/// back to centre, hard-clamped inside the dock. Pure for tests;
/// NaN-safe (non-finite state resets to rest, cf. pet_squash).
fn sway_step(x: f32, vel: f32, dt: f32) -> (f32, f32) {
    if !x.is_finite() || !vel.is_finite() || dt <= 0.0 {
        return if dt <= 0.0 && x.is_finite() && vel.is_finite() {
            (x, vel)
        } else {
            (0.0, 0.0)
        };
    }
    let acc = -SWAY_K * x - SWAY_C * vel;
    let mut vel = vel + acc * dt;
    let mut x = x + vel * dt;
    if x.abs() > SWAY_MAX {
        x = x.clamp(-SWAY_MAX, SWAY_MAX);
        vel = vel.clamp(-60.0, 60.0);
    }
    if x.abs() < 0.05 && vel.abs() < 1.0 {
        return (0.0, 0.0);
    }
    (x, vel)
}

/// Bottom-centre dock position: click rect centred horizontally,
/// its bottom edge flush with the window's bottom edge.
fn bottom_dock_pos(screen: Rect) -> Pos2 {
    pos2(screen.center().x - SIZE.x * 0.5, screen.max.y - SIZE.y)
}

/// Drop zone for re-docking at bottom centre: near the bottom
/// edge and horizontally close to centre.
fn near_bottom_dock(centre: Pos2, screen: Rect) -> bool {
    centre.y > screen.max.y - 140.0 && (centre.x - screen.center().x).abs() < 180.0
}

/// Neglected crawl keyframes: out left, across right, back home.
fn walk_x(e: f32) -> f32 {
    fn smooth(a: f32, b: f32, u: f32) -> f32 {
        let u = u.clamp(0.0, 1.0);
        a + (b - a) * u * u * (3.0 - 2.0 * u)
    }
    match e {
        x if x < 1.6 => smooth(0.0, -46.0, x / 1.6),
        x if x < 2.2 => -46.0,
        x if x < 4.2 => smooth(-46.0, 34.0, (x - 2.2) / 2.0),
        x if x < 4.8 => 34.0,
        x => smooth(34.0, 0.0, (x - 4.8) / 1.2),
    }
}

/// Digging teleport timeline (seconds): dig down at home, hidden,
/// dig up at the cursor, visit, dig down, hidden, rise at home.
/// Returns (sink 0..1, at_target, actively_digging).
const DIG_TOTAL: f64 = 10.6;
fn dig_pose(e: f32) -> (f32, bool, bool) {
    fn ramp(u: f32) -> f32 {
        let u = u.clamp(0.0, 1.0);
        u * u * (3.0 - 2.0 * u)
    }
    match e {
        x if x < 1.4 => (ramp(x / 1.4), false, true),
        x if x < 1.9 => (1.0, x >= 1.65, false),
        x if x < 3.3 => (1.0 - ramp((x - 1.9) / 1.4), true, true),
        x if x < 7.3 => (0.0, true, false),
        x if x < 8.7 => (ramp((x - 7.3) / 1.4), true, true),
        x if x < 9.2 => (1.0, x < 8.95, false),
        x => (1.0 - ramp((x - 9.2) / 1.4), false, true),
    }
}

fn clamp_to(p: Pos2, screen: Rect) -> Pos2 {
    pos2(
        p.x.clamp(screen.min.x, (screen.max.x - SIZE.x).max(screen.min.x)),
        p.y.clamp(screen.min.y, (screen.max.y - SIZE.y).max(screen.min.y)),
    )
}

/// One heart as a triangle-fan mesh: HEART_OUTLINE scaled to
/// `width` points around `centre`. No font involvement, so any
/// size/pop/grow animation is free (see HEART_OUTLINE).
fn draw_heart(p: &Painter, centre: Pos2, width: f32, color: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(centre, color);
    for v in HEART_OUTLINE {
        mesh.colored_vertex(
            pos2(centre.x + v[0] * width, centre.y + v[1] * width),
            color,
        );
    }
    let n = HEART_OUTLINE.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    p.add(Shape::mesh(mesh));
}

fn with_alpha(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (255.0 * a) as u8)
}

/*
integration_notes
-----------------
Call sites in the app (t = ctx.input(|i| i.time)):

  find bar opened / query started      mascot.notify(Event::SearchStart, t);
  find settled                         mascot.notify(Event::SearchDone(hits > 0), t);
  scroll delta != 0                    mascot.notify(Event::Scroll(dy), t);
  zoom committed                       mascot.notify(Event::Zoom(zoom_factor), t);
  highlight pushed                     mascot.notify(Event::Highlight, t);
  tab switched                         mascot.notify(Event::TabChange, t);
  theme switched to dark               mascot.notify(Event::ThemeDark, t);
  OCR started                          mascot.notify(Event::OcrStart, t);
  long scan still running              mascot.notify(Event::Working, t);
  OCR process exited                   mascot.notify(Event::OcrDone(code), t);
  error toast shown                    mascot.notify(Event::Error, t);
  any key or click                     handled inside update()

Per frame:
  mascot.update(ctx);
  // left SidePanel, after the bookmarks/other content:
  egui::TopBottomPanel::bottom("rusty_dock").show_inside(ui, |ui| {
      mascot.show_docked(ui);
  });
  // end of update():
  mascot.show_floating(ctx);

Settings: bind `mascot.enabled` to `show_mascot`. When disabled, update() and
show_*() return immediately: no draw, no repaint requests.

Persist (session.rs): pets, placement (Sidebar or Free(pos)), peek.
Peek sink depth is PEEK_DROP at the top of the file; the dock's bottom
edge masks the sunk body, the head is never top-clipped.

Moods (logo pose = Idle):
  Idle / Excited / Happy   open smile, page held up, sparks
  Reading                  eyes follow scroll, closed smile
  Searching                suspicious: slanted lids, flat mouth, eyes scan
  Found                    celebrating: ^^ eyes, confetti
  NotFound                 sad: drooped lids, frown, tear, page dropped
  Working                  laptop out, typing claw, eyes on screen
  Confused                 claw to cheek, worried mouth, "?" (errors)
  Dizzy                    spiral eyes, "?" (extreme zoom)
  Petting                  ^^ eyes, squash bounce, wiggle, blush, big hearts
  Sleepy / Asleep          lids close, then closed eyes + Z's, page dropped
The geometry block is generated from rustypapers-icon.svg. If the logo changes,
regenerate it instead of editing the numbers by hand.
*/

#[cfg(test)]
mod tests {
    use super::*;

    /// Regression: at app start only the ground shadow rendered.
    /// `pet_at` begins at NEG_INFINITY, so the squash wave computed
    /// cos(inf) = NaN and 0.0 * NaN poisoned the body transform
    /// until the first pet set a finite time.
    #[test]
    fn squash_is_identity_before_first_pet() {
        let (squash, stretch_x) = pet_squash(0.0, f32::INFINITY);
        assert_eq!((squash, stretch_x), (1.0, 1.0));
        assert!(squash.is_finite() && stretch_x.is_finite());
    }

    #[test]
    fn squash_stays_finite_during_pet() {
        for age in [0.0, 0.1, 0.5, 0.94] {
            let (squash, stretch_x) = pet_squash(1.0, age);
            assert!(squash.is_finite() && stretch_x.is_finite());
        }
    }

    /// Launch greeting must be visible from the first frames:
    /// reveal starts fully out, then update() sinks to peek.
    #[test]
    fn sway_impulse_direction_and_clamp() {
        // Scroll down (dy<0) steps right (+), scroll up steps left.
        assert!(sway_impulse(-40.0, 1.0) > 0.0);
        assert!(sway_impulse(40.0, 1.0) < 0.0);
        // Huge deltas clamp; sleepy scale shrinks the kick.
        assert_eq!(sway_impulse(-10_000.0, 1.0), sway_impulse(-80.0, 1.0));
        assert!(sway_impulse(-40.0, 0.25) < sway_impulse(-40.0, 1.0));
    }

    #[test]
    fn sway_spring_settles_at_centre() {
        let (mut x, mut v) = (0.0, sway_impulse(-60.0, 1.0));
        let mut peak = 0.0f32;
        for _ in 0..600 {
            (x, v) = sway_step(x, v, 1.0 / 60.0);
            peak = peak.max(x.abs());
            assert!(x.abs() <= SWAY_MAX && x.is_finite() && v.is_finite());
        }
        assert!(peak > 5.0, "sidestep should be visible, peak {peak}");
        assert_eq!((x, v), (0.0, 0.0), "must settle exactly at centre");
    }

    #[test]
    fn sway_step_is_nan_safe() {
        assert_eq!(sway_step(f32::NAN, 10.0, 0.016), (0.0, 0.0));
        assert_eq!(sway_step(5.0, f32::INFINITY, 0.016), (0.0, 0.0));
        assert_eq!(sway_step(5.0, 10.0, 0.0), (5.0, 10.0));
    }

    #[test]
    fn bottom_dock_is_centred_on_bottom_edge() {
        let screen = Rect::from_min_max(pos2(0.0, 0.0), pos2(1280.0, 840.0));
        let pos = bottom_dock_pos(screen);
        assert_eq!(pos.x + SIZE.x * 0.5, screen.center().x);
        assert_eq!(pos.y + SIZE.y, screen.max.y);
        assert!(near_bottom_dock(pos + SIZE * 0.5, screen));
        assert!(!near_bottom_dock(pos2(120.0, 780.0), screen));
        assert!(!near_bottom_dock(pos2(640.0, 300.0), screen));
        // Default/start placement is the bottom dock.
        assert_eq!(Mascot::new(0, 0.0).placement, Placement::Bottom);
    }

    #[test]
    fn prop_sequence_keeps_pdf_most_frequent() {
        let pdf = PROP_SEQ.iter().filter(|p| **p == Prop::Pdf).count();
        assert_eq!(pdf * 2, PROP_SEQ.len());
        for prop in [
            Prop::Rose,
            Prop::Ball,
            Prop::Coffee,
            Prop::Star,
            Prop::Balloon,
            Prop::IceCream,
        ] {
            assert!(PROP_SEQ.contains(&prop));
        }
    }

    #[test]
    fn walk_returns_home_and_dig_pose_is_sane() {
        assert_eq!(walk_x(0.0), 0.0);
        assert!(walk_x(1.6) < -40.0);
        assert!(walk_x(4.2) > 30.0);
        assert!(walk_x(6.0).abs() < 0.01);
        assert_eq!(dig_pose(0.0), (0.0, false, true));
        assert_eq!(dig_pose(1.7).0, 1.0);
        assert!(dig_pose(2.6).1 && dig_pose(2.6).2);
        assert_eq!(dig_pose(5.0), (0.0, true, false));
        assert!(!dig_pose(10.6).1);
        assert!(dig_pose(10.6).0.abs() < 0.01);
    }

    #[test]
    fn petting_cancels_routine_and_resets_neglect() {
        let mut m = Mascot::new(0, 0.0);
        m.routine = Routine::Grumpy;
        m.pet(500.0, pos2(0.0, 0.0));
        assert_eq!(m.routine, Routine::None);
        assert_eq!(m.last_pet, 500.0);
        assert_eq!(m.mood(), Mood::Happy);
    }

    #[test]
    fn idle_repaint_is_slow_tick_scheduled_on_blink() {
        // Breathing only: 4fps idle, 3fps asleep.
        assert_eq!(
            idle_repaint_delay(false, 3.0, -1.0),
            Duration::from_millis(250)
        );
        assert_eq!(
            idle_repaint_delay(true, 3.0, -1.0),
            Duration::from_millis(333)
        );
        // Wake exactly for the blink, and again for its end.
        assert_eq!(
            idle_repaint_delay(false, 0.1, -1.0),
            Duration::from_millis(100)
        );
        assert_eq!(
            idle_repaint_delay(false, 3.0, 0.05),
            Duration::from_millis(50)
        );
        // Never busy-spin, never overshoot the cap.
        assert_eq!(
            idle_repaint_delay(false, 0.001, -1.0),
            Duration::from_millis(16)
        );
        assert_eq!(
            idle_repaint_delay(false, f64::NAN, f64::INFINITY),
            Duration::from_millis(250)
        );
    }

    #[test]
    fn disabled_mascot_ignores_events_and_pets() {
        let mut m = Mascot::new(7, 0.0);
        m.set_enabled(false, 10.0);
        m.notify(Event::Error, 20.0);
        m.notify(Event::Scroll(-50.0), 20.0);
        m.pet(20.0, pos2(0.0, 0.0));
        assert_eq!(m.pets, 7, "no petting while off");
        assert_eq!(m.sway_vel, 0.0, "no sway while off");
        assert_ne!(m.mood(), Mood::Confused, "no mood changes while off");
        assert!(m.hearts.is_empty());
    }

    #[test]
    fn reenable_resets_timers_no_instant_neglect_or_dig() {
        let mut m = Mascot::new(0, 0.0);
        m.set_enabled(false, 10.0);
        // Back on an hour later: timers restart from now.
        m.set_enabled(true, 3610.0);
        assert_eq!(m.last_pet, 3610.0);
        assert_eq!(m.fun_next, 3610.0 + DIG_EVERY);
        assert_eq!(m.routine, Routine::None);
        m.routines(3611.0);
        assert_eq!(m.routine, Routine::None, "no instant routine on re-enable");
    }

    #[test]
    fn gap_shift_freezes_timers() {
        let mut m = Mascot::new(0, 0.0);
        m.pet(100.0, pos2(0.0, 0.0));
        let (last_pet, fun_next) = (m.last_pet, m.fun_next);
        m.shift_timers(3600.0);
        assert_eq!(m.last_pet, last_pet + 3600.0);
        assert_eq!(m.fun_next, fun_next + 3600.0);
        // An hour unfocused must not count toward neglect.
        assert!(3700.0 - m.last_pet < NEGLECT_AFTER);
    }

    #[test]
    fn idle_mascot_is_not_animating_but_pet_is() {
        let mut m = Mascot::new(0, 0.0);
        m.set(Mood::Idle, 0.0, 0.0);
        m.reveal = 0.0;
        m.claw_ang = CLAW_DOWN;
        assert!(!m.is_animating(10.0, 0.0, CLAW_DOWN));
        m.pet(10.0, pos2(0.0, 0.0));
        assert!(m.is_animating(10.1, 1.0, 0.0), "petting animates");
        assert!(!m.hearts.is_empty());
    }

    /// Stress: 500 rapid pets (the lag-spike report). Hearts stay
    /// capped, the Vec never reallocates past its pre-sized
    /// capacity, and every pet still counts.
    #[test]
    fn rapid_petting_500x_hearts_capped_no_growth() {
        let mut m = Mascot::new(0, 0.0);
        let cap0 = m.hearts.capacity();
        assert!(cap0 >= HEARTS_CAP);
        for i in 0..500 {
            // 20 pets/sec, far faster than a human click burst.
            m.pet(i as f64 * 0.05, pos2(100.0, 100.0));
            assert!(
                m.hearts.len() <= HEARTS_CAP,
                "hearts {} over cap at pet {i}",
                m.hearts.len()
            );
        }
        assert_eq!(m.pets, 500);
        assert_eq!(m.hearts.len(), HEARTS_CAP);
        assert_eq!(m.hearts.capacity(), cap0, "no allocation growth");
        // Sizes stay in the designed varied-burst range.
        for h in &m.hearts {
            assert!((20.0..38.0).contains(&h.size), "size {}", h.size);
        }
    }

    /// The heart fan triangulation is exact only if the outline is
    /// star-shaped w.r.t. the origin: every fan triangle must wind
    /// the same way. Also pins the outline's unit width so the
    /// mesh scale means "width in points".
    #[test]
    fn heart_outline_is_star_shaped_unit_width() {
        let n = HEART_OUTLINE.len();
        let (mut min_x, mut max_x) = (f32::MAX, f32::MIN);
        for i in 0..n {
            let a = HEART_OUTLINE[i];
            let b = HEART_OUTLINE[(i + 1) % n];
            let cross = a[0] * b[1] - a[1] * b[0];
            assert!(cross > 0.0, "fan triangle {i} winds backwards");
            min_x = min_x.min(a[0]);
            max_x = max_x.max(a[0]);
        }
        assert!((max_x - min_x - 1.0).abs() < 0.001);
    }

    #[test]
    fn starts_fully_revealed_for_greeting() {
        let m = Mascot::new(0, 10.0);
        assert_eq!(m.reveal, 1.0);
        assert_eq!(m.mood(), Mood::Excited);
        assert_eq!(m.pet_k(10.0), 0.0);
    }
}
