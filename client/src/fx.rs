//! Things that fly around for a moment: sparks, numbers, projectiles and the d20.

use crate::stage::Stage;
use crate::ui::*;
use macroquad::prelude::*;

struct Spark { at: Vec2, speed: Vec2, born: f32, life: f32, size: f32, color: Color }
/// Soft clouds near the floor.
struct Dust { at: Vec2, speed: Vec2, born: f32, size: f32 }
/// What a hit leaves in the air for a moment.
#[derive(Clone, Copy, PartialEq)]
pub enum Mark { Cut, Thud, Ice, Wind }
struct Struck { mark: Mark, at: Vec2, facing: f32, big: f32, born: f32 }
struct Pop { text: String, at: Vec2, born: f32, size: f32, color: Color }
struct Shot { from: Vec2, to: Vec2, born: f32, color: Color, arrow: bool }
/// A d20 in the air. `result` is shown once it lands.
pub struct Die { pub value: i32, pub born: f32, pub lands: f32, pub gone: f32, pub title: String, pub sum: String, pub result: &'static str, pub color: Color }

#[derive(Default)]
pub struct Fx { sparks: Vec<Spark>, pops: Vec<Pop>, shots: Vec<Shot>, dust: Vec<Dust>, struck: Vec<Struck>, pub die: Option<Die>, shake: f32 }

pub const SHOT_TIME: f32 = 0.14;

impl Fx {
    pub fn burst(&mut self, at: Vec2, color: Color, count: usize, clock: f32) {
        for _ in 0..count {
            let speed = Vec2::from_angle(rand::gen_range(0.0, std::f32::consts::TAU)) * rand::gen_range(40.0, 320.0) - vec2(0.0, 90.0);
            self.sparks.push(Spark { at, speed, born: clock, life: rand::gen_range(0.25, 0.75), size: rand::gen_range(1.5, 5.0), color });
        }
    }
    pub fn pop(&mut self, text: impl Into<String>, at: Vec2, size: f32, color: Color, clock: f32) {
        let text = text.into();
        // Checks timing without looking: every text that pops up, and when.
        if std::env::var_os("PARTY_TIMELINE").is_some() { println!("{clock:7.2}  {text}"); }
        // Texts in the same place at the same time go above each other.
        let crowd = self.pops.iter().filter(|p| (p.at.x - at.x).abs() < 60.0 && clock - p.born < 0.7).count() as f32;
        self.pops.push(Pop { text, at: at - vec2(0.0, crowd * 50.0), born: clock, size, color });
    }
    pub fn shoot(&mut self, from: Vec2, to: Vec2, color: Color, arrow: bool, clock: f32) { self.shots.push(Shot { from, to, born: clock, color, arrow }); }
    pub fn dust(&mut self, at: Vec2, count: usize, clock: f32) {
        for _ in 0..count { self.dust.push(Dust { at: at + vec2(rand::gen_range(-26.0, 26.0), rand::gen_range(-3.0, 5.0)), speed: vec2(rand::gen_range(-60.0, 60.0), rand::gen_range(-34.0, -6.0)), born: clock, size: rand::gen_range(5.0, 13.0) }); }
    }
    /// `facing` is the way the hit goes, `big` is 1 for a normal one.
    pub fn strike(&mut self, mark: Mark, at: Vec2, facing: f32, big: f32, clock: f32) { self.struck.push(Struck { mark, at, facing, big, born: clock }); }
    pub fn shake(&mut self, clock: f32) { self.shake = clock; }

    /// How far the whole picture is knocked aside.
    pub fn knock(&self, clock: f32) -> Vec2 {
        let left = 1.0 - (clock - self.shake) / 0.3;
        if self.shake == 0.0 || left <= 0.0 { Vec2::ZERO } else { vec2((clock * 91.0).sin(), (clock * 73.0).cos()) * 7.0 * left }
    }

