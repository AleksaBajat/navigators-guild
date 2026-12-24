//! Poses and animations. A pose says where the hands and feet go, not how the joints bend.
//! The rig works out elbows and knees, so one animation fits a dwarf and an elf alike.

use crate::looks::Grip;
use macroquad::prelude::{vec2, Vec2};

/// Hands are measured in arm lengths from the shoulder, feet and body in leg lengths. x is forward, y is up.
#[derive(Clone, Copy)]
pub struct Pose {
    pub body: Vec2,
    /// Forward lean, in degrees. All weapon angles are too: 0 points up, 90 points forward.
    pub lean: f32,
    pub main: Vec2,
    pub main_angle: f32,
    pub off: Vec2,
    pub front_foot: f32,
    pub back_foot: f32,
    /// 0 = bow string at rest, 1 = fully drawn.
    pub draw: f32,
    /// Strength of the magic glow.
    pub glow: f32,
}

fn mix(a: Pose, b: Pose, t: f32) -> Pose {
    let f = |a: f32, b: f32| a + (b - a) * t;
    Pose {
        body: a.body.lerp(b.body, t), lean: f(a.lean, b.lean), main: a.main.lerp(b.main, t), main_angle: f(a.main_angle, b.main_angle),
        off: a.off.lerp(b.off, t), front_foot: f(a.front_foot, b.front_foot), back_foot: f(a.back_foot, b.back_foot),
        draw: f(a.draw, b.draw), glow: f(a.glow, b.glow),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action { Idle, Attack, Guard, Hurt }

/// Seconds until an action is over. Guard and Idle hold until told otherwise.
pub fn length(action: Action) -> f32 {
    match action { Action::Attack => 0.95, Action::Hurt => 0.5, _ => f32::INFINITY }
}

pub fn idle(grip: Grip) -> Pose {
    let base = Pose {
        body: vec2(0.0, 0.0), lean: 3.0, main: vec2(0.62, -0.50), main_angle: 32.0, off: vec2(0.46, -0.74),
        front_foot: 0.24, back_foot: -0.28, draw: 0.0, glow: 0.15,
    };
    match grip {
        Grip::OneHand => base,
        Grip::Stab => Pose { main: vec2(0.50, -0.55), main_angle: 62.0, lean: 9.0, ..base },
        Grip::TwoHand => Pose { main: vec2(0.45, -0.72), main_angle: 24.0, ..base },
        Grip::Bow => Pose { main: vec2(0.30, -0.70), off: vec2(0.66, -0.42), main_angle: 14.0, ..base },
        Grip::Staff => Pose { main: vec2(0.72, -0.42), main_angle: 3.0, ..base },
    }
}

/// (time from 0 to 1, pose). The hit lands at the third key.
fn attack(grip: Grip) -> [(f32, Pose); 6] {
    let i = idle(grip);
    let (windup, strike, follow) = match grip {
        Grip::OneHand => (
            Pose { main: vec2(-0.38, 0.72), main_angle: -62.0, lean: -9.0, body: vec2(-0.12, 0.0), ..i },
            Pose { main: vec2(0.95, 0.02), main_angle: 96.0, lean: 17.0, body: vec2(0.42, -0.08), front_foot: 0.62, ..i },
            Pose { main: vec2(0.62, -0.70), main_angle: 138.0, lean: 20.0, body: vec2(0.44, -0.10), front_foot: 0.62, ..i },
        ),
        Grip::Stab => (
            Pose { main: vec2(-0.55, -0.32), main_angle: 88.0, lean: -4.0, body: vec2(-0.25, -0.12), ..i },
            Pose { main: vec2(1.0, 0.0), main_angle: 90.0, lean: 24.0, body: vec2(0.85, -0.18), front_foot: 0.70, back_foot: -0.62, ..i },
            Pose { main: vec2(0.92, -0.05), main_angle: 92.0, lean: 21.0, body: vec2(0.80, -0.16), front_foot: 0.70, back_foot: -0.60, ..i },
        ),
        Grip::TwoHand => (
            Pose { main: vec2(0.05, 0.62), main_angle: -58.0, lean: -13.0, body: vec2(-0.15, 0.0), ..i },
            Pose { main: vec2(0.86, -0.34), main_angle: 104.0, lean: 24.0, body: vec2(0.36, -0.16), front_foot: 0.62, ..i },
            Pose { main: vec2(0.80, -0.50), main_angle: 112.0, lean: 26.0, body: vec2(0.36, -0.18), front_foot: 0.62, ..i },
        ),
        Grip::Bow => (
            Pose { off: vec2(0.98, 0.08), main: vec2(0.02, 0.10), main_angle: 0.0, draw: 1.0, lean: -4.0, ..i },
            Pose { off: vec2(0.98, 0.08), main: vec2(-0.20, 0.14), main_angle: 0.0, draw: 0.0, lean: -6.0, ..i },
            Pose { off: vec2(0.96, 0.02), main: vec2(-0.25, 0.10), main_angle: 4.0, draw: 0.0, lean: -4.0, ..i },
        ),
        Grip::Staff => (
            Pose { main: vec2(0.42, 0.55), main_angle: -12.0, off: vec2(0.62, 0.50), lean: -8.0, body: vec2(-0.08, 0.05), glow: 0.8, ..i },
            Pose { main: vec2(0.95, 0.12), main_angle: 38.0, off: vec2(0.90, 0.25), lean: 14.0, body: vec2(0.22, -0.04), glow: 1.0, ..i },
            Pose { main: vec2(0.92, 0.05), main_angle: 42.0, off: vec2(0.85, 0.15), lean: 12.0, body: vec2(0.22, -0.04), glow: 0.6, ..i },
        ),
    };
    [(0.0, i), (0.36, windup), (0.50, strike), (0.60, follow), (0.72, follow), (1.0, i)]
}

/// `t` is seconds since the action started, `clock` keeps running for breathing.
pub fn at(action: Action, grip: Grip, t: f32, clock: f32) -> Pose {
    let rest = idle(grip);
    let mut p = match action {
        Action::Idle => rest,
        Action::Attack => {
            let keys = attack(grip);
            let x = (t / length(Action::Attack)).clamp(0.0, 1.0);
            let n = keys.iter().rposition(|k| k.0 <= x).unwrap_or(0).min(keys.len() - 2);
            let (from, to) = (keys[n], keys[n + 1]);
            let u = (x - from.0) / (to.0 - from.0);
            // The strike speeds up into the hit, everything else eases in and out.
            let u = if n == 1 { u * u } else { u * u * (3.0 - 2.0 * u) };
            mix(from.1, to.1, u)
        }
        Action::Guard => {
            let up = Pose { main: vec2(0.62, -0.05), main_angle: -18.0, off: vec2(0.80, 0.0), lean: -5.0, body: vec2(-0.05, -0.14), front_foot: 0.42, back_foot: -0.46, ..rest };
            mix(rest, up, (t / 0.18).min(1.0))
        }
        Action::Hurt => {
            let back = Pose { main: vec2(0.25, -0.35), off: vec2(0.10, -0.40), lean: -22.0, body: vec2(-0.38, -0.08), ..rest };
            let x = t / length(Action::Hurt);
            mix(rest, back, if x < 0.2 { x / 0.2 } else { (1.0 - x) / 0.8 }.clamp(0.0, 1.0))
        }
    };
    let breath = (clock * 2.1).sin();
    p.body.y += breath * 0.012;
    p.main.y += breath * 0.02;
    p.off.y += breath * 0.025;
    p
}
