"""Negative controls for the Track R receipt and gameplay gate."""
import contextlib
from hashlib import sha256
import io
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import call, patch

import check
import patched_v17
from check import (ARMS, DUNGEON_PHASE_ACTIONS, EFFECTS_LOG, ENTRIES, POST_REFERENCE_ENTRIES, SAVED_EFFECTS, STREAMS,
                   Build, comparison,
                   check_panel_detection, coverage_entries, cure_receipt, missing_escape_stages, saved_outcome, zoo_paths)
from vault import reject_retired_policy_mode


class BackupSwapDonorTests(unittest.TestCase):
    def test_backup_swap_protection_donor_sources_are_pinned(self):
        root = Path(__file__).resolve().parents[2]
        source = (root / "angband/src/borg/borg-item-wear.c").read_text()
        swap = source.split("bool borg_backup_swap", 1)[1]
        capture = swap.split("if (armour_swap) {", 1)[1].split("/* Check the items", 1)[0]
        self.assertEqual(sha256("".join(capture.split()).encode()).hexdigest(),
                         "c59231511e6fab808e1155306e54de502986ca16e49c577b4daf5ae6ed3d8ae9")
        _, armour, weapon = source.split('if ((save_rconf) && borg.trait[BI_RCONF] == 0)')
        for body, stop, expected in (
            (armour, "/* Restore bonuses */", "8c8de35abb90b2f309e5bd1157bfec677ba6bdfad16f54beb5bc50f942e46949"),
            (weapon, "/* Restore the old item (empty) */", "223c3564a6eb1300198384f9f372b00722d7f02787fa54dae58913f39490cf5b"),
        ):
            block = body.split(stop, 1)[0]
            self.assertEqual(sha256("".join(block.split()).encode()).hexdigest(), expected)


class FlowSpreadDonorTests(unittest.TestCase):
    def test_spread_admission_donor_source_is_pinned(self):
        root = Path(__file__).resolve().parents[2]
        source = (root / "angband/src/borg/borg-flow.c").read_text()
        block = source.split('/* Avoid "wall" grids (not doors) unless tunneling*/', 1)[1].split('/* Ignore "icky" grids */', 1)[0]
        self.assertEqual(sha256("".join(block.split()).encode()).hexdigest(),
                         "946b29585cd56f856afe27de7fd31475ec047014ca0e1a5863edbbc09f8e107a")


class SpellDonorTests(unittest.TestCase):
    def test_spell_rule_donor_sources_are_pinned(self):
        root = Path(__file__).resolve().parents[2]
        source = (root / "angband/src/borg/borg-magic.c").read_text()
        for signature, expected in (
            ('bool borg_spell_okay(', "f06c2dc0a2a32c0d003e8c1938ec1890e245cb718f27c9d97850b8e0c70d5305"),
            ('int borg_spell_fail_rate(', "06b2a77c120953e05e805e5eda8b34ecac72051256f43745e77fa64d54412226"),
            ('static void borg_cheat_spell(', "be2b05525ff9c487d34fe5aec5a961698a495be587587752c6dc2341c5c8411b"),
        ):
            with self.subTest(signature=signature):
                body = source.split(signature, 1)[1].split("\n}", 1)[0]
                self.assertEqual(sha256("".join(body.split()).encode()).hexdigest(), expected)


class FollowKillDonorTests(unittest.TestCase):
    def test_follow_kill_donor_sources_are_pinned(self):
        root = Path(__file__).resolve().parents[2]
        c = (root / "angband/src/borg/borg-flow-kill.c").read_text()
        r = (root / "borg-rs/src/track_r/monster_pursuit/follow.rs").read_text()
        for label, source, start, end, digest in (
            ("C visibility", c, 'static bool borg_follow_kill_aux(', '\n}',
             "994201a993fe13862268a8f0f9bd51a0c0bea972f6a82e14a15f3ccd8f748850"),
            ("C follow", c, 'void borg_follow_kill(', '\n}',
             "b9fc0f940492f6c1af45977785d65dfee0f8cca87a2d4a7c0f41dab341e6cb45"),
            ("Rust donor", r, '    fn donor_visibility(', '\n    }',
             "3c48350e9b95706b99a25255390ddc1230067b46693949f7443341e21098e078"),
            ("Rust donor_before_note", r, '    fn donor_before_note(', '\n    }',
             "b913bbeccdd5be9953dd7c7194c3927f2c28c3820299eb249c5004b35acf1f68"),
            ("Rust donor_after_note", r, '    fn donor_after_note(', '\n    }',
             "e59c15c22b631447b1a8fd91c68e6acd5482eaa071a9f7419adb881cb1036333"),
            ("Rust donor_destination", r, '    fn donor_destination(', '\n    }',
             "06fd23388be38053c1185d22bd1e1235b3b7129086a0f9b709623c0c40d4c9c1"),
            ("Rust donor_can_relocate", r, '    fn donor_can_relocate(', '\n    }',
             "f2765c7015c159219c9bfb74af55e57ef42bdc46c7ab6631cafa22678ac3ec18"),
        ):
            with self.subTest(reference=label):
                block = source.split(start, 1)[1].split(end, 1)[0]
                self.assertEqual(sha256("".join(block.split()).encode()).hexdigest(), digest)

    def test_follow_receipts_are_required_in_aggregate(self):
        names = {
            "follow_kill_visibility", "follow_kill_start",
            "follow_kill_after_note", "follow_kill_draw",
            "follow_kill_destination", "follow_kill_relocation",
        }
        self.assertEqual(names, check.PATCHED_FULL_FOLLOW_COVERAGE)
        self.assertTrue(names <= POST_REFERENCE_ENTRIES)
        self.assertTrue(names <= check.OPTIONAL_DUNGEON_COVERAGE)
        self.assertTrue(names.isdisjoint(coverage_entries(saved=True, zoo=True)))


class NearbyMonsterDonorTests(unittest.TestCase):
    def test_nearby_classification_donor_sources_are_pinned(self):
        root = Path(__file__).resolve().parents[2]
        c = (root / "angband/src/borg/borg-flow-kill.c").read_text()
        r = (root / "borg-rs/src/track_r/monster_pursuit/near.rs").read_text()
        for label, source, start, end, expected in (
            ('C nearby classification', c, '/* Now do distance considerations */', '\n}',
             "39954f6965da2593c67a621724e1191b826cd55b75463641ed9a877b8f515f04"),
            ('Rust nearby distance', r, '    fn donor_distance(', '\n    }',
             "cb6b509317e20961c48263b9d3c8791da1bd1de5433dee054d25c882650982dc"),
            ('Rust nearby unique', r, '    fn donor_unique(', '\n    }',
             "95a8c20ad06d40ffdbaee380721ba99385f02fbecb45807a595b13970118365c"),
            ('Rust nearby summoner', r, '    fn donor_summoner(', '\n    }',
             "5b2e72ef406488edc0c6e554559726a035df1aa4c8df741b630a3c230610accb"),
        ):
            with self.subTest(reference=label):
                block = source.split(start, 1)[1].split(end, 1)[0]
                self.assertEqual(sha256("".join(block.split()).encode()).hexdigest(), expected)

    def test_threat_donor_sources_are_pinned(self):
        root = Path(__file__).resolve().parents[2]
        c = (root / "angband/src/borg/borg-flow-kill.c").read_text()
        r = (root / "borg-rs/src/track_r/monster_pursuit/threat.rs").read_text()
        for source, start, end, expected in (
            (c, "/*** Scan for Scary Guys ***/", "/* Now do distance considerations */",
             "19b291b5316f559f9b0c6eae6cde760c1aa9b8ec790b4c2e4dbb7dd7fa6efbcc"),
            (r, "    fn donor_threat(", "\n    }",
             "e1b69111bcb4b121885341f9a1f5517f32f2dbf9320475620abd6c78aa51bf3f"),
        ):
            block = source.split(start, 1)[1].split(end, 1)[0]
            self.assertEqual(sha256("".join(block.split()).encode()).hexdigest(), expected)

    def test_nearby_receipts_are_required_in_aggregate(self):
        names = {"near_monster_distance", "near_monster_unique", "near_monster_summoner", "near_monster_threat"}
        self.assertEqual(names, check.PATCHED_FULL_NEAR_MONSTER_COVERAGE)
        root = Path(__file__).resolve().parents[2]
        workflow = (root / ".github/workflows/track-r.yml").read_text()
        self.assertRegex(
            workflow,
            r'if suite == "full":\s+required\.update\(\{[^}]*\*PATCHED_FULL_NEAR_MONSTER_COVERAGE',
        )
        self.assertTrue(names <= POST_REFERENCE_ENTRIES)
        self.assertTrue(names <= check.OPTIONAL_DUNGEON_COVERAGE)


