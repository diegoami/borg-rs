/* Rust reproductions of cavemsg-704 and speedflag-646 from neo-angband-tracker. */
#include "unit-test.h"
#include "test-utils.h"
#include "cave.h"
#include "cmd-core.h"
#include "effects.h"
#include "game-world.h"
#include "init.h"
#include "message.h"
#include "main-borgh.h"
#include "mon-attack.h"
#include "mon-make.h"
#include "mon-msg.h"
#include "mon-timed.h"
#include "mon-util.h"
#include "monster.h"
#include "obj-curse.h"
#include "obj-gear.h"
#include "obj-knowledge.h"
#include "obj-make.h"
#include "obj-pile.h"
#include "obj-power.h"
#include "obj-tval.h"
#include "obj-util.h"
#include "player-birth.h"
#include "player-calcs.h"
#include "player-spell.h"
#include "player-timed.h"
#include "player-util.h"
#include "project.h"
#include "ui-menu.h"
#include "ui-prefs.h"
#include "ui-term.h"
#include <ctype.h>

bool borg_rs_carry_init(void);
bool borg_rs_carry_message(const char *text, const char *reaction);
int borg_rs_carry_speed(void);
bool borg_rs_carry_stats(const int (*expected)[STAT_MAX]);
void borg_rs_carry_phase_setup(bool stuck);
uint32_t borg_rs_carry_phase_decide(void);
uint32_t borg_rs_carry_next_key(void);
bool borg_rs_carry_crush_attack(int x, int y);
int borg_rs_carry_observe(int x, int y);
bool borg_rs_carry_remembers(int index, uint32_t passes);
int borg_rs_carry_monster_speed(int index, bool refresh);
void borg_rs_carry_light_setup(bool beam);
bool borg_rs_carry_light_step(bool beam, bool update);
uint32_t borg_rs_carry_light_equip(void);
void borg_rs_carry_terrain_refresh(void);
bool borg_rs_carry_in_view(int x, int y, bool project);
int borg_rs_carry_danger_here(bool reset);
bool borg_rs_carry_defend(void);
bool borg_rs_carry_group_report(const char *text, uint32_t race, int x, int y, int deaths, int remaining);
bool borg_rs_carry_vein(bool quartz, bool capable);
uint32_t borg_rs_carry_sight_line(bool update);
bool borg_rs_carry_explore_frontier(bool unknown);
int borg_rs_carry_spell_fail(bool imagined);
void borg_rs_carry_rest_walk_setup(uint32_t mode);
bool borg_rs_carry_rest_walk_step(void);
bool borg_rs_carry_dive_setup(bool up);
void borg_rs_carry_dive_arrive(bool flee, bool scary, bool danger);
void borg_rs_carry_desperate_start(bool down, bool danger);
void borg_rs_carry_desperate_arrive(bool danger, bool later);
void borg_rs_carry_dark_setup(bool vault, bool distant, bool vein);
bool borg_rs_carry_dark_step(void);
int borg_rs_carry_sale_plan(void);
bool borg_rs_carry_swap_weight_boundary(void);
int borg_rs_carry_swap(void);

static term screen;
static const char *mode;
static struct object *rituals;

static struct object *known_item(int tval, const char *name, int quantity)
{
    struct object *obj = object_new();
    struct object_kind *kind = lookup_kind(tval, lookup_sval(tval, name));
    object_prep(obj, kind, 50, MAXIMISE);
    obj->number = quantity;
    obj->known = object_new();
    object_set_base_known(player, obj);
    object_flavor_aware(player, obj);
    inven_carry(player, obj, false, false);
    object_touch(player, obj);
    player_know_object(player, obj);
    return obj;
}

static void stage_light_terrain(bool beam, bool room)
{
    for (int y = 0; y < 24; ++y) {
        for (int x = 0; x < 40; ++x) {
            struct loc pos = loc(x, y);
            bool inside = room ? (y >= 8 && y <= 16 && x >= 12 && x <= 26)
                : (y == 12 && x >= 2 && x <= 36);
            if (!inside) square_set_feat(cave, pos, FEAT_GRANITE);
            sqinfo_off(square(cave, pos)->info, SQUARE_GLOW);
            if (room && y >= 7 && y <= 17 && x >= 11 && x <= 27) {
                sqinfo_on(square(cave, pos)->info, SQUARE_ROOM);
                if (streq(mode, "room-lit")) sqinfo_on(square(cave, pos)->info, SQUARE_GLOW);
            }
        }
    }
    if (beam && streq(mode, "beam-rubble")) square_set_feat(cave, loc(3, 12), FEAT_PASS_RUBBLE);
    if (beam && streq(mode, "beam-wall")) square_set_feat(cave, loc(4, 12), FEAT_GRANITE);
}

static void stage_lantern_pack(void)
{
    int torch_sval = lookup_sval(TV_LIGHT, "Wooden Torch");
    for (;;) {
        struct object *torch = player->gear;
        while (torch && (torch->tval != TV_LIGHT || torch->sval != torch_sval)) {
            torch = torch->next;
        }
        if (!torch) break;
        if (object_is_equipped(player->body, torch)) {
            inven_takeoff(torch);
        } else {
            inven_drop(torch, torch->number);
        }
    }
    if (streq(mode, "lantern-torchpref") || streq(mode, "lantern-fueled") || streq(mode, "lantern-torchonly")) {
        known_item(TV_LIGHT, "Wooden Torch", 1)->timeout = 4000;
    }
    if (!streq(mode, "lantern-torchonly")) {
        known_item(TV_LIGHT, "Lantern", 1)->timeout = streq(mode, "lantern-fueled") ? 3000 : 0;
    }
    if (streq(mode, "lantern-oil")) known_item(TV_FLASK, "Flask of Oil", 1);
}

static void stage_worn_curse(void)
{
    bool helm = streq(mode, "curse-sickly") || streq(mode, "curse-dull");
    struct object *item = helm ? known_item(TV_HELM, "Iron Helm", 1)
        : known_item(TV_GLOVES, "Set of Leather Gloves", 1);
    const char *effects[2] = {NULL, NULL};
    if (prefix(mode, "curse-weak")) effects[0] = "weakness";
    if (streq(mode, "curse-weak-clumsy")) effects[1] = "clumsiness";
    if (streq(mode, "curse-sickly")) effects[0] = "sickliness";
    if (streq(mode, "curse-dull")) effects[0] = "dullness";
    for (int i = 0; i < 2 && effects[i]; ++i) append_object_curse(item, lookup_curse(effects[i]), 100);
    inven_wield(item, wield_slot(item));
    object_learn_on_wield(player, item);
    for (int i = 0; i < 2 && effects[i]; ++i) player_learn_curse(player, &curses[lookup_curse(effects[i])]);
}

