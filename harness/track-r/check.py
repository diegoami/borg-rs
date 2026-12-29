#!/usr/bin/env python3
"""Compare the typed candidate with the Rust donor and the frozen shadow build."""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor, as_completed
from dataclasses import dataclass
import hashlib
from importlib.machinery import SourceFileLoader
from importlib.util import module_from_spec, spec_from_loader
from itertools import islice
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
DONOR = "a4ccd0db06a35f680074a6a0218f1c5ab18285bf"
SHADOW_REFERENCE = "562907ebe6c43066f2b6555041a443269f8e28c1"
ZOO = "207efe2eddf6ea6fb6bf487dd87f08333222d502"
ZOO_SUITES = ("classes-18", "classes-18-300k")
ARMS = ("native", "check", "switch", "full")
ENTRIES = (
    "wall_like", "monster_danger", "grid_danger", "protection_from_evil",
    "sleep_danger", "crush_danger",
    "sleeping_adjustment", "condition_adjustment",
    "fear_weight", "regional_fear_limit",
    "player_cadence", "monster_moves", "threat_reach", "threat_reach_adjustment",
    "recovery_risk", "recovery_roll", "healing_rest", "mana_rest",
    "escape_casting_risk", "escape_threshold", "landing_risk", "level_escape_check", "level_escape_methods", "escape_landing_check", "escape_tier", "escape_spacing_check", "escape_stair_proximity", "desperate_stairs", "retreat_step",
    "caution_move", "emergency_escape", "rest_need", "cheap_recovery", "recovery_cure_gate", "recovery_rest_gate", "later_recovery",
    "rod_rest", "reduced_blow", "blow_hit_chance", "elemental_blow", "status_blow", "loss_blow",
    "blow_armor", "impact_blow", "elemental_spell", "summon_threat",
    "spell_effect_threat", "spell_mean", "spell_score", "utility_spell", "breath_threat",
    "special_spell_threat", "stair_rule", "back_away_danger", "back_away_tie", "critical_escape", "standard_escape", "retreat_route", "threat_speed",
    "combat_healing", "combat_condition_check", "combat_injury_check", "combat_injury_recipe", "healing_band", "healing_guard", "town_ware_needs", "town_ware_reduction", "town_admission", "healing_methods",
    "questor_stat_drains", "questor_healing_check", "questor_healing_order", "combat_healing_roll", "combat_cure", "threat_pressure", "caution_goal", "caution_response", "attack_selection", "defence_selection", "spell_attack_check", "spell_attack_profile", "spell_attack_failure", "spell_attack_estimate", "area_spell_cost", "special_melee_check", "special_melee_blows", "teleport_other_check", "teleport_other_failure", "teleport_other_sources", "emergency_defence_check", "emergency_defence_projection", "banishment_check", "mass_banishment_projection", "banishment_symbol_rank", "evil_banishment_projection", "morgoth_defence_check", "morgoth_teleport_score", "morgoth_banishment_weight", "reactive_detection_check", "reactive_detection_sources", "reactive_detection_duration", "defensive_position_check", "defensive_panel_direction", "throwing_check", "throwing_score", "defensive_terrain_check", "defensive_door_penalty", "attack_target_check", "missile_affinity", "unseen_spell_fear", "fear_grid_spread", "fear_region_spread", "defensive_ward_check", "defensive_ward_score", "reactive_blessing", "reactive_speed_projection", "reactive_speed_use", "physical_defence_check", "physical_buff_result", "physical_berserk_order", "resistance_defence_sources", "resistance_defence_projection", "melee_score", "melee_target",
    "melee_damage", "melee_hit", "melee_priority", "projectile_damage", "projectile_priority", "bolt_target_check", "bolt_target_score", "projectile_unmapped", "projectile_miss", "projectile_stopped_score", "projectile_collateral", "projectile_control_check", "projectile_control_reduction", "ranged_target", "ammo_choice", "spell_cost",
    "defence_failure", "defence_improvement", "defence_window", "resistance_projection", "attack_wait", "attack_wait_effects", "attack_roll",
    "device_failure", "device_readiness", "device_attack_check", "device_attack_score", "breath_choice", "activation_match", "pack_slot", "wear_preference", "wear_selection_check", "backup_swap",
    "trade_quantity", "store_price", "trade_preference", "buying_strategy", "buying_strategy_check", "trade_keys",
    "flow_risk", "flow_budget", "flow_tie", "flow_cell",
    "stair_eligibility", "up_stair_search", "dungeon_plan", "stair_leash", "recall_wait", "direct_grid",
    "level_stay", "level_timeout", "shop_rotation_hold", "level_exit_start",
    "departure_heading", "departure_return", "departure_travel", "town_departure",
    "dungeon_startup", "emergency_light", "stair_scumming", "bravery_fallback",
    "restock", "preparation", "minimum_early", "minimum_late",
    "weapon_power", "launcher_power", "mobility_power", "attribute_power", "equipment_flags", "activation_power", "equipment_protection",
    "inventory_supplies", "inventory_stats", "inventory_utility", "digger_power", "book_power",
    "pack_encumbrance", "formula_adjustments", "home_equipment", "home_inventory",
    "bounce", "breeders", "dungeon_guard", "money_rest", "money_movement", "excavation_plan",
    "swap_value", "swap_preference", "swap_check", "swap_enchant",
    "shop_urgency", "shop_guard", "shop_plan", "sell_greed", "sell_count_check",
    "junk_guard", "junk_value", "junk_preference",
    "disposal_check", "disposal_value", "disposal_rank",
    "cleanup_check", "quiver_capacity", "removal_preference",
    "use_check", "consumable_check", "use_order", "use_plan",
    "maintenance_check", "identify_score", "maintenance_plan",
    "buff_order", "resistance_activation_order", "buff_gate", "buff_failure", "buff_preference", "buff_result",
    "dark_target", "dark_check", "dark_clumsy", "dark_methods", "dark_extent",
    "terrain_flow_check", "terrain_flow_rock", "terrain_flow_plan",
    "recovery_flow_check", "recovery_flow_shapes", "recovery_flow_radius", "rest_safety_check",
    "secret_door_check", "secret_door_evidence", "secret_door_value", "secret_door_count",
    "twitchy_methods", "twitchy_draw", "twitchy_cell", "twitchy_move",
    "glyph_flow_check", "glyph_center", "glyph_rim", "glyph_methods",
    "local_direction", "local_shop_entry", "shoot_scoot_check",
    "detection_eligibility", "detection_order", "detection_needed", "detection_sources",
    "caution_lifecycle_check", "caution_bailout_order",
    "caution_travel_check", "caution_food_order",
    "late_caution_check", "late_cure_order",
    "recall_check", "recall_depth", "recall_order",
    "flow_terrain_check", "flow_digging_threshold", "flow_melt_sources",
    "flow_contact_check",
    "best_equipment_check", "best_equipment_slot", "best_equipment_next", "best_equipment_move",
    "trip_check", "trip_decision", "trip_heading", "trip_new_opportunity", "trip_learning", "trip_learning_gate",
    "live_town_check", "live_town_visit", "live_town_destination", "live_town_transaction", "live_town_dispatch",
    "targeted_escape_check",
    "wear_recharge_candidate", "wear_recharge_action",
    "ring_check", "ring_swap", "ring_score",
    "room_light_check", "room_light_scan", "room_light_sources",
    "light_upkeep", "beam_rays", "beam_bounds", "beam_allowed", "beam_sources",
    "monster_dig_check", "monster_dig_sources", "monster_dig_placements", "monster_dig_rank", "monster_dig_range",
    "monster_aim_check", "monster_aim_sources", "monster_aim_offsets",
    "monster_pursuit_check", "monster_pursuit_stair", "monster_pursuit_hall_check", "monster_pursuit_hall_step",
    "floor_item_check", "floor_item_stair", "floor_item_capacity", "floor_item_flow", "exploration_leash", "route_leash",
    "stair_prep_order", "stair_prep_check", "stair_prep_failure", "stair_prep_spells", "stair_prep_rest",
    "magic_play_check", "magic_test_prompt",
    "decurse_eligibility", "decurse_methods", "decurse_target",
    "equipment_closeout", "racial_traits", "bow_shots", "stat_modifiers", "main_weapon",
    "equipment_speed", "equipment_activations", "equipment_item", "equipment_stats_slays",
    "equipment_modifiers", "equipment_curses", "equipment_defences", "equipment_armour",
    "equipment_enchantments", "equipment_senses", "equipment_vulnerabilities", "ammo_enchantments", "ammo_scan", "inventory_food", "inventory_potions", "inventory_scrolls", "inventory_rods", "inventory_wands", "inventory_staves",
    "inventory_books", "inventory_fuel", "inventory_diggers", "inventory_utility_capabilities", "inventory_safety_capabilities",
    "inventory_oil_ammo", "inventory_supply_needs",
    "notice_swap_resistances", "notice_encumbrance", "notice_final_fight_stock",
    "swap_item_flags",
    "minimum_route",
    "equipment_curse_penalties", "equipment_stat_projection", "equipment_hp_adjustment",
    "equipment_spell_adjustments",
    "store_buy_eligibility", "store_sell_eligibility",
    "store_stack_compatible", "store_duplicate_holding",
    "home_grab_room", "home_existing_swap_slot", "home_deposit_candidate",
    "home_swap_candidate", "home_consider_grab", "home_consider_swap",
    "home_swap_ware", "home_increases_power", "home_preserves_power",
    "follow_kill_visibility", "follow_kill_start", "follow_kill_after_note", "follow_kill_draw",
    "follow_kill_destination", "follow_kill_relocation",
    "near_monster_distance", "near_monster_unique", "near_monster_summoner", "near_monster_threat",
    "locate_existing_monster", "locate_conversion_candidate",
    "tracked_monster_appearance", "new_monster_fear", "tracked_floor_item_glyph", "new_floor_item_value",
    "spell_cast_readiness", "spell_failure_rate", "spell_book_status",
    "flow_spread_blocked",
    "backup_swap_protection",
)
# Entries added after the frozen shadow reference. That build writes the check
# and switch receipts without them, so only the full arm can carry them: the
# full arm must report each one and reach it. Empty the set when the
# reference moves to a build that has them.
POST_REFERENCE_ENTRIES = frozenset({
    "equipment_closeout", "racial_traits", "bow_shots", "stat_modifiers", "main_weapon",
    "equipment_speed", "equipment_activations", "equipment_item", "equipment_stats_slays",
    "equipment_modifiers", "equipment_curses", "equipment_defences", "equipment_armour",
    "equipment_enchantments", "equipment_senses", "equipment_vulnerabilities", "ammo_enchantments", "ammo_scan", "inventory_food", "inventory_potions", "inventory_scrolls", "inventory_rods", "inventory_wands", "inventory_staves",
    "inventory_books", "inventory_fuel", "inventory_diggers", "inventory_utility_capabilities", "inventory_safety_capabilities",
    "inventory_oil_ammo", "inventory_supply_needs",
    "notice_swap_resistances", "notice_encumbrance", "notice_final_fight_stock",
    "swap_item_flags",
    "minimum_route",
    "equipment_curse_penalties", "equipment_stat_projection", "equipment_hp_adjustment",
    "equipment_spell_adjustments",
    "store_buy_eligibility", "store_sell_eligibility",
    "store_stack_compatible", "store_duplicate_holding",
    "home_grab_room", "home_existing_swap_slot", "home_deposit_candidate",
    "home_swap_candidate", "home_consider_grab", "home_consider_swap",
    "home_swap_ware", "home_increases_power", "home_preserves_power",
    "follow_kill_visibility", "follow_kill_start", "follow_kill_after_note", "follow_kill_draw",
    "follow_kill_destination", "follow_kill_relocation",
    "near_monster_distance", "near_monster_unique", "near_monster_summoner", "near_monster_threat",
    "locate_existing_monster", "locate_conversion_candidate",
    "tracked_monster_appearance", "new_monster_fear", "tracked_floor_item_glyph", "new_floor_item_value",
    "spell_cast_readiness", "spell_failure_rate", "spell_book_status",
    "flow_spread_blocked",
    "backup_swap_protection",
})
SAVED_COVERAGE = frozenset({
    "unseen_spell_fear",
    "minimum_late", "pack_encumbrance", "swap_value", "swap_preference", "swap_enchant",
    "reactive_detection_sources", "reactive_detection_duration", "banishment_symbol_rank", "mass_banishment_projection", "teleport_other_failure", "teleport_other_sources", "special_melee_check", "special_melee_blows", "projectile_unmapped", "projectile_stopped_score", "projectile_collateral", "projectile_control_check", "projectile_control_reduction", "rod_rest", "elemental_spell", "summon_threat", "breath_threat", "special_spell_threat",
    "defensive_ward_score", "reactive_blessing", "reactive_speed_projection", "reactive_speed_use", "resistance_defence_projection", "physical_buff_result", "healing_band", "healing_methods", "escape_stair_proximity", "level_escape_methods", "back_away_danger", "ammo_choice", "defence_improvement", "resistance_projection",
    "device_attack_score", "attack_wait_effects", "device_failure", "device_readiness", "activation_match", "backup_swap",
    "recall_wait", "recall_depth", "junk_value", "junk_preference", "disposal_value", "disposal_rank",
    "quiver_capacity", "removal_preference", "identify_score", "maintenance_plan",
    "decurse_methods", "decurse_target", "magic_test_prompt",
    "buff_order", "resistance_activation_order", "buff_failure", "buff_preference", "buff_result",
    "monster_aim_sources", "monster_aim_offsets",
    "monster_dig_sources", "monster_dig_placements", "monster_dig_rank", "monster_dig_range",
    "flow_digging_threshold", "flow_melt_sources",
    "best_equipment_slot", "best_equipment_next", "best_equipment_move", "wear_recharge_action", "ring_swap", "beam_sources", "dark_clumsy", "terrain_flow_rock", "terrain_flow_plan", "recovery_flow_shapes", "recovery_flow_radius",
    "secret_door_evidence", "secret_door_value", "secret_door_count", "local_shop_entry", "shoot_scoot_check",
})
TWITCHY_COVERAGE = ("twitchy_methods", "twitchy_draw", "twitchy_cell", "twitchy_move")
GLYPH_COVERAGE = ("glyph_flow_check", "glyph_center", "glyph_rim", "glyph_methods")
PATCHED_FULL_FOLLOW_COVERAGE = frozenset({
    "follow_kill_visibility", "follow_kill_start", "follow_kill_after_note",
    "follow_kill_draw", "follow_kill_destination", "follow_kill_relocation",
})
PATCHED_FULL_NEAR_MONSTER_COVERAGE = frozenset({
    "near_monster_distance", "near_monster_unique", "near_monster_summoner", "near_monster_threat",
})
OPTIONAL_DUNGEON_COVERAGE = frozenset({"town_ware_needs", "town_ware_reduction", "town_admission", "money_rest", "money_movement", "excavation_plan", "ring_score", "caution_bailout_order", "caution_food_order", "questor_healing_order", "combat_injury_check", "combat_injury_recipe", "area_spell_cost", "emergency_defence_projection", "morgoth_teleport_score", "morgoth_banishment_weight", "evil_banishment_projection", "defensive_door_penalty", "missile_affinity", "trip_decision", "trip_heading", "trip_new_opportunity", "trip_learning", "trip_learning_gate", "live_town_visit", "live_town_destination", "live_town_transaction", "live_town_dispatch", *TWITCHY_COVERAGE, *GLYPH_COVERAGE,
    # Fresh smoke runs may finish without scanning eligible pack or quiver ammunition.
    "ammo_enchantments",
    # Targeted fixtures may have no potion in the pack. Patched parity checks
    # aggregate potion coverage in each gameplay suite.
    "inventory_potions",
    # A fixture can reach the inventory scan without carrying any scrolls.
    "inventory_scrolls",
    # Device and supply availability varies across fixtures.
    "inventory_rods",
    "inventory_wands",
    "inventory_staves",
    "inventory_books",
    "inventory_fuel",
    "inventory_diggers",
    # The spell adjustment only runs for classes with a casting stat.
    # Home pairing and unknown item duplication depend on the inventory.
    # Patched full gameplay receipts require both across the suite.
    "store_stack_compatible", "store_duplicate_holding",
    "home_grab_room", "home_existing_swap_slot", "home_deposit_candidate",
    "home_swap_candidate", "home_consider_grab", "home_consider_swap",
    "home_swap_ware", "home_increases_power", "home_preserves_power",
    # Short runs can finish without following a missing tracked monster.
    *PATCHED_FULL_FOLLOW_COVERAGE,
    # Short fixtures may finish before classifying a tracked monster.
    *PATCHED_FULL_NEAR_MONSTER_COVERAGE,
    # Some captured routes never match a message to an existing monster.
    "locate_existing_monster", "locate_conversion_candidate",
    "tracked_monster_appearance", "new_monster_fear", "tracked_floor_item_glyph", "new_floor_item_value",
    "spell_cast_readiness", "spell_failure_rate", "spell_book_status",
    "flow_spread_blocked",
    "backup_swap_protection",
    "equipment_spell_adjustments",
})
FORMULA_COVERAGE = frozenset({"formula_adjustments", "book_power"})
MONEY_COVERAGE = frozenset({"money_rest", "money_movement"})
ZOO_COVERAGE = frozenset({"back_away_tie", "town_departure", "stair_scumming", "bravery_fallback",
                          "stair_prep_order", "stair_prep_check", "stair_prep_failure", "stair_prep_spells", "stair_prep_rest"})