class LocateMonsterDonorTests(unittest.TestCase):
    def test_existing_monster_donor_sources_are_pinned(self):
        root = Path(__file__).resolve().parents[2]
        c = (root / "angband/src/borg/borg-flow-kill.c").read_text()
        r = (root / "borg-rs/src/track_r/monster_pursuit/locate.rs").read_text()
        for source, start, end, expected in (
            (c, "/*** Find an existing monster ***/", "    /* Found one */",
             "2900880f5791647a742008e00b937c9d21e9070fea122873c2e73878a20d239f"),
            (r, "    fn donor_existing_match(", "\n    }",
             "bc83d2cca1e9e8938281a6e872dc879f6b15f398454e4dfd08b30b8f204f8133"),
        ):
            block = source.split(start, 1)[1].split(end, 1)[0]
            self.assertEqual(sha256("".join(block.split()).encode()).hexdigest(), expected)

    def test_conversion_candidate_sources_are_pinned(self):
        root = Path(__file__).resolve().parents[2]
        c = (root / "angband/src/borg/borg-flow-kill.c").read_text()
        r = (root / "borg-rs/src/track_r/monster_pursuit/locate.rs").read_text()
        for source, start, end, expected in (
            (c, '/*** Find a similar object ***/', '/* Found one */',
             "8af2431e1f377e812deeac92789feb65789cd2cce4dc1269bd21e8fe9bf2c6a1"),
            (c, '/*** Find a similar monster ***/', '/* Found one */',
             "fd54cf07c1aaa82efb075adde1152d7c7ee33dd33a6ee3a8aefe60d60d7467b4"),
            (r, '    fn donor_conversion_match(', '\n    }',
             "baf239067c1adf8396f2c46e5cfbd54f5b8d709a586d480898943c9ed42a2229"),
        ):
            block = source.split(start, 1)[1].split(end, 1)[0]
            self.assertEqual(sha256("".join(block.split()).encode()).hexdigest(), expected)

    def test_tracking_spell_and_flow_receipts_are_required_in_aggregate(self):
        root = Path(__file__).resolve().parents[2]
        workflow = (root / ".github/workflows/track-r.yml").read_text()
        for name in (
            "locate_existing_monster", "locate_conversion_candidate",
            "tracked_monster_appearance", "new_monster_fear",
            "tracked_floor_item_glyph", "new_floor_item_value",
            "spell_cast_readiness", "spell_failure_rate", "spell_book_status",
            "flow_spread_blocked",
        ):
            with self.subTest(receipt=name):
                self.assertIn(name, POST_REFERENCE_ENTRIES)
                self.assertIn(name, check.OPTIONAL_DUNGEON_COVERAGE)
                self.assertRegex(
                    workflow, r'if suite == "full":\s+required\.update\(\{[^}]*"' + name + '"',
                )


class HomeTradeDonorTests(unittest.TestCase):
    def test_home_trade_c_sources_are_pinned(self):
        root = Path(__file__).resolve().parents[2] / "angband/src/borg"
        for file, function, digest in (
            ("borg-store-buy.c", "borg_think_home_grab_useless",
             "baca4c82b938832dbb37ceb36f82dc751f52718a5f154ea7745ceea0dfff4686"),
            ("borg-store-buy.c", "borg_think_home_buy_swap_weapon",
             "ef5bb8f4b533a6ed052c4542e3c15cfe524b7fc8343d60cf6203201073153447"),
            ("borg-store-buy.c", "borg_think_home_buy_swap_armour",
             "13713e4f5a72f34e2133f2fe67360487597ebfcfb507101b0bad33cdaa61231b"),
            ("borg-store-sell.c", "borg_think_home_sell_bad",
             "388655f38bd6d56bfa423c523f07b439f1cd49cf09453a353b72afcef8a564f4"),
        ):
            c = (root / file).read_text().split(f"bool {function}(", 1)[1].split("\n}", 1)[0]
            with self.subTest(function=function):
                self.assertEqual(sha256("".join(c.split()).encode()).hexdigest(), digest)

    def test_home_trade_rust_reference_is_pinned(self):
        root = Path(__file__).resolve().parents[2]
        source = (root / "borg-rs/src/track_r/home_trade_donor.rs").read_text()
        donor = source[source.index("fn donor_grab("):source.index("#[test]")]
        self.assertEqual(sha256("".join(donor.split()).encode()).hexdigest(),
                         "e278f95dc927aacbfc8b6076d62dd28b66beafa4d4a9cbf8a14a7810be06b3af")

    def test_home_trade_is_required_by_full_suite_receipts_only(self):
        import check
        names = {
            "home_grab_room", "home_existing_swap_slot", "home_deposit_candidate",
            "home_swap_candidate", "home_consider_grab", "home_consider_swap",
            "home_swap_ware", "home_increases_power", "home_preserves_power",
        }
        self.assertTrue(names <= check.POST_REFERENCE_ENTRIES)
        self.assertTrue(names.isdisjoint(check.coverage_entries(saved=True, zoo=True)))


class StoreStackingDonorTests(unittest.TestCase):
    def test_stack_compatibility_and_duplicate_sources_are_pinned(self):
        root = Path(__file__).resolve().parents[2]
        c = (root / "angband/src/borg/borg-store-sell.c").read_text()
        r = (root / "borg-rs/src/track_r/store_stacking.rs").read_text()
        for label, source, expected in (
            ("C stack compatibility", c.split("static bool borg_object_similar(", 1)[1].split("\n}", 1)[0],
             "df2afb776a4360e845fcb84aeb8b2e64826e0a5096880b66e925b173a80e05a2"),
            ("C duplicate holding", c.split("static bool borg_has_mutiple(", 1)[1].split("\n}", 1)[0],
             "2922f4d17fef86bc25d3c1e26ce00187bd4f9d7ca93a4825b8b9be3381c428fe"),
            ("Rust stack compatibility donor", r.split("    fn donor_similar(", 1)[1].split("\n    }", 1)[0],
             "b2b8e3e909b6b13b09633a6efa03b4e2ea9e522a917c009ce0a687710280ea8d"),
        ):
            with self.subTest(reference=label):
                self.assertEqual(sha256("".join(source.split()).encode()).hexdigest(), expected)


class StoreEligibilityDonorTests(unittest.TestCase):
    def test_store_eligibility_donor_sources_are_pinned(self):
        root = Path(__file__).resolve().parents[2]
        rust = (root / "borg-rs/src/track_r/store_eligibility_donor.rs").read_text()
        for kind, c_hash, rust_hash in (
            ("buy", "f5e4909215f6226a9ff4e52c5a37568f573bc6b544817f2986fdfe7cdd410fbf",
             "3eb74190e76197738be9a95075a48a3d9cc7381cd1e655788f537eda05e8d510"),
            ("sell", "2b3dcbf65c12a1aac92f2f0b5bf5476f2bb261f8b97d0201fa28c6e96251de77",
             "1d727b913610bd42962d67fe6622830c55bd8faa055f1b443b1ce3d30a40074a"),
        ):
            c = (root / f"angband/src/borg/borg-store-{kind}.c").read_text()
            c = c.split(f"static bool borg_good_{kind}(", 1)[1].split("\n}", 1)[0]
            donor = rust.split(f"fn donor_{kind}(", 1)[1].split("\n}", 1)[0]
            for label, source, expected in (("C", c, c_hash), ("Rust", donor, rust_hash)):
                with self.subTest(rule=kind, reference=label):
                    self.assertEqual(sha256("".join(source.split()).encode()).hexdigest(), expected)


class EquipmentAttributeDonorTests(unittest.TestCase):
    def test_equipment_attribute_sources_are_pinned(self):
        root = Path(__file__).resolve().parents[2]
        c = (root / "angband/src/borg/borg-trait.c").read_text()
        start = c.index("/* if the player has unlight")
        end = c.index("/* Bloating slows the player", start)
        rust = (root / "borg-rs/src/track_r/equipment_attributes.rs").read_text()
        donor = rust.split("    fn donor_curses(", 1)[1].split("    #[test]", 1)[0]
        for label, source, expected in (
            ("C attribute block", c[start:end], "b82f2c08dd7ffa67360887dec2e1f764a9724fb11f604df8d11ece7f4fb74e5a"),
            ("Rust donor by profile", donor, "7569e3ce14352a99d03c12751304df39cc3fb9c8d908188586ce9fbe44b42cb0"),
        ):
            with self.subTest(reference=label):
                self.assertEqual(sha256("".join(source.split()).encode()).hexdigest(), expected)

    def test_equipment_attribute_tables_match_c(self):
        import re

        root = Path(__file__).resolve().parents[2]
        c = (root / "angband/src/borg/borg-trait.c").read_text()
        rust = (root / "borg-rs/src/track_r/equipment_attributes.rs").read_text()

        def table_values(source):
            return re.findall(r"-?\d+", re.sub(r"/\*.*?\*/|//[^\n]*", "", source, flags=re.S))

        for name in ("mag_mana", "con_mhp", "mag_fail", "mag_stat"):
            with self.subTest(table=name):
                c_table = re.search(rf"borg_adj_{name}\[STAT_RANGE\]\s*=\s*{{([^}}]+)}}", c)[1]
                rust_table = re.search(rf"BORG_ADJ_{name.upper()}:\s*\[i32; 38\]\s*=\s*\[([^]]+)\]", rust)[1]
                expected = table_values(c_table)
                self.assertEqual(len(expected), 38)
                self.assertEqual(table_values(rust_table), expected)


class MinimumRouteDonorTests(unittest.TestCase):
    def test_minimum_route_donor_sources_are_pinned(self):
        root = Path(__file__).resolve().parents[2]
        c = (root / "angband/src/borg/borg-prepared.c").read_text()
        start = c.index("static const char *borg_prepared_aux")
        early = c.index("/*** Essential Items for Level 1 ***/", start)
        late = c.index("/* ready for level 20 */", early)
        end = c.index("if (borg.trait[BI_DEX] < 7)", late)
        rust = (root / "borg-rs/src/track_r/minimum.rs").read_text()
        donor = rust.split("    fn donor_route(", 1)[1].split("    #[test]", 1)[0]
        for label, source, expected in (
            ("C entry", c[start:early], "a63344611804a2c57fbf7ad500821be71398efdb6b87324b6cd46f138bce82bd"),
            ("C late transition", c[late:end], "50a2fd546fdf1127296f72d3a2b3ad361f1aba7a6e42f5320ac4c166f6b584df"),
            ("Rust donor", donor, "f916b250ff0fa7a216d1bdad6063f4300159313638affa216f3b7929a13ecf9e"),
        ):
            with self.subTest(reference=label):
                self.assertEqual(sha256("".join(source.split()).encode()).hexdigest(), expected)


