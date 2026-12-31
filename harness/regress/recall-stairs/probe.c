/* Native Track R recall and stair regression. */
#include "unit-test.h"
#include "test-utils.h"
#include "cave.h"
#include "game-world.h"
#include "init.h"
#include "main-borgh.h"
#include "mon-make.h"
#include "mon-util.h"
#include "obj-make.h"
#include "obj-pile.h"
#include "obj-tval.h"
#include "obj-util.h"
#include "object.h"
#include "z-color.h"
#include "z-quark.h"
#include "player.h"
#include "player-birth.h"
#include "player-calcs.h"
#include "player-util.h"
#include "ui-prefs.h"
#include "ui-term.h"

extern void borg_rs_init_recall_stairs_fixture(void);
extern void borg_rs_test_recall_stair_flow(void);
extern void borg_rs_test_recall_caution(void);
extern void borg_rs_test_monster_follow(void);
extern void borg_rs_test_near_monster_type(void);
extern void borg_rs_test_locate_existing_monster(void);
extern void borg_rs_test_locate_conversion(void);
extern void borg_rs_test_monster_tracking(void);
extern void borg_rs_test_object_tracking(uint32_t kidx, bool flavored, uint8_t screen_attr);
extern void borg_rs_test_tracking_evictions(void);
extern void borg_rs_test_spell_casting(bool learned);
extern void borg_rs_test_spread_admission(void);
extern void borg_rs_test_backup_swap_protection(void);
extern void borg_rs_test_los(void);
extern void borg_rs_test_projection_unknown_limit(void);
extern void borg_rs_test_cave_light(void);
extern void borg_rs_test_cave_view(void);
extern void borg_rs_test_item_price(uint32_t sword, uint8_t artifact, uint8_t ego, uint32_t dog);
static int spell_casting(void *state);
static term screen;

int setup_tests(void **state)
{
    const char *profile = getenv("BORG_RECALL_STAIR_PROFILE");
    if (!profile) return 1;
    set_file_paths();
    string_free(ANGBAND_DIR_USER);
    ANGBAND_DIR_USER = string_make(profile);
    if (!init_angband()) return 1;

    borgh_seed_set = true;
    borgh_seed = 655;
    Rand_quick = false;
    Rand_state_init(borgh_seed);
    bool caster = getenv("BORG_SPELL_FIXTURE") != NULL;
    if (!player_make_simple("Human", caster ? "Mage" : "Warrior", "RecallStairs")) return 1;
    if (caster) {
        tests[0] = (struct test){ "spell casting", spell_casting };
        tests[1].name = NULL;
    }
    term_init(&screen, 198, 66, 256);
    Term_activate(&screen);
    angband_term[0] = &screen;
    textui_prefs_init();

    cave = t_build_arena(24, 40);
    player->cave = cave_new(24, 40);
    player->depth = player->max_depth = cave->depth = player->cave->depth = 5;
    character_dungeon = true;
    player_place(cave, player, loc(18, 12));
    square_set_feat(cave, loc(19, 12), FEAT_MORE);
    player->upkeep->update |= PU_BONUS | PU_HP | PU_TORCH | PU_INVEN | PU_UPDATE_VIEW;
    update_stuff(player);
    player->chp = player->mhp;
    if (!caster) borg_rs_init_recall_stairs_fixture();
    return 0;
}

static int recall_stair_flow(void *state)
{
    borg_rs_test_recall_stair_flow();
    ok;
}

static int recall_caution(void *state)
{
    borg_rs_test_recall_caution();
    ok;
}

static int monster_follow(void *state)
{
    borg_rs_test_monster_follow();
    ok;
}

static int nearby_monsters(void *state)
{
    borg_rs_test_near_monster_type();
    ok;
}

static int locate_existing_monster(void *state)
{
    borg_rs_test_locate_existing_monster();
    ok;
}

static int locate_conversion(void *state)
{
    struct monster_race *grip = lookup_monster("Grip, Farmer Maggot's Dog");
    require(grip);
    require(place_new_monster(cave, loc(22, 12), grip, false, false,
        (struct monster_group_info){0}, ORIGIN_NONE));
    borg_rs_test_locate_conversion();
    ok;
}

static int monster_tracking(void *state)
{
    struct monster_race *kobold = lookup_monster("kobold");
    require(kobold);
    require(place_new_monster(cave, loc(26, 12), kobold, false, false,
        (struct monster_group_info){0}, ORIGIN_NONE));
    borg_rs_test_monster_tracking();
    ok;
}

