//! Interactive Bevy UI panels for EYDORA MVP 0.1:
//! 1. Post-Battle / Post-Dungeon Loot Modal (choose per-item: Take / Leave / Take All)
//! 2. Two-column Character & Inventory Modal (clickable Equip / Unequip / Drink / Sell / Drop / Train Discipline)
//! Uses embedded open-source Roboto-Regular.ttf for crisp Cyrillic + Latin rendering.

use bevy::prelude::*;
use eydora_content::{
    goods::{TradeGood, ALL_TRADE_GOODS},
    items::ItemSlot,
};
use eydora_simulation::{
    character::Discipline,
    diplomacy::DiplomacyState,
    quests::QuestKind,
    shard::ShardLocation,
    troops::{TroopType, ALL_TROOP_TYPES},
    world_map::{HeroOrigin, StateId, WorldMapSim},
};

use crate::{
    i18n::{
        class_title, format_item_stats, item_name, rarity_color, rarity_label, slot_label, Language,
    },
    icons::UiIcons,
};

#[derive(Resource, Clone)]
pub struct UiFont(pub Handle<Font>);

pub fn load_embedded_cyrillic_font(fonts: &mut Assets<Font>) -> Handle<Font> {
    let bytes: &[u8] = include_bytes!("../assets/fonts/Roboto-Regular.ttf");
    let font = Font::try_from_bytes(bytes.to_vec()).expect("valid embedded Roboto-Regular.ttf");
    fonts.add(font)
}

#[derive(Component)]
pub struct ModalRoot;

#[derive(Component, Clone, Copy)]
pub enum UiAction {
    // Loot modal actions
    TakeLoot(usize),
    LeaveLoot(usize),
    TakeAllLoot,
    CloseLoot,
    // Inventory & Character modal actions
    EquipBagItem(usize),
    UseBagItem(usize),
    SellBagItem(usize),
    DropBagItem(usize),
    UnequipSlot(ItemSlot),
    EquipBestGear,
    TrainDiscipline(Discipline),
    ToggleLanguage,
    CloseInventory,
    // Market & Quests modal actions
    BuyGood(TradeGood),
    SellGood(TradeGood),
    ClaimQuest(usize),
    RecruitTroops,
    RestHeal,
    CloseMarket,
    // Army Roster (8 types) & Upgrades modal
    RecruitTroop(TroopType),
    UpgradeTroop(TroopType),
    HireCompanion(usize),
    CloseArmy,
    // Settings & Diagnostics modal
    ToggleVsync,
    ToggleLowRes,
    ToggleMute,
    CloseSettings,
    // Diplomacy, Governor Dialogue & Siege modal
    PayTribute(StateId),
    GiftGrain(StateId),
    PledgeVassalage(StateId),
    StartSiege(usize),
    CloseDiplomacy,
    // Warband-style World Map Bottom Toolbar
    OpenInventory,
    OpenArmy,
    OpenMarket,
    OpenDiplomacy,
    OpenSettings,
    QuickSave,
    // Main Menu & Character Creation
    MenuNewGame,
    MenuContinue,
    MenuExit,
    MenuBackToMain,
    StartOrigin(HeroOrigin),
    ReturnToMainMenu,
}

pub fn spawn_loot_modal(
    commands: &mut Commands,
    font: &Handle<Font>,
    icons: &UiIcons,
    lang: Language,
    world: &WorldMapSim,
) {
    let text_font = |size: f32| TextFont {
        font: font.clone(),
        font_size: size,
        ..default()
    };

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(86.0),
                left: Val::Percent(18.0),
                width: Val::Percent(64.0),
                padding: UiRect::all(Val::Px(16.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0),
                border: UiRect::all(Val::Px(2.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.11, 0.10, 0.08, 0.96)),
            BorderColor(Color::srgb(0.88, 0.72, 0.28)),
            GlobalZIndex(20),
            ModalRoot,
        ))
        .with_children(|root| {
            root.spawn((
                Text::new(lang.t(
                    "ДОБЫЧА ПОСЛЕ БОЯ — выберите, что забрать, а что оставить",
                    "BATTLE LOOT — choose what to take and what to leave",
                )),
                text_font(18.0),
                TextColor(Color::srgb(1.0, 0.86, 0.34)),
            ));

            for (idx, item) in world.pending_loot.iter().enumerate() {
                let name = item_name(lang, item);
                let r_lbl = rarity_label(lang, item.rarity);
                let s_lbl = slot_label(lang, item.slot);
                let stats = format_item_stats(lang, item);
                let col = rarity_color(item.rarity);

                root.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::all(Val::Px(10.0)),
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(10.0),
                        border: UiRect::all(Val::Px(1.5)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.08, 0.08, 0.07, 0.98)),
                    BorderColor(col),
                ))
                .with_children(|row| {
                    row.spawn(Node {
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(10.0),
                        ..default()
                    })
                    .with_children(|left_grp| {
                        left_grp.spawn((
                            ImageNode::new(icons.for_item(item)),
                            Node {
                                width: Val::Px(36.0),
                                height: Val::Px(36.0),
                                ..default()
                            },
                        ));
                        left_grp
                            .spawn(Node {
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(3.0),
                                ..default()
                            })
                            .with_children(|info| {
                                info.spawn((
                                    Text::new(format!("{name}  [{r_lbl} • {s_lbl}]")),
                                    text_font(15.0),
                                    TextColor(col),
                                ));
                                info.spawn((
                                    Text::new(stats),
                                    text_font(13.0),
                                    TextColor(Color::srgb(0.84, 0.86, 0.90)),
                                ));
                            });
                    });

                    row.spawn(Node {
                        column_gap: Val::Px(8.0),
                        ..default()
                    })
                    .with_children(|btns| {
                        spawn_action_button(
                            btns,
                            font,
                            lang.t("Забрать", "Take"),
                            Color::srgb(0.18, 0.54, 0.28),
                            UiAction::TakeLoot(idx),
                        );
                        spawn_action_button(
                            btns,
                            font,
                            lang.t("Оставить", "Leave"),
                            Color::srgb(0.54, 0.20, 0.20),
                            UiAction::LeaveLoot(idx),
                        );
                    });
                });
            }

            root.spawn(Node {
                justify_content: JustifyContent::FlexEnd,
                column_gap: Val::Px(10.0),
                margin: UiRect::top(Val::Px(6.0)),
                ..default()
            })
            .with_children(|footer| {
                spawn_action_button(
                    footer,
                    font,
                    lang.t("Забрать всё [A]", "Take All [A]"),
                    Color::srgb(0.20, 0.48, 0.72),
                    UiAction::TakeAllLoot,
                );
                spawn_action_button(
                    footer,
                    font,
                    lang.t("Оставить остальное [Enter]", "Leave Rest [Enter]"),
                    Color::srgb(0.32, 0.34, 0.40),
                    UiAction::CloseLoot,
                );
            });
        });
}

