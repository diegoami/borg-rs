//! A Borg state for engine-free tests (Track O, O7 and O9): sized by the
//! Borg's own set-up functions on a test knowledge table, as `borg_init`
//! sizes it in play, and given the live game values the boundary would
//! read, with nothing read from the engine.
//!
//! The table holds what these tests need of the game data: a Human and a
//! Warrior (p_race.txt, class.txt), the object bases' stack size, the
//! terrain's shop flags, and, generated from the game's sources
//! (`test_tables.rs`), the energy and stat tables and a few monster races;
//! it has no object kinds or spells.

use crate::headers::z_type_h::loc;
use crate::state::BorgState;

/// The game's brands as the knowledge table holds them, `(resist flag,
/// vulnerability flag, multiplier)` by the game's brand index
/// (brand.txt, read by the test `the_brand_table_is_the_games`).
pub(crate) fn brands() -> Vec<(i32, i32, i32)> {
    use crate::headers::list_mon_race_flags_h::{RF_HURT_COLD, RF_HURT_FIRE, RF_IM_ACID, RF_IM_COLD, RF_IM_ELEC, RF_IM_FIRE, RF_IM_POIS};
    let (acid, elec, fire, cold, pois) = (RF_IM_ACID as i32, RF_IM_ELEC as i32, RF_IM_FIRE as i32, RF_IM_COLD as i32, RF_IM_POIS as i32);
    let (hurt_fire, hurt_cold) = (RF_HURT_FIRE as i32, RF_HURT_COLD as i32);
    vec![
        (0, 0, 0),
        (pois, 0, 2),
        (cold, hurt_cold, 2),
        (fire, hurt_fire, 2),
        (elec, 0, 2),
        (acid, 0, 2),
        (pois, 0, 3),
        (cold, hurt_cold, 3),
        (fire, hurt_fire, 3),
        (elec, 0, 3),
        (acid, 0, 3),
    ]
}

/// A level 10 Human Warrior, unhurt, carrying nothing but a lit torch, in a
/// lit empty room on dungeon level 5, the Borg's settings at their
/// defaults, as `borg_think` leaves it for the dungeon think. Without food
/// (the test table has no object effects), caution sets the goal of
/// leaving the level to restock, which nothing here can reach.
pub(crate) fn warrior_in_a_room() -> BorgState {
    warrior_in_a_room_with(|_| {})
}

/// [`warrior_in_a_room`] with the game's live values changed by `change`
/// (the depth, a timed effect) before the Borg reads them.
pub(crate) fn warrior_in_a_room_with(change: impl FnOnce(&mut crate::game_view::GameView)) -> BorgState {
    warrior_in_a_room_knowing(|_| {}, change)
}

