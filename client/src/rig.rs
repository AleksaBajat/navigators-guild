//! The one character model. Every hero and humanoid enemy is this skeleton with other
//! proportions, and every item is drawn in the frame of the body part that holds it.

use crate::looks::{Figure, Grip, Look, Shape, Slot};
use crate::pose::{self, Action, Pose};
use macroquad::prelude::*;

/// What makes a race: sizes and features. Nothing here knows about items.
#[derive(Clone)]
pub struct Race {
    pub name: &'static str,
    pub leg: f32, pub torso: f32, pub shoulders: f32, pub hips: f32, pub arm: f32, pub limb: f32, pub head: f32,
    pub skin: Color, pub hair: Color,
    pub ears: f32, pub beard: bool, pub tusks: bool,
}

fn races() -> [Race; 6] {
    let human = Race {
        name: "Human", leg: 34.0, torso: 34.0, shoulders: 12.5, hips: 9.5, arm: 34.0, limb: 4.6, head: 11.5,
        skin: Color::from_hex(0xd9a27a), hair: Color::from_hex(0x4a2d1c), ears: 0.0, beard: false, tusks: false,
    };
    [
        Race { name: "Dwarf", leg: 21.0, torso: 32.0, shoulders: 16.5, hips: 13.0, arm: 31.0, limb: 6.2, head: 13.0, hair: Color::from_hex(0xb4511f), beard: true, ..human.clone() },
        Race { name: "Goblin", leg: 20.0, torso: 23.0, shoulders: 9.5, hips: 7.5, arm: 29.0, limb: 3.7, head: 13.0, skin: Color::from_hex(0x6f9a86), hair: Color::from_hex(0x24302c), ears: 20.0, ..human.clone() },
        Race { name: "Elf", leg: 41.0, torso: 35.0, shoulders: 10.5, hips: 7.8, arm: 36.0, limb: 3.9, head: 10.5, skin: Color::from_hex(0xe6bf9c), hair: Color::from_hex(0xe6e3ee), ears: 9.0, ..human.clone() },
        Race { name: "Brute", leg: 32.0, torso: 37.0, shoulders: 17.0, hips: 13.0, arm: 37.0, limb: 6.0, head: 12.0, ..human.clone() },
        Race { name: "Troll", leg: 27.0, torso: 46.0, shoulders: 24.0, hips: 17.0, arm: 50.0, limb: 8.5, head: 12.5, hair: Color::from_hex(0x2c3a30), ears: 7.0, tusks: true, ..human.clone() },
        human,
    ]
}

/// One look per slot.
#[derive(Clone)]
pub struct Outfit { pub looks: [Look; 5] }

impl Outfit {
    pub fn get(&self, slot: Slot) -> &Look { &self.looks[slot as usize] }
    pub fn set(&mut self, look: &Look) { self.looks[look.slot as usize] = look.clone(); }
}

/// A place and direction on the body. Local y points along `up`, local x points forward from it.
#[derive(Clone, Copy)]
struct Frame { at: Vec2, up: Vec2 }

impl Frame {
    fn new(at: Vec2, degrees: f32) -> Frame { let a = degrees.to_radians(); Frame { at, up: vec2(a.sin(), a.cos()) } }
    fn p(&self, x: f32, y: f32) -> Vec2 { self.at + self.up * y + vec2(self.up.y, -self.up.x) * x }
}

/// Turns character space (feet at 0,0, y up) into the screen.
struct Pen { feet: Vec2, scale: f32, flip: f32, turn: Vec2, dim: f32, only: Option<Color> }

