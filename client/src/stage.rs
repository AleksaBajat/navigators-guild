//! The backdrop and the final look: a forest at night, glow, and darker corners.
//! Everything is drawn at 1280x720 and scaled to fit any window.

use macroquad::prelude::*;

pub const W: f32 = 1280.0;
pub const H: f32 = 720.0;

const VERTEX: &str = "#version 100
attribute vec3 position; attribute vec2 texcoord; attribute vec4 color0;
varying vec2 uv; uniform mat4 Model; uniform mat4 Projection;
void main() { gl_Position = Projection * Model * vec4(position, 1.0); uv = texcoord; }";

const FOREST: &str = "#version 100
precision highp float; varying vec2 uv; uniform float t;
float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5); }
float noise(vec2 p) { vec2 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y); }
float cloud(vec2 p) { float a = 0.5, s = 0.0; for (int i = 0; i < 5; i++) { s += a * noise(p); p = p * 2.03 + 7.0; a *= 0.5; } return s; }
float trees(float x, float size, float seed) { float r = hash(vec2(floor(x * size), seed)); return (0.10 + 0.16 * r) * max(0.0, 1.0 - abs(fract(x * size) - 0.5) * (2.4 + r)); }
void main() {
  vec2 p = vec2(uv.x * 1.777, uv.y);
  vec3 c = mix(vec3(0.035, 0.05, 0.13), vec3(0.20, 0.20, 0.36), pow(uv.y * 1.45, 1.5));
  float d = distance(p, vec2(1.60, 0.24));
  c += vec3(0.55, 0.62, 0.85) * 0.055 / (d + 0.05);
  c = mix(c, vec3(0.95, 0.95, 0.88) * (0.82 + 0.18 * cloud(p * 14.0)), smoothstep(0.066, 0.062, d));
  c += step(0.9975, hash(floor(p * 330.0))) * step(0.12, d) * 0.6 * step(uv.y, 0.42);
  for (int i = 0; i < 4; i++) { float k = float(i);
    float top = 0.50 + 0.055 * k + 0.03 * noise(vec2(p.x * 2.0 + k * 9.0, k)) - trees(p.x + k * 0.37, 7.0 - k * 1.1, k + 3.0);
    if (uv.y > top) c = mix(vec3(0.17, 0.19, 0.33), vec3(0.03, 0.04, 0.085), k / 3.0);
    c = mix(c, vec3(0.24, 0.27, 0.42), (1.0 - k / 4.0) * 0.55 * cloud(p * vec2(3.0, 9.0) + vec2(t * 0.05 + k, k)) * smoothstep(top, top + 0.13, uv.y) * step(top, uv.y)); }
  if (uv.y > 0.70) { float z = (uv.y - 0.70) / 0.30, row = z * 7.0 + z * z * 3.0, col = (p.x - 0.89) / (0.6 + z) * 7.0 + hash(vec2(floor(row), 1.0)) * 4.0;
    vec3 wood = mix(vec3(0.16, 0.105, 0.085), vec3(0.24, 0.16, 0.12), hash(vec2(floor(col), floor(row)))) * (0.75 + 0.45 * cloud(vec2(col * 3.0, z * 40.0)));
    wood *= smoothstep(0.0, 0.06, fract(row)) * 0.6 + 0.4; wood *= smoothstep(0.0, 0.03, fract(col)) * 0.5 + 0.5;
    c = wood * (0.65 + 0.35 * z) + vec3(0.05, 0.07, 0.13) * (1.0 - z); }
  gl_FragColor = vec4(c, 1.0);
}";

const FINISH: &str = "#version 100
precision highp float; varying vec2 uv; uniform sampler2D Texture;
float hash(vec2 p) { return fract(sin(dot(p, vec2(12.9, 78.2))) * 43758.5); }
void main() {
  vec3 c = texture2D(Texture, uv).rgb, glow = vec3(0.0);
  for (int i = 0; i < 40; i++) { float a = float(i) * 2.399, r = sqrt(float(i) + 0.5) * 0.0060; glow += max(texture2D(Texture, uv + vec2(cos(a) * r, sin(a) * r * 1.777)).rgb - 0.55, 0.0); }
  c += glow / 40.0; vec2 q = uv - 0.5; c *= 1.0 - dot(q, q) * 0.5;
  gl_FragColor = vec4(c + (hash(uv * 900.0) - 0.5) * 0.02, 1.0);
}";

/// The only sizes letters are ever made in. macroquad keeps every size it has drawn, forever: with growing and shrinking
/// numbers that filled gigabytes and then crashed. Everything else is stretched from these.
const LETTERS: [u16; 6] = [28, 36, 48, 72, 112, 168];

/// Which of them to use for a text size, and how much to stretch it. Letters are made about twice as large as they are
/// shown, which keeps them sharp in big windows.
fn letters(size: f32) -> (u16, f32) {
    let px = LETTERS.into_iter().find(|px| f32::from(*px) >= size * 1.9).unwrap_or(LETTERS[LETTERS.len() - 1]);
    (px, size / f32::from(px))
}

