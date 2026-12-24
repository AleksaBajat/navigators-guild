//! Small pictures drawn from simple shapes, so a card can be understood without reading it.

use macroquad::prelude::*;

/// Draws in a box from -1 to 1 around `at`, y down.
struct Brush { at: Vec2, size: f32, color: Color }
impl Brush {
    fn p(&self, x: f32, y: f32) -> Vec2 { self.at + vec2(x, y) * self.size }
    fn poly(&self, points: &[(f32, f32)]) {
        let n = points.len() as f32;
        let c = points.iter().fold(Vec2::ZERO, |a, q| a + self.p(q.0, q.1)) / n;
        for i in 0..points.len() { let (a, b) = (points[i], points[(i + 1) % points.len()]); draw_triangle(c, self.p(a.0, a.1), self.p(b.0, b.1), self.color); }
    }
    fn line(&self, points: &[(f32, f32)], w: f32) {
        for q in points.windows(2) { let (a, b) = (self.p(q[0].0, q[0].1), self.p(q[1].0, q[1].1)); draw_line(a.x, a.y, b.x, b.y, w * self.size, self.color); }
        for q in points { let c = self.p(q.0, q.1); draw_circle(c.x, c.y, w * self.size / 2.0, self.color); }
    }
    fn arc(&self, x: f32, y: f32, r: f32, from: f32, to: f32, w: f32) {
        let points: Vec<(f32, f32)> = (0..=14).map(|i| { let a = (from + (to - from) * i as f32 / 14.0).to_radians(); (x + r * a.cos(), y + r * a.sin()) }).collect();
        self.line(&points, w);
    }
    fn dot(&self, x: f32, y: f32, r: f32) { let c = self.p(x, y); draw_circle(c.x, c.y, r * self.size, self.color); }
    /// An arrow head at the end of a line.
    fn arrow(&self, a: (f32, f32), b: (f32, f32), w: f32) {
        self.line(&[a, b], w);
        let d = (vec2(b.0, b.1) - vec2(a.0, a.1)).normalize_or_zero() * 0.42;
        let s = d.perp() * 0.85;
        self.poly(&[(b.0 + d.x * 0.7, b.1 + d.y * 0.7), (b.0 - d.x * 0.4 + s.x, b.1 - d.y * 0.4 + s.y), (b.0 - d.x * 0.4 - s.x, b.1 - d.y * 0.4 - s.y)]);
    }
}