int setup_tests(void **state)
{
    const char *profile = getenv("CARRY_PROFILE");
    mode = getenv("CARRY_CASE");
    if (!profile || !mode) return 1;

    set_file_paths();
    string_free(ANGBAND_DIR_USER);
    ANGBAND_DIR_USER = string_make(profile);
    if (!init_angband()) return 1;

    Rand_quick = false;
    bool phase = prefix(mode, "phase-");
    bool crush = prefix(mode, "crush-");
    bool own = prefix(mode, "own-");
    bool monster_speed = prefix(mode, "monster-");
    bool beam = prefix(mode, "beam-");
    bool room = prefix(mode, "room-");
    bool lantern = prefix(mode, "lantern-");
    bool rubble = prefix(mode, "rubble-");
    bool rest = prefix(mode, "rest-");
    bool group = prefix(mode, "group-");
    bool vein = prefix(mode, "vein-");
    bool sight = prefix(mode, "sight-");
    bool curse = prefix(mode, "curse-");
    bool walk = prefix(mode, "walk-");
    bool dive = prefix(mode, "dive-");
    bool desperate = prefix(mode, "desperate-");
    bool dark_vein = prefix(mode, "dark-");
    bool sale = prefix(mode, "sale-");
    bool swap = prefix(mode, "swap-");
    bool necro_sight = streq(mode, "sight-sweep") || streq(mode, "sight-gone") || prefix(mode, "sight-fail");
    int seed = phase ? 6414 : crush ? 84 : own ? 721 : monster_speed ? 663
        : beam ? 653 : room ? 658 : lantern ? 657 : rubble ? 654 : rest ? 715 : group ? 649 : vein ? 280
        : sight ? 692 : curse ? 645 : walk ? 650 : dive ? 655 : desperate ? 716 : dark_vein ? 652
        : sale ? 713 : swap ? 714 : prefix(mode, "speed-") ? 646 : 704;
    borgh_seed_set = true;
    borgh_seed = seed;
    Rand_state_init(seed);
    const char *class = (crush || necro_sight) ? "Necromancer" : walk ? "Priest" : "Warrior";
    if (!player_make_simple("Human", class, "CarryV19")) return 1;
    term_init(&screen, crush ? 255 : 198, crush ? 60 : 66, 256);
    Term_activate(&screen);
    angband_term[0] = &screen;
    textui_prefs_init();
    cave = t_build_arena(crush ? 40 : 24, dark_vein ? 120 : 40);
    if (swap) square_set_feat(cave, loc(26, 12), FEAT_GRANITE);
    if (dark_vein) {
        bool distant = streq(mode, "dark-vault");
        for (int y = 0; y < 24; ++y) {
            for (int x = 0; x < 120; ++x) {
                if (y != 12 || x < 2 || x > (distant ? 99 : 22)) square_set_feat(cave, loc(x, y), FEAT_GRANITE);
            }
        }
        if (streq(mode, "dark-vein") || streq(mode, "dark-mine")) square_set_feat(cave, loc(19, 11), FEAT_MAGMA_K);
        if (prefix(mode, "dark-vault")) {
            int x = distant ? 99 : 19;
            square_set_feat(cave, loc(x, 10), FEAT_PERM);
            square_set_feat(cave, loc(x, 11), distant ? FEAT_QUARTZ : FEAT_MAGMA);
        }
        if (streq(mode, "dark-rubble")) square_set_feat(cave, loc(19, 12), FEAT_RUBBLE);
    }
    if (desperate) square_set_feat(cave, loc(18, 11), streq(mode, "desperate-down") ? FEAT_MORE : FEAT_LESS);
    if (beam || room || rest || walk) stage_light_terrain(beam, room && !streq(mode, "room-corridor"));
    if (sight) {
        for (int y = 0; y < 24; ++y) {
            for (int x = 0; x < 40; ++x) {
                if (y != 12 || x < 1 || x > 20) square_set_feat(cave, loc(x, y), FEAT_GRANITE);
                sqinfo_off(square(cave, loc(x, y))->info, SQUARE_GLOW);
            }
        }
    }
    if (monster_speed || lantern || vein) {
        for (int y = 0; y < 24; ++y) {
            for (int x = 0; x < 40; ++x) {
                sqinfo_on(square(cave, loc(x, y))->info, SQUARE_GLOW);
            }
        }
    }
    player->cave = cave_new(crush ? 40 : 24, dark_vein ? 120 : 40);
    player->depth = player->max_depth = cave->depth = player->cave->depth = (phase || dive) ? 1
        : crush ? 20 : rest ? 30 : vein ? 14 : desperate ? 7 : sale ? 0 : swap ? 13 : 5;
    character_dungeon = true;
    if (crush) rituals = known_item(TV_SHADOW_BOOK, "[Dark Rituals]", 1);
    int start_x = beam ? 2 : room ? 19 : dark_vein ? 16 : (monster_speed || lantern || curse) ? 20 : 18;
    player_place(cave, player, crush ? loc(11, 11) : vein ? loc(12, 10) : sight ? loc(5, 12) : loc(start_x, 12));
    int level = phase ? (streq(mode, "phase-low") ? 3 : 10)
        : crush ? 26 : (own || desperate || dark_vein || swap) ? 30 : rest ? 38 : vein ? 23 : sale ? 40
        : (monster_speed || lantern || sight || curse || walk) ? 20 : 25;
    if (!streq(mode, "sight-sweep") && !prefix(mode, "sight-fail")) {
        player_exp_gain(player, player_exp[level - 2] * player->expfact / 100
            + ((crush || monster_speed || lantern || vein || sight || curse) ? 0 : 1));
    }
    if (crush) {
        while (player_stat_inc(player, STAT_INT)) {}
        player_learn_all_runes(player);
        calc_inventory(player);
        player->upkeep->update |= PU_MANA | PU_SPELLS;
    }
    if (phase) {
        while (player->gear) {
            bool none_left;
            gear_object_for_use(player, player->gear, player->gear->number, false, &none_left);
        }
        struct object *spear = known_item(TV_POLEARM, "Spear", 1);
        inven_wield(spear, wield_slot(spear));
        known_item(TV_POTION, "Cure Light Wounds", 8);
        known_item(TV_SCROLL, "Phase Door", 8);
        player->au = streq(mode, "phase-rich") ? 20000 : 100;
        player_learn_all_runes(player);
        update_player_object_knowledge(player);
    }
    if (!crush) {
        if (lantern) {
            stage_lantern_pack();
        } else if (!necro_sight) {
            struct object *torch = known_item(TV_LIGHT, "Wooden Torch", 1);
            torch->timeout = vein ? 2000 : 4000;
            inven_wield(torch, wield_slot(torch));
        }
        known_item(TV_FOOD, "Ration of Food", 8);
        player_set_timed(player, TMD_FOOD, PY_FOOD_FULL - 1, false, false);
    }
    if (room) known_item(TV_SCROLL, "Light", 20);
    if (beam) {
        struct object *wand = known_item(TV_WAND, "Light", 1);
        wand->pval = wand->known->pval = 20;
    }
    if (rubble) {
        struct object *sling = known_item(TV_BOW, "Sling", 1);
        inven_wield(sling, wield_slot(sling));
        known_item(TV_SHOT, "Iron Shot", 40);
    }
    if (vein) {
        square_set_feat(cave, loc(12, 7), FEAT_QUARTZ_K);
        square_set_feat(cave, loc(16, 10), FEAT_MAGMA_K);
        if (streq(mode, "vein-capable")) {
            struct object *shovel = known_item(TV_DIGGING, "Shovel", 1);
            inven_wield(shovel, wield_slot(shovel));
        }
    }
    if (curse) stage_worn_curse();
    if (swap) {
        struct object *old = known_item(TV_DIGGING, "Shovel", 1);
        inven_wield(old, wield_slot(old));
        struct object *replacement = known_item(TV_DIGGING, "Shovel", streq(mode, "swap-stack") ? 2 : 1);
        old->to_h = replacement->to_h = old->known->to_h = replacement->known->to_h = 8;
        old->to_d = replacement->to_d = old->known->to_d = replacement->known->to_d = 8;
    }
    if (dark_vein) {
        bool skilled = streq(mode, "dark-mine") || streq(mode, "dark-vault");
        struct object *tool = known_item(TV_DIGGING, skilled ? "Pick" : "Shovel", 1);
        inven_wield(tool, wield_slot(tool));
    }
    if (streq(mode, "walk-rod")) known_item(TV_ROD, "Recall", 1)->timeout = 50;
    if (dive) {
        known_item(TV_POTION, "Cure Light Wounds", 8);
        known_item(TV_SCROLL, "Phase Door", 8);
        known_item(TV_SCROLL, "Word of Recall", 4);
    }
    player->upkeep->update |= PU_BONUS | PU_HP | PU_TORCH | PU_INVEN | PU_UPDATE_VIEW | PU_MONSTERS;
    update_stuff(player);
    if (vein) player->state.skills[SKILL_DIGGING] = streq(mode, "vein-capable") ? 60 : 14;
    if (crush) {
        for (int i = 0; i < player->class->magic.total_spells; ++i) {
            if (streq(spell_by_index(player, i)->name, "Crush")) spell_learn(i);
        }
        player->csp = player->msp;
        update_view(cave, player);
    }
    player->chp = player->mhp;
    return !borg_rs_carry_init();
}