ZOO_EFFECTS = ("stair_prep_selected",)
STREAMS = ("keys.log", "messages.log", "state.log", "summary.json")
EFFECTS_LOG = "track-r-effects.jsonl"
DUNGEON_PHASE_ACTIONS = {
    "Encounter": 18,
    "Resources": 21,
    "ResumeExploration": 5,
    "VaultSearch": 6,
    "DeepSearch": 4,
    "BraveContact": 2,
    "BraveVault": 7,
    "BraveSearch": 5,
    "BraveExplore": 13,
}
DUNGEON_PHASE_EFFECTS = tuple(f"dungeon_{phase}" for phase in DUNGEON_PHASE_ACTIONS)
CLEANUP_NOTES = {
    "cleanup_Floor": b"# Destroying floor item",
    "cleanup_Quiver": b"Bad ammo in quiver.",
    "cleanup_Equipment": b"Power w/o (",
}
ITEM_USE_EFFECTS = ("recharge_staff", "recharge_wand", "immediate_potion", "immediate_scroll")
MAINTENANCE_EFFECTS = ("maintenance_Identify", "maintenance_Armour", "maintenance_Hit",
                       "maintenance_Damage", "maintenance_Brand")
MAGIC_EFFECTS = ("magic_study_explicit", "magic_study_random", "magic_test_prompt", "magic_test_SelfTarget")
FLOOR_FLOW_NOTES = {"Collect": b"# Flowing toward item at cost ", "StairScum": b"# Flowing toward Scum item at cost "}
SAVED_EFFECTS = ("shoot_scoot_draws", "shop_reentry", "secret_door_flow_commit", "secret_door_search", "recovery_flow_commit", "terrain_flow_Vein", "terrain_flow_Vault", "dark_flow_commit", "monster_dig_corridor", "monster_aim_flow", "monster_pursuit_flow", "floor_item_Collect", "floor_item_StairScum", "buff_selected", *MAGIC_EFFECTS, "decurse_selection", "maintenance_Identify", "maintenance_Armour", *ITEM_USE_EFFECTS, *CLEANUP_NOTES, "removal_trial", "junk_trial", "junk_command", "disposal_trial",
                 "disposal_Space", "disposal_Overweight_consume", "disposal_Overweight_drop", "clear_combat_waiting", "wear_trial", "wear_command", "wear_selection_roll", "flow_tie_draw", "flow_cache_reset", "recall_wait",
                 "recall_answer_NoPrompt", "recall_answer_KeepDepth",
                 "trade_Buy", "trade_Sell", "trade_TakeFromHome", "trade_DepositAtHome",
                 "command_Buy", "command_Sell", "command_TakeFromHome", "command_DepositAtHome",
                 *DUNGEON_PHASE_EFFECTS)
REST_EFFECTS = {
    "healing": (("note", None), ("keys", ord("&")), ("reset_bounce", None),
                ("reset_invisibility", None)),
    "mana": (("note", None), ("keys", ord("*")), ("leave_shop", None)),
    "rod": (("note", None), ("reset_bounce", None), ("keys_100", None), ("leave_shop", None)),
}
EMERGENCY_CASTS = {
    1: ("DimensionDoor(90)", "TeleportSelf", "Portal"),
    2: ("ActivatePhase", "ReadPhase"),
    3: ("PhaseDoor(15)", "Portal"),
}
DIRECT_ESCAPE_ATTEMPTS = {
    False: (
        "DimensionDoor(5)", "TeleportSelf(5)", "Portal(5)", "ShadowShift(5)",
        "ReadTeleport", "StaffTeleportChecked", "ActivateTeleport", "LeaveLevel",
        "DimensionDoor(24)", "TeleportSelf(24)", "Portal(24)", "ShadowShift(24)",
        "StaffTeleport", "TeleportLevel(24)",
    ),
    True: ("ReadPhase", "ActivatePhase", "PhaseDoor(15)", "Portal(15)"),
}
STANDARD_ESCAPE_ATTEMPTS = {
    "TierTwoTeleport": (
        "DimensionDoor({strict})", "TeleportSelf({strict})", "Portal({strict})", "ShadowShift({strict})",
        "StaffTeleportChecked", "ActivateTeleport", "ReadTeleport",
        "DimensionDoor({fail})", "TeleportSelf({fail})", "Portal({fail})", "ShadowShift({fail})", "StaffTeleport",
    ),
    "TierTwoPhase": ("PhaseDoorUnchecked", "PortalUnchecked", "ReadPhase", "ActivatePhase"),
    "TierThreePhase": ("PhaseDoor({fail})", "Portal({fail})", "ActivatePhase", "ReadPhase"),
    "TierThreeTeleport": (
        "DimensionDoor({fail})", "TeleportSelf({fail})", "Portal({fail})", "ShadowShift({fail})",
        "ActivateTeleport", "StaffTeleportChecked", "ReadTeleport", "ActivatePhase",
    ),
    "TierThreeFallbackPhase": (
        "PhaseDoor({fail})", "Portal({fail})", "ShadowShift({fail})", "ActivatePhase", "ReadPhase",
    ),
    "TierFourPhase": (
        "PhaseDoor({fail})", "Portal({fail})", "ActivatePhase",
        "ShadowShift({fail})", "ReadPhase",
    ),
    "TierFourTeleport": (
        "DimensionDoor({fail})", "TeleportSelf({fail})", "Portal({fail})",
        "ActivateTeleport", "ShadowShift({fail})", "ReadTeleport",
        "StaffTeleportChecked",
    ),
    "TierFourFallbackPhase": (
        "PhaseDoor({fail})", "ActivatePhase", "ActivateTeleport",
        "ReadPhase",
    ),
    "TierFiveTeleport": (
        "DimensionDoor({fail})", "TeleportSelf({fail})", "Portal({fail})",
        "ShadowShift({fail})", "ActivateTeleport", "ReadTeleport",
        "StaffTeleportChecked",
    ),
    "TierFiveFallbackPhase": (
        "PhaseDoor({fail})", "ActivatePhase", "ReadPhase",
        "ActivateTeleport",
    ),
    "TierSixTeleport": (
        "DimensionDoor({fail})", "TeleportSelf({fail})", "Portal({fail})",
        "ActivateTeleport", "ReadTeleport", "StaffTeleportChecked",
    ),
    "ShootAndScoot": (
        "PhaseDoor({fail})", "Portal({fail})",
    ),
    "TierEightTeleport": (
        "DimensionDoor({fail})", "TeleportSelf({fail})", "Portal({fail})",
        "ActivateTeleport", "ReadTeleport", "StaffTeleportChecked",
        "LeaveLevel",
    ),
}
STANDARD_ESCAPE_ATTEMPTS["TierFivePhase"] = STANDARD_ESCAPE_ATTEMPTS["TierFourPhase"]
STANDARD_ESCAPE_ATTEMPTS["TierSixPhase"] = STANDARD_ESCAPE_ATTEMPTS["TierThreePhase"]
STANDARD_ESCAPE_ATTEMPTS["TierEightPhase"] = STANDARD_ESCAPE_ATTEMPTS["TierThreePhase"]
CAUTION_RESPONSES = {
    "DefendFirst": ("Defend", "Heal"),
    "HealFirst": ("Heal", "Defend"),
    "HealWhileFleeing": ("Heal", None),
    "KeepFleeing": (None, None),
}
PIN_FIELDS = ("parity_target", "upstream_commit", "upstream_borg_tree",
              "upstream_data_tree", "overlay_sha256")


def git(cwd, *args):
    return subprocess.check_output(["git", *args], cwd=cwd, text=True).strip()


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def read_id(path):
    return dict(line.split("=", 1) for line in path.read_text().splitlines() if "=" in line)