pub fn spawn_inventory_modal(
    commands: &mut Commands,
    font: &Handle<Font>,
    icons: &UiIcons,
    lang: Language,
    world: &WorldMapSim,
) {
    let ch = &world.player.character;
    let can_sell = world.nearby_friendly_settlement().is_some();
    let text_font = |size: f32| TextFont {
        font: font.clone(),
        font_size: size,
        ..default()
    };

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(64.0),
                left: Val::Percent(8.0),
                width: Val::Percent(84.0),
                padding: UiRect::all(Val::Px(14.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0),
                border: UiRect::all(Val::Px(2.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.11, 0.10, 0.08, 0.97)),
            BorderColor(Color::srgb(0.84, 0.68, 0.28)),
            GlobalZIndex(20),
            ModalRoot,
        ))
        .with_children(|root| {
            // Header row
            root.spawn(Node {
                width: Val::Percent(100.0),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|hdr| {
                hdr.spawn((
                    Text::new(format!(
                        "{} — {} {} ({} {})",
                        lang.t("ПЕРСОНАЖ И ИНВЕНТАРЬ", "CHARACTER & INVENTORY"),
                        lang.t("Ур.", "Lv."),
                        ch.level,
                        class_title(lang, ch.class_title()),
                        format!("• {} {}", world.player.gold, lang.t("зол.", "g"))
                    )),
                    text_font(17.0),
                    TextColor(Color::srgb(0.96, 0.88, 0.44)),
                ));

                hdr.spawn(Node {
                    column_gap: Val::Px(8.0),
                    ..default()
                })
                .with_children(|btns| {
                    spawn_action_button(
                        btns,
                        font,
                        lang.t("Надеть лучшее [G]", "Equip Best [G]"),
                        Color::srgb(0.20, 0.50, 0.34),
                        UiAction::EquipBestGear,
                    );
                    spawn_action_button(
                        btns,
                        font,
                        &format!("{}: {} [L]", lang.t("Язык", "Lang"), lang.code()),
                        Color::srgb(0.26, 0.38, 0.58),
                        UiAction::ToggleLanguage,
                    );
                    spawn_action_button(
                        btns,
                        font,
                        lang.t("Закрыть [I]", "Close [I]"),
                        Color::srgb(0.46, 0.22, 0.22),
                        UiAction::CloseInventory,
                    );
                });
            });

            // Two-column body
            root.spawn(Node {
                width: Val::Percent(100.0),
                column_gap: Val::Px(14.0),
                ..default()
            })
            .with_children(|body| {
                // LEFT COLUMN: Character stats, Disciplines & Equipped Slots
                body.spawn((
                    Node {
                        width: Val::Percent(44.0),
                        padding: UiRect::all(Val::Px(10.0)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(8.0),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.16, 0.14, 0.11, 0.96)),
                ))
                .with_children(|left| {
                    left.spawn((
                        Text::new(format!(
                            "XP: {}/{}  |  {}: {}\nHP: {:.0}/{:.0} | {}: +{:.0} | {}: +{:.0}\n{}: x{:.2} | {}: {}",
                            ch.xp,
                            ch.xp_for_next_level(),
                            lang.t("Очки навыков", "Skill Points"),
                            ch.skill_points,
                            world.player.hero_hp,
                            world.player.hero_max_hp,
                            lang.t("Меч", "Sword"),
                            ch.total_sword_damage_bonus(),
                            lang.t("Импульс", "Pulse"),
                            ch.total_pulse_damage_bonus(),
                            lang.t("Атака армии", "Army ATK"),
                            ch.army_damage_mult(),
                            lang.t("Макс. отряд", "Max Army"),
                            ch.max_army_size(),
                        )),
                        text_font(13.5),
                        TextColor(Color::srgb(0.88, 0.92, 0.98)),
                    ));

                    // Discipline buttons
                    left.spawn((
                        Text::new(lang.t("ДИСЦИПЛИНЫ (клик или [7/8/9]):", "DISCIPLINES (click or [7/8/9]):")),
                        text_font(13.5),
                        TextColor(Color::srgb(0.70, 0.84, 1.0)),
                    ));
                    left.spawn(Node {
                        column_gap: Val::Px(6.0),
                        ..default()
                    })
                    .with_children(|drow| {
                        let d_col = if ch.skill_points > 0 {
                            Color::srgb(0.22, 0.48, 0.72)
                        } else {
                            Color::srgb(0.20, 0.22, 0.28)
                        };
                        spawn_action_button(
                            drow,
                            font,
                            &format!("+{} ({})", lang.t("Воин", "Warrior"), ch.warrior_rank),
                            d_col,
                            UiAction::TrainDiscipline(Discipline::Warrior),
                        );
                        spawn_action_button(
                            drow,
                            font,
                            &format!("+{} ({})", lang.t("Буря", "Storm"), ch.stormbringer_rank),
                            d_col,
                            UiAction::TrainDiscipline(Discipline::Stormbringer),
                        );
                        spawn_action_button(
                            drow,
                            font,
                            &format!("+{} ({})", lang.t("Полководец", "Warlord"), ch.warlord_rank),
                            d_col,
                            UiAction::TrainDiscipline(Discipline::Warlord),
                        );
                    });

                    // Paper-Doll Equipped Slots (Titan Quest × Warband style!)
                    left.spawn((
                        Text::new(lang.t("ЭКИПИРОВКА ГЕРОЯ (КУКЛА):", "HERO PAPER-DOLL EQUIPMENT:")),
                        text_font(13.5),
                        TextColor(Color::srgb(0.95, 0.84, 0.42)),
                    ));

                    for (slot, opt) in [
                        (ItemSlot::Weapon, &ch.equipped_weapon),
                        (ItemSlot::Armor, &ch.equipped_armor),
                        (ItemSlot::Shield, &ch.equipped_shield),
                    ] {
                        let slot_border = opt
                            .as_ref()
                            .map_or(Color::srgb(0.46, 0.38, 0.22), |it| rarity_color(it.rarity));
                        let slot_icon = opt
                            .as_ref()
                            .map_or_else(|| icons.empty_slot.clone(), |it| icons.for_item(it));
                        left.spawn((
                            Node {
                                width: Val::Percent(100.0),
                                padding: UiRect::all(Val::Px(6.0)),
                                justify_content: JustifyContent::SpaceBetween,
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(8.0),
                                border: UiRect::all(Val::Px(1.5)),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.08, 0.08, 0.07, 0.98)),
                            BorderColor(slot_border),
                        ))
                        .with_children(|srow| {
                            srow.spawn(Node {
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(8.0),
                                ..default()
                            })
                            .with_children(|grp| {
                                grp.spawn((
                                    ImageNode::new(slot_icon),
                                    Node {
                                        width: Val::Px(36.0),
                                        height: Val::Px(36.0),
                                        ..default()
                                    },
                                ));
                                if let Some(it) = opt {
                                    grp.spawn(Node {
                                        flex_direction: FlexDirection::Column,
                                        ..default()
                                    })
                                    .with_children(|info| {
                                        info.spawn((
                                            Text::new(format!(
                                                "{}: {}",
                                                slot_label(lang, slot),
                                                item_name(lang, it)
                                            )),
                                            text_font(13.0),
                                            TextColor(rarity_color(it.rarity)),
                                        ));
                                        info.spawn((
                                            Text::new(format_item_stats(lang, it)),
                                            text_font(11.5),
                                            TextColor(Color::srgb(0.78, 0.82, 0.88)),
                                        ));
                                    });
                                } else {
                                    grp.spawn((
                                        Text::new(format!(
                                            "{}: {}",
                                            slot_label(lang, slot),
                                            lang.t("(пусто)", "(empty)")
                                        )),
                                        text_font(13.0),
                                        TextColor(Color::srgb(0.55, 0.58, 0.64)),
                                    ));
                                }
                            });
                            if opt.is_some() {
                                spawn_action_button(
                                    srow,
                                    font,
                                    lang.t("Снять", "Unequip"),
                                    Color::srgb(0.42, 0.34, 0.24),
                                    UiAction::UnequipSlot(slot),
                                );
                            }
                        });
                    }
                    // Divine Relic / Storm Shard Paper-Doll Slot
                    let shard_claimed = world.shard.location != ShardLocation::SealedInDungeon;
                    left.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            padding: UiRect::all(Val::Px(6.0)),
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(8.0),
                            border: UiRect::all(Val::Px(1.5)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.08, 0.08, 0.07, 0.98)),
                        BorderColor(if shard_claimed {
                            Color::srgb(0.28, 0.92, 1.0)
                        } else {
                            Color::srgb(0.42, 0.36, 0.24)
                        }),
                    ))
                    .with_children(|rrow| {
                        rrow.spawn((
                            ImageNode::new(if shard_claimed {
                                icons.shard_storm.clone()
                            } else {
                                icons.empty_slot.clone()
                            }),
                            Node {
                                width: Val::Px(32.0),
                                height: Val::Px(32.0),
                                ..default()
                            },
                        ));
                        rrow.spawn((
                            Text::new(format!(
                                "{}: {}",
                                lang.t("Реликвия", "Relic"),
                                if shard_claimed {
                                    lang.t("Осколок Бури (Активен)", "Storm Shard (Active)")
                                } else {
                                    lang.t("Запечатан в Святилище", "Sealed in Sanctum")
                                }
                            )),
                            text_font(12.5),
                            TextColor(if shard_claimed {
                                Color::srgb(0.36, 0.94, 1.0)
                            } else {
                                Color::srgb(0.60, 0.60, 0.62)
                            }),
                        ));
                    });
                });

                // RIGHT COLUMN: Bag / Inventory item cards
                body.spawn((
                    Node {
                        width: Val::Percent(56.0),
                        padding: UiRect::all(Val::Px(10.0)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(6.0),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.16, 0.14, 0.11, 0.96)),
                ))
                .with_children(|right| {
                    let sell_hint = if can_sell {
                        lang.t(" (рядом поселение — можно продавать!)", " (near settlement — selling enabled!)")
                    } else {
                        ""
                    };
                    right.spawn((
                        Text::new(format!(
                            "{} ({}){}",
                            lang.t("СУМКА", "INVENTORY"),
                            ch.inventory.len(),
                            sell_hint
                        )),
                        text_font(14.0),
                        TextColor(Color::srgb(0.84, 0.92, 1.0)),
                    ));

                    if ch.inventory.is_empty() {
                        right.spawn((
                            Text::new(lang.t(
                                "Сумка пуста. Побеждайте врагов и зачищайте подземелье для добычи!",
                                "Bag is empty. Defeat enemies or clear the dungeon to find loot!",
                            )),
                            text_font(13.0),
                            TextColor(Color::srgb(0.64, 0.68, 0.74)),
                        ));
                    } else {
                        for (idx, item) in ch.inventory.iter().take(9).enumerate() {
                            let name = item_name(lang, item);
                            let r_lbl = rarity_label(lang, item.rarity);
                            let stats = format_item_stats(lang, item);
                            let col = rarity_color(item.rarity);
                            let sell_price = (item.value_gold / 2).max(5);

                            right
                                .spawn((
                                    Node {
                                        width: Val::Percent(100.0),
                                        padding: UiRect::all(Val::Px(6.0)),
                                        justify_content: JustifyContent::SpaceBetween,
                                        align_items: AlignItems::Center,
                                        column_gap: Val::Px(8.0),
                                        border: UiRect::all(Val::Px(1.0)),
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgba(0.08, 0.08, 0.07, 0.98)),
                                    BorderColor(Color::srgb(0.46, 0.38, 0.22)),
                                ))
                                .with_children(|irow| {
                                    irow.spawn(Node {
                                        align_items: AlignItems::Center,
                                        column_gap: Val::Px(8.0),
                                        ..default()
                                    })
                                    .with_children(|grp| {
                                        grp.spawn((
                                            ImageNode::new(icons.for_item(item)),
                                            Node {
                                                width: Val::Px(32.0),
                                                height: Val::Px(32.0),
                                                ..default()
                                            },
                                        ));
                                        grp.spawn(Node {
                                            flex_direction: FlexDirection::Column,
                                            ..default()
                                        })
                                        .with_children(|info| {
                                            info.spawn((
                                                Text::new(format!("{name} [{r_lbl}]")),
                                                text_font(13.0),
                                                TextColor(col),
                                            ));
                                            info.spawn((
                                                Text::new(stats),
                                                text_font(11.5),
                                                TextColor(Color::srgb(0.78, 0.82, 0.88)),
                                            ));
                                        });
                                    });

                                    irow.spawn(Node {
                                        column_gap: Val::Px(5.0),
                                        ..default()
                                    })
                                    .with_children(|btns| {
                                        if item.slot == ItemSlot::Consumable {
                                            spawn_action_button(
                                                btns,
                                                font,
                                                lang.t("Выпить", "Drink"),
                                                Color::srgb(0.18, 0.56, 0.34),
                                                UiAction::UseBagItem(idx),
                                            );
                                        } else {
                                            spawn_action_button(
                                                btns,
                                                font,
                                                lang.t("Надеть", "Equip"),
                                                Color::srgb(0.20, 0.46, 0.72),
                                                UiAction::EquipBagItem(idx),
                                            );
                                        }
                                        if can_sell {
                                            spawn_action_button(
                                                btns,
                                                font,
                                                &format!("+{sell_price}{}", lang.t("з", "g")),
                                                Color::srgb(0.62, 0.48, 0.14),
                                                UiAction::SellBagItem(idx),
                                            );
                                        }
                                        spawn_action_button(
                                            btns,
                                            font,
                                            lang.t("Выбросить", "Drop"),
                                            Color::srgb(0.50, 0.20, 0.20),
                                            UiAction::DropBagItem(idx),
                                        );
                                    });
                                });
                        }
                    }
                });
            });
        });
}