static bool check_message(const char *text, const char *expected)
{
    return text[0] && borg_rs_carry_message(text, expected);
}

static const char *latest_message(const char *start)
{
    for (int i = 0; i < 40; ++i) {
        const char *text = message_str(i);
        if (prefix(text, start)) return text;
    }
    return "";
}

static bool cave_messages(void)
{
    if (streq(mode, "quake")) {
        return check_message("The cave ceiling collapses on you!", "QUAKE:")
            & check_message("The cave floor twists in an unnatural way!", "QUAKE:")
            & check_message("The cave quakes!", "QUAKE:");
    }

    const char *name = streq(mode, "wolf") ? "wolf" : format("cave %s", mode);
    char start[60];
    strnfmt(start, sizeof(start), "The %s ", name);
    struct monster *mon = t_add_monster(cave, loc(19, 12), name);
    mflag_on(mon->mflag, MFLAG_AWARE);
    update_mon(mon, cave, true);

    mon_inc_timed(mon, MON_TMD_STUN, 5, MON_TMD_FLG_NOFAIL | MON_TMD_FLG_NOMESSAGE);
    mon_clear_timed(mon, MON_TMD_STUN, MON_TMD_FLG_NOTIFY);
    show_monster_messages();
    bool recovered = check_message(latest_message(start), "PAIN:");

    const char *hit = "";
    for (int i = 0; i < 200; ++i) {
        player->chp = player->mhp;
        make_attack_normal(mon, player);
        const char *text = latest_message(start);
        if (text[0] && !strstr(text, "misses") && !strstr(text, "stunned")) {
            hit = text;
            break;
        }
    }
    bool attacked = check_message(hit, "HIT_BY:");

    add_monster_message(mon, MON_MSG_DIE, false);
    show_monster_messages();
    bool died = check_message(latest_message(start), "DIED:");
    return recovered && attacked && died;
}

static bool speed_flags(void)
{
    int effect = TMD_FAST;
    if (streq(mode, "speed-sprint")) effect = TMD_SPRINT;
    if (streq(mode, "speed-terror")) effect = TMD_TERROR;
    if (streq(mode, "speed-stone")) effect = TMD_STONESKIN;
    if (streq(mode, "speed-slow")) effect = TMD_SLOW;

    player->timed[effect] = 20;
    player->upkeep->update |= PU_BONUS;
    update_stuff(player);
    int active_game = player->state.speed;
    int active_borg = borg_rs_carry_speed();

    if (!streq(mode, "speed-lasting")) {
        player->timed[effect] = 0;
        player->upkeep->update |= PU_BONUS;
        update_stuff(player);
    }
    if (streq(mode, "speed-message")) {
        borg_rs_carry_message("You feel yourself slow down.", "");
    }
    int later_game = player->state.speed;
    int later_borg = borg_rs_carry_speed();
    printf("while active game=%d borg=%d; later game=%d borg=%d\n",
        active_game, active_borg, later_game, later_borg);
    return active_game == active_borg && later_game == later_borg;
}