@dataclass(frozen=True)
class Build:
    source: Path
    binary: Path
    config: Path
    identity: dict
    build_id: dict

    @classmethod
    def load(cls, gate, commit, *, vanilla_caution=None):
        identity = read_id(gate / "identity")
        if identity.get("port_commit") != commit or identity.get("parity_target") != "vanilla":
            raise ValueError(f"{gate}: expected vanilla build at {commit}")
        source = gate / "source"
        binary = source / "build/rust/game/angband"
        build_id = read_id(source / "build/rust/BUILD_ID")
        if vanilla_caution is not None and build_id.get("vanilla_caution") != vanilla_caution:
            raise ValueError(f"{gate}: expected the {vanilla_caution} caution build")
        config = source / "harness/borg.txt"
        if (build_id.get("impl") != "rust"
                or any(build_id.get(key) != value for key, value in identity.items())
                or build_id.get("binary_sha256") != sha(binary)):
            raise ValueError(f"{gate}: Rust binary does not match its build identity")
        source_hash = subprocess.check_output(
            [source / "harness/identity.sh", "source-hash", "rust"], text=True
        ).strip()
        if build_id.get("source_sha256") != source_hash:
            raise ValueError(f"{gate}: staged sources differ from the Rust build inputs")
        for tree, field in (("lib", "upstream_data_tree"), ("src/borg", "upstream_borg_tree")):
            if git(source, "rev-parse", f"HEAD:angband/{tree}") != identity[field]:
                raise ValueError(f"{gate}: staged {tree} does not match {field}")
        if sha(config) != sha(source / "angband/src/borg/borg.txt"):
            raise ValueError(f"{gate}: harness config differs from vanilla")
        return cls(source, binary, config, identity, build_id)


def ensure_comparable(native, candidate):
    if any(native.identity[key] != candidate.identity[key] for key in PIN_FIELDS):
        raise ValueError("the donor and candidate use different Angband inputs")
    if sha(native.config) != sha(candidate.config):
        raise ValueError("the donor and candidate use different stock configuration")
    for tool in ("cc", "rustc"):
        if native.build_id[tool] != candidate.build_id[tool]:
            raise ValueError(f"the donor and candidate use different {tool} versions")


def receipt(path, mode):
    row = json.loads(path.read_text())
    if (not isinstance(row, dict) or row.get("schema") != "borg-rs/track-r@2"
            or row.get("mode") != mode):
        raise ValueError(f"{path}: expected Track R {mode} receipt")
    if mode == "full":
        callbacks = row.get("legacy_policy_callbacks")
        if type(callbacks) is not int or callbacks != 0:
            raise ValueError(f"{path}: full route must attest to zero legacy policy callbacks")
    entries = row["entries"]
    expected = [entry for entry in ENTRIES if mode == "full" or entry not in POST_REFERENCE_ENTRIES]
    if not isinstance(entries, dict) or set(entries) != set(expected):
        raise ValueError(f"{path}: expected receipt entries {', '.join(expected)}")
    counts = {}
    for entry in ENTRIES:
        if entry not in entries:
            counts[entry] = 0  # added after the frozen reference; not required of this arm
            continue
        audit = entries[entry]
        calls, mismatches = audit["calls"], audit["mismatches"]
        if type(calls) is not int or type(mismatches) is not int or not 0 <= mismatches <= calls:
            raise ValueError(f"{path}: malformed {entry} counts")
        if mismatches or audit["first"] is not None:
            raise ValueError(f"{path}: {entry} mismatches={mismatches}, first={audit['first']}")
        counts[entry] = calls
    # These passes run once for each slot admitted by notice_equipped_item_stats.
    if mode == "full":
        for entry in ("equipment_defences", "equipment_armour"):
            if counts[entry] != counts["equipment_curses"]:
                raise ValueError(f"{path}: {entry} must run once per equipment_curses call "
                                 f"({counts[entry]} vs {counts['equipment_curses']})")
        for entry in ("equipment_senses", "equipment_vulnerabilities"):
            if counts[entry] != counts["equipment_closeout"]:
                raise ValueError(f"{path}: {entry} must run once per equipment_closeout call "
                                 f"({counts[entry]} vs {counts['equipment_closeout']})")
        # Each equipment pass checks two weapon slots and six armour slots.
        enchantments = counts["equipment_enchantments"]
        expected_enchantments = 8 * counts["equipment_closeout"]
        if enchantments != expected_enchantments:
            raise ValueError(f"{path}: equipment_enchantments must run eight times per equipment_closeout call "
                             f"({enchantments} vs {expected_enchantments} expected)")
    return counts


def direct_escape_receipt(first, rows, path):
    phase = first.get("phase")
    if type(phase) is not bool:
        raise ValueError(f"{path}: invalid direct escape group")
    event = first
    for index, attempt in enumerate(DIRECT_ESCAPE_ATTEMPTS[phase]):
        if index:
            event = next(rows, {})
        if (event.get("event") != "direct_escape_attempt" or event.get("phase") is not phase
                or event.get("attempt") != attempt or type(event.get("succeeded")) is not bool):
            raise ValueError(f"{path}: invalid direct escape attempt order")
        if event["succeeded"]:
            break
    return "critical_phase" if phase else "critical_escape"


def standard_escape_receipt(start, rows, path):
    fail = start.get("allow_fail")
    attempts = STANDARD_ESCAPE_ATTEMPTS.get(start.get("stage"))
    if type(fail) is not int or fail not in (10, 25, 35) or attempts is None:
        raise ValueError(f"{path}: invalid standard escape group")
    for attempt in attempts:
        event = next(rows, {})
        if (event.get("event") != "standard_escape_attempt"
                or event.get("attempt") != attempt.format(fail=fail, strict=fail - 10)
                or type(event.get("succeeded")) is not bool):
            raise ValueError(f"{path}: invalid standard escape attempt order")
        if event["succeeded"]:
            break


def emergency_receipt(start, rows, path):
    stage, tried, succeeded = 0, 0, False
    casts = ()
    for event in rows:
        stage_finished = tried == len(casts)
        if event["event"] == "finish_mana":
            expected = start["full"] if succeeded else start["saved"]
            if ((not succeeded and not stage_finished) or event["succeeded"] is not succeeded
                    or event["value"] != expected):
                raise ValueError(f"{path}: invalid emergency mana resolution")
            return succeeded
        if event["event"] != "emergency_attempt" or succeeded:
            raise ValueError(f"{path}: invalid emergency attempt after mana borrow")
        new_stage = event["stage"]
        if new_stage != stage:
            if new_stage <= stage or not stage_finished:
                raise ValueError(f"{path}: emergency stages are out of order")
            stage, tried = new_stage, 0
            casts = EMERGENCY_CASTS[stage]
        if (tried >= len(casts) or event["cast"] != casts[tried]
                or type(event["succeeded"]) is not bool):
            raise ValueError(f"{path}: invalid emergency attempt order")
        tried += 1
        succeeded = event["succeeded"]
    raise ValueError(f"{path}: unfinished emergency mana borrow")


def critical_potion_draw(event, path):
    draw = event["draw"]
    if type(draw) is not int or not 0 <= draw < 100:
        raise ValueError(f"{path}: invalid cure critical rationing roll")


def cure_receipt(rows, path, counts):
    attempted, succeeded, pending_draw = False, False, False
    for event in rows:
        if event["event"] == "critical_potion_roll":
            if pending_draw or succeeded:
                raise ValueError(f"{path}: invalid recovery treatment order")
            critical_potion_draw(event, path)
            counts["critical_potion_roll"] += 1
            pending_draw = True
            continue
        if event["event"] == "end_cure":
            if pending_draw or not attempted or event["succeeded"] is not succeeded:
                raise ValueError(f"{path}: invalid cure outcome")
            return succeeded
        if (event["event"] != "treatment" or succeeded or type(event["succeeded"]) is not bool
                or not isinstance(event["treatment"], str)
                or (pending_draw and not event["treatment"].startswith(("CureCritical { force: false", "CureCriticalBelow(")))):
            raise ValueError(f"{path}: invalid recovery treatment order")
        attempted, succeeded, pending_draw = True, event["succeeded"], False
    raise ValueError(f"{path}: unfinished recovery cure")


def valid_fingerprint(checksum):
    return (isinstance(checksum, str) and len(checksum) == 16
            and all(digit in "0123456789abcdef" for digit in checksum))


# These standalone navigation observations may precede the stair outcome.
# The outcome and cleanup records must still arrive together and in order.
STAIR_OBSERVATIONS = {"flow_tie_draw", "flow_cache_reset", "dungeon_phase", "recall_wait", "level_timeout", "flow_contact", "flow_terrain_roll"}


def navigation_observation(event, counts, path):
    kind = event["event"]
    if kind == "flow_tie_draw":
        bound, draw = event["bound"], event["draw"]
        if type(bound) is not int or type(draw) is not int or not 2 <= bound <= 8 or not 0 <= draw < bound:
            raise ValueError(f"{path}: invalid flow tie draw")
    elif kind == "flow_cache_reset":
        if any(event[field] is not True for field in ("grid_flags_cleared", "queue_reset", "consumed")):
            raise ValueError(f"{path}: flow cache reset left stale state")
    elif kind == "dungeon_phase":
        phase, attempts, succeeded = event["phase"], event["attempts"], event["succeeded"]
        limit = DUNGEON_PHASE_ACTIONS[phase]
        if (type(attempts) is not int or type(succeeded) is not bool
                or not 1 <= attempts <= limit or (not succeeded and attempts != limit)):
            raise ValueError(f"{path}: invalid dungeon {phase} stop")
        counts[f"dungeon_{phase}"] += 1
    elif kind == "recall_wait":
        if event["queue_matches"] is not True:
            raise ValueError(f"{path}: recall wait did not queue its original keys")
    elif kind == "level_timeout":
        action, draw, direction = event["action"], event["draw"], event["direction"]
        if action == "RandomStair":
            if type(draw) is not int or not 0 <= draw < 100:
                raise ValueError(f"{path}: invalid level timeout stair draw")
            expected = -1 if draw < 50 else 1
        elif action in ("Ascend", "Stay") and draw is None:
            expected = -1 if action == "Ascend" else 0
        else:
            raise ValueError(f"{path}: invalid level timeout action or draw")
        if type(direction) is not int or direction != expected:
            raise ValueError(f"{path}: level timeout direction disagrees with action or draw")
    elif kind == "flow_contact":
        counts[f"flow_contact_{event['contact']}"] += 1
        return
    elif kind == "flow_terrain_roll":
        roll, draw = event["kind"], event["draw"]
        bounds = {"DoorPause": 100, "DoorAlternate": 100, "DigAbort": 500}
        if type(draw) is not int or not 0 <= draw < bounds[roll]:
            raise ValueError(f"{path}: invalid flow terrain draw")
        counts[f"flow_terrain_{roll}"] += 1
        return
    counts[kind] += 1