/// [`warrior_in_a_room_with`], with the test's knowledge table changed by
/// `learn` before it is installed (a race's flags, for example). The table
/// is installed once per test thread, so the first room of a test decides.
pub(crate) fn warrior_in_a_room_knowing(
    learn: impl FnOnce(&mut crate::knowledge::Knowledge),
    change: impl FnOnce(&mut crate::game_view::GameView),
) -> BorgState {
    let mut k = crate::knowledge::for_tests_table();
    let feats = crate::headers::cave_h::FEAT_MAX as usize;
    k.feat_shop = vec![false; feats];
    k.feat_shopnum = vec![0; feats];
    // The object kinds of the test table (test_tables.rs, from object.txt)
    // and one activation: index 0, a blank kind, which the unset kind and
    // activation ids (`st.item_val`, `st.act`) name until the item tables
    // are read from the game (borg_init_item_val and
    // borg_init_item_activation, set-up code that reads the engine); the
    // torch's kind is 1, an index no unset id names.
    k.kinds = crate::test_tables::kinds();
    k.z.k_max = k.kinds.len() as u16;
    // The stores (terrain.txt, constants.txt), as the store tests visit them
    k.z.store_max = crate::test_tables::STORE_MAX;
    k.z.store_inven_max = crate::test_tables::STORE_INVEN_MAX;
    k.z.act_max = 1;
    // The game's brands (brand.txt), at the indices the game gives them:
    // the file lists them strongest first and the game numbers them from
    // the end of the file, index 0 the blank brand
    // ((resist flag, vulnerability flag, multiplier), `the_brand_table_is_the_games`)
    k.brands = brands();
    k.z.brand_max = k.brands.len() as u8;
    // The test races (monster.txt; index 0 the game's blank race, which
    // the unset unique ids, `st.borg.id`, name) and the game's tables.
    k.z.mon_blows_max = u16::from(crate::test_tables::MON_BLOWS_MAX);
    k.races = crate::test_tables::races(usize::from(k.z.mon_blows_max));
    k.z.r_max = k.races.len() as u16;
    k.extract_energy = crate::test_tables::EXTRACT_ENERGY;
    k.adj_dex_safe = crate::test_tables::ADJ_DEX_SAFE;
    k.adj_str_hold = crate::test_tables::ADJ_STR_HOLD;
    k.adj_str_blow = crate::test_tables::ADJ_STR_BLOW;
    k.food_levels = crate::test_tables::FOOD_LEVELS;
    // Every object base stacks to object_base.txt's default, 40 (TV_MAX 36)
    k.base_max_stack = vec![40; 36];
    // A Human (p_race.txt: no adjustments, no skills, no infravision) and a
    // Warrior (class.txt), at their places in the game's lists (0 and 0).
    // Skills in the game's order: disarm (physical, magical), device,
    // save, stealth, search, melee, bows, throwing, digging.
    k.player_races = vec![crate::knowledge::PlayerRace {
        ridx: crate::borg_types::PlayerRaceIdx(0),
        r_adj: [0; 5],
        r_skills: [0; 10],
        infra: 0,
        res_level: vec![0; crate::headers::object_h::ELEM_MAX as usize],
    }];
    k.classes = vec![crate::knowledge::PlayerClass {
        cidx: crate::borg_types::ClassIdx(0),
        name: b"Warrior".to_vec(),
        c_adj: [3, -2, -2, 2, 2],
        c_skills: [25, 20, 18, 18, 0, 10, 70, 55, 55, 0],
        x_skills: [15, 10, 7, 10, 0, 12, 45, 45, 45, 0],
        max_attacks: 6,
        min_weight: 30,
        att_multiply: 5,
        ..Default::default()
    }];
    learn(&mut k);
    crate::knowledge::install(k);
    let mut st = BorgState::default();
    // The settings at their defaults (borg.txt read nothing)
    st.core.cfg = crate::borg_init::BORG_SETTINGS.iter().map(|s| s.default_value).collect();
    crate::borg_trait::borg_trait_init(&mut st);
    // borg_init_flow_kill's arrays (its dead-unique seeding reads the
    // engine; no unique is dead here)
    let r_max = usize::from(crate::knowledge::z_info().r_max);
    st.kills.cnt = 0;
    st.kills.nxt = 1;
    st.kills.kills = vec![crate::borg_flow_kill::BorgKill::BLANK; crate::borg_flow_kill::KILLS_MAX];
    st.kills.race_count = vec![0; r_max];
    st.kills.race_death = vec![0; r_max];
    crate::borg_cave::borg_init_cave(&mut st);
    crate::borg_flow::borg_init_flow(&mut st);
    crate::borg_flow_take::borg_init_flow_take(&mut st);
    crate::borg_item::borg_init_item(&mut st);
    crate::borg_update::borg_init_update(&mut st);
    // borg_init_store's empty stores (its check of the home's terrain reads
    // the shop features, which the test table leaves out)
    let shops = || -> Vec<crate::borg_store::BorgShop> {
        (0..crate::test_tables::STORE_MAX)
            .map(|_| crate::borg_store::BorgShop {
                ware: vec![crate::borg_item::blank_item(); usize::from(crate::test_tables::STORE_INVEN_MAX)],
            })
            .collect()
    };
    st.store.shops = shops();
    st.store.safe_shops = shops();
    crate::borg_store_sell::borg_init_store_sell(&mut st);
    let mut view = level_view();
    change(&mut view);
    st.game = crate::game_view::LiveGame::known(view);
    // The panel count, as borg_update computes it from the level and the
    // terminal, and the detection arrays it sizes
    let (width, height) = st.game.cave_size();
    let (pw, ph) = (crate::borg_cave_util::borg_panel_wid(&st.game), crate::borg_cave_util::borg_panel_hgt(&st.game));
    st.borg.panels.x = if width > pw { ((width - pw) * 2) / pw + 1 } else { 1 };
    st.borg.panels.y = if height > ph { ((height - ph) * 2) / ph + 1 } else { 1 };
    crate::borg_update::borg_alloc_detection(&mut st);
    room(&mut st);
    light_a_torch(&mut st);
    // borg_update's last word: the danger the Borg avoids is its current hit
    // points (borg_update.rs, `avoidance = tr(BI_CURHP)`)
    st.borg.avoidance = st.game.notice().chp;
    // The Borg's clock: 1000 turns on this level (and since every other
    // time it records, which all start at 0)
    st.borg.time.now = 1000;
    snapshot(&mut st);
    think_before_dungeon(&mut st);
    st
}