impl Pen {
    fn s(&self, p: Vec2) -> Vec2 { let p = self.turn.rotate(p); self.feet + vec2(p.x * self.flip, -p.y) * self.scale }
    fn c(&self, c: Color) -> Color { let c = self.only.unwrap_or(c); Color::new(c.r * self.dim, c.g * self.dim, c.b * self.dim, c.a) }
    fn shape(&self, points: &[Vec2], color: Color) {
        let color = self.c(color);
        let center = self.s(points.iter().fold(Vec2::ZERO, |a, b| a + *b) / points.len() as f32);
        for i in 0..points.len() { draw_triangle(center, self.s(points[i]), self.s(points[(i + 1) % points.len()]), color); }
    }
    fn on(&self, f: Frame, points: &[(f32, f32)], color: Color) {
        let points: Vec<Vec2> = points.iter().map(|q| f.p(q.0, q.1)).collect();
        self.shape(&points, color);
    }
    fn dot(&self, p: Vec2, r: f32, color: Color) { let q = self.s(p); draw_poly(q.x, q.y, 36, r * self.scale, 0.0, self.c(color)); }
    fn line(&self, a: Vec2, b: Vec2, w: f32, color: Color) { let (a, b) = (self.s(a), self.s(b)); draw_line(a.x, a.y, b.x, b.y, w * self.scale, self.c(color)); }
    fn limb(&self, a: Vec2, b: Vec2, ra: f32, rb: f32, color: Color) {
        let side = (b - a).normalize_or_zero().perp();
        self.shape(&[a + side * ra, b + side * rb, b - side * rb, a - side * ra], color);
        self.dot(a, ra, color); self.dot(b, rb, color);
    }
}

pub fn shade(c: Color, k: f32) -> Color { Color::new(c.r * k, c.g * k, c.b * (k * 0.9 + 0.1), c.a) }

/// Elbow or knee for a limb of two equal halves. `bend` picks the side it points to.
fn joint(from: Vec2, to: Vec2, length: f32, bend: f32) -> (Vec2, Vec2) {
    let reach = (to - from).clamp_length_max(length * 0.995);
    let half = length / 2.0;
    let out = (half * half - reach.length_squared() / 4.0).max(0.0).sqrt();
    (from + reach / 2.0 + reach.normalize_or_zero().perp() * out * bend, from + reach)
}

struct Joints { hips: Vec2, chest: Frame, head: Frame, main_hand: Vec2, off_hand: Vec2, weapon: Frame }

fn joints(race: &Race, pose: &Pose, grip: Grip) -> Joints {
    let hips = vec2(pose.body.x * race.leg, race.leg * (0.95 + pose.body.y) + 2.0);
    let chest = Frame::new(hips, pose.lean);
    let shoulder = chest.p(0.0, race.torso * 0.88);
    let main_hand = shoulder + (pose.main * race.arm).clamp_length_max(race.arm * 0.99);
    let mut off_hand = shoulder + (pose.off * race.arm).clamp_length_max(race.arm * 0.99);
    let weapon = if grip == Grip::Bow { Frame::new(off_hand, pose.main_angle) } else { Frame::new(main_hand, pose.main_angle) };
    if grip == Grip::TwoHand { off_hand = weapon.p(0.0, 13.0); }
    Joints { hips, chest, head: Frame::new(chest.p(1.0, race.torso + race.head * 0.72), pose.lean * 0.4), main_hand, off_hand, weapon }
}

/// How far the weapon reaches from the hand, for the slash trail.
fn reach(look: &Look) -> f32 {
    look.size * match look.shape { Shape::Sword => 56.0, Shape::Axe => 46.0, Shape::Hammer | Shape::Club => 50.0, _ => 0.0 }
}

#[derive(Clone)]
pub struct Character { pub race: Race, pub outfit: Outfit, pub scale: f32, pub action: Action, pub since: f32 }

/// Passing changes to how a character is drawn.
#[derive(Clone, Copy)]
pub struct Mood { /** 0 stands, 1 lies on its back. */ pub fallen: f32, /** Flashes white when hit. */ pub flash: bool, /** 1 is fully lit. */ pub light: f32 }
pub const FINE: Mood = Mood { fallen: 0.0, flash: false, light: 1.0 };

impl Character {
    pub fn new(figure: &Figure, looks: &[Look]) -> Character {
        let mut race = races().into_iter().find(|r| r.name == figure.race).unwrap_or_else(|| panic!("no race called {}", figure.race));
        if let Some(skin) = figure.skin { race.skin = skin; }
        let look = |id: &String| looks.iter().find(|l| l.id == *id).unwrap_or_else(|| panic!("no look called {id}")).clone();
        Character { race, outfit: Outfit { looks: figure.looks.each_ref().map(look) }, scale: figure.scale, action: Action::Idle, since: 0.0 }
    }