class SwapItemFlagsDonorTests(unittest.TestCase):
    def test_swap_flag_donor_sources_are_pinned(self):
        root = Path(__file__).resolve().parents[2]
        c = (root / "angband/src/borg/borg-trait-swap.c").read_text()
        curse = c.index("static bool borg_has_bad_curse")
        sources = [c[curse:c.index("\n}", curse) + 2]]
        for role in ("weapon", "armour"):
            slays = f"{role}_swap_slay_animal = item->slays[RF_ANIMAL];"
            uncursable = f"decurse_{role}_swap = true;"
            candidate = c.index(slays)
            selected = c.index(slays, candidate + len(slays))
            for slay in (candidate, selected):
                start = c.rindex("/* various slays */", 0, slay)
                end = c.index(uncursable, slay) + len(uncursable)
                if slay == candidate:
                    end = c.index("/* calculating the value of the swap weapon. */", end)
                sources.append(c[start:end])
        rust = (root / "borg-rs/src/track_r/swap_item_flags.rs").read_text()
        sources.append(rust.split("    fn donor(", 1)[1].split("    #[test]", 1)[0])
        expected = (
            "f4a33345e1a9188f848ae823ab5bd2c6cef429023d7c0411a412e220df7dfaa8",
            "bd40e6baed69bcb1d2ec1007e976bc90b9cff6f9a06f0d37860b6589d4c69290",
            "f7722e71dbbe5213e9edf511f362937b621801a3ba987860aa4073b35e241aaa",
            "104ec86ac5f1a545668134fcc9d15f3d5d1c371c7c0f555c544e55ae3a3f5b81",
            "a1d63afcb98ed1200cdccf5b4527c2c8499dc053dd4daf10c51969aec0e436d2",
            "a26fa4ac1257c3dc5cff17fa8e7844bd26596f77049fb6381e3631523ea8720a",
        )
        for index, (source, digest) in enumerate(zip(sources, expected, strict=True)):
            with self.subTest(reference=index):
                self.assertEqual(sha256("".join(source.split()).encode()).hexdigest(), digest)


class NoticeCloseoutDonorTests(unittest.TestCase):
    def test_notice_closeout_donor_sources_are_pinned(self):
        root = Path(__file__).resolve().parents[2]
        c = (root / "angband/src/borg/borg-trait.c").read_text()
        table = c.index("static const int borg_adj_str_wgt[STAT_RANGE]")
        table_end = c.index("};", table) + 2
        notice = c.index("void borg_notice(bool notice_swap)")
        closeout = c.index("    borg.trait[BI_SRACID]\n", notice)
        end = c.index("\n}", closeout)
        rust = (root / "borg-rs/src/track_r/notice_closeout.rs").read_text()
        donor = rust.split("    fn donor_resistances(", 1)[1].split("    fn swap_flags(", 1)[0]
        for label, source, expected in (
            ("C carry table", c[table:table_end], "aae88e59934b10baf1696961dd5adb25fb3c09caa22048f5f04c5c86c49a287e"),
            ("C notice closeout", c[closeout:end], "218f082ae1e4746f94c278d1f5d88e0fb40e5b4b7e6e9c1db3ddf86a6f1c5eaf"),
            ("Rust donor", donor, "9928072d6f6cb41a4dcdd941d0f64da69788c0dd45840662040cc1266833d027"),
        ):
            with self.subTest(reference=label):
                self.assertEqual(sha256("".join(source.split()).encode()).hexdigest(), expected)


class InventoryCloseoutDonorTests(unittest.TestCase):
    def test_inventory_closeout_donor_sources_are_pinned(self):
        root = Path(__file__).resolve().parents[2]
        c = (root / "angband/src/borg/borg-trait.c").read_text()
        oil = c.index("    /* flasks of oil are ammo")
        spells = c.index("    /*** Process the Spells and Prayers ***/", oil)
        needs = c.index("    /*** Process the Needs ***/", spells)
        end = c.index("\n}", needs)
        rust = (root / "borg-rs/src/track_r/inventory_closeout.rs").read_text()
        donor = rust.split("    fn donor_oil(", 1)[1].split("    #[test]", 1)[0]
        for label, source, expected in (
            ("C oil ammo", c[oil:spells], "1550a2206b9f1ce38104d59cb6ce634f4064b7dfa562230c8a4d62bd58984001"),
            ("C needs", c[needs:end], "35075e2b1111ef7850a60b34ea6735ba0c333b71b125082f08e73decc2fbb085"),
            ("Rust closeout", donor, "e1f79de26b8556271a34668e3b3510510718da9588955334ba1005f5589d2897"),
        ):
            with self.subTest(reference=label):
                self.assertEqual(sha256("".join(source.split()).encode()).hexdigest(), expected)


class InventoryCapabilityDonorTests(unittest.TestCase):
    def test_inventory_capability_donor_sources_are_pinned(self):
        root = Path(__file__).resolve().parents[2]
        c = (root / "angband/src/borg/borg-trait.c").read_text()
        start = c.index('    /* Handle "satisfy hunger" -> infinite food */')
        end = c.index("    /*** Process the Needs ***/", start)
        rust = (root / "borg-rs/src/track_r/inventory_capabilities.rs").read_text()
        donor = rust.split("    fn donor(", 1)[1].split("    fn trace(", 1)[0]
        self.assertEqual(sha256("".join(c[start:end].split()).encode()).hexdigest(),
                         "e5ba26970527609e55128a8f5a1b40d6402b0c50ddb08b1e0dcf3e7c918ff385",
                         "C inventory capability reference changed")
        self.assertEqual(sha256("".join(donor.split()).encode()).hexdigest(),
                         "3816ffdb38fbd4b3117590a145c5d42b53c11c6a439659c9065d8932fdfe66a3",
                         "Rust inventory capability reference changed")


class InventoryPackDonorTests(unittest.TestCase):
    def test_inventory_pack_donor_sources_are_pinned(self):
        root = Path(__file__).resolve().parents[2]
        c = (root / "angband/src/borg/borg-trait.c").read_text()
        books = c.index("        case TV_MAGIC_BOOK:", c.index("/* Analyze the item */"))
        food = c.index("        /* Food */", books)
        rods = c.index("        case TV_ROD:", food)
        flasks = c.index("        /* Flasks */", rods)
        fuel = c.index("        case TV_FLASK:", flasks)
        oil_ammo = c.index("    /* flasks of oil are ammo", fuel)
        devices = (root / "borg-rs/src/track_r/inventory_devices.rs").read_text()
        supplies = (root / "borg-rs/src/track_r/inventory_pack_supplies.rs").read_text()
        for label, source, expected in (
            ("C devices", c[rods:flasks], "cba84b9fd59b41eb42dffc7ab7e068298ea30fcb56e4942e38509230711c23ed"),
            ("C books and supplies", c[books:food] + c[fuel:oil_ammo],
             "9705fbb579d3322816e6fe59d3a0b10435aeae799bc3ea6e8b75e21bb1935a01"),
            ("Rust devices", devices.split("    fn donor_rod(", 1)[1].split("    fn trace_inputs(", 1)[0],
             "6f6a6b0c84ac0f5a6043e2c879b883ab618f451404a1a5b76e2efddb892e968b"),
            ("Rust supplies", supplies.split("    fn donor_book(", 1)[1].split("    fn trace_supply_inputs(", 1)[0],
             "3fc96d58cd96201d9baa1b6968cc5b12aa3778c338538205a16ac7d953dfe32b"),
        ):
            with self.subTest(reference=label):
                self.assertEqual(sha256("".join(source.split()).encode()).hexdigest(), expected)


class InventoryScrollsDonorTests(unittest.TestCase):
    def test_inventory_scrolls_donor_sources_are_pinned(self):
        root = Path(__file__).resolve().parents[2]
        c = (root / "angband/src/borg/borg-trait.c").read_text()
        start = c.index("        case TV_SCROLL:")
        end = c.index("        /* Rods */", start)
        rust = (root / "borg-rs/src/track_r/inventory_scrolls.rs").read_text()
        donor = rust.split("    fn donor(", 1)[1].split("    fn trace(", 1)[0]
        self.assertEqual(sha256("".join(c[start:end].split()).encode()).hexdigest(),
                         "6c2946ed71504c5b49126fb418f723b8ec457f71d2d9ddc2b4d0c316a2aad943",
                         "C inventory scroll reference changed")
        self.assertEqual(sha256("".join(donor.split()).encode()).hexdigest(),
                         "1c1907d3c07aa35244f31c500eb5327a6c6ddb8442ff1d7e1c47084ea6729954",
                         "Rust inventory scroll reference changed")


class InventoryPotionsDonorTests(unittest.TestCase):
    def test_inventory_potions_donor_sources_are_pinned(self):
        root = Path(__file__).resolve().parents[2]
        c = (root / "angband/src/borg/borg-trait.c").read_text()
        start = c.index("        case TV_POTION:")
        end = c.index("        /* Scrolls */", start)
        rust = (root / "borg-rs/src/track_r/inventory_potions.rs").read_text()
        donor = rust.split("    fn donor(", 1)[1].split("    fn trace(", 1)[0]
        self.assertEqual(sha256("".join(c[start:end].split()).encode()).hexdigest(),
                         "c5343f4a0eced92751c54488b7220cf8ee97842bd7b13a61f8a57bbc07e5161b",
                         "C inventory potion reference changed")
        self.assertEqual(sha256("".join(donor.split()).encode()).hexdigest(),
                         "29fb667aec769e95d3feb5f5d331c5a84faeb8472db1797fae679438c9b229aa",
                         "Rust inventory potion reference changed")