fn spawn_action_button(
    parent: &mut ChildBuilder,
    font: &Handle<Font>,
    label: &str,
    bg: Color,
    action: UiAction,
) {
    parent
        .spawn((
            Button,
            Node {
                padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                border: UiRect::all(Val::Px(1.5)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(bg),
            BorderColor(Color::srgb(0.72, 0.58, 0.28)),
            action,
        ))
        .with_children(|btn| {
            btn.spawn((
                Text::new(label),
                TextFont {
                    font: font.clone(),
                    font_size: 12.5,
                    ..default()
                },
                TextColor(Color::WHITE),
            ));
        });
}

pub fn spawn_market_quests_modal(
    commands: &mut Commands,
    font: &Handle<Font>,
    lang: Language,
    world: &WorldMapSim,
) {
    let nearby = world.nearby_friendly_settlement();
    let settlement_ref = nearby.map(|i| &world.settlements[i]);
    let text_font = |size: f32| TextFont {
        font: font.clone(),
        font_size: size,
        ..default()
    };

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(56.0),
                left: Val::Percent(7.0),
                width: Val::Percent(86.0),
                padding: UiRect::all(Val::Px(14.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0),
                border: UiRect::all(Val::Px(2.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.11, 0.10, 0.08, 0.97)),
            BorderColor(Color::srgb(0.84, 0.68, 0.28)),
            GlobalZIndex(20),
            ModalRoot,
        ))
        .with_children(|root| {
            // Header
            root.spawn(Node {
                width: Val::Percent(100.0),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|hdr| {
                let place_str = match settlement_ref {
                    Some(s) => format!(
                        "{}: {} ({} {})",
                        lang.t("РЫНОК И ЗАДАНИЯ", "MARKET & QUESTS"),
                        s.name,
                        world.player.gold,
                        lang.t("зол.", "g")
                    ),
                    None => format!(
                        "{} ({} {})",
                        lang.t("ЗАДАНИЯ И ГРУЗ (подойдите к поселению Солиса для торговли)", "QUESTS & CARGO (approach Solis settlement to trade)"),
                        world.player.gold,
                        lang.t("зол.", "g")
                    ),
                };
                hdr.spawn((
                    Text::new(place_str),
                    text_font(16.0),
                    TextColor(Color::srgb(0.98, 0.86, 0.36)),
                ));

                hdr.spawn(Node {
                    column_gap: Val::Px(8.0),
                    ..default()
                })
                .with_children(|btns| {
                    if let Some(s) = settlement_ref {
                        spawn_action_button(
                            btns,
                            font,
                            &format!("+2 {} ({}g)", lang.t("бойца", "troops"), s.recruit_cost),
                            Color::srgb(0.20, 0.48, 0.72),
                            UiAction::RecruitTroops,
                        );
                        spawn_action_button(
                            btns,
                            font,
                            lang.t("Отдых (HP)", "Rest (HP)"),
                            Color::srgb(0.18, 0.54, 0.32),
                            UiAction::RestHeal,
                        );
                    }
                    spawn_action_button(
                        btns,
                        font,
                        lang.t("Закрыть [T]", "Close [T]"),
                        Color::srgb(0.48, 0.22, 0.22),
                        UiAction::CloseMarket,
                    );
                });
            });

            // Two columns: Left = 10 Trade Goods, Right = Dynamic Quests
            root.spawn(Node {
                width: Val::Percent(100.0),
                column_gap: Val::Px(14.0),
                ..default()
            })
            .with_children(|body| {
                // LEFT: 10 Trade Goods
                body.spawn((
                    Node {
                        width: Val::Percent(54.0),
                        padding: UiRect::all(Val::Px(10.0)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(4.0),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.16, 0.14, 0.11, 0.96)),
                ))
                .with_children(|left| {
                    left.spawn((
                        Text::new(lang.t("10 ТОВАРОВ (деревни дешевле -> города дороже):", "10 TRADE GOODS (buy in villages -> sell in cities):")),
                        text_font(13.5),
                        TextColor(Color::srgb(0.84, 0.92, 1.0)),
                    ));
                    for good in ALL_TRADE_GOODS {
                        let gname = match lang {
                            Language::Ru => good.name_ru(),
                            Language::En => good.name_en(),
                        };
                        let qty = world.player.cargo[good.index()];
                        let price = settlement_ref.map_or(good.base_price(), |s| s.price_for_good(good));

                        left.spawn((
                            Node {
                                width: Val::Percent(100.0),
                                padding: UiRect::axes(Val::Px(6.0), Val::Px(3.0)),
                                justify_content: JustifyContent::SpaceBetween,
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.08, 0.08, 0.07, 0.98)),
                        ))
                        .with_children(|row| {
                            row.spawn((
                                Text::new(format!(
                                    "{gname}  |  {}: {price}{}  |  {}: {qty}",
                                    lang.t("Цена", "Price"),
                                    lang.t("з", "g"),
                                    lang.t("В обозе", "Cargo"),
                                )),
                                text_font(12.5),
                                TextColor(Color::srgb(0.90, 0.93, 0.98)),
                            ));
                            if settlement_ref.is_some() {
                                row.spawn(Node {
                                    column_gap: Val::Px(5.0),
                                    ..default()
                                })
                                .with_children(|btns| {
                                    spawn_action_button(
                                        btns,
                                        font,
                                        lang.t("Купить", "Buy"),
                                        Color::srgb(0.18, 0.50, 0.30),
                                        UiAction::BuyGood(good),
                                    );
                                    spawn_action_button(
                                        btns,
                                        font,
                                        lang.t("Продать", "Sell"),
                                        Color::srgb(0.60, 0.44, 0.14),
                                        UiAction::SellGood(good),
                                    );
                                });
                            }
                        });
                    }
                });

                // RIGHT: Dynamic Quests
                body.spawn((
                    Node {
                        width: Val::Percent(46.0),
                        padding: UiRect::all(Val::Px(10.0)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(8.0),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.16, 0.14, 0.11, 0.96)),
                ))
                .with_children(|right| {
                    right.spawn((
                        Text::new(lang.t("ДИНАМИЧЕСКИЕ ЗАДАНИЯ (КОНТРАКТЫ):", "DYNAMIC QUESTS (CONTRACTS):")),
                        text_font(13.5),
                        TextColor(Color::srgb(0.96, 0.84, 0.42)),
                    ));
                    for (idx, q) in world.quests.iter().enumerate() {
                        let title = match lang {
                            Language::Ru => &q.title_ru,
                            Language::En => &q.title_en,
                        };
                        let status = if q.completed {
                            lang.t("ВЫПОЛНЕНО", "COMPLETED").to_string()
                        } else {
                            match &q.kind {
                                QuestKind::DefeatWarband {
                                    target_kills,
                                    current_kills,
                                } => format!("{}: {current_kills}/{target_kills}", lang.t("Прогресс", "Progress")),
                                QuestKind::DeliverGoods {
                                    good,
                                    amount,
                                    target_settlement,
                                } => format!(
                                    "{}: {}/{amount} -> {target_settlement}",
                                    lang.t("В обозе", "Cargo"),
                                    world.player.cargo[good.index()]
                                ),
                                QuestKind::SlayWorldMonster { slain, .. } => {
                                    if *slain {
                                        lang.t("Исполин повержен!", "Colossus Slain!").to_string()
                                    } else {
                                        lang.t("Исполин бродит в центре карты", "Colossus roams central basin").to_string()
                                    }
                                }
                            }
                        };

                        right
                            .spawn((
                                Node {
                                    width: Val::Percent(100.0),
                                    padding: UiRect::all(Val::Px(8.0)),
                                    justify_content: JustifyContent::SpaceBetween,
                                    align_items: AlignItems::Center,
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(0.08, 0.08, 0.07, 0.98)),
                            ))
                            .with_children(|qrow| {
                                qrow.spawn(Node {
                                    flex_direction: FlexDirection::Column,
                                    row_gap: Val::Px(2.0),
                                    ..default()
                                })
                                .with_children(|info| {
                                    info.spawn((
                                        Text::new(title.clone()),
                                        text_font(13.5),
                                        TextColor(if q.completed {
                                            Color::srgb(0.45, 0.88, 0.50)
                                        } else {
                                            Color::srgb(0.95, 0.96, 1.0)
                                        }),
                                    ));
                                    info.spawn((
                                        Text::new(format!(
                                            "{status} | {}: +{}g, +{} XP",
                                            lang.t("Награда", "Reward"),
                                            q.reward_gold,
                                            q.reward_xp
                                        )),
                                        text_font(12.0),
                                        TextColor(Color::srgb(0.78, 0.82, 0.88)),
                                    ));
                                });

                                if !q.completed {
                                    spawn_action_button(
                                        qrow,
                                        font,
                                        lang.t("Сдать", "Claim"),
                                        Color::srgb(0.20, 0.52, 0.34),
                                        UiAction::ClaimQuest(idx),
                                    );
                                }
                            });
                    }
                });
            });
        });
}

pub fn spawn_army_modal(
    commands: &mut Commands,
    font: &Handle<Font>,
    lang: Language,
    world: &WorldMapSim,
) {
    let near_settlement = world.nearby_friendly_settlement().is_some();
    let roster = &world.player.roster;
    let text_font = |size: f32| TextFont {
        font: font.clone(),
        font_size: size,
        ..default()
    };

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(56.0),
                left: Val::Percent(10.0),
                width: Val::Percent(80.0),
                padding: UiRect::all(Val::Px(14.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(8.0),
                border: UiRect::all(Val::Px(2.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.11, 0.10, 0.08, 0.97)),
            BorderColor(Color::srgb(0.32, 0.72, 0.92)),
            GlobalZIndex(20),
            ModalRoot,
        ))
        .with_children(|root| {
            root.spawn(Node {
                width: Val::Percent(100.0),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|hdr| {
                hdr.spawn((
                    Text::new(format!(
                        "{} ({}/{})  |  {}: {} {}  |  {}: {}{}",
                        lang.t("АРМИЯ — 8 ТИПОВ СОЛДАТ И ПРОКАЧКА", "ARMY — 8 TROOP TYPES & UPGRADES"),
                        roster.total(),
                        world.player.character.max_army_size(),
                        lang.t("Жалование/день", "Wages/day"),
                        roster.total_daily_wages(),
                        lang.t("зол.", "g"),
                        lang.t("Золото", "Gold"),
                        world.player.gold,
                        lang.t("з", "g"),
                    )),
                    text_font(15.5),
                    TextColor(Color::srgb(0.95, 0.88, 0.42)),
                ));
                spawn_action_button(
                    hdr,
                    font,
                    lang.t("Закрыть [U]", "Close [U]"),
                    Color::srgb(0.48, 0.22, 0.22),
                    UiAction::CloseArmy,
                );
            });

            if !near_settlement {
                root.spawn((
                    Text::new(lang.t(
                        "Подойдите к любому поселению Солиса (Solhaven, Oakhaven, Aurenport, Dawn Fort...) для найма и улучшения бойцов.",
                        "Approach any Solis settlement (Solhaven, Oakhaven, Aurenport, Dawn Fort...) to recruit and upgrade troops.",
                    )),
                    text_font(12.5),
                    TextColor(Color::srgb(0.86, 0.74, 0.42)),
                ));
            }

            for kind in ALL_TROOP_TYPES {
                let st = kind.stats();
                let count = roster.get(kind);
                let name = match lang {
                    Language::Ru => kind.name_ru(),
                    Language::En => kind.name_en(),
                };
                let group_lbl = match (lang, st.squad_group) {
                    (Language::Ru, 0) => "[1] Пехота",
                    (Language::Ru, 1) => "[2] Фланг/Конница",
                    (Language::Ru, _) => "[3] Стрелки/Маги",
                    (Language::En, 0) => "[1] Infantry",
                    (Language::En, 1) => "[2] Flank/Cavalry",
                    (Language::En, _) => "[3] Ranged/Mages",
                };

                root.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::axes(Val::Px(8.0), Val::Px(5.0)),
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.11, 0.13, 0.19, 0.95)),
                ))
                .with_children(|row| {
                    row.spawn((
                        Text::new(format!(
                            "{name} ({count})  •  {group_lbl}  |  HP {:.0} | {}: {:.0} | {}: {:.1}m | {}/д",
                            st.max_hp,
                            lang.t("Урон", "DMG"),
                            st.damage,
                            lang.t("Дальн", "Rng"),
                            st.attack_range,
                            st.daily_wage,
                        )),
                        text_font(13.0),
                        TextColor(if count > 0 {
                            Color::srgb(0.92, 0.96, 1.0)
                        } else {
                            Color::srgb(0.62, 0.66, 0.72)
                        }),
                    ));

                    if near_settlement {
                        row.spawn(Node {
                            column_gap: Val::Px(6.0),
                            ..default()
                        })
                        .with_children(|btns| {
                            spawn_action_button(
                                btns,
                                font,
                                &format!("+1 ({}g)", st.recruit_cost),
                                Color::srgb(0.18, 0.50, 0.30),
                                UiAction::RecruitTroop(kind),
                            );
                            if let Some(next) = kind.next_upgrade() {
                                let next_name = match lang {
                                    Language::Ru => next.name_ru(),
                                    Language::En => next.name_en(),
                                };
                                spawn_action_button(
                                    btns,
                                    font,
                                    &format!("-> {next_name} ({}g)", st.upgrade_cost),
                                    if count > 0 {
                                        Color::srgb(0.24, 0.48, 0.78)
                                    } else {
                                        Color::srgb(0.22, 0.24, 0.30)
                                    },
                                    UiAction::UpgradeTroop(kind),
                                );
                            }
                        });
                    }
                });
            }

            // Tavern Named Companions section
            root.spawn((
                Text::new(lang.t(
                    "ТАВЕРНА — ИМЕННЫЕ СПУТНИКИ (сражаются рядом с вами в 3D-бою):",
                    "TAVERN — NAMED COMPANIONS (fight beside you in every 3D battle):",
                )),
                text_font(13.5),
                TextColor(Color::srgb(0.45, 0.90, 1.0)),
            ));
            let near_any = world.nearby_any_settlement().is_some();
            for (c_idx, comp) in world.companions.iter().enumerate() {
                let cname = if lang == Language::Ru { &comp.name_ru } else { &comp.name_en };
                let crole = if lang == Language::Ru { &comp.role_ru } else { &comp.role_en };
                root.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::axes(Val::Px(8.0), Val::Px(4.0)),
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.08, 0.08, 0.07, 0.98)),
                ))
                .with_children(|row| {
                    row.spawn((
                        Text::new(format!("{cname} — {crole}")),
                        text_font(12.5),
                        TextColor(if comp.hired {
                            Color::srgb(0.42, 0.96, 0.56)
                        } else {
                            Color::srgb(0.92, 0.90, 0.82)
                        }),
                    ));
                    if comp.hired {
                        row.spawn((
                            Text::new(lang.t("В ОТРЯДЕ", "IN PARTY")),
                            text_font(12.5),
                            TextColor(Color::srgb(0.42, 0.96, 0.56)),
                        ));
                    } else if near_any {
                        spawn_action_button(
                            row,
                            font,
                            &format!("{} ({}з)", lang.t("Нанять", "Hire"), comp.hire_cost),
                            Color::srgb(0.24, 0.48, 0.68),
                            UiAction::HireCompanion(c_idx),
                        );
                    }
                });
            }
        });
}

