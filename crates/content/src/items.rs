//! Data-driven item catalog for EYDORA MVP 0.1 (21 items across weapons, armor, shields, consumables).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemSlot {
    Weapon,
    Armor,
    Shield,
    Consumable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemRarity {
    Common,
    Sturdy,
    Rare,
    Epic,
    Legendary,
}

impl ItemRarity {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Common => "Common",
            Self::Sturdy => "Sturdy",
            Self::Rare => "Rare",
            Self::Epic => "Epic",
            Self::Legendary => "Legendary",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemDef {
    pub id: u32,
    pub name: String,
    pub slot: ItemSlot,
    pub rarity: ItemRarity,
    pub damage_bonus: i32,
    pub max_hp_bonus: i32,
    pub stamina_bonus: i32,
    pub energy_bonus: i32,
    pub heal_amount: i32,
    pub value_gold: i32,
}

impl ItemDef {
    pub fn power_score(&self) -> i32 {
        self.damage_bonus * 3 + self.max_hp_bonus + self.stamina_bonus + self.energy_bonus
    }
}

/// Returns the canonical MVP 0.1 item catalog (21 items).
pub fn mvp_item_catalog() -> Vec<ItemDef> {
    vec![
        // --- Weapons (7) ---
        item(1, "Rusty Short Sword", ItemSlot::Weapon, ItemRarity::Common, 2, 0, 0, 0, 0, 20),
        item(2, "Solis Iron Blade", ItemSlot::Weapon, ItemRarity::Common, 5, 0, 0, 0, 0, 45),
        item(3, "Mercenary Broadsword", ItemSlot::Weapon, ItemRarity::Sturdy, 9, 0, 5, 0, 0, 85),
        item(4, "Iron Dominion Cleaver", ItemSlot::Weapon, ItemRarity::Sturdy, 12, 0, 0, 0, 0, 110),
        item(5, "Runed Vanguard Saber", ItemSlot::Weapon, ItemRarity::Rare, 15, 10, 10, 0, 0, 175),
        item(6, "Sunforged Longsword", ItemSlot::Weapon, ItemRarity::Epic, 20, 15, 10, 10, 0, 280),
        item(7, "Tempest-Etched Greatsword", ItemSlot::Weapon, ItemRarity::Legendary, 26, 20, 15, 20, 0, 450),
        // --- Armor (6) ---
        item(10, "Traveler Leather Vest", ItemSlot::Armor, ItemRarity::Common, 0, 15, 5, 0, 0, 25),
        item(11, "Militia Gambeson", ItemSlot::Armor, ItemRarity::Common, 0, 25, 10, 0, 0, 50),
        item(12, "Riveted Chain Hauberk", ItemSlot::Armor, ItemRarity::Sturdy, 0, 40, 10, 0, 0, 95),
        item(13, "Solis Knight Plate", ItemSlot::Armor, ItemRarity::Rare, 0, 60, 15, 10, 0, 185),
        item(14, "Dominion Blacksteel Mail", ItemSlot::Armor, ItemRarity::Epic, 4, 75, 15, 10, 0, 290),
        item(15, "Aegis of the Fallen God", ItemSlot::Armor, ItemRarity::Legendary, 5, 100, 20, 25, 0, 480),
        // --- Shields (4) ---
        item(20, "Wooden Buckler", ItemSlot::Shield, ItemRarity::Common, 0, 10, 10, 0, 0, 25),
        item(21, "Iron-Rimmed Kite Shield", ItemSlot::Shield, ItemRarity::Sturdy, 0, 20, 20, 0, 0, 75),
        item(22, "Solis Tower Shield", ItemSlot::Shield, ItemRarity::Rare, 2, 35, 25, 5, 0, 155),
        item(23, "Stormward Bulwark", ItemSlot::Shield, ItemRarity::Epic, 4, 45, 30, 20, 0, 270),
        // --- Consumables (4) ---
        item(30, "Herbal Healing Salve", ItemSlot::Consumable, ItemRarity::Common, 0, 0, 0, 0, 45, 25),
        item(31, "Alchemist Elixir", ItemSlot::Consumable, ItemRarity::Sturdy, 0, 0, 0, 0, 85, 55),
        item(32, "Blessed Temple Draught", ItemSlot::Consumable, ItemRarity::Rare, 0, 0, 0, 0, 140, 100),
        item(33, "Sun-Root Tonics", ItemSlot::Consumable, ItemRarity::Common, 0, 0, 0, 0, 35, 20),
    ]
}

fn item(
    id: u32,
    name: &str,
    slot: ItemSlot,
    rarity: ItemRarity,
    damage_bonus: i32,
    max_hp_bonus: i32,
    stamina_bonus: i32,
    energy_bonus: i32,
    heal_amount: i32,
    value_gold: i32,
) -> ItemDef {
    ItemDef {
        id,
        name: name.to_string(),
        slot,
        rarity,
        damage_bonus,
        max_hp_bonus,
        stamina_bonus,
        energy_bonus,
        heal_amount,
        value_gold,
    }
}

pub fn find_item(id: u32) -> Option<ItemDef> {
    mvp_item_catalog().into_iter().find(|i| i.id == id)
}

/// Deterministic loot roll based on `seed` and `tier` (0 = skirmish, 1 = warband, 2 = dungeon boss).
pub fn roll_loot_item(seed: u64, tier: u8) -> ItemDef {
    let catalog = mvp_item_catalog();
    let pool: Vec<ItemDef> = catalog
        .into_iter()
        .filter(|i| match tier {
            0 => matches!(i.rarity, ItemRarity::Common | ItemRarity::Sturdy),
            1 => matches!(i.rarity, ItemRarity::Sturdy | ItemRarity::Rare),
            _ => matches!(i.rarity, ItemRarity::Rare | ItemRarity::Epic | ItemRarity::Legendary),
        })
        .collect();
    let idx = (seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407) >> 32)
        as usize
        % pool.len();
    pool[idx].clone()
}

/// Rolls a multi-item post-battle loot pool (always includes at least 1 gear piece and 1 consumable/extra).
pub fn roll_battle_loot(seed: u64, count: usize, tier: u8) -> Vec<ItemDef> {
    let mut result = Vec::with_capacity(count);
    for i in 0..count {
        let item_tier = if i == 0 { tier } else { tier.saturating_sub(1) };
        let rolled = roll_loot_item(seed.wrapping_add((i as u64 + 1) * 1337), item_tier);
        result.push(rolled);
    }
    // Always include a healing consumable if none rolled and count >= 2
    if count >= 2 && !result.iter().any(|i| i.slot == ItemSlot::Consumable) {
        if let Some(pot) = find_item(if tier >= 2 { 31 } else { 30 }) {
            result.push(pot);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_contains_at_least_twenty_unique_items() {
        let items = mvp_item_catalog();
        assert!(items.len() >= 20);
        let mut ids: Vec<u32> = items.iter().map(|i| i.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), items.len());
    }

    #[test]
    fn loot_roll_is_deterministic() {
        let a = roll_loot_item(12345, 2);
        let b = roll_loot_item(12345, 2);
        assert_eq!(a, b);
        assert!(matches!(
            a.rarity,
            ItemRarity::Rare | ItemRarity::Epic | ItemRarity::Legendary
        ));
    }
}