static bool phase_twitch(void)
{
    const bool stuck = streq(mode, "phase-low") || streq(mode, "phase-grown");
    const int sval = lookup_sval(TV_SCROLL, "Phase Door");
    int first_routine = -1;
    int scrolls = 0;
    bool leaving = false;
    borg_rs_carry_phase_setup(stuck);

    for (int step = 0; step < 40; ++step) {
        player->upkeep->update |= PU_UPDATE_VIEW;
        update_stuff(player);
        uint32_t outcome = borg_rs_carry_phase_decide();
        leaving |= (outcome & 2) != 0;
        bool reading = false;
        int move = 0;
        for (uint32_t key = borg_rs_carry_next_key(); key; key = borg_rs_carry_next_key()) {
            if (reading && key >= 'a' && key - 'a' < z_info->pack_size) {
                struct object *obj = player->upkeep->inven[key - 'a'];
                if (obj && obj->tval == TV_SCROLL && obj->sval == sval) {
                    ++scrolls;
                    if (first_routine == -1) first_routine = outcome & 1;
                }
            }
            reading = key == 'r';
            if (!move && key >= '1' && key <= '9') move = key - '0';
        }
        if (move) {
            struct loc to = loc_sum(player->grid, ddgrid[move]);
            if (!loc_eq(to, player->grid) && square_ispassable(cave, to)) {
                monster_swap(player->grid, to);
            }
        }
    }

    printf("first routine=%d; Phase Door attempts=%d; leaving=%d\n",
        first_routine, scrolls, leaving);
    if (streq(mode, "phase-poor")) return first_routine == 0;
    if (streq(mode, "phase-rich")) return first_routine == 1;
    return leaving == streq(mode, "phase-low");
}

static bool own_grid(void)
{
    struct loc pos = loc(19, 12);
    player->timed[TMD_SINVIS] = 50;
    player->upkeep->update |= PU_BONUS;
    update_stuff(player);
    struct monster *mon = t_add_monster(cave, pos,
        streq(mode, "own-visible") ? "wolf" : "poltergeist");
    mflag_on(mon->mflag, MFLAG_AWARE);
    mon->m_timed[MON_TMD_SLEEP] = 500;
    update_mon(mon, cave, true);
    int index = borg_rs_carry_observe(pos.x, pos.y);
    if (index <= 0) {
        puts("SETUPFAIL no tracked monster");
        return false;
    }

    player->timed[TMD_SINVIS] = 0;
    player->upkeep->update |= PU_BONUS;
    update_stuff(player);
    delete_monster(cave, pos);
    if (!streq(mode, "own-elsewhere")) monster_swap(player->grid, pos);
    update_view(cave, player);

    bool remembered = borg_rs_carry_remembers(index, 5);
    printf("still remembered=%d\n", remembered);
    return remembered == streq(mode, "own-elsewhere");
}

static bool crush_choice(void)
{
    bool ranged = prefix(mode, "crush-ranged-");
    bool below = suffix(mode, "-below");
    bool full = suffix(mode, "-full");
    int hp = ranged ? (below ? 70 : 110) : (below ? 79 : suffix(mode, "-late") ? 95 : 120);
    struct loc pos = loc(11, ranged ? 16 : 12);
    struct monster *mon = t_add_monster(cave, pos, ranged ? "dark dwarven lord" : "hill giant");
    if (!full) mon->hp = hp;
    mflag_on(mon->mflag, MFLAG_AWARE);
    update_mon(mon, cave, true);
    if (!mflag_has(mon->mflag, MFLAG_VISIBLE) || !borg_rs_carry_crush_attack(pos.x, pos.y)) {
        puts("SETUPFAIL no visible tracked monster");
        return false;
    }

    uint32_t action = borg_rs_carry_next_key();
    uint32_t book = borg_rs_carry_next_key();
    int option = (int)borg_rs_carry_next_key() - 'a';
    bool cast_crush = false;
    if (action == 'm' && book == (uint32_t)gear_to_label(player, rituals)) {
        int *spells = NULL;
        int count = spell_collect_from_book(player, rituals, &spells);
        if (option >= 0 && option < count && streq(spell_by_index(player, spells[option])->name, "Crush")) {
            cast_crush = true;
            cmdq_push(CMD_CAST);
            cmd_set_arg_choice(cmdq_peek(), "spell", spells[option]);
            cmdq_execute(CTX_GAME);
        }
        mem_free(spells);
    }

    bool alive = square_monster(cave, pos) != NULL;
    printf("choice=%u cast Crush=%d monster alive=%d\n", action, cast_crush, alive);
    return below ? cast_crush && !alive : !cast_crush;
}

static bool monster_speed_check(void)
{
    struct loc pos = loc(23, 12);
    struct monster *mon = t_add_monster(cave, pos, "floating eye");
    mflag_on(mon->mflag, MFLAG_AWARE);
    bool offscreen = streq(mode, "monster-offscreen");
    bool refresh = streq(mode, "monster-hasted-refresh");
    if (offscreen || streq(mode, "monster-hasted-new")) {
        mon_inc_timed(mon, MON_TMD_FAST, 30, MON_TMD_FLG_NOMESSAGE | MON_TMD_FLG_NOFAIL);
    }
    if (streq(mode, "monster-slowed")) {
        mon_inc_timed(mon, MON_TMD_SLOW, 20, MON_TMD_FLG_NOMESSAGE | MON_TMD_FLG_NOFAIL);
    }
    update_mon(mon, cave, true);
    int index = borg_rs_carry_observe(pos.x, pos.y);
    if (index <= 0) {
        puts("SETUPFAIL no tracked monster");
        return false;
    }
    if (refresh) {
        mon_inc_timed(mon, MON_TMD_FAST, 30, MON_TMD_FLG_NOMESSAGE | MON_TMD_FLG_NOFAIL);
    }
    if (offscreen) mflag_off(mon->mflag, MFLAG_VISIBLE);
    int base = mon->mspeed;
    int net = base + (mon->m_timed[MON_TMD_FAST] ? 10 : 0)
        - 2 * monster_effect_level(mon, MON_TMD_SLOW);
    int tracked = borg_rs_carry_monster_speed(index, refresh || offscreen);
    printf("base=%d engine net=%d tracked=%d\n", base, net, tracked);
    return tracked == MAX(0, net);
}