pub fn spawn_settings_modal(
    commands: &mut Commands,
    font: &Handle<Font>,
    lang: Language,
    fps: f64,
    frame_ms: f64,
    vsync: bool,
    low_res: bool,
    muted: bool,
) {
    let text_font = |size: f32| TextFont {
        font: font.clone(),
        font_size: size,
        ..default()
    };

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(96.0),
                left: Val::Percent(22.0),
                width: Val::Percent(56.0),
                padding: UiRect::all(Val::Px(16.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0),
                border: UiRect::all(Val::Px(2.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.11, 0.10, 0.08, 0.97)),
            BorderColor(Color::srgb(0.55, 0.65, 0.85)),
            GlobalZIndex(20),
            ModalRoot,
        ))
        .with_children(|root| {
            root.spawn(Node {
                width: Val::Percent(100.0),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|hdr| {
                hdr.spawn((
                    Text::new(lang.t("НАСТРОЙКИ И ДИАГНОСТИКА ПРОИЗВОДИТЕЛЬНОСТИ", "SETTINGS & PERFORMANCE DIAGNOSTICS")),
                    text_font(16.0),
                    TextColor(Color::srgb(0.95, 0.88, 0.44)),
                ));
                spawn_action_button(
                    hdr,
                    font,
                    lang.t("Закрыть [O]", "Close [O]"),
                    Color::srgb(0.48, 0.22, 0.22),
                    UiAction::CloseSettings,
                );
            });

            root.spawn((
                Text::new(format!(
                    "Low-End First Profile: Survival / Potato (Unlit Vertex Colors, Msaa::Off Fixed)\n\
                     FPS: {:.1}  |  Frame Time: {:.2} ms  (Target: >= 30 FPS / <= 33.3 ms)\n\
                     Backend: DX12 (Intel UHD 610 Verified)",
                    fps, frame_ms
                )),
                text_font(13.5),
                TextColor(Color::srgb(0.45, 0.92, 0.60)),
            ));

            root.spawn(Node {
                column_gap: Val::Px(10.0),
                ..default()
            })
            .with_children(|row| {
                spawn_action_button(
                    row,
                    font,
                    &format!("{}: {} [L]", lang.t("Язык", "Language"), lang.code()),
                    Color::srgb(0.24, 0.44, 0.72),
                    UiAction::ToggleLanguage,
                );
                spawn_action_button(
                    row,
                    font,
                    &format!(
                        "VSync: {}",
                        if vsync { lang.t("ВКЛ", "ON") } else { lang.t("ВЫКЛ", "OFF") }
                    ),
                    Color::srgb(0.24, 0.50, 0.42),
                    UiAction::ToggleVsync,
                );
                spawn_action_button(
                    row,
                    font,
                    &format!(
                        "{}: {}",
                        lang.t("Разрешение", "Resolution"),
                        if low_res { "960x540" } else { "1280x720" }
                    ),
                    Color::srgb(0.46, 0.36, 0.22),
                    UiAction::ToggleLowRes,
                );
                spawn_action_button(
                    row,
                    font,
                    &format!(
                        "{}: {}",
                        lang.t("Звук", "Audio"),
                        if muted { lang.t("ВЫКЛ", "MUTED") } else { lang.t("ВКЛ", "ON") }
                    ),
                    Color::srgb(0.32, 0.32, 0.56),
                    UiAction::ToggleMute,
                );
                spawn_action_button(
                    row,
                    font,
                    lang.t("В главное меню", "Main Menu"),
                    Color::srgb(0.46, 0.22, 0.20),
                    UiAction::ReturnToMainMenu,
                );
            });
        });
}

