//! Character progression, 3 MVP 0.1 Disciplines (Warrior, Stormbringer, Warlord),
//! dual-discipline class titles, equipment slots, and inventory for EYDORA.

use eydora_content::items::{find_item, ItemDef, ItemSlot};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Discipline {
    Warrior,
    Stormbringer,
    Warlord,
}

impl Discipline {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Warrior => "Warrior",
            Self::Stormbringer => "Stormbringer",
            Self::Warlord => "Warlord",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeroCharacter {
    pub level: u32,
    pub xp: u32,
    pub skill_points: u32,
    pub warrior_rank: u32,
    pub stormbringer_rank: u32,
    pub warlord_rank: u32,
    pub equipped_weapon: Option<ItemDef>,
    pub equipped_armor: Option<ItemDef>,
    pub equipped_shield: Option<ItemDef>,
    pub inventory: Vec<ItemDef>,
}

impl HeroCharacter {
    pub fn new() -> Self {
        Self {
            level: 1,
            xp: 0,
            skill_points: 1, // 1 starting skill point so player can immediately pick a discipline!
            warrior_rank: 0,
            stormbringer_rank: 0,
            warlord_rank: 0,
            equipped_weapon: find_item(2), // Solis Iron Blade
            equipped_armor: find_item(10), // Traveler Leather Vest
            equipped_shield: find_item(20), // Wooden Buckler
            inventory: vec![find_item(30).unwrap()], // 1 Herbal Healing Salve
        }
    }

    pub fn xp_for_next_level(&self) -> u32 {
        100 + (self.level - 1) * 75
    }

    /// Grants XP and returns how many levels were gained.
    pub fn grant_xp(&mut self, amount: u32) -> u32 {
        self.xp += amount;
        let mut gained = 0;
        while self.xp >= self.xp_for_next_level() {
            self.xp -= self.xp_for_next_level();
            self.level += 1;
            self.skill_points += 1;
            gained += 1;
        }
        gained
    }

    pub fn train_discipline(&mut self, disc: Discipline) -> bool {
        if self.skill_points == 0 {
            return false;
        }
        self.skill_points -= 1;
        match disc {
            Discipline::Warrior => self.warrior_rank += 1,
            Discipline::Stormbringer => self.stormbringer_rank += 1,
            Discipline::Warlord => self.warlord_rank += 1,
        }
        true
    }

    /// Dual-discipline class title from 04_GAMEPLAY_SYSTEMS/CHARACTER.md!
    pub fn class_title(&self) -> &'static str {
        let w = self.warrior_rank > 0;
        let s = self.stormbringer_rank > 0;
        let l = self.warlord_rank > 0;
        match (w, s, l) {
            (true, true, true) => "Archon of Eydora",
            (true, true, false) => "Storm Knight",
            (true, false, true) => "Battle Captain",
            (false, true, true) => "Tempest Marshal",
            (true, false, false) => "Warrior",
            (false, true, false) => "Stormbringer",
            (false, false, true) => "Warlord",
            (false, false, false) => "Exile Wanderer",
        }
    }

    pub fn total_max_hp(&self) -> f32 {
        let gear_hp = self.equipped_items().map(|i| i.max_hp_bonus).sum::<i32>() as f32;
        125.0 + (self.level.saturating_sub(1) as f32) * 10.0 + (self.warrior_rank as f32) * 18.0 + gear_hp
    }

    pub fn total_sword_damage_bonus(&self) -> f32 {
        let gear_dmg = self.equipped_items().map(|i| i.damage_bonus).sum::<i32>() as f32;
        gear_dmg + (self.warrior_rank as f32) * 4.0
    }

    pub fn total_pulse_damage_bonus(&self) -> f32 {
        let gear_en = self.equipped_items().map(|i| i.energy_bonus).sum::<i32>() as f32;
        (self.stormbringer_rank as f32) * 8.0 + gear_en * 0.5
    }

    pub fn total_pulse_cooldown_reduction(&self) -> f32 {
        ((self.stormbringer_rank as f32) * 0.35).min(1.8)
    }

    pub fn army_damage_mult(&self) -> f32 {
        1.0 + (self.warlord_rank as f32) * 0.08
    }

    pub fn army_speed_mult(&self) -> f32 {
        1.0 + (self.warlord_rank as f32) * 0.05
    }

    pub fn max_army_size(&self) -> usize {
        16 + (self.warlord_rank as usize) * 4
    }

    pub fn add_item(&mut self, item: ItemDef) {
        self.inventory.push(item);
    }