def effect_receipt(path, policy_calls):
    counts = dict.fromkeys(("recovery_draw", "combat_healing_draw", "attack_roll", "landing_draws", "shoot_scoot_draws", "healing_rest", "mana_rest", "rod_rest",
                           "stair_succeeded", "stair_failed", "caution_move", "caution_goal", "caution_response",
                           "critical_escape", "critical_phase", "standard_escape", "emergency_escape",
                           "emergency_kept_mana", "active_cures",
                           "successful_cures", "first_cures", "later_cures", "combat_cures",
                           "attack_selection", "defence_selection", "attack_decisions", "defence_decisions",
                           "resistance_projection", "clear_combat_waiting", "combat_wait", "junk_trial", "junk_command", "wear_trial", "wear_command", "wear_selection_roll",
                           "trade_trial", "trade_Buy", "trade_Sell", "trade_TakeFromHome",
                           "trade_DepositAtHome", "trade_command", "command_Buy", "command_Sell",
                           "command_TakeFromHome", "command_DepositAtHome", "flow_tie_draw", "flow_cache_reset",
                           "monster_pursuit_attempt", "monster_pursuit_flow",
                           "monster_aim_search", "monster_aim_flow", "monster_aim_no_target",
                           "monster_dig_attempt", "monster_dig_corridor", "monster_dig_direct", "monster_dig_summoner",
                           "dark_flow_attempt", "dark_flow_commit",
                           "terrain_flow_attempt", "terrain_flow_Vein", "terrain_flow_Light", "terrain_flow_Vault",
                           "recovery_flow_attempt", "recovery_flow_commit",
                           "secret_door_flow_attempt", "secret_door_flow_commit", "secret_door_search",
                           "twitchy_direction", "twitchy_keys", "twitchy_rest", "twitchy_move",
                           "glyph_created", "glyph_flow_attempt", "glyph_flow_commit", "shop_reentry",
                           "critical_potion_roll",
                           "bleeding_treatment_roll",
                           "combat_condition_Blindness", "combat_condition_ManaStaff",
                           "configured_buy_reserve", "configured_buy_learning",
                           "recall_answer_NoPrompt", "recall_answer_KeepDepth", "recall_answer_KeepEndgameDepth", "recall_answer_ResetDepth",
                           "late_caution_Fear", "late_caution_LowHp", "late_caution_Bleeding",
                           "caution_lifecycle_bailout", "caution_lifecycle_flee_danger",
                           "flow_terrain_DoorPause", "flow_terrain_DoorAlternate", "flow_terrain_DigAbort",
                           "flow_contact_Climb", "flow_contact_Attack", "flow_contact_ChestDisarm",
                           "flow_contact_ChestOpen", "flow_contact_Orb", "flow_contact_Pickup",
                           "flow_contact_DisableTrapActivation", "flow_contact_DisableTrapSpell", "flow_contact_DisarmTrap",
                           "best_equipment_StoreCurrent", "best_equipment_FetchHome",
                           "best_equipment_RemoveCurrent", "best_equipment_Wear",
                           "best_equipment_search", "best_equipment_improved", "trip_decision", "live_town_destination", "live_town_disabled", "live_town_confirmed_home", "live_town_confirmed_purchase",
                           "live_town_confirmed_sale", "live_town_rejected_home", "live_town_rejected_purchase",
                           "live_town_rejected_sale", "live_town_store", "live_town_drop", "targeted_escape", "wear_recharge_Rest", "wear_recharge_WearAndRest",
                           "ring_trial", "ring_swap_trial", "ring_change_Loose", "ring_change_Tight", "ring_change_Wear",
                           "room_lighting_WizardLight", "room_lighting_Light", "room_lighting_Darkness",
                           "panel_detection_General", "panel_detection_Monsters", "panel_detection_TrapsDoorsStairs",
                           "panel_detection_Traps", "panel_detection_Doors", "panel_detection_Walls", "panel_detection_Objects",
                           "light_wear", "light_refuel", "light_beam",
                           "stair_prep_selected", "stair_prep_low_heroism",
                           "floor_item_flow", "floor_item_Collect", "floor_item_StairScum",
                           "buff_selected", *MAGIC_EFFECTS, "decurse_selection", *MAINTENANCE_EFFECTS, *ITEM_USE_EFFECTS, *CLEANUP_NOTES, "removal_trial", "disposal_trial", "disposal_Space", "disposal_Overweight",
                           "disposal_Overweight_consume", "disposal_Overweight_drop",
                           "recall_wait", "dungeon_phase", "level_timeout", *DUNGEON_PHASE_EFFECTS), 0)
    with path.open() as stream:
        rows = (json.loads(line) for line in stream)
        for event in rows:
            kind = event["event"]
            if kind in ("recovery_draw", "combat_healing_draw", "attack_roll"):
                draw = event["draw"]
                if type(draw) is not int or not 0 <= draw < 100:
                    raise ValueError(f"{path}: invalid {kind} value {draw}")
                if kind == "attack_roll":
                    threshold = event["threshold"]
                    if type(threshold) is not int or not 0 <= threshold <= 100:
                        raise ValueError(f"{path}: invalid attack roll threshold {threshold}")
                counts[kind] += 1
            elif kind == "begin_cure":
                phase = event["pass"]
                if phase not in ("first", "later", "combat"):
                    raise ValueError(f"{path}: unknown recovery pass {phase}")
                counts[f"{phase}_cures"] += 1
                counts["active_cures"] += 1
                if cure_receipt(rows, path, counts):
                    counts["successful_cures"] += 1
            elif kind == "direct_escape_attempt":
                counts[direct_escape_receipt(event, rows, path)] += 1
            elif kind == "begin_standard_escape":
                standard_escape_receipt(event, rows, path)
                counts["standard_escape"] += 1
            elif kind == "borrow_mana":
                if emergency_receipt(event, rows, path):
                    counts["emergency_kept_mana"] += 1
                counts["emergency_escape"] += 1
            elif kind == "stair_choice":
                if not isinstance(event.get("rule"), str) or event.get("change") not in (
                    "AllowUp", "AllowDown", "BlockDown"
                ):
                    raise ValueError(f"{path}: invalid stair flag effect")
            elif kind == "resistance_projection":
                profile = event["profile"]
                if profile not in ("All", "Single(Fire)", "Single(Electricity)", "Single(Cold)",
                                   "Single(Acid)", "Single(Poison)"):
                    raise ValueError(f"{path}: unknown resistance projection")
                mask = 31 if profile == "All" else 1
                before, raised, restored = event["before"], event["raised"], event["restored"]
                if (any(type(value) is not int for value in (before, raised, restored, event["danger"]))
                        or not 0 <= before <= mask or raised != mask or restored != before):
                    raise ValueError(f"{path}: resistance projection did not restore its flags")
                counts[kind] += 1
            elif kind == "shop_reentry":
                if event["queue_matches"] is not True:
                    raise ValueError(f"{path}: selected shop reentry queued different keys")
                counts[kind] += 1
            elif kind == "glyph_created":
                if event["method"] not in ("Spell", "Scroll", "Activation") or event["tracked"] is not True:
                    raise ValueError(f"{path}: glyph creation did not record its method and target")
                counts[kind] += 1
            elif kind == "glyph_flow":
                committed, moved = (event[name] for name in ("committed", "moved"))
                if type(committed) is not bool or type(moved) is not bool or (moved and not committed):
                    raise ValueError(f"{path}: glyph flow executed out of order")
                counts["glyph_flow_attempt"] += 1
                counts["glyph_flow_commit"] += int(committed)
            elif kind == "twitchy_direction":
                direction, remaining = event["direction"], event["remaining"]
                if type(direction) is not int or direction not in range(10) or type(remaining) is not int or remaining not in range(21):
                    raise ValueError(f"{path}: invalid last-resort direction draw")
                counts[kind] += 1
            elif kind == "twitchy_keys":
                rest, direction, dig_first = (event[name] for name in ("rest", "direction", "dig_first"))
                if (type(rest) is not bool or type(direction) is not int or type(dig_first) is not bool
                        or (rest and (direction != 0 or dig_first))
                        or (not rest and direction not in (1, 2, 3, 4, 6, 7, 8, 9))
                        or event["queue_matches"] is not True):
                    raise ValueError(f"{path}: last-resort movement queued different keys")
                counts[kind] += 1
                counts["twitchy_rest" if rest else "twitchy_move"] += 1
            elif kind == "secret_door_search":
                if event["valid"] is not True:
                    raise ValueError(f"{path}: secret-door search recorded different counters")
                counts[kind] += 1
            elif kind == "secret_door_flow":
                committed, moved = (event[name] for name in ("committed", "moved"))
                if type(committed) is not bool or type(moved) is not bool or (moved and not committed):
                    raise ValueError(f"{path}: secret-door flow executed out of order")
                counts["secret_door_flow_attempt"] += 1
                counts["secret_door_flow_commit"] += int(committed)
            elif kind == "recovery_flow":
                count, committed, moved = (event[name] for name in ("count", "committed", "moved"))
                if (type(count) is not int or count < 1 or type(committed) is not bool
                        or type(moved) is not bool or (moved and not committed)):
                    raise ValueError(f"{path}: recovery flow executed out of order")
                counts["recovery_flow_attempt"] += 1
                counts["recovery_flow_commit"] += int(committed)
            elif kind == "terrain_flow":
                route, committed, moved = (event[name] for name in ("route", "committed", "moved"))
                if (route not in ("Vein", "Light", "Vault") or type(committed) is not bool
                        or type(moved) is not bool or (moved and not committed)):
                    raise ValueError(f"{path}: terrain flow executed out of order")
                counts["terrain_flow_attempt"] += 1
                counts[f"terrain_flow_{route}"] += int(committed)
            elif kind == "dark_flow":
                method, committed, moved = (event[name] for name in ("method", "committed", "moved"))
                if (method not in ("Torch", "TorchEdge", "Local", "Panel", "Level")
                        or type(committed) is not bool or type(moved) is not bool or (moved and not committed)):
                    raise ValueError(f"{path}: dark flow executed out of order")
                counts["dark_flow_attempt"] += 1
                counts["dark_flow_commit"] += int(committed)
            elif kind == "monster_dig":
                route, committed, moved = (event[name] for name in ("route", "committed", "moved"))
                corridors = ("Corridor(North)", "Corridor(South)", "Corridor(East)", "Corridor(West)")
                if (route not in (*corridors, "SummonerPath", "Center", "Monster")
                        or type(committed) is not bool or type(moved) is not bool
                        or (moved and (not committed or route == "SummonerPath"))):
                    raise ValueError(f"{path}: monster digging executed out of order")
                counts["monster_dig_attempt"] += 1
                effect = "corridor" if route in corridors else "summoner" if route == "SummonerPath" else "direct"
                counts[f"monster_dig_{effect}"] += int(committed)
            elif kind == "monster_aim":
                found, committed, moved = (event[name] for name in ("found", "committed", "moved"))
                if (event["restored"] is not True or any(type(value) is not bool for value in (found, committed, moved))
                        or (committed and not found) or (moved and not committed)):
                    raise ValueError(f"{path}: monster aim did not restore the player position or executed out of order")
                counts["monster_aim_search"] += 1
                counts["monster_aim_flow"] += int(committed)
                counts["monster_aim_no_target"] += int(not found)
            elif kind == "monster_pursuit":
                count, committed, moved = (event[name] for name in ("count", "committed", "moved"))
                if (type(count) is not int or count < 1 or type(committed) is not bool
                        or type(moved) is not bool or (moved and not committed)):
                    raise ValueError(f"{path}: invalid monster pursuit flow execution")
                counts["monster_pursuit_attempt"] += 1
                counts["monster_pursuit_flow"] += int(committed)
            elif kind == "stair_prep":
                prep, completed, previous, no_rest = (event[name] for name in ("prep", "completed", "previous", "no_rest"))
                timers = {"Speed": 5000, "Resistance": 21000, "FastCast": 6000, "Berserk": 10000,
                          "Heroism": 3000, "Regeneration": 6000, "SmiteEvil": 21000, "Venom": 18000,
                          "ProtectionFromEvil": None, "Bless": 11000}
                if prep not in timers or type(completed) is not bool or type(previous) is not int or type(no_rest) is not int:
                    raise ValueError(f"{path}: invalid stair preparation")
                if completed:
                    expected = timers[prep]
                    if (expected is not None and no_rest != expected) or (expected is None and no_rest % 1000):
                        raise ValueError(f"{path}: stair preparation set the wrong rest timer")
                    counts["stair_prep_selected"] += 1
                else:
                    if prep != "Heroism" or previous != no_rest:
                        raise ValueError(f"{path}: incomplete stair preparation changed the rest timer")
                    counts["stair_prep_low_heroism"] += 1
            elif kind == "floor_item_flow":
                purpose, count, committed, moved = (event[name] for name in ("purpose", "count", "committed", "moved"))
                if (purpose not in FLOOR_FLOW_NOTES or type(count) is not int or count < 1
                        or type(committed) is not bool or type(moved) is not bool or (moved and not committed)):
                    raise ValueError(f"{path}: invalid floor item flow execution")
                counts[kind] += 1
                counts[f"floor_item_{purpose}"] += int(committed)
            elif kind == "buff_selected":
                buff, score, executed = (event[name] for name in ("buff", "score", "executed_score"))
                if (type(buff) is not int or buff not in range(15) or buff == 13
                        or type(score) is not int or score <= 0
                        or type(executed) is not int or executed not in (0, 1 if buff == 6 else score)
                        or event["simulated"] is not False):
                    raise ValueError(f"{path}: selected buff did not finish in execution mode")
                counts[kind] += 1
            elif kind == "magic_study":
                if type(event["explicit"]) is not bool or event["queue_matches"] is not True:
                    raise ValueError(f"{path}: selected study queued a different book or spell")
                counts["magic_study_explicit" if event["explicit"] else "magic_study_random"] += 1
            elif kind == "magic_test_prompt":
                if (event["prompt"] not in ("None", "SelfTarget", "MonsterType")
                        or event["queue_matches"] is not True):
                    raise ValueError(f"{path}: spell test queued a different prompt")
                counts[kind] += 1
                if event["prompt"] == "SelfTarget":
                    counts["magic_test_SelfTarget"] += 1
            elif kind == "decurse_selection":
                if (event["method"] not in ("Scroll", "Staff", "Spell", "StarScroll", "Activation", "SecondActivation")
                        or event["queue_matches"] is not True):
                    raise ValueError(f"{path}: selected curse removal queued a different target")
                counts[kind] += 1
            elif kind == "maintenance_selection":
                selection = f"maintenance_{event['selection']}"
                if selection not in MAINTENANCE_EFFECTS or event["queue_matches"] is not True:
                    raise ValueError(f"{path}: selected maintenance action queued a different target")
                counts[selection] += 1
            elif kind == "recharge_selection":
                if type(event["staff"]) is not bool or event["queue_matches"] is not True:
                    raise ValueError(f"{path}: selected recharge queued a different target")
                counts["recharge_staff" if event["staff"] else "recharge_wand"] += 1
            elif kind == "used_immediate_item":
                if type(event["scroll"]) is not bool:
                    raise ValueError(f"{path}: invalid immediate item kind")
                counts["immediate_scroll" if event["scroll"] else "immediate_potion"] += 1
            elif kind == "cleanup_command":
                action = f"cleanup_{event['action']}"
                if action not in CLEANUP_NOTES or event["queue_matches"] is not True:
                    raise ValueError(f"{path}: selected cleanup command queued different keys")
                counts[action] += 1
            elif kind == "removal_trial":
                if event["equipment_restored"] is not True or event["pack_empty"] is not True:
                    raise ValueError(f"{path}: removal trial did not restore equipment and the pack hole")
                counts[kind] += 1
            elif kind == "disposal_trial":
                if event["path"] not in ("Space", "Overweight") or event["restored"] is not True:
                    raise ValueError(f"{path}: disposal trial did not restore its slot")
                counts[kind] += 1
            elif kind == "disposal_command":
                route, consumed = event["path"], event["consumed"]
                if route not in ("Space", "Overweight") or type(consumed) is not bool or event["queued"] is not True:
                    raise ValueError(f"{path}: selected disposal did not queue its effect")
                counts[f"disposal_{route}"] += 1
                if route == "Overweight":
                    counts["disposal_Overweight_consume" if consumed else "disposal_Overweight_drop"] += 1
            elif kind == "junk_trial":
                if event["restored"] is not True:
                    raise ValueError(f"{path}: junk trial did not restore its slot")
                counts[kind] += 1
            elif kind == "junk_command":
                if event["queue_matches"] is not True:
                    raise ValueError(f"{path}: selected junk command queued different keys")
                counts[kind] += 1
            elif kind == "wear_trial":
                if (event["pack_restored"] is not True or event["equipment_restored"] is not True
                        or type(event["hole_quantity"]) is not int or event["hole_quantity"] != 0):
                    raise ValueError(f"{path}: wear trial did not restore its slots")
                counts[kind] += 1
            elif kind == "wear_command":
                if type(event["remove_ring"]) is not bool or event["queue_matches"] is not True:
                    raise ValueError(f"{path}: selected wear command queued different keys")
                counts[kind] += 1
            elif kind == "trade_trial":
                trial = event["trial"]
                if trial not in ("Buy", "Sell", "TakeFromHome", "DepositAtHome"):
                    raise ValueError(f"{path}: invalid trade trial {trial}")
                if event["inventory_restored"] is not True or event["ware_restored"] is not True:
                    raise ValueError(f"{path}: {trial} trade trial did not restore its slots")
                counts[kind] += 1
                counts[f"trade_{trial}"] += 1
            elif kind == "trade_command":
                trial = event["trial"]
                if trial not in ("Buy", "Sell", "TakeFromHome", "DepositAtHome"):
                    raise ValueError(f"{path}: invalid trade command {trial}")
                if event["queue_matches"] is not True or event["goals_cleared"] is not True:
                    raise ValueError(f"{path}: {trial} trade command order or goal reset differs")
                counts[kind] += 1
                counts[f"command_{trial}"] += 1
            elif kind in STAIR_OBSERVATIONS:
                navigation_observation(event, counts, path)
            elif kind == "clear_combat_waiting":
                if event["waiting"] is not False:
                    raise ValueError(f"{path}: combat wait flag was not cleared")
                counts[kind] += 1
            elif kind == "combat_wait":
                wait = [event, *islice(rows, 2)]
                labels = tuple(row["effect"] for row in wait)
                if (labels != ("QueueWait", "NoteMonster", "SetWaiting")
                        or any(row["event"] != kind for row in wait)):
                    raise ValueError(f"{path}: invalid combat wait effect order")
                counts[kind] += 1
            elif kind == "combat_scores":
                domain, candidates, best = event["domain"], event["candidates"], event["best"]
                index, score, executed = best["index"], best["score"], event["executed"]
                if (domain not in ("Attack", "Defence") or type(candidates) is not int or candidates <= 0
                        or not valid_fingerprint(event["checksum"])
                        or type(index) is not int or type(score) is not int
                        or not ((index == -1 and score == 0 and executed is None)
                                or (0 <= index < candidates and score > 0 and type(executed) is int))):
                    raise ValueError(f"{path}: invalid combat score selection")
                counts[f"{domain.lower()}_selection"] += candidates
                counts[f"{domain.lower()}_decisions"] += 1
            elif kind == "caution_response":
                planned = CAUTION_RESPONSES[event["response"]]
                attempted, succeeded = tuple(event["attempted"]), event["succeeded"]
                if (type(succeeded) is not bool
                        or (succeeded and (planned[0] is None or attempted not in (planned, (planned[0], None))))
                        or (not succeeded and attempted != planned)):
                    raise ValueError(f"{path}: invalid caution response order")
                counts[kind] += 1
            elif kind == "begin_caution_goal":
                goal, active = event.get("goal"), event.get("active")
                if goal not in ("Leaving", "Fleeing") or type(active) is not bool:
                    raise ValueError(f"{path}: invalid caution goal")
                if not active:
                    expected = [{"event": "caution_goal", "goal": goal, "effect": effect}
                                for effect in ("Note", "Set")]
                    if list(islice(rows, len(expected))) != expected:
                        raise ValueError(f"{path}: invalid caution goal effect order")
                counts["caution_goal"] += 1
            elif kind == "caution_move":
                move = [event, *islice(rows, 3)]
                labels = tuple(row["effect"] for row in move)
                if (labels != ("set_goal", "note", "queue_step", "clear_flow")
                        or any(row["event"] != kind for row in move)
                        or move[0]["step"] != move[2]["step"]):
                    raise ValueError(f"{path}: invalid caution movement effect order")
                counts[kind] += 1
            elif kind == "wear_selection_roll":
                draw = event["draw"]
                if type(draw) is not int or not 0 <= draw < 100:
                    raise ValueError(f"{path}: invalid wear selection roll")
                counts[kind] += 1
            elif kind == "bleeding_treatment_roll":
                draw = event["draw"]
                if type(draw) is not int or not 0 <= draw < 100:
                    raise ValueError(f"{path}: invalid bleeding treatment roll")
                counts[kind] += 1
            elif kind == "combat_condition_roll":
                source, draw = event["kind"], event["draw"]
                if source not in ("Blindness", "ManaStaff") or type(draw) is not int or not 0 <= draw < 100:
                    raise ValueError(f"{path}: invalid combat condition roll")
                counts[f"combat_condition_{source}"] += 1
            elif kind == "critical_potion_roll":
                critical_potion_draw(event, path)
                counts[kind] += 1
            elif kind == "configured_purchase":
                learning = event["learning"]
                if type(learning) is not bool:
                    raise ValueError(f"{path}: invalid configured purchase mode")
                counts["configured_buy_learning" if learning else "configured_buy_reserve"] += 1
            elif kind == "recall_answer":
                answer = event["answer"]
                if answer not in ("NoPrompt", "KeepDepth", "KeepEndgameDepth", "ResetDepth"):
                    raise ValueError(f"{path}: invalid Recall depth answer")
                counts[f"recall_answer_{answer}"] += 1
            elif kind == "late_caution_roll":
                source, draw = event["kind"], event["draw"]
                if source not in ("Fear", "LowHp", "Bleeding") or type(draw) is not int or not 0 <= draw < 100:
                    raise ValueError(f"{path}: invalid late caution roll")
                counts[f"late_caution_{source}"] += 1
            elif kind == "caution_lifecycle":
                counts[f"caution_lifecycle_{event['action']}"] += 1
            elif kind == "best_equipment_step":
                if event.get("queue_matches") is not True:
                    raise ValueError(f"{path}: invalid best equipment choice queue")
                counts[f"best_equipment_{event['movement']}"] += 1
            elif kind == "best_equipment_search":
                initial, selected = event["initial"], event["selected"]
                if type(initial) is not int or type(selected) is not int or selected < initial or event.get("restored") is not True:
                    raise ValueError(f"{path}: invalid best equipment score or restoration")
                counts[kind] += 1
                counts["best_equipment_improved"] += selected > initial
            elif kind == "trip_decision":
                target = event["target"]
                if (type(target) is not int or not 1 <= target <= 127
                        or event["action"] not in ("continue", "descend", "ascend", "return")
                        or type(event.get("applied")) is not bool):
                    raise ValueError(f"{path}: invalid trip decision")
                counts[kind] += int(event["applied"])
            elif kind == "live_town_disabled":
                counts[kind] += 1
            elif kind == "live_town_settlement":
                if type(event.get("confirmed")) is not bool:
                    raise ValueError(f"{path}: invalid town settlement")
                outcome = "confirmed" if event["confirmed"] else "rejected"
                counts[f"live_town_{outcome}_{event['kind']}"] += 1
            elif kind == "live_town_store":
                if type(event.get("executed")) is not bool:
                    raise ValueError(f"{path}: invalid town store execution")
                counts[kind] += event["executed"]
            elif kind == "live_town_drop":
                if event.get("queue_matches") is not True:
                    raise ValueError(f"{path}: invalid town drop queue")
                counts[kind] += 1
            elif kind == "live_town_destination":
                action, shop, ware, item = (event[key] for key in ("action", "shop", "ware", "item"))
                bounds_match = {
                    1: 0 <= shop <= 6 and ware >= 0 and item == -1,
                    2: shop == 7 and ware >= 0 and item == -1,
                    3: 0 <= shop <= 6 and ware == -1 and item >= 0,
                    4: shop == 7 and ware >= 0 and item == -1,
                    5: shop == 7 and ware == -1 and item >= 0,
                    6: shop == -1 and ware == -1 and item >= 0,
                }
                if not bounds_match.get(action, False):
                    raise ValueError(f"{path}: invalid live town destination")
                counts[kind] += 1
            elif kind == "targeted_escape":
                if (type(event.get("x")) is not int or event["x"] <= 0
                        or type(event.get("y")) is not int or event["y"] <= 0
                        or event.get("queue_matches") is not True):
                    raise ValueError(f"{path}: invalid targeted escape")
                counts[kind] += 1
            elif kind == "wear_recharge":
                if event.get("queue_matches") is not True:
                    raise ValueError(f"{path}: invalid equipment recharge queue")
                counts[f"wear_recharge_{event['action']}"] += 1
            elif kind == "ring_trial":
                if event.get("pack_restored") is not True or event.get("loose_empty") is not True:
                    raise ValueError(f"{path}: initial ring trial left changed inventory")
                counts[kind] += 1
            elif kind == "ring_swap_trial":
                if event.get("right_restored") is not True or event.get("hole_empty") is not True:
                    raise ValueError(f"{path}: ring swap trial left changed inventory")
                counts[kind] += 1
            elif kind == "ring_change":
                if event.get("queue_matches") is not True:
                    raise ValueError(f"{path}: invalid selected ring queue")
                counts[f"ring_change_{event['change']}"] += 1
            elif kind == "room_lighting":
                counts[f"room_lighting_{event['action']}"] += 1
            elif kind == "panel_detection":
                counts[f"panel_detection_{event['detection']}"] += 1
            elif kind == "light_item":
                if event.get("command") not in (ord("w"), ord("F")) or event.get("queue_matches") is not True:
                    raise ValueError(f"{path}: invalid light item queue")
                counts["light_wear" if event["command"] == ord("w") else "light_refuel"] += 1
            elif kind == "light_beam":
                if event.get("direction") not in (2, 4, 6, 8) or event.get("queue_matches") is not True:
                    raise ValueError(f"{path}: invalid light beam direction queue")
                counts[kind] += 1
            elif kind == "shoot_scoot_draws":
                pairs, checksum, scary = event["pairs"], event["checksum"], event["scary"]
                if (type(pairs) is not int or pairs < 100
                        or type(scary) is not int or not 0 <= scary <= 800
                        or not valid_fingerprint(checksum)):
                    raise ValueError(f"{path}: invalid shoot-and-scoot draws")
                counts[kind] += 1
            elif kind == "landing_draws":
                pairs, checksum, scary = event["pairs"], event["checksum"], event["scary"]
                if (event["distance"] not in (10, 100) or type(pairs) is not int or pairs < 100
                        or type(scary) is not int or not 0 <= scary <= 100
                        or not valid_fingerprint(checksum)):
                    raise ValueError(f"{path}: invalid landing draws")
                counts[kind] += 1
            elif kind == "rest":
                rest_kind = event["kind"]
                expected = REST_EFFECTS[rest_kind]
                rest = [event, *islice(rows, len(expected) - 1)]
                if (any(row.get("event") != "rest" or row.get("kind") != rest_kind for row in rest)
                        or tuple((row["effect"], row.get("command")) for row in rest) != expected):
                    raise ValueError(f"{path}: invalid {rest_kind} rest effect order")
                counts[f"{rest_kind}_rest"] += 1
            elif kind == "desperate":
                result = next(rows, {})
                while result.get("event") in STAIR_OBSERVATIONS:
                    navigation_observation(result, counts, path)
                    result = next(rows, {})
                closed = next(rows, {})
                if (event.get("active") is not True or closed != {"event": "desperate", "active": False}
                        or result.get("event") != "stair_flow"
                        or type(result.get("up")) is not bool
                        or type(result.get("succeeded")) is not bool):
                    raise ValueError(f"{path}: invalid desperate stair attempt order")
                counts["stair_succeeded" if result["succeeded"] else "stair_failed"] += 1
            else:
                raise ValueError(f"{path}: unknown observed effect {kind}")
    for effect, policy in (("recovery_draw", "recovery_roll"),
                           ("combat_healing_draw", "combat_healing_roll"),
                           ("attack_roll", "attack_roll"),
                           ("combat_cures", "combat_cure"),
                           ("resistance_projection", "resistance_projection"),
                           ("combat_wait", "attack_wait_effects"),
                           ("twitchy_direction", "twitchy_draw"),
                           ("twitchy_keys", "twitchy_move"),
                           ("terrain_flow_attempt", "terrain_flow_plan"),
                           ("monster_dig_attempt", "monster_dig_range"),
                           ("monster_aim_search", "monster_aim_offsets"),
                           ("stair_prep_selected", "stair_prep_rest"),
                           ("floor_item_flow", "floor_item_flow"),
                           ("magic_test_prompt", "magic_test_prompt"),
                           ("decurse_selection", "decurse_target"),
                           ("junk_trial", "junk_preference"),
                           ("disposal_trial", "disposal_rank"),
                           ("removal_trial", "removal_preference"),
                           ("wear_trial", "wear_preference"),
                           ("trade_trial", "trade_preference"),
                           ("trade_command", "trade_keys"),
                           ("level_timeout", "level_timeout"),
                           ("dungeon_phase", "dungeon_plan"),
                           ("attack_selection", "attack_selection"), ("defence_selection", "defence_selection"), ("landing_draws", "landing_risk"),
                           ("healing_rest", "healing_rest"), ("mana_rest", "mana_rest"),
                           ("rod_rest", "rod_rest"),
                           ("caution_response", "caution_response"), ("caution_goal", "caution_goal"), ("caution_move", "caution_move"), ("critical_escape", "critical_escape"),
                           ("standard_escape", "standard_escape"), ("emergency_escape", "emergency_escape")):
        if counts[effect] != policy_calls[policy]:
            raise ValueError(f"{path}: {effect} count disagrees with {policy} calls")
    if counts["secret_door_search"] * 9 != policy_calls["secret_door_count"]:
        raise ValueError(f"{path}: secret-door search must record nine grid counters")
    return {"sha256": sha(path), "counts": counts}