pub fn spawn_diplomacy_modal(
    commands: &mut Commands,
    font: &Handle<Font>,
    lang: Language,
    world: &WorldMapSim,
) {
    let is_ru = lang == Language::Ru;
    let text_font = |size: f32| TextFont {
        font: font.clone(),
        font_size: size,
        ..default()
    };
    let dip = &world.diplomacy;
    let solis_st = dip.standing(StateId::KingdomOfSolis).label(is_ru);
    let dom_st = dip.standing(StateId::IronDominion).label(is_ru);
    let sworn_lbl = match dip.sworn_faction {
        Some(StateId::KingdomOfSolis) => lang.t("Королевство Солис", "Kingdom of Solis"),
        Some(StateId::IronDominion) => lang.t("Железный Доминион", "Iron Dominion"),
        None => lang.t("Вольный капитан (Изгнанник)", "Free Captain (Exile)"),
    };

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(54.0),
                left: Val::Percent(12.0),
                width: Val::Percent(76.0),
                padding: UiRect::all(Val::Px(16.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0),
                border: UiRect::all(Val::Px(2.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.11, 0.10, 0.08, 0.97)),
            BorderColor(Color::srgb(0.84, 0.68, 0.28)),
            GlobalZIndex(20),
            ModalRoot,
        ))
        .with_children(|root| {
            root.spawn(Node {
                width: Val::Percent(100.0),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|hdr| {
                hdr.spawn((
                    Text::new(lang.t(
                        "ДИПЛОМАТИЯ, НАМЕСТНИКИ И ОСАДЫ",
                        "DIPLOMACY, GOVERNORS & SIEGES",
                    )),
                    text_font(16.5),
                    TextColor(Color::srgb(0.98, 0.86, 0.42)),
                ));
                spawn_action_button(
                    hdr,
                    font,
                    lang.t("Закрыть [G]", "Close [G]"),
                    Color::srgb(0.48, 0.22, 0.22),
                    UiAction::CloseDiplomacy,
                );
            });

            root.spawn((
                Text::new(format!(
                    "{}: {} ({:+})   |   {}: {} ({:+})\n{}: {}   |   {}: {}   |   {}: {}",
                    lang.t("Королевство Солис", "Kingdom of Solis"),
                    solis_st,
                    dip.solis_rep,
                    lang.t("Железный Доминион", "Iron Dominion"),
                    dom_st,
                    dip.dominion_rep,
                    lang.t("Присяга", "Sworn"),
                    sworn_lbl,
                    lang.t("Захвачено крепостей", "Captured"),
                    dip.settlements_captured,
                    lang.t("Золото", "Gold"),
                    world.player.gold,
                )),
                text_font(13.5),
                TextColor(Color::srgb(0.88, 0.93, 0.98)),
            ));

            if let Some(idx) = world.nearby_any_settlement() {
                let s = &world.settlements[idx];
                let owner_lbl = if s.owner == StateId::KingdomOfSolis {
                    lang.t("Королевство Солис", "Kingdom of Solis")
                } else {
                    lang.t("Железный Доминион", "Iron Dominion")
                };
                let shard_claimed = world.shard.location != ShardLocation::SealedInDungeon;
                let greeting = DiplomacyState::governor_greeting(
                    &s.name,
                    s.owner,
                    dip.standing(s.owner),
                    shard_claimed,
                    is_ru,
                );

                root.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::all(Val::Px(12.0)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(8.0),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.10, 0.12, 0.18, 0.96)),
                ))
                .with_children(|panel| {
                    panel.spawn((
                        Text::new(format!("{} — [{}]", s.name, owner_lbl)),
                        text_font(15.0),
                        TextColor(Color::srgb(0.45, 0.88, 1.0)),
                    ));
                    panel.spawn((
                        Text::new(greeting),
                        text_font(13.5),
                        TextColor(Color::srgb(0.95, 0.94, 0.88)),
                    ));

                    panel
                        .spawn(Node {
                            flex_wrap: FlexWrap::Wrap,
                            column_gap: Val::Px(8.0),
                            row_gap: Val::Px(8.0),
                            ..default()
                        })
                        .with_children(|btns| {
                            spawn_action_button(
                                btns,
                                font,
                                lang.t("Заплатить дань (80з -> +20 реп.)", "Pay Tribute (80g -> +20 rep)"),
                                Color::srgb(0.56, 0.42, 0.14),
                                UiAction::PayTribute(s.owner),
                            );
                            spawn_action_button(
                                btns,
                                font,
                                lang.t("Передать 3 зерна (+15 реп.)", "Gift 3 Grain (+15 rep)"),
                                Color::srgb(0.22, 0.48, 0.28),
                                UiAction::GiftGrain(s.owner),
                            );
                            spawn_action_button(
                                btns,
                                font,
                                lang.t("Принести вассальную клятву (+100з)", "Pledge Vassalage (+100g)"),
                                Color::srgb(0.20, 0.38, 0.72),
                                UiAction::PledgeVassalage(s.owner),
                            );

                            let player_faction =
                                dip.sworn_faction.unwrap_or(StateId::KingdomOfSolis);
                            if s.owner != player_faction {
                                spawn_action_button(
                                    btns,
                                    font,
                                    lang.t(
                                        "НАЧАТЬ ШТУРМ / ОСАДУ!",
                                        "LAY SIEGE / ASSAULT!",
                                    ),
                                    Color::srgb(0.78, 0.14, 0.14),
                                    UiAction::StartSiege(idx),
                                );
                            }
                        });
                });
            } else {
                root.spawn((
                    Text::new(lang.t(
                        "Подойдите к любому городу, деревне или крепости (Солиса или Доминиона), чтобы поговорить с наместником, улучшить отношения или начать штурм крепости!",
                        "Approach any city, village, or fortress (Solis or Dominion) to speak with its governor, conduct diplomacy, or lay siege!",
                    )),
                    text_font(13.5),
                    TextColor(Color::srgb(0.80, 0.84, 0.90)),
                ));
            }
        });
}

