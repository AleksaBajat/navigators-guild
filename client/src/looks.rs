//! How items look. Pure data from content/, separate from what items do,
//! so a cosmetic skin is just another look on the same item.

use macroquad::prelude::Color;
use serde::Deserialize;

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Slot { Main, Off, Head, Body, Back }

impl Slot {
    pub const ALL: [Slot; 5] = [Slot::Main, Slot::Off, Slot::Head, Slot::Body, Slot::Back];
    pub fn label(self) -> &'static str {
        match self { Slot::Main => "Main hand", Slot::Off => "Off hand", Slot::Head => "Head", Slot::Body => "Body", Slot::Back => "Cloak" }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Shape { None, Sword, Knife, Club, Hammer, Bow, Axe, Staff, Shield, Helm, Horned, Hood, Hat, Tunic, Plate, Robe, Cloak }

/// How a weapon is held. The grip decides the pose and the attack animation, for every race.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Grip { OneHand, Stab, TwoHand, Bow, Staff }

#[derive(Clone, Deserialize)]
pub struct Look {
    pub id: String,
    pub name: String,
    pub slot: Slot,
    pub shape: Shape,
    #[serde(deserialize_with = "hex")] pub main: Color,
    #[serde(deserialize_with = "hex")] pub accent: Color,
    pub size: f32,
    /// False for things only monsters wear.
    #[serde(default = "yes")] pub wardrobe: bool,
}
fn yes() -> bool { true }

/// Who a hero or monster is on screen.
#[derive(Clone, Deserialize)]
pub struct Figure { pub id: String, pub race: String, pub scale: f32, pub looks: [String; 5], #[serde(default, deserialize_with = "maybe_hex")] pub skin: Option<Color> }

impl Look {
    pub fn grip(&self) -> Grip {
        match self.shape {
            Shape::Knife => Grip::Stab,
            Shape::Hammer | Shape::Club => Grip::TwoHand,
            Shape::Bow => Grip::Bow,
            Shape::Staff => Grip::Staff,
            _ => Grip::OneHand,
        }
    }
}

fn hex<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Color, D::Error> {
    let text = String::deserialize(d)?;
    u32::from_str_radix(&text, 16).map(Color::from_hex).map_err(serde::de::Error::custom)
}

fn maybe_hex<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Color>, D::Error> { hex(d).map(Some) }

pub fn figures() -> Vec<Figure> {
    serde_json::from_str(include_str!("../../content/fantasy/figures.json")).expect("figures.json has a mistake")
}

pub fn load() -> Vec<Look> {
    serde_json::from_str(include_str!("../../content/fantasy/looks.json")).expect("looks.json has a mistake")
}
