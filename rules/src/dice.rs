use std::fmt;
use std::str::FromStr;

/// Seeded random numbers (mulberry32). The seed lives in the fight, so any fight can be replayed exactly.
#[derive(Clone, Debug)]
pub struct Rng(pub u32);

impl Rng {
    /// 0 <= x < 1
    pub fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
    fn below(&mut self, n: usize) -> usize { (self.unit() * n as f64) as usize }
    pub fn d20(&mut self) -> i32 { 1 + self.below(20) as i32 }
    /// Panics on an empty list.
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T { &items[self.below(items.len())] }
}

/// Natural 1 always fails, natural 20 always succeeds.
pub fn succeeds(roll: i32, bonus: i32, difficulty: i32) -> bool {
    roll != 1 && (roll == 20 || roll + bonus >= difficulty)
}

/// Chance of success, from 0.05 to 0.95.
pub fn chance(bonus: i32, difficulty: i32) -> f64 { f64::from((21 - (difficulty - bonus)).clamp(1, 19)) / 20.0 }

/// Damage dice, such as 2d6+3.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Deserialize)]
#[serde(try_from = "String")]
pub struct Dice { pub count: i32, pub sides: i32, pub plus: i32 }

impl Dice {
    pub fn lowest(self) -> i32 { (self.count + self.plus).max(0) }
    pub fn highest(self) -> i32 { (self.count * self.sides + self.plus).max(0) }
    pub fn average(self) -> f64 { (f64::from(self.count * (self.sides + 1)) / 2.0 + f64::from(self.plus)).max(0.0) }
    pub fn times(self, n: i32) -> Dice { Dice { count: self.count * n, ..self } }
    pub fn add(self, plus: i32) -> Dice { Dice { plus: self.plus + plus, ..self } }
    pub fn roll(self, rng: &mut Rng) -> i32 {
        (0..self.count).fold(self.plus, |sum, _| sum + 1 + rng.below(self.sides as usize) as i32).max(0)
    }
}

impl fmt::Display for Dice {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}d{}", self.count, self.sides)?;
        if self.plus != 0 { write!(f, "{:+}", self.plus)?; }
        Ok(())
    }
}

impl FromStr for Dice {
    type Err = String;
    fn from_str(text: &str) -> Result<Dice, String> {
        let parse = || {
            let (count, rest) = text.split_once('d')?;
            let at = rest.find(['+', '-']).unwrap_or(rest.len());
            let number = |s: &str| if s.bytes().all(|b| b.is_ascii_digit()) { s.parse::<i32>().ok() } else { None };
            let plus = if at == rest.len() { 0 } else { number(&rest[at + 1..])? * if rest.as_bytes()[at] == b'-' { -1 } else { 1 } };
            let dice = Dice { count: number(count)?, sides: number(&rest[..at])?, plus };
            (dice.count >= 1 && dice.sides >= 2).then_some(dice)
        };
        parse().ok_or_else(|| format!("\"{text}\" is not dice. Write it like 1d8 or 2d6+3"))
    }
}

impl TryFrom<String> for Dice {
    type Error = String;
    fn try_from(text: String) -> Result<Dice, String> { text.parse() }
}