/// Mount & Blade: Warband style bottom-center parchment & bronze clickable toolbar on the World Map.
pub fn spawn_world_toolbar<M: Component>(
    commands: &mut Commands,
    font: &Handle<Font>,
    lang: Language,
    scene_marker: M,
) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(10.0),
                left: Val::Percent(18.0),
                padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                column_gap: Val::Px(7.0),
                align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(2.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.14, 0.12, 0.09, 0.94)),
            BorderColor(Color::srgb(0.74, 0.60, 0.28)),
            scene_marker,
        ))
        .with_children(|bar| {
            spawn_action_button(
                bar,
                font,
                lang.t("Персонаж [I]", "Hero [I]"),
                Color::srgb(0.28, 0.22, 0.14),
                UiAction::OpenInventory,
            );
            spawn_action_button(
                bar,
                font,
                lang.t("Армия [U]", "Army [U]"),
                Color::srgb(0.22, 0.28, 0.20),
                UiAction::OpenArmy,
            );
            spawn_action_button(
                bar,
                font,
                lang.t("Рынок [T]", "Market [T]"),
                Color::srgb(0.34, 0.26, 0.14),
                UiAction::OpenMarket,
            );
            spawn_action_button(
                bar,
                font,
                lang.t("Дипломатия [G]", "Diplomacy [G]"),
                Color::srgb(0.36, 0.18, 0.16),
                UiAction::OpenDiplomacy,
            );
            spawn_action_button(
                bar,
                font,
                lang.t("Настройки [O]", "Settings [O]"),
                Color::srgb(0.22, 0.22, 0.26),
                UiAction::OpenSettings,
            );
            spawn_action_button(
                bar,
                font,
                lang.t("Сохр. [F9]", "Save [F9]"),
                Color::srgb(0.18, 0.30, 0.28),
                UiAction::QuickSave,
            );
            spawn_action_button(
                bar,
                font,
                &format!("{} [L]", lang.code()),
                Color::srgb(0.20, 0.26, 0.36),
                UiAction::ToggleLanguage,
            );
        });
}