    /// From the feet to the top of the head.
    pub fn height(&self) -> f32 { (self.race.leg + self.race.torso + self.race.head * 2.0) * self.scale }

    pub fn play(&mut self, action: Action, clock: f32) { self.action = action; self.since = clock; }

    pub fn update(&mut self, clock: f32) {
        if clock - self.since > pose::length(self.action) { self.play(Action::Idle, clock); }
    }

    /// `feet` is the middle of the base on screen. `facing` is 1 for right, -1 for left.
    pub fn draw(&self, feet: Vec2, scale: f32, facing: f32, clock: f32, rim: Color, mood: Mood) {
        let grip = self.outfit.get(Slot::Main).grip();
        let t = clock - self.since;
        let now = pose::at(self.action, grip, t, clock);
        let pen = |offset: Vec2, only| Pen { feet: feet + offset, scale, flip: facing, turn: Vec2::from_angle(mood.fallen * 1.5), dim: (1.0 - 0.45 * mood.fallen) * mood.light, only };

        self.trail(&pen(Vec2::ZERO, None), grip, t, clock);
        // Light from the front: the same figure in one color, peeking out at the edge.
        self.figure(&pen(vec2(1.5 * facing, -0.8) * scale, Some(rim)), &now, grip);
        self.figure(&pen(Vec2::ZERO, mood.flash.then_some(WHITE)), &now, grip);
    }

    fn trail(&self, pen: &Pen, grip: Grip, t: f32, clock: f32) {
        let weapon = self.outfit.get(Slot::Main);
        let far = reach(weapon);
        if self.action != Action::Attack || far == 0.0 { return; }
        let blade = |back: f32| {
            let j = joints(&self.race, &pose::at(Action::Attack, grip, t - back, clock), grip);
            (j.weapon.p(0.0, far * 0.45), j.weapon.p(0.0, far))
        };
        const STEPS: usize = 14;
        for i in 0..STEPS {
            let (a, b) = (blade(i as f32 * 0.008), blade((i + 1) as f32 * 0.008));
            if (a.1 - b.1).length() < 3.0 { continue; } // only when it moves fast
            let color = Color { a: 0.42 * (1.0 - i as f32 / STEPS as f32), ..Color::new(1.0, 0.94, 0.80, 1.0) };
            pen.shape(&[a.0, a.1, b.1, b.0], color);
        }
    }

