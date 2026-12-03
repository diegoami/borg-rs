//! Ordered observations made at the native boundary after a draw or effect.

use super::cleanup::CleanupAction;
use super::disposal::DisposalPath;
use std::io::{self, Write};

use super::caution::{CautionAction, CautionGoal, CautionResponse, GoalEffect, MoveEffect, StairChange, StairRule};
use super::combat::{CombatChoice, CombatDomain, ResistanceProfile, WaitEffect};
use super::dungeon::{DungeonPhase, TimeoutAction};
use super::escape::{DirectEscape, EmergencyCast, StandardEscapeStage};
use super::recovery::cures::{Cure, Treatment};
use super::recovery::{RestEffect, RestKind};
use super::town::TradeTrial;

/// FNV-1a over ordered pairs of little-endian signed integers.
#[derive(Clone, Copy)]
pub(crate) struct OrderedPairs {
    pairs: u64,
    checksum: u64,
}

impl OrderedPairs {
    pub(crate) fn new() -> Self {
        Self { pairs: 0, checksum: 0xcbf29ce484222325 }
    }

    pub(crate) fn record(&mut self, first: i32, second: i32) {
        self.pairs += 1;
        for byte in first.to_le_bytes().into_iter().chain(second.to_le_bytes()) {
            self.checksum ^= u64::from(byte);
            self.checksum = self.checksum.wrapping_mul(0x100000001b3);
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum RingChange {
    Loose,
    Tight,
    Wear,
}

#[derive(Clone, Copy)]
pub(crate) enum Effect {
    RecoveryDraw(i32),
    CombatHealingDraw(i32),
    AttackRoll { draw: i32, threshold: i32 },
    ShopReentry { queue_matches: bool },
    GlyphCreated { method: super::glyph_flow::Method, tracked: bool },
    GlyphFlow { committed: bool, moved: bool },
    TwitchyDirection { direction: i32, remaining: i32 },
    TwitchyKeys { action: super::twitchy::Move, queue_matches: bool },
    SecretDoorSearch { valid: bool },
    SecretDoorFlow { committed: bool, moved: bool },
    RecoveryFlow { count: i16, committed: bool, moved: bool },
    TerrainFlow { route: super::terrain_flow::Route, committed: bool, moved: bool },
    DarkFlow { method: super::dark_flow::Method, committed: bool, moved: bool },
    MonsterDig { route: super::monster_dig::Route, committed: bool, moved: bool },
    MonsterAim { restored: bool, found: bool, committed: bool, moved: bool },
    MonsterPursuit { count: i16, committed: bool, moved: bool },
    StairPrep { prep: super::stair_prep::Prep, completed: bool, previous: i32, no_rest: i32 },
    FloorItemFlow { purpose: super::floor_items::Purpose, count: i16, committed: bool, moved: bool },
    BuffSelected { buff: super::permanent_buffs::Buff, score: i32, executed_score: i32, simulated: bool },
    MagicStudy { explicit: bool, queue_matches: bool },
    MagicTestPrompt { prompt: super::magic_play::TestPrompt, queue_matches: bool },
    DecurseSelection { method: super::decurse::Method, queue_matches: bool },
    MaintenanceSelection { selection: super::item_maintenance::Selection, queue_matches: bool },
    UsedImmediateItem { scroll: bool },
    RechargeSelection { staff: bool, queue_matches: bool },
    CleanupCommand { action: CleanupAction, queue_matches: bool },
    RemovalTrial { equipment_restored: bool, pack_empty: bool },
    DisposalTrial { path: DisposalPath, restored: bool },
    DisposalCommand { path: DisposalPath, consumed: bool, queued: bool },
    JunkTrial { restored: bool },
    JunkCommand { queue_matches: bool },
    WearTrial { pack_restored: bool, equipment_restored: bool, hole_quantity: u8 },
    WearCommand { remove_ring: bool, queue_matches: bool },
    TradeTrial { trial: TradeTrial, inventory_restored: bool, ware_restored: bool },
    TradeCommand { trial: TradeTrial, queue_matches: bool, goals_cleared: bool },
    FlowTieDraw { bound: u32, draw: i32 },
    FlowCacheReset { grid_flags_cleared: bool, queue_reset: bool, consumed: bool },
    DungeonPhase { phase: DungeonPhase, attempts: usize, succeeded: bool },
    RecallWait { queue_matches: bool },
    LevelTimeout { action: TimeoutAction, draw: Option<i32>, direction: i32 },
    BeginCure(Cure),
    Treatment { treatment: Treatment, succeeded: bool },
    EndCure { succeeded: bool },
    BorrowMana { saved: i32, full: i32 },
    DirectEscapeAttempt { phase: bool, attempt: DirectEscape, succeeded: bool },
    BeginStandardEscape { stage: StandardEscapeStage, allow_fail: i32 },
    StandardEscapeAttempt { attempt: DirectEscape, succeeded: bool },
    EmergencyAttempt { stage: u8, cast: EmergencyCast, succeeded: bool },
    FinishMana { succeeded: bool, value: i32 },
    CautionMove(MoveEffect),
    ResistanceProjection { profile: ResistanceProfile, before: u8, raised: u8, restored: u8, danger: i32 },
    ClearCombatWaiting(bool),
    CombatWait(WaitEffect),
    CombatScores { domain: CombatDomain, scores: OrderedPairs, best: CombatChoice, executed: Option<i32> },
    CautionResponse { response: CautionResponse, attempted: [Option<CautionAction>; 2], succeeded: bool },
    BeginCautionGoal { goal: CautionGoal, active: bool },
    CautionGoal { goal: CautionGoal, effect: GoalEffect },
    StairChoice { rule: StairRule, change: StairChange },
    CautionLifecycle { action: &'static str },
    RecallAnswer(super::recall::Answer),
    ConfiguredPurchase { learning: bool },
    CriticalPotionRoll { draw: i32 },
    BleedingTreatmentRoll { draw: i32 },
    CombatConditionRoll { kind: super::combat_conditions::Roll, draw: i32 },
    WearSelectionRoll { draw: i32 },
    LateCautionRoll { kind: super::late_caution::Roll, draw: i32 },
    FlowTerrainRoll { kind: super::flow_terrain::Roll, draw: i32 },
    FlowContact { contact: super::flow_contact::Contact },
    BestEquipmentStep { movement: super::best_equipment::Movement, queue_matches: bool },
    BestEquipmentSearch { initial: i32, selected: i32, restored: bool },
    TripDecision { action: crate::borg_trip::Action, target: i32, applied: bool },
    LiveTownDisabled,
    LiveTownSettlement { kind: super::live_town::Settlement, confirmed: bool },
    LiveTownStore { action: super::live_town::Dispatch, executed: bool },
    LiveTownDrop { queue_matches: bool },
    LiveTownDestination { shop: i16, ware: i16, item: i16, action: i64 },
    TargetedEscape { x: i32, y: i32, queue_matches: bool },
    WearRecharge { action: super::wear_recharge::Action, queue_matches: bool },
    RingTrial { pack_restored: bool, loose_empty: bool },
    RingSwapTrial { right_restored: bool, hole_empty: bool },
    RingChange { change: RingChange, queue_matches: bool },
    RoomLighting { action: super::room_lighting::Action },
    PanelDetection { detection: super::light_detection::Detection },
    LightItem { command: u8, queue_matches: bool },
    LightBeam { direction: i32, queue_matches: bool },
    ShootScootDraws { draws: OrderedPairs, scary: i32 },
    Landing { distance: i32, scary: i32, draws: OrderedPairs },
    Rest { kind: RestKind, effect: RestEffect },
    Desperate(bool),
    StairFlow { up: bool, note: &'static str, succeeded: bool },
}

impl Effect {
    pub(super) fn write(self, mut out: impl Write) -> io::Result<()> {
        match self {
            Self::RecoveryDraw(draw) => {
                writeln!(out, "{{\"event\":\"recovery_draw\",\"draw\":{draw}}}")
            }
            Self::CombatHealingDraw(draw) => {
                writeln!(out, "{{\"event\":\"combat_healing_draw\",\"draw\":{draw}}}")
            }
            Self::AttackRoll { draw, threshold } => {
                writeln!(out, "{{\"event\":\"attack_roll\",\"draw\":{draw},\"threshold\":{threshold}}}")
            }
            Self::ShopReentry { queue_matches } => {
                writeln!(out, "{{\"event\":\"shop_reentry\",\"queue_matches\":{queue_matches}}}")
            }
            Self::GlyphCreated { method, tracked } => {
                writeln!(out, "{{\"event\":\"glyph_created\",\"method\":\"{method:?}\",\"tracked\":{tracked}}}")
            }
            Self::GlyphFlow { committed, moved } => {
                writeln!(out, "{{\"event\":\"glyph_flow\",\"committed\":{committed},\"moved\":{moved}}}")
            }
            Self::TwitchyDirection { direction, remaining } => {
                writeln!(out, "{{\"event\":\"twitchy_direction\",\"direction\":{direction},\"remaining\":{remaining}}}")
            }
            Self::TwitchyKeys { action, queue_matches } => {
                let (rest, direction, dig_first) = match action {
                    super::twitchy::Move::Rest => (true, 0, false),
                    super::twitchy::Move::Direction { direction, dig_first } => (false, direction, dig_first),
                };
                writeln!(out, "{{\"event\":\"twitchy_keys\",\"rest\":{rest},\"direction\":{direction},\"dig_first\":{dig_first},\"queue_matches\":{queue_matches}}}")
            }
            Self::SecretDoorSearch { valid } => {
                writeln!(out, "{{\"event\":\"secret_door_search\",\"valid\":{valid}}}")
            }
            Self::SecretDoorFlow { committed, moved } => {
                writeln!(out, "{{\"event\":\"secret_door_flow\",\"committed\":{committed},\"moved\":{moved}}}")
            }
            Self::RecoveryFlow { count, committed, moved } => {
                writeln!(out, "{{\"event\":\"recovery_flow\",\"count\":{count},\"committed\":{committed},\"moved\":{moved}}}")
            }
            Self::TerrainFlow { route, committed, moved } => {
                writeln!(out, "{{\"event\":\"terrain_flow\",\"route\":\"{route:?}\",\"committed\":{committed},\"moved\":{moved}}}")
            }
            Self::DarkFlow { method, committed, moved } => {
                writeln!(out, "{{\"event\":\"dark_flow\",\"method\":\"{method:?}\",\"committed\":{committed},\"moved\":{moved}}}")
            }
            Self::MonsterDig { route, committed, moved } => {
                writeln!(out, "{{\"event\":\"monster_dig\",\"route\":\"{route:?}\",\"committed\":{committed},\"moved\":{moved}}}")
            }
            Self::MonsterAim { restored, found, committed, moved } => {
                writeln!(out, "{{\"event\":\"monster_aim\",\"restored\":{restored},\"found\":{found},\"committed\":{committed},\"moved\":{moved}}}")
            }
            Self::MonsterPursuit { count, committed, moved } => {
                writeln!(out, "{{\"event\":\"monster_pursuit\",\"count\":{count},\"committed\":{committed},\"moved\":{moved}}}")
            }
            Self::StairPrep { prep, completed, previous, no_rest } => {
                writeln!(out, "{{\"event\":\"stair_prep\",\"prep\":\"{prep:?}\",\"completed\":{completed},\"previous\":{previous},\"no_rest\":{no_rest}}}")
            }
            Self::FloorItemFlow { purpose, count, committed, moved } => {
                writeln!(out, "{{\"event\":\"floor_item_flow\",\"purpose\":\"{purpose:?}\",\"count\":{count},\"committed\":{committed},\"moved\":{moved}}}")
            }
            Self::BuffSelected { buff, score, executed_score, simulated } => {
                writeln!(out, "{{\"event\":\"buff_selected\",\"buff\":{},\"score\":{score},\"executed_score\":{executed_score},\"simulated\":{simulated}}}", buff as i32)
            }
            Self::MagicStudy { explicit, queue_matches } => {
                writeln!(out, "{{\"event\":\"magic_study\",\"explicit\":{explicit},\"queue_matches\":{queue_matches}}}")
            }
            Self::MagicTestPrompt { prompt, queue_matches } => {
                writeln!(out, "{{\"event\":\"magic_test_prompt\",\"prompt\":\"{prompt:?}\",\"queue_matches\":{queue_matches}}}")
            }
            Self::DecurseSelection { method, queue_matches } => {
                writeln!(out, "{{\"event\":\"decurse_selection\",\"method\":\"{method:?}\",\"queue_matches\":{queue_matches}}}")
            }
            Self::MaintenanceSelection { selection, queue_matches } => {
                writeln!(out, "{{\"event\":\"maintenance_selection\",\"selection\":\"{selection:?}\",\"queue_matches\":{queue_matches}}}")
            }
            Self::UsedImmediateItem { scroll } => {
                writeln!(out, "{{\"event\":\"used_immediate_item\",\"scroll\":{scroll}}}")
            }
            Self::RechargeSelection { staff, queue_matches } => {
                writeln!(out, "{{\"event\":\"recharge_selection\",\"staff\":{staff},\"queue_matches\":{queue_matches}}}")
            }
            Self::CleanupCommand { action, queue_matches } => {
                writeln!(out, "{{\"event\":\"cleanup_command\",\"action\":\"{action:?}\",\"queue_matches\":{queue_matches}}}")
            }
            Self::RemovalTrial { equipment_restored, pack_empty } => {
                writeln!(out, "{{\"event\":\"removal_trial\",\"equipment_restored\":{equipment_restored},\"pack_empty\":{pack_empty}}}")
            }
            Self::DisposalTrial { path, restored } => {
                writeln!(out, "{{\"event\":\"disposal_trial\",\"path\":\"{path:?}\",\"restored\":{restored}}}")
            }
            Self::DisposalCommand { path, consumed, queued } => {
                writeln!(out, "{{\"event\":\"disposal_command\",\"path\":\"{path:?}\",\"consumed\":{consumed},\"queued\":{queued}}}")
            }
            Self::JunkTrial { restored } => {
                writeln!(out, "{{\"event\":\"junk_trial\",\"restored\":{restored}}}")
            }
            Self::JunkCommand { queue_matches } => {
                writeln!(out, "{{\"event\":\"junk_command\",\"queue_matches\":{queue_matches}}}")
            }
            Self::WearTrial { pack_restored, equipment_restored, hole_quantity } => {
                writeln!(out, "{{\"event\":\"wear_trial\",\"pack_restored\":{pack_restored},\"equipment_restored\":{equipment_restored},\"hole_quantity\":{hole_quantity}}}")
            }
            Self::WearCommand { remove_ring, queue_matches } => {
                writeln!(out, "{{\"event\":\"wear_command\",\"remove_ring\":{remove_ring},\"queue_matches\":{queue_matches}}}")
            }
            Self::TradeTrial { trial, inventory_restored, ware_restored } => {
                writeln!(out, "{{\"event\":\"trade_trial\",\"trial\":\"{trial:?}\",\"inventory_restored\":{inventory_restored},\"ware_restored\":{ware_restored}}}")
            }
            Self::TradeCommand { trial, queue_matches, goals_cleared } => {
                writeln!(out, "{{\"event\":\"trade_command\",\"trial\":\"{trial:?}\",\"queue_matches\":{queue_matches},\"goals_cleared\":{goals_cleared}}}")
            }
            Self::FlowTieDraw { bound, draw } => {
                writeln!(out, "{{\"event\":\"flow_tie_draw\",\"bound\":{bound},\"draw\":{draw}}}")
            }
            Self::FlowCacheReset { grid_flags_cleared, queue_reset, consumed } => {
                writeln!(out, "{{\"event\":\"flow_cache_reset\",\"grid_flags_cleared\":{grid_flags_cleared},\"queue_reset\":{queue_reset},\"consumed\":{consumed}}}")
            }
            Self::DungeonPhase { phase, attempts, succeeded } => {
                writeln!(out, "{{\"event\":\"dungeon_phase\",\"phase\":\"{phase:?}\",\"attempts\":{attempts},\"succeeded\":{succeeded}}}")
            }
            Self::RecallWait { queue_matches } => {
                writeln!(out, "{{\"event\":\"recall_wait\",\"queue_matches\":{queue_matches}}}")
            }
            Self::LevelTimeout { action, draw, direction } => {
                let draw = draw.map_or_else(|| "null".into(), |roll| roll.to_string());
                writeln!(out, "{{\"event\":\"level_timeout\",\"action\":{action},\"draw\":{draw},\"direction\":{direction}}}")
            }
            Self::BeginCure(Cure::First(cure)) => {
                writeln!(out, "{{\"event\":\"begin_cure\",\"pass\":\"first\",\"cure\":\"{cure:?}\"}}")
            }
            Self::BeginCure(Cure::Later(cure)) => {
                writeln!(out, "{{\"event\":\"begin_cure\",\"pass\":\"later\",\"cure\":\"{cure:?}\"}}")
            }
            Self::BeginCure(Cure::Combat(cure)) => {
                writeln!(out, "{{\"event\":\"begin_cure\",\"pass\":\"combat\",\"cure\":\"{cure:?}\"}}")
            }
            Self::Treatment { treatment, succeeded } => {
                writeln!(
                    out,
                    "{{\"event\":\"treatment\",\"treatment\":\"{treatment:?}\",\"succeeded\":{succeeded}}}"
                )
            }
            Self::EndCure { succeeded } => {
                writeln!(out, "{{\"event\":\"end_cure\",\"succeeded\":{succeeded}}}")
            }
            Self::BorrowMana { saved, full } => {
                writeln!(out, "{{\"event\":\"borrow_mana\",\"saved\":{saved},\"full\":{full}}}")
            }
            Self::DirectEscapeAttempt { phase, attempt, succeeded } => {
                writeln!(
                    out,
                    "{{\"event\":\"direct_escape_attempt\",\"phase\":{phase},\"attempt\":\"{attempt:?}\",\"succeeded\":{succeeded}}}"
                )
            }
            Self::BeginStandardEscape { stage, allow_fail } => {
                writeln!(out, "{{\"event\":\"begin_standard_escape\",\"stage\":\"{stage:?}\",\"allow_fail\":{allow_fail}}}")
            }
            Self::StandardEscapeAttempt { attempt, succeeded } => {
                writeln!(out, "{{\"event\":\"standard_escape_attempt\",\"attempt\":\"{attempt:?}\",\"succeeded\":{succeeded}}}")
            }
            Self::EmergencyAttempt { stage, cast, succeeded } => {
                writeln!(
                    out,
                    "{{\"event\":\"emergency_attempt\",\"stage\":{stage},\"cast\":\"{cast:?}\",\"succeeded\":{succeeded}}}"
                )
            }
            Self::FinishMana { succeeded, value } => {
                writeln!(out, "{{\"event\":\"finish_mana\",\"succeeded\":{succeeded},\"value\":{value}}}")
            }
            Self::BeginCautionGoal { goal, active } => {
                writeln!(out, "{{\"event\":\"begin_caution_goal\",\"goal\":\"{goal:?}\",\"active\":{active}}}")
            }
            Self::CautionGoal { goal, effect } => {
                writeln!(out, "{{\"event\":\"caution_goal\",\"goal\":\"{goal:?}\",\"effect\":\"{effect:?}\"}}")
            }
            Self::CautionResponse { response, attempted, succeeded } => {
                let names = attempted.map(|action| match action {
                    Some(CautionAction::Heal) => "\"Heal\"",
                    Some(CautionAction::Defend) => "\"Defend\"",
                    None => "null",
                });
                writeln!(out, "{{\"event\":\"caution_response\",\"response\":\"{response:?}\",\"attempted\":[{},{}],\"succeeded\":{succeeded}}}", names[0], names[1])
            }
            Self::ResistanceProjection { profile, before, raised, restored, danger } => {
                writeln!(out, "{{\"event\":\"resistance_projection\",\"profile\":\"{profile:?}\",\"before\":{before},\"raised\":{raised},\"restored\":{restored},\"danger\":{danger}}}")
            }
            Self::ClearCombatWaiting(waiting) => {
                writeln!(out, "{{\"event\":\"clear_combat_waiting\",\"waiting\":{waiting}}}")
            }
            Self::CombatWait(effect) => {
                writeln!(out, "{{\"event\":\"combat_wait\",\"effect\":\"{effect:?}\"}}")
            }
            Self::CombatScores { domain, scores, best, executed } => {
                let executed = executed.map_or_else(|| "null".into(), |score| score.to_string());
                writeln!(out, "{{\"event\":\"combat_scores\",\"domain\":\"{domain:?}\",\"candidates\":{},\"checksum\":\"{:016x}\",\"best\":{best},\"executed\":{executed}}}",
                         scores.pairs, scores.checksum)
            }
            Self::CautionMove(effect) => {
                let (label, step) = match effect {
                    MoveEffect::SetGoal(step) => ("set_goal", Some(step)),
                    MoveEffect::Note => ("note", None),
                    MoveEffect::QueueStep(step) => ("queue_step", Some(step)),
                    MoveEffect::ClearFlow => ("clear_flow", None),
                };
                if let Some(step) = step {
                    writeln!(
                        out,
                        "{{\"event\":\"caution_move\",\"effect\":\"{label}\",\"step\":\"{step:?}\"}}"
                    )
                } else {
                    writeln!(out, "{{\"event\":\"caution_move\",\"effect\":\"{label}\"}}")
                }
            }
            Self::StairChoice { rule, change } => {
                writeln!(out, "{{\"event\":\"stair_choice\",\"rule\":\"{rule:?}\",\"change\":{change}}}")
            }
            Self::CautionLifecycle { action } => {
                writeln!(out, "{{\"event\":\"caution_lifecycle\",\"action\":\"{action}\"}}")
            }
            Self::BleedingTreatmentRoll { draw } => {
                writeln!(out, r#"{{"event":"bleeding_treatment_roll","draw":{draw}}}"#)
            }
            Self::CombatConditionRoll { kind, draw } => {
                writeln!(out, r#"{{"event":"combat_condition_roll","kind":"{kind:?}","draw":{draw}}}"#)
            }
            Self::CriticalPotionRoll { draw } => {
                writeln!(out, r#"{{"event":"critical_potion_roll","draw":{draw}}}"#)
            }
            Self::ConfiguredPurchase { learning } => {
                writeln!(out, r#"{{"event":"configured_purchase","learning":{learning}}}"#)
            }
            Self::RecallAnswer(answer) => {
                writeln!(out, r#"{{"event":"recall_answer","answer":"{answer:?}"}}"#)
            }
            Self::WearSelectionRoll { draw } => {
                writeln!(out, r#"{{"event":"wear_selection_roll","draw":{draw}}}"#)
            }
            Self::LateCautionRoll { kind, draw } => {
                writeln!(out, r#"{{"event":"late_caution_roll","kind":"{kind:?}","draw":{draw}}}"#)
            }
            Self::FlowTerrainRoll { kind, draw } => {
                writeln!(out, "{{\"event\":\"flow_terrain_roll\",\"kind\":\"{kind:?}\",\"draw\":{draw}}}")
            }
            Self::FlowContact { contact } => {
                writeln!(out, "{{\"event\":\"flow_contact\",\"contact\":\"{contact:?}\"}}")
            }
            Self::BestEquipmentStep { movement, queue_matches } => {
                writeln!(out, "{{\"event\":\"best_equipment_step\",\"movement\":\"{movement:?}\",\"queue_matches\":{queue_matches}}}")
            }
            Self::BestEquipmentSearch { initial, selected, restored } => {
                writeln!(out, "{{\"event\":\"best_equipment_search\",\"initial\":{initial},\"selected\":{selected},\"restored\":{restored}}}")
            }
            Self::TripDecision { action, target, applied } => {
                let action = action.name();
                writeln!(out, "{{\"event\":\"trip_decision\",\"action\":\"{action}\",\"target\":{target},\"applied\":{applied}}}")
            }
            Self::LiveTownDisabled => {
                writeln!(out, "{{\"event\":\"live_town_disabled\"}}")
            }
            Self::LiveTownSettlement { kind, confirmed } => {
                let kind = kind.as_str();
                writeln!(out, "{{\"event\":\"live_town_settlement\",\"kind\":\"{kind}\",\"confirmed\":{confirmed}}}")
            }
            Self::LiveTownStore { action, executed } => {
                writeln!(out, "{{\"event\":\"live_town_store\",\"action\":\"{action:?}\",\"executed\":{executed}}}")
            }
            Self::LiveTownDrop { queue_matches } => {
                writeln!(out, "{{\"event\":\"live_town_drop\",\"queue_matches\":{queue_matches}}}")
            }
            Self::LiveTownDestination { shop, ware, item, action } => {
                writeln!(out, "{{\"event\":\"live_town_destination\",\"shop\":{shop},\"ware\":{ware},\"item\":{item},\"action\":{action}}}")
            }
            Self::TargetedEscape { x, y, queue_matches } => {
                writeln!(out, "{{\"event\":\"targeted_escape\",\"x\":{x},\"y\":{y},\"queue_matches\":{queue_matches}}}")
            }
            Self::WearRecharge { action, queue_matches } => {
                writeln!(out, "{{\"event\":\"wear_recharge\",\"action\":\"{action:?}\",\"queue_matches\":{queue_matches}}}")
            }
            Self::RingTrial { pack_restored, loose_empty } => {
                writeln!(out, "{{\"event\":\"ring_trial\",\"pack_restored\":{pack_restored},\"loose_empty\":{loose_empty}}}")
            }
            Self::RingSwapTrial { right_restored, hole_empty } => {
                writeln!(out, "{{\"event\":\"ring_swap_trial\",\"right_restored\":{right_restored},\"hole_empty\":{hole_empty}}}")
            }
            Self::RingChange { change, queue_matches } => {
                writeln!(out, "{{\"event\":\"ring_change\",\"change\":\"{change:?}\",\"queue_matches\":{queue_matches}}}")
            }
            Self::RoomLighting { action } => {
                writeln!(out, "{{\"event\":\"room_lighting\",\"action\":\"{action:?}\"}}")
            }
            Self::PanelDetection { detection } => {
                writeln!(out, "{{\"event\":\"panel_detection\",\"detection\":\"{detection:?}\"}}")
            }
            Self::LightItem { command, queue_matches } => {
                writeln!(out, "{{\"event\":\"light_item\",\"command\":{command},\"queue_matches\":{queue_matches}}}")
            }
            Self::LightBeam { direction, queue_matches } => {
                writeln!(out, "{{\"event\":\"light_beam\",\"direction\":{direction},\"queue_matches\":{queue_matches}}}")
            }
            Self::ShootScootDraws { draws, scary } => {
                writeln!(
                    out,
                    "{{\"event\":\"shoot_scoot_draws\",\"scary\":{scary},\"pairs\":{},\"checksum\":\"{:016x}\"}}",
                    draws.pairs, draws.checksum
                )
            }
            Self::Landing { distance, scary, draws } => {
                writeln!(
                    out,
                    "{{\"event\":\"landing_draws\",\"distance\":{distance},\"scary\":{scary},\"pairs\":{},\"checksum\":\"{:016x}\"}}",
                    draws.pairs, draws.checksum
                )
            }
            Self::Rest { kind, effect } => {
                let (label, command) = match effect {
                    RestEffect::NoteHealing | RestEffect::NoteMana | RestEffect::NoteRodRecharge => ("note", None),
                    RestEffect::RestUntil(command) => ("keys", Some(command)),
                    RestEffect::Rest100Turns => ("keys_100", None),
                    RestEffect::ResetBounceTimer => ("reset_bounce", None),
                    RestEffect::ResetInvisibilityTimer => ("reset_invisibility", None),
                    RestEffect::LeaveShop => ("leave_shop", None),
                };
                let kind = match kind {
                    RestKind::Healing => "healing",
                    RestKind::Mana => "mana",
                    RestKind::RechargeRod => "rod",
                };
                if let Some(command) = command {
                    writeln!(
                        out,
                        "{{\"event\":\"rest\",\"kind\":\"{kind}\",\"effect\":\"{label}\",\"command\":{command}}}"
                    )
                } else {
                    writeln!(
                        out,
                        "{{\"event\":\"rest\",\"kind\":\"{kind}\",\"effect\":\"{label}\"}}"
                    )
                }
            }
            Self::Desperate(active) => {
                writeln!(out, "{{\"event\":\"desperate\",\"active\":{active}}}")
            }
            Self::StairFlow { up, note, succeeded } => {
                writeln!(
                    out,
                    "{{\"event\":\"stair_flow\",\"up\":{up},\"note\":{note:?},\"succeeded\":{succeeded}}}"
                )
            }
        }
    }
}

pub(crate) fn observe_combat_scores(
    domain: CombatDomain,
    scores: Option<OrderedPairs>,
    best: CombatChoice,
    executed: Option<i32>,
) {
    if let Some(scores) = scores {
        super::observe(Effect::CombatScores { domain, scores, best, executed });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_r_landing_digest_keeps_pair_and_coordinate_order() {
        let mut draws = OrderedPairs::new();
        draws.record(-2, 4);
        draws.record(25, 30);

        let mut reversed_pairs = OrderedPairs::new();
        reversed_pairs.record(25, 30);
        reversed_pairs.record(-2, 4);

        let mut reversed_coordinates = OrderedPairs::new();
        reversed_coordinates.record(4, -2);
        reversed_coordinates.record(30, 25);

        assert_eq!(draws.pairs, 2);
        assert_ne!(draws.checksum, reversed_pairs.checksum);
        assert_ne!(draws.checksum, reversed_coordinates.checksum);
    }
}