static bool lighting(void)
{
    bool beam = prefix(mode, "beam-");
    int used = 0;
    borg_rs_carry_light_setup(beam);
    for (int i = 0; i < 10; ++i) {
        bool acted = borg_rs_carry_light_step(beam, i > 0);
        bool used_light = false;
        for (uint32_t key = borg_rs_carry_next_key(); key; key = borg_rs_carry_next_key()) {
            if (key == (beam ? 'a' : 'r')) used_light = true;
        }
        if (!acted || !used_light) continue;
        ++used;
        if (beam) {
            project(source_player(), 0, loc(38, 12), 20, PROJ_LIGHT_WEAK,
                PROJECT_BEAM | PROJECT_GRID | PROJECT_KILL, 0, 0, NULL);
        } else {
            effect_simple(EF_LIGHT_AREA, source_player(), "0", 0, 0, 0, 0, 0, NULL);
        }
        update_view(cave, player);
    }
    int expected = beam ? !streq(mode, "beam-rubble") : streq(mode, "room-dark");
    printf("used=%d expected=%d\n", used, expected);
    return used == expected;
}

static bool lantern_choice(void)
{
    uint32_t need = borg_rs_carry_light_equip();
    uint32_t action = borg_rs_carry_next_key();
    uint32_t item = borg_rs_carry_next_key();
    printf("need=%u action=%u item=%u\n", need, action, item);
    if (streq(mode, "lantern-no-oil")) return need == 2 && !action;
    if (need != 1 || action != 'w' || !item) return false;
    const char *slot = strchr(all_letters_nohjkl, (int)item);
    if (!slot) return false;
    struct object *obj = player->upkeep->inven[slot - all_letters_nohjkl];
    if (!obj) return false;
    printf("wielding %s, fuel %d\n", obj->kind->name, obj->timeout);
    inven_wield(obj, wield_slot(obj));
    player->upkeep->update |= PU_BONUS | PU_TORCH | PU_INVEN;
    update_stuff(player);
    if (streq(mode, "lantern-oil")) {
        borg_rs_carry_light_equip();
        uint32_t refuel = borg_rs_carry_next_key();
        printf("refuel key=%u\n", refuel);
        return obj->sval == lookup_sval(TV_LIGHT, "Lantern") && refuel == 'F';
    }
    const char *expected = streq(mode, "lantern-fueled") ? "Lantern" : "Wooden Torch";
    return strstr(obj->kind->name, expected) && obj->timeout > 0;
}

static bool rubble_fields(void)
{
    bool project = prefix(mode, "rubble-project");
    int feature = suffix(mode, "-floor") ? FEAT_FLOOR
        : suffix(mode, "-wall") ? FEAT_GRANITE : FEAT_PASS_RUBBLE;
    int compared = 0;
    int through = 0;
    int missed = 0;
    for (int field = 0; field < 40; ++field) {
        for (int y = 1; y < 23; ++y) {
            for (int x = 1; x < 39; ++x) square_set_feat(cave, loc(x, y), FEAT_FLOOR);
        }
        for (int n = 0; n < 40; ++n) {
            int y = 2 + randint0(20);
            int x = 2 + randint0(36);
            if (distance(loc(x, y), player->grid) > 1) square_set_feat(cave, loc(x, y), feature);
        }
        update_view(cave, player);
        borg_rs_carry_terrain_refresh();
        for (int y = 1; y < 23; ++y) {
            for (int x = 1; x < 39; ++x) {
                struct loc pos = loc(x, y);
                int dist = distance(pos, player->grid);
                if (dist < 2 || dist > 10 || (project && !square_ispassable(cave, pos))) continue;
                bool engine = project ? projectable(cave, player->grid, pos, PROJECT_NONE) : square_isview(cave, pos);
                bool rust = borg_rs_carry_in_view(x, y, project);
                ++compared;
                if (rust && !engine) ++through;
                if (!rust && engine) ++missed;
            }
        }
    }
    printf("grids=%d Borg-only=%d engine-only=%d\n", compared, through, missed);
    return through * 100 < compared * 6;
}

static int archer_danger(int x, int feat)
{
    square_set_feat(cave, loc(x, 12), feat);
    update_view(cave, player);
    borg_rs_carry_terrain_refresh();
    return borg_rs_carry_danger_here(true);
}

static bool rubble_danger(void)
{
    int x = streq(mode, "rubble-dangerat") ? 28 : 23;
    for (int y = 1; y < 23; ++y) {
        for (int x = 1; x < 39; ++x) square_set_feat(cave, loc(x, y), y == 12 ? FEAT_FLOOR : FEAT_GRANITE);
    }
    player->timed[TMD_TELEPATHY] = 500;
    player->upkeep->update |= PU_BONUS | PU_UPDATE_VIEW | PU_MONSTERS;
    update_stuff(player);
    struct monster *mon = t_add_monster(cave, loc(28, 12), "kobold archer");
    mflag_on(mon->mflag, MFLAG_AWARE);
    update_mon(mon, cave, true);
    if (borg_rs_carry_observe(28, 12) <= 0) {
        puts("SETUPFAIL no tracked archer");
        return false;
    }
    int open = archer_danger(x, FEAT_FLOOR);
    int wall = x == 28 ? -1 : archer_danger(x, FEAT_GRANITE);
    int rubble = archer_danger(x, FEAT_PASS_RUBBLE);
    bool clear = projectable(cave, loc(28, 12), player->grid, PROJECT_NONE);
    printf("rubble=%d granite=%d floor=%d engine can shoot=%d\n", rubble, wall, open, clear);
    return rubble == (clear ? open : wall);
}