    fn figure(&self, pen: &Pen, pose: &Pose, grip: Grip) {
        let r = &self.race;
        let j = joints(r, pose, grip);
        let body = self.outfit.get(Slot::Body);
        let robe = body.shape == Shape::Robe;
        let (cloth, dark) = (body.main, shade(body.main, 0.62));
        let boots = Color::from_hex(0x6a4a35);
        let shoulder = j.chest.p(0.0, r.torso * 0.88);

        // Far side first
        self.cloak(pen, &j);
        let far_sleeve = if body.shape == Shape::Plate { shade(body.main, 0.55) } else { dark };
        let (elbow, hand) = joint(shoulder, j.off_hand, r.arm, 1.0);
        pen.limb(shoulder, elbow, r.limb, r.limb * 0.85, far_sleeve);
        pen.limb(elbow, hand, r.limb * 0.85, r.limb * 0.7, far_sleeve);
        if grip == Grip::Bow { self.weapon(pen, &j, pose); }
        pen.dot(hand, r.limb * 0.95, shade(r.skin, 0.7));

        for (foot, tone) in [(pose.back_foot, 0.6), (pose.front_foot, 1.0)] {
            let hip = j.hips + vec2(foot.signum() * r.hips * 0.35, 0.0);
            let (knee, ankle) = joint(hip, vec2(foot * r.leg, 3.5), r.leg * 1.02, 1.0);
            let leg = if body.shape == Shape::Plate { shade(body.main, 0.8 * tone) } else { shade(Color::from_hex(0x7a6a5a), tone) };
            pen.limb(hip, knee, r.limb * 1.25, r.limb, leg);
            pen.limb(knee, ankle, r.limb, r.limb * 0.85, shade(boots, tone));
            pen.shape(&[ankle + vec2(-4.5, -3.5), ankle + vec2(-4.0, 3.0), ankle + vec2(3.0, 3.0), ankle + vec2(9.5, -1.0), ankle + vec2(9.5, -3.5)], shade(boots, tone));
        }

        // Torso
        let (s, h, top) = (r.shoulders, r.hips, r.torso);
        let skirt = if robe { -(r.leg * 0.80) } else { -(r.leg * 0.26) };
        let flare = if robe { 1.75 } else { 1.25 };
        pen.on(j.chest, &[(-h * flare, skirt), (-h, 2.0), (h, 2.0), (h * flare * 1.1, skirt)], shade(cloth, 0.85));
        pen.on(j.chest, &[(-h * flare, skirt), (-h, 2.0), (-h * 0.2, 2.0), (-h * 0.5, skirt)], shade(dark, 0.85));
        let hull = [(-h, 0.0), (-s, top * 0.72), (-s * 0.72, top), (s * 0.72, top), (s, top * 0.72), (h, 0.0)];
        pen.on(j.chest, &hull, cloth);
        pen.on(j.chest, &[(-h, 0.0), (-s, top * 0.72), (-s * 0.72, top), (-s * 0.18, top), (-h * 0.35, 0.0)], dark);
        if body.shape == Shape::Plate {
            pen.on(j.chest, &[(-s * 0.1, top * 0.9), (s * 0.75, top * 0.78), (h * 0.9, top * 0.36), (0.0, top * 0.30)], shade(body.main, 1.22));
            pen.on(j.chest, &[(-h, top * 0.26), (h * 1.02, top * 0.26), (h * 1.02, top * 0.33), (-h, top * 0.33)], body.accent);
        } else if robe {
            pen.on(j.chest, &[(h * 0.10, skirt), (0.0, top), (s * 0.30, top), (h * 0.62, skirt)], body.accent);
        } else {
            pen.on(j.chest, &[(-s * 0.35, top), (s * 0.15, top * 0.70), (s * 0.60, top)], body.accent);
        }
        pen.on(j.chest, &[(-h * 1.06, -1.0), (h * 1.08, -1.0), (h * 1.08, 4.0), (-h * 1.06, 4.0)], shade(Color::from_hex(0x6b4526), 1.0));
        pen.on(j.chest, &[(h * 0.15, -1.6), (h * 0.65, -1.6), (h * 0.65, 4.6), (h * 0.15, 4.6)], body.accent);

        self.head(pen, &j);
        let shield = self.outfit.get(Slot::Off);
        if shield.shape == Shape::Shield && matches!(grip, Grip::OneHand | Grip::Stab) { draw_shield(pen, hand, shield); }

        // Near arm and weapon on top
        if grip != Grip::Bow { self.weapon(pen, &j, pose); }
        let (elbow, hand) = joint(shoulder, j.main_hand, r.arm, 1.0);
        pen.limb(shoulder, elbow, r.limb * 1.15, r.limb, shade(cloth, 1.12));
        pen.limb(elbow, hand, r.limb, r.limb * 0.75, shade(cloth, 1.0));
        if body.shape == Shape::Plate {
            pen.dot(shoulder, r.limb * 1.45, shade(body.main, 1.15));
            pen.line(elbow.lerp(hand, 0.35), elbow.lerp(hand, 0.8), r.limb * 2.1, body.accent);
        }
        pen.dot(hand, r.limb * 1.05, r.skin);
    }

    fn cloak(&self, pen: &Pen, j: &Joints) {
        let look = self.outfit.get(Slot::Back);
        if look.shape != Shape::Cloak { return; }
        let r = &self.race;
        // The hem lags behind the body, so it swings when the character lunges.
        let hem = vec2(j.hips.x * 0.35 - r.shoulders * 1.5, 7.0);
        let (l, m, n) = (j.chest.p(-r.shoulders * 0.95, r.torso * 0.98), j.chest.p(r.shoulders * 0.7, r.torso), j.chest.p(-r.shoulders * 1.15, r.torso * 0.3));
        pen.shape(&[l, m, vec2(j.hips.x + r.hips * 0.4, 9.0), hem, n], look.main);
        pen.shape(&[l, j.chest.p(-r.shoulders * 0.2, r.torso), hem + vec2(r.shoulders * 1.1, 0.5), hem, n], look.accent);
    }

