use crate::stage::Stage;
use macroquad::prelude::*;
use rules::content::{DamageType, Reaction};

pub const AMBER: Color = Color::new(1.0, 0.80, 0.40, 1.0);
pub const PAPER: Color = Color::new(0.94, 0.90, 0.83, 1.0);
pub const QUIET: Color = Color::new(0.72, 0.68, 0.66, 1.0);
pub const GOOD: Color = Color::new(0.52, 0.95, 0.60, 1.0);
pub const BAD: Color = Color::new(1.0, 0.45, 0.38, 1.0);
pub const RIM: Color = Color::new(1.0, 0.66, 0.34, 1.0);

/// Where the mouse is and whether it was just clicked.
#[derive(Clone, Copy)]
pub struct Input { pub mouse: Vec2, pub clicked: bool, pub back: bool, /** Number key, counted from 0. */ pub key: Option<usize> }

impl Input {
    pub fn over(&self, r: Rect) -> bool { r.contains(self.mouse) }
    pub fn hit(&self, r: Rect) -> bool { self.clicked && self.over(r) }
}

pub fn panel(r: Rect, lit: bool) {
    draw_rectangle(r.x - 1.5, r.y - 1.5, r.w + 3.0, r.h + 3.0, if lit { AMBER } else { Color::from_hex(0x5b4636) });
    draw_rectangle(r.x, r.y, r.w, r.h, Color::from_hex(if lit { 0x33262a } else { 0x231b22 }));
}

/// Draws a button and says whether it was clicked.
pub fn button(stage: &Stage, r: Rect, label: &str, input: &Input) -> bool {
    panel(r, input.over(r));
    stage.text(label, r.center(), 20.0, PAPER);
    input.hit(r)
}

pub fn type_color(t: DamageType) -> Color {
    Color::from_hex(match t {
        DamageType::Blade => 0xdfe5f0, DamageType::Blunt => 0xc9a27a, DamageType::Fire => 0xff7a2c,
        DamageType::Frost => 0x84d2ff, DamageType::Lightning => 0xffe45c, DamageType::Spirit => 0xc58aff,
    })
}

pub fn reaction_word(r: Reaction) -> (&'static str, Color) {
    match r {
        Reaction::Weak => ("WEAK x2", GOOD), Reaction::Normal => ("normal", PAPER),
        Reaction::Resistant => ("RESISTS", Color::new(1.0, 0.82, 0.35, 1.0)), Reaction::Immune => ("IMMUNE", BAD),
    }
}