def coverage_entries(*, saved=False, zoo=False):
    # Required inventory food coverage relies on the pinned fixtures carrying
    # food through an inventory refresh. Preserve that when updating fixtures.
    return tuple(entry for entry in ENTRIES
                 if entry != "formula_adjustments" and entry not in OPTIONAL_DUNGEON_COVERAGE
                 and (saved or entry not in SAVED_COVERAGE)
                 and (zoo or entry not in ZOO_COVERAGE))


PANEL_DETECTION_NOTES = {
    "General": b"# Checking for traps, doors, and evil.",
    "Monsters": b"# Checking for monsters.",
    "TrapsDoorsStairs": b"# Checking for traps, doors & stairs.",
    "Traps": b"# Checking for traps.",
    "Doors": b"# Checking for doors.",
    "Walls": b"# Checking for walls.",
    "Objects": b"# Checking for objects.",
}


def check_panel_detection(path, counts):
    notes = Counter(
        line.split(b" ", 3)[-1]
        for line in path.read_bytes().splitlines()
        if not line.startswith(b"0 0 ") and b" # Checking for " in line
    )
    for detection, note in PANEL_DETECTION_NOTES.items():
        if notes[note] != counts[f"panel_detection_{detection}"]:
            raise ValueError(f"{path}: expected one panel detection effect per {detection} note")