class InventoryFoodDonorTests(unittest.TestCase):
    def test_inventory_food_donor_sources_are_pinned(self):
        root = Path(__file__).resolve().parents[2]
        c = (root / "angband/src/borg/borg-trait.c").read_text()
        start = c.index("                /* check for food that hurts us */")
        end = c.index("        /* Potions */", start)
        rust = (root / "borg-rs/src/track_r/inventory_food.rs").read_text()
        donor = rust.split("    fn donor(", 1)[1].split("    fn trace(", 1)[0]
        self.assertEqual(sha256("".join(c[start:end].split()).encode()).hexdigest(),
                         "805bfebe1d9340da3b930f9d9e551535685c5202fa53e0d639a351fa865e92a9",
                         "C inventory food reference changed")
        self.assertEqual(sha256("".join(donor.split()).encode()).hexdigest(),
                         "e815caf8ff7a5ff32a31dcc298e5b5aa6ffe5cfdaacbee05e6ed23dfda3de997",
                         "Rust inventory food reference changed")


class AmmoScanDonorTests(unittest.TestCase):
    def test_ammo_scan_donor_sources_are_pinned(self):
        root = Path(__file__).resolve().parents[2]
        c = (root / "angband/src/borg/borg-trait.c").read_text()
        start = c.index("static void borg_notice_ammo(int slot)")
        end = c.index("    /* Only enchant ammo", start)
        rust = (root / "borg-rs/src/track_r/ammo_scan.rs").read_text()
        donor = rust.split("    fn donor(", 1)[1].split("    fn trace(", 1)[0]
        self.assertEqual(sha256("".join(c[start:end].split()).encode()).hexdigest(),
                         "9d3c3ea322011aa53f9e7a22c6fa24e568a5158c2bb401a45d0cfb97b896c331",
                         "C ammunition scan reference changed")
        self.assertEqual(sha256("".join(donor.split()).encode()).hexdigest(),
                         "0e7d6f58c0b3c2a2f239eab1dc23635feb08221f13b30b363e41124474427940",
                         "Rust ammunition scan reference changed")


class AmmoEnchantmentsDonorTests(unittest.TestCase):
    def test_ammo_enchantments_donor_sources_are_pinned(self):
        # Pin the patched C rule and the traced copy of the previous inline Rust rule.
        root = Path(__file__).resolve().parents[2]
        c = (root / "angband/src/borg/borg-trait.c").read_text()
        start = c.index("    /* Only enchant ammo if we have a good shooter,",
                        c.index("static void borg_notice_ammo"))
        end = c.index("\n}", start)
        rust = (root / "borg-rs/src/track_r/ammo_enchantments.rs").read_text()
        donor = rust.split("    fn donor(", 1)[1].split("    fn trace(", 1)[0]
        self.assertEqual(sha256("".join(c[start:end].split()).encode()).hexdigest(),
                         "071067cb763810c45f033eb2c6c258259b56bdbd8689ada5e86ca8e9101ff793",
                         "C ammunition reference changed")
        self.assertEqual(sha256("".join(donor.split()).encode()).hexdigest(),
                         "13d308e7820eecb599b010df06174fafe856eaf88bee60d36d86d38bed6a43e3",
                         "Rust ammunition reference changed")


class EquipmentDefencesDonorTests(unittest.TestCase):
    def test_equipment_defences_donor_sources_are_pinned(self):
        # The C block and the Rust test transcription were verified against c6588377.
        # Pin both so a change to the implementation and its test oracle cannot silently pass.
        root = Path(__file__).resolve().parents[2]
        c = (root / "angband/src/borg/borg-trait.c").read_text()
        start = c.index("        if (of_has(item->flags, OF_REGEN))",
                        c.index("borg.trait[BI_CRSEVULN] = true;"))
        end = c.index("        /* HACK: Net-zero", start)
        rust = (root / "borg-rs/src/track_r/equipment_defences.rs").read_text()
        donor = rust.split("    fn donor(", 1)[1].split("    fn trace(", 1)[0]
        self.assertEqual(sha256("".join(c[start:end].split()).encode()).hexdigest(),
                         "06cee94343e931ec6050779d1beb79bdeb8009ecb7ece8df6618d46fa60b6594",
                         "C equipment-defences reference changed")
        self.assertEqual(sha256("".join(donor.split()).encode()).hexdigest(),
                         "55456af276c6f2066cb996b4090b5ae33d4e9c0f2e2a0ce993ac7a6604abd088",
                         "Rust equipment-defences reference changed")


class ReplaySetupTests(unittest.TestCase):
    def test_shadow_reference_is_required_without_environment_default(self):
        stderr = io.StringIO()
        argv = ["check.py", "donor", "candidate", "out"]
        with patch.dict(os.environ, {}, clear=True), patch.object(sys, "argv", argv), contextlib.redirect_stderr(stderr):
            with self.assertRaises(SystemExit) as err:
                check.main()
        self.assertEqual(err.exception.code, 2)
        self.assertIn("--shadow-reference", stderr.getvalue())

    def test_replay_maps_and_checks_the_three_pinned_builds(self):
        donor, candidate, shadow = object(), object(), object()
        with TemporaryDirectory() as temp:
            root = Path(temp).resolve()
            paths = [root / name for name in ("donor", "candidate", "out", "shadow")]
            argv = ["check.py", *map(str, paths[:3]), "--candidate-commit", "candidate-sha",
                    "--shadow-reference", str(paths[3])]
            with patch.object(sys, "argv", argv), patch.object(Build, "load", side_effect=[donor, candidate, shadow]) as load, \
                    patch.object(check, "ensure_comparable") as compatible, \
                    patch.object(check, "smoke", return_value=({}, {}, 0)) as smoke, \
                    patch.object(check, "comparison", return_value=True):
                self.assertEqual(check.main(), 0)
        self.assertEqual(load.call_args_list, [
            call(paths[0], check.DONOR),
            call(paths[1], "candidate-sha", vanilla_caution="frozen"),
            call(paths[3], check.SHADOW_REFERENCE),
        ])
        self.assertEqual(compatible.call_args_list, [
            call(donor, candidate), call(donor, shadow), call(shadow, candidate),
        ])
        smoke.assert_called_once_with({"native": donor, "check": shadow, "switch": shadow, "full": candidate}, paths[2], 3)

    def test_retired_mode_requires_the_expected_rejection_and_executable(self):
        with TemporaryDirectory() as temp:
            directory = Path(temp)
            build = SimpleNamespace(source=directory, build_id={"binary_sha256": "candidate"})
            process = {
                "exit_code": 2, "executable_sha256_before": "candidate", "executable_sha256_after": "candidate",
            }
            (directory / "process.json").write_text(json.dumps(process))
            (directory / "stderr.log").write_text("borg: BORG_SHADOW expects full\n")
            with patch("vault.subprocess.run", return_value=SimpleNamespace(returncode=1)) as run, contextlib.redirect_stdout(io.StringIO()):
                reject_retired_policy_mode(build, directory)
                self.assertEqual(run.call_args.kwargs["env"]["BORG_SHADOW"], "off")
                for field, value in (("exit_code", 0), ("executable_sha256_after", "other")):
                    with self.subTest(field=field):
                        (directory / "process.json").write_text(json.dumps({**process, field: value}))
                        with self.assertRaises(ValueError):
                            reject_retired_policy_mode(build, directory)


class PatchedV17SavedReplayTests(unittest.TestCase):
    def test_repeat_assertion_rejects_failure_without_escape(self):
        with TemporaryDirectory() as temp:
            run = Path(temp)
            (run / "messages.log").write_text("1 10 0 # Normal failure.\n2 10 0 Cancelled.\n")
            keys = run / "keys.log"
            keys.write_text("0 1 6f 0\n10 1 e000 0\n10 1 20 0\n")
            patched_v17.verify_failed_repeat(run)
            keys.write_text("0 1 6f 0\n10 1 20 0\n10 1 20 0\n")
            with self.assertRaisesRegex(ValueError, "no parsed repeat failure"):
                patched_v17.verify_failed_repeat(run)

    def test_sprint_assertion_requires_penalty_and_expiry_in_order(self):
        with TemporaryDirectory() as temp:
            run = Path(temp)
            (run / "messages.log").write_text(
                "1 10 0 You suddenly stop sprinting.\n"
                "1 10 0 You feel yourself moving slower!\n"
                "2 20 0 You feel yourself speed up.\n"
            )
            state = run / "state.log"

            def write_timed(values):
                state.write_text("".join(f"0 0,0 d5/5 hp1/1 sp0/0 f0 au0 xp0 lv1 t{value}\n"
                                         for value in values))
            write_timed(("29:2", "1:98", "-"))
            patched_v17.verify_sprint_expiry(run)
            write_timed(("29:2", "-", "1:98"))
            with self.assertRaisesRegex(ValueError, "did not observe penalty expiry"):
                patched_v17.verify_sprint_expiry(run)


