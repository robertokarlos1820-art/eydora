//! Interactive Bevy UI panels for EYDORA MVP 0.1:
//! 1. Post-Battle / Post-Dungeon Loot Modal (choose per-item: Take / Leave / Take All)
//! 2. Two-column Character & Inventory Modal (clickable Equip / Unequip / Drink / Sell / Drop / Train Discipline)
//! Uses embedded open-source Roboto-Regular.ttf for crisp Cyrillic + Latin rendering.

use bevy::prelude::*;
use eydora_content::items::ItemSlot;
use eydora_simulation::{character::Discipline, world_map::WorldMapSim};

use crate::i18n::{
    class_title, format_item_stats, item_name, rarity_color, rarity_label, slot_label, Language,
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
}

pub fn spawn_loot_modal(
    commands: &mut Commands,
    font: &Handle<Font>,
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
            BackgroundColor(Color::srgba(0.05, 0.06, 0.10, 0.96)),
            BorderColor(Color::srgb(0.88, 0.72, 0.28)),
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
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.11, 0.13, 0.19, 0.95)),
                ))
                .with_children(|row| {
                    row.spawn(Node {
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
                            TextColor(Color::srgb(0.82, 0.86, 0.92)),
                        ));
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
            BackgroundColor(Color::srgba(0.05, 0.06, 0.10, 0.96)),
            BorderColor(Color::srgb(0.34, 0.58, 0.86)),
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
                    BackgroundColor(Color::srgba(0.09, 0.11, 0.16, 0.95)),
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

                    // Equipped slots
                    left.spawn((
                        Text::new(lang.t("НАДЕТАЯ ЭКИПИРОВКА:", "EQUIPPED GEAR:")),
                        text_font(13.5),
                        TextColor(Color::srgb(0.95, 0.84, 0.42)),
                    ));

                    for (slot, opt) in [
                        (ItemSlot::Weapon, &ch.equipped_weapon),
                        (ItemSlot::Armor, &ch.equipped_armor),
                        (ItemSlot::Shield, &ch.equipped_shield),
                    ] {
                        left.spawn((
                            Node {
                                width: Val::Percent(100.0),
                                padding: UiRect::all(Val::Px(7.0)),
                                justify_content: JustifyContent::SpaceBetween,
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.14, 0.16, 0.22, 0.95)),
                        ))
                        .with_children(|srow| {
                            if let Some(it) = opt {
                                srow.spawn(Node {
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
                                        text_font(13.5),
                                        TextColor(rarity_color(it.rarity)),
                                    ));
                                    info.spawn((
                                        Text::new(format_item_stats(lang, it)),
                                        text_font(12.0),
                                        TextColor(Color::srgb(0.78, 0.82, 0.88)),
                                    ));
                                });
                                spawn_action_button(
                                    srow,
                                    font,
                                    lang.t("Снять", "Unequip"),
                                    Color::srgb(0.42, 0.34, 0.24),
                                    UiAction::UnequipSlot(slot),
                                );
                            } else {
                                srow.spawn((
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
                    }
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
                    BackgroundColor(Color::srgba(0.09, 0.11, 0.16, 0.95)),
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
                                        padding: UiRect::all(Val::Px(7.0)),
                                        justify_content: JustifyContent::SpaceBetween,
                                        align_items: AlignItems::Center,
                                        column_gap: Val::Px(8.0),
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgba(0.14, 0.16, 0.22, 0.95)),
                                ))
                                .with_children(|irow| {
                                    irow.spawn(Node {
                                        flex_direction: FlexDirection::Column,
                                        ..default()
                                    })
                                    .with_children(|info| {
                                        info.spawn((
                                            Text::new(format!("{name} [{r_lbl}]")),
                                            text_font(13.5),
                                            TextColor(col),
                                        ));
                                        info.spawn((
                                            Text::new(stats),
                                            text_font(12.0),
                                            TextColor(Color::srgb(0.78, 0.82, 0.88)),
                                        ));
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
                padding: UiRect::axes(Val::Px(9.0), Val::Px(5.0)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(bg),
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