static bool corridor_rest(void)
{
    int x = streq(mode, "rest-distant") ? 22 : 19;
    struct monster *mon = t_add_monster(cave, loc(x, 12), "cave troll");
    mflag_on(mon->mflag, MFLAG_AWARE);
    if (streq(mode, "rest-asleep")) mon->m_timed[MON_TMD_SLEEP] = 500;
    player->timed[TMD_TELEPATHY] = 500;
    player->upkeep->update |= PU_BONUS;
    update_stuff(player);
    player->chp = 40;
    update_mon(mon, cave, true);
    if (borg_rs_carry_observe(x, 12) <= 0) {
        puts("SETUPFAIL no tracked troll");
        return false;
    }
    bool acted = borg_rs_carry_defend();
    uint32_t first = borg_rs_carry_next_key();
    bool rested = acted && first == ',';
    printf("first key=%u rested=%d\n", first, rested);
    return rested != streq(mode, "rest-adjacent");
}

static const char *group_race(void)
{
    if (streq(mode, "group-derived")) {
        for (int i = 1; i < z_info->r_max - 1; ++i) {
            struct monster_race *race = &r_info[i];
            if (race->name && !race->plural && race->level > 5
                && !rf_has(race->flags, RF_UNIQUE) && !rf_has(race->flags, RF_INVISIBLE)
                && !rf_has(race->flags, RF_NAME_COMMA)) {
                return race->name;
            }
        }
    }
    return "wolf";
}

static bool group_messages(void)
{
    struct loc pos[] = { loc(19, 11), loc(18, 11), loc(17, 11) };
    if (streq(mode, "group-dark")) {
        pos[0] = loc(23, 12);
        pos[1] = loc(23, 13);
        pos[2] = loc(24, 12);
        player->timed[TMD_TELEPATHY] = 500;
        player->upkeep->update |= PU_BONUS;
        update_stuff(player);
    }
    const char *race = group_race();
    struct monster *monsters[3];
    for (int i = 0; i < 3; ++i) {
        monsters[i] = t_add_monster(cave, pos[i], race);
        mflag_on(monsters[i]->mflag, MFLAG_AWARE);
        update_mon(monsters[i], cave, true);
    }
    uint32_t race_index = monsters[0]->race->ridx;
    borg_rs_carry_observe(pos[0].x, pos[0].y);

    bool stun = streq(mode, "group-stun");
    bool unseen = streq(mode, "group-unseen");
    int count = streq(mode, "group-one") ? 1 : 3;
    for (int i = 0; i < count; ++i) {
        if (unseen) mflag_off(monsters[i]->mflag, MFLAG_VISIBLE);
        add_monster_message(monsters[i], stun ? MON_MSG_NOT_DAZED : MON_MSG_DIE, false);
    }
    show_monster_messages();
    char text[256] = "";
    for (int i = 0; i < 20 && !text[0]; ++i) {
        const char *message = message_str(i);
        if (isdigit((unsigned char)message[0]) || prefix(message, "The ")) {
            my_strcpy(text, message, sizeof(text));
        }
    }
    if (!stun) {
        for (int i = 0; i < count; ++i) delete_monster(cave, pos[i]);
    }
    return borg_rs_carry_group_report(text, race_index, pos[1].x, pos[1].y,
        stun || unseen ? 0 : count, stun ? 3 : 3 - count);
}

static bool vein_choice(void)
{
    bool capable = streq(mode, "vein-capable");
    bool flowed = borg_rs_carry_vein(!streq(mode, "vein-magma"), capable);
    uint32_t first = borg_rs_carry_next_key();
    printf("flowed=%d first key=%u\n", flowed, first);
    return flowed && first == (uint32_t)(capable ? '8' : '6') && !borg_rs_carry_next_key();
}

static bool sight_line(void)
{
    borg_rs_carry_light_setup(false);
    if (streq(mode, "sight-frontier") || streq(mode, "sight-known")) {
        struct loc target = loc(7, 12);
        if (square_isseen(cave, target)) {
            puts("SETUPFAIL the frontier is already seen");
            return false;
        }
        bool unknown = streq(mode, "sight-frontier");
        bool stepped = borg_rs_carry_explore_frontier(unknown);
        printf("explored=%d unknown=%d\n", stepped, unknown);
        return stepped == unknown;
    }
    if (prefix(mode, "sight-fail")) {
        bool lit = streq(mode, "sight-fail-lit");
        if (lit) sqinfo_on(square(cave, player->grid)->info, SQUARE_GLOW);
        player->upkeep->update |= PU_UPDATE_VIEW;
        update_stuff(player);
        int game = spell_chance(0);
        int borg = borg_rs_carry_spell_fail(streq(mode, "sight-fail-off"));
        printf("engine fail=%d Borg fail=%d\n", game, borg);
        return game == borg && square_islit(cave, player->grid) == lit;
    }
    if (streq(mode, "sight-gone") || streq(mode, "sight-gone-torch")) {
        struct loc pos = loc(streq(mode, "sight-gone") ? 8 : 6, 12);
        struct monster *mon = t_add_monster(cave, pos, "cave orc");
        mflag_on(mon->mflag, MFLAG_AWARE);
        update_mon(mon, cave, true);
        int index = borg_rs_carry_observe(pos.x, pos.y);
        if (index <= 0 || !monster_is_visible(mon)) {
            puts("SETUPFAIL the orc is not visible and tracked");
            return false;
        }
        delete_monster(cave, pos);
        turn += 10;
        bool kept = borg_rs_carry_remembers(index, 1);
        printf("game sees grid=%d Borg remembered monster=%d\n", square_isseen(cave, pos), kept);
        return square_isseen(cave, pos) && !kept;
    }

    static const int levels[] = {1, 5, 6, 12, 20, 30, 50};
    bool sweep = streq(mode, "sight-sweep");
    bool matched = true;
    for (int i = 0; i < (sweep ? 7 : 1); ++i) {
        if (i > 0) {
            player_exp_gain(player, player_exp[levels[i] - 2] * player->expfact / 100 + 1 - player->exp);
            handle_stuff(player);
            update_view(cave, player);
        }
        uint32_t borg = borg_rs_carry_sight_line(i > 0);
        uint32_t game = 0;
        for (int dx = 1; dx <= 9; ++dx) {
            if (square_isseen(cave, loc(5 + dx, 12))) game |= UINT32_C(1) << (dx - 1);
        }
        printf("level=%d engine sight mask=%u Borg sight mask=%u\n", player->lev, game, borg);
        matched &= game == borg;
    }
    return matched;
}

