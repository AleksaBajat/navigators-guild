//! Sounds from `client/assets/sounds`. No files, no sound: the game works either way.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Everything that can be heard. The files for each are in sounds.json.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Noise { Blade, Blunt, Arrow, Spell, Frost, Wind, Block, Big, Parry, Dodge, React, Cancel, Charge, Shield, Heal, Step, Fall, Turn, Card, Win, Lose }

#[derive(Deserialize)]
struct Choice { files: Vec<String>, volume: f32 }
type Choices = BTreeMap<Noise, Choice>;

fn choices() -> Choices { serde_json::from_str(include_str!("../assets/sounds.json")).expect("sounds.json") }

fn ogg_files(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() { ogg_files(&path, found); } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("ogg")) { found.push(path); }
    }
}

/// Every file whose name starts with one of the chosen names.
fn matching<'a>(choice: &Choice, files: &'a [PathBuf]) -> Vec<&'a PathBuf> {
    files.iter().filter(|p| p.file_stem().and_then(|s| s.to_str()).is_some_and(|s| choice.files.iter().any(|c| s.starts_with(c.as_str())))).collect()
}

#[cfg(feature = "sound")]
pub use on::Sounds;
#[cfg(feature = "sound")]
mod on {
    use super::*;
    use macroquad::audio::{load_sound, play_sound, PlaySoundParams, Sound};
    use macroquad::rand::gen_range;

    pub struct Sounds { clips: BTreeMap<Noise, (Vec<Sound>, f32)>, pub muted: bool }
    impl Sounds {
        pub async fn load(folder: &str) -> Sounds {
            let mut files = vec![];
            ogg_files(Path::new(folder), &mut files);
            files.sort();
            let mut clips = BTreeMap::new();
            if files.is_empty() { println!("No sounds yet. {folder}/README.md says where to get them"); return Sounds { clips, muted: false }; }
            let (mut count, mut missing) = (0, vec![]);
            for (noise, choice) in choices() {
                let mut sounds = vec![];
                for path in matching(&choice, &files) {
                    match load_sound(&path.to_string_lossy()).await { Ok(s) => sounds.push(s), Err(e) => println!("Cannot play {}: {e}", path.display()) }
                }
                count += sounds.len();
                if sounds.is_empty() { missing.push(format!("{noise:?} ({})", choice.files.join(", "))); }
                clips.insert(noise, (sounds, choice.volume));
            }
            println!("{count} sounds loaded");
            if !missing.is_empty() { println!("No file for: {}", missing.join("; ")); }
            Sounds { clips, muted: false }
        }
        /// `loud` is 1 for the normal volume.
        pub fn play(&self, noise: Noise, loud: f32) {
            if self.muted { return; }
            if let Some((sounds, volume)) = self.clips.get(&noise).filter(|c| !c.0.is_empty()) { play_sound(&sounds[gen_range(0, sounds.len())], PlaySoundParams { looped: false, volume: *volume * loud }); }
        }
    }
}

/// For computers without audio libraries: `--no-default-features`.
#[cfg(not(feature = "sound"))]
pub struct Sounds { pub muted: bool }
#[cfg(not(feature = "sound"))]
impl Sounds {
    pub async fn load(folder: &str) -> Sounds {
        let mut files = vec![];
        ogg_files(Path::new(folder), &mut files);
        println!("Built without sound. {} files fit", choices().values().map(|c| matching(c, &files).len() + usize::from(c.volume < 0.0)).sum::<usize>());
        Sounds { muted: true }
    }
    pub fn play(&self, _: Noise, _: f32) {}
}

#[test]
fn every_noise_has_files_to_look_for() {
    use Noise::*;
    let all = choices();
    for n in [Blade, Blunt, Arrow, Spell, Frost, Wind, Block, Big, Parry, Dodge, React, Cancel, Charge, Shield, Heal, Step, Fall, Turn, Card, Win, Lose] { assert!(all.get(&n).is_some_and(|c| !c.files.is_empty()), "{n:?}"); }
    let files = ["a/blade_0.ogg", "a/blade_1.ogg", "b/blunt_0.ogg"].map(PathBuf::from);
    assert_eq!((matching(&all[&Blade], &files).len(), matching(&all[&Blunt], &files).len()), (2, 1));
}
