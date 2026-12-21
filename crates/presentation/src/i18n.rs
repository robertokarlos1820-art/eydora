//! Localization (Russian default + English toggle via [L]) for EYDORA.

use bevy::prelude::*;
use eydora_content::items::{ItemDef, ItemRarity, ItemSlot};
use eydora_simulation::shard::{ShardLocation, WorldClimateState};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Ru,
    En,
}

impl Default for Language {
    fn default() -> Self {
        Self::Ru
    }
}

impl Language {
    pub fn toggle(self) -> Self {
        match self {
            Self::Ru => Self::En,
            Self::En => Self::Ru,
        }
    }

    pub const fn code(self) -> &'static str {
        match self {
            Self::Ru => "RU",
            Self::En => "EN",
        }
    }

    pub fn t<'a>(self, ru: &'a str, en: &'a str) -> &'a str {
        match self {
            Self::Ru => ru,
            Self::En => en,
        }
    }
}

pub fn rarity_color(rarity: ItemRarity) -> Color {
    match rarity {
        ItemRarity::Common => Color::srgb(0.82, 0.84, 0.88),
        ItemRarity::Sturdy => Color::srgb(0.42, 0.90, 0.50),
        ItemRarity::Rare => Color::srgb(0.36, 0.72, 1.0),
        ItemRarity::Epic => Color::srgb(0.78, 0.48, 1.0),
        ItemRarity::Legendary => Color::srgb(1.0, 0.78, 0.24),
    }
}

pub fn rarity_label(lang: Language, rarity: ItemRarity) -> &'static str {
    match (lang, rarity) {
        (Language::Ru, ItemRarity::Common) => "Обычный",
        (Language::Ru, ItemRarity::Sturdy) => "Добротный",
        (Language::Ru, ItemRarity::Rare) => "Редкий",
        (Language::Ru, ItemRarity::Epic) => "Эпический",
        (Language::Ru, ItemRarity::Legendary) => "Легендарный",
        (Language::En, r) => r.label(),
    }
}

pub fn slot_label(lang: Language, slot: ItemSlot) -> &'static str {
    match (lang, slot) {
        (Language::Ru, ItemSlot::Weapon) => "Оружие",
        (Language::Ru, ItemSlot::Armor) => "Броня",
        (Language::Ru, ItemSlot::Shield) => "Щит",
        (Language::Ru, ItemSlot::Consumable) => "Зелье",
        (Language::En, ItemSlot::Weapon) => "Weapon",
        (Language::En, ItemSlot::Armor) => "Armor",
        (Language::En, ItemSlot::Shield) => "Shield",
        (Language::En, ItemSlot::Consumable) => "Consumable",
    }
}

pub fn item_name(lang: Language, item: &ItemDef) -> String {
    if lang == Language::En {
        return item.name.clone();
    }
    let ru = match item.id {
        1 => "Ржавый короткий меч",
        2 => "Железный клинок Солиса",
        3 => "Палаш наёмника",
        4 => "Тесак Железного Доминиона",
        5 => "Рунная сабля авангарда",
        6 => "Солнцекованый длинный меч",
        7 => "Грозовой двуручный меч",
        10 => "Кожаный жилет путника",
        11 => "Стеганка ополченца",
        12 => "Клёпаная кольчуга",
        13 => "Латы рыцаря Солиса",
        14 => "Чёрная сталь Доминиона",
        15 => "Эгида павшего бога",
        20 => "Деревянный баклер",
        21 => "Окованный каплевидный щит",
        22 => "Башенный щит Солиса",
        23 => "Грозовой оплот",
        30 => "Травяная мазь",
        31 => "Эликсир алхимика",
        32 => "Благословлённый отвар",
        33 => "Настой солнечного корня",
        _ => return item.name.clone(),
    };
    ru.to_string()
}

pub fn format_item_stats(lang: Language, item: &ItemDef) -> String {
    let mut parts: Vec<String> = Vec::new();
    if item.damage_bonus > 0 {
        parts.push(format!(
            "+{} {}",
            item.damage_bonus,
            lang.t("Урон", "DMG")
        ));
    }
    if item.max_hp_bonus > 0 {
        parts.push(format!("+{} HP", item.max_hp_bonus));
    }
    if item.stamina_bonus > 0 {
        parts.push(format!(
            "+{} {}",
            item.stamina_bonus,
            lang.t("Вын", "Stam")
        ));
    }
    if item.energy_bonus > 0 {
        parts.push(format!(
            "+{} {}",
            item.energy_bonus,
            lang.t("Энерг", "En")
        ));
    }
    if item.heal_amount > 0 {
        parts.push(format!(
            "+{} {}",
            item.heal_amount,
            lang.t("Леч. HP", "Heal HP")
        ));
    }
    parts.push(format!("{} {}", item.value_gold, lang.t("зол.", "g")));
    parts.join(" | ")
}

pub fn class_title(lang: Language, en_title: &'static str) -> &'static str {
    if lang == Language::En {
        return en_title;
    }
    match en_title {
        "Archon of Eydora" => "Архонт Эйдоры",
        "Storm Knight" => "Рыцарь Бури",
        "Battle Captain" => "Капитан битвы",
        "Tempest Marshal" => "Маршал Грозы",
        "Warrior" => "Воин",
        "Stormbringer" => "Буревестник",
        "Warlord" => "Полководец",
        _ => "Изгнанник",
    }
}

pub fn shard_location_label(lang: Language, loc: ShardLocation) -> &'static str {
    match (lang, loc) {
        (Language::Ru, ShardLocation::SealedInDungeon) => "Запечатан в Затопленном Святилище",
        (Language::Ru, ShardLocation::CarriedByPlayer) => "У героя (не применён)",
        (Language::Ru, ShardLocation::AbsorbedByHero) => "Поглощён героем (Зов Бури)",
        (Language::Ru, ShardLocation::ForgedIntoWeapon) => "Выкован в Грозовой клинок (+14 ур.)",
        (Language::Ru, ShardLocation::BoundToArmy) => "Связан с армией (+30% ур., +25% ск.)",
        (Language::Ru, ShardLocation::EnshrinedInCity { .. }) => "Установлен в Солхейвене (Шпиль)",
        (Language::En, l) => l.label(),
    }
}

pub fn climate_label(lang: Language, state: WorldClimateState) -> &'static str {
    match (lang, state) {
        (Language::Ru, WorldClimateState::Calm) => "Спокойное небо",
        (Language::Ru, WorldClimateState::StormAwakened) => "ГРОЗОВАЯ АНОМАЛИЯ (Охотники!)",
        (Language::Ru, WorldClimateState::SolisStormBlessed) => "Благословение Бури (Шпиль активен)",
        (Language::En, s) => s.label(),
    }
}