def comparison(paths, builds, diff, output, outcomes, planned_cells, required_entries=ENTRIES,
               *, required_effects=()):
    failures, pairs = [], []
    coverage = {mode: dict.fromkeys(ENTRIES, 0) for mode in ARMS[1:]}
    effect_coverage = {mode: Counter() for mode in ARMS[1:]}
    examined = set()
    for name, dirs in paths.items():
        row = {"start": name, "arms": {}, "matches": {}}
        if set(dirs) != set(ARMS):
            failures.append(f"{name}: expected arms {', '.join(ARMS)}, got {', '.join(sorted(dirs))}")
        for arm, directory in dirs.items():
            examined.add(directory)
            try:
                outcome = outcomes[name][arm]
                if outcome not in ("turn_cap", "death", "completion"):
                    raise ValueError(f"unexpected outcome {outcome}")
                stream_hashes = {file: sha(directory / file) for file in STREAMS}
                config_hash = sha(directory / "user/borg.txt")
                row["arms"][arm] = {"outcome": outcome, "sha256": stream_hashes,
                                    "config_sha256": config_hash}
                if arm == "native":
                    if (directory / "track-r.json").exists() or (directory / EFFECTS_LOG).exists():
                        raise ValueError("native donor emitted a candidate receipt")
                else:
                    counts = receipt(directory / "track-r.json", arm)
                    effects = effect_receipt(directory / EFFECTS_LOG, counts)
                    check_panel_detection(directory / "messages.log", effects["counts"])
                    if {"junk_command", "removal_trial", "recharge_staff", "maintenance_Identify", "buff_selected", "floor_item_Collect", "stair_prep_selected", "monster_pursuit_flow", "monster_aim_flow", "monster_dig_corridor", "dark_flow_commit", "terrain_flow_Vein", "terrain_flow_Vault", "recovery_flow_commit", "secret_door_flow_commit", "secret_door_search", "shop_reentry"}.intersection(required_effects):
                        messages = (directory / "messages.log").read_bytes()
                    if "wear_recharge_Rest" in required_effects or "wear_recharge_WearAndRest" in required_effects:
                        notes = (directory / "messages.log").read_bytes().splitlines()
                        notes = [line for line in notes if not line.startswith(b"0 0 ")]
                        rests = sum(b"# Waiting for '" in line and b"to Recharge." in line for line in notes)
                        wears = sum(b"# Swapping Item for Recharge." in line for line in notes)
                        if (rests != effects["counts"]["wear_recharge_Rest"]
                                or wears != effects["counts"]["wear_recharge_WearAndRest"]):
                            raise ValueError(f"{directory}: expected one queue for each selected recharge action")
                    if "light_beam" in required_effects:
                        notes = (directory / "messages.log").read_bytes().splitlines()
                        beams = sum(b"# Illuminating this hallway" in line
                                    for line in notes if not line.startswith(b"0 0 "))
                        if beams != effects["counts"]["light_beam"]:
                            raise ValueError(f"{directory}: expected one direction key for each hallway beam")
                    if "shoot_scoot_draws" in required_effects:
                        notes = (directory / "messages.log").read_bytes().splitlines()
                        simulations = sum(b"Shoot'N'Scoot. scary squares: " in line
                                          for line in notes if not line.startswith(b"0 0 "))
                        if simulations != effects["counts"]["shoot_scoot_draws"]:
                            raise ValueError(f"{directory}: expected one receipt for each shoot-and-scoot result")
                    if "junk_command" in required_effects:
                        if messages.count(b"# Dropping junk ") != effects["counts"]["junk_command"]:
                            raise ValueError(f"{directory}: expected one queue for each selected junk drop")
                        selections = [line for line in messages.splitlines() if b"# Junking " in line]
                        if "disposal_Space" in required_effects:
                            for route, reason in (("Space", b" gold (full)"), ("Overweight", b" power (slow)")):
                                notes = sum(reason in line for line in selections)
                                if notes != effects["counts"][f"disposal_{route}"]:
                                    raise ValueError(f"{directory}: expected one queue for each {route} selection")
                    if "removal_trial" in required_effects:
                        for action, note in CLEANUP_NOTES.items():
                            if messages.count(note) != effects["counts"][action]:
                                raise ValueError(f"{directory}: expected one queue for each {action} selection")
                    if "recharge_staff" in required_effects:
                        selected = sum(b"Recharging " in line and b" with current charge of " in line
                                       for line in messages.splitlines())
                        if selected != effects["counts"]["recharge_staff"] + effects["counts"]["recharge_wand"]:
                            raise ValueError(f"{directory}: expected one target for each selected recharge")
                    if "maintenance_Identify" in required_effects:
                        if messages.count(b"# Identifying ") != effects["counts"]["maintenance_Identify"]:
                            raise ValueError(f"{directory}: expected one target for each identification")
                    if "stair_prep_selected" in required_effects:
                        if messages.count(b" before leaving level.") != effects["counts"]["stair_prep_selected"]:
                            raise ValueError(f"{directory}: expected one completed preparation per departure spell note")
                    if {"floor_item_Collect", "monster_pursuit_flow", "monster_aim_flow", "monster_dig_corridor", "dark_flow_commit", "terrain_flow_Vein", "terrain_flow_Vault", "recovery_flow_commit", "secret_door_flow_commit", "secret_door_search", "shop_reentry"}.intersection(required_effects):
                        # Captured saves can carry old notes marked with a zero key and turn.
                        replayed = [line for line in messages.splitlines() if not line.startswith(b"0 0 ")]
                        flow_notes = {f"floor_item_{purpose}": note for purpose, note in FLOOR_FLOW_NOTES.items()}
                        flow_notes["monster_pursuit_flow"] = b"# Flowing toward kill at cost "
                        flow_notes["monster_aim_flow"] = b"# Flowing toward targetable position at cost "
                        flow_notes["monster_dig_corridor"] = b"# Flowing toward anti-summon corridor "
                        flow_notes["dark_flow_commit"] = b"# Flowing toward dark-"
                        flow_notes["terrain_flow_Vein"] = b"# Flowing toward vein at cost "
                        flow_notes["terrain_flow_Vault"] = b"# Flowing toward vault excavation at cost "
                        flow_notes["recovery_flow_commit"] = b"# Flowing toward Recover Grid at cost "
                        flow_notes["secret_door_flow_commit"] = b"# Flowing toward spastic at cost "
                        flow_notes["secret_door_search"] = b"# Spastic Searching at "
                        flow_notes["shop_reentry"] = b"# Re-entering a shop"
                        for effect, note in flow_notes.items():
                            if effect in required_effects and sum(note in line for line in replayed) != effects["counts"][effect]:
                                raise ValueError(f"{directory}: expected one commit for each {effect}")
                    if "buff_selected" in required_effects:
                        if messages.count(b"# Performing perma-spell ") != effects["counts"]["buff_selected"]:
                            raise ValueError(f"{directory}: expected one execution for each permanent buff selection")
                    row["arms"][arm]["effects"] = effects
                    effect_coverage[arm].update(effects["counts"])
                    row["arms"][arm]["policy_calls"] = counts
                    for entry, calls in counts.items():
                        coverage[arm][entry] += calls
            except (OSError, ValueError, KeyError, TypeError) as err:
                failures.append(f"{name} {arm}: {err}")
        for arm in ARMS[1:]:
            base, candidate = row["arms"].get("native"), row["arms"].get(arm)
            if not base or not candidate or "policy_calls" not in candidate:
                row["matches"][arm] = False
                continue
            actual_match = diff.compare_run(f"{name}/{arm}", str(dirs["native"]), str(dirs[arm]))
            same_config = base["config_sha256"] == candidate["config_sha256"]
            same_outcome = base["outcome"] == candidate["outcome"]
            row["matches"][arm] = actual_match and same_config and same_outcome
            if not row["matches"][arm]:
                failures.append(f"{name} {arm}: gameplay, configuration or outcome differs")
        if all("policy_calls" in row["arms"].get(arm, {}) for arm in ARMS[1:]):
            if row["arms"]["check"]["policy_calls"] != row["arms"]["switch"]["policy_calls"]:
                failures.append(f"{name}: check and switch coverage differs")
            if row["arms"]["check"]["effects"] != row["arms"]["switch"]["effects"]:
                failures.append(f"{name}: check and switch ordered effects differ")
            if row["arms"]["switch"]["effects"] != row["arms"]["full"]["effects"]:
                failures.append(f"{name}: switch and full ordered effects differ")
        pairs.append(row)
    if len(examined) != planned_cells:
        failures.append(f"examined {len(examined)} distinct cells, expected {planned_cells}")
    for arm, counts in coverage.items():
        for entry in required_entries:
            if arm != "full" and entry in POST_REFERENCE_ENTRIES:
                continue
            if not counts[entry]:
                failures.append(f"{arm}: {entry} has no coverage")
        for effect in required_effects:
            if not effect_coverage[arm][effect]:
                failures.append(f"{arm}: {effect} has no effect coverage")
    report = {
        "builds": {arm: builds[arm].build_id for arm in ARMS},
        "coverage": coverage, "required_entries": sorted(required_entries),
        "effect_coverage": effect_coverage, "required_effects": sorted(required_effects),
        "pairs": pairs, "failures": failures,
        "coverage_scope": "suite", "planned_cells": planned_cells,
        "examined_cells": len(examined),
    }
    (output / "comparison.json").write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    for failure in failures:
        print(failure, file=sys.stderr)
    for arm in ARMS[1:]:
        print(f"{arm}: {sum(row['matches'][arm] for row in pairs)}/{len(pairs)} "
              f"matches, calls by policy {coverage[arm]}")
        print(f"{arm}: effect counts {json.dumps(effect_coverage[arm], sort_keys=True)}")
    return not failures