static bool rest_walk(void)
{
    uint32_t terrain = streq(mode, "walk-uneasy") ? 1 : streq(mode, "walk-refuge") ? 2
        : streq(mode, "walk-rod") ? 3 : streq(mode, "walk-hurt") ? 4 : 0;
    player->csp = terrain == 4 ? player->msp : 1;
    if (terrain == 4) player->chp = player->mhp / 4;
    borg_rs_carry_rest_walk_setup(terrain);
    int moves = 0;
    bool rested = false;
    for (int step = 0; step < 60; ++step) {
        if (!borg_rs_carry_rest_walk_step()) continue;
        int direction = 0;
        for (uint32_t key = borg_rs_carry_next_key(); key; key = borg_rs_carry_next_key()) {
            if (key == 'R') rested = true;
            if (key >= '1' && key <= '9') direction = key - '0';
        }
        if (rested) break;
        if (!direction) continue;
        monster_swap(player->grid, loc_sum(player->grid, ddgrid[direction]));
        update_view(cave, player);
        ++moves;
    }
    printf("moves=%d rested=%d final x=%d\n", moves, rested, player->grid.x);
    return (terrain == 1 || terrain == 4) ? moves == 0 : rested;
}

static bool consume_keys(uint32_t wanted)
{
    bool found = false;
    for (uint32_t key = borg_rs_carry_next_key(); key; key = borg_rs_carry_next_key()) {
        found |= key == wanted;
    }
    return found;
}

static bool stale_dive(void)
{
    if (!borg_rs_carry_dive_setup(!streq(mode, "dive-no-up"))) {
        puts("SETUPFAIL first decision did not leave a wish to dive");
        return false;
    }
    consume_keys('>');
    bool fit = streq(mode, "dive-fit");
    bool hungry = streq(mode, "dive-hungry");
    bool flee = streq(mode, "dive-flee");
    bool scary = streq(mode, "dive-scary");
    bool danger = streq(mode, "dive-danger");
    int rations = (fit || hungry) ? 8 : (streq(mode, "dive-unprepared") || flee || danger) ? 2 : 1;
    for (struct object *obj = player->gear; obj; obj = obj->next) {
        if (tval_is_food(obj)) obj->number = obj->known->number = rations;
    }
    if (hungry) player_set_timed(player, TMD_FOOD, PY_FOOD_HUNGRY - 1, false, false);
    player->upkeep->update |= PU_BONUS | PU_INVEN;
    update_stuff(player);
    monster_swap(player->grid, loc(20, 12));
    if (danger) {
        struct monster *mon = t_add_monster(cave, loc(21, 12), "cave troll");
        mflag_on(mon->mflag, MFLAG_AWARE);
        update_mon(mon, cave, true);
    }
    borg_rs_carry_dive_arrive(flee, scary, danger);
    bool descended = consume_keys('>');
    printf("descended=%d\n", descended);
    return descended == (fit || streq(mode, "dive-no-up") || flee || scary || danger);
}

static bool desperate_stairs(void)
{
    bool danger = !streq(mode, "desperate-calm");
    bool down = streq(mode, "desperate-down");
    bool later = streq(mode, "desperate-later");
    if (danger) {
        struct monster *mon = t_add_monster(cave, loc(19, 12), "stone troll");
        mflag_on(mon->mflag, MFLAG_AWARE);
        update_mon(mon, cave, true);
    }
    borg_rs_carry_desperate_start(down, danger);
    if (danger) {
        if (!consume_keys('8')) {
            printf("SETUPFAIL did not head to the stair: %s\n", message_str(0));
            return false;
        }
        delete_monster(cave, loc(19, 12));
    }
    monster_swap(player->grid, loc(18, 11));
    borg_rs_carry_desperate_arrive(danger, later);
    bool took = consume_keys(down ? '>' : '<');
    printf("used stairs=%d\n", took);
    return took == (danger && !later);
}

static bool dark_vein(void)
{
    bool distant = streq(mode, "dark-vault");
    bool mine = streq(mode, "dark-mine");
    borg_rs_carry_dark_setup(prefix(mode, "dark-vault"), distant, mine || streq(mode, "dark-vein"));
    bool dug = false;
    int moves = 0;
    for (int step = 0; step < 120; ++step) {
        if (!borg_rs_carry_dark_step()) continue;
        int dir = 0;
        for (uint32_t key = borg_rs_carry_next_key(); key; key = borg_rs_carry_next_key()) {
            if (key == 'T' || key == '+') dug = true;
            if (!dir && key >= '1' && key <= '9') dir = key - '0';
        }
        if (dug || !dir) break;
        struct loc to = loc_sum(player->grid, ddgrid[dir]);
        if (!square_ispassable(cave, to)) {
            dug = true;
            break;
        }
        monster_swap(player->grid, to);
        update_view(cave, player);
        ++moves;
        if (player->grid.x <= 4) break;
    }
    printf("moves=%d dug=%d final x=%d\n", moves, dug, player->grid.x);
    return (distant || mine || streq(mode, "dark-rubble")) ? dug : player->grid.x <= 4;
}

static void refresh_pack(void)
{
    player->upkeep->update |= PU_INVEN | PU_BONUS;
    update_stuff(player);
}