pub fn icon(name: &str, at: Vec2, size: f32, color: Color) {
    let b = Brush { at, size, color };
    match name {
        "sword" => { b.poly(&[(-0.35, 0.2), (-0.15, 0.4), (0.85, -0.7), (0.9, -0.9), (0.7, -0.85)]); b.line(&[(-0.6, 0.05), (0.0, 0.6)], 0.16); b.line(&[(-0.4, 0.4), (-0.8, 0.8)], 0.2); }
        "knife" => { b.poly(&[(-0.2, 0.0), (0.1, 0.3), (0.8, -0.5), (0.8, -0.8), (0.5, -0.7)]); b.line(&[(-0.4, 0.0), (0.05, 0.42)], 0.14); b.line(&[(-0.2, 0.25), (-0.7, 0.75)], 0.26); }
        "hammer" => { b.line(&[(-0.7, 0.8), (0.2, -0.2)], 0.2); b.poly(&[(-0.35, -0.45), (0.15, -0.95), (0.9, -0.2), (0.4, 0.3)]); }
        "hook" => { b.line(&[(0.8, -0.8), (0.1, -0.1)], 0.18); b.arc(-0.25, 0.25, 0.5, -45.0, 190.0, 0.2); b.poly(&[(-0.95, 0.25), (-0.5, 0.25), (-0.75, -0.2)]); }
        "slam" => { b.poly(&[(-0.9, -0.5), (-0.35, -0.6), (-0.35, 0.6), (-0.9, 0.5)]); b.arrow((-0.1, 0.0), (0.6, 0.0), 0.2); b.line(&[(0.0, -0.6), (0.3, -0.8)], 0.12); b.line(&[(0.0, 0.6), (0.3, 0.8)], 0.12); }
        "roll" => { b.arc(0.05, 0.05, 0.6, -40.0, 200.0, 0.2); b.poly(&[(-0.9, 0.0), (-0.2, 0.0), (-0.55, -0.55)]); b.dot(0.05, 0.05, 0.18); }
        "sand" => { b.poly(&[(-0.9, 0.7), (-0.35, 0.05), (-0.1, 0.3), (-0.5, 0.9)]); for (x, y, r) in [(0.0, -0.1, 0.13), (0.3, 0.15, 0.1), (0.3, -0.4, 0.14), (0.65, -0.1, 0.12), (0.6, -0.7, 0.1), (0.85, -0.45, 0.13)] { b.dot(x, y, r); } }
        "bow" => { b.arc(-0.35, 0.0, 0.85, -65.0, 65.0, 0.16); b.line(&[(0.0, -0.78), (0.0, 0.78)], 0.06); b.arrow((-0.8, 0.0), (0.7, 0.0), 0.12); }
        "frost" => for i in 0..3 { let a = (i as f32 * 60.0 + 30.0).to_radians(); let (x, y) = (a.cos(), a.sin()); b.line(&[(-0.85 * x, -0.85 * y), (0.85 * x, 0.85 * y)], 0.14); for s in [-1.0, 1.0f32] { let q = vec2(x, y) * 0.5 * s; for t in [-1.0, 1.0f32] { let r = Vec2::from_angle(t * 0.8).rotate(vec2(x, y) * s) * 0.3; b.line(&[(q.x, q.y), (q.x + r.x, q.y + r.y)], 0.1); } } },
        "gust" => { b.line(&[(-0.9, -0.3), (0.4, -0.3)], 0.15); b.arc(0.4, -0.58, 0.28, 90.0, -150.0, 0.15); b.line(&[(-0.6, 0.05), (0.8, 0.05)], 0.15); b.line(&[(-0.9, 0.4), (0.2, 0.4)], 0.15); b.arc(0.2, 0.64, 0.24, -90.0, 130.0, 0.15); }
        "shout" => { b.poly(&[(-0.9, -0.25), (-0.5, -0.25), (0.1, -0.75), (0.1, 0.75), (-0.5, 0.25), (-0.9, 0.25)]); b.arc(0.1, 0.0, 0.4, -45.0, 45.0, 0.13); b.arc(0.1, 0.0, 0.75, -45.0, 45.0, 0.13); }
        "flag" => { b.line(&[(-0.6, -0.9), (-0.6, 0.9)], 0.15); b.poly(&[(-0.5, -0.85), (0.85, -0.45), (-0.5, 0.05)]); }
        "shield" => b.poly(&[(0.0, -0.95), (0.8, -0.65), (0.7, 0.2), (0.0, 0.95), (-0.7, 0.2), (-0.8, -0.65)]),
        "left" => b.arrow((0.7, 0.0), (-0.5, 0.0), 0.26),
        "right" => b.arrow((-0.7, 0.0), (0.5, 0.0), 0.26),
        "swap" => { b.arrow((-0.7, -0.4), (0.5, -0.4), 0.18); b.arrow((0.7, 0.4), (-0.5, 0.4), 0.18); }
        "cancel" => { b.arc(0.0, 0.0, 0.75, 0.0, 360.0, 0.18); b.line(&[(-0.5, -0.5), (0.5, 0.5)], 0.18); }
        "tilt" => { b.line(&[(-0.1, 0.5), (0.55, -0.6)], 0.24); b.dot(0.62, -0.75, 0.2); b.arc(-0.1, 0.5, 0.9, 170.0, 250.0, 0.12); b.line(&[(-0.7, 0.85), (0.7, 0.85)], 0.12); }
        "flame" => { b.poly(&[(0.0, -1.0), (0.35, -0.3), (0.65, -0.45), (0.7, 0.35), (0.3, 0.9), (-0.3, 0.9), (-0.7, 0.35), (-0.45, -0.25), (-0.15, -0.2)]); }
        "stars" => for i in 0..3 { let a = i as f32 * 2.1 - 1.2; let (x, y) = (a.cos() * 0.6, a.sin() * 0.35); b.line(&[(x - 0.25, y), (x + 0.25, y)], 0.13); b.line(&[(x, y - 0.25), (x, y + 0.25)], 0.13); },
        "down" => b.arrow((0.0, -0.7), (0.0, 0.5), 0.26),
        "wait" => { b.dot(-0.55, 0.0, 0.18); b.dot(0.0, 0.0, 0.18); b.dot(0.55, 0.0, 0.18); }
        _ => b.dot(0.0, 0.0, 0.5),
    }
}