pub struct Stage { canvas: RenderTarget, forest: Material, finish: Material, white: Texture2D, pub font: Font }

impl Stage {
    pub fn new() -> Stage {
        let material = |fragment, uniforms| load_material(ShaderSource::Glsl { vertex: VERTEX, fragment }, MaterialParams { uniforms, ..Default::default() }).expect("shader");
        let canvas = render_target(W as u32 * 2, H as u32 * 2); // twice the size, so edges come out smooth
        canvas.texture.set_filter(FilterMode::Linear);
        let font = load_ttf_font_from_bytes(include_bytes!("../assets/Lora.ttf")).expect("font");
        // Draw every letter once now. A new size during a frame makes the text already in that frame vanish for a moment.
        let letters: Vec<char> = (' '..='~').collect();
        for px in LETTERS { font.populate_font_cache(&letters, (f32::from(px) * miniquad::window::dpi_scale()).ceil() as u16); }
        Stage {
            canvas,
            forest: material(FOREST, vec![UniformDesc::new("t", UniformType::Float1)]),
            finish: material(FINISH, vec![]),
            white: Texture2D::from_rgba8(1, 1, &[255; 4]),
            font,
        }
    }

    /// Where the picture sits in the window: left, top, scale.
    fn fit() -> (f32, f32, f32) {
        let s = (screen_width() / W).min(screen_height() / H);
        ((screen_width() - W * s) / 2.0, (screen_height() - H * s) / 2.0, s)
    }

    pub fn mouse(&self) -> Vec2 { let (x, y, s) = Stage::fit(); (Vec2::from(mouse_position()) - vec2(x, y)) / s }

    pub fn begin(&self, clock: f32) {
        set_camera(&Camera2D { zoom: vec2(2.0 / W, 2.0 / H), target: vec2(W / 2.0, H / 2.0), render_target: Some(self.canvas.clone()), ..Default::default() });
        self.forest.set_uniform("t", clock);
        gl_use_material(&self.forest);
        draw_texture_ex(&self.white, 0.0, 0.0, WHITE, DrawTextureParams { dest_size: Some(vec2(W, H)), ..Default::default() });
        gl_use_default_material();
    }

    /// `knock` moves the whole picture, for heavy hits.
    pub fn end(&self, knock: Vec2) {
        set_default_camera();
        clear_background(BLACK);
        let (x, y, s) = Stage::fit();
        gl_use_material(&self.finish);
        draw_texture_ex(&self.canvas.texture, x + knock.x * s, y + knock.y * s, WHITE, DrawTextureParams { dest_size: Some(vec2(W, H) * s), ..Default::default() });
        gl_use_default_material();
    }

pub fn width(&self, s: &str, size: f32) -> f32 { let (px, scale) = letters(size); measure_text(s, Some(&self.font), px, scale).width }
    /// Like `text`, but starts at `left`.
    pub fn text_from(&self, s: &str, left: Vec2, size: f32, color: Color) { self.text(s, left + vec2(self.width(s, size) / 2.0, 0.0), size, color); }

    pub fn text(&self, s: &str, center: Vec2, size: f32, color: Color) {
        let (px, scale) = letters(size);
        let w = measure_text(s, Some(&self.font), px, scale).width;
        for (off, c) in [(1.5, Color::new(0.0, 0.0, 0.0, 0.75)), (0.0, color)] {
            draw_text_ex(s, center.x - w / 2.0 + off, center.y + size * 0.32 + off, TextParams { font: Some(&self.font), font_size: px, font_scale: scale, color: c, ..Default::default() });
        }
    }
}

/// The wooden base every miniature stands on.
pub fn base(at: Vec2, scale: f32, ring: Color) {
    let ellipse = |x: f32, y: f32, w: f32, h: f32, color: Color| {
        let p = |i: i32| { let a = i as f32 / 48.0 * std::f32::consts::TAU; vec2(x + a.cos() * w, y + a.sin() * h) };
        for i in 0..48 { draw_triangle(vec2(x, y), p(i), p(i + 1), color); }
    };
    ellipse(at.x, at.y + 9.0 * scale, 58.0 * scale, 16.0 * scale, Color::new(0.0, 0.0, 0.0, 0.4));
    ellipse(at.x, at.y + 7.0 * scale, 46.0 * scale, 13.0 * scale, Color::from_hex(0x1a1516));
    ellipse(at.x, at.y, 46.0 * scale, 13.0 * scale, ring);
    ellipse(at.x, at.y, 43.0 * scale, 11.5 * scale, Color::from_hex(0x372c29));
}

#[test]
fn text_of_any_size_uses_only_a_few_letter_sizes() {
    let used: std::collections::BTreeSet<u16> = (1..4000).map(|i| letters(i as f32 * 0.05).0).collect();
    assert!(used.len() <= LETTERS.len());
    for size in [12.0, 33.3, 84.0, 200.0_f32] { let (px, scale) = letters(size); assert!((f32::from(px) * scale - size).abs() < 0.01); }
}