static bool shop_sale(void)
{
    struct object *spare = known_item(TV_LIGHT, "Lantern", 1);
    borg_rs_carry_phase_setup(false);
    int sale_count = 0;
    int worthless = 0;
    if (!streq(mode, "sale-sweep")) {
        bool none;
        struct object *removed = gear_object_for_use(player, spare, 1, false, &none);
        object_delete(NULL, NULL, &removed);
        int tval = streq(mode, "sale-inertia") ? TV_AMULET : streq(mode, "sale-dagger") ? TV_SWORD : TV_POLEARM;
        spare = known_item(tval, tval == TV_AMULET ? "Inertia" : tval == TV_SWORD ? "Dagger" : "Spear", 1);
        if (tval == TV_AMULET) spare->modifiers[OBJ_MOD_SPEED] = -2;
        player_learn_all_runes(player);
        player_know_object(player, spare);
        update_player_object_knowledge(player);
        refresh_pack();
        int goal = borg_rs_carry_sale_plan();
        bool sold = goal >= 0 && player->upkeep->inven[goal] == spare;
        int price = object_value(spare, 1);
        printf("price=%d planned=%d\n", price, sold);
        return sold == (price > 0);
    }
    for (int k = 1; k < z_info->k_max; ++k) {
        struct object_kind *kind = &k_info[k];
        if (!kind->name || !kind->tval || kind->tval == TV_GOLD || kind->tval == TV_CHEST) continue;
        for (int a = 0; a < 3; ++a) {
            for (int damaged = 0; damaged < 2; ++damaged) {
                bool none;
                struct object *removed = gear_object_for_use(player, spare, 1, false, &none);
                object_delete(NULL, NULL, &removed);
                spare = object_new();
                object_prep(spare, kind, 50, a == 0 ? MINIMISE : a == 1 ? AVERAGE : MAXIMISE);
                if (damaged) {
                    for (int m = 0; m < OBJ_MOD_MAX; ++m) {
                        if (spare->modifiers[m] > 0) spare->modifiers[m] = -spare->modifiers[m];
                    }
                    spare->to_h = spare->to_d = spare->to_a = -5;
                }
                spare->number = 1;
                spare->known = object_new();
                object_set_base_known(player, spare);
                object_flavor_aware(player, spare);
                inven_carry(player, spare, false, false);
                object_touch(player, spare);
                player_learn_all_runes(player);
                player_know_object(player, spare);
                update_player_object_knowledge(player);
                refresh_pack();
                if (object_value(spare, 1) > 0) continue;
                ++worthless;
                int goal = borg_rs_carry_sale_plan();
                if (goal >= 0 && player->upkeep->inven[goal] == spare) {
                    ++sale_count;
                    printf("planned sale for %s\n", kind->name);
                }
            }
        }
    }
    printf("worthless=%d planned=%d\n", worthless, sale_count);
    return worthless > 0 && sale_count == 0;
}

static bool swap_weight(void)
{
    struct monster *mon = t_add_monster(cave, loc(27, 12), "baby multi-hued dragon");
    mflag_on(mon->mflag, MFLAG_AWARE);
    mon->mspeed = 110;
    player->timed[TMD_TELEPATHY] = 500;
    refresh_pack();
    update_mon(mon, cave, true);
    if (borg_rs_carry_observe(27, 12) <= 0) {
        puts("SETUPFAIL no tracked dragon");
        return false;
    }
    if (!streq(mode, "swap-light")) {
        struct object *shot = known_item(TV_SHOT, "Iron Shot", 1);
        bool at_boundary = false;
        for (int n = 1; n < 4000; ++n) {
            shot->weight = n;
            refresh_pack();
            if (borg_rs_carry_swap_weight_boundary()) {
                at_boundary = true;
                break;
            }
        }
        if (!at_boundary) {
            puts("SETUPFAIL no encumbrance boundary found");
            return false;
        }
    }
    int swaps = 0;
    int mismatches = 0;
    for (int pass = 0; pass < 10; ++pass) {
        int acted = borg_rs_carry_swap();
        if (acted < 0) return false;
        if (!acted) break;
        int predicted = -1;
        for (int i = 0; i < 6 && i < messages_num(); ++i) {
            if (sscanf(message_str(i), "# Swapping backup.  (%d", &predicted) == 1) break;
        }
        uint32_t first = borg_rs_carry_next_key();
        uint32_t item = borg_rs_carry_next_key();
        const char *slot = item ? strchr(all_letters_nohjkl, (int)item) : NULL;
        if (first != 'w' || !slot || predicted < 0) {
            puts("SETUPFAIL no valid swap command or danger prediction");
            return false;
        }
        struct object *obj = player->upkeep->inven[slot - all_letters_nohjkl];
        inven_wield(obj, wield_slot(obj));
        refresh_pack();
        borg_rs_carry_swap_weight_boundary();
        int actual = borg_rs_carry_danger_here(false);
        ++swaps;
        mismatches += predicted != actual;
        printf("predicted=%d actual=%d\n", predicted, actual);
    }
    printf("swaps=%d mismatches=%d\n", swaps, mismatches);
    return mismatches == 0;
}

static int scenario(void *state)
{
    if (prefix(mode, "sale-")) {
        require(shop_sale());
        ok;
    }
    if (prefix(mode, "swap-")) {
        require(swap_weight());
        ok;
    }
    if (prefix(mode, "dark-")) {
        require(dark_vein());
        ok;
    }
    if (prefix(mode, "dive-")) {
        require(stale_dive());
        ok;
    }
    if (prefix(mode, "desperate-")) {
        require(desperate_stairs());
        ok;
    }
    if (prefix(mode, "walk-")) {
        require(rest_walk());
        ok;
    }
    if (prefix(mode, "curse-")) {
        require(borg_rs_carry_stats(&player->state.stat_use));
        ok;
    }
    if (prefix(mode, "sight-")) {
        require(sight_line());
        ok;
    }
    if (prefix(mode, "rest-")) {
        require(corridor_rest());
        ok;
    }
    if (prefix(mode, "group-")) {
        require(group_messages());
        ok;
    }
    if (prefix(mode, "vein-")) {
        require(vein_choice());
        ok;
    }
    if (prefix(mode, "rubble-")) {
        require(prefix(mode, "rubble-danger") ? rubble_danger() : rubble_fields());
        ok;
    }
    if (prefix(mode, "beam-") || prefix(mode, "room-")) {
        require(lighting());
        ok;
    }
    if (prefix(mode, "lantern-")) {
        require(lantern_choice());
        ok;
    }
    if (prefix(mode, "phase-")) {
        require(phase_twitch());
        ok;
    }
    if (prefix(mode, "monster-")) {
        require(monster_speed_check());
        ok;
    }
    if (prefix(mode, "own-")) {
        require(own_grid());
        ok;
    }
    if (prefix(mode, "crush-")) {
        require(crush_choice());
        ok;
    }
    if (prefix(mode, "speed-")) {
        require(speed_flags());
    } else {
        require(cave_messages());
    }
    ok;
}

int teardown_tests(void *state)
{
    textui_prefs_free();
    cleanup_angband();
    term_nuke(&screen);
    angband_term[0] = NULL;
    return 0;
}

const char *suite_name = "rust-carry-v19";
struct test tests[] = { { "carry", scenario }, { NULL, NULL } };
