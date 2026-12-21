//! Dynamic quests / contracts system for EYDORA MVP 0.1.

use eydora_content::goods::TradeGood;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuestKind {
    DefeatWarband { target_kills: u32, current_kills: u32 },
    DeliverGoods { good: TradeGood, amount: i32, target_settlement: String },
    SlayWorldMonster { monster_name: String, slain: bool },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DynamicQuest {
    pub id: u32,
    pub title_ru: String,
    pub title_en: String,
    pub kind: QuestKind,
    pub reward_gold: i32,
    pub reward_xp: u32,
    pub completed: bool,
}

impl DynamicQuest {
    pub fn is_ready_to_claim(&self) -> bool {
        if self.completed {
            return false;
        }
        match &self.kind {
            QuestKind::DefeatWarband {
                target_kills,
                current_kills,
            } => current_kills >= target_kills,
            QuestKind::DeliverGoods { .. } => false, // checked against cargo + settlement
            QuestKind::SlayWorldMonster { slain, .. } => *slain,
        }
    }
}

pub fn initial_mvp_quests() -> Vec<DynamicQuest> {
    vec![
        DynamicQuest {
            id: 1,
            title_ru: "Охота на Железный Авангард".to_string(),
            title_en: "Hunt the Iron Vanguard".to_string(),
            kind: QuestKind::DefeatWarband {
                target_kills: 1,
                current_kills: 0,
            },
            reward_gold: 180,
            reward_xp: 100,
            completed: false,
        },
        DynamicQuest {
            id: 2,
            title_ru: "Поставка зерна в Солхейвен (3 ед.)".to_string(),
            title_en: "Deliver 3 Grain to Solhaven".to_string(),
            kind: QuestKind::DeliverGoods {
                good: TradeGood::Grain,
                amount: 3,
                target_settlement: "Solhaven".to_string(),
            },
            reward_gold: 150,
            reward_xp: 80,
            completed: false,
        },
        DynamicQuest {
            id: 3,
            title_ru: "Мировая угроза: Каменный Исполин".to_string(),
            title_en: "World Threat: Slay the Stone Colossus".to_string(),
            kind: QuestKind::SlayWorldMonster {
                monster_name: "Stone Colossus".to_string(),
                slain: false,
            },
            reward_gold: 420,
            reward_xp: 220,
            completed: false,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_quests_cover_combat_trade_and_world_monster() {
        let qs = initial_mvp_quests();
        assert_eq!(qs.len(), 3);
        assert!(qs.iter().all(|q| !q.completed));
    }
}