def mage_fallback_start(build, attempt, arm, env):
    result = subprocess.run([build.source / "harness/run.sh", attempt, "660", "0", "1", "85000",
                             "menu", "--", "-exact-turns"], env=env)
    if result.returncode != 0:
        return "harness_failure"
    process = json.loads((attempt / "process.json").read_text())
    binary = build.build_id["binary_sha256"]
    if (process.get("exit_code") != 0 or process.get("executable_sha256_before") != binary
            or process.get("executable_sha256_after") != binary):
        return "harness_failure"
    summary = json.loads((attempt / "summary.json").read_text())
    if (b"# Danger Level 5.3" not in (attempt / "messages.log").read_bytes()
            or (arm != "native" and missing_escape_stages(attempt / EFFECTS_LOG, ("TierFiveFallbackPhase",)))):
        raise ValueError(f"{arm}: Human Mage seed 660 did not execute the tier-five fallback")
    return {"turns": "turn_cap", "death": "death"}.get(summary["stop_reason"], "harness_failure")


def smoke(builds, output, jobs):
    suite = builds["native"].source / "harness/suites/smoke"
    names = [line.split()[0] for line in suite.read_text().splitlines()
             if line.strip() and not line.lstrip().startswith("#")]
    targeted = "targeted-mage-660"
    paths = {name: {arm: output / arm / name for arm in ARMS} for name in (*names, targeted)}
    outcomes = {name: {} for name in paths}
    for arm, build in builds.items():
        if sha(build.source / "harness/suites/smoke") != sha(suite):
            raise ValueError(f"{arm}: smoke suite differs from the donor's suite")
        env = {"PATH": os.environ["PATH"], "BORG_IMPL": "rust",
               "BORG_SHADOW": "off" if arm == "native" else arm,
               "BORGH_DATA_ROOT": str(build.source / "angband/lib"),
               "JOBS": str(jobs), "RUN_TIMEOUT_SECONDS": "120"}
        result = subprocess.run([build.source / "harness/suite.sh", "smoke", output / arm], env=env)
        manifest = output / arm / "manifest"
        verified = manifest.is_file() and read_id(manifest).get("binary_sha256") == build.build_id["binary_sha256"]
        for name in names:
            summary_path = paths[name][arm] / "summary.json"
            outcome = "harness_failure"
            if result.returncode == 0 and verified and summary_path.is_file():
                summary = json.loads(summary_path.read_text())
                outcome = {"turns": "turn_cap", "death": "death"}.get(summary["stop_reason"], "harness_failure")
            outcomes[name][arm] = outcome
        outcomes[targeted][arm] = mage_fallback_start(build, paths[targeted][arm], arm, env)
    return paths, outcomes, len(paths) * len(ARMS)


def saved_outcome(attempt, save_hash, origin_turn, binary_hash):
    summary = json.loads((attempt / "summary.json").read_text())
    process = json.loads((attempt / "process.json").read_text())
    if (read_id(attempt / "config.txt").get("save_sha256") != save_hash
            or process.get("exit_code") != 0
            or process.get("executable_sha256_before") != binary_hash
            or process.get("executable_sha256_after") != binary_hash
            or summary.get("loaded") is not True
            or summary.get("loaded_turn") != origin_turn
            or summary.get("exact_turns") is not True):
        return "harness_failure"
    return {"turns": "turn_cap", "death": "death"}.get(summary["stop_reason"], "harness_failure")


def configured_controls(builds, output, jobs, cases, flags, required_entry, config_lines=(), *, record=None):
    paths = {name: {arm: output / arm / name for arm in ARMS} for name in cases}
    outcomes = {name: {} for name in paths}

    runners = {arm: build.source / "harness/run.sh" for arm, build in builds.items()}
    if config_lines:
        # The vanilla template has no Rust-only options. Keep the verified
        # build inputs intact and give each runner the same extra defaults.
        for arm, build in builds.items():
            harness = output / "runners" / arm / "harness"
            harness.mkdir(parents=True)
            for name in ("run.sh", "supervise.py"):
                shutil.copy2(build.source / "harness" / name, harness / name)
            template = build.config.read_bytes()
            for line in config_lines:
                option = line.split(b" = ", 1)[0] + b" = "
                if not any(row.startswith(option) for row in template.splitlines()):
                    template = template.rstrip(b"\n") + b"\n" + line + b"\n"
            (harness / "borg.txt").write_bytes(template)
            runners[arm] = harness / "run.sh"

    def run(name, arm):
        build = builds[arm]
        directory = paths[name][arm]
        env = {"PATH": os.environ["PATH"], "BORG_IMPL": "rust",
               "BORG_SHADOW": "off" if arm == "native" else arm,
               "BORGH_DATA_ROOT": str(build.source / "angband/lib"), "RUN_TIMEOUT_SECONDS": "120"}
        env["ANGBAND_BIN"] = str(build.binary)
        if record:
            variable, filename = record
            env[variable] = str(directory / filename)
        result = subprocess.run([runners[arm], directory,
                                 *map(str, cases[name]), flags], env=env)
        if result.returncode:
            return name, arm, "harness_failure"
        process = json.loads((directory / "process.json").read_text())
        binary = build.build_id["binary_sha256"]
        if (process.get("exit_code") != 0 or process.get("executable_sha256_before") != binary
                or process.get("executable_sha256_after") != binary):
            return name, arm, "harness_failure"
        if arm != "native" and not receipt(directory / "track-r.json", arm)[required_entry]:
            raise ValueError(f"{name}/{arm}: {required_entry} was not reached")
        summary = json.loads((directory / "summary.json").read_text())
        outcome = {"turns": "turn_cap", "death": "death"}.get(summary["stop_reason"], "harness_failure")
        return name, arm, outcome

    with ThreadPoolExecutor(max_workers=jobs) as pool:
        futures = [pool.submit(run, name, arm) for name in paths for arm in ARMS]
        for future in as_completed(futures):
            name, arm, outcome = future.result()
            outcomes[name][arm] = outcome
    return paths, outcomes, len(paths) * len(ARMS)


@dataclass(frozen=True)
class CapturedSave:
    path: Path
    sha256: str


@dataclass(frozen=True)
class SavedControl:
    seed: int
    race: int
    cls: int
    start_turns: int
    stop_turns: int
    depth: int | None = None
    fixture_options: tuple[str, ...] = ()
    required_message: bytes | None = None
    required_escape_stages: tuple[str, ...] = ()
    captured_save: CapturedSave | None = None


def missing_escape_stages(path, required):
    with path.open() as stream:
        events = (json.loads(line) for line in stream)
        observed = {event["stage"] for event in events if event["event"] == "begin_standard_escape"}
    return set(required) - observed


def saved_controls(builds, output, jobs):
    cases = (
        SavedControl(101, 0, 0, 20000, 65000),
        SavedControl(102, 2, 1, 20000, 65000),
        SavedControl(602, 0, 0, 1000, 25000, depth=85,
                     required_message=b"# No Teleport. scary squares:"),
        SavedControl(603, 0, 0, 1000, 25000, depth=100, fixture_options=("-near-morgoth",),
                     required_message=b"You smite Morgoth, Lord of Darkness."),
        SavedControl(614, 5, 3, 1000, 45000, depth=65,
                     required_message=b"# Dropping junk ",
                     required_escape_stages=("TierSixPhase", "TierSixTeleport", "ShootAndScoot")),
        SavedControl(
            4002, 1, 2, 1_000_029, 1_050_029, depth=11,
            required_message=b" power (slow)",
            captured_save=CapturedSave(
                ROOT / "harness/saves/captured-extended/ext-druid-checkpoint-000001-t0001000029.save",
                "de59e7da32131e85a7c6d2aa105bbe3acc7f5a9714158af9f9be83818c06ca2d",
            ),
        ),
        SavedControl(
            3100, 8, 8, 3_000_387, 3_022_000, depth=40,
            required_message=b"# Identifying ",
            captured_save=CapturedSave(
                ROOT / "harness/saves/captured-extended/ext-long-blackguard-3100-checkpoint-000003-t0003000387.save",
                "290bf6f9f36f172b8697682ed091ffe6b224edf02418417a18b29c61c589e829",
            ),
        ),
        SavedControl(
            2000, 0, 0, 3_000_005, 3_045_000, depth=0,
            required_message=b"The steelskin curse is removed!",
            captured_save=CapturedSave(
                ROOT / "harness/saves/captured-extended/ext-long-warrior-2000-checkpoint-000003-t0003000005.save",
                "89c8d0a6d585d8f166226220818c7b6925f5519598f90e0870a8c706fae9159a",
            ),
        ),
        SavedControl(
            2007, 0, 0, 3_000_001, 3_010_001, depth=78,
            required_message=b"# Resting to recharge a rod...",
            captured_save=CapturedSave(
                ROOT / "harness/saves/captured-extended/ext-long-warrior-2007-checkpoint-000003-t0003000001.save",
                "004d869f8605b04729f15ad14bfa7e71278b244500709b82974cea741f1f702a",
            ),
        ),
    )

    def env_for(build, mode):
        return {"PATH": os.environ["PATH"], "BORG_IMPL": "rust", "BORG_SHADOW": mode,
                "BORGH_DATA_ROOT": str(build.source / "angband/lib"), "RUN_TIMEOUT_SECONDS": "120"}

    paths = {str(case.seed): {arm: output / arm / str(case.seed) for arm in ARMS} for case in cases}
    outcomes = {name: {} for name in paths}
    native = builds["native"]
    fixtures = {}
    for case in cases:
        name = str(case.seed)
        origin = output / "origins" / name
        if case.captured_save:
            capture = case.captured_save
            origin.mkdir(parents=True)
            saved = origin / "final.save"
            shutil.copyfile(capture.path, saved)
            if sha(saved) != capture.sha256:
                raise ValueError(f"{name}: captured save does not match its pin")
            fixtures[name] = {"sha256": capture.sha256, "turn": case.start_turns, "depth": case.depth,
                              "stop_turns": case.stop_turns, "capture": capture.path.relative_to(ROOT).as_posix()}
            continue
        command = [native.source / "harness/run.sh", origin, name, str(case.race), str(case.cls),
                   str(case.start_turns), "menu,living-save"]
        expected_stop = "turns"
        if case.depth is not None:
            command.extend(("--", "-make-fixture", str(case.depth), *case.fixture_options))
            expected_stop = "fixture"
        subprocess.run(command, env=env_for(native, "off"), check=True)
        summary = json.loads((origin / "summary.json").read_text())
        if summary.get("stop_reason") != expected_stop:
            raise ValueError(f"{name}: pinned donor did not finish the expected {expected_stop} start")
        if case.depth is not None and summary.get("depth") != case.depth:
            raise ValueError(f"{name}: pinned donor save is not at expected depth {case.depth}")
        fixtures[name] = {"sha256": sha(origin / "final.save"), "turn": summary["game_turns"],
                          "depth": summary["depth"], "stop_turns": case.stop_turns,
                          "required_escape_stages": case.required_escape_stages}
    (output / "saved-controls.json").write_text(json.dumps(fixtures, indent=2, sort_keys=True) + "\n")

    def play(case, arm):
        name = str(case.seed)
        build = builds[arm]
        attempt = paths[name][arm]
        env = env_for(build, "off" if arm == "native" else arm)
        env["SAVE_ROOT"] = str(output / "origins" / name)
        flags = "menu,cheat,save=final.save" if case.captured_save else "menu,keep-load-rng,save=final.save"
        result = subprocess.run([build.source / "harness/run.sh", attempt, name, str(case.race),
                                 str(case.cls), str(case.stop_turns), flags,
                                 "--", "-exact-turns"], env=env)
        outcome = "harness_failure"
        if result.returncode == 0:
            fixture = fixtures[name]
            outcome = saved_outcome(attempt, fixture["sha256"], fixture["turn"],
                                    build.build_id["binary_sha256"])
        return name, arm, outcome

    with ThreadPoolExecutor(max_workers=jobs) as workers:
        pending = [workers.submit(play, case, arm) for case in cases for arm in ARMS]
        for completed in as_completed(pending):
            name, arm, outcome = completed.result()
            outcomes[name][arm] = outcome

    for case in cases:
        name = str(case.seed)
        if case.required_message and outcomes[name]["native"] != "harness_failure":
            messages = (paths[name]["native"] / "messages.log").read_bytes()
            if case.required_message not in messages:
                raise ValueError(f"{name}: pinned donor replay did not emit {case.required_message!r}")
        for arm in ARMS[1:]:
            if case.required_escape_stages and outcomes[name][arm] != "harness_failure":
                path = paths[name][arm] / EFFECTS_LOG
                missing = missing_escape_stages(path, case.required_escape_stages)
                if missing:
                    raise ValueError(f"{name} {arm}: missing escape stages {', '.join(sorted(missing))}")
    return paths, outcomes, len(cases) * len(ARMS)


def compare_town_plans(arms):
    native_path = arms["native"] / "town-plans.jsonl"
    baseline = native_path.read_bytes()
    if not baseline or not any(json.loads(line).get("plan") for line in baseline.splitlines()):
        raise ValueError(f"{native_path}: missing selected town plans")
    for arm in ARMS[1:]:
        path = arms[arm] / native_path.name
        plan = path.read_bytes()
        if plan != baseline:
            first = next((i for i, (a, b) in enumerate(zip(baseline.splitlines(), plan.splitlines()), 1)
                          if a != b), None)
            if first is None:
                first = min(len(baseline.splitlines()), len(plan.splitlines())) + 1
            raise ValueError(f"{path}: town plan diverged at record {first}")
    print(f"Town model matched {len(baseline.splitlines())} plan records in each mode.")