    pub fn draw(&mut self, stage: &Stage, clock: f32) {
        self.sparks.retain(|s| clock - s.born < s.life);
        self.pops.retain(|p| clock - p.born < 1.5);
        self.shots.retain(|s| clock - s.born < SHOT_TIME);
        self.dust.retain(|d| clock - d.born < 0.7);
        self.struck.retain(|s| clock - s.born < 0.5);
        for d in self.dust.iter().filter(|d| clock >= d.born) {
            let t = (clock - d.born) / 0.7;
            let at = d.at + d.speed * (1.0 - (1.0 - t).powi(2)) * 0.7;
            draw_circle(at.x, at.y, d.size * (0.6 + t), Color::new(0.72, 0.62, 0.52, 0.30 * (1.0 - t)));
        }
        for s in &self.struck { struck(s, clock - s.born); }
        for s in &self.sparks {
            let t = clock - s.born;
            let at = s.at + s.speed * t + vec2(0.0, 260.0 * t * t);
            draw_circle(at.x, at.y, s.size * (1.0 - t / s.life), s.color);
        }
        for s in self.shots.iter().filter(|s| clock >= s.born) {
            let at = s.from.lerp(s.to, (clock - s.born) / SHOT_TIME);
            let way = (s.to - s.from).normalize_or_zero();
            if s.arrow { let tail = at - way * 46.0; draw_line(tail.x, tail.y, at.x, at.y, 3.0, s.color); continue; }
            for i in 0..7 { let p = at - way * i as f32 * 11.0; draw_circle(p.x, p.y, 13.0 - i as f32 * 1.7, Color { a: 1.0 - i as f32 * 0.13, ..s.color }); }
        }
        for p in &self.pops {
            let t = clock - p.born;
            let grow = 1.0 + 0.5 * (1.0 - t / 0.12).max(0.0);
            stage.text(&p.text, p.at - vec2(0.0, 44.0 * (1.0 - (1.0 - t / 1.5).powi(3))), p.size * grow, Color { a: ((1.5 - t) / 0.4).min(1.0), ..p.color });
        }
        if self.die.as_ref().is_some_and(|d| clock > d.gone) { self.die = None; }
        if let Some(d) = &self.die { die(stage, d, clock); }
    }
}

fn struck(s: &Struck, t: f32) {
    let k = s.big;
    match s.mark {
        // A bright crescent that sweeps down and thins out.
        Mark::Cut => {
            let life = 1.0 - t / 0.26;
            if life <= 0.0 { return; }
            let p = |i: f32, r: f32| { let a = (-65.0 + i * 13.0_f32).to_radians(); s.at + vec2(a.cos() * s.facing * r - 26.0 * s.facing * k, a.sin() * r) };
            let shown = ((t / 0.06).min(1.0) * 10.0) as usize;
            for i in 0..shown {
                let (a, b) = (i as f32, i as f32 + 1.0);
                let thick = |i: f32| 22.0 * k * life.sqrt() * (i / 10.0 * std::f32::consts::PI).sin();
                let (r, color) = (66.0 * k, Color::new(1.0, 0.97, 0.88, 0.95 * life));
                draw_triangle(p(a, r), p(b, r), p(a, r - thick(a)), color);
                draw_triangle(p(b, r), p(b, r - thick(b)), p(a, r - thick(a)), color);
            }
        }
        Mark::Thud => {
            let t = t / 0.22;
            if t >= 1.0 { return; }
            draw_circle_lines(s.at.x, s.at.y, (14.0 + 46.0 * t) * k, 7.0 * (1.0 - t), Color::new(1.0, 0.92, 0.75, 1.0 - t));
            for i in 0..8 { let way = Vec2::from_angle(i as f32 * 0.785 + 0.3); let (a, b) = (s.at + way * (20.0 + 40.0 * t) * k, s.at + way * (34.0 + 52.0 * t) * k); draw_line(a.x, a.y, b.x, b.y, 4.0 * (1.0 - t), Color::new(1.0, 0.92, 0.75, 1.0 - t)); }
        }
        Mark::Ice => {
            let grow = (t / 0.07).min(1.0);
            let a = ((0.5 - t) / 0.3).clamp(0.0, 1.0);
            for i in 0..9 {
                let way = Vec2::from_angle(i as f32 * 0.698 - 0.4);
                let long = (30.0 + (i * 7 % 5) as f32 * 9.0) * k * grow;
                let (side, tip) = (way.perp() * 6.0 * k, s.at + way * long);
                draw_triangle(s.at + side, s.at - side, tip, Color::new(0.62, 0.88, 1.0, 0.85 * a));
                draw_triangle(s.at, s.at - side, tip, Color::new(0.90, 0.98, 1.0, 0.85 * a));
            }
        }
        Mark::Wind => for i in 0..5 {
            let y = s.at.y + (i as f32 - 2.0) * 19.0;
            let head = s.at.x + s.facing * (-90.0 + t * 520.0 - (i * 3 % 5) as f32 * 16.0);
            let a = (1.0 - t / 0.5) * 0.8;
            for n in 0..14 {
                let q = |n: f32| vec2(head - s.facing * n * 7.0, y + (n * 0.55 + i as f32).sin() * 5.0);
                let (from, to) = (q(n as f32), q(n as f32 + 1.0));
                draw_line(from.x, from.y, to.x, to.y, 3.5 * (1.0 - n as f32 / 14.0), Color::new(0.88, 0.86, 1.0, a * (1.0 - n as f32 / 14.0)));
            }
        },
    }
}

fn die(stage: &Stage, d: &Die, clock: f32) {
    let landed = clock >= d.lands;
    let t = ((clock - d.born) / (d.lands - d.born)).clamp(0.0, 1.0);
    let spin = (1.0 - t) * (1.0 - t) * 9.0;
    let c = vec2(640.0 - (1.0 - t) * 150.0, 232.0 - (t * std::f32::consts::PI * 2.0).sin().abs() * 70.0 * (1.0 - t));
    let r = 62.0 * if landed { 1.0 + 0.25 * (1.0 - (clock - d.lands) / 0.15).max(0.0) } else { 0.92 };
    let p = |i: usize, k: f32| c + Vec2::from_angle(spin + (i as f32 * 60.0 - 90.0).to_radians()) * r * k;
    if landed { for i in 0..12 { draw_poly(c.x, c.y, 6, r + i as f32 * 3.0, 30.0, Color { a: 0.035, ..d.color }); } }
    let red = |k: f32| Color::new(0.80 * k + 0.05, 0.16 * k + 0.02, 0.17 * k + 0.03, 1.0);
    let inner = [p(0, 0.6), p(2, 0.6), p(4, 0.6)];
    for i in 0..6 {
        let k = [0.95, 0.55, 0.38, 0.30, 0.45, 0.75][i];
        let near = if i % 2 == 0 { inner[i / 2] } else { inner[i.div_ceil(2) % 3] };
        draw_triangle(p(i, 1.0), p(i + 1, 1.0), near, red(k));
        if i % 2 == 0 { draw_triangle(p(i + 1, 1.0), near, inner[(i / 2 + 1) % 3], red(k * 0.85)); }
    }
    draw_triangle(inner[0], inner[1], inner[2], red(1.05));
    let edge = Color::new(1.0, 0.68, 0.42, 0.9);
    for i in 0..6 { let (a, b) = (p(i, 1.0), p(i + 1, 1.0)); draw_line(a.x, a.y, b.x, b.y, 2.5, edge); }
    for i in 0..3 { let (a, b) = (inner[i], inner[(i + 1) % 3]); draw_line(a.x, a.y, b.x, b.y, 2.0, edge); }
    let number = if landed { d.value } else { 1 + ((clock * 24.0) as i32 * 7) % 20 };
    stage.text(&number.to_string(), c, 34.0, WHITE);
    stage.text(&d.title, vec2(640.0, 132.0), 20.0, PAPER);
    if landed {
        stage.text(&d.sum, vec2(640.0, 316.0), 20.0, PAPER);
        stage.text(d.result, vec2(640.0, 346.0), 32.0, d.color);
    }
}