/// The end of the update's item read (`borg_find_all_items`): the items
/// copied into `safe_items`, which a trial restores an item from, and the
/// stores into `safe_shops` (`borg_notice_store`'s copy). A test that
/// changes the pack or a store calls it, then [`think_before_dungeon`].
pub(crate) fn snapshot(st: &mut BorgState) {
    let n = crate::borg_item::quiver_end() as usize;
    let items = st.items.items[..n].to_vec();
    st.items.safe_items[..n].copy_from_slice(&items);
    let crate::borg_store::StoreState { shops, safe_shops } = &mut st.store;
    for (safe, shop) in safe_shops.iter_mut().zip(shops.iter()) {
        safe.ware.copy_from_slice(&shop.ware);
    }
}

/// What `borg_think` does before the dungeon think, after the update:
/// examine the equipment and inventory, then evaluate the power the
/// trials compare against (think_notice, think_power).
pub(crate) fn think_before_dungeon(st: &mut BorgState) {
    crate::borg_trait::borg_notice(st, true);
    st.borg.power = crate::borg_power::borg_power(st);
}

/// The live game values of a lit, empty floor level of the game's usual
/// size (198 x 66): no options set, no timed effects but food (fed), no
/// player flags.
pub(crate) fn level_view() -> crate::game_view::GameView {
    use crate::game_view::{GameView, Objects, Square, SquareFlags, Squares, TermGeometry};
    fn floor(_x: i32, _y: i32) -> Square {
        Square {
            flags: Some(SquareFlags {
                vault: false,
                no_teleport: false,
                glow: true,
                lit: true,
                feat: crate::headers::list_terrain_h::FEAT_FLOOR as u8,
                shopnum: 0,
            }),
            floor: None,
        }
    }
    use crate::test_tables::{ADJ_CON_MHP, HUMAN_WARRIOR_EXPFACT, HUMAN_WARRIOR_HITDIE, HUMAN_WARRIOR_STAT_ADJ, PLAYER_EXP};
    // Hit points as the game computes them (player-birth.c, player-calcs.c):
    // level 1 has the hit die (race and class); each later level adds a roll
    // of 1 to the hit die, here its mean; the maximum adds the Constitution
    // bonus, `adj_con_mhp[stat_ind] * lev / 100`, where the Constitution in
    // use is the natural 16 with the race's and class's adjustment (18 or
    // less, so `stat_ind = stat - 3`).
    const LEV: i32 = 10;
    let player_hp: [i16; 50] = core::array::from_fn(|i| HUMAN_WARRIOR_HITDIE + (HUMAN_WARRIOR_HITDIE + 1) / 2 * i as i16);
    let con = 16 + HUMAN_WARRIOR_STAT_ADJ[4];
    assert!(con <= 18);
    let mhp = i32::from(player_hp[LEV as usize - 1]) + ADJ_CON_MHP[(con - 3) as usize] * LEV / 100;
    // The experience that reaches level 10 and not 11, as `adjust_level`
    // (player.c) reads `player_exp[lev - 2] * expfact / 100`.
    let exp = PLAYER_EXP[LEV as usize - 2] * HUMAN_WARRIOR_EXPFACT / 100;
    assert!(exp < PLAYER_EXP[LEV as usize - 1] * HUMAN_WARRIOR_EXPFACT / 100);
    GameView {
        race: Some(0),
        class: Some(0),
        // A level 10 Human Warrior on level 5, unhurt, with a natural 16 in
        // every stat (the player's own fields, as the boundary reads them).
        notice: Some(crate::game_view::PlayerNotice {
            lev: LEV as i16,
            max_lev: LEV as i16,
            total_winner: 0,
            exp,
            max_exp: exp,
            depth: 5,
            max_depth: 5,
            au: 200,
            word_recall: 0,
            chp: mhp as i16,
            mhp: mhp as i16,
            csp: 0,
            msp: 0,
            stat_cur: [16; 5],
            stat_max: [16; 5],
            player_hp,
            new_spells: 0,
            obj_k_modifiers: [0; 16],
        }),
        no_light: crate::game_view::Lazy::known(Some(false)),
        opts: vec![false; crate::headers::option_h::OPT_MAX as usize],
        // Fed: between Hungry and Fed's upper bound (player_timed.txt)
        timed: {
            let mut timed = vec![0; crate::headers::player_timed_h::TMD_MAX as usize];
            timed[crate::headers::list_player_timed_h::TMD_FOOD as usize] = 5000;
            timed
        },
        cave_size: Some((198, 66)),
        squares: Squares::new(Some(floor)),
        objects: Objects::new(None),
        // The main 80 x 24 terminal with the text UI's map layout
        // (ui-output.c: ROW_MAP 1, COL_MAP 13, one bottom row).
        term: Some(TermGeometry {
            is_main: true,
            wid: 80,
            hgt: 24,
            offset_x: 0,
            offset_y: 0,
            row_top_map: 1,
            row_bottom_map: 1,
            col_map: 13,
            tile_width: 1,
            tile_height: 1,
        }),
        panel_hook: true,
        ..GameView::default()
    }
}

