//! Faction diplomacy, reputation standings, and contextual governor dialogues for EYDORA v0.3.

use serde::{Deserialize, Serialize};

use crate::world_map::StateId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RelationStanding {
    Allied,
    Friendly,
    Neutral,
    Hostile,
    AtWar,
}

impl RelationStanding {
    pub fn label(self, is_ru: bool) -> &'static str {
        match (self, is_ru) {
            (Self::Allied, true) => "Союзник",
            (Self::Allied, false) => "Allied",
            (Self::Friendly, true) => "Дружелюбно",
            (Self::Friendly, false) => "Friendly",
            (Self::Neutral, true) => "Нейтрально",
            (Self::Neutral, false) => "Neutral",
            (Self::Hostile, true) => "Враждебно",
            (Self::Hostile, false) => "Hostile",
            (Self::AtWar, true) => "Война",
            (Self::AtWar, false) => "At War",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiplomacyState {
    pub solis_rep: i32,
    pub dominion_rep: i32,
    pub sworn_faction: Option<StateId>,
    pub settlements_captured: u32,
}

impl Default for DiplomacyState {
    fn default() -> Self {
        Self {
            solis_rep: 25,
            dominion_rep: -35,
            sworn_faction: None,
            settlements_captured: 0,
        }
    }
}

impl DiplomacyState {
    pub fn rep(&self, state: StateId) -> i32 {
        match state {
            StateId::KingdomOfSolis => self.solis_rep,
            StateId::IronDominion => self.dominion_rep,
        }
    }

    pub fn standing(&self, state: StateId) -> RelationStanding {
        let r = self.rep(state);
        if r >= 50 {
            RelationStanding::Allied
        } else if r >= 15 {
            RelationStanding::Friendly
        } else if r > -20 {
            RelationStanding::Neutral
        } else if r > -55 {
            RelationStanding::Hostile
        } else {
            RelationStanding::AtWar
        }
    }

    pub fn adjust_rep(&mut self, state: StateId, delta: i32) {
        match state {
            StateId::KingdomOfSolis => {
                self.solis_rep = (self.solis_rep + delta).clamp(-100, 100);
            }
            StateId::IronDominion => {
                self.dominion_rep = (self.dominion_rep + delta).clamp(-100, 100);
            }
        }
    }

    pub fn governor_name(settlement_name: &str, is_ru: bool) -> &'static str {
        match (settlement_name, is_ru) {
            ("Solhaven", true) => "Наместник Лорд Аурелиан",
            ("Solhaven", false) => "Governor Lord Aurelian",
            ("Ironhold", true) => "Командор Дракен Железный",
            ("Ironhold", false) => "Commander Draken Ironborn",
            ("Aurenport", true) => "Адмирал Вейла",
            ("Aurenport", false) => "Admiral Veyla",
            ("Dawn Fort", true) => "Капитан Рассвета Торн",
            ("Dawn Fort", false) => "Dawn Captain Thorne",
            ("Ashen Keep", true) => "Центурион Пепла Ворг",
            ("Ashen Keep", false) => "Ashen Centurion Vorg",
            (_, true) => "Староста поселения",
            (_, false) => "Settlement Elder",
        }
    }

    pub fn governor_greeting(
        settlement_name: &str,
        owner: StateId,
        standing: RelationStanding,
        shard_claimed: bool,
        is_ru: bool,
    ) -> String {
        let gov = Self::governor_name(settlement_name, is_ru);
        let shard_note = if shard_claimed {
            if is_ru {
                "\n«Слухи не лгут — ты несёшь Осколок Бури. Одно твоё слово способно изменить судьбу этих земель!»"
            } else {
                "\n\"The rumors are true — you bear the Storm Shard. One word from you could reshape these lands!\""
            }
        } else {
            ""
        };

        let body = match (owner, standing, is_ru) {
            (StateId::KingdomOfSolis, RelationStanding::Allied | RelationStanding::Friendly, true) => {
                "«Добро пожаловать, капитан! Королевство Солис ценит твои клинки. Железный Доминион давит с востока — помоги удержать границу или возьми штурмом их крепости!»"
            }
            (StateId::KingdomOfSolis, RelationStanding::Allied | RelationStanding::Friendly, false) => {
                "\"Welcome, Captain! The Kingdom of Solis values your steel. The Iron Dominion presses from the east — help hold the border or lay siege to their forts!\""
            }
            (StateId::IronDominion, RelationStanding::Hostile | RelationStanding::AtWar, true) => {
                "«Изгнанник у наших ворот! Заплати дань Железному Доминиону — или рискни пойти на штурм, если осмелишься!»"
            }
            (StateId::IronDominion, RelationStanding::Hostile | RelationStanding::AtWar, false) => {
                "\"An exile at our gates! Pay tribute to the Iron Dominion — or dare to lay siege to our walls!\""
            }
            (_, _, true) => {
                "«Мир неспокоен, путник. Торговля, дань или сталь — выбирай, с чем ты пришёл к нашим стенам.»"
            }
            (_, _, false) => {
                "\"Times are harsh, traveler. Trade, tribute, or steel — choose what you bring to our walls.\""
            }
        };

        format!("{gov}:\n{body}{shard_note}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standing_thresholds_and_rep_clamping() {
        let mut dip = DiplomacyState::default();
        assert_eq!(dip.standing(StateId::KingdomOfSolis), RelationStanding::Friendly);
        assert_eq!(dip.standing(StateId::IronDominion), RelationStanding::Hostile);

        dip.adjust_rep(StateId::KingdomOfSolis, 40);
        assert_eq!(dip.standing(StateId::KingdomOfSolis), RelationStanding::Allied);

        dip.adjust_rep(StateId::IronDominion, -90);
        assert_eq!(dip.rep(StateId::IronDominion), -100);
        assert_eq!(dip.standing(StateId::IronDominion), RelationStanding::AtWar);
    }
}
