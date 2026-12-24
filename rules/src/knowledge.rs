use crate::content::{Content, DamageType, Reaction};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// What each character has learned: character, monster, type, reaction. Saved forever.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Knowledge(BTreeMap<String, BTreeMap<String, BTreeMap<DamageType, Reaction>>>);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Belief { Known(Reaction), /** From a relative in the same family. Can be wrong. */ Probably(Reaction), Unknown }

impl Knowledge {
    pub fn get(&self, hero: &str, monster: &str, t: DamageType) -> Option<Reaction> { self.0.get(hero)?.get(monster)?.get(&t).copied() }

    pub fn learn(&mut self, hero: &str, monster: &str, t: DamageType, reaction: Reaction) {
        self.0.entry(hero.into()).or_default().entry(monster.into()).or_default().insert(t, reaction);
    }

    /// What these heroes together believe. Pass one hero for a private screen, the whole party for solo.
    pub fn belief(&self, heroes: &[&str], content: &Content, monster: &str, t: DamageType) -> Belief {
        if let Some(r) = heroes.iter().find_map(|h| self.get(h, monster, t)) { return Belief::Known(r); }
        let family = &content.monster(monster).family;
        let seen: BTreeSet<Reaction> = content.monsters.iter()
            .filter(|m| m.id != monster && m.family == *family)
            .flat_map(|m| heroes.iter().filter_map(|h| self.get(h, &m.id, t)))
            .collect();
        // Relatives that disagree tell us nothing.
        match seen.into_iter().collect::<Vec<_>>()[..] { [r] => Belief::Probably(r), _ => Belief::Unknown }
    }
}