/// The Borg's map of a lit 11 x 7 room with the player at its centre
/// (50, 30), its granite walls seen, inside the level's permanent border;
/// the rest of the level unknown. The room is on the screen, and the
/// Borg's view and light are computed as its update computes them.
fn room(st: &mut BorgState) {
    use crate::headers::list_terrain_h::{FEAT_FLOOR, FEAT_GRANITE, FEAT_PERM};
    const MARK: u16 = 0x01; // BORG_MARK
    const GLOW: u16 = 0x02; // BORG_GLOW
    const OKAY: u16 = 0x08; // BORG_OKAY
    let (w, h) = (crate::borg_cave::AUTO_MAX_X, crate::borg_cave::AUTO_MAX_Y);
    for y in 0..h {
        for x in 0..w {
            if x == 0 || y == 0 || x == w - 1 || y == h - 1 {
                let g = st.cave.grid_mut(loc { x: x, y: y });
                g.feat = FEAT_PERM as u8;
                g.info = MARK;
            }
        }
    }
    for y in 26..=34 {
        for x in 44..=56 {
            let wall = y == 26 || y == 34 || x == 44 || x == 56;
            let g = st.cave.grid_mut(loc { x: x, y: y });
            g.feat = if wall { FEAT_GRANITE } else { FEAT_FLOOR } as u8;
            // on the screen (BORG_OKAY, as borg_update's map scan marks it)
            g.info = if wall { MARK | OKAY } else { MARK | GLOW | OKAY };
        }
    }
    st.borg.c = crate::headers::z_type_h::loc { x: 50, y: 30 };
    st.game.player_grid = st.borg.c;
    // The Borg's view and light from there, as borg_update computes them
    crate::borg_cave_view::borg_update_view(st);
    crate::borg_cave_light::borg_update_light(st);
}

/// Put a monster of race `r_idx` with `hp` hit points on the Borg's map at
/// (`x`, `y`), as `borg_new_kill` records one the game shows (the game's
/// monster: the race's speed, unhurt, asleep or awake as given), and return
/// its index.
pub(crate) fn add_monster(st: &mut BorgState, r_idx: crate::borg_types::RaceIdx, x: i32, y: i32, hp: i16, awake: bool) -> usize {
    use crate::borg_headers::borg_trait_h::BI_SPEED;
    let n = st.kills.nxt as usize;
    st.kills.nxt += 1;
    st.kills.cnt += 1;
    let race = crate::knowledge::race(r_idx);
    let mut kill = crate::borg_flow_kill::BorgKill::BLANK;
    kill.r_idx = r_idx;
    kill.pos = crate::headers::z_type_h::loc { x, y };
    kill.ox = x as u8;
    kill.oy = y as u8;
    kill.m_idx = crate::borg_types::MonIdx(n as i32);
    kill.when = st.borg.time.now;
    kill.speed = race.speed as u8;
    // set_health on an unhurt monster: ten stars, the full hit points
    kill.power = hp;
    kill.injury = 0;
    kill.level = race.level as i16;
    kill.awake = awake || crate::knowledge::race_flag_has(r_idx, crate::headers::list_mon_race_flags_h::RF_NEVER_MOVE);
    // borg_update_kill_old's moves (times ten)
    let t = {
        let e = i32::from(crate::knowledge::extract_energy(st.borg.tr(BI_SPEED) as usize));
        (100 + (e - 1)) / e
    };
    kill.moves = (t * i32::from(crate::knowledge::extract_energy(usize::from(kill.speed))) / 10) as u8;
    crate::borg_flow_kill::load_spells(&mut kill);
    st.kills.kills[n] = kill;
    st.cave.grid_mut(loc { x: x, y: y }).kill = n as u8;
    st.work.get_mut().wipe = true;
    n
}

