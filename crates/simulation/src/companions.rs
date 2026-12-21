//! Named Tavern Companions for EYDORA v0.7.
//! Recruitable in settlements; fight alongside the Hero as elite named units in every 3D battle.

use serde::{Deserialize, Serialize};

use crate::troops::TroopType;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Companion {
    pub id: u32,
    pub name_ru: String,
    pub name_en: String,
    pub role_ru: String,
    pub role_en: String,
    pub troop_type: TroopType,
    pub hire_cost: i32,
    pub max_hp: f32,
    pub bonus_damage: f32,
    pub hired: bool,
}

pub fn initial_companions() -> Vec<Companion> {
    vec![
        Companion {
            id: 1,
            name_ru: "Сир Роланд".to_string(),
            name_en: "Sir Roland".to_string(),
            role_ru: "Рыцарь-ветеран (220 HP, тяжёлый клинок)".to_string(),
            role_en: "Veteran Knight (220 HP, heavy blade)".to_string(),
            troop_type: TroopType::VanguardKnight,
            hire_cost: 180,
            max_hp: 220.0,
            bonus_damage: 10.0,
            hired: false,
        },
        Companion {
            id: 2,
            name_ru: "Лира".to_string(),
            name_en: "Lyra".to_string(),
            role_ru: "Следопыт-лучница (150 HP, меткие стрелы)".to_string(),
            role_en: "Ranger Archer (150 HP, deadly arrows)".to_string(),
            troop_type: TroopType::Archer,
            hire_cost: 150,
            max_hp: 150.0,
            bonus_damage: 9.0,
            hired: false,
        },
        Companion {
            id: 3,
            name_ru: "Магистр Вейл".to_string(),
            name_en: "Magister Vale".to_string(),
            role_ru: "Маг Бури (160 HP, сферы молний)".to_string(),
            role_en: "Storm Mage (160 HP, lightning orbs)".to_string(),
            troop_type: TroopType::StormMage,
            hire_cost: 210,
            max_hp: 160.0,
            bonus_damage: 12.0,
            hired: false,
        },
    ]
}