class GateTests(unittest.TestCase):
    def test_patched_v17_gate_rejects_missing_policy_coverage(self):
        required = patched_v17.REQUIRED_FIXED_ENTRIES
        with self.assertRaisesRegex(ValueError, "did not reach typed policies: device_failure"):
            patched_v17.require_entries("fixed suites", required - {"device_failure"}, required)


    def setUp(self):
        scratch = TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.output = Path(scratch.name)
        self.dirs = {arm: self.output / arm for arm in ARMS}
        self.builds = {arm: SimpleNamespace(build_id={}) for arm in ARMS}
        self.outcomes = {"1": {arm: "turn_cap" for arm in ARMS}}
        for directory in self.dirs.values():
            (directory / "user").mkdir(parents=True)
            (directory / "user/borg.txt").write_text("stock")
            for stream in STREAMS:
                (directory / stream).write_text("stream")
            (directory / "messages.log").write_text(
                "# Dropping junk item\n# Junking 0 gold (full)\n"
                "# Junking 0 power (slow) value 1\n# Junking 0 power (slow) value 1\n"
                "# Destroying floor item.\n# Dumping arrow. Bad ammo in quiver.\n"
                "# Removing hat. Power with: (5) Power w/o (5)\n# Identifying item.\n"
                "# Re-entering a shop\n"
                "# Flowing toward spastic at cost 0\n# Spastic Searching at (1,1)...value:0\n"
                "# Flowing toward Recover Grid at cost 7\n"
                "# Flowing toward vein at cost 2\n# Flowing toward vault excavation at cost 4\n"
                "# Flowing toward dark-3 at cost 3\n"
                "# Flowing toward anti-summon corridor north type 1 at cost 1\n"
                "# Flowing toward targetable position at cost 2\n"
                "# Flowing toward kill at cost 5\n"
                "# Flowing toward item at cost 1\n# Flowing toward Scum item at cost 3\n"
                "0 0 0 # Flowing toward item at cost 2\n"
                "# Performing perma-spell type 7 with value 1\n"
                "Recharging Staff with current charge of 1\nRecharging Wand with current charge of 0\n"
            )
        for arm in ARMS[1:]:
            self.write_receipt(arm, 42)
            self.write_effects(arm)

    def write_receipt(self, arm, calls, mismatches=0, entry="wall_like"):
        entries = {name: {"calls": 42, "mismatches": 0, "first": None} for name in ENTRIES}
        entries["equipment_enchantments"]["calls"] = 8 * entries["equipment_closeout"]["calls"]
        entries["recovery_roll"]["calls"] = 2
        entries["combat_healing_roll"]["calls"] = 1
        entries["attack_roll"]["calls"] = 1
        entries["junk_preference"]["calls"] = 1
        entries["disposal_rank"]["calls"] = 3
        entries["removal_preference"]["calls"] = 1
        entries["twitchy_draw"]["calls"] = 0
        entries["twitchy_move"]["calls"] = 0
        entries["secret_door_count"]["calls"] = 9
        entries["terrain_flow_plan"]["calls"] = 2
        entries["monster_dig_range"]["calls"] = 1
        entries["monster_aim_offsets"]["calls"] = 1
        entries["stair_prep_rest"]["calls"] = 1
        entries["floor_item_flow"]["calls"] = 2
        entries["magic_test_prompt"]["calls"] = 1
        entries["decurse_target"]["calls"] = 1
        entries["wear_preference"]["calls"] = 1
        entries["trade_preference"]["calls"] = 4
        entries["trade_keys"]["calls"] = 4
        entries["dungeon_plan"]["calls"] = len(DUNGEON_PHASE_ACTIONS)
        entries["level_timeout"]["calls"] = 1
        entries["combat_cure"]["calls"] = 1
        entries["attack_selection"]["calls"] = 3
        entries["defence_selection"]["calls"] = 3
        entries["resistance_projection"]["calls"] = 1
        entries["attack_wait_effects"]["calls"] = 1
        entries["landing_risk"]["calls"] = 1
        entries["caution_move"]["calls"] = 1
        entries["caution_goal"]["calls"] = 2
        entries["caution_response"]["calls"] = 1
        entries["critical_escape"]["calls"] = 1
        entries["standard_escape"]["calls"] = 1
        entries["emergency_escape"]["calls"] = 1
        entries["cheap_recovery"]["calls"] = 1
        entries["later_recovery"]["calls"] = 1
        entries["rod_rest"]["calls"] = 0
        entries["elemental_spell"]["calls"] = 0
        entries["summon_threat"]["calls"] = 0
        entries["breath_threat"]["calls"] = 0
        entries["special_spell_threat"]["calls"] = 0
        entries["back_away_danger"]["calls"] = 0
        entries["ammo_choice"]["calls"] = 0
        entries["defence_improvement"]["calls"] = 0
        entries["back_away_tie"]["calls"] = 0
        entries["healing_rest"]["calls"] = 1
        entries["mana_rest"]["calls"] = 1
        first = {"input": 5000, "native": 2000, "candidate": 2001} if mismatches else None
        entries[entry] = {"calls": calls, "mismatches": mismatches, "first": first}
        if arm != "full":
            # The frozen shadow reference writes these receipts and predates these entries.
            for name in POST_REFERENCE_ENTRIES:
                entries.pop(name, None)
        row = {"schema": "borg-rs/track-r@2", "mode": arm, "entries": entries}
        if arm == "full":
            row["legacy_policy_callbacks"] = 0
        (self.dirs[arm] / "track-r.json").write_text(json.dumps(row))

    def write_effects(self, arm, draws=(3, 71)):
        events = [{"event": "recovery_draw", "draw": draw} for draw in draws]
        events += [
            {"event": "combat_healing_draw", "draw": 47},
            {"event": "attack_roll", "draw": 31, "threshold": 2},
            {"event": "rest", "kind": "healing", "effect": "note"},
            {"event": "rest", "kind": "healing", "effect": "keys", "command": ord("&")},
            {"event": "rest", "kind": "healing", "effect": "reset_bounce"},
            {"event": "rest", "kind": "healing", "effect": "reset_invisibility"},
            {"event": "desperate", "active": True},
            {"event": "flow_tie_draw", "bound": 3, "draw": 1},
            {"event": "flow_cache_reset", "grid_flags_cleared": True, "queue_reset": True, "consumed": True},
            {"event": "recall_wait", "queue_matches": True},
            {"event": "level_timeout", "action": "RandomStair", "draw": 50, "direction": 1},
            {"event": "dungeon_phase", "phase": "Encounter", "attempts": 2, "succeeded": True},
            {"event": "stair_flow", "up": True, "succeeded": False},
            {"event": "desperate", "active": False},
            {"event": "rest", "kind": "mana", "effect": "note"},
            {"event": "rest", "kind": "mana", "effect": "keys", "command": ord("*")},
            {"event": "rest", "kind": "mana", "effect": "leave_shop"},
            {"event": "landing_draws", "distance": 10, "scary": 3, "pairs": 150,
             "checksum": "8b117fbd2eae33bf"},
            {"event": "combat_scores", "domain": "Attack", "candidates": 3,
             "checksum": "8b117fbd2eae33bf", "best": {"index": 1, "score": 5}, "executed": 5},
            {"event": "resistance_projection", "profile": "All", "before": 5,
             "raised": 31, "restored": 5, "danger": 18},
            {"event": "combat_wait", "effect": "QueueWait"},
            {"event": "combat_wait", "effect": "NoteMonster"},
            {"event": "combat_wait", "effect": "SetWaiting"},
            {"event": "clear_combat_waiting", "waiting": False},
            {"event": "shop_reentry", "queue_matches": True},
            {"event": "secret_door_search", "valid": True},
            {"event": "secret_door_flow", "committed": True, "moved": False},
            {"event": "recovery_flow", "count": 2, "committed": True, "moved": True},
            {"event": "terrain_flow", "route": "Vein", "committed": True, "moved": True},
            {"event": "terrain_flow", "route": "Vault", "committed": True, "moved": False},
            {"event": "dark_flow", "method": "Local", "committed": True, "moved": True},
            {"event": "monster_dig", "route": "Corridor(North)", "committed": True, "moved": True},
            {"event": "monster_aim", "restored": True, "found": True, "committed": True, "moved": True},
            {"event": "monster_pursuit", "count": 2, "committed": True, "moved": True},
            {"event": "stair_prep", "prep": "Heroism", "completed": False, "previous": 0, "no_rest": 0},
            {"event": "stair_prep", "prep": "Bless", "completed": True, "previous": 0, "no_rest": 11000},
            {"event": "floor_item_flow", "purpose": "Collect", "count": 1, "committed": True, "moved": True},
            {"event": "floor_item_flow", "purpose": "StairScum", "count": 3, "committed": True, "moved": True},
            {"event": "buff_selected", "buff": 7, "score": 1, "executed_score": 1, "simulated": False},
            {"event": "magic_study", "explicit": True, "queue_matches": True},
            {"event": "magic_study", "explicit": False, "queue_matches": True},
            {"event": "magic_test_prompt", "prompt": "SelfTarget", "queue_matches": True},
            {"event": "decurse_selection", "method": "Scroll", "queue_matches": True},
            *({"event": "maintenance_selection", "selection": selection, "queue_matches": True}
              for selection in ("Identify", "Armour")),
            *({"event": "recharge_selection", "staff": staff, "queue_matches": True}
              for staff in (True, False)),
            *({"event": "used_immediate_item", "scroll": scroll} for scroll in (True, False)),
            *({"event": "cleanup_command", "action": action, "queue_matches": True}
              for action in ("Floor", "Quiver", "Equipment")),
            {"event": "removal_trial", "equipment_restored": True, "pack_empty": True},
            *({"event": "disposal_trial", "path": path, "restored": True}
              for path in ("Space", "Overweight", "Overweight")),
            *({"event": "disposal_command", "path": path, "consumed": consumed, "queued": True}
              for path, consumed in (("Space", False), ("Overweight", True), ("Overweight", False))),
            {"event": "junk_trial", "restored": True},
            {"event": "junk_command", "queue_matches": True},
            {"event": "wear_trial", "pack_restored": True, "equipment_restored": True, "hole_quantity": 0},
            *({"event": "trade_trial", "trial": kind, "inventory_restored": True, "ware_restored": True}
              for kind in ("Buy", "Sell", "TakeFromHome", "DepositAtHome")),
            *({"event": "trade_command", "trial": kind, "queue_matches": True, "goals_cleared": True}
              for kind in ("Buy", "Sell", "TakeFromHome", "DepositAtHome")),
            *({"event": "dungeon_phase", "phase": phase, "attempts": 1, "succeeded": True}
              for phase in DUNGEON_PHASE_ACTIONS if phase != "Encounter"),
            {"event": "combat_scores", "domain": "Defence", "candidates": 3,
             "checksum": "8b117fbd2eae33bf", "best": {"index": -1, "score": 0}, "executed": None},
            {"event": "caution_response", "response": "DefendFirst",
             "attempted": ["Defend", "Heal"], "succeeded": True},
            {"event": "begin_caution_goal", "goal": "Leaving", "active": False},
            {"event": "caution_goal", "goal": "Leaving", "effect": "Note"},
            {"event": "caution_goal", "goal": "Leaving", "effect": "Set"},
            {"event": "begin_caution_goal", "goal": "Leaving", "active": True},
            {"event": "caution_move", "effect": "set_goal", "step": "Direction(6)"},
            {"event": "caution_move", "effect": "note"},
            {"event": "caution_move", "effect": "queue_step", "step": "Direction(6)"},
            {"event": "caution_move", "effect": "clear_flow"},
            {"event": "begin_cure", "pass": "first", "cure": "Poison"},
            {"event": "treatment", "treatment": "FastRecoveryMushroom", "succeeded": False},
            {"event": "treatment", "treatment": "Activate(RemFearPois)", "succeeded": True},
            {"event": "end_cure", "succeeded": True},
            {"event": "begin_cure", "pass": "combat", "cure": "SevereConfusion"},
            {"event": "treatment", "treatment": "Quaff(StarHealing)", "succeeded": True},
            {"event": "end_cure", "succeeded": True},
            {"event": "direct_escape_attempt", "phase": False,
             "attempt": "DimensionDoor(5)", "succeeded": True},
            {"event": "begin_standard_escape", "stage": "TierTwoTeleport", "allow_fail": 35},
            {"event": "standard_escape_attempt", "attempt": "DimensionDoor(25)", "succeeded": True},
            {"event": "borrow_mana", "saved": 1, "full": 20},
            {"event": "emergency_attempt", "stage": 2, "cast": "ActivatePhase", "succeeded": False},
            {"event": "emergency_attempt", "stage": 2, "cast": "ReadPhase", "succeeded": True},
            {"event": "finish_mana", "succeeded": True, "value": 20},
        ]
        (self.dirs[arm] / EFFECTS_LOG).write_text("".join(json.dumps(event) + "\n" for event in events))

    def gate(self, same=True, planned_cells=len(ARMS), require_saved=False, require_zoo=False):
        required = coverage_entries(saved=require_saved, zoo=require_zoo)
        diff = SimpleNamespace(compare_run=lambda *_: same)
        with contextlib.redirect_stderr(io.StringIO()), contextlib.redirect_stdout(io.StringIO()):
            return comparison({"1": self.dirs}, self.builds, diff, self.output,
                              self.outcomes, planned_cells, required,
                              required_effects=SAVED_EFFECTS if require_saved else ())

    def test_panel_detection_counts_one_live_note_per_effect(self):
        path = self.output / "panel-messages.log"
        path.write_bytes(b"0 0 0 # Checking for monsters.\n7 9 0 # Checking for monsters.\n")
        counts = dict.fromkeys(
            (f"panel_detection_{kind}" for kind in
             ("General", "Monsters", "TrapsDoorsStairs", "Traps", "Doors", "Walls", "Objects")),
            0,
        )
        counts["panel_detection_Monsters"] = 1
        check_panel_detection(path, counts)
        counts["panel_detection_Monsters"] = 2
        with self.assertRaisesRegex(ValueError, "one panel detection effect per Monsters note"):
            check_panel_detection(path, counts)

    def test_valid(self):
        self.assertTrue(self.gate())

    def test_saved_suite_requires_targeted_policies(self):
        self.assertTrue(self.gate())
        self.assertFalse(self.gate(require_saved=True))
        report = json.loads((self.output / "comparison.json").read_text())
        self.assertIn("check: rod_rest has no coverage", report["failures"])
        self.assertIn("check: elemental_spell has no coverage", report["failures"])
        self.assertIn("check: summon_threat has no coverage", report["failures"])
        self.assertIn("check: breath_threat has no coverage", report["failures"])
        self.assertIn("check: special_spell_threat has no coverage", report["failures"])
        self.assertIn("check: back_away_danger has no coverage", report["failures"])
        self.assertIn("check: ammo_choice has no coverage", report["failures"])
        self.assertIn("check: defence_improvement has no coverage", report["failures"])

    def test_zoo_suite_requires_back_away_ties(self):
        self.assertTrue(self.gate())
        self.assertFalse(self.gate(require_zoo=True))
        report = json.loads((self.output / "comparison.json").read_text())
        self.assertIn("check: back_away_tie has no coverage", report["failures"])

    def test_injected_direct_escape_attempt_out_of_order(self):
        receipt = self.dirs["switch"] / EFFECTS_LOG
        receipt.write_text(receipt.read_text().replace("DimensionDoor(5)", "TeleportSelf(5)"))
        self.assertFalse(self.gate())

    def test_injected_level_timeout_direction_disagrees_with_draw(self):
        receipt = self.dirs["switch"] / EFFECTS_LOG
        events = [json.loads(line) for line in receipt.read_text().splitlines()]
        timeout = next(event for event in events if event["event"] == "level_timeout")
        timeout["direction"] = -1
        receipt.write_text("".join(json.dumps(event) + "\n" for event in events))
        self.assertFalse(self.gate())
        report = json.loads((self.output / "comparison.json").read_text())
        self.assertTrue(any("level timeout direction disagrees" in failure for failure in report["failures"]))

    def test_saved_suite_requires_an_executed_combat_wait(self):
        for arm in ARMS[1:]:
            self.write_receipt(arm, 0, entry="attack_wait_effects")
            receipt = self.dirs[arm] / EFFECTS_LOG
            lines = [line for line in receipt.read_text().splitlines() if '"combat_wait"' not in line]
            receipt.write_text("\n".join(lines) + "\n")
        self.assertTrue(self.gate())
        self.assertFalse(self.gate(require_saved=True))
        report = json.loads((self.output / "comparison.json").read_text())
        self.assertIn("check: attack_wait_effects has no coverage", report["failures"])

    def test_saved_suite_requires_clearing_a_combat_wait(self):
        self.gate(require_saved=True)
        report = json.loads((self.output / "comparison.json").read_text())
        for arm in ARMS[1:]:
            self.assertEqual(report["effect_coverage"][arm]["clear_combat_waiting"], 1)
            self.assertNotIn(f"{arm}: clear_combat_waiting has no effect coverage", report["failures"])
            receipt = self.dirs[arm] / EFFECTS_LOG
            events = [line for line in receipt.read_text().splitlines()
                      if json.loads(line)["event"] != "clear_combat_waiting"]
            receipt.write_text("\n".join(events) + "\n")
        self.assertTrue(self.gate())
        self.assertFalse(self.gate(require_saved=True))
        report = json.loads((self.output / "comparison.json").read_text())
        for arm in ARMS[1:]:
            self.assertIn(f"{arm}: clear_combat_waiting has no effect coverage", report["failures"])

    def test_saved_suite_requires_resistance_projections(self):
        for arm in ARMS[1:]:
            self.write_receipt(arm, 0, entry="resistance_projection")
            receipt = self.dirs[arm] / EFFECTS_LOG
            lines = [line for line in receipt.read_text().splitlines() if '"resistance_projection"' not in line]
            receipt.write_text("\n".join(lines) + "\n")
        self.assertTrue(self.gate())
        self.assertFalse(self.gate(require_saved=True))
        report = json.loads((self.output / "comparison.json").read_text())
        self.assertIn("check: resistance_projection has no coverage", report["failures"])

    def test_saved_suite_requires_each_dungeon_phase(self):
        for phase in DUNGEON_PHASE_ACTIONS:
            with self.subTest(phase=phase):
                for arm in ARMS[1:]:
                    self.write_receipt(arm, len(DUNGEON_PHASE_ACTIONS) - 1, entry="dungeon_plan")
                    self.write_effects(arm)
                    receipt = self.dirs[arm] / EFFECTS_LOG
                    lines = [line for line in receipt.read_text().splitlines()
                             if json.loads(line).get("phase") != phase]
                    receipt.write_text("\n".join(lines) + "\n")
                self.assertTrue(self.gate())
                self.assertFalse(self.gate(require_saved=True))
                report = json.loads((self.output / "comparison.json").read_text())
                for arm in ARMS[1:]:
                    self.assertIn(f"{arm}: dungeon_{phase} has no effect coverage", report["failures"])

    def test_accepts_flow_observations_before_desperate_stair_outcome(self):
        for arm in ARMS[1:]:
            receipt = self.dirs[arm] / EFFECTS_LOG
            lines = receipt.read_text().splitlines()
            outcome = next(i for i, line in enumerate(lines) if '"stair_flow"' in line)
            lines[outcome:outcome] = [
                json.dumps({"event": "flow_terrain_roll", "kind": "DoorAlternate", "draw": 71}),
                json.dumps({"event": "flow_contact", "contact": "Climb"}),
            ]
            receipt.write_text("\n".join(lines) + "\n")
        self.assertTrue(self.gate())

    def test_rejects_an_invalid_draw_inside_desperate_stairs(self):
        receipt = self.dirs["switch"] / EFFECTS_LOG
        receipt.write_text(receipt.read_text().replace('"bound": 3, "draw": 1', '"bound": 3, "draw": 3'))
        self.assertFalse(self.gate())
        report = json.loads((self.output / "comparison.json").read_text())
        self.assertTrue(any("invalid flow tie draw" in failure for failure in report["failures"]))

    def test_rejects_recall_between_stair_outcome_and_cleanup(self):
        receipt = self.dirs["switch"] / EFFECTS_LOG
        lines = receipt.read_text().splitlines()
        recall = next(i for i, line in enumerate(lines) if '"recall_wait"' in line)
        observation = lines.pop(recall)
        outcome = next(i for i, line in enumerate(lines) if '"stair_flow"' in line)
        lines.insert(outcome + 1, observation)
        receipt.write_text("\n".join(lines) + "\n")
        self.assertFalse(self.gate())
        report = json.loads((self.output / "comparison.json").read_text())
        self.assertTrue(any("invalid desperate stair attempt order" in failure for failure in report["failures"]))

    def test_injected_resistance_projection_leaves_flags_raised(self):
        receipt = self.dirs["switch"] / EFFECTS_LOG
        receipt.write_text(receipt.read_text().replace('"restored": 5', '"restored": 31'))
        self.assertFalse(self.gate())

    def test_injected_monster_aim_leaves_the_player_projected(self):
        receipt = self.dirs["switch"] / EFFECTS_LOG
        receipt.write_text(receipt.read_text().replace(
            '"event": "monster_aim", "restored": true',
            '"event": "monster_aim", "restored": false',
        ))
        self.assertFalse(self.gate())
        report = json.loads((self.output / "comparison.json").read_text())
        self.assertTrue(any("monster aim did not restore the player position" in failure
                            for failure in report["failures"]))

    def test_injected_spell_test_queues_the_wrong_prompt(self):
        receipt = self.dirs["switch"] / EFFECTS_LOG
        receipt.write_text(receipt.read_text().replace(
            '"event": "magic_test_prompt", "prompt": "SelfTarget", "queue_matches": true',
            '"event": "magic_test_prompt", "prompt": "SelfTarget", "queue_matches": false',
        ))
        self.assertFalse(self.gate())
        report = json.loads((self.output / "comparison.json").read_text())
        self.assertTrue(any("spell test queued a different prompt" in failure
                            for failure in report["failures"]))

    def test_injected_recharge_selection_queues_the_wrong_target(self):
        receipt = self.dirs["switch"] / EFFECTS_LOG
        receipt.write_text(receipt.read_text().replace(
            '"event": "recharge_selection", "staff": true, "queue_matches": true',
            '"event": "recharge_selection", "staff": true, "queue_matches": false',
        ))
        self.assertFalse(self.gate())
        report = json.loads((self.output / "comparison.json").read_text())
        self.assertTrue(any("selected recharge queued a different target" in failure
                            for failure in report["failures"]))

    def test_injected_removal_trial_leaves_pack_occupied(self):
        receipt = self.dirs["switch"] / EFFECTS_LOG
        receipt.write_text(receipt.read_text().replace('"pack_empty": true', '"pack_empty": false'))
        self.assertFalse(self.gate())
        report = json.loads((self.output / "comparison.json").read_text())
        self.assertTrue(any("removal trial did not restore" in failure for failure in report["failures"]))

    def test_injected_wear_trial_leaves_equipment_displaced(self):
        receipt = self.dirs["switch"] / EFFECTS_LOG
        receipt.write_text(receipt.read_text().replace(
            '"event": "wear_trial", "pack_restored": true, "equipment_restored": true',
            '"event": "wear_trial", "pack_restored": true, "equipment_restored": false',
        ))
        self.assertFalse(self.gate())
        report = json.loads((self.output / "comparison.json").read_text())
        self.assertTrue(any("wear trial did not restore its slots" in failure for failure in report["failures"]))

    def test_injected_trade_trial_loses_ware(self):
        receipt = self.dirs["switch"] / EFFECTS_LOG
        receipt.write_text(receipt.read_text().replace('"ware_restored": true', '"ware_restored": false'))
        self.assertFalse(self.gate())
        report = json.loads((self.output / "comparison.json").read_text())
        self.assertTrue(any("trade trial did not restore its slots" in failure for failure in report["failures"]))

    def test_injected_trade_command_does_not_match_queue(self):
        receipt = self.dirs["switch"] / EFFECTS_LOG
        buy = '"event": "trade_command", "trial": "Buy", "queue_matches": '
        receipt.write_text(receipt.read_text().replace(buy + "true", buy + "false"))
        self.assertFalse(self.gate())
        report = json.loads((self.output / "comparison.json").read_text())
        self.assertTrue(any("trade command order or goal reset differs" in failure for failure in report["failures"]))

    def test_injected_dungeon_phase_stops_after_failure(self):
        receipt = self.dirs["switch"] / EFFECTS_LOG
        receipt.write_text(receipt.read_text().replace('"attempts": 2, "succeeded": true',
                                                       '"attempts": 2, "succeeded": false'))
        self.assertFalse(self.gate())
        report = json.loads((self.output / "comparison.json").read_text())
        self.assertTrue(any("invalid dungeon Encounter stop" in failure for failure in report["failures"]))

    def test_injected_combat_selection_outside_candidate_list(self):
        receipt = self.dirs["switch"] / EFFECTS_LOG
        receipt.write_text(receipt.read_text().replace('"index": 1', '"index": 3'))
        self.assertFalse(self.gate())

    def test_injected_caution_goal_effects_reversed(self):
        receipt = self.dirs["switch"] / EFFECTS_LOG
        lines = receipt.read_text().splitlines()
        index = next(i for i, line in enumerate(lines) if '"begin_caution_goal"' in line)
        lines[index + 1], lines[index + 2] = lines[index + 2], lines[index + 1]
        receipt.write_text("\n".join(lines) + "\n")
        self.assertFalse(self.gate())

    def test_saved_escape_fixture_requires_named_stages(self):
        receipt = self.dirs["switch"] / EFFECTS_LOG
        self.assertEqual(missing_escape_stages(receipt, ("TierTwoTeleport", "ShootAndScoot")),
                         {"ShootAndScoot"})

    def test_injected_standard_escape_attempt_after_success(self):
        receipt = self.dirs["switch"] / EFFECTS_LOG
        lines = receipt.read_text().splitlines()
        index = next(i for i, line in enumerate(lines) if "DimensionDoor(25)" in line)
        lines.insert(index + 1, json.dumps({"event": "standard_escape_attempt",
                                          "attempt": "TeleportSelf(25)", "succeeded": True}))
        receipt.write_text("\n".join(lines) + "\n")
        self.assertFalse(self.gate())

    def test_actual_gameplay_difference(self):
        self.assertFalse(self.gate(same=False))

    def test_injected_policy_mismatch(self):
        self.write_receipt("switch", 42, mismatches=1, entry="monster_danger")
        self.assertFalse(self.gate())

    def test_equipment_passes_must_cover_every_admitted_slot(self):
        for entry in ("equipment_defences", "equipment_armour"):
            for calls in (0, 41, 84):
                with self.subTest(entry=entry, calls=calls):
                    self.write_receipt("full", calls, entry=entry)
                    with self.assertRaisesRegex(ValueError, f"{entry} must run once"):
                        check.receipt(self.dirs["full"] / "track-r.json", "full")

    def test_equipment_closeout_entries_must_run_once_per_closeout(self):
        path = self.dirs["full"] / "track-r.json"
        for entry in ("equipment_senses", "equipment_vulnerabilities"):
            for calls in (0, 41, 43):
                with self.subTest(entry=entry, calls=calls):
                    self.write_receipt("full", calls, entry=entry)
                    with self.assertRaisesRegex(ValueError, f"{entry} must run once"):
                        check.receipt(path, "full")
            self.write_receipt("full", 42, entry=entry)
            self.assertEqual(check.receipt(path, "full")[entry], 42)

    def test_equipment_enchantments_must_check_eight_slots_per_pass(self):
        path = self.dirs["full"] / "track-r.json"
        expected = 8 * 42
        for calls in (0, expected - 1, expected + 1):
            with self.subTest(calls=calls):
                self.write_receipt("full", calls, entry="equipment_enchantments")
                with self.assertRaisesRegex(ValueError, "equipment_enchantments must run eight times"):
                    check.receipt(path, "full")
        self.write_receipt("full", expected, entry="equipment_enchantments")
        self.assertEqual(check.receipt(path, "full")["equipment_enchantments"], expected)

    def test_zero_coverage(self):
        self.write_receipt("check", 0, entry="grid_danger")
        self.write_receipt("switch", 0, entry="grid_danger")
        self.assertFalse(self.gate())

    def test_different_coverage(self):
        self.write_receipt("check", 41)
        self.assertFalse(self.gate())

    def test_frozen_arms_need_not_carry_entries_added_after_the_reference(self):
        for arm in ("check", "switch"):
            entries = json.loads((self.dirs[arm] / "track-r.json").read_text())["entries"]
            for name in POST_REFERENCE_ENTRIES:
                self.assertNotIn(name, entries)
        self.assertTrue(self.gate())

    def test_full_arm_must_carry_entries_added_after_the_reference(self):
        path = self.dirs["full"] / "track-r.json"
        row = json.loads(path.read_text())
        for name in POST_REFERENCE_ENTRIES:
            with self.subTest(entry=name):
                without = {**row, "entries": {key: value for key, value in row["entries"].items() if key != name}}
                path.write_text(json.dumps(without))
                self.assertFalse(self.gate())
                path.write_text(json.dumps(row))

    def test_full_arm_must_reach_entries_added_after_the_reference(self):
        path = self.dirs["full"] / "track-r.json"
        row = json.loads(path.read_text())
        for name in sorted(POST_REFERENCE_ENTRIES.intersection(coverage_entries())):
            with self.subTest(entry=name):
                original_calls = row["entries"][name]["calls"]
                row["entries"][name]["calls"] = 0
                path.write_text(json.dumps(row))
                self.assertFalse(self.gate())
                report = json.loads((self.output / "comparison.json").read_text())
                self.assertIn(f"full: {name} has no coverage", report["failures"])
                self.assertNotIn(f"check: {name} has no coverage", report["failures"])
                self.assertNotIn(f"switch: {name} has no coverage", report["failures"])
                row["entries"][name]["calls"] = original_calls
                path.write_text(json.dumps(row))

    def test_fresh_smoke_can_finish_without_eligible_ammunition(self):
        self.write_receipt("full", 0, entry="ammo_enchantments")
        self.assertTrue(self.gate())

    def test_comparison_accepts_a_full_route_without_potions(self):
        self.write_receipt("full", 0, entry="inventory_potions")
        self.assertTrue(self.gate())

    def test_comparison_accepts_a_full_route_without_scrolls(self):
        self.write_receipt("full", 0, entry="inventory_scrolls")
        self.assertTrue(self.gate())

    def test_comparison_accepts_a_full_route_without_pack_devices_or_supplies(self):
        for entry in ("inventory_rods", "inventory_wands", "inventory_staves",
                      "inventory_books", "inventory_fuel", "inventory_diggers"):
            with self.subTest(entry=entry):
                self.write_receipt("full", 0, entry=entry)
                self.assertTrue(self.gate())
                self.write_receipt("full", 42, entry=entry)

    def test_frozen_arms_reject_entries_the_reference_cannot_emit(self):
        path = self.dirs["check"] / "track-r.json"
        row = json.loads(path.read_text())
        for name in POST_REFERENCE_ENTRIES:
            with self.subTest(entry=name):
                row["entries"][name] = {"calls": 1, "mismatches": 0, "first": None}
                path.write_text(json.dumps(row))
                self.assertFalse(self.gate())
                del row["entries"][name]
                path.write_text(json.dumps(row))

    def test_frozen_arms_still_require_every_older_entry(self):
        for arm in ("check", "switch"):
            path = self.dirs[arm] / "track-r.json"
            row = json.loads(path.read_text())
            with self.subTest(arm=arm):
                path.write_text(json.dumps({**row, "entries": {k: v for k, v in row["entries"].items() if k != "wall_like"}}))
                self.assertFalse(self.gate())
                path.write_text(json.dumps(row))

    def test_detects_different_effect_order_with_equal_policy_calls(self):
        self.write_effects("switch", draws=(71, 3))
        self.assertFalse(self.gate())
        report = json.loads((self.output / "comparison.json").read_text())
        self.assertIn("1: check and switch ordered effects differ", report["failures"])

    @unittest.skipUnless("full" in ARMS, "requires the full replay arm")
    def test_full_requires_zero_legacy_callbacks(self):
        path = self.dirs["full"] / "track-r.json"
        valid = json.loads(path.read_text())
        for field in ({}, {"legacy_policy_callbacks": 1}, {"legacy_policy_callbacks": False}):
            with self.subTest(field=field):
                row = {key: value for key, value in valid.items() if key != "legacy_policy_callbacks"}
                path.write_text(json.dumps({**row, **field}))
                self.assertFalse(self.gate())
                report = json.loads((self.output / "comparison.json").read_text())
                self.assertTrue(any("full route must attest to zero legacy policy callbacks" in failure
                                    for failure in report["failures"]))

    @unittest.skipUnless("full" in ARMS, "requires the full replay arm")
    def test_detects_different_switch_and_full_effect_order(self):
        self.write_effects("full", draws=(71, 3))
        self.assertFalse(self.gate())
        report = json.loads((self.output / "comparison.json").read_text())
        self.assertEqual(report["failures"], ["1: switch and full ordered effects differ"])

    def test_missing_effect_log(self):
        (self.dirs["check"] / EFFECTS_LOG).unlink()
        self.assertFalse(self.gate())

    def test_detects_wrong_effect_order_in_both_modes(self):
        for arm in ARMS[1:]:
            trace = self.dirs[arm] / EFFECTS_LOG
            rows = trace.read_text().splitlines()
            index = next(i for i, line in enumerate(rows)
                         if json.loads(line) == {"event": "rest", "kind": "healing", "effect": "note"})
            rows[index], rows[index + 1] = rows[index + 1], rows[index]
            trace.write_text("\n".join(rows) + "\n")
        self.assertFalse(self.gate())
        report = json.loads((self.output / "comparison.json").read_text())
        self.assertTrue(any("invalid healing rest effect order" in row for row in report["failures"]))

    def test_emergency_success_keeps_borrowed_mana(self):
        for arm in ARMS[1:]:
            trace = self.dirs[arm] / EFFECTS_LOG
            rows = trace.read_text().splitlines()
            finish = json.loads(rows[-1])
            finish["value"] = 1
            rows[-1] = json.dumps(finish)
            trace.write_text("\n".join(rows) + "\n")
        self.assertFalse(self.gate())
        report = json.loads((self.output / "comparison.json").read_text())
        self.assertTrue(any("invalid emergency mana resolution" in row for row in report["failures"]))

    def test_recovery_accepts_only_a_draw_for_the_next_critical_treatment(self):
        draw = {"event": "critical_potion_roll", "draw": 30}
        treatment = {"event": "treatment", "treatment": "CureCritical { force: false }", "succeeded": False}
        end = {"event": "end_cure", "succeeded": False}
        counts = {"critical_potion_roll": 0}
        self.assertFalse(cure_receipt(iter((draw, treatment, end)), "fixture", counts))
        self.assertEqual(counts["critical_potion_roll"], 1)
        other = {**treatment, "treatment": "Quaff(Healing)"}
        with self.assertRaisesRegex(ValueError, "invalid recovery treatment order"):
            cure_receipt(iter((draw, other, end)), "fixture", counts)

    def test_recovery_stops_after_first_successful_treatment(self):
        for arm in ARMS[1:]:
            trace = self.dirs[arm] / EFFECTS_LOG
            rows = trace.read_text().splitlines()
            finish = next(i for i, row in enumerate(rows) if json.loads(row)["event"] == "end_cure")
            rows.insert(finish, rows[finish - 1])
            trace.write_text("\n".join(rows) + "\n")
        self.assertFalse(self.gate())
        report = json.loads((self.output / "comparison.json").read_text())
        self.assertTrue(any("invalid recovery treatment order" in row for row in report["failures"]))

    def test_wrong_mode(self):
        (self.dirs["switch"] / "track-r.json").write_bytes((self.dirs["check"] / "track-r.json").read_bytes())
        self.assertFalse(self.gate())

    def test_missing_state_log(self):
        (self.dirs["check"] / "state.log").unlink()
        self.assertFalse(self.gate())

    def test_missing_observer_receipt(self):
        (self.dirs["check"] / "track-r.json").unlink()
        self.assertFalse(self.gate())

    def test_missing_new_policy(self):
        path = self.dirs["check"] / "track-r.json"
        row = json.loads(path.read_text())
        del row["entries"]["recovery_roll"]
        path.write_text(json.dumps(row))
        self.assertFalse(self.gate())

    def test_missing_planned_cells(self):
        self.assertFalse(self.gate(planned_cells=6))
        report = json.loads((self.output / "comparison.json").read_text())
        self.assertIn(f"examined {len(ARMS)} distinct cells, expected 6", report["failures"])

    def test_config_difference(self):
        (self.dirs["switch"] / "user/borg.txt").write_text("changed")
        self.assertFalse(self.gate())

    def test_wrong_donor_identity(self):
        (self.output / "identity").write_text("parity_target=vanilla\nport_commit=wrong\n")
        with self.assertRaisesRegex(ValueError, "expected vanilla build at fixed"):
            Build.load(self.output, "fixed")

    def test_stock_candidate_is_not_the_frozen_reference_build(self):
        (self.output / "identity").write_text("parity_target=vanilla\nport_commit=fixed\n")
        rust = self.output / "source/build/rust"
        rust.mkdir(parents=True)
        (rust / "BUILD_ID").write_text("vanilla_caution=stock\n")
        with self.assertRaisesRegex(ValueError, "expected the frozen caution build"):
            Build.load(self.output, "fixed", vanilla_caution="frozen")

    def test_saved_control_checks_the_input_and_loaded_boundary(self):
        attempt = self.dirs["check"]
        (attempt / "config.txt").write_text("save_sha256=fixture\n")
        (attempt / "process.json").write_text(json.dumps({
            "exit_code": 0,
            "executable_sha256_before": "binary",
            "executable_sha256_after": "binary",
        }))
        (attempt / "summary.json").write_text(json.dumps({
            "loaded": True, "loaded_turn": 20004, "exact_turns": True, "stop_reason": "turns",
        }))
        self.assertEqual(saved_outcome(attempt, "fixture", 20004, "binary"), "turn_cap")
        self.assertEqual(saved_outcome(attempt, "wrong", 20004, "binary"), "harness_failure")
        self.assertEqual(saved_outcome(attempt, "fixture", 1, "binary"), "harness_failure")
        self.assertEqual(saved_outcome(attempt, "fixture", 20004, "wrong"), "harness_failure")

    def test_zoo_keeps_both_profiles_with_the_same_seed(self):
        cells = [
            {"suite": "classes-18", "profile": profile, "seed": 101, "specimen": arm}
            for profile in ("stock", "alternate") for arm in ARMS
        ]

        def cell_key(cell):
            return "{suite}/{specimen}/{profile}/{seed}".format(**cell)

        paths = zoo_paths(cells, self.output, cell_key)
        self.assertEqual(set(paths), {"classes-18/stock/101", "classes-18/alternate/101"})
        self.assertEqual({path for pair in paths.values() for path in pair.values()},
                         {self.output / cell_key(cell) for cell in cells})
        with self.assertRaisesRegex(ValueError, "duplicate Zoo cell"):
            zoo_paths(cells + cells[:1], self.output, cell_key)


if __name__ == "__main__":
    unittest.main()