/// Wield a Wooden Torch with the fuel a new one has (object.txt: LIGHT_2,
/// BURNS_OUT; constants.txt: 5000 turns), as the Borg's inventory read
/// records it, and set the light svals as `borg_init_item_val` reads them.
fn light_a_torch(st: &mut BorgState) {
    use crate::headers::list_object_flags_h::{OF_BURNS_OUT, OF_LIGHT_2};
    st.item_val.sv_light_torch = i32::from(crate::test_tables::SV_TORCH);
    st.item_val.sv_light_lantern = i32::from(crate::test_tables::SV_LANTERN);
    let slot = crate::borg_item::inven_wield() as usize + 5; // INVEN_LIGHT
    let mut torch = crate::borg_item::blank_item();
    let desc = b"a Wooden Torch (5000 turns)";
    for (d, &c) in torch.desc.iter_mut().zip(desc.iter()) {
        *d = c as core::ffi::c_char;
    }
    torch.kind = crate::test_tables::KIND_TORCH;
    torch.tval = crate::headers::list_tvals_h::TV_LIGHT as u8;
    torch.sval = crate::test_tables::SV_TORCH;
    torch.iqty = 1;
    torch.weight = 22;
    torch.level = 1;
    torch.dd = 1;
    torch.ds = 1;
    torch.timeout = 5000;
    torch.ident = true;
    torch.aware = true;
    torch.flavour_aware = true;
    for flag in [OF_BURNS_OUT, OF_LIGHT_2] {
        let f = flag as usize - 1;
        torch.flags[f / 8] |= 1 << (f % 8);
    }
    st.items.items[slot] = torch;
}

/// `qty` objects of the test table's kind `kind` (test_tables.rs), aware
/// and identified, named `name`, worth their kind's cost, as the Borg
/// records what the game shows of an object in the pack or a store
/// (Track O2, O15).
pub(crate) fn object(kind: u32, qty: u8, name: &str) -> crate::borg_headers::borg_item_h::borg_item {
    let k = crate::knowledge::kind(crate::borg_types::KindIdx(kind as u16));
    let mut item = crate::borg_item::blank_item();
    for (d, &c) in item.desc.iter_mut().zip(name.as_bytes().iter()) {
        *d = c as core::ffi::c_char;
    }
    item.kind = kind;
    item.tval = k.tval as u8;
    item.sval = k.sval as u8;
    item.iqty = qty;
    item.value = k.cost;
    item.weight = 4;
    item.ident = true;
    item.aware = true;
    item.flavour_aware = true;
    item
}

/// Put [`object`]`(kind, qty, name)` in pack slot `slot`.
pub(crate) fn carry(st: &mut BorgState, slot: usize, kind: u32, qty: u8, name: &str) {
    st.items.items[slot] = object(kind, qty, name);
}

/// Put [`object`]`(kind, qty, name)` at `price` each in ware slot `slot` of
/// store `shop`.
pub(crate) fn stock(st: &mut BorgState, shop: usize, slot: usize, kind: u32, qty: u8, price: i32, name: &str) {
    let mut ware = object(kind, qty, name);
    ware.cost = price;
    st.store.shops[shop].ware[slot] = ware;
}

#[cfg(test)]
mod tests {
    use crate::headers::list_effects_h::{EF_CURE, EF_HEAL_HP, EF_NOURISH, EF_TELEPORT, EF_TIMED_DEC};
    use crate::headers::list_player_timed_h::{TMD_BLIND, TMD_CONFUSED, TMD_CUT};
    use crate::test_tables::{kinds, KIND_CLW, KIND_PHASE, KIND_RATION};

    #[test]
    fn the_kinds_effects_are_the_engines() {
        // the generator's indices (list-effects.h, list-player-timed.h) are
        // the engine's enums
        let k = kinds();
        assert_eq!(k[KIND_RATION as usize].effects, vec![(EF_NOURISH as u16, 0)]);
        assert_eq!(
            k[KIND_CLW as usize].effects,
            vec![
                (EF_HEAL_HP as u16, 0),
                (EF_CURE as u16, TMD_BLIND as i32),
                (EF_TIMED_DEC as u16, TMD_CUT as i32),
                (EF_TIMED_DEC as u16, TMD_CONFUSED as i32),
                (EF_NOURISH as u16, 0)
            ]
        );
        assert_eq!(k[KIND_PHASE as usize].effects, vec![(EF_TELEPORT as u16, 0)]);
    }
}