/// Titan Quest × Warband styled Main Menu overlay over the live 3D world diorama.
pub fn spawn_main_menu_ui<M: Component>(
    commands: &mut Commands,
    font: &Handle<Font>,
    lang: Language,
    has_save: bool,
    scene_marker: M,
) {
    let text_font = |size: f32| TextFont {
        font: font.clone(),
        font_size: size,
        ..default()
    };

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Percent(18.0),
                left: Val::Percent(29.0),
                width: Val::Percent(42.0),
                padding: UiRect::all(Val::Px(24.0)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(14.0),
                border: UiRect::all(Val::Px(3.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.10, 0.09, 0.07, 0.93)),
            BorderColor(Color::srgb(0.78, 0.64, 0.30)),
            scene_marker,
        ))
        .with_children(|root| {
            root.spawn((
                Text::new(lang.t("EYDORA", "EYDORA")),
                text_font(36.0),
                TextColor(Color::srgb(0.98, 0.86, 0.42)),
            ));
            root.spawn((
                Text::new(lang.t(
                    "РАСКОЛОТАЯ БОЖЕСТВЕННОСТЬ  •  v0.12",
                    "SHATTERED DIVINITY  •  v0.12",
                )),
                text_font(15.0),
                TextColor(Color::srgb(0.84, 0.80, 0.70)),
            ));
            root.spawn((
                Text::new(lang.t(
                    "Земли Изгнанников — 3D Action-RPG и тактическая песочница",
                    "The Exile Lands — 3D Action-RPG & Tactical Sandbox",
                )),
                text_font(13.0),
                TextColor(Color::srgb(0.68, 0.72, 0.76)),
            ));

            root.spawn(Node {
                width: Val::Percent(76.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0),
                margin: UiRect::top(Val::Px(8.0)),
                ..default()
            })
            .with_children(|btns| {
                spawn_action_button(
                    btns,
                    font,
                    lang.t("НОВАЯ ИГРА (СОЗДАНИЕ ГЕРОЯ)", "NEW GAME (CREATE HERO)"),
                    Color::srgb(0.22, 0.42, 0.24),
                    UiAction::MenuNewGame,
                );
                if has_save {
                    spawn_action_button(
                        btns,
                        font,
                        lang.t("ПРОДОЛЖИТЬ СОХРАНЕНИЕ", "CONTINUE SAVED GAME"),
                        Color::srgb(0.24, 0.36, 0.56),
                        UiAction::MenuContinue,
                    );
                }
                spawn_action_button(
                    btns,
                    font,
                    &format!("{}: {} [L]", lang.t("Язык", "Language"), lang.code()),
                    Color::srgb(0.32, 0.26, 0.16),
                    UiAction::ToggleLanguage,
                );
                spawn_action_button(
                    btns,
                    font,
                    lang.t("ВЫХОД ИЗ ИГРЫ", "EXIT TO DESKTOP"),
                    Color::srgb(0.46, 0.18, 0.16),
                    UiAction::MenuExit,
                );
            });
        });
}

