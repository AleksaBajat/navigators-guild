//! The box that explains what the mouse is over.

use crate::stage::{Stage, W};
use macroquad::prelude::*;

pub struct Line { pub picture: &'static str, pub color: Color, pub title: String, pub text: String }

const WIDE: f32 = 330.0;
const TITLE: f32 = 16.0;
const TEXT: f32 = 14.5;

/// Breaks text into rows that fit.
fn rows(stage: &Stage, text: &str) -> Vec<String> {
    let mut rows = vec![String::new()];
    for word in text.split_whitespace() {
        let row = rows.last_mut().expect("one row");
        let longer = if row.is_empty() { word.to_string() } else { format!("{row} {word}") };
        if stage.width(&longer, TEXT) <= WIDE - 54.0 { *row = longer; } else { rows.push(word.into()); }
    }
    rows.retain(|r| !r.is_empty());
    rows
}

/// Draws the box above `bottom`, moved so that it stays on the screen.
pub fn draw(stage: &Stage, x: f32, bottom: f32, name: &str, right: &str, share: Option<f32>, lines: &[Line]) {
    let lines: Vec<(&Line, Vec<String>)> = lines.iter().map(|l| (l, rows(stage, &l.text))).collect();
    let tall = 42.0 + lines.iter().map(|(_, r)| 28.0 + r.len() as f32 * 18.0).sum::<f32>();
    let r = Rect::new((x - WIDE / 2.0).clamp(8.0, W - WIDE - 8.0), (bottom - tall).max(54.0), WIDE, tall);
    draw_rectangle(r.x - 2.0, r.y - 2.0, r.w + 4.0, r.h + 4.0, Color::from_hex(0x8a6f45));
    draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.075, 0.06, 0.085, 0.98));
    stage.text_from(name, vec2(r.x + 13.0, r.y + 18.0), 20.0, Color::from_hex(0xf3c766));
    stage.text_from(right, vec2(r.x + r.w - 13.0 - stage.width(right, 17.0), r.y + 18.0), 17.0, Color::from_hex(0xf1e7d3));
    draw_rectangle(r.x, r.y + 35.0, r.w, 3.0, Color::from_hex(0x3a3034));
    if let Some(s) = share { draw_rectangle(r.x, r.y + 35.0, r.w * s, 3.0, health(s)); }
    let mut y = r.y + 42.0;
    for (line, rows) in lines {
        let c = vec2(r.x + 21.0, y + 14.0);
        match line.picture { "?" => stage.text("?", c, 19.0, line.color), "spell" => draw_poly(c.x, c.y, 4, 8.0, 0.0, line.color), p => crate::icons::icon(p, c, 8.0, line.color) }
        stage.text_from(&line.title, vec2(r.x + 41.0, y + 13.0), TITLE, line.color);
        for row in &rows { y += 18.0; stage.text_from(row, vec2(r.x + 41.0, y + 14.0), TEXT, Color::from_hex(0xd8cdbb)); }
        y += 28.0;
    }
}

pub fn health(share: f32) -> Color { Color::from_hex(if share > 0.5 { 0x61c76b } else if share > 0.25 { 0xe5b13f } else { 0xea5c43 }) }