static int object_tracking(void *state)
{
    struct object_kind *potion = lookup_kind(TV_POTION, lookup_sval(TV_POTION, "Healing"));
    require(potion && potion->flavor && potion->d_char == L'!');

    struct flavor *flavor = potion->flavor;
    uint8_t attr = potion->d_attr;
    potion->d_attr = COLOUR_RED;
    potion->flavor = NULL;
    borg_rs_test_object_tracking(potion->kidx, false, COLOUR_YELLOW);
    potion->flavor = flavor;
    borg_rs_test_object_tracking(potion->kidx, true, COLOUR_YELLOW);
    potion->d_attr = attr;
    ok;
}

static int tracking_evictions(void *state)
{
    struct object_kind *potion = lookup_kind(TV_POTION, lookup_sval(TV_POTION, "Healing"));
    require(potion);
    struct object *item = object_new();
    object_prep(item, potion, 5, AVERAGE);
    item->note = quark_add("borg ignore fixture");
    bool note = true;
    require(floor_carry(cave, loc(25, 12), item, &note));

    struct monster_race *kobold = lookup_monster("kobold");
    require(kobold);
    require(place_new_monster(cave, loc(27, 12), kobold, false, false,
        (struct monster_group_info){0}, ORIGIN_NONE));

    borg_rs_test_tracking_evictions();
    ok;
}

static int backup_swap_protection(void *state)
{
    int16_t max_depth = player->max_depth;
    player->max_depth = 50;
    borg_rs_test_backup_swap_protection();
    player->max_depth = max_depth;
    ok;
}

static int line_of_sight(void *state)
{
    borg_rs_test_los();
    ok;
}

static int projection_unknown_limit(void *state)
{
    borg_rs_test_projection_unknown_limit();
    ok;
}

static int cave_light(void *state)
{
    borg_rs_test_cave_light();
    ok;
}

static int cave_view(void *state)
{
    borg_rs_test_cave_view();
    ok;
}

static int item_price(void *state)
{
    int sword_sval = lookup_sval(TV_SWORD, "Long Sword");
    const struct object_kind *sword = lookup_kind(TV_SWORD, sword_sval);
    const struct object_kind *dog = lookup_kind(TV_RING, lookup_sval(TV_RING, "the Dog"));
    const struct artifact *artifact = lookup_artifact_name("Narthanc");
    const struct ego_item *ego = lookup_ego_item("of Slay Orc", TV_SWORD, sword_sval);
    require(sword && dog && artifact && ego);
    require(artifact->aidx > 0 && artifact->aidx <= UINT8_MAX);
    require(ego->eidx > 0 && ego->eidx <= UINT8_MAX && ego->eidx != artifact->aidx);
    require(sword->cost > 0 && artifact->cost > 0 && ego->cost > 0);
    require(artifact->cost != ego->cost);
    borg_rs_test_item_price(sword->kidx, artifact->aidx, ego->eidx, dog->kidx);
    ok;
}

static int spread_admission(void *state)
{
    borg_rs_test_spread_admission();
    ok;
}

static int spell_casting(void *state)
{
    const struct class_book *book = &player->class->magic.books[0];
    require(player->spell_flags && book->num_spells >= 4);
    sqinfo_on(square(cave, player->grid)->info, SQUARE_SEEN);

    const int missile = book->spells[0].sidx;
    const int phase = book->spells[3].sidx;
    player->spell_flags[missile] = PY_SPELL_FORGOTTEN;
    player->spell_flags[phase] = 0;
    borg_rs_test_spell_casting(false);
    player->spell_flags[phase] = PY_SPELL_LEARNED | PY_SPELL_WORKED;
    borg_rs_test_spell_casting(true);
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

const char *suite_name = "rust-recall-stairs";
struct test tests[] = {
    { "stair flow", recall_stair_flow },
    { "caution", recall_caution },
    { "monster follow", monster_follow },
    { "nearby monsters", nearby_monsters },
    { "locate existing monster", locate_existing_monster },
    { "locate conversion", locate_conversion },
    { "floor item tracking", object_tracking },
    { "monster tracking", monster_tracking },
    { "tracking evictions", tracking_evictions },
    { "flow spread admission", spread_admission },
    { "backup swap protection", backup_swap_protection },
    { "line of sight", line_of_sight },
    { "projection unknown limit", projection_unknown_limit },
    { "cave light", cave_light },
    { "cave view", cave_view },
    { "item price", item_price },
    { NULL, NULL },
};