    /// Auto-equips any higher power_score weapon/armor/shield from inventory, returning count swapped.
    pub fn equip_best_gear(&mut self) -> usize {
        let mut swapped = 0;
        let mut idx = 0;
        while idx < self.inventory.len() {
            let slot = self.inventory[idx].slot;
            let cand_score = self.inventory[idx].power_score();
            let current_slot = match slot {
                ItemSlot::Weapon => Some(&mut self.equipped_weapon),
                ItemSlot::Armor => Some(&mut self.equipped_armor),
                ItemSlot::Shield => Some(&mut self.equipped_shield),
                ItemSlot::Consumable => None,
            };

            if let Some(slot_ref) = current_slot {
                let cur_score = slot_ref.as_ref().map_or(-1, ItemDef::power_score);
                if cand_score > cur_score {
                    let new_item = self.inventory.remove(idx);
                    if let Some(old) = slot_ref.replace(new_item) {
                        self.inventory.push(old);
                    }
                    swapped += 1;
                    continue;
                }
            }
            idx += 1;
        }
        swapped
    }

    /// Consumes the first healing item from inventory and returns HP restored.
    pub fn consume_healing_item(&mut self) -> Option<(String, f32)> {
        let pos = self
            .inventory
            .iter()
            .position(|i| i.slot == ItemSlot::Consumable && i.heal_amount > 0)?;
        let item = self.inventory.remove(pos);
        Some((item.name, item.heal_amount as f32))
    }

    pub fn equip_inventory_index(&mut self, idx: usize) -> Option<String> {
        if idx >= self.inventory.len() {
            return None;
        }
        let slot = self.inventory[idx].slot;
        let target = match slot {
            ItemSlot::Weapon => &mut self.equipped_weapon,
            ItemSlot::Armor => &mut self.equipped_armor,
            ItemSlot::Shield => &mut self.equipped_shield,
            ItemSlot::Consumable => return None,
        };
        let new_item = self.inventory.remove(idx);
        let name = new_item.name.clone();
        if let Some(old) = target.replace(new_item) {
            self.inventory.push(old);
        }
        Some(name)
    }

    pub fn unequip_slot(&mut self, slot: ItemSlot) -> Option<String> {
        let target = match slot {
            ItemSlot::Weapon => &mut self.equipped_weapon,
            ItemSlot::Armor => &mut self.equipped_armor,
            ItemSlot::Shield => &mut self.equipped_shield,
            ItemSlot::Consumable => return None,
        };
        let old = target.take()?;
        let name = old.name.clone();
        self.inventory.push(old);
        Some(name)
    }

    pub fn use_inventory_index(&mut self, idx: usize) -> Option<(String, f32)> {
        if idx >= self.inventory.len() {
            return None;
        }
        if self.inventory[idx].slot != ItemSlot::Consumable || self.inventory[idx].heal_amount <= 0 {
            return None;
        }
        let item = self.inventory.remove(idx);
        Some((item.name, item.heal_amount as f32))
    }

    pub fn drop_inventory_index(&mut self, idx: usize) -> Option<ItemDef> {
        if idx >= self.inventory.len() {
            return None;
        }
        Some(self.inventory.remove(idx))
    }

    fn equipped_items(&self) -> impl Iterator<Item = &ItemDef> {
        self.equipped_weapon
            .iter()
            .chain(self.equipped_armor.iter())
            .chain(self.equipped_shield.iter())
    }
}

impl Default for HeroCharacter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dual_disciplines_unlock_combined_class_title_and_bonuses() {
        let mut ch = HeroCharacter::new();
        assert_eq!(ch.class_title(), "Exile Wanderer");
        assert!(ch.train_discipline(Discipline::Warrior));
        assert_eq!(ch.class_title(), "Warrior");

        let gained = ch.grant_xp(120);
        assert_eq!(gained, 1);
        assert_eq!(ch.level, 2);
        assert!(ch.train_discipline(Discipline::Stormbringer));
        assert_eq!(ch.class_title(), "Storm Knight");
    }

    #[test]
    fn equip_best_gear_upgrades_weapon_and_preserves_old_in_inventory() {
        let mut ch = HeroCharacter::new();
        let before_dmg = ch.total_sword_damage_bonus();
        ch.add_item(find_item(6).unwrap()); // Sunforged Longsword
        let swapped = ch.equip_best_gear();
        assert_eq!(swapped, 1);
        assert!(ch.total_sword_damage_bonus() > before_dmg);
        assert!(ch.inventory.iter().any(|i| i.id == 2)); // old sword returned to bag
    }
}
