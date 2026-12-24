//! Try any item on any hero and watch it being used.

use crate::looks::{Look, Slot};
use crate::pose::Action;
use crate::rig::{Character, FINE};
use crate::stage::{base, Stage};
use crate::ui::*;
use macroquad::prelude::*;

pub struct Wardrobe { pub looks: Vec<Look>, pub people: Vec<(String, Character)>, chosen: usize }

impl Wardrobe {
    pub fn new(looks: Vec<Look>, people: Vec<(String, Character)>) -> Wardrobe { Wardrobe { looks, people, chosen: 3 } }

    /// Puts the next (or previous) look of this slot on the chosen character.
    fn step(&mut self, slot: Slot, by: isize) {
        let options: Vec<&Look> = self.looks.iter().filter(|l| l.slot == slot && l.wardrobe).collect();
        let outfit = &mut self.people[self.chosen].1.outfit;
        let now = options.iter().position(|l| l.id == outfit.get(slot).id).unwrap_or(0) as isize;
        outfit.set(options[(now + by).rem_euclid(options.len() as isize) as usize]);
    }

    fn everyone_wears_this(&mut self) {
        let outfit = self.people[self.chosen].1.outfit.clone();
        for p in &mut self.people { p.1.outfit = outfit.clone(); }
    }

    /// True when the player is done.
    pub fn frame(&mut self, stage: &Stage, clock: f32, input: &Input) -> bool {
        let (mouse, clicked) = (input.mouse, input.clicked);
        for p in &mut self.people { p.1.update(clock); }

        // The chosen one, large, and everyone else in a row
        let me = &self.people[self.chosen].1;
        base(vec2(520.0, 610.0), 2.5, Color::from_hex(0x75593f));
        me.draw(vec2(520.0, 610.0), 3.1, 1.0, clock, RIM, FINE);
        for i in 0..self.people.len() {
            let at = vec2(865.0 + i as f32 * 112.0, 610.0);
            let area = Rect::new(at.x - 54.0, 430.0, 108.0, 230.0);
            base(at, 1.0, if i == self.chosen { AMBER } else { Color::from_hex(0x65503d) });
            self.people[i].1.draw(at, 1.25, 1.0, clock, RIM, FINE);
            stage.text(&self.people[i].1.race.name, at + vec2(0.0, 42.0), 19.0, if i == self.chosen { AMBER } else { PAPER });
            if clicked && area.contains(mouse) { self.chosen = i; }
        }

        for (i, slot) in Slot::ALL.into_iter().enumerate() {
            let row = Rect::new(36.0, 120.0 + i as f32 * 78.0, 270.0, 64.0);
            panel(row, row.contains(mouse));
            stage.text(slot.label(), vec2(row.x + row.w / 2.0, row.y + 18.0), 14.0, Color::new(0.75, 0.70, 0.66, 1.0));
            stage.text(&self.people[self.chosen].1.outfit.get(slot).name, vec2(row.x + row.w / 2.0, row.y + 42.0), 20.0, PAPER);
            for (by, x) in [(-1, row.x + 18.0), (1, row.x + row.w - 18.0)] {
                let (d, y) = (by as f32 * 7.0, row.y + 38.0);
                draw_triangle(vec2(x + d, y), vec2(x - d, y - 9.0), vec2(x - d, y + 9.0), AMBER);
            }
            if clicked && row.contains(mouse) { self.step(slot, if mouse.x < row.x + row.w / 2.0 { -1 } else { 1 }); }
        }

        for (i, name) in ["Attack", "Guard", "Get hit", "Everyone wears this"].into_iter().enumerate() {
            let w = if i == 3 { 220.0 } else { 118.0 };
            let button = Rect::new(780.0 + i as f32 * 128.0 - if i == 3 { 384.0 } else { 0.0 }, if i == 3 { 186.0 } else { 120.0 }, w, 50.0);
            panel(button, button.contains(mouse));
            stage.text(name, button.center(), 20.0, PAPER);
            if !(clicked && button.contains(mouse)) { continue; }
            let me = &mut self.people[self.chosen].1;
            match i {
                0 => me.play(Action::Attack, clock),
                1 => me.play(if me.action == Action::Guard { Action::Idle } else { Action::Guard }, clock),
                2 => me.play(Action::Hurt, clock),
                _ => self.everyone_wears_this(),
            }
        }
        button(stage, Rect::new(1040.0, 186.0, 124.0, 50.0), "Done", input) || input.back
    }
}