def compare_trip_records(arms):
    native_path = arms["native"] / "trip.jsonl"
    baseline = native_path.read_bytes()
    records = [json.loads(line) for line in baseline.splitlines()]
    if not any(row.get("decision") for row in records):
        raise ValueError(f"{native_path}: missing trip decisions")
    if not any(row["inputs"]["knowledge_actionable"] or row["inputs"]["knowledge_exploratory"]
               or row["inputs"]["knowledge_deferred"] for row in records if "inputs" in row):
        raise ValueError(f"{native_path}: trip replay found no item-learning opportunities")
    for arm in ARMS[1:]:
        candidate = arms[arm] / native_path.name
        if candidate.read_bytes() != baseline:
            raise ValueError(f"{candidate}: trip inputs, decisions or applications differ from donor")
    print(f"Trip model matched {len(records)} records in each mode.")


def zoo_start(cell):
    return f"{cell['suite']}/{cell['profile']}/{cell['seed']}"


def zoo_paths(cells, work, cell_key):
    paths = {}
    for cell in cells:
        start = zoo_start(cell)
        arm = cell["specimen"]
        arms = paths.setdefault(start, {})
        if arm in arms:
            raise ValueError(f"duplicate Zoo cell {cell_key(cell)}")
        arms[arm] = work / cell_key(cell)
    return paths


def zoo(builds, output, jobs, checkout, suite, *, arms=ARMS):
    if len(arms) != len(builds) or set(arms) != set(builds):
        raise ValueError(f"Zoo arms {arms} do not match the supplied builds {tuple(builds)}")
    if git(checkout, "rev-parse", "HEAD") != ZOO or git(checkout, "status", "--porcelain"):
        raise ValueError(f"Zoo checkout must be clean at {ZOO}")
    sys.path.insert(0, str(checkout))
    from zoo import borgrs, catalogue

    cat = catalogue.catalogue(checkout)
    profile = "track-r-stock"
    cat["profiles"][profile] = {"base": "shipped",
                                "settings": {"borg_cheat_death": False, "borg_respawn_winners": False}}
    build_dirs = {}
    for arm, build in builds.items():
        root = output / "builds" / arm
        root.mkdir(parents=True)
        (root / "game").symlink_to(build.binary.parent, target_is_directory=True)
        (root / "borg.txt").symlink_to(build.config)
        ref = build.identity["port_commit"]
        manifest = {"kind": "borg-rs", "impl": "rust", "source_commit": ref, "complete": True,
                    "binary_sha256": build.build_id["binary_sha256"], "build_id": build.build_id,
                    "compiler": build.build_id["cc"], "rustc": build.build_id["rustc"],
                    "platform": f"{platform.system()} {platform.machine()}"}
        (root / "build.json").write_text(json.dumps(manifest, indent=2) + "\n")
        build_dirs[arm] = root
        cat["specimens"]["specimens"][arm] = {
            "ref": ref, "kind": "borg-rs", "impl": "rust", "exact_turns": True,
            "depth_stream": True, "verify_effective_settings": True,
        }
    experiment = {"suites": [suite], "specimens": list(arms), "profiles": [profile]}
    cells = catalogue.cells(experiment, cat)
    work = output / "cells"
    paths = zoo_paths(cells, work, catalogue.cell_key)
    outcomes = {start: {} for start in paths}
    native_command = borgrs.command

    def command(game_bin, out, cell, race_i, cls_i, suite, spec, keep=False, data_root=None):
        # Supply the staged upstream data and the per-child mode at the
        # adapter's command boundary. Zoo strips ambient BORG_* variables.
        arm = cell["specimen"]
        data = builds[arm].source / "angband/lib"
        argv = native_command(game_bin, out, cell, race_i, cls_i, suite, spec, keep=keep, data_root=data)
        if arm != "native":
            argv += ["-borg-shadow", arm]
        return argv

    def run(cell):
        try:
            return borgrs.run_cell(cell, build_dirs[cell["specimen"]], work, cat, keep=True)
        except (OSError, ValueError, KeyError, RuntimeError, TypeError) as err:
            return {**cell, "outcome": "harness_failure", "error": repr(err)}

    borgrs.command = command
    try:
        ordered = sorted(cells, key=zoo_start)
        with (output / "cells.jsonl").open("x") as stream, ThreadPoolExecutor(max_workers=jobs) as workers:
            for completed in as_completed(workers.submit(run, cell) for cell in ordered):
                record = completed.result()
                stream.write(json.dumps(record, sort_keys=True) + "\n")
                stream.flush()
                start, arm = zoo_start(record), record["specimen"]
                if arm not in paths.get(start, {}) or arm in outcomes[start]:
                    raise ValueError(f"unexpected or repeated Zoo result {catalogue.cell_key(record)}")
                outcomes[start][arm] = record["outcome"]
                print(f"{start} {arm}: {record['outcome']}", flush=True)
    finally:
        borgrs.command = native_command
    return paths, outcomes, len(cells)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("donor", type=Path, help="vanilla harness output for the frozen Rust donor")
    parser.add_argument("candidate", type=Path, help="vanilla harness output for the candidate")
    parser.add_argument("output", type=Path, help="fresh results directory")
    parser.add_argument("--candidate-commit", default=None, help="defaults to this checkout's HEAD")
    parser.add_argument("--shadow-reference", type=Path, default=os.environ.get("TRACK_R_SHADOW_REFERENCE"),
                        required="TRACK_R_SHADOW_REFERENCE" not in os.environ,
                        help="vanilla harness output for the frozen check and switch arms")
    suite = parser.add_mutually_exclusive_group()
    suite.add_argument("--zoo-checkout", type=Path, help="run a pinned Zoo suite instead of smoke")
    suite.add_argument("--saved-controls", action="store_true", help="replay living saves and deep fixtures from the donor")
    suite.add_argument("--formula-controls", action="store_true", help="replay with opt-in formula power")
    suite.add_argument("--money-control", action="store_true", help="replay with opt-in town money scumming")
    suite.add_argument("--buying-control", choices=("reserve", "learning"), help="run an opt-in buying strategy")
    suite.add_argument("--trip-control", action="store_true", help="replay the opt-in dungeon trip policy")
    suite.add_argument("--town-control", choices=("live", "no-stores"),
                       help="replay the opt-in town planner with stores enabled or disabled")
    suite.add_argument("--vault-control", action="store_true", help="rebuild both stages for a positive vault excavation")
    parser.add_argument("--zoo-suite", choices=ZOO_SUITES, help=f"Zoo suite, default {ZOO_SUITES[0]}")
    parser.add_argument("--jobs", type=int, default=3)
    args = parser.parse_args()
    if args.jobs < 1:
        parser.error("--jobs must be positive")
    if args.zoo_suite and not args.zoo_checkout:
        parser.error("--zoo-suite requires --zoo-checkout")
    try:
        native = Build.load(args.donor.resolve(), DONOR)
        candidate = Build.load(
            args.candidate.resolve(), args.candidate_commit or git(ROOT, "rev-parse", "HEAD"),
            vanilla_caution="frozen",
        )
        shadow = Build.load(args.shadow_reference.resolve(), SHADOW_REFERENCE)
        ensure_comparable(native, candidate)
        ensure_comparable(native, shadow)
        ensure_comparable(shadow, candidate)
        builds = {"native": native, "check": shadow, "switch": shadow, "full": candidate}
        output = args.output.resolve()
        output.mkdir()
        loader = SourceFileLoader("borg_diff", str(ROOT / "harness/diff"))
        spec = spec_from_loader(loader.name, loader)
        diff = module_from_spec(spec)
        loader.exec_module(diff)
        if args.vault_control:
            from vault import vault_control

            return 0 if vault_control(builds, output, diff) else 1
        if args.zoo_checkout:
            paths, outcomes, planned = zoo(builds, output, args.jobs, args.zoo_checkout.resolve(),
                                           args.zoo_suite or ZOO_SUITES[0])
        elif args.saved_controls:
            paths, outcomes, planned = saved_controls(builds, output, args.jobs)
        elif args.formula_controls:
            cases = {
                "formula-warrior": (42, 0, 0, 20000),
                "formula-mage": (12345, 1, 1, 20000),
            }
            paths, outcomes, planned = configured_controls(builds, output, args.jobs, cases,
                "menu,cheat,borg_uses_dynamic_calcs=TRUE", "formula_adjustments")
        elif args.money_control:
            cases = {"money-warrior": (42, 0, 0, 100000)}
            paths, outcomes, planned = configured_controls(builds, output, args.jobs, cases,
                "menu,cheat,borg_money_scum_amount=5000", "money_rest")
        elif args.buying_control:
            kind = args.buying_control
            option = "borg_buy_identify" if kind == "learning" else "borg_buy_strategy_default"
            cases = {f"configured-buying-{kind}": (42, 0, 0, 80000)}
            paths, outcomes, planned = configured_controls(
                builds, output, args.jobs, cases, f"menu,{option}=1", "buying_strategy_check",
                config_lines=(f"{option} = 0".encode(),),
            )
        elif args.trip_control:
            cases = {"trip-warrior": (42, 0, 0, 50000)}
            paths, outcomes, planned = configured_controls(
                builds, output, args.jobs, cases, "menu,borg_trip_policy=1", "trip_decision",
                config_lines=(b"borg_trip_policy = 0",),
                record=("BORG_TRIP_RECORD", "trip.jsonl"),
            )
            for arms in paths.values():
                compare_trip_records(arms)
        elif args.town_control:
            disabled = args.town_control == "no-stores"
            cases = {f"town-{args.town_control}-warrior": (42, 0, 0, 50000)}
            flags = "menu,borg_town_plan=1"
            if disabled:
                flags += ",borg_town_no_stores=TRUE"
            paths, outcomes, planned = configured_controls(
                builds, output, args.jobs, cases, flags, "live_town_visit",
                config_lines=(b"borg_town_plan = 0", b"borg_town_no_stores = FALSE"),
                record=None if disabled else ("BORG_TOWN_PLAN_RECORD", "town-plans.jsonl"),
            )
            if not disabled:
                for arms in paths.values():
                    compare_town_plans(arms)

            for arms in paths.values():
                for arm, path in arms.items():
                    config = (path / "user/borg.txt").read_bytes().splitlines()
                    no_stores = b"TRUE" if disabled else b"FALSE"
                    if b"borg_town_plan = 1" not in config or b"borg_town_no_stores = " + no_stores not in config:
                        raise ValueError(f"{path}: unexpected opt-in town settings")
                    if not disabled and b"# Town plan executing action " not in (path / "messages.log").read_bytes():
                        raise ValueError(f"{path}: live town planner did not execute an action")
                    if disabled and arm != "native":
                        events = (path / EFFECTS_LOG).read_bytes().splitlines()
                        if any(json.loads(line)["event"] in ("trade_command", "live_town_destination", "live_town_store", "live_town_drop")
                               for line in events):
                            raise ValueError(f"{path}: disabled stores selected a transaction or destination")
        else:
            paths, outcomes, planned = smoke(builds, output, args.jobs)
        if args.formula_controls:
            required_entries = FORMULA_COVERAGE
        elif args.money_control:
            required_entries = MONEY_COVERAGE
        elif args.buying_control:
            required_entries = ("buying_strategy", "buying_strategy_check")
        elif args.trip_control:
            required_entries = ("trip_check", "trip_decision", "trip_heading", "trip_new_opportunity", "trip_learning", "trip_learning_gate")
        elif args.town_control:
            required_entries = ["live_town_check", "live_town_visit"]
            if args.town_control == "live":
                required_entries.extend((
                    "live_town_destination", "live_town_transaction", "live_town_dispatch",
                    "town_ware_needs", "town_ware_reduction", "town_admission",
                ))
        else:
            required_entries = coverage_entries(saved=args.saved_controls, zoo=bool(args.zoo_checkout))
        required_effects = SAVED_EFFECTS if args.saved_controls else ZOO_EFFECTS if args.zoo_checkout else ()
        if args.buying_control:
            required_effects = (f"configured_buy_{args.buying_control}",)
        if args.trip_control:
            required_effects = ("trip_decision",)
        if args.town_control == "live":
            required_effects = ("live_town_destination", "live_town_store", "live_town_drop",
                                "live_town_confirmed_home", "live_town_confirmed_purchase", "live_town_confirmed_sale")
        elif args.town_control == "no-stores":
            required_effects = ("live_town_disabled",)
        return 0 if comparison(paths, builds, diff, output, outcomes, planned, required_entries,
                               required_effects=required_effects) else 1
    except (OSError, ValueError, KeyError, TypeError, subprocess.CalledProcessError) as err:
        print(f"Track R: {err}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
