//! The fixed attack profiles used by the Borg's device and equipment routes.

use crate::borg_headers::borg_fight_attack_h::*;
use crate::borg_headers::borg_magic_h::*;
use crate::borg_item_activation::ActivationIds;
use crate::borg_item_val::ItemValState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    Staff(i32),
    Wand(i32),
    Rod(i32),
    Ring(i32),
    DragonArmour(i32),
    Activation { id: i32, aimed: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Attack {
    pub source: Source,
    pub radius: i32,
    pub damage: i32,
    pub effect: u32,
}

pub(crate) fn fixed_device(id: u32, iv: &ItemValState, act: &ActivationIds) -> Option<Attack> {
    use Source::*;

    let profile = |source, radius, damage, effect| Attack {
        source,
        radius,
        damage,
        effect,
    };
    Some(match id {
        BF_ROD_SLOW_MONSTER => profile(Rod(iv.sv_rod_slow_monster), 0, 10, BORG_ATTACK_OLD_SLOW),
        BF_ROD_SLEEP_MONSTER => profile(Rod(iv.sv_rod_sleep_monster), 0, 10, BORG_ATTACK_OLD_SLEEP),
        BF_ROD_ELEC_BOLT => profile(
            Rod(iv.sv_rod_elec_bolt),
            -1,
            6 * (6 + 1) / 2,
            BORG_ATTACK_ELEC,
        ),
        BF_ROD_COLD_BOLT => profile(
            Rod(iv.sv_rod_cold_bolt),
            0,
            12 * (8 + 1) / 2,
            BORG_ATTACK_COLD,
        ),
        BF_ROD_ACID_BOLT => profile(
            Rod(iv.sv_rod_acid_bolt),
            0,
            12 * (8 + 1) / 2,
            BORG_ATTACK_ACID,
        ),
        BF_ROD_FIRE_BOLT => profile(
            Rod(iv.sv_rod_fire_bolt),
            0,
            12 * (8 + 1) / 2,
            BORG_ATTACK_FIRE,
        ),
        BF_ROD_LIGHT_BEAM => profile(
            Rod(iv.sv_rod_light),
            -1,
            6 * (8 + 1) / 2,
            BORG_ATTACK_LIGHT_WEAK,
        ),
        BF_ROD_DRAIN_LIFE => profile(Rod(iv.sv_rod_drain_life), 0, 150, BORG_ATTACK_OLD_DRAIN),
        BF_ROD_ELEC_BALL => profile(Rod(iv.sv_rod_elec_ball), 2, 64, BORG_ATTACK_ELEC),
        BF_ROD_COLD_BALL => profile(Rod(iv.sv_rod_cold_ball), 2, 100, BORG_ATTACK_COLD),
        BF_ROD_ACID_BALL => profile(Rod(iv.sv_rod_acid_ball), 2, 120, BORG_ATTACK_ACID),
        BF_ROD_FIRE_BALL => profile(Rod(iv.sv_rod_fire_ball), 2, 144, BORG_ATTACK_FIRE),
        BF_WAND_MAGIC_MISSILE => profile(
            Wand(iv.sv_wand_magic_missile),
            0,
            3 * (4 + 1) / 2,
            BORG_ATTACK_MISSILE,
        ),
        BF_WAND_SLOW_MONSTER => profile(Wand(iv.sv_wand_slow_monster), 0, 10, BORG_ATTACK_OLD_SLOW),
        BF_WAND_HOLD_MONSTER => {
            profile(Wand(iv.sv_wand_hold_monster), 0, 10, BORG_ATTACK_OLD_SLEEP)
        }
        BF_WAND_FEAR_MONSTER => profile(
            Wand(iv.sv_wand_fear_monster),
            0,
            2 * (6 + 1) / 2,
            BORG_ATTACK_TURN_ALL,
        ),
        BF_WAND_CONFUSE_MONSTER => profile(
            Wand(iv.sv_wand_confuse_monster),
            0,
            2 * (6 + 1) / 2,
            BORG_ATTACK_OLD_CONF,
        ),
        BF_WAND_ELEC_BOLT => profile(
            Wand(iv.sv_wand_elec_bolt),
            -1,
            6 * (6 + 1) / 2,
            BORG_ATTACK_ELEC,
        ),
        BF_WAND_COLD_BOLT => profile(
            Wand(iv.sv_wand_cold_bolt),
            0,
            12 * (8 + 1) / 2,
            BORG_ATTACK_COLD,
        ),
        BF_WAND_ACID_BOLT => profile(
            Wand(iv.sv_wand_acid_bolt),
            0,
            5 * (8 + 1) / 2,
            BORG_ATTACK_ACID,
        ),
        BF_WAND_FIRE_BOLT => profile(
            Wand(iv.sv_wand_fire_bolt),
            0,
            12 * (8 + 1) / 2,
            BORG_ATTACK_FIRE,
        ),
        BF_WAND_LIGHT_BEAM => profile(
            Wand(iv.sv_wand_light),
            -1,
            6 * (8 + 1) / 2,
            BORG_ATTACK_LIGHT_WEAK,
        ),
        BF_WAND_STINKING_CLOUD => profile(Wand(iv.sv_wand_stinking_cloud), 2, 12, BORG_ATTACK_POIS),
        BF_WAND_ELEC_BALL => profile(Wand(iv.sv_wand_elec_ball), 2, 64, BORG_ATTACK_ELEC),
        BF_WAND_COLD_BALL => profile(Wand(iv.sv_wand_cold_ball), 2, 100, BORG_ATTACK_COLD),
        BF_WAND_ACID_BALL => profile(Wand(iv.sv_wand_acid_ball), 2, 120, BORG_ATTACK_ACID),
        BF_WAND_FIRE_BALL => profile(Wand(iv.sv_wand_fire_ball), 2, 144, BORG_ATTACK_FIRE),
        BF_WAND_DRAGON_COLD => profile(Wand(iv.sv_wand_dragon_cold), 3, 160, BORG_ATTACK_COLD),
        BF_WAND_DRAGON_FIRE => profile(Wand(iv.sv_wand_dragon_fire), 3, 200, BORG_ATTACK_FIRE),
        BF_WAND_ANNIHILATION => {
            profile(Wand(iv.sv_wand_annihilation), 0, 250, BORG_ATTACK_OLD_DRAIN)
        }
        BF_WAND_DRAIN_LIFE => profile(Wand(iv.sv_wand_drain_life), 0, 150, BORG_ATTACK_OLD_DRAIN),
        BF_WAND_WONDER => profile(Wand(iv.sv_wand_wonder), 0, 35, BORG_ATTACK_MISSILE),
        BF_STAFF_SLEEP_MONSTERS => profile(
            Staff(iv.sv_staff_sleep_monsters),
            10,
            60,
            BORG_ATTACK_OLD_SLEEP,
        ),
        BF_STAFF_SLOW_MONSTERS => profile(
            Staff(iv.sv_staff_slow_monsters),
            10,
            60,
            BORG_ATTACK_OLD_SLOW,
        ),
        BF_STAFF_DISPEL_EVIL => profile(
            Staff(iv.sv_staff_dispel_evil),
            10,
            60,
            BORG_ATTACK_DISP_EVIL,
        ),
        BF_STAFF_POWER => profile(Staff(iv.sv_staff_power), 10, 120, BORG_ATTACK_TURN_ALL),
        BF_ACT_FIRE_BOLT => profile(
            Activation {
                id: act.fire_bolt,
                aimed: true,
            },
            0,
            9 * (8 + 1) / 2,
            BORG_ATTACK_FIRE,
        ),
        BF_ACT_FIRE_BALL72 => profile(
            Activation {
                id: act.fire_ball72,
                aimed: true,
            },
            2,
            72,
            BORG_ATTACK_FIRE,
        ),
        BF_ACT_FIRE_BALL => profile(
            Activation {
                id: act.fire_ball,
                aimed: true,
            },
            2,
            144,
            BORG_ATTACK_FIRE,
        ),
        BF_ACT_COLD_BOLT => profile(
            Activation {
                id: act.cold_bolt,
                aimed: true,
            },
            0,
            6 * (8 + 1) / 2,
            BORG_ATTACK_COLD,
        ),
        BF_ACT_COLD_BALL50 => profile(
            Activation {
                id: act.cold_ball50,
                aimed: true,
            },
            2,
            50,
            BORG_ATTACK_COLD,
        ),
        BF_ACT_COLD_BOLT2 => profile(
            Activation {
                id: act.cold_bolt2,
                aimed: true,
            },
            0,
            12 * (8 + 1) / 2,
            BORG_ATTACK_COLD,
        ),
        BF_ACT_COLD_BALL100 => profile(
            Activation {
                id: act.cold_ball100,
                aimed: true,
            },
            2,
            100,
            BORG_ATTACK_COLD,
        ),
        BF_ACT_ELEC_BOLT => profile(
            Activation {
                id: act.elec_bolt,
                aimed: true,
            },
            -1,
            6 * (6 + 1) / 2,
            BORG_ATTACK_ELEC,
        ),
        BF_ACT_STINKING_CLOUD => profile(
            Activation {
                id: act.stinking_cloud,
                aimed: true,
            },
            2,
            12,
            BORG_ATTACK_POIS,
        ),
        BF_ACT_DRAIN_LIFE2 => profile(
            Activation {
                id: act.drain_life2,
                aimed: true,
            },
            0,
            120,
            BORG_ATTACK_OLD_DRAIN,
        ),
        BF_ACT_CONFUSE2 => profile(
            Activation {
                id: act.confuse2,
                aimed: true,
            },
            0,
            20,
            BORG_ATTACK_OLD_CONF,
        ),
        BF_ACT_DRAIN_LIFE1 => profile(
            Activation {
                id: act.drain_life1,
                aimed: true,
            },
            0,
            90,
            BORG_ATTACK_OLD_DRAIN,
        ),
        BF_ACT_ARROW => profile(
            Activation {
                id: act.arrow,
                aimed: true,
            },
            0,
            150,
            BORG_ATTACK_MISSILE,
        ),
        BF_ACT_MISSILE => profile(
            Activation {
                id: act.missile,
                aimed: true,
            },
            0,
            3 * (4 + 1) / 2,
            BORG_ATTACK_MISSILE,
        ),
        BF_ACT_ACID_BOLT => profile(
            Activation {
                id: act.acid_bolt,
                aimed: true,
            },
            0,
            5 * (8 + 1) / 2,
            BORG_ATTACK_ACID,
        ),
        BF_ACT_MANA_BOLT => profile(
            Activation {
                id: act.mana_bolt,
                aimed: true,
            },
            0,
            (12 * (8 + 1)) / 2,
            BORG_ATTACK_MANA,
        ),
        BF_ACT_STAR_BALL => profile(
            Activation {
                id: act.star_ball,
                aimed: true,
            },
            3,
            150,
            BORG_ATTACK_ELEC,
        ),
        BF_ACT_STARLIGHT2 => profile(
            Activation {
                id: act.starlight2,
                aimed: false,
            },
            7,
            (10 * (8 + 1)) / 2,
            BORG_ATTACK_LIGHT,
        ),
        BF_ACT_STARLIGHT => profile(
            Activation {
                id: act.starlight,
                aimed: false,
            },
            7,
            (6 * (8 + 1)) / 2,
            BORG_ATTACK_LIGHT,
        ),
        BF_ACT_MON_SLOW => profile(
            Activation {
                id: act.mon_slow,
                aimed: true,
            },
            0,
            20,
            BORG_ATTACK_OLD_SLOW,
        ),
        BF_ACT_MON_CONFUSE => profile(
            Activation {
                id: act.mon_confuse,
                aimed: true,
            },
            0,
            2 * (6 + 1) / 2,
            BORG_ATTACK_OLD_CONF,
        ),
        BF_ACT_SLEEP_ALL => profile(
            Activation {
                id: act.sleep_all,
                aimed: true,
            },
            0,
            60,
            BORG_ATTACK_OLD_SLEEP,
        ),
        BF_ACT_FEAR_MONSTER => profile(
            Activation {
                id: act.mon_scare,
                aimed: true,
            },
            0,
            2 * (6 + 1) / 2,
            BORG_ATTACK_TURN_ALL,
        ),
        BF_ACT_LIGHT_BEAM => profile(
            Activation {
                id: act.light_line,
                aimed: true,
            },
            -1,
            6 * (8 + 1) / 2,
            BORG_ATTACK_LIGHT_WEAK,
        ),
        BF_ACT_DRAIN_LIFE3 => profile(
            Activation {
                id: act.drain_life3,
                aimed: true,
            },
            0,
            150,
            BORG_ATTACK_OLD_DRAIN,
        ),
        BF_ACT_DRAIN_LIFE4 => profile(
            Activation {
                id: act.drain_life4,
                aimed: true,
            },
            0,
            250,
            BORG_ATTACK_OLD_DRAIN,
        ),
        BF_ACT_ELEC_BALL => profile(
            Activation {
                id: act.elec_ball,
                aimed: true,
            },
            2,
            64,
            BORG_ATTACK_ELEC,
        ),
        BF_ACT_ELEC_BALL2 => profile(
            Activation {
                id: act.elec_ball2,
                aimed: true,
            },
            2,
            250,
            BORG_ATTACK_ELEC,
        ),
        BF_ACT_ACID_BOLT2 => profile(
            Activation {
                id: act.acid_bolt2,
                aimed: true,
            },
            0,
            10 * (8 + 1) / 2,
            BORG_ATTACK_ACID,
        ),
        BF_ACT_ACID_BOLT3 => profile(
            Activation {
                id: act.acid_bolt3,
                aimed: true,
            },
            0,
            12 * (8 + 1) / 2,
            BORG_ATTACK_ACID,
        ),
        BF_ACT_ACID_BALL => profile(
            Activation {
                id: act.acid_ball,
                aimed: true,
            },
            2,
            120,
            BORG_ATTACK_ACID,
        ),
        BF_ACT_COLD_BALL160 => profile(
            Activation {
                id: act.cold_ball160,
                aimed: true,
            },
            2,
            160,
            BORG_ATTACK_COLD,
        ),
        BF_ACT_COLD_BALL2 => profile(
            Activation {
                id: act.cold_ball2,
                aimed: true,
            },
            2,
            200,
            BORG_ATTACK_COLD,
        ),
        BF_ACT_FIRE_BALL2 => profile(
            Activation {
                id: act.fire_ball2,
                aimed: true,
            },
            2,
            120,
            BORG_ATTACK_FIRE,
        ),
        BF_ACT_FIRE_BALL200 => profile(
            Activation {
                id: act.fire_ball200,
                aimed: true,
            },
            2,
            200,
            BORG_ATTACK_FIRE,
        ),
        BF_ACT_FIRE_BOLT2 => profile(
            Activation {
                id: act.fire_bolt2,
                aimed: true,
            },
            0,
            12 * (8 + 1) / 2,
            BORG_ATTACK_FIRE,
        ),
        BF_ACT_FIRE_BOLT3 => profile(
            Activation {
                id: act.fire_bolt3,
                aimed: true,
            },
            0,
            16 * (8 + 1) / 2,
            BORG_ATTACK_FIRE,
        ),
        BF_ACT_DISPEL_EVIL60 => profile(
            Activation {
                id: act.dispel_evil60,
                aimed: false,
            },
            10,
            60,
            BORG_ATTACK_DISP_EVIL,
        ),
        BF_ACT_DISPEL_UNDEAD => profile(
            Activation {
                id: act.dispel_undead,
                aimed: false,
            },
            10,
            60,
            BORG_ATTACK_DISP_UNDEAD,
        ),
        BF_ACT_DISPEL_ALL => profile(
            Activation {
                id: act.dispel_all,
                aimed: false,
            },
            10,
            60,
            BORG_ATTACK_DISP_ALL,
        ),
        BF_ACT_LOSSLOW => profile(
            Activation {
                id: act.losslow,
                aimed: false,
            },
            10,
            20,
            BORG_ATTACK_OLD_SLOW,
        ),
        BF_ACT_LOSSLEEP => profile(
            Activation {
                id: act.lossleep,
                aimed: false,
            },
            10,
            20,
            BORG_ATTACK_OLD_SLEEP,
        ),
        BF_ACT_LOSCONF => profile(
            Activation {
                id: act.losconf,
                aimed: false,
            },
            10,
            5 + ((5 + 1) / 2),
            BORG_ATTACK_OLD_CONF,
        ),
        BF_ACT_WONDER => profile(
            Activation {
                id: act.wonder,
                aimed: true,
            },
            0,
            5 + ((5 + 1) / 2),
            BORG_ATTACK_MISSILE,
        ),
        BF_ACT_RING_ACID => profile(
            Activation {
                id: act.ring_acid,
                aimed: true,
            },
            2,
            70,
            BORG_ATTACK_ACID,
        ),
        BF_ACT_RING_FIRE => profile(
            Activation {
                id: act.ring_flames,
                aimed: true,
            },
            2,
            80,
            BORG_ATTACK_FIRE,
        ),
        BF_ACT_RING_ICE => profile(
            Activation {
                id: act.ring_ice,
                aimed: true,
            },
            2,
            75,
            BORG_ATTACK_ICE,
        ),
        BF_ACT_RING_LIGHTNING => profile(
            Activation {
                id: act.ring_lightning,
                aimed: true,
            },
            2,
            85,
            BORG_ATTACK_ELEC,
        ),
        BF_ACT_DRAGON_BLUE => profile(
            Activation {
                id: act.dragon_blue,
                aimed: true,
            },
            2,
            150,
            BORG_ATTACK_ELEC,
        ),
        BF_ACT_DRAGON_GREEN => profile(
            Activation {
                id: act.dragon_green,
                aimed: true,
            },
            2,
            150,
            BORG_ATTACK_POIS,
        ),
        BF_ACT_DRAGON_RED => profile(
            Activation {
                id: act.dragon_red,
                aimed: true,
            },
            2,
            200,
            BORG_ATTACK_FIRE,
        ),
        BF_ACT_DRAGON_GOLD => profile(
            Activation {
                id: act.dragon_gold,
                aimed: true,
            },
            2,
            150,
            BORG_ATTACK_SOUND,
        ),
        BF_ACT_DRAGON_POWER => profile(
            Activation {
                id: act.dragon_power,
                aimed: true,
            },
            2,
            300,
            BORG_ATTACK_MISSILE,
        ),
        BF_RING_ACID => profile(Ring(iv.sv_ring_acid), 2, 70, BORG_ATTACK_ACID),
        BF_RING_FIRE => profile(Ring(iv.sv_ring_flames), 2, 80, BORG_ATTACK_FIRE),
        BF_RING_ICE => profile(Ring(iv.sv_ring_ice), 2, 75, BORG_ATTACK_ICE),
        BF_RING_LIGHTNING => profile(Ring(iv.sv_ring_lightning), 2, 85, BORG_ATTACK_ELEC),
        BF_DRAGON_BLUE => profile(DragonArmour(iv.sv_dragon_blue), 20, 150, BORG_ATTACK_ELEC),
        BF_DRAGON_WHITE => profile(DragonArmour(iv.sv_dragon_white), 20, 100, BORG_ATTACK_COLD),
        BF_DRAGON_BLACK => profile(DragonArmour(iv.sv_dragon_black), 20, 120, BORG_ATTACK_ACID),
        BF_DRAGON_GREEN => profile(DragonArmour(iv.sv_dragon_green), 20, 150, BORG_ATTACK_POIS),
        BF_DRAGON_RED => profile(DragonArmour(iv.sv_dragon_red), 2, 200, BORG_ATTACK_FIRE),
        BF_DRAGON_GOLD => profile(DragonArmour(iv.sv_dragon_gold), 20, 150, BORG_ATTACK_SOUND),
        BF_DRAGON_POWER => profile(
            DragonArmour(iv.sv_dragon_power),
            20,
            300,
            BORG_ATTACK_MISSILE,
        ),
        _ => return None,
    })
}

#[derive(Clone, Copy)]
pub(crate) enum SpellProjection {
    Aimed { radius: i32 },
    Dispel,
}

pub(crate) struct SpellAttack {
    pub spell: borg_spells,
    pub projection: SpellProjection,
    pub damage: i32,
    pub effect: u32,
}

pub(crate) fn fixed_spell(id: u32) -> Option<SpellAttack> {
    use SpellProjection::*;

    let profile = |spell, projection, damage, effect| SpellAttack {
        spell,
        projection,
        damage,
        effect,
    };
    Some(match id {
        BF_SPELL_SLOW_MONSTER => {
            profile(SLOW_MONSTER, Aimed { radius: 0 }, 10, BORG_ATTACK_OLD_SLOW)
        }
        BF_SPELL_CONFUSE_MONSTER => profile(
            CONFUSE_MONSTER,
            Aimed { radius: 0 },
            10,
            BORG_ATTACK_OLD_CONF,
        ),
        BF_SPELL_SLEEP_III => profile(MASS_SLEEP, Dispel, 10, BORG_ATTACK_OLD_SLEEP),
        BF_SPELL_STONE_TO_MUD => profile(
            TURN_STONE_TO_MUD,
            Aimed { radius: 0 },
            20 + (30 / 2),
            BORG_ATTACK_KILL_WALL,
        ),
        BF_SPELL_LIGHT_BEAM => profile(
            SPEAR_OF_LIGHT,
            Aimed { radius: -1 },
            6 * (8 + 1) / 2,
            BORG_ATTACK_LIGHT_WEAK,
        ),
        BF_SPELL_BLIND_CREATURE => profile(FRIGHTEN, Aimed { radius: 0 }, 10, BORG_ATTACK_TURN_ALL),
        BF_PRAYER_DISP_SPIRITS => profile(BANISH_SPIRITS, Dispel, 100, BORG_ATTACK_DISP_SPIRITS),
        _ => return None,
    })
}

#[derive(Clone, Copy)]
pub(crate) enum BreathSource {
    Activation(i32),
    DragonArmour(i32),
}

pub(crate) struct Breath {
    pub source: BreathSource,
    pub radius: i32,
    pub damage: i32,
    pub effects: &'static [u32],
}

pub(crate) fn selectable_breath(id: u32, iv: &ItemValState, act: &ActivationIds) -> Option<Breath> {
    use BreathSource::*;

    let profile = |source, radius, damage, effects| Breath {
        source,
        radius,
        damage,
        effects,
    };
    let multihued: &'static [u32] = &[
        BORG_ATTACK_ELEC,
        BORG_ATTACK_COLD,
        BORG_ATTACK_ACID,
        BORG_ATTACK_POIS,
        BORG_ATTACK_FIRE,
    ];
    let chaos: &'static [u32] = &[BORG_ATTACK_CHAOS, BORG_ATTACK_DISEN];
    let law: &'static [u32] = &[BORG_ATTACK_SOUND, BORG_ATTACK_SHARD];
    let balance: &'static [u32] = &[
        BORG_ATTACK_CHAOS,
        BORG_ATTACK_DISEN,
        BORG_ATTACK_SOUND,
        BORG_ATTACK_SHARD,
    ];
    let shining: &'static [u32] = &[BORG_ATTACK_LIGHT, BORG_ATTACK_DARK];
    Some(match id {
        BF_ACT_DRAGON_MULTIHUED => profile(Activation(act.dragon_multihued), 2, 250, multihued),
        BF_ACT_DRAGON_CHAOS => profile(Activation(act.dragon_chaos), 2, 220, chaos),
        BF_ACT_DRAGON_LAW => profile(Activation(act.dragon_law), 2, 220, law),
        BF_ACT_DRAGON_BALANCE => profile(Activation(act.dragon_balance), 2, 250, balance),
        BF_ACT_DRAGON_SHINING => profile(Activation(act.dragon_shining), 2, 200, shining),
        BF_DRAGON_MULTIHUED => profile(DragonArmour(iv.sv_dragon_multihued), 20, 250, multihued),
        BF_DRAGON_CHAOS => profile(DragonArmour(iv.sv_dragon_chaos), 20, 220, chaos),
        BF_DRAGON_LAW => profile(DragonArmour(iv.sv_dragon_law), 20, 220, law),
        BF_DRAGON_BALANCE => profile(DragonArmour(iv.sv_dragon_balance), 20, 250, balance),
        BF_DRAGON_SHINING => profile(DragonArmour(iv.sv_dragon_shining), 20, 200, shining),
        _ => return None,
    })
}