    fn head(&self, pen: &Pen, j: &Joints) {
        let r = &self.race;
        let look = self.outfit.get(Slot::Head);
        let (f, k) = (j.head, r.head);
        let dark = shade(look.main, 0.62);
        let cowl = look.shape == Shape::Hood;

        if r.ears > 0.0 { pen.on(f, &[(-k * 0.30, -k * 0.30), (-k * 0.35 - r.ears * 0.75, k * 0.25 + r.ears * 0.55), (-k * 0.05, k * 0.40)], shade(r.skin, 0.75)); }
        if look.shape == Shape::None || look.shape == Shape::Hat {
            let long = if r.ears > 0.0 && r.ears < 15.0 { -1.5 } else { -0.55 };
            pen.on(f, &[(-k * 1.08, long * k), (-k * 1.12, k * 0.45), (-k * 0.5, k * 1.12), (k * 0.45, k * 1.10), (k * 0.4, k * 0.2), (-k * 0.3, -k * 0.2)], r.hair);
        }
        pen.dot(f.at, k, r.skin);
        pen.on(f, &[(k * 0.80, k * 0.10), (k * 1.28, -k * 0.18), (k * 0.80, -k * 0.34)], r.skin); // nose
        pen.dot(f.p(k * 0.48, k * 0.12), k * 0.13, Color::from_hex(0x1c1418));
        if matches!(look.shape, Shape::None | Shape::Hat) {
            pen.on(f, &[(-k * 1.10, -k * 0.35), (-k * 1.14, k * 0.45), (-k * 0.62, k * 1.10), (k * 0.20, k * 1.24), (k * 0.86, k * 0.88), (k * 0.98, k * 0.42), (k * 0.10, k * 0.52), (-k * 0.38, -k * 0.10), (-k * 0.62, -k * 0.60)], r.hair);
            pen.on(f, &[(-k * 1.10, -k * 0.35), (-k * 1.14, k * 0.45), (-k * 0.62, k * 1.10), (-k * 0.45, k * 0.30), (-k * 0.62, -k * 0.60)], shade(r.hair, 0.75));
        }
        if r.beard {
            pen.on(f, &[(-k * 0.55, -k * 0.15), (k * 0.92, -k * 0.30), (k * 0.95, -k * 0.95), (k * 0.25, -k * 1.95), (-k * 0.45, -k * 1.05)], r.hair);
        }
        if r.tusks {
            pen.on(f, &[(k * 0.35, -k * 0.45), (k * 1.15, -k * 0.35), (k * 1.10, -k * 1.0), (k * 0.2, -k * 1.0)], shade(r.skin, 0.85));
            pen.on(f, &[(k * 0.75, -k * 0.75), (k * 1.10, -k * 0.75), (k * 1.10, -k * 0.05)], Color::from_hex(0xe9dfc2));
        }
        match look.shape {
            Shape::Helm | Shape::Horned => {
                pen.on(f, &[(-k * 1.14, -k * 0.30), (-k * 1.12, k * 0.55), (-k * 0.55, k * 1.18), (k * 0.45, k * 1.18), (k * 1.08, k * 0.55), (k * 1.12, k * 0.28), (-k * 0.30, k * 0.28), (-k * 0.45, -k * 0.40)], look.main);
                pen.on(f, &[(-k * 1.14, -k * 0.30), (-k * 1.12, k * 0.55), (-k * 0.55, k * 1.18), (-k * 0.25, k * 0.50), (-k * 0.50, -k * 0.40)], dark);
                pen.on(f, &[(-k * 1.14, k * 0.24), (k * 1.16, k * 0.24), (k * 1.14, k * 0.48), (-k * 1.14, k * 0.48)], look.accent);
                if look.shape == Shape::Horned {
                    pen.on(f, &[(-k * 0.60, k * 0.75), (-k * 1.55, k * 1.25), (-k * 1.70, k * 2.15), (-k * 1.05, k * 1.45), (-k * 0.35, k * 1.12)], shade(look.accent, 0.75));
                    pen.on(f, &[(k * 0.30, k * 1.12), (k * 1.05, k * 1.35), (k * 1.65, k * 2.15), (k * 1.55, k * 1.15), (k * 0.70, k * 0.70)], look.accent);
                }
            }
            Shape::Hood => {
                pen.on(f, &[(-k * 1.25, -k * 1.10), (-k * 1.30, k * 0.40), (-k * 0.70, k * 1.25), (k * 0.20, k * 1.42), (k * 0.98, k * 0.75), (k * 0.35, k * 0.55), (-k * 0.15, -k * 0.20), (0.0, -k * 1.10)], look.main);
                pen.on(f, &[(-k * 1.25, -k * 1.10), (-k * 1.30, k * 0.40), (-k * 1.75, k * 0.95), (-k * 0.70, k * 1.25), (-k * 0.45, k * 0.20), (-k * 0.60, -k * 1.10)], look.accent);
            }
            Shape::Hat => {
                pen.on(f, &[(-k * 1.0, k * 0.45), (-k * 0.75, k * 1.7), (-k * 1.35, k * 3.0), (k * 0.35, k * 1.9), (k * 0.95, k * 0.45)], look.main);
                pen.on(f, &[(-k * 1.0, k * 0.45), (-k * 0.75, k * 1.7), (-k * 1.35, k * 3.0), (-k * 0.35, k * 1.8), (-k * 0.30, k * 0.45)], dark);
                pen.on(f, &[(-k * 1.75, k * 0.28), (k * 1.80, k * 0.40), (k * 1.80, k * 0.62), (-k * 1.75, k * 0.62)], look.main);
                pen.on(f, &[(-k * 1.02, k * 0.60), (k * 0.98, k * 0.60), (k * 0.90, k * 0.88), (-k * 0.98, k * 0.88)], look.accent);
            }
            _ => {}
        }
        // Long ears poke out of any helmet.
        if r.ears > 0.0 && !cowl || r.ears > 15.0 {
            pen.on(f, &[(-k * 0.10, -k * 0.32), (-k * 0.15 - r.ears * 0.85, k * 0.10 + r.ears * 0.30), (k * 0.05, k * 0.25)], r.skin);
        }
    }