/// Character Creation & Origin Selection screen (3 playable Hero Origins with distinct gear & armies).
pub fn spawn_character_create_ui<M: Component>(
    commands: &mut Commands,
    font: &Handle<Font>,
    icons: &UiIcons,
    lang: Language,
    scene_marker: M,
) {
    let text_font = |size: f32| TextFont {
        font: font.clone(),
        font_size: size,
        ..default()
    };

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Percent(10.0),
                left: Val::Percent(8.0),
                width: Val::Percent(84.0),
                padding: UiRect::all(Val::Px(20.0)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(14.0),
                border: UiRect::all(Val::Px(3.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.10, 0.09, 0.07, 0.95)),
            BorderColor(Color::srgb(0.78, 0.64, 0.30)),
            scene_marker,
        ))
        .with_children(|root| {
            root.spawn(Node {
                width: Val::Percent(100.0),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|hdr| {
                hdr.spawn((
                    Text::new(lang.t(
                        "СОЗДАНИЕ ГЕРОЯ — ВЫБЕРИТЕ ПРЕДЫСТОРИЮ",
                        "HERO CREATION — CHOOSE YOUR ORIGIN",
                    )),
                    text_font(20.0),
                    TextColor(Color::srgb(0.98, 0.86, 0.42)),
                ));
                spawn_action_button(
                    hdr,
                    font,
                    lang.t("Назад в меню", "Back to Menu"),
                    Color::srgb(0.44, 0.22, 0.20),
                    UiAction::MenuBackToMain,
                );
            });

            root.spawn(Node {
                width: Val::Percent(100.0),
                column_gap: Val::Px(14.0),
                ..default()
            })
            .with_children(|cards| {
                let origins = [
                    (
                        HeroOrigin::SolisKnight,
                        icons.armor_plate.clone(),
                        lang.t("РЫЦАРЬ СОЛИСА", "SOLIS KNIGHT"),
                        Color::srgb(0.42, 0.78, 1.0),
                        lang.t(
                            "Ветеран королевской гвардии.\n\n• Экипировка: Клинок Солиса, Кольчуга, Каплевидный щит\n• Отряд: 4 Щитоносца, 2 Рыцаря, 2 Лучника\n• Навыки: Воин Ур. 2, Полководец Ур. 1\n• Фракция: Присяга Солису (+45), 280 золота",
                            "Veteran of the royal guard.\n\n• Gear: Solis Blade, Chain Hauberk, Kite Shield\n• Army: 4 Shieldbearers, 2 Knights, 2 Archers\n• Skills: Warrior Lv.2, Warlord Lv.1\n• Faction: Sworn to Solis (+45), 280 gold",
                        ),
                    ),
                    (
                        HeroOrigin::StormAcolyte,
                        icons.shard_storm.clone(),
                        lang.t("МАГ БУРИ", "STORM ACOLYTE"),
                        Color::srgb(0.32, 0.96, 1.0),
                        lang.t(
                            "Искатель древних Осколков.\n\n• Экипировка: Рунная сабля, Гамбезон, 2 Зелья\n• Отряд: 3 Мага Бури, 3 Лучника, 2 Ополченца\n• Навыки: Буревестник Ур. 2, Полководец Ур. 1\n• Фракция: Свободный (+15/-20), 260 золота",
                            "Seeker of ancient Divine Shards.\n\n• Gear: Runed Saber, Gambeson, 2 Potions\n• Army: 3 Storm Mages, 3 Archers, 2 Militia\n• Skills: Stormbringer Lv.2, Warlord Lv.1\n• Faction: Independent (+15/-20), 260 gold",
                        ),
                    ),
                    (
                        HeroOrigin::FreeCaptain,
                        icons.sword_common.clone(),
                        lang.t("ВОЛЬНЫЙ КАПИТАН", "FREE CAPTAIN"),
                        Color::srgb(0.98, 0.80, 0.34),
                        lang.t(
                            "Командир наёмников и купцов.\n\n• Экипировка: Широкий меч, Кожаная броня, Баклер\n• Отряд: 3 Копейщика, 3 Всадника, 2 Арбалетчика\n• Навыки: Полководец Ур. 2, Воин Ур. 1\n• Фракция: Нейтрален (+10/+10), 440 зол. + 6 Зерна",
                            "Mercenary captain and trader.\n\n• Gear: Broadsword, Leather Vest, Buckler\n• Army: 3 Spearmen, 3 Cavalry, 2 Crossbowmen\n• Skills: Warlord Lv.2, Warrior Lv.1\n• Faction: Neutral (+10/+10), 440 gold + 6 Grain",
                        ),
                    ),
                ];

                for (origin, icon, title, title_col, desc) in origins {
                    cards
                        .spawn((
                            Node {
                                width: Val::Percent(33.3),
                                padding: UiRect::all(Val::Px(14.0)),
                                flex_direction: FlexDirection::Column,
                                justify_content: JustifyContent::SpaceBetween,
                                row_gap: Val::Px(12.0),
                                border: UiRect::all(Val::Px(2.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.15, 0.13, 0.10, 0.96)),
                            BorderColor(Color::srgb(0.70, 0.56, 0.26)),
                        ))
                        .with_children(|card| {
                            card.spawn(Node {
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(10.0),
                                ..default()
                            })
                            .with_children(|top| {
                                top.spawn(Node {
                                    align_items: AlignItems::Center,
                                    column_gap: Val::Px(10.0),
                                    ..default()
                                })
                                .with_children(|hdr| {
                                    hdr.spawn((
                                        ImageNode::new(icon),
                                        Node {
                                            width: Val::Px(42.0),
                                            height: Val::Px(42.0),
                                            ..default()
                                        },
                                    ));
                                    hdr.spawn((
                                        Text::new(title),
                                        text_font(16.5),
                                        TextColor(title_col),
                                    ));
                                });
                                top.spawn((
                                    Text::new(desc),
                                    text_font(13.0),
                                    TextColor(Color::srgb(0.90, 0.88, 0.82)),
                                ));
                            });

                            spawn_action_button(
                                card,
                                font,
                                lang.t("НАЧАТЬ ПОХОД", "BEGIN CAMPAIGN"),
                                Color::srgb(0.20, 0.44, 0.24),
                                UiAction::StartOrigin(origin),
                            );
                        });
                }
            });
        });
}