    fn weapon(&self, pen: &Pen, j: &Joints, pose: &Pose) {
        let look = self.outfit.get(Slot::Main);
        let (f, z, m, a) = (j.weapon, look.size, look.main, look.accent);
        let on = |points: &[(f32, f32)], color| { let q: Vec<_> = points.iter().map(|p| (p.0 * z, p.1 * z)).collect(); pen.on(f, &q, color); };
        match look.shape {
            Shape::Sword => {
                on(&[(-1.6, -9.0), (1.6, -9.0), (1.6, 6.0), (-1.6, 6.0)], shade(a, 0.6));
                on(&[(-3.1, 8.0), (3.1, 8.0), (2.4, 50.0), (0.0, 57.0), (-2.4, 50.0)], m);
                on(&[(-3.1, 8.0), (-0.2, 8.0), (0.0, 57.0), (-2.4, 50.0)], shade(m, 0.72));
                on(&[(-8.0, 5.0), (8.0, 5.0), (8.0, 8.5), (-8.0, 8.5)], a);
                pen.dot(f.p(0.0, -10.0 * z), 2.6 * z, a);
            }
            Shape::Knife => {
                on(&[(-1.7, -6.0), (1.7, -6.0), (1.7, 5.0), (-1.7, 5.0)], a);
                on(&[(-2.8, 5.0), (2.8, 5.0), (2.2, 18.0), (-1.4, 27.0)], m);
                on(&[(-4.5, 4.0), (4.5, 4.0), (4.5, 6.5), (-4.5, 6.5)], shade(a, 1.4));
            }
            Shape::Hammer => {
                on(&[(-1.9, -16.0), (1.9, -16.0), (1.9, 44.0), (-1.9, 44.0)], a);
                on(&[(-13.0, 36.0), (13.0, 36.0), (13.0, 54.0), (-13.0, 54.0)], m);
                on(&[(-13.0, 36.0), (-4.0, 36.0), (-4.0, 54.0), (-13.0, 54.0)], shade(m, 0.65));
                on(&[(8.5, 34.5), (14.5, 34.5), (14.5, 55.5), (8.5, 55.5)], shade(m, 1.3));
            }
            Shape::Club => {
                on(&[(-2.0, -14.0), (2.0, -14.0), (7.0, 30.0), (6.0, 52.0), (-5.0, 53.0), (-6.5, 30.0)], m);
                on(&[(-2.0, -14.0), (0.0, -14.0), (-1.5, 53.0), (-5.0, 53.0), (-6.5, 30.0)], shade(m, 0.65));
                for (x, y) in [(6.5, 34.0), (6.5, 45.0), (-6.0, 40.0)] { let s = f32::signum(x); on(&[(x, y - 2.0), (x, y + 2.0), (x + s * 7.0, y + 1.0)], a); }
            }
            Shape::Axe => {
                on(&[(-1.8, -12.0), (1.8, -12.0), (1.8, 46.0), (-1.8, 46.0)], Color::from_hex(0x6a4529));
                on(&[(0.0, 28.0), (12.0, 22.0), (17.0, 34.0), (13.0, 47.0), (0.0, 42.0)], m);
                on(&[(11.0, 23.0), (12.0, 22.0), (17.0, 34.0), (13.0, 47.0), (11.5, 45.0), (14.0, 34.0)], shade(m, 1.25));
                on(&[(-3.0, 28.0), (3.0, 28.0), (3.0, 42.0), (-3.0, 42.0)], a);
            }
            Shape::Staff => {
                on(&[(-1.9, -38.0), (1.9, -38.0), (1.9, 44.0), (-1.9, 44.0)], m);
                on(&[(-6.0, 41.0), (0.0, 37.0), (6.0, 41.0), (3.0, 47.0), (-3.0, 47.0)], shade(m, 1.4));
                let orb = f.p(0.0, 50.0 * z);
                if pen.only.is_none() { for i in 1..=8 { pen.dot(orb, 4.0 + i as f32 * 3.6 * (0.45 + pose.glow), Color { a: 0.07 * (0.6 + pose.glow), ..a }); } }
                pen.dot(orb, 6.0 * z, a);
                pen.dot(orb, (2.0 + 2.5 * pose.glow) * z, Color::from_hex(0xffffff));
            }
            Shape::Bow => {
                let curve = |i: i32| { let q = i as f32 / 8.0; f.p((9.0 * (1.0 - q * q) - 9.0 - 3.0 * pose.draw * q * q) * z, q * 33.0 * z) };
                let nock = if pose.draw > 0.02 { f.p(-9.0 * z, 0.0).lerp(j.main_hand, pose.draw) } else { f.p(-9.5 * z, 0.0) };
                let string = Color { a: 0.9, ..a };
                pen.line(curve(8), nock, 0.9, string); pen.line(nock, curve(-8), 0.9, string);
                for i in -8..8 { pen.line(curve(i), curve(i + 1), 3.6 * z, if i < 0 { shade(m, 0.75) } else { m }); pen.dot(curve(i), 1.8 * z, m); }
                if pose.draw > 0.05 {
                    let way = (f.at - nock).normalize_or_zero();
                    let tip = nock + way * 42.0;
                    pen.line(nock, tip, 1.5, Color::from_hex(0xd8c39a));
                    pen.shape(&[tip + way * 6.0, tip + way.perp() * 2.8, tip - way.perp() * 2.8], Color::from_hex(0xdfe5f0));
                }
            }
            _ => {}
        }
    }
}

fn draw_shield(pen: &Pen, hand: Vec2, look: &Look) {
    let r = 15.0 * look.size;
    pen.dot(hand, r, shade(look.accent, 0.9));
    pen.dot(hand, r * 0.84, look.main);
    if pen.only.is_none() { pen.dot(hand + vec2(-r * 0.12, -r * 0.12), r * 0.66, shade(look.main, 0.78)); }
    pen.dot(hand, r * 0.30, look.accent);
}
