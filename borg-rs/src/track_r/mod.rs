//! The Track R boundary owns dispatch and observation. Assessment has only
//! typed inputs and cannot read the engine, draw RNG, or enqueue keys.

use std::fmt::Display;
use std::fs::OpenOptions;
use std::io::{self, BufWriter, Write};
use std::path::Path;
use std::sync::{Mutex, OnceLock};

pub(crate) mod observations;
pub(crate) mod execution;
pub(crate) mod assessment;
pub(crate) mod caution;
pub(crate) mod combat;
pub(crate) mod physical_defence;
pub(crate) mod reactive_speed;
pub(crate) mod defensive_wards;
pub(crate) mod threat_reach;
pub(crate) mod resistance_defence;
pub(crate) mod spell_attack;
pub(crate) mod device_attack;
pub(crate) mod bolt_targets;
pub(crate) mod projectile_path;
pub(crate) mod projectile_control;
pub(crate) mod special_melee;
pub(crate) mod teleport_other;
pub(crate) mod emergency_defence;
pub(crate) mod banishment;
pub(crate) mod morgoth_defence;
pub(crate) mod reactive_detection;
pub(crate) mod defensive_position;
pub(crate) mod defensive_terrain;
pub(crate) mod throwing;
pub(crate) mod attack_targets;
pub(crate) mod attack_profiles;
pub(crate) mod historical_town;
pub(crate) mod town_ware;
pub(crate) mod unseen_fear;
pub(crate) mod fear_spread;
pub(crate) mod departure;
pub(crate) mod dungeon;
pub(crate) mod dungeon_checks;
pub(crate) mod effects;
pub(crate) mod equipment;
pub(crate) mod escape;
pub(crate) mod escape_spacing;
pub(crate) mod level_escape;
pub(crate) mod escape_landing;
pub(crate) mod escape_tiers;
pub(crate) mod fallback;
pub(crate) mod item;
pub(crate) mod light;
pub(crate) mod minimum;
pub(crate) mod navigation;
pub(crate) mod equipment_details;
pub(crate) mod home_power;
pub(crate) mod inventory_power;
pub(crate) mod inventory_valuation;
pub(crate) mod power;
pub(crate) mod prepared;
pub(crate) mod recall;
pub(crate) mod recovery;
pub(crate) mod combat_conditions;
pub(crate) mod combat_injury;
pub(crate) mod healing_ladder;
pub(crate) mod questor_healing;
pub(crate) mod cleanup;
pub(crate) mod use_items;
pub(crate) mod consumable_attempts;
pub(crate) mod item_maintenance;
pub(crate) mod magic_play;
pub(crate) mod floor_items;
pub(crate) mod dark_flow;
pub(crate) mod terrain_flow;
pub(crate) mod recovery_flow;
pub(crate) mod rest_safety;
pub(crate) mod twitchy;
pub(crate) mod glyph_flow;
pub(crate) mod light_detection;
pub(crate) mod light_equipment;
pub(crate) mod room_lighting;
pub(crate) mod rings;
pub(crate) mod wear_recharge;
pub(crate) mod wear_selection;
pub(crate) mod targeted_escape;
pub(crate) mod live_town;
pub(crate) mod trip_policy;
pub(crate) mod best_equipment;
pub(crate) mod flow_contact;
pub(crate) mod flow_terrain;
pub(crate) mod caution_lifecycle;
pub(crate) mod caution_travel;
pub(crate) mod late_caution;
pub(crate) mod local_navigation;
pub(crate) mod shoot_scoot;
pub(crate) mod secret_door_flow;
pub(crate) mod monster_pursuit;
pub(crate) mod monster_dig;
pub(crate) mod monster_aim;
pub(crate) mod stair_prep;
pub(crate) mod permanent_buffs;
pub(crate) mod decurse;
pub(crate) mod disposal;
pub(crate) mod junk;
pub(crate) mod sell_count;
pub(crate) mod shop_route;
pub(crate) mod startup;
pub(crate) mod swap_power;
pub(crate) mod town;
pub(crate) mod town_solve;
pub(crate) mod town_budget;
pub(crate) mod town_utility;
pub(crate) mod town_capability;
pub(crate) mod town_supply;
pub(crate) mod buying_strategy;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Off,
    Check,
    Switch,
    Full,
    UnobservedFull,
}

impl Mode {
    fn selected() -> Self {
        static MODE: OnceLock<Mode> = OnceLock::new();
        *MODE.get_or_init(|| match std::env::var_os("BORG_SHADOW").as_deref() {
            None => Self::UnobservedFull,
            Some(mode) if mode == "off" => Self::Off,
            Some(mode) if mode == "check" => Self::Check,
            Some(mode) if mode == "switch" => Self::Switch,
            Some(mode) if mode == "full" => Self::Full,
            Some(mode) => {
                eprintln!("borg: invalid BORG_SHADOW {mode:?}; expected off, check, switch, or full");
                std::process::exit(2);
            }
        })
    }

    fn label(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Check => "check",
            Self::Switch => "switch",
            Self::Full | Self::UnobservedFull => "full",
        }
    }

    fn uses_typed_policy_only(self) -> bool {
        matches!(self, Self::Full | Self::UnobservedFull)
    }

    fn observes(self) -> bool {
        matches!(self, Self::Check | Self::Switch | Self::Full)
    }
}

#[derive(Clone, Copy)]
enum Entry {
    WallLike,
    MonsterDanger,
    GridDanger,
    ProtectionFromEvil,
    SleepDanger,
    CrushDanger,
    SleepingAdjustment,
    ConditionAdjustment,
    FearWeight,
    RegionalFearLimit,
    PlayerCadence,
    MonsterMoves,
    ThreatReach,
    ThreatReachAdjustment,
    RecoveryRisk,
    RecoveryRoll,
    HealingRest,
    ManaRest,
    EscapeCastingRisk,
    TargetedEscapeCheck,
    EscapeThreshold,
    LandingRisk,
    EscapeSpacingCheck,
    LevelEscapeCheck,
    LevelEscapeMethods,
    EscapeLandingCheck,
    EscapeTier,
    EscapeStairProximity,
    DesperateStairs,
    RetreatStep,
    CautionMove,
    EmergencyEscape,
    RestNeed,
    CheapRecovery,
    RecoveryCureGate,
    RecoveryRestGate,
    LaterRecovery,
    RodRest,
    ReducedBlow,
    BlowHitChance,
    ElementalBlow,
    StatusBlow,
    LossBlow,
    BlowArmor,
    ImpactBlow,
    ElementalSpell,
    SummonThreat,
    SpellEffectThreat,
    SpellMean,
    SpellScore,
    UtilitySpell,
    BreathThreat,
    SpecialSpellThreat,
    StairRule,
    BackAwayDanger,
    BackAwayTie,
    CriticalEscape,
    StandardEscape,
    RetreatRoute,
    ThreatSpeed,
    CombatHealing,
    HealingBand,
    HealingGuard,
    TownWareNeeds,
    TownWareReduction,
    TownAdmission,
    CombatConditionCheck,
    CombatInjuryCheck,
    CombatInjuryRecipe,
    HealingMethods,
    QuestorStatDrains,
    QuestorHealingCheck,
    QuestorHealingOrder,
    CombatHealingRoll,
    CombatCure,
    ThreatPressure,
    RecallCheck,
    RecallDepth,
    RecallOrder,
    LateCautionCheck,
    LateCureOrder,
    CautionLifecycleCheck,
    CautionTravelCheck,
    CautionFoodOrder,
    CautionBailoutOrder,
    CautionGoal,
    CautionResponse,
    AttackSelection,
    DefenceSelection,
    PhysicalDefenceCheck,
    ReactiveBlessing,
    ReactiveSpeedProjection,
    ReactiveSpeedUse,
    DefensiveWardCheck,
    DefensiveWardScore,
    ResistanceDefenceSources,
    ResistanceDefenceProjection,
    SpellAttackCheck,
    SpellAttackProfile,
    SpellAttackFailure,
    SpellAttackEstimate,
    AreaSpellCost,
    SpecialMeleeCheck,
    SpecialMeleeBlows,
    TeleportOtherCheck,
    TeleportOtherFailure,
    TeleportOtherSources,
    EmergencyDefenceCheck,
    EmergencyDefenceProjection,
    BanishmentCheck,
    MassBanishmentProjection,
    BanishmentSymbolRank,
    EvilBanishmentProjection,
    MorgothDefenceCheck,
    MorgothTeleportScore,
    MorgothBanishmentWeight,
    ReactiveDetectionCheck,
    ReactiveDetectionSources,
    ReactiveDetectionDuration,
    DefensivePositionCheck,
    DefensivePanelDirection,
    ThrowingCheck,
    ThrowingScore,
    DefensiveTerrainCheck,
    DefensiveDoorPenalty,
    AttackTargetCheck,
    MissileAffinity,
    UnseenSpellFear,
    FearGridSpread,
    FearRegionSpread,
    DeviceAttackCheck,
    DeviceAttackScore,
    BreathChoice,
    PhysicalBuffResult,
    PhysicalBerserkOrder,
    MeleeScore,
    MeleeTarget,
    MeleeDamage,
    MeleeHit,
    MeleePriority,
    ProjectileDamage,
    ProjectilePriority,
    BoltTargetCheck,
    BoltTargetScore,
    ProjectileUnmapped,
    ProjectileMiss,
    ProjectileStoppedScore,
    ProjectileCollateral,
    ProjectileControlCheck,
    ProjectileControlReduction,
    RangedTarget,
    AmmoChoice,
    SpellCost,
    DefenceFailure,
    DefenceImprovement,
    DefenceWindow,
    ResistanceProjection,
    AttackWait,
    AttackWaitEffects,
    AttackRoll,
    DeviceFailure,
    DeviceReadiness,
    ActivationMatch,
    PackSlot,
    RingCheck,
    RingSwap,
    RingScore,
    WearRechargeCandidate,
    WearRechargeAction,
    BestEquipmentNext,
    BestEquipmentMove,
    BestEquipmentSlot,
    BestEquipmentCheck,
    WearPreference,
    WearSelectionCheck,
    BackupSwap,
    TradeQuantity,
    StorePrice,
    TradePreference,
    BuyingStrategy,
    BuyingStrategyCheck,
    TradeKeys,
    FlowTerrainCheck,
    FlowDiggingThreshold,
    FlowMeltSources,
    FlowContactCheck,
    FlowRisk,
    FlowBudget,
    FlowTie,
    FlowCell,
    StairEligibility,
    UpStairSearch,
    DungeonPlan,
    StairLeash,
    RecallWait,
    DirectGrid,
    LevelStay,
    LevelTimeout,
    ShopRotationHold,
    LevelExitStart,
    DepartureHeading,
    DepartureReturn,
    DepartureTravel,
    TownDeparture,
    DungeonStartup,
    EmergencyLight,
    StairScumming,
    BraveryFallback,
    Restock,
    Preparation,
    MinimumEarly,
    MinimumLate,
    WeaponPower,
    LauncherPower,
    MobilityPower,
    AttributePower,
    EquipmentFlags,
    ActivationPower,
    EquipmentProtection,
    InventorySupplies,
    InventoryStats,
    InventoryUtility,
    DiggerPower,
    BookPower,
    PackEncumbrance,
    FormulaAdjustments,
    HomeEquipment,
    HomeInventory,
    Bounce,
    Breeders,
    DungeonGuard,
    MoneyRest,
    MoneyMovement,
    ExcavationPlan,
    SwapValue,
    SwapPreference,
    SwapCheck,
    SwapEnchant,
    TripCheck,
    TripDecision,
    TripNewOpportunity,
    TripLearning,
    TripLearningGate,
    TripHeading,
    LiveTownCheck,
    LiveTownVisit,
    LiveTownTransaction,
    LiveTownDispatch,
    LiveTownDestination,
    ShopUrgency,
    ShopGuard,
    ShopPlan,
    SellGreed,
    SellCountCheck,
    JunkGuard,
    JunkValue,
    JunkPreference,
    DisposalCheck,
    DisposalValue,
    DisposalRank,
    CleanupCheck,
    UseCheck,
    ConsumableCheck,
    UseOrder,
    UsePlan,
    MaintenanceCheck,
    IdentifyScore,
    MaintenancePlan,
    MagicPlayCheck,
    MagicTestPrompt,
    BuffOrder,
    MonsterPursuitCheck,
    DetectionEligibility,
    DetectionOrder,
    DetectionNeeded,
    DetectionSources,
    RoomLightCheck,
    RoomLightScan,
    RoomLightSources,
    LightUpkeep,
    BeamRays,
    BeamBounds,
    BeamAllowed,
    BeamSources,
    LocalDirection,
    ShootScootCheck,
    LocalShopEntry,
    GlyphFlowCheck,
    GlyphCenter,
    GlyphRim,
    GlyphMethods,
    TwitchyMethods,
    TwitchyDraw,
    TwitchyCell,
    TwitchyMove,
    RestSafetyCheck,
    SecretDoorCheck,
    SecretDoorEvidence,
    SecretDoorValue,
    SecretDoorCount,
    RecoveryFlowCheck,
    RecoveryFlowShapes,
    RecoveryFlowRadius,
    TerrainFlowCheck,
    TerrainFlowRock,
    TerrainFlowPlan,
    DarkTarget,
    DarkCheck,
    DarkClumsy,
    DarkMethods,
    DarkExtent,
    MonsterDigCheck,
    MonsterDigSources,
    MonsterDigPlacements,
    MonsterDigRank,
    MonsterDigRange,
    MonsterAimCheck,
    MonsterAimSources,
    MonsterAimOffsets,
    MonsterPursuitStair,
    MonsterPursuitHallCheck,
    MonsterPursuitHallStep,
    StairPrepOrder,
    StairPrepCheck,
    StairPrepFailure,
    StairPrepSpells,
    StairPrepRest,
    FloorItemCheck,
    FloorItemStair,
    FloorItemCapacity,
    FloorItemFlow,
    ExplorationLeash,
    RouteLeash,
    ResistanceActivationOrder,
    BuffGate,
    BuffFailure,
    BuffPreference,
    BuffResult,
    DecurseEligibility,
    DecurseMethods,
    DecurseTarget,
    QuiverCapacity,
    RemovalPreference,
}

const ENTRIES: &[Entry] = &[
    Entry::WallLike,
    Entry::MonsterDanger,
    Entry::GridDanger,
    Entry::ProtectionFromEvil,
    Entry::SleepDanger,
    Entry::CrushDanger,
    Entry::SleepingAdjustment,
    Entry::ConditionAdjustment,
    Entry::FearWeight,
    Entry::RegionalFearLimit,
    Entry::PlayerCadence,
    Entry::MonsterMoves,
    Entry::ThreatReach,
    Entry::ThreatReachAdjustment,
    Entry::RecoveryRisk,
    Entry::RecoveryRoll,
    Entry::HealingRest,
    Entry::ManaRest,
    Entry::EscapeCastingRisk,
    Entry::TargetedEscapeCheck,
    Entry::EscapeThreshold,
    Entry::LandingRisk,
    Entry::EscapeSpacingCheck,
    Entry::LevelEscapeCheck,
    Entry::LevelEscapeMethods,
    Entry::EscapeLandingCheck,
    Entry::EscapeTier,
    Entry::EscapeStairProximity,
    Entry::DesperateStairs,
    Entry::RetreatStep,
    Entry::CautionMove,
    Entry::EmergencyEscape,
    Entry::RestNeed,
    Entry::CheapRecovery,
    Entry::RecoveryCureGate,
    Entry::RecoveryRestGate,
    Entry::LaterRecovery,
    Entry::RodRest,
    Entry::ReducedBlow,
    Entry::BlowHitChance,
    Entry::ElementalBlow,
    Entry::StatusBlow,
    Entry::LossBlow,
    Entry::BlowArmor,
    Entry::ImpactBlow,
    Entry::ElementalSpell,
    Entry::SummonThreat,
    Entry::SpellEffectThreat,
    Entry::SpellMean,
    Entry::SpellScore,
    Entry::UtilitySpell,
    Entry::BreathThreat,
    Entry::SpecialSpellThreat,
    Entry::StairRule,
    Entry::BackAwayDanger,
    Entry::BackAwayTie,
    Entry::CriticalEscape,
    Entry::StandardEscape,
    Entry::RetreatRoute,
    Entry::ThreatSpeed,
    Entry::CombatHealing,
    Entry::HealingBand,
    Entry::HealingGuard,
    Entry::TownWareNeeds,
    Entry::TownWareReduction,
    Entry::TownAdmission,
    Entry::CombatConditionCheck,
    Entry::CombatInjuryCheck,
    Entry::CombatInjuryRecipe,
    Entry::HealingMethods,
    Entry::QuestorStatDrains,
    Entry::QuestorHealingCheck,
    Entry::QuestorHealingOrder,
    Entry::CombatHealingRoll,
    Entry::CombatCure,
    Entry::ThreatPressure,
    Entry::RecallCheck,
    Entry::RecallDepth,
    Entry::RecallOrder,
    Entry::LateCautionCheck,
    Entry::LateCureOrder,
    Entry::CautionLifecycleCheck,
    Entry::CautionTravelCheck,
    Entry::CautionFoodOrder,
    Entry::CautionBailoutOrder,
    Entry::CautionGoal,
    Entry::CautionResponse,
    Entry::AttackSelection,
    Entry::DefenceSelection,
    Entry::PhysicalDefenceCheck,
    Entry::ReactiveBlessing,
    Entry::ReactiveSpeedProjection,
    Entry::ReactiveSpeedUse,
    Entry::DefensiveWardCheck,
    Entry::DefensiveWardScore,
    Entry::ResistanceDefenceSources,
    Entry::ResistanceDefenceProjection,
    Entry::SpellAttackCheck,
    Entry::SpellAttackProfile,
    Entry::SpellAttackFailure,
    Entry::SpellAttackEstimate,
    Entry::AreaSpellCost,
    Entry::SpecialMeleeCheck,
    Entry::SpecialMeleeBlows,
    Entry::TeleportOtherCheck,
    Entry::TeleportOtherFailure,
    Entry::TeleportOtherSources,
    Entry::EmergencyDefenceCheck,
    Entry::EmergencyDefenceProjection,
    Entry::BanishmentCheck,
    Entry::MassBanishmentProjection,
    Entry::BanishmentSymbolRank,
    Entry::EvilBanishmentProjection,
    Entry::MorgothDefenceCheck,
    Entry::MorgothTeleportScore,
    Entry::MorgothBanishmentWeight,
    Entry::ReactiveDetectionCheck,
    Entry::ReactiveDetectionSources,
    Entry::ReactiveDetectionDuration,
    Entry::DefensivePositionCheck,
    Entry::DefensivePanelDirection,
    Entry::ThrowingCheck,
    Entry::ThrowingScore,
    Entry::DefensiveTerrainCheck,
    Entry::DefensiveDoorPenalty,
    Entry::AttackTargetCheck,
    Entry::MissileAffinity,
    Entry::UnseenSpellFear,
    Entry::FearGridSpread,
    Entry::FearRegionSpread,
    Entry::DeviceAttackCheck,
    Entry::DeviceAttackScore,
    Entry::BreathChoice,
    Entry::PhysicalBuffResult,
    Entry::PhysicalBerserkOrder,
    Entry::MeleeScore,
    Entry::MeleeTarget,
    Entry::MeleeDamage,
    Entry::MeleeHit,
    Entry::MeleePriority,
    Entry::ProjectileDamage,
    Entry::ProjectilePriority,
    Entry::BoltTargetCheck,
    Entry::BoltTargetScore,
    Entry::ProjectileUnmapped,
    Entry::ProjectileMiss,
    Entry::ProjectileStoppedScore,
    Entry::ProjectileCollateral,
    Entry::ProjectileControlCheck,
    Entry::ProjectileControlReduction,
    Entry::RangedTarget,
    Entry::AmmoChoice,
    Entry::SpellCost,
    Entry::DefenceFailure,
    Entry::DefenceImprovement,
    Entry::DefenceWindow,
    Entry::ResistanceProjection,
    Entry::AttackWait,
    Entry::AttackWaitEffects,
    Entry::AttackRoll,
    Entry::DeviceFailure,
    Entry::DeviceReadiness,
    Entry::ActivationMatch,
    Entry::PackSlot,
    Entry::RingCheck,
    Entry::RingSwap,
    Entry::RingScore,
    Entry::WearRechargeCandidate,
    Entry::WearRechargeAction,
    Entry::BestEquipmentNext,
    Entry::BestEquipmentMove,
    Entry::BestEquipmentSlot,
    Entry::BestEquipmentCheck,
    Entry::WearPreference,
    Entry::WearSelectionCheck,
    Entry::BackupSwap,
    Entry::TradeQuantity,
    Entry::StorePrice,
    Entry::TradePreference,
    Entry::BuyingStrategy,
    Entry::BuyingStrategyCheck,
    Entry::TradeKeys,
    Entry::FlowTerrainCheck,
    Entry::FlowDiggingThreshold,
    Entry::FlowMeltSources,
    Entry::FlowContactCheck,
    Entry::FlowRisk,
    Entry::FlowBudget,
    Entry::FlowTie,
    Entry::FlowCell,
    Entry::StairEligibility,
    Entry::UpStairSearch,
    Entry::DungeonPlan,
    Entry::StairLeash,
    Entry::RecallWait,
    Entry::DirectGrid,
    Entry::LevelStay,
    Entry::LevelTimeout,
    Entry::ShopRotationHold,
    Entry::LevelExitStart,
    Entry::DepartureHeading,
    Entry::DepartureReturn,
    Entry::DepartureTravel,
    Entry::TownDeparture,
    Entry::DungeonStartup,
    Entry::EmergencyLight,
    Entry::StairScumming,
    Entry::BraveryFallback,
    Entry::Restock,
    Entry::Preparation,
    Entry::MinimumEarly,
    Entry::MinimumLate,
    Entry::WeaponPower,
    Entry::LauncherPower,
    Entry::MobilityPower,
    Entry::AttributePower,
    Entry::EquipmentFlags,
    Entry::ActivationPower,
    Entry::EquipmentProtection,
    Entry::InventorySupplies,
    Entry::InventoryStats,
    Entry::InventoryUtility,
    Entry::DiggerPower,
    Entry::BookPower,
    Entry::PackEncumbrance,
    Entry::FormulaAdjustments,
    Entry::HomeEquipment,
    Entry::HomeInventory,
    Entry::Bounce,
    Entry::Breeders,
    Entry::DungeonGuard,
    Entry::MoneyRest,
    Entry::MoneyMovement,
    Entry::ExcavationPlan,
    Entry::SwapValue,
    Entry::SwapPreference,
    Entry::SwapCheck,
    Entry::SwapEnchant,
    Entry::TripCheck,
    Entry::TripDecision,
    Entry::TripNewOpportunity,
    Entry::TripLearning,
    Entry::TripLearningGate,
    Entry::TripHeading,
    Entry::LiveTownCheck,
    Entry::LiveTownVisit,
    Entry::LiveTownTransaction,
    Entry::LiveTownDispatch,
    Entry::LiveTownDestination,
    Entry::ShopUrgency,
    Entry::ShopGuard,
    Entry::ShopPlan,
    Entry::SellGreed,
    Entry::SellCountCheck,
    Entry::JunkGuard,
    Entry::JunkValue,
    Entry::JunkPreference,
    Entry::DisposalCheck,
    Entry::DisposalValue,
    Entry::DisposalRank,
    Entry::CleanupCheck,
    Entry::UseCheck,
    Entry::ConsumableCheck,
    Entry::UseOrder,
    Entry::UsePlan,
    Entry::MaintenanceCheck,
    Entry::IdentifyScore,
    Entry::MaintenancePlan,
    Entry::MagicPlayCheck,
    Entry::MagicTestPrompt,
    Entry::BuffOrder,
    Entry::MonsterPursuitCheck,
    Entry::DetectionEligibility,
    Entry::DetectionOrder,
    Entry::DetectionNeeded,
    Entry::DetectionSources,
    Entry::RoomLightCheck,
    Entry::RoomLightScan,
    Entry::RoomLightSources,
    Entry::LightUpkeep,
    Entry::BeamRays,
    Entry::BeamBounds,
    Entry::BeamAllowed,
    Entry::BeamSources,
    Entry::LocalDirection,
    Entry::ShootScootCheck,
    Entry::LocalShopEntry,
    Entry::GlyphFlowCheck,
    Entry::GlyphCenter,
    Entry::GlyphRim,
    Entry::GlyphMethods,
    Entry::TwitchyMethods,
    Entry::TwitchyDraw,
    Entry::TwitchyCell,
    Entry::TwitchyMove,
    Entry::RestSafetyCheck,
    Entry::SecretDoorCheck,
    Entry::SecretDoorEvidence,
    Entry::SecretDoorValue,
    Entry::SecretDoorCount,
    Entry::RecoveryFlowCheck,
    Entry::RecoveryFlowShapes,
    Entry::RecoveryFlowRadius,
    Entry::TerrainFlowCheck,
    Entry::TerrainFlowRock,
    Entry::TerrainFlowPlan,
    Entry::DarkTarget,
    Entry::DarkCheck,
    Entry::DarkClumsy,
    Entry::DarkMethods,
    Entry::DarkExtent,
    Entry::MonsterDigCheck,
    Entry::MonsterDigSources,
    Entry::MonsterDigPlacements,
    Entry::MonsterDigRank,
    Entry::MonsterDigRange,
    Entry::MonsterAimCheck,
    Entry::MonsterAimSources,
    Entry::MonsterAimOffsets,
    Entry::MonsterPursuitStair,
    Entry::MonsterPursuitHallCheck,
    Entry::MonsterPursuitHallStep,
    Entry::StairPrepOrder,
    Entry::StairPrepCheck,
    Entry::StairPrepFailure,
    Entry::StairPrepSpells,
    Entry::StairPrepRest,
    Entry::FloorItemCheck,
    Entry::FloorItemStair,
    Entry::FloorItemCapacity,
    Entry::FloorItemFlow,
    Entry::ExplorationLeash,
    Entry::RouteLeash,
    Entry::ResistanceActivationOrder,
    Entry::BuffGate,
    Entry::BuffFailure,
    Entry::BuffPreference,
    Entry::BuffResult,
    Entry::DecurseEligibility,
    Entry::DecurseMethods,
    Entry::DecurseTarget,
    Entry::QuiverCapacity,
    Entry::RemovalPreference,
];

impl Entry {
    fn name(self) -> &'static str {
        match self {
            Self::WallLike => "wall_like",
            Self::MonsterDanger => "monster_danger",
            Self::GridDanger => "grid_danger",
            Self::ProtectionFromEvil => "protection_from_evil",
            Self::SleepDanger => "sleep_danger",
            Self::CrushDanger => "crush_danger",
            Self::SleepingAdjustment => "sleeping_adjustment",
            Self::ConditionAdjustment => "condition_adjustment",
            Self::FearWeight => "fear_weight",
            Self::RegionalFearLimit => "regional_fear_limit",
            Self::PlayerCadence => "player_cadence",
            Self::MonsterMoves => "monster_moves",
            Self::ThreatReach => "threat_reach",
            Self::ThreatReachAdjustment => "threat_reach_adjustment",
            Self::RecoveryRisk => "recovery_risk",
            Self::RecoveryRoll => "recovery_roll",
            Self::HealingRest => "healing_rest",
            Self::ManaRest => "mana_rest",
            Self::EscapeCastingRisk => "escape_casting_risk",
            Self::TargetedEscapeCheck => "targeted_escape_check",
            Self::EscapeThreshold => "escape_threshold",
            Self::LandingRisk => "landing_risk",
            Self::EscapeSpacingCheck => "escape_spacing_check",
            Self::LevelEscapeCheck => "level_escape_check",
            Self::LevelEscapeMethods => "level_escape_methods",
            Self::EscapeLandingCheck => "escape_landing_check",
            Self::EscapeTier => "escape_tier",
            Self::EscapeStairProximity => "escape_stair_proximity",
            Self::DesperateStairs => "desperate_stairs",
            Self::RetreatStep => "retreat_step",
            Self::CautionMove => "caution_move",
            Self::EmergencyEscape => "emergency_escape",
            Self::RestNeed => "rest_need",
            Self::CheapRecovery => "cheap_recovery",
            Self::RecoveryCureGate => "recovery_cure_gate",
            Self::RecoveryRestGate => "recovery_rest_gate",
            Self::LaterRecovery => "later_recovery",
            Self::RodRest => "rod_rest",
            Self::ReducedBlow => "reduced_blow",
            Self::BlowHitChance => "blow_hit_chance",
            Self::ElementalBlow => "elemental_blow",
            Self::StatusBlow => "status_blow",
            Self::LossBlow => "loss_blow",
            Self::BlowArmor => "blow_armor",
            Self::ImpactBlow => "impact_blow",
            Self::ElementalSpell => "elemental_spell",
            Self::SummonThreat => "summon_threat",
            Self::SpellEffectThreat => "spell_effect_threat",
            Self::SpellMean => "spell_mean",
            Self::SpellScore => "spell_score",
            Self::UtilitySpell => "utility_spell",
            Self::BreathThreat => "breath_threat",
            Self::SpecialSpellThreat => "special_spell_threat",
            Self::StairRule => "stair_rule",
            Self::BackAwayDanger => "back_away_danger",
            Self::BackAwayTie => "back_away_tie",
            Self::CriticalEscape => "critical_escape",
            Self::StandardEscape => "standard_escape",
            Self::RetreatRoute => "retreat_route",
            Self::ThreatSpeed => "threat_speed",
            Self::CombatHealing => "combat_healing",
            Self::HealingBand => "healing_band",
            Self::HealingGuard => "healing_guard",
            Self::TownWareNeeds => "town_ware_needs",
            Self::TownWareReduction => "town_ware_reduction",
            Self::TownAdmission => "town_admission",
            Self::CombatConditionCheck => "combat_condition_check",
            Self::CombatInjuryCheck => "combat_injury_check",
            Self::CombatInjuryRecipe => "combat_injury_recipe",
            Self::HealingMethods => "healing_methods",
            Self::QuestorStatDrains => "questor_stat_drains",
            Self::QuestorHealingCheck => "questor_healing_check",
            Self::QuestorHealingOrder => "questor_healing_order",
            Self::CombatHealingRoll => "combat_healing_roll",
            Self::CombatCure => "combat_cure",
            Self::ThreatPressure => "threat_pressure",
            Self::RecallCheck => "recall_check",
            Self::RecallDepth => "recall_depth",
            Self::RecallOrder => "recall_order",
            Self::LateCautionCheck => "late_caution_check",
            Self::LateCureOrder => "late_cure_order",
            Self::CautionLifecycleCheck => "caution_lifecycle_check",
            Self::CautionTravelCheck => "caution_travel_check",
            Self::CautionFoodOrder => "caution_food_order",
            Self::CautionBailoutOrder => "caution_bailout_order",
            Self::CautionGoal => "caution_goal",
            Self::CautionResponse => "caution_response",
            Self::AttackSelection => "attack_selection",
            Self::DefenceSelection => "defence_selection",
            Self::PhysicalDefenceCheck => "physical_defence_check",
            Self::ReactiveBlessing => "reactive_blessing",
            Self::ReactiveSpeedProjection => "reactive_speed_projection",
            Self::ReactiveSpeedUse => "reactive_speed_use",
            Self::DefensiveWardCheck => "defensive_ward_check",
            Self::DefensiveWardScore => "defensive_ward_score",
            Self::ResistanceDefenceSources => "resistance_defence_sources",
            Self::ResistanceDefenceProjection => "resistance_defence_projection",
            Self::SpellAttackCheck => "spell_attack_check",
            Self::SpellAttackProfile => "spell_attack_profile",
            Self::SpellAttackFailure => "spell_attack_failure",
            Self::SpellAttackEstimate => "spell_attack_estimate",
            Self::AreaSpellCost => "area_spell_cost",
            Self::SpecialMeleeCheck => "special_melee_check",
            Self::SpecialMeleeBlows => "special_melee_blows",
            Self::TeleportOtherCheck => "teleport_other_check",
            Self::TeleportOtherFailure => "teleport_other_failure",
            Self::TeleportOtherSources => "teleport_other_sources",
            Self::EmergencyDefenceCheck => "emergency_defence_check",
            Self::EmergencyDefenceProjection => "emergency_defence_projection",
            Self::BanishmentCheck => "banishment_check",
            Self::MassBanishmentProjection => "mass_banishment_projection",
            Self::BanishmentSymbolRank => "banishment_symbol_rank",
            Self::EvilBanishmentProjection => "evil_banishment_projection",
            Self::MorgothDefenceCheck => "morgoth_defence_check",
            Self::MorgothTeleportScore => "morgoth_teleport_score",
            Self::MorgothBanishmentWeight => "morgoth_banishment_weight",
            Self::ReactiveDetectionCheck => "reactive_detection_check",
            Self::ReactiveDetectionSources => "reactive_detection_sources",
            Self::ReactiveDetectionDuration => "reactive_detection_duration",
            Self::DefensivePositionCheck => "defensive_position_check",
            Self::DefensivePanelDirection => "defensive_panel_direction",
            Self::ThrowingCheck => "throwing_check",
            Self::ThrowingScore => "throwing_score",
            Self::DefensiveTerrainCheck => "defensive_terrain_check",
            Self::DefensiveDoorPenalty => "defensive_door_penalty",
            Self::AttackTargetCheck => "attack_target_check",
            Self::MissileAffinity => "missile_affinity",
            Self::UnseenSpellFear => "unseen_spell_fear",
            Self::FearGridSpread => "fear_grid_spread",
            Self::FearRegionSpread => "fear_region_spread",
            Self::DeviceAttackCheck => "device_attack_check",
            Self::DeviceAttackScore => "device_attack_score",
            Self::BreathChoice => "breath_choice",
            Self::PhysicalBuffResult => "physical_buff_result",
            Self::PhysicalBerserkOrder => "physical_berserk_order",
            Self::MeleeScore => "melee_score",
            Self::MeleeTarget => "melee_target",
            Self::MeleeDamage => "melee_damage",
            Self::MeleeHit => "melee_hit",
            Self::MeleePriority => "melee_priority",
            Self::ProjectileDamage => "projectile_damage",
            Self::ProjectilePriority => "projectile_priority",
            Self::BoltTargetCheck => "bolt_target_check",
            Self::BoltTargetScore => "bolt_target_score",
            Self::ProjectileUnmapped => "projectile_unmapped",
            Self::ProjectileMiss => "projectile_miss",
            Self::ProjectileStoppedScore => "projectile_stopped_score",
            Self::ProjectileCollateral => "projectile_collateral",
            Self::ProjectileControlCheck => "projectile_control_check",
            Self::ProjectileControlReduction => "projectile_control_reduction",
            Self::RangedTarget => "ranged_target",
            Self::AmmoChoice => "ammo_choice",
            Self::SpellCost => "spell_cost",
            Self::DefenceFailure => "defence_failure",
            Self::DefenceImprovement => "defence_improvement",
            Self::DefenceWindow => "defence_window",
            Self::ResistanceProjection => "resistance_projection",
            Self::AttackWait => "attack_wait",
            Self::AttackWaitEffects => "attack_wait_effects",
            Self::AttackRoll => "attack_roll",
            Self::DeviceFailure => "device_failure",
            Self::DeviceReadiness => "device_readiness",
            Self::ActivationMatch => "activation_match",
            Self::PackSlot => "pack_slot",
            Self::RingCheck => "ring_check",
            Self::RingSwap => "ring_swap",
            Self::RingScore => "ring_score",
            Self::WearRechargeCandidate => "wear_recharge_candidate",
            Self::WearRechargeAction => "wear_recharge_action",
            Self::BestEquipmentNext => "best_equipment_next",
            Self::BestEquipmentMove => "best_equipment_move",
            Self::BestEquipmentSlot => "best_equipment_slot",
            Self::BestEquipmentCheck => "best_equipment_check",
            Self::WearPreference => "wear_preference",
            Self::WearSelectionCheck => "wear_selection_check",
            Self::BackupSwap => "backup_swap",
            Self::TradeQuantity => "trade_quantity",
            Self::StorePrice => "store_price",
            Self::TradePreference => "trade_preference",
            Self::BuyingStrategy => "buying_strategy",
            Self::BuyingStrategyCheck => "buying_strategy_check",
            Self::TradeKeys => "trade_keys",
            Self::FlowTerrainCheck => "flow_terrain_check",
            Self::FlowDiggingThreshold => "flow_digging_threshold",
            Self::FlowMeltSources => "flow_melt_sources",
            Self::FlowContactCheck => "flow_contact_check",
            Self::FlowRisk => "flow_risk",
            Self::FlowBudget => "flow_budget",
            Self::FlowTie => "flow_tie",
            Self::FlowCell => "flow_cell",
            Self::StairEligibility => "stair_eligibility",
            Self::UpStairSearch => "up_stair_search",
            Self::DungeonPlan => "dungeon_plan",
            Self::StairLeash => "stair_leash",
            Self::RecallWait => "recall_wait",
            Self::DirectGrid => "direct_grid",
            Self::LevelStay => "level_stay",
            Self::LevelTimeout => "level_timeout",
            Self::ShopRotationHold => "shop_rotation_hold",
            Self::LevelExitStart => "level_exit_start",
            Self::DepartureHeading => "departure_heading",
            Self::DepartureReturn => "departure_return",
            Self::DepartureTravel => "departure_travel",
            Self::TownDeparture => "town_departure",
            Self::DungeonStartup => "dungeon_startup",
            Self::EmergencyLight => "emergency_light",
            Self::StairScumming => "stair_scumming",
            Self::BraveryFallback => "bravery_fallback",
            Self::Restock => "restock",
            Self::Preparation => "preparation",
            Self::MinimumEarly => "minimum_early",
            Self::MinimumLate => "minimum_late",
            Self::WeaponPower => "weapon_power",
            Self::LauncherPower => "launcher_power",
            Self::MobilityPower => "mobility_power",
            Self::AttributePower => "attribute_power",
            Self::EquipmentFlags => "equipment_flags",
            Self::ActivationPower => "activation_power",
            Self::EquipmentProtection => "equipment_protection",
            Self::InventorySupplies => "inventory_supplies",
            Self::InventoryStats => "inventory_stats",
            Self::InventoryUtility => "inventory_utility",
            Self::DiggerPower => "digger_power",
            Self::BookPower => "book_power",
            Self::PackEncumbrance => "pack_encumbrance",
            Self::FormulaAdjustments => "formula_adjustments",
            Self::HomeEquipment => "home_equipment",
            Self::HomeInventory => "home_inventory",
            Self::Bounce => "bounce",
            Self::Breeders => "breeders",
            Self::DungeonGuard => "dungeon_guard",
            Self::MoneyRest => "money_rest",
            Self::MoneyMovement => "money_movement",
            Self::ExcavationPlan => "excavation_plan",
            Self::SwapValue => "swap_value",
            Self::SwapPreference => "swap_preference",
            Self::SwapCheck => "swap_check",
            Self::SwapEnchant => "swap_enchant",
            Self::TripCheck => "trip_check",
            Self::TripDecision => "trip_decision",
            Self::TripNewOpportunity => "trip_new_opportunity",
            Self::TripLearning => "trip_learning",
            Self::TripLearningGate => "trip_learning_gate",
            Self::TripHeading => "trip_heading",
            Self::LiveTownCheck => "live_town_check",
            Self::LiveTownVisit => "live_town_visit",
            Self::LiveTownTransaction => "live_town_transaction",
            Self::LiveTownDispatch => "live_town_dispatch",
            Self::LiveTownDestination => "live_town_destination",
            Self::ShopUrgency => "shop_urgency",
            Self::ShopGuard => "shop_guard",
            Self::ShopPlan => "shop_plan",
            Self::SellGreed => "sell_greed",
            Self::SellCountCheck => "sell_count_check",
            Self::JunkGuard => "junk_guard",
            Self::JunkValue => "junk_value",
            Self::JunkPreference => "junk_preference",
            Self::DisposalCheck => "disposal_check",
            Self::DisposalValue => "disposal_value",
            Self::DisposalRank => "disposal_rank",
            Self::CleanupCheck => "cleanup_check",
            Self::UseCheck => "use_check",
            Self::ConsumableCheck => "consumable_check",
            Self::UseOrder => "use_order",
            Self::UsePlan => "use_plan",
            Self::MaintenanceCheck => "maintenance_check",
            Self::IdentifyScore => "identify_score",
            Self::MaintenancePlan => "maintenance_plan",
            Self::MagicPlayCheck => "magic_play_check",
            Self::MagicTestPrompt => "magic_test_prompt",
            Self::BuffOrder => "buff_order",
            Self::MonsterPursuitCheck => "monster_pursuit_check",
            Self::DetectionEligibility => "detection_eligibility",
            Self::DetectionOrder => "detection_order",
            Self::DetectionNeeded => "detection_needed",
            Self::DetectionSources => "detection_sources",
            Self::RoomLightCheck => "room_light_check",
            Self::RoomLightScan => "room_light_scan",
            Self::RoomLightSources => "room_light_sources",
            Self::LightUpkeep => "light_upkeep",
            Self::BeamRays => "beam_rays",
            Self::BeamBounds => "beam_bounds",
            Self::BeamAllowed => "beam_allowed",
            Self::BeamSources => "beam_sources",
            Self::LocalDirection => "local_direction",
            Self::ShootScootCheck => "shoot_scoot_check",
            Self::LocalShopEntry => "local_shop_entry",
            Self::GlyphFlowCheck => "glyph_flow_check",
            Self::GlyphCenter => "glyph_center",
            Self::GlyphRim => "glyph_rim",
            Self::GlyphMethods => "glyph_methods",
            Self::TwitchyMethods => "twitchy_methods",
            Self::TwitchyDraw => "twitchy_draw",
            Self::TwitchyCell => "twitchy_cell",
            Self::TwitchyMove => "twitchy_move",
            Self::RestSafetyCheck => "rest_safety_check",
            Self::SecretDoorCheck => "secret_door_check",
            Self::SecretDoorEvidence => "secret_door_evidence",
            Self::SecretDoorValue => "secret_door_value",
            Self::SecretDoorCount => "secret_door_count",
            Self::RecoveryFlowCheck => "recovery_flow_check",
            Self::RecoveryFlowShapes => "recovery_flow_shapes",
            Self::RecoveryFlowRadius => "recovery_flow_radius",
            Self::TerrainFlowCheck => "terrain_flow_check",
            Self::TerrainFlowRock => "terrain_flow_rock",
            Self::TerrainFlowPlan => "terrain_flow_plan",
            Self::DarkTarget => "dark_target",
            Self::DarkCheck => "dark_check",
            Self::DarkClumsy => "dark_clumsy",
            Self::DarkMethods => "dark_methods",
            Self::DarkExtent => "dark_extent",
            Self::MonsterDigCheck => "monster_dig_check",
            Self::MonsterDigSources => "monster_dig_sources",
            Self::MonsterDigPlacements => "monster_dig_placements",
            Self::MonsterDigRank => "monster_dig_rank",
            Self::MonsterDigRange => "monster_dig_range",
            Self::MonsterAimCheck => "monster_aim_check",
            Self::MonsterAimSources => "monster_aim_sources",
            Self::MonsterAimOffsets => "monster_aim_offsets",
            Self::MonsterPursuitStair => "monster_pursuit_stair",
            Self::MonsterPursuitHallCheck => "monster_pursuit_hall_check",
            Self::MonsterPursuitHallStep => "monster_pursuit_hall_step",
            Self::StairPrepOrder => "stair_prep_order",
            Self::StairPrepCheck => "stair_prep_check",
            Self::StairPrepFailure => "stair_prep_failure",
            Self::StairPrepSpells => "stair_prep_spells",
            Self::StairPrepRest => "stair_prep_rest",
            Self::FloorItemCheck => "floor_item_check",
            Self::FloorItemStair => "floor_item_stair",
            Self::FloorItemCapacity => "floor_item_capacity",
            Self::FloorItemFlow => "floor_item_flow",
            Self::ExplorationLeash => "exploration_leash",
            Self::RouteLeash => "route_leash",
            Self::ResistanceActivationOrder => "resistance_activation_order",
            Self::BuffGate => "buff_gate",
            Self::BuffFailure => "buff_failure",
            Self::BuffPreference => "buff_preference",
            Self::BuffResult => "buff_result",
            Self::DecurseEligibility => "decurse_eligibility",
            Self::DecurseMethods => "decurse_methods",
            Self::DecurseTarget => "decurse_target",
            Self::QuiverCapacity => "quiver_capacity",
            Self::RemovalPreference => "removal_preference",
        }
    }
}

struct Audit {
    calls: u64,
    mismatches: u64,
    first: Option<String>,
}

impl Audit {
    const fn new() -> Self {
        Self {
            calls: 0,
            mismatches: 0,
            first: None,
        }
    }

    fn compare<T: PartialEq + Display>(
        &mut self,
        mode: Mode,
        entry: Entry,
        native: T,
        candidate: T,
        input_json: impl FnOnce() -> String,
    ) -> T {
        self.calls += 1;
        if native != candidate {
            self.mismatches += 1;
            if self.first.is_none() {
                let input = input_json();
                let mismatch = format!(
                    "{{\"input\":{input},\"native\":{native},\"candidate\":{candidate}}}"
                );
                let _ = writeln!(io::stderr().lock(), "Track R {} mismatch: {mismatch}", entry.name());
                self.first = Some(mismatch);
            }
        }
        // These native and candidate evaluations are both pure.
        if mode == Mode::Switch {
            candidate
        } else {
            native
        }
    }

    fn write(&self, mut file: impl Write) -> io::Result<()> {
        let first = self.first.as_deref().unwrap_or("null");
        write!(
            file,
            "{{\"calls\":{},\"mismatches\":{},\"first\":{first}}}",
            self.calls, self.mismatches
        )
    }
}

static AUDITS: Mutex<[Audit; ENTRIES.len()]> = Mutex::new([const { Audit::new() }; ENTRIES.len()]);

static EFFECTS: Mutex<Vec<effects::Effect>> = Mutex::new(Vec::new());

pub(crate) fn observing() -> bool {
    Mode::selected().observes()
}

pub(crate) fn observe(effect: effects::Effect) {
    if observing() {
        EFFECTS.lock().unwrap().push(effect);
    }
}

fn decide_with_native<T: PartialEq + Display>(
    entry: Entry,
    native: impl FnOnce() -> T,
    candidate: impl FnOnce() -> T,
    input_json: impl FnOnce() -> String,
) -> T {
    decide_observed(entry, || (), native, |()| candidate(), |()| input_json())
}

fn invoke_native<T>(mode: Mode, entry: Entry, native: impl FnOnce() -> T) -> T {
    if mode.uses_typed_policy_only() {
        eprintln!("Track R full route rejected legacy policy callback: {}", entry.name());
        std::process::exit(2);
    }
    native()
}

// Some decisions gather a typed snapshot only when the typed route is used.
// Keep the donor evaluation before that extra observation in diagnostic modes.
fn decide_observed<I: Copy, T: PartialEq + Display>(
    entry: Entry,
    input: impl FnOnce() -> I,
    native: impl FnOnce() -> T,
    candidate: impl FnOnce(I) -> T,
    input_json: impl FnOnce(I) -> String,
) -> T {
    let mode = Mode::selected();
    if mode.uses_typed_policy_only() {
        let value = candidate(input());
        if mode.observes() {
            AUDITS.lock().unwrap()[entry as usize].calls += 1;
        }
        return value;
    }
    let native = invoke_native(mode, entry, native);
    if mode == Mode::Off {
        return native;
    }
    let input = input();
    let candidate = candidate(input);
    AUDITS.lock().unwrap()[entry as usize].compare(mode, entry, native, candidate, || input_json(input))
}

pub(crate) fn wall_like(feature: u8, native: fn(u32) -> bool) -> bool {
    decide_with_native(
        Entry::WallLike,
        || native(feature.into()),
        || assessment::wall_like(feature.into()),
        || format!("{{\"feature\":{feature}}}"),
    )
}

pub(crate) fn monster_danger(
    input: assessment::MonsterDanger,
    native: fn(assessment::MonsterDanger) -> i32,
) -> i32 {
    decide_with_native(Entry::MonsterDanger, || native(input), || input.score(), || {
        let frequency = input.spell_frequency.map_or_else(|| "null".to_string(), |v| v.to_string());
        format!(
            "{{\"physical\":{},\"ranged\":{},\"energy\":{},\"spell_frequency\":{frequency}}}",
            input.physical, input.ranged, input.energy
        )
    })
}

pub(crate) fn grid_danger(input: assessment::GridDanger, native: fn(i32) -> i32) -> i32 {
    decide_with_native(Entry::GridDanger, || native(input.0), || input.score(), || {
        format!("{{\"total\":{}}}", input.0)
    })
}

pub(crate) fn protection_from_evil(
    input: assessment::EvilProtection,
    native: fn(assessment::EvilProtection) -> bool,
) -> bool {
    use assessment::EvilProtection;

    decide_with_native(Entry::ProtectionFromEvil, || native(input), || input.applies(), || {
        match input {
            EvilProtection::Inactive => r#"{"kind":"inactive"}"#.into(),
            EvilProtection::NonEvil => r#"{"kind":"non_evil"}"#.into(),
            EvilProtection::AgainstEvil { player_level, monster_level } => format!(
                "{{\"kind\":\"against_evil\",\"player_level\":{player_level},\"monster_level\":{monster_level}}}"
            ),
        }
    })
}

pub(crate) fn sleep_danger(
    input: assessment::SleepDanger,
    native: fn(assessment::SleepDanger) -> bool,
) -> bool {
    use assessment::{SleepDanger, SleepLimit};

    decide_with_native(Entry::SleepDanger, || native(input), || input.applies(), || {
        match input {
            SleepDanger::Inactive => r#"{"kind":"inactive"}"#.into(),
            SleepDanger::Resistant => r#"{"kind":"resistant"}"#.into(),
            SleepDanger::Unique => r#"{"kind":"unique"}"#.into(),
            SleepDanger::Eligible { monster_level, limit } => {
                let (rule, player_level) = match limit {
                    SleepLimit::Physical(level) => ("physical", level),
                    SleepLimit::Ranged(level) => ("ranged", level),
                };
                format!(
                    "{{\"kind\":\"{rule}\",\"monster_level\":{monster_level},\"player_level\":{player_level}}}"
                )
            }
        }
    })
}

pub(crate) fn crush_danger(
    input: assessment::CrushDanger,
    native: fn(assessment::CrushDanger) -> bool,
) -> bool {
    use assessment::CrushDanger;

    decide_with_native(Entry::CrushDanger, || native(input), || input.applies(), || {
        match input {
            CrushDanger::Inactive => r#"{"kind":"inactive"}"#.into(),
            CrushDanger::Active { power, injury, player_level, visible_floor } => {
                let floor = match visible_floor {
                    None => "null",
                    Some(false) => "false",
                    Some(true) => "true",
                };
                format!(
                    "{{\"power\":{power},\"injury\":{injury},\"player_level\":{player_level},\"visible_floor\":{floor}}}"
                )
            }
        }
    })
}

pub(crate) fn sleeping_adjustment(
    input: assessment::SleepingDanger,
    native: fn(assessment::SleepingDanger) -> i32,
) -> i32 {
    decide_with_native(Entry::SleepingAdjustment, || native(input), || input.adjusted(), || {
        match input.sleeping {
            None => format!("{{\"score\":{},\"sleeping\":null}}", input.score),
            Some(monster) => format!(
                "{{\"score\":{},\"alertness_percent\":{},\"halve_danger\":{}}}",
                input.score, monster.alertness_percent, monster.halve_danger
            ),
        }
    })
}

pub(crate) fn condition_adjustment(
    input: assessment::ConditionDanger,
    native: fn(assessment::ConditionDanger) -> i32,
) -> i32 {
    decide_with_native(Entry::ConditionAdjustment, || native(input), || input.adjusted(), || {
        format!(
            "{{\"score\":{},\"confused\":{},\"stunned\":{}}}",
            input.score, input.confused, input.stunned
        )
    })
}

pub(crate) fn fear_weight(input: assessment::FearWeight, native: fn(assessment::FearWeight) -> i32) -> i32 {
    decide_with_native(Entry::FearWeight, || native(input), || input.score(), || {
        format!("{{\"fear\":{},\"turns\":{}}}", input.fear, input.turns)
    })
}

pub(crate) fn regional_fear_limit(
    input: assessment::RegionalFear,
    native: fn(assessment::RegionalFear) -> i32,
) -> i32 {
    decide_with_native(Entry::RegionalFearLimit, || native(input), || input.limited(), || {
        format!("{{\"score\":{},\"depth\":{}}}", input.score, input.depth)
    })
}

pub(crate) fn threat_pressure(
    input: assessment::ThreatPressure,
    native: fn(assessment::ThreatPressure) -> i32,
) -> i32 {
    decide_with_native(Entry::ThreatPressure, || native(input), || input.adjusted(), || format!("\"{input:?}\""))
}

pub(crate) fn threat_speed(
    input: assessment::ThreatSpeed,
    native: fn(assessment::ThreatSpeed) -> assessment::EffectiveSpeed,
) -> assessment::EffectiveSpeed {
    decide_with_native(Entry::ThreatSpeed, || native(input), || input.effective(), || format!("\"{input:?}\""))
}

pub(crate) fn player_cadence(
    input: assessment::PlayerCadence,
    native: fn(assessment::PlayerCadence) -> i32,
) -> i32 {
    decide_with_native(Entry::PlayerCadence, || native(input), || input.turns(), || {
        format!("{{\"player_energy\":{}}}", input.0)
    })
}

pub(crate) fn monster_moves(
    input: assessment::MonsterMoves,
    native: fn(assessment::MonsterMoves) -> i32,
) -> i32 {
    decide_with_native(Entry::MonsterMoves, || native(input), || input.energy(), || {
        format!(
            "{{\"horizon\":{},\"player_turns\":{},\"monster_energy\":{},\"full_damage\":{}}}",
            input.horizon, input.player_turns, input.monster_energy, input.full_damage
        )
    })
}

pub(crate) fn recovery_is_dangerous(
    input: recovery::RecoveryRisk,
    native: fn(recovery::RecoveryRisk) -> bool,
) -> bool {
    decide_with_native(Entry::RecoveryRisk, || native(input), || !input.allows_recovery(), || {
        format!("{{\"danger\":{},\"avoidance\":{}}}", input.danger, input.avoidance)
    })
}

pub(crate) fn recovery_roll(
    input: recovery::RecoveryRoll,
    native: fn(recovery::RecoveryRoll) -> i32,
) -> i32 {
    decide_with_native(Entry::RecoveryRoll, || native(input), || input.adjusted(), || {
        format!(
            "{{\"roll\":{},\"below_half_hp\":{},\"below_quarter_hp\":{}}}",
            input.roll, input.below_half_hp, input.below_quarter_hp
        )
    })
}

pub(crate) fn recovery_rest(
    kind: recovery::RestKind,
    native: fn(recovery::RestKind) -> recovery::RestPlan,
) -> recovery::RestPlan {
    let entry = match kind {
        recovery::RestKind::Healing => Entry::HealingRest,
        recovery::RestKind::Mana => Entry::ManaRest,
        recovery::RestKind::RechargeRod => Entry::RodRest,
    };
    decide_with_native(entry, || native(kind), || kind.plan(), || {
        format!("{{\"kind\":\"{kind:?}\"}}")
    })
}

pub(crate) fn escape_casting_risk(
    input: escape::CastingRisk,
    native: fn(escape::CastingRisk) -> i32,
) -> i32 {
    decide_with_native(Entry::EscapeCastingRisk, || native(input), || input.allowed_failure(), || {
        format!("{{\"hp_percent\":{},\"heavy_stun\":{}}}", input.hp_percent, input.heavy_stun)
    })
}

pub(crate) fn escape_threshold(
    input: escape::EscapeThreshold,
    native: fn(escape::EscapeThreshold) -> i32,
) -> i32 {
    decide_with_native(Entry::EscapeThreshold, || native(input), || input.danger(), || {
        format!(
            "{{\"avoidance\":{},\"tenths\":{},\"risky_boost\":{}}}",
            input.avoidance, input.tenths, input.risky_boost
        )
    })
}

pub(crate) fn landing_is_scary(
    input: escape::LandingRisk,
    native: fn(escape::LandingRisk) -> bool,
) -> bool {
    decide_with_native(Entry::LandingRisk, || native(input), || !input.allowed(), || {
        format!(
            "{{\"scary_squares\":{},\"tolerance\":{}}}",
            input.scary_squares, input.tolerance
        )
    })
}

pub(crate) fn stair_plan(
    approach: caution::StairApproach,
    distance: i32,
    native: fn(caution::StairApproach, i32) -> caution::StairPlan,
) -> caution::StairPlan {
    decide_with_native(
        Entry::DesperateStairs,
        || native(approach, distance),
        || approach.plan(distance),
        || format!("{{\"approach\":\"{approach:?}\",\"distance\":{distance}}}"),
    )
}

pub(crate) fn retreat_route(rule: caution::RetreatRouteRule, native: fn(caution::RetreatRouteRule) -> bool) -> bool {
    decide_with_native(Entry::RetreatRoute, || native(rule), || rule.allowed(), || format!("\"{rule:?}\""))
}

pub(crate) fn retreat_step_is_dangerous(
    step: caution::RetreatStep,
    native: fn(caution::RetreatStep) -> bool,
) -> bool {
    decide_with_native(Entry::RetreatStep, || native(step), || !step.allowed(), || {
        format!(
            "{{\"position\":\"{:?}\",\"hit_points\":{},\"danger\":{}}}",
            step.position, step.hit_points, step.danger
        )
    })
}

pub(crate) fn caution_goal(
    goal: caution::CautionGoal,
    active: bool,
    native: fn(bool) -> caution::GoalPlan,
) -> caution::GoalPlan {
    decide_with_native(Entry::CautionGoal, || native(active), || caution::GoalPlan::start(active), || {
        format!("{{\"goal\":\"{goal:?}\",\"active\":{active}}}")
    })
}

pub(crate) fn caution_response(
    response: caution::CautionResponse,
    native: fn(caution::CautionResponse) -> caution::ResponsePlan,
) -> caution::ResponsePlan {
    decide_with_native(Entry::CautionResponse, || native(response), || response.plan(), || format!("\"{response:?}\""))
}

pub(crate) fn combat_selection(input: combat::CombatSelection) -> combat::CombatChoice {
    let entry = match input.domain {
        combat::CombatDomain::Attack => Entry::AttackSelection,
        combat::CombatDomain::Defence => Entry::DefenceSelection,
    };
    decide_with_native(entry, || combat::native_combat_selection(input), || input.winner(), || {
        format!("{{\"domain\":\"{:?}\",\"best\":{},\"candidate\":{}}}",
                input.domain, input.best, input.candidate)
    })
}

pub(crate) fn melee_score(input: combat::MeleeScore, native: fn(combat::MeleeScore) -> i32) -> i32 {
    decide_with_native(Entry::MeleeScore, || native(input), || input.score(), || format!("\"{input:?}\""))
}

pub(crate) fn melee_target(input: combat::MeleeTarget, native: fn(combat::MeleeTarget) -> bool) -> bool {
    decide_with_native(Entry::MeleeTarget, || native(input), || input.preferred(), || format!("\"{input:?}\""))
}

pub(crate) fn melee_damage(input: combat::MeleeDamage, native: fn(combat::MeleeDamage) -> i32) -> i32 {
    decide_with_native(Entry::MeleeDamage, || native(input), || input.damage(), || format!("\"{input:?}\""))
}

pub(crate) fn melee_hit(input: combat::MeleeHit, native: fn(combat::MeleeHit) -> i32) -> i32 {
    decide_with_native(Entry::MeleeHit, || native(input), || input.expected_damage(), || format!("\"{input:?}\""))
}

pub(crate) fn melee_priority(input: combat::MeleePriority, native: fn(combat::MeleePriority) -> i32) -> i32 {
    decide_with_native(Entry::MeleePriority, || native(input), || input.score(), || format!("\"{input:?}\""))
}

pub(crate) fn projectile_damage(
    rule: combat::ProjectileRule,
    damage: i32,
    native: fn(combat::ProjectileRule, i32) -> i32,
) -> i32 {
    decide_with_native(Entry::ProjectileDamage, || native(rule, damage), || rule.damage(damage), || {
        format!("{{\"rule\":\"{rule:?}\",\"damage\":{damage}}}")
    })
}

pub(crate) fn ranged_target(input: combat::RangedTarget, native: fn(combat::RangedTarget) -> bool) -> bool {
    decide_with_native(Entry::RangedTarget, || native(input), || input.preferred(), || format!("\"{input:?}\""))
}

pub(crate) fn ammo_choice(input: combat::AmmoChoice, native: fn(combat::AmmoChoice) -> bool) -> bool {
    decide_with_native(Entry::AmmoChoice, || native(input), || input.preferred(), || format!("\"{input:?}\""))
}

pub(crate) fn spell_cost(input: combat::SpellCost, native: fn(combat::SpellCost) -> i32) -> i32 {
    decide_with_native(Entry::SpellCost, || native(input), || input.score(), || format!("\"{input:?}\""))
}

pub(crate) fn defence_failure(input: combat::DefenceFailure, native: fn(combat::DefenceFailure) -> i32) -> i32 {
    decide_with_native(Entry::DefenceFailure, || native(input), || input.allowed(), || format!("\"{input:?}\""))
}

pub(crate) fn defence_improvement(
    input: combat::DefenceImprovement,
    native: fn(combat::DefenceImprovement) -> bool,
) -> bool {
    decide_with_native(Entry::DefenceImprovement, || native(input), || input.useful(), || format!("\"{input:?}\""))
}

pub(crate) fn defence_window(input: combat::DefenceWindow, native: fn(combat::DefenceWindow) -> bool) -> bool {
    decide_with_native(Entry::DefenceWindow, || native(input), || input.allows_buff(), || format!("\"{input:?}\""))
}

pub(crate) fn resistance_projection(
    profile: combat::ResistanceProfile,
    native: fn(combat::ResistanceProfile) -> combat::ResistancePlan,
) -> combat::ResistancePlan {
    decide_with_native(Entry::ResistanceProjection, || native(profile), || profile.plan(), || format!("\"{profile:?}\""))
}

pub(crate) fn attack_wait(input: combat::AttackWait, native: fn(combat::AttackWait) -> combat::WaitDecision) -> combat::WaitDecision {
    decide_with_native(Entry::AttackWait, || native(input), || input.decision(), || format!("\"{input:?}\""))
}

pub(crate) fn attack_wait_effects(native: fn() -> combat::WaitEffects) -> combat::WaitEffects {
    decide_with_native(Entry::AttackWaitEffects, native, combat::WaitEffects::plan, || "null".into())
}

pub(crate) fn attack_roll(input: combat::AttackRoll, native: fn(combat::AttackRoll) -> bool) -> bool {
    decide_with_native(Entry::AttackRoll, || native(input), || input.skip(), || format!("\"{input:?}\""))
}

pub(crate) fn device_failure(input: item::DeviceFailure, native: fn(item::DeviceFailure) -> i32) -> i32 {
    decide_with_native(Entry::DeviceFailure, || native(input), || input.chance(), || format!("\"{input:?}\""))
}

pub(crate) fn device_ready(
    purpose: item::DeviceUse,
    failure: i32,
    native: fn(item::DeviceUse, i32) -> bool,
) -> bool {
    decide_with_native(Entry::DeviceReadiness, || native(purpose, failure), || purpose.ready(failure), || {
        format!("{{\"purpose\":\"{purpose:?}\",\"failure\":{failure}}}")
    })
}

pub(crate) fn activation_match(
    rule: item::ActivationRule,
    item: item::ActivationItem,
    native: fn(item::ActivationRule, item::ActivationItem) -> bool,
) -> bool {
    decide_with_native(Entry::ActivationMatch, || native(rule, item), || rule.matches(item), || {
        format!("{{\"rule\":\"{rule:?}\",\"item\":\"{item:?}\"}}")
    })
}

pub(crate) fn pack_slot<I: Iterator<Item = item::PackItem>>(
    request: item::PackRequest,
    items: impl Fn() -> I,
    native: fn(item::PackRequest, I) -> i32,
) -> i32 {
    decide_with_native(Entry::PackSlot, || native(request, items()), || request.select(items()), || {
        format!("\"{request:?}\"")
    })
}

pub(crate) fn wear_selection_check(input: wear_selection::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::WearSelectionCheck, native, || input.matches(), || format!("\"{input:?}\""))
}

pub(crate) fn wear_preferred(
    input: equipment::WearPreference,
    native: fn(equipment::WearPreference) -> bool,
) -> bool {
    decide_with_native(Entry::WearPreference, || native(input), || input.preferred(), || format!("\"{input:?}\""))
}

pub(crate) fn backup_swap(input: equipment::BackupSwap, native: fn(equipment::BackupSwap) -> i32) -> i32 {
    decide_with_native(Entry::BackupSwap, || native(input), || input.choice(), || format!("\"{input:?}\""))
}

pub(crate) fn trade_quantity(input: town::TradeQuantity, native: fn(town::TradeQuantity) -> i32) -> i32 {
    decide_with_native(Entry::TradeQuantity, || native(input), || input.amount(), || format!("\"{input:?}\""))
}

pub(crate) fn store_price(input: town::StorePrice, native: fn(town::StorePrice) -> i32) -> i32 {
    decide_with_native(Entry::StorePrice, || native(input), || input.total(), || format!("\"{input:?}\""))
}

pub(crate) fn trade_preferred(
    input: town::TradePreference,
    native: fn(town::TradePreference) -> bool,
) -> bool {
    decide_with_native(Entry::TradePreference, || native(input), || input.preferred(), || format!("\"{input:?}\""))
}

pub(crate) fn trade_keys(menu: town::TradeMenu, native: fn(town::TradeMenu) -> town::TradeKeys) -> town::TradeKeys {
    decide_with_native(Entry::TradeKeys, || native(menu), || menu.keys(), || format!("\"{menu:?}\""))
}

pub(crate) fn flow_risk(input: navigation::FlowRisk, native: fn(navigation::FlowRisk) -> i32) -> i32 {
    decide_with_native(Entry::FlowRisk, || native(input), || input.limit(), || format!("\"{input:?}\""))
}

pub(crate) fn flow_budget(input: navigation::FlowBudget, native: fn(navigation::FlowBudget) -> bool) -> bool {
    decide_with_native(Entry::FlowBudget, || native(input), || input.can_expand(), || format!("\"{input:?}\""))
}

pub(crate) fn flow_tie(
    input: navigation::FlowTie,
    native: fn(navigation::FlowTie) -> navigation::FlowTiePlan,
) -> navigation::FlowTiePlan {
    decide_with_native(Entry::FlowTie, || native(input), || input.plan(), || format!("\"{input:?}\""))
}

pub(crate) fn flow_cell(
    input: navigation::FlowCell,
    native: fn(navigation::FlowCell) -> navigation::FlowCellPlan,
) -> navigation::FlowCellPlan {
    decide_with_native(Entry::FlowCell, || native(input), || input.plan(), || format!("\"{input:?}\""))
}

pub(crate) fn stair_allowed(
    input: navigation::StairEligibility,
    native: fn(navigation::StairEligibility) -> bool,
) -> bool {
    decide_with_native(Entry::StairEligibility, || native(input), || input.allowed(), || format!("\"{input:?}\""))
}

pub(crate) fn up_stair_search(
    input: navigation::UpStairSearch,
    native: fn(navigation::UpStairSearch) -> navigation::StairSpread,
) -> navigation::StairSpread {
    decide_with_native(Entry::UpStairSearch, || native(input), || input.spread(), || format!("\"{input:?}\""))
}

pub(crate) fn dungeon_plan(
    phase: dungeon::DungeonPhase,
    native: fn(dungeon::DungeonPhase) -> dungeon::DungeonPlan,
) -> dungeon::DungeonPlan {
    decide_with_native(Entry::DungeonPlan, || native(phase), || phase.plan(), || format!("\"{phase:?}\""))
}

pub(crate) fn level_stay(input: dungeon::LevelStay, native: fn(dungeon::LevelStay) -> i32) -> i32 {
    decide_with_native(Entry::LevelStay, || native(input), || input.turns(), || format!("\"{input:?}\""))
}

pub(crate) fn level_timeout(
    input: dungeon::LevelTimeout,
    native: fn(dungeon::LevelTimeout) -> dungeon::TimeoutAction,
) -> dungeon::TimeoutAction {
    decide_with_native(Entry::LevelTimeout, || native(input), || input.action(), || format!("\"{input:?}\""))
}

pub(crate) fn shop_rotation_hold(
    input: dungeon::ShopRotationHold,
    native: fn(dungeon::ShopRotationHold) -> bool,
) -> bool {
    decide_with_native(Entry::ShopRotationHold, || native(input), || input.applies(), || format!("\"{input:?}\""))
}

pub(crate) fn level_exit_start(
    input: dungeon::LevelExitStart,
    native: fn(dungeon::LevelExitStart) -> dungeon::ExitStartAction,
) -> dungeon::ExitStartAction {
    decide_with_native(Entry::LevelExitStart, || native(input), || input.action(), || format!("\"{input:?}\""))
}

pub(crate) fn heading_check(
    input: departure::HeadingCheck,
    native: fn(departure::HeadingCheck) -> bool,
) -> bool {
    decide_with_native(Entry::DepartureHeading, || native(input), || input.applies(), || format!("\"{input:?}\""))
}

pub(crate) fn return_check(
    input: departure::ReturnCheck,
    native: fn(departure::ReturnCheck) -> bool,
) -> bool {
    decide_with_native(Entry::DepartureReturn, || native(input), || input.applies(), || format!("\"{input:?}\""))
}

pub(crate) fn travel_check(
    input: departure::TravelCheck,
    native: fn(departure::TravelCheck) -> bool,
) -> bool {
    decide_with_native(Entry::DepartureTravel, || native(input), || input.applies(), || format!("\"{input:?}\""))
}

pub(crate) fn town_restock(
    input: departure::TownRestock,
    native: fn(departure::TownRestock) -> bool,
) -> bool {
    decide_with_native(Entry::TownDeparture, || native(input), || input.applies(), || format!("\"{input:?}\""))
}

pub(crate) fn town_recall(
    input: departure::TownRecall,
    native: fn(departure::TownRecall) -> departure::TownRecallStatus,
) -> departure::TownRecallStatus {
    decide_with_native(Entry::TownDeparture, || native(input), || input.status(), || format!("\"{input:?}\""))
}

pub(crate) fn startup_clock(
    now: i32,
    native: fn(i32) -> startup::ClockAction,
) -> startup::ClockAction {
    decide_with_native(Entry::DungeonStartup, || native(now), || startup::clock_action(now), || format!("{now}"))
}

pub(crate) fn startup_check(input: startup::StartupCheck, native: fn(startup::StartupCheck) -> bool) -> bool {
    decide_with_native(Entry::DungeonStartup, || native(input), || input.applies(), || format!("\"{input:?}\""))
}

pub(crate) fn light_check(input: light::LightCheck, native: fn(light::LightCheck) -> bool) -> bool {
    decide_with_native(Entry::EmergencyLight, || native(input), || input.applies(), || format!("\"{input:?}\""))
}

pub(crate) fn light_grid(
    input: light::LightGrid,
    native: fn(light::LightGrid) -> light::GridLightAction,
) -> light::GridLightAction {
    decide_with_native(Entry::EmergencyLight, || native(input), || input.action(), || format!("\"{input:?}\""))
}

pub(crate) fn scum_check(input: fallback::ScumCheck, native: fn(fallback::ScumCheck) -> bool) -> bool {
    decide_with_native(Entry::StairScumming, || native(input), || input.applies(), || format!("\"{input:?}\""))
}

pub(crate) fn bravery_check(
    input: fallback::BraveryCheck,
    native: fn(fallback::BraveryCheck) -> bool,
) -> bool {
    decide_with_native(Entry::BraveryFallback, || native(input), || input.applies(), || format!("\"{input:?}\""))
}

pub(crate) fn bravery_escape_plan(
    stage: fallback::EscapeStage,
    native: fn(fallback::EscapeStage) -> fallback::EscapePlan,
) -> fallback::EscapePlan {
    decide_with_native(Entry::BraveryFallback, || native(stage), || stage.plan(), || format!("\"{stage:?}\""))
}

pub(crate) fn restock(
    input: prepared::Restock,
    native: impl FnOnce() -> Option<&'static str>,
) -> Option<&'static str> {
    decide_with_native(
        Entry::Restock,
        || prepared::SupplyReason(native()),
        || prepared::SupplyReason(input.reason()),
        || format!("\"{input:?}\""),
    ).0
}

pub(crate) fn preparation_check(
    input: prepared::PreparationCheck,
    native: fn(prepared::PreparationCheck) -> bool,
) -> bool {
    decide_with_native(Entry::Preparation, || native(input), || input.applies(), || format!("\"{input:?}\""))
}

pub(crate) fn minimum_early(
    input: minimum::EarlyMinimum,
    native: impl FnOnce() -> Option<&'static str>,
) -> Option<&'static str> {
    decide_with_native(
        Entry::MinimumEarly,
        || prepared::SupplyReason(native()),
        || prepared::SupplyReason(input.reason()),
        || format!("\"{input:?}\""),
    ).0
}

pub(crate) fn minimum_late(
    input: minimum::LateMinimum,
    native: impl FnOnce() -> Option<&'static str>,
) -> Option<&'static str> {
    decide_with_native(
        Entry::MinimumLate,
        || prepared::SupplyReason(native()),
        || prepared::SupplyReason(input.reason()),
        || format!("\"{input:?}\""),
    ).0
}

pub(crate) fn weapon_power(
    input: impl FnOnce() -> power::WeaponPower,
    native: impl FnOnce() -> power::WeaponScore,
) -> i32 {
    decide_observed(Entry::WeaponPower, input, native, |input| input.score(), |input| format!("\"{input:?}\"")).total()
}

pub(crate) fn launcher_power(
    input: impl FnOnce() -> power::LauncherPower,
    native: impl FnOnce() -> power::LauncherScore,
) -> i32 {
    decide_observed(Entry::LauncherPower, input, native, |input| input.score(), |input| format!("\"{input:?}\"")).total()
}

pub(crate) fn mobility_power(
    input: impl FnOnce() -> power::MobilityPower,
    native: impl FnOnce() -> power::MobilityScore,
) -> i32 {
    decide_observed(Entry::MobilityPower, input, native, |input| input.score(), |input| format!("\"{input:?}\"")).total()
}

pub(crate) fn attribute_power(
    input: power::AttributePower,
    native: fn(power::AttributePower) -> power::AttributeScore,
) -> i32 {
    decide_with_native(
        Entry::AttributePower,
        || native(input),
        || input.score(),
        || format!("\"{input:?}\""),
    ).total()
}

pub(crate) fn equipment_flags(
    input: impl FnOnce() -> power::EquipmentFlags,
    native: impl FnOnce() -> power::EquipmentFlagScore,
) -> i32 {
    decide_observed(Entry::EquipmentFlags, input, native, |input| input.score(), |input| format!("\"{input:?}\"")).total()
}

pub(crate) fn activation_power(
    ids: &crate::borg_item_activation::ActivationIds,
    class: equipment_details::ScoringClass,
    level: i32,
    counts: &[i32],
    native: impl FnOnce() -> i32,
) -> i32 {
    decide_with_native(
        Entry::ActivationPower,
        native,
        || equipment_details::activation_power(ids, class, level, counts),
        || format!("\"class={class:?} level={level} counts={counts:?}\""),
    )
}

pub(crate) fn equipment_protection(
    input: equipment_details::EquipmentProtection,
    native: fn(equipment_details::EquipmentProtection) -> equipment_details::EquipmentProtectionScore,
) -> i32 {
    decide_with_native(
        Entry::EquipmentProtection,
        || native(input),
        || input.score(),
        || format!("\"{input:?}\""),
    ).total()
}

pub(crate) fn inventory_supplies(
    input: impl FnOnce() -> inventory_power::InventorySupplies,
    native: impl FnOnce() -> inventory_power::SupplyScore,
) -> i32 {
    decide_observed(Entry::InventorySupplies, input, native, |input| input.score(), |input| format!("\"{input:?}\"")).total()
}

pub(crate) fn inventory_stats(
    input: inventory_valuation::StatPower,
    native: fn(inventory_valuation::StatPower) -> i32,
) -> i32 {
    decide_with_native(Entry::InventoryStats, || native(input), || input.score(), || format!("\"{input:?}\""))
}

pub(crate) fn inventory_utility(
    input: inventory_valuation::PackUtility,
    native: fn(inventory_valuation::PackUtility) -> i32,
) -> i32 {
    decide_with_native(Entry::InventoryUtility, || native(input), || input.score(), || format!("\"{input:?}\""))
}

pub(crate) fn digger_power(
    input: inventory_valuation::DiggerPower,
    native: fn(inventory_valuation::DiggerPower) -> i32,
) -> i32 {
    decide_with_native(Entry::DiggerPower, || native(input), || input.score(), || format!("\"{input:?}\""))
}

pub(crate) fn book_power(
    input: inventory_valuation::BookPower<'_>,
    native: fn(inventory_valuation::BookPower<'_>) -> i32,
) -> i32 {
    decide_with_native(Entry::BookPower, || native(input), || input.score(), || format!("\"{input:?}\""))
}

pub(crate) fn pack_encumbrance(
    input: inventory_valuation::Encumbrance,
    native: fn(inventory_valuation::Encumbrance) -> i32,
) -> i32 {
    decide_with_native(Entry::PackEncumbrance, || native(input), || input.score(), || format!("\"{input:?}\""))
}

pub(crate) fn formula_adjustments(
    input: inventory_valuation::FormulaAdjustments,
    native: fn(inventory_valuation::FormulaAdjustments) -> i32,
) -> i32 {
    decide_with_native(Entry::FormulaAdjustments, || native(input), || input.score(), || format!("\"{input:?}\""))
}

pub(crate) fn home_equipment(
    input: home_power::HomeEquipment<'_>,
    native: fn(home_power::HomeEquipment<'_>) -> i32,
) -> i32 {
    decide_with_native(Entry::HomeEquipment, || native(input), || input.score(), || format!("\"{input:?}\""))
}

pub(crate) fn home_inventory(
    input: home_power::HomeInventory<'_>,
    native: fn(home_power::HomeInventory<'_>) -> i32,
) -> i32 {
    decide_with_native(Entry::HomeInventory, || native(input), || input.score(), || format!("\"{input:?}\""))
}

pub(crate) fn bounce(
    input: dungeon_checks::Bounce,
    native: fn(dungeon_checks::Bounce) -> dungeon_checks::BounceResponse,
) -> dungeon_checks::BounceResponse {
    decide_with_native(Entry::Bounce, || native(input), || input.response(), || format!("\"{input:?}\""))
}

pub(crate) fn breeders(
    input: dungeon_checks::Breeders,
    native: fn(dungeon_checks::Breeders) -> dungeon_checks::BreederResponse,
) -> dungeon_checks::BreederResponse {
    decide_with_native(Entry::Breeders, || native(input), || input.response(), || format!("\"{input:?}\""))
}

pub(crate) fn dungeon_guard(
    input: dungeon_checks::DungeonGuard,
    native: fn(dungeon_checks::DungeonGuard) -> bool,
) -> bool {
    decide_with_native(Entry::DungeonGuard, || native(input), || input.applies(), || format!("\"{input:?}\""))
}

pub(crate) fn money_rest_turns(level: i32, native: fn(i32) -> i32) -> i32 {
    decide_with_native(Entry::MoneyRest, || native(level), || dungeon_checks::money_rest_turns(level), || format!("{level}"))
}

pub(crate) fn money_movement(
    input: dungeon_checks::MoneyMovement,
    native: fn(dungeon_checks::MoneyMovement) -> bool,
) -> bool {
    decide_with_native(Entry::MoneyMovement, || native(input), || input.applies(), || format!("\"{input:?}\""))
}

pub(crate) fn excavation_plan(
    native: fn() -> dungeon_checks::ExcavationPlan,
) -> dungeon_checks::ExcavationPlan {
    decide_with_native(Entry::ExcavationPlan, native, dungeon_checks::ExcavationPlan::choose, || "null".into())
}

pub(crate) fn swap_value<'a>(input: impl FnOnce() -> swap_power::SwapPower<'a>, native: impl FnOnce() -> i32) -> i32 {
    decide_observed(Entry::SwapValue, input, native, |input| input.score(), |input| format!("\"{input:?}\""))
}

pub(crate) fn swap_preferred(
    input: swap_power::SwapPreference,
    native: fn(swap_power::SwapPreference) -> bool,
) -> bool {
    decide_with_native(Entry::SwapPreference, || native(input), || input.preferred(), || format!("\"{input:?}\""))
}

pub(crate) fn swap_check(
    input: swap_power::SwapCheck,
    native: fn(swap_power::SwapCheck) -> bool,
) -> bool {
    decide_with_native(Entry::SwapCheck, || native(input), || input.applies(), || format!("\"{input:?}\""))
}

pub(crate) fn swap_enchant(
    input: swap_power::SwapEnchant,
    native: fn(swap_power::SwapEnchant) -> i32,
) -> i32 {
    decide_with_native(Entry::SwapEnchant, || native(input), || input.target(), || format!("\"{input:?}\""))
}

pub(crate) fn shop_urgency(
    input: shop_route::ShopNeeds,
    native: fn(shop_route::ShopNeeds) -> shop_route::ShopUrgency,
) -> shop_route::ShopUrgency {
    decide_with_native(Entry::ShopUrgency, || native(input), || input.urgency(), || format!("\"{input:?}\""))
}

pub(crate) fn shop_guard(
    input: shop_route::ShopGuard,
    native: fn(shop_route::ShopGuard) -> bool,
) -> bool {
    decide_with_native(Entry::ShopGuard, || native(input), || input.applies(), || format!("\"{input:?}\""))
}

pub(crate) fn shop_plan(
    input: shop_route::ShopPhase,
    native: fn(shop_route::ShopPhase) -> shop_route::ShopPlan,
) -> shop_route::ShopPlan {
    decide_with_native(Entry::ShopPlan, || native(input), || input.plan(), || format!("\"{input:?}\""))
}

pub(crate) fn sell_greed(input: sell_count::SellGreed, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::SellGreed, native, || input.threshold(), || format!("\"{input:?}\""))
}

pub(crate) fn disposal_check(input: disposal::DisposalCheck, native: fn(disposal::DisposalCheck) -> bool) -> bool {
    decide_with_native(Entry::DisposalCheck, || native(input), || input.applies(), || format!("\"{input:?}\""))
}

pub(crate) fn disposal_value(input: disposal::DisposalValue, native: fn(disposal::DisposalValue) -> i32) -> i32 {
    decide_with_native(Entry::DisposalValue, || native(input), || input.score(), || format!("\"{input:?}\""))
}

pub(crate) fn use_check(input: use_items::UseCheck, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::UseCheck, native, || input.applies(), || format!("\"{input:?}\""))
}

pub(crate) fn use_order(native: impl FnOnce() -> use_items::UseOrder) -> use_items::UseOrder {
    decide_with_native(Entry::UseOrder, native, use_items::utility_order, || "null".into())
}

pub(crate) fn magic_play_check(input: magic_play::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::MagicPlayCheck, native, || input.applies(), || format!("\"{input:?}\""))
}

pub(crate) fn magic_test_prompt(
    effect: u32, aims: bool, native: impl FnOnce() -> magic_play::TestPrompt,
) -> magic_play::TestPrompt {
    decide_with_native(Entry::MagicTestPrompt, native, || magic_play::test_prompt(effect, aims), || {
        format!("{{\"effect\":{effect},\"aims\":{aims}}}")
    })
}

pub(crate) fn floor_item_check(input: floor_items::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::FloorItemCheck, native, || input.allowed(), || format!("\"{input:?}\""))
}

pub(crate) fn floor_item_stair(input: floor_items::StairChoice, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::FloorItemStair, native, || input.preferred(), || format!("\"{input:?}\""))
}

pub(crate) fn floor_item_capacity(slot_size: i32, fast_shots: bool, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::FloorItemCapacity, native, || floor_items::quiver_capacity(slot_size, fast_shots), || format!("{{\"slot_size\":{slot_size},\"fast_shots\":{fast_shots}}}"))
}

pub(crate) fn floor_item_flow(purpose: floor_items::Purpose, viewable: bool, native: impl FnOnce() -> floor_items::Flow) -> floor_items::Flow {
    decide_with_native(Entry::FloorItemFlow, native, || purpose.flow(viewable), || format!("\"{purpose:?} viewable={viewable}\""))
}

pub(crate) fn exploration_leash(input: navigation::ExplorationLeash, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::ExplorationLeash, native, || input.distance(), || format!("\"{input:?}\""))
}

pub(crate) fn route_leash(input: navigation::RouteLeash, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::RouteLeash, native, || input.applies(), || format!("\"{input:?}\""))
}

pub(crate) fn stair_prep_order(native: impl FnOnce() -> stair_prep::PrepOrder) -> stair_prep::PrepOrder {
    decide_with_native(Entry::StairPrepOrder, native, stair_prep::order, || "null".into())
}

pub(crate) fn stair_prep_check(input: stair_prep::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::StairPrepCheck, native, || input.eligible(), || format!("\"{input:?}\""))
}

pub(crate) fn stair_prep_failure(native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::StairPrepFailure, native, || stair_prep::FAILURE, || "null".into())
}

pub(crate) fn stair_prep_spells(prep: stair_prep::Prep, native: impl FnOnce() -> stair_prep::Spells) -> stair_prep::Spells {
    decide_with_native(Entry::StairPrepSpells, native, || prep.spells(), || format!("\"{prep:?}\""))
}

pub(crate) fn stair_prep_rest(prep: stair_prep::Prep, native: impl FnOnce() -> permanent_buffs::Rest) -> permanent_buffs::Rest {
    decide_with_native(Entry::StairPrepRest, native, || prep.rest(), || format!("\"{prep:?}\""))
}

pub(crate) fn monster_aim_check(input: monster_aim::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::MonsterAimCheck, native, || input.allowed(), || format!("\"{input:?}\""))
}

pub(crate) fn monster_aim_sources(native: impl FnOnce() -> monster_aim::Sources) -> monster_aim::Sources {
    decide_with_native(Entry::MonsterAimSources, native, monster_aim::sources, || "null".into())
}

pub(crate) fn monster_aim_offsets(native: impl FnOnce() -> monster_aim::Offsets) -> monster_aim::Offsets {
    decide_with_native(Entry::MonsterAimOffsets, native, monster_aim::offsets, || "null".into())
}

pub(crate) fn monster_dig_check(input: monster_dig::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::MonsterDigCheck, native, || input.allowed(), || format!("\"{input:?}\""))
}

pub(crate) fn monster_dig_sources(native: impl FnOnce() -> monster_dig::Sources) -> monster_dig::Sources {
    decide_with_native(Entry::MonsterDigSources, native, monster_dig::sources, || "null".into())
}

pub(crate) fn monster_dig_placements(native: impl FnOnce() -> monster_dig::Placements) -> monster_dig::Placements {
    decide_with_native(Entry::MonsterDigPlacements, native, monster_dig::placements, || "null".into())
}

pub(crate) fn monster_dig_rank(input: monster_dig::DistanceRank, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::MonsterDigRank, native, || input.preferred(), || format!("\"{input:?}\""))
}

pub(crate) fn monster_dig_range(route: monster_dig::Route, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::MonsterDigRange, native, || monster_dig::range(route), || format!("\"{route:?}\""))
}

pub(crate) fn dark_target(feature: u32, native: impl FnOnce() -> dark_flow::Target) -> dark_flow::Target {
    decide_with_native(Entry::DarkTarget, native, || dark_flow::target(feature), || feature.to_string())
}

pub(crate) fn dark_check(input: dark_flow::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::DarkCheck, native, || input.allowed(), || format!("\"{input:?}\""))
}

pub(crate) fn dark_clumsy(physical: i32, magical: i32, level: i32, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::DarkClumsy, native, || dark_flow::clumsy(physical, magical, level), || format!("{{\"physical\":{physical},\"magical\":{magical},\"level\":{level}}}"))
}

pub(crate) fn dark_methods(near: bool, native: impl FnOnce() -> dark_flow::Methods) -> dark_flow::Methods {
    decide_with_native(Entry::DarkMethods, native, || dark_flow::methods(near), || near.to_string())
}

pub(crate) fn dark_extent(input: dark_flow::Extent, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::DarkExtent, native, || input.distance(), || format!("\"{input:?}\""))
}

pub(crate) fn terrain_flow_check(input: terrain_flow::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::TerrainFlowCheck, native, || input.allowed(), || format!("\"{input:?}\""))
}

pub(crate) fn terrain_flow_rock(twitch: i32, native: impl FnOnce() -> u8) -> u8 {
    decide_with_native(Entry::TerrainFlowRock, native, || terrain_flow::minimum_vein(twitch), || twitch.to_string())
}

pub(crate) fn terrain_flow_plan(route: terrain_flow::Route, nearness: i32, viewable: bool, native: impl FnOnce() -> terrain_flow::Plan) -> terrain_flow::Plan {
    decide_with_native(Entry::TerrainFlowPlan, native, || route.plan(nearness, viewable), || format!("\"{route:?} {nearness} {viewable}\""))
}

pub(crate) fn recovery_flow_check(input: recovery_flow::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::RecoveryFlowCheck, native, || input.allowed(), || format!("\"{input:?}\""))
}

pub(crate) fn recovery_flow_shapes(native: impl FnOnce() -> recovery_flow::Shapes) -> recovery_flow::Shapes {
    decide_with_native(Entry::RecoveryFlowShapes, native, recovery_flow::shapes, || "null".into())
}

pub(crate) fn recovery_flow_radius(native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::RecoveryFlowRadius, native, || recovery_flow::SCAN_RADIUS, || "null".into())
}

pub(crate) fn secret_door_check(input: secret_door_flow::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::SecretDoorCheck, native, || input.allowed(), || format!("\"{input:?}\""))
}

pub(crate) fn secret_door_evidence(near: [secret_door_flow::Grid; 8], native: impl FnOnce() -> secret_door_flow::Evidence) -> secret_door_flow::Evidence {
    decide_with_native(Entry::SecretDoorEvidence, native, || secret_door_flow::evidence(near), || format!("\"{near:?}\""))
}

pub(crate) fn secret_door_value(input: secret_door_flow::SearchScore, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::SecretDoorValue, native, || input.value(), || format!("\"{input:?}\""))
}

pub(crate) fn secret_door_count(count: u8, native: impl FnOnce() -> u8) -> u8 {
    decide_with_native(Entry::SecretDoorCount, native, || secret_door_flow::next_search_count(count), || count.to_string())
}

pub(crate) fn rest_safety_check(input: rest_safety::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::RestSafetyCheck, native, || input.allowed(), || format!("\"{input:?}\""))
}

pub(crate) fn twitchy_methods(native: impl FnOnce() -> twitchy::Methods) -> twitchy::Methods {
    decide_with_native(Entry::TwitchyMethods, native, twitchy::methods, || "null".into())
}

pub(crate) fn twitchy_draw(direction: i32, remaining: i32, native: impl FnOnce() -> twitchy::Draw) -> twitchy::Draw {
    decide_with_native(Entry::TwitchyDraw, native, || twitchy::draw(direction, remaining), || format!("{{\"direction\":{direction},\"remaining\":{remaining}}}"))
}

pub(crate) fn twitchy_cell(input: twitchy::Cell, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::TwitchyCell, native, || input.passable(), || format!("\"{input:?}\""))
}

pub(crate) fn twitchy_move(direction: i32, afraid: bool, boxed: bool, native: impl FnOnce() -> twitchy::Move) -> twitchy::Move {
    decide_with_native(Entry::TwitchyMove, native, || twitchy::movement(direction, afraid, boxed), || format!("{{\"direction\":{direction},\"afraid\":{afraid},\"boxed\":{boxed}}}"))
}

pub(crate) fn glyph_flow_check(input: glyph_flow::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::GlyphFlowCheck, native, || input.applies(), || format!("\"{input:?}\""))
}

pub(crate) fn glyph_center(input: glyph_flow::Center, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::GlyphCenter, native, || input.value(), || format!("\"{input:?}\""))
}

pub(crate) fn glyph_rim(cost: i32, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::GlyphRim, native, || glyph_flow::rim_value(cost), || cost.to_string())
}

pub(crate) fn glyph_methods(native: impl FnOnce() -> glyph_flow::Methods) -> glyph_flow::Methods {
    decide_with_native(Entry::GlyphMethods, native, glyph_flow::methods, || "null".into())
}

pub(crate) fn local_direction(input: local_navigation::DirectionInput, native: impl FnOnce() -> local_navigation::Directions) -> local_navigation::Directions {
    decide_with_native(Entry::LocalDirection, native, || input.directions(), || format!("\"{input:?}\""))
}

pub(crate) fn local_shop_entry(x: i32, y: i32, player_x: i32, player_y: i32, native: impl FnOnce() -> local_navigation::ShopEntry) -> local_navigation::ShopEntry {
    decide_with_native(Entry::LocalShopEntry, native, || local_navigation::shop_entry(x, y, player_x, player_y), || format!("{{\"x\":{x},\"y\":{y},\"player_x\":{player_x},\"player_y\":{player_y}}}"))
}

pub(crate) fn monster_pursuit_check(input: monster_pursuit::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::MonsterPursuitCheck, native, || input.allowed(), || format!("\"{input:?}\""))
}

pub(crate) fn monster_pursuit_stair(best: i32, distance: i32, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::MonsterPursuitStair, native, || monster_pursuit::closer_stair(best, distance), || format!("{{\"best\":{best},\"distance\":{distance}}}"))
}

pub(crate) fn monster_pursuit_hall_check(input: monster_pursuit::HallCheck, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::MonsterPursuitHallCheck, native, || input.applies(), || format!("\"{input:?}\""))
}

pub(crate) fn monster_pursuit_hall_step(state: monster_pursuit::HallState, step: monster_pursuit::HallStep, native: impl FnOnce() -> monster_pursuit::HallState) -> monster_pursuit::HallState {
    decide_with_native(Entry::MonsterPursuitHallStep, native, || state.next(step), || format!("\"{state:?} {step:?}\""))
}

pub(crate) fn buff_order(native: impl FnOnce() -> permanent_buffs::BuffOrder) -> permanent_buffs::BuffOrder {
    decide_with_native(Entry::BuffOrder, native, permanent_buffs::order, || "null".into())
}

pub(crate) fn resistance_activation_order(native: impl FnOnce() -> permanent_buffs::ResistanceOrder) -> permanent_buffs::ResistanceOrder {
    decide_with_native(Entry::ResistanceActivationOrder, native, permanent_buffs::resistance_order, || "null".into())
}

pub(crate) fn buff_gate(input: permanent_buffs::Gate, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::BuffGate, native, || input.eligible(), || format!("\"{input:?}\""))
}

pub(crate) fn buff_allowed_failure(input: permanent_buffs::Threat, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::BuffFailure, native, || input.allowed_failure(), || format!("\"{input:?}\""))
}

pub(crate) fn buff_preferred(best: i32, candidate: permanent_buffs::Choice, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::BuffPreference, native, || permanent_buffs::preferred(best, candidate), || format!("{{\"best\":{best},\"candidate\":{candidate}}}"))
}

pub(crate) fn buff_result(buff: permanent_buffs::Buff, phase: permanent_buffs::Phase, native: impl FnOnce() -> permanent_buffs::Result) -> permanent_buffs::Result {
    decide_with_native(Entry::BuffResult, native, || buff.result(phase), || format!("\"{buff:?} {phase:?}\""))
}

pub(crate) fn decurse_eligibility(input: decurse::Eligibility, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::DecurseEligibility, native, || input.applies(), || format!("\"{input:?}\""))
}

pub(crate) fn decurse_methods(phase: decurse::Phase, native: impl FnOnce() -> decurse::Methods) -> decurse::Methods {
    decide_with_native(Entry::DecurseMethods, native, decurse::methods, || format!("\"{phase:?}\""))
}

pub(crate) fn decurse_target(input: decurse::Request, native: impl FnOnce() -> decurse::Target) -> decurse::Target {
    decide_with_native(Entry::DecurseTarget, native, || input.target(), || format!("\"{input:?}\""))
}

pub(crate) fn maintenance_check(input: item_maintenance::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::MaintenanceCheck, native, || input.applies(), || format!("\"{input:?}\""))
}

pub(crate) fn identify_score(input: item_maintenance::IdentifyScore, native: fn(item_maintenance::IdentifyScore) -> i32) -> i32 {
    decide_with_native(Entry::IdentifyScore, || native(input), || input.score(), || format!("\"{input:?}\""))
}

pub(crate) fn maintenance_plan(stage: item_maintenance::Stage, native: impl FnOnce() -> item_maintenance::Plan) -> item_maintenance::Plan {
    decide_with_native(Entry::MaintenancePlan, native, || stage.plan(), || format!("\"{stage:?}\""))
}

pub(crate) fn use_plan(
    stage: use_items::UseStage,
    native: fn(use_items::UseStage) -> use_items::UsePlan,
) -> use_items::UsePlan {
    decide_with_native(Entry::UsePlan, || native(stage), || stage.plan(), || format!("\"{stage:?}\""))
}

pub(crate) fn cleanup_check(input: cleanup::CleanupCheck, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::CleanupCheck, native, || input.applies(), || format!("\"{input:?}\""))
}

pub(crate) fn quiver_capacity(stack_limit: i32, slots: i32, martial: bool, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::QuiverCapacity, native, || cleanup::quiver_capacity(stack_limit, slots, martial),
        || format!("[{stack_limit},{slots},{martial}]"))
}

pub(crate) fn removal_preference(after: i32, baseline: i32, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::RemovalPreference, native, || cleanup::accepts_removal(after, baseline),
        || format!("[{after},{baseline}]"))
}

pub(crate) fn disposal_rank(input: disposal::DisposalCheck, native: fn(disposal::DisposalCheck) -> bool) -> bool {
    decide_with_native(Entry::DisposalRank, || native(input), || input.applies(), || format!("\"{input:?}\""))
}

pub(crate) fn junk_guard(input: junk::JunkGuard, native: fn(junk::JunkGuard) -> bool) -> bool {
    decide_with_native(Entry::JunkGuard, || native(input), || input.applies(), || format!("\"{input:?}\""))
}

pub(crate) fn junk_value(input: junk::JunkValue, native: fn(junk::JunkValue) -> i32) -> i32 {
    decide_with_native(Entry::JunkValue, || native(input), || input.score(), || format!("\"{input:?}\""))
}

pub(crate) fn junk_preference(after: i32, best: i32, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(
        Entry::JunkPreference, native, || junk::prefers_trial(after, best),
        || format!("[{after},{best}]"),
    )
}

pub(crate) fn sell_count_check(
    input: sell_count::SellCountCheck,
    native: fn(sell_count::SellCountCheck) -> bool,
) -> bool {
    decide_with_native(Entry::SellCountCheck, || native(input), || input.applies(), || format!("\"{input:?}\""))
}

pub(crate) fn stair_leash(
    input: navigation::StairLeash,
    native: fn(navigation::StairLeash) -> navigation::LeashDecision,
) -> navigation::LeashDecision {
    decide_with_native(Entry::StairLeash, || native(input), || input.decision(), || format!("\"{input:?}\""))
}

pub(crate) fn recall_wait(input: navigation::RecallWait, native: fn(navigation::RecallWait) -> bool) -> bool {
    decide_with_native(Entry::RecallWait, || native(input), || input.should_wait(), || format!("\"{input:?}\""))
}

pub(crate) fn direct_grid(
    path: navigation::DirectPath,
    distance: i32,
    native: fn(navigation::DirectPath, i32) -> navigation::DirectGrid,
) -> navigation::DirectGrid {
    decide_with_native(Entry::DirectGrid, || native(path, distance), || path.grid(distance), || {
        format!("{{\"path\":\"{path:?}\",\"distance\":{distance}}}")
    })
}

pub(crate) fn caution_move(
    step: caution::CautionStep,
    native: fn(caution::CautionStep) -> caution::MovePlan,
) -> caution::MovePlan {
    decide_with_native(
        Entry::CautionMove,
        || native(step),
        || step.plan(),
        || format!("{{\"step\":\"{step:?}\"}}"),
    )
}

pub(crate) fn critical_escape_plan(native: fn() -> escape::CriticalEscapePlan) -> escape::CriticalEscapePlan {
    decide_with_native(Entry::CriticalEscape, native, escape::CriticalEscapePlan::new, || "null".into())
}

pub(crate) fn standard_escape_plan<const N: usize>(
    stage: escape::StandardEscapeStage,
    allow_fail: i32,
    native: fn(i32) -> escape::StandardEscapePlan<N>,
    policy: fn(i32) -> escape::StandardEscapePlan<N>,
) -> escape::StandardEscapePlan<N> {
    decide_with_native(Entry::StandardEscape, || native(allow_fail), || policy(allow_fail), || {
        format!("{{\"stage\":\"{stage:?}\",\"allow_fail\":{allow_fail}}}")
    })
}

pub(crate) fn emergency_plan(native: fn() -> escape::EmergencyPlan) -> escape::EmergencyPlan {
    decide_with_native(Entry::EmergencyEscape, native, escape::EmergencyPlan::new, || "null".into())
}

pub(crate) fn combat_healing(
    input: recovery::CombatHealing,
    native: fn(recovery::CombatHealing) -> recovery::HealingAmounts,
) -> recovery::HealingAmounts {
    decide_with_native(Entry::CombatHealing, || native(input), || input.amounts(), || format!("\"{input:?}\""))
}

pub(crate) fn combat_healing_roll(
    input: recovery::CombatHealingRoll,
    native: fn(recovery::CombatHealingRoll) -> bool,
) -> bool {
    decide_with_native(Entry::CombatHealingRoll, || native(input), || input.defer(), || format!("\"{input:?}\""))
}

pub(crate) fn rest_needed(
    need: recovery::RestNeed,
    native: fn(recovery::RestNeed) -> bool,
) -> bool {
    decide_with_native(Entry::RestNeed, || native(need), || need.needs_rest(), || {
        format!(
            "{{\"resource\":\"{:?}\",\"current\":{},\"maximum\":{}}}",
            need.resource, need.current, need.maximum
        )
    })
}

pub(crate) fn combat_cure(
    cure: recovery::cures::CombatCure,
    native: fn(recovery::cures::CombatCure) -> recovery::cures::CombatCurePlan,
) -> recovery::cures::CombatCurePlan {
    decide_with_native(Entry::CombatCure, || native(cure), || cure.plan(), || format!("\"{cure:?}\""))
}

pub(crate) fn cheap_recovery(
    native: fn() -> recovery::cures::CheapPlan,
) -> recovery::cures::CheapPlan {
    decide_with_native(Entry::CheapRecovery, native, recovery::cures::CheapPlan::new, || "null".into())
}

pub(crate) fn later_recovery(
    native: fn() -> recovery::cures::LaterPlan,
) -> recovery::cures::LaterPlan {
    decide_with_native(Entry::LaterRecovery, native, recovery::cures::LaterPlan::new, || "null".into())
}

pub(crate) fn reduced_blow(
    input: assessment::BlowDamage,
    native: fn(assessment::BlowDamage) -> i32,
) -> i32 {
    decide_with_native(Entry::ReducedBlow, || native(input), || input.reduced(), || {
        format!(
            "{{\"score\":{},\"damage_reduction\":{}}}",
            input.score, input.damage_reduction
        )
    })
}

pub(crate) fn blow_hit_chance(
    input: assessment::BlowHit,
    native: fn(assessment::BlowHit) -> i32,
) -> i32 {
    decide_with_native(Entry::BlowHitChance, || native(input), || input.chance(), || {
        format!(
            "{{\"armor\":{},\"level\":{},\"power\":{},\"rule\":\"{:?}\"}}",
            input.armor, input.level, input.power, input.rule
        )
    })
}

pub(crate) fn elemental_blow(
    input: assessment::ElementalBlow,
    native: fn(assessment::ElementalBlow) -> i32,
) -> i32 {
    decide_with_native(Entry::ElementalBlow, || native(input), || input.score(), || {
        format!(
            "{{\"element\":\"{:?}\",\"damage\":{},\"resistant\":{},\"temporary_resistance\":{},\"vulnerable\":{},\"protected_from_evil\":{}}}",
            input.element, input.damage, input.defense.resistant, input.defense.temporary_resistance,
            input.defense.vulnerable, input.protected_from_evil
        )
    })
}

pub(crate) fn status_blow(
    input: assessment::StatusBlow,
    native: fn(assessment::StatusBlow) -> i32,
) -> i32 {
    decide_with_native(Entry::StatusBlow, || native(input), || input.score(), || {
        format!(
            "{{\"status\":\"{:?}\",\"damage\":{},\"protected_from_evil\":{}}}",
            input.status, input.damage, input.protected_from_evil
        )
    })
}

pub(crate) fn loss_blow(
    input: assessment::LossBlow,
    native: fn(assessment::LossBlow) -> i32,
) -> i32 {
    decide_with_native(Entry::LossBlow, || native(input), || input.score(), || {
        format!(
            "{{\"loss\":\"{:?}\",\"damage\":{},\"protected_from_evil\":{}}}",
            input.loss, input.damage, input.protected_from_evil
        )
    })
}

pub(crate) fn blow_armor(
    input: assessment::BlowArmor,
    native: fn(assessment::BlowArmor) -> i16,
) -> i16 {
    decide_with_native(Entry::BlowArmor, || native(input), || input.effective(), || {
        format!("{{\"armor\":{},\"shielded\":{}}}", input.armor, input.shielded)
    })
}

pub(crate) fn impact_blow(
    input: assessment::ImpactBlow,
    native: fn(assessment::ImpactBlow) -> assessment::DamageThreat,
) -> assessment::DamageThreat {
    decide_with_native(Entry::ImpactBlow, || native(input), || input.score(), || {
        format!(
            "{{\"kind\":\"{:?}\",\"dice\":{},\"sides\":{},\"protected_from_evil\":{}}}",
            input.kind, input.dice, input.sides, input.protected_from_evil
        )
    })
}

pub(crate) fn elemental_spell(
    input: assessment::ElementalSpell,
    native: fn(assessment::ElementalSpell) -> assessment::DamageThreat,
) -> assessment::DamageThreat {
    decide_with_native(Entry::ElementalSpell, || native(input), || input.score(), || {
        format!(
            "{{\"element\":\"{:?}\",\"delivery\":\"{:?}\",\"defense\":\"{:?}\"}}",
            input.element, input.delivery, input.defense
        )
    })
}

pub(crate) fn summon_threat(
    input: assessment::SummonThreat,
    native: fn(assessment::SummonThreat) -> i32,
) -> i32 {
    decide_with_native(Entry::SummonThreat, || native(input), || input.fear(), || {
        format!(
            "{{\"kind\":\"{:?}\",\"power\":{},\"safe_spots\":{},\"protected_from_evil\":{},\"warded\":{},\"near_unique\":{},\"unique_summoner\":{}}}",
            input.kind, input.power, input.safe_spots, input.protected_from_evil, input.warded,
            input.near_unique, input.unique_summoner
        )
    })
}

pub(crate) fn spell_effect_threat(
    input: assessment::SpellEffectThreat,
    native: fn(assessment::SpellEffectThreat) -> i32,
) -> i32 {
    decide_with_native(Entry::SpellEffectThreat, || native(input), || input.score(), || {
        format!(
            "{{\"damage\":{},\"fear\":{},\"max_depth\":{}}}",
            input.damage, input.fear, input.max_depth
        )
    })
}

pub(crate) fn spell_mean(
    input: assessment::SpellMean,
    native: fn(assessment::SpellMean) -> i32,
) -> i32 {
    decide_with_native(Entry::SpellMean, || native(input), || input.score(), || {
        format!(
            "{{\"total\":{},\"damage_reduction\":{},\"sheltered\":{},\"count\":{}}}",
            input.total, input.damage_reduction, input.sheltered, input.count
        )
    })
}

pub(crate) fn spell_score(
    input: assessment::SpellScore,
    native: fn(assessment::SpellScore) -> i32,
) -> i32 {
    decide_with_native(Entry::SpellScore, || native(input), || input.score(), || {
        format!("{{\"mean\":{},\"peak\":\"{:?}\"}}", input.mean, input.peak)
    })
}

pub(crate) fn utility_spell(
    input: assessment::UtilitySpell,
    native: fn(assessment::UtilitySpell) -> assessment::DamageThreat,
) -> assessment::DamageThreat {
    decide_with_native(Entry::UtilitySpell, || native(input), || input.score(), || {
        format!("{{\"spell\":\"{input:?}\"}}")
    })
}

pub(crate) fn breath_threat(
    input: assessment::BreathThreat,
    native: fn(assessment::BreathThreat) -> assessment::DamageThreat,
) -> assessment::DamageThreat {
    decide_with_native(Entry::BreathThreat, || native(input), || input.score(), || {
        format!("{{\"kind\":\"{:?}\",\"hp\":{}}}", input.kind, input.hp)
    })
}

pub(crate) fn special_spell_threat(
    input: assessment::SpecialSpellThreat,
    native: fn(assessment::SpecialSpellThreat) -> assessment::DamageThreat,
) -> assessment::DamageThreat {
    decide_with_native(Entry::SpecialSpellThreat, || native(input), || input.score(), || {
        format!("{{\"spell\":\"{:?}\",\"power\":{}}}", input.spell, input.power)
    })
}

pub(crate) fn stair_rule(
    input: caution::StairRule,
    native: fn(caution::StairRule) -> caution::StairChange,
) -> caution::StairChange {
    decide_with_native(Entry::StairRule, || native(input), || input.change(), || {
        format!("{{\"rule\":\"{input:?}\"}}")
    })
}

pub(crate) fn back_away_danger(
    input: caution::BackAwayDanger,
    native: fn(caution::BackAwayDanger) -> bool,
) -> bool {
    decide_with_native(Entry::BackAwayDanger, || native(input), || input.accept(), || {
        format!(
            "{{\"danger\":{},\"avoidance\":{},\"best_danger\":{},\"max_level\":\"{:?}\"}}",
            input.danger, input.avoidance, input.best_danger, input.max_level
        )
    })
}

pub(crate) fn back_away_tie(
    input: caution::BackAwayTie,
    native: fn(caution::BackAwayTie) -> bool,
) -> bool {
    decide_with_native(Entry::BackAwayTie, || native(input), || input.accept(), || {
        format!(
            "{{\"recovering\":{},\"best_freedom\":{},\"freedom\":{},\"depth\":\"{:?}\"}}",
            input.recovering, input.best_freedom, input.freedom, input.depth
        )
    })
}

// Called by the build-only borgh adapter. Normal gameplay never opens a
// receipt. The per-process counters also cover multiple lives in one run.
#[allow(dead_code)]
pub(crate) fn write_receipt(summary: Option<&Path>) -> io::Result<()> {
    let mode = Mode::selected();
    if !mode.observes() {
        return Ok(());
    }
    let summary = summary.ok_or_else(|| io::Error::other("BORG_SHADOW requires -summary"))?;
    let path = summary.with_file_name("track-r.json");
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    let audits = AUDITS.lock().unwrap();
    writeln!(
        file,
        "{{\"schema\":\"borg-rs/track-r@2\",\"mode\":\"{}\",\"entries\":{{",
        mode.label(),
    )?;
    for (index, entry) in ENTRIES.iter().enumerate() {
        if index != 0 {
            writeln!(file, ",")?;
        }
        write!(file, "\"{}\":", entry.name())?;
        audits[*entry as usize].write(&mut file)?;
    }
    if mode == Mode::Full {
        writeln!(file, "}},\"legacy_policy_callbacks\":0}}")?;
    } else {
        writeln!(file, "}}}}")?;
    }

    let path = summary.with_file_name("track-r-effects.jsonl");
    let mut trace = BufWriter::new(OpenOptions::new().write(true).create_new(true).open(path)?);
    for effect in EFFECTS.lock().unwrap().iter() {
        effect.write(&mut trace)?;
    }
    trace.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mismatch_counts_and_controls_which_result_is_used() {
        let mut audit = Audit::new();
        assert!(audit.compare(Mode::Check, Entry::WallLike, true, false, || "21".into()));
        assert!(!audit.compare(Mode::Switch, Entry::WallLike, true, false, || "16".into()));
        assert!(audit.compare(Mode::Switch, Entry::WallLike, true, true, || unreachable!()));
        assert_eq!((audit.calls, audit.mismatches), (3, 2));
        assert_eq!(
            audit.first.as_deref(),
            Some("{\"input\":21,\"native\":true,\"candidate\":false}"),
        );

        let mut scores = Audit::new();
        assert_eq!(scores.compare(Mode::Switch, Entry::GridDanger, 2000, 2001, || "5000".into()), 2001);
        assert_eq!(
            scores.first.as_deref(),
            Some("{\"input\":5000,\"native\":2000,\"candidate\":2001}"),
        );
    }
}


pub(crate) fn shoot_scoot_check(input: shoot_scoot::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::ShootScootCheck, native, || input.allowed(), || format!("\"{input:?}\""))
}


pub(crate) fn light_upkeep(input: light_equipment::Light, native: impl FnOnce() -> light_equipment::Upkeep) -> light_equipment::Upkeep {
    decide_with_native(Entry::LightUpkeep, native, || input.upkeep(), || format!("\"{input:?}\""))
}

pub(crate) fn beam_rays(native: impl FnOnce() -> light_equipment::Rays) -> light_equipment::Rays {
    decide_with_native(Entry::BeamRays, native, light_equipment::rays, || "null".to_string())
}

pub(crate) fn beam_bounds(ray: light_equipment::Ray, x: i32, y: i32, radius: i32, width: i32, height: i32, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::BeamBounds, native, || ray.inside(x, y, radius, width, height), || format!("\"{ray:?} at ({x},{y}) range {radius} in ({width},{height})\""))
}

pub(crate) fn beam_allowed(dir: i32, available: bool, blocked: bool, near_panel_edge: bool, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::BeamAllowed, native, || light_equipment::beam_allowed(dir, available, blocked, near_panel_edge), || format!("{{\"dir\":{dir},\"available\":{available},\"blocked\":{blocked},\"near_panel_edge\":{near_panel_edge}}}"))
}

pub(crate) fn beam_sources(native: impl FnOnce() -> light_equipment::BeamSources) -> light_equipment::BeamSources {
    decide_with_native(Entry::BeamSources, native, light_equipment::beam_sources, || "null".to_string())
}


pub(crate) fn detection_eligibility(input: light_detection::Eligibility, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::DetectionEligibility, native, || input.allowed(), || format!("\"{input:?}\""))
}

pub(crate) fn detection_order(native: impl FnOnce() -> light_detection::Order) -> light_detection::Order {
    decide_with_native(Entry::DetectionOrder, native, light_detection::order, || "null".to_string())
}

pub(crate) fn detection_needed(
    action: light_detection::Detection,
    panel: light_detection::Panel,
    time: light_detection::Cooldowns,
    native: impl FnOnce() -> bool,
) -> bool {
    decide_with_native(Entry::DetectionNeeded, native, || action.needed(panel, time), || format!("\"{action:?}, {panel:?}, {time:?}\""))
}


pub(crate) fn detection_sources(
    action: light_detection::Detection, native: impl FnOnce() -> light_detection::Sources,
) -> light_detection::Sources {
    decide_with_native(Entry::DetectionSources, native, || action.sources(), || format!("\"{action:?}\""))
}


pub(crate) fn room_light_check(input: room_lighting::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::RoomLightCheck, native, || input.allowed(), || format!("\"{input:?}\""))
}

pub(crate) fn room_light_scan(radius: i32, vanilla: bool, native: impl FnOnce() -> room_lighting::Scan) -> room_lighting::Scan {
    decide_with_native(Entry::RoomLightScan, native, || room_lighting::light_scan(radius, vanilla), || format!("{{\"radius\":{radius},\"vanilla\":{vanilla}}}"))
}

pub(crate) fn room_light_sources(action: room_lighting::Action, native: impl FnOnce() -> room_lighting::Sources) -> room_lighting::Sources {
    decide_with_native(Entry::RoomLightSources, native, || action.sources(), || format!("\"{action:?}\""))
}


pub(crate) fn ring_check(input: rings::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::RingCheck, native, || input.allowed(), || format!("\"{input:?}\""))
}

pub(crate) fn ring_swap(input: rings::Fingers, native: impl FnOnce() -> rings::Swap) -> rings::Swap {
    decide_with_native(Entry::RingSwap, native, || input.swap(), || format!("\"{input:?}\""))
}

pub(crate) fn ring_score(one_ring: bool, measured: i32, baseline: i32, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::RingScore, native, || rings::score(one_ring, measured, baseline), || format!("{{\"one_ring\":{one_ring},\"measured\":{measured},\"baseline\":{baseline}}}"))
}


pub(crate) fn wear_recharge_candidate(input: wear_recharge::Candidate, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::WearRechargeCandidate, native, || input.wanted(), || format!("\"{input:?}\""))
}

pub(crate) fn wear_recharge_action(
    equipped: bool, rod: bool, wearable: bool, native: impl FnOnce() -> wear_recharge::Action,
) -> wear_recharge::Action {
    decide_with_native(Entry::WearRechargeAction, native, || wear_recharge::action(equipped, rod, wearable), || {
        format!("{{\"equipped\":{equipped},\"rod\":{rod},\"wearable\":{wearable}}}")
    })
}

pub(crate) fn targeted_escape_check(input: targeted_escape::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::TargetedEscapeCheck, native, || input.allowed(), || format!("\"{input:?}\""))
}


pub(crate) fn live_town_check(input: live_town::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::LiveTownCheck, native, || input.matches(), || format!("\"{input:?}\""))
}

pub(crate) fn live_town_visit(depth: i32, disabled: bool, manual: Option<i16>, native: impl FnOnce() -> live_town::Visit) -> live_town::Visit {
    decide_with_native(Entry::LiveTownVisit, native, || live_town::visit(depth, disabled, manual), || {
        format!("\"depth={depth} disabled={disabled} manual={manual:?}\"")
    })
}

pub(crate) fn live_town_destination(
    action: crate::borg_town_shadow::TownAction, native: impl FnOnce() -> live_town::Destination,
) -> live_town::Destination {
    decide_with_native(Entry::LiveTownDestination, native, || live_town::destination(action), || format!("\"{action:?}\""))
}

pub(crate) fn live_town_transaction(input: live_town::TransactionCheck, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::LiveTownTransaction, native, || input.matches(), || format!("\"{input:?}\""))
}

pub(crate) fn live_town_dispatch(code: i64, native: impl FnOnce() -> live_town::Dispatch) -> live_town::Dispatch {
    decide_with_native(Entry::LiveTownDispatch, native, || live_town::dispatch(code), || format!("{code}"))
}

pub(crate) fn trip_check(input: trip_policy::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::TripCheck, native, || input.matches(), || format!("\"{input:?}\""))
}

pub(crate) fn trip_decision(
    input: &crate::borg_trip::TripInputs, params: &crate::borg_trip::TripParams, native: impl FnOnce() -> crate::borg_trip::Decision,
) -> crate::borg_trip::Decision {
    decide_with_native(Entry::TripDecision, native, || trip_policy::decision(input, params), || format!("\"{input:?}, {params:?}\""))
}

pub(crate) fn trip_heading(
    action: crate::borg_trip::Action, input: trip_policy::Heading, native: impl FnOnce() -> trip_policy::Heading,
) -> trip_policy::Heading {
    decide_with_native(Entry::TripHeading, native, || trip_policy::apply(action, input), || format!("\"{action:?}, {input:?}\""))
}

pub(crate) fn best_equipment_slot(index: i32, wield: i32, native: impl FnOnce() -> u16) -> u16 {
    decide_with_native(Entry::BestEquipmentSlot, native, || best_equipment::slot_at(index, wield), || {
        format!("{{\"index\":{index},\"wield\":{wield}}}")
    })
}

pub(crate) fn best_equipment_check(input: best_equipment::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::BestEquipmentCheck, native, || input.allowed(), || format!("\"{input:?}\""))
}

pub(crate) fn best_equipment_next(input: best_equipment::Step, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::BestEquipmentNext, native, || input.matches(), || format!("\"{input:?}\""))
}

pub(crate) fn best_equipment_move(home: bool, occupied: bool, native: impl FnOnce() -> best_equipment::Movement) -> best_equipment::Movement {
    decide_with_native(Entry::BestEquipmentMove, native, || best_equipment::movement(home, occupied), || {
        format!("{{\"home\":{home},\"occupied\":{occupied}}}")
    })
}

pub(crate) fn flow_contact_check(input: flow_contact::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::FlowContactCheck, native, || input.matches(), || format!("\"{input:?}\""))
}

pub(crate) fn flow_terrain_check(input: flow_terrain::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::FlowTerrainCheck, native, || input.matches(), || format!("\"{input:?}\""))
}

pub(crate) fn flow_digging_threshold(feature: u32, twitch: i32, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::FlowDiggingThreshold, native, || flow_terrain::digging_threshold(feature, twitch), || {
        format!("{{\"feature\":{feature},\"twitch\":{twitch}}}")
    })
}

pub(crate) fn flow_melt_sources(native: impl FnOnce() -> flow_terrain::MeltSources) -> flow_terrain::MeltSources {
    decide_with_native(Entry::FlowMeltSources, native, flow_terrain::melt_sources, || "null".to_owned())
}

pub(crate) fn caution_lifecycle_check(input: caution_lifecycle::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::CautionLifecycleCheck, native, || input.matches(), || format!("\"{input:?}\""))
}

pub(crate) fn caution_bailout_order(native: impl FnOnce() -> caution_lifecycle::BailoutOrder) -> caution_lifecycle::BailoutOrder {
    decide_with_native(Entry::CautionBailoutOrder, native, caution_lifecycle::bailout_order, || "null".into())
}

pub(crate) fn late_caution_check(input: late_caution::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::LateCautionCheck, native, || input.matches(), || format!("\"{input:?}\""))
}

pub(crate) fn late_cure_order(
    situation: late_caution::CureSituation,
    native: impl FnOnce() -> &'static [late_caution::Cure],
) -> &'static [late_caution::Cure] {
    decide_with_native(Entry::LateCureOrder, || late_caution::CureOrder(native()), || late_caution::cures(situation), || {
        format!("\"{situation:?}\"")
    }).0
}

pub(crate) fn recall_check(input: recall::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::RecallCheck, native, || input.matches(), || format!("\"{input:?}\""))
}

pub(crate) fn recall_depth(input: recall::Depth, native: impl FnOnce() -> recall::Answer) -> recall::Answer {
    decide_with_native(Entry::RecallDepth, native, || input.answer(), || format!("\"{input:?}\""))
}

pub(crate) fn recall_order(stage: recall::Stage, native: impl FnOnce() -> &'static [recall::Method]) -> &'static [recall::Method] {
    decide_with_native(Entry::RecallOrder, || recall::Order(native()), || recall::methods(stage), || {
        format!("\"{stage:?}\"")
    }).0
}

pub(crate) fn caution_travel_check(input: caution_travel::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::CautionTravelCheck, native, || input.matches(), || format!("\"{input:?}\""))
}

pub(crate) fn caution_food_order(native: impl FnOnce() -> caution_travel::FoodOrder) -> caution_travel::FoodOrder {
    decide_with_native(Entry::CautionFoodOrder, native, caution_travel::food_order, || "null".into())
}

pub(crate) fn escape_spacing_check(input: escape_spacing::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::EscapeSpacingCheck, native, || input.matches(), || format!("\"{input:?}\""))
}

pub(crate) fn escape_stair_proximity(distance: Option<i32>, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::EscapeStairProximity, native, || escape_spacing::stair_proximity(distance), || {
        distance.map_or_else(|| "null".into(), |distance| distance.to_string())
    })
}

pub(crate) fn escape_tier(
    input: impl FnOnce() -> escape_tiers::Threat, tier: escape_tiers::Tier, native: impl FnOnce() -> bool,
) -> bool {
    decide_observed(Entry::EscapeTier, input, native, |input| input.eligible(tier), |input| {
        format!("\"{tier:?}: {input:?}\"")
    })
}

pub(crate) fn escape_landing_check(input: escape_landing::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::EscapeLandingCheck, native, || input.matches(), || format!("\"{input:?}\""))
}

pub(crate) fn level_escape_check(input: level_escape::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::LevelEscapeCheck, native, || input.matches(), || format!("\"{input:?}\""))
}

pub(crate) fn level_escape_methods(allow_delayed: bool, native: impl FnOnce() -> level_escape::Methods) -> level_escape::Methods {
    decide_with_native(Entry::LevelEscapeMethods, native, || level_escape::methods(allow_delayed), || allow_delayed.to_string())
}

pub(crate) fn healing_band(wound: healing_ladder::Wound, band: healing_ladder::Band, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::HealingBand, native, || wound.accepts(band), || format!("\"{band:?}: {wound:?}\""))
}

pub(crate) fn healing_methods(band: healing_ladder::Band, native: impl FnOnce() -> healing_ladder::Methods) -> healing_ladder::Methods {
    decide_with_native(Entry::HealingMethods, native, || healing_ladder::methods(band), || format!("\"{band:?}\""))
}

pub(crate) fn questor_stat_drains(input: questor_healing::Drains, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::QuestorStatDrains, native, || input.urgency(), || format!("\"{input:?}\""))
}

pub(crate) fn questor_healing_check(input: questor_healing::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::QuestorHealingCheck, native, || input.matches(), || format!("\"{input:?}\""))
}

pub(crate) fn questor_healing_order(native: impl FnOnce() -> questor_healing::Order) -> questor_healing::Order {
    decide_with_native(Entry::QuestorHealingOrder, native, questor_healing::order, || "null".into())
}

pub(crate) fn buying_strategy(input: buying_strategy::Settings, native: impl FnOnce() -> buying_strategy::BuyingStrategy) -> buying_strategy::BuyingStrategy {
    decide_with_native(Entry::BuyingStrategy, native, || input.strategy(), || format!("\"{input:?}\""))
}

pub(crate) fn buying_strategy_check(input: buying_strategy::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::BuyingStrategyCheck, native, || input.matches(), || format!("\"{input:?}\""))
}

pub(crate) fn consumable_check(input: consumable_attempts::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::ConsumableCheck, native, || input.matches(), || format!("\"{input:?}\""))
}

pub(crate) fn combat_condition_check(input: combat_conditions::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::CombatConditionCheck, native, || input.matches(), || format!("\"{input:?}\""))
}

pub(crate) fn combat_injury_check(input: combat_injury::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::CombatInjuryCheck, native, || input.matches(), || format!("\"{input:?}\""))
}

pub(crate) fn combat_injury_recipe(stage: combat_injury::Stage, native: impl FnOnce() -> combat_injury::Recipe) -> combat_injury::Recipe {
    decide_with_native(Entry::CombatInjuryRecipe, native, || combat_injury::recipe(stage), || format!("\"{stage:?}\""))
}

pub(crate) fn physical_defence_check(input: physical_defence::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::PhysicalDefenceCheck, native, || input.matches(), || format!("\"{input:?}\""))
}

pub(crate) fn physical_buff_result(
    buff: physical_defence::Buff, native: impl FnOnce() -> physical_defence::Result,
) -> physical_defence::Result {
    decide_with_native(Entry::PhysicalBuffResult, native, || physical_defence::result(buff), || format!("\"{buff:?}\""))
}

pub(crate) fn physical_berserk_order(simulation: bool, native: impl FnOnce() -> physical_defence::BerserkOrder) -> physical_defence::BerserkOrder {
    decide_with_native(Entry::PhysicalBerserkOrder, native, || physical_defence::berserk_order(simulation), || simulation.to_string())
}

pub(crate) fn resistance_defence_sources(
    profile: combat::ResistanceProfile, execution: bool, native: impl FnOnce() -> resistance_defence::Sources,
) -> resistance_defence::Sources {
    decide_with_native(Entry::ResistanceDefenceSources, native, || resistance_defence::sources(profile, execution), || {
        format!("\"{profile:?}, execution={execution}\"")
    })
}

pub(crate) fn resistance_defence_projection(input: resistance_defence::Projection, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::ResistanceDefenceProjection, native, || input.adjusted(), || format!("\"{input:?}\""))
}

pub(crate) fn spell_attack_check(input: spell_attack::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::SpellAttackCheck, native, || input.matches(), || format!("\"{input:?}\""))
}

pub(crate) fn spell_attack_profile(caster: spell_attack::Caster, native: impl FnOnce() -> spell_attack::Profile) -> spell_attack::Profile {
    decide_with_native(Entry::SpellAttackProfile, native, || spell_attack::profile(caster), || format!("\"{caster:?}\""))
}

pub(crate) fn spell_attack_failure(unique: bool, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::SpellAttackFailure, native, || spell_attack::failure(unique), || unique.to_string())
}

pub(crate) fn spell_attack_estimate(input: spell_attack::Estimate, level: i32, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::SpellAttackEstimate, native, || input.value(level), || format!("\"{input:?}, {level}\""))
}

pub(crate) fn device_attack_check(input: device_attack::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::DeviceAttackCheck, native, || input.matches(), || format!("\"{input:?}\""))
}

pub(crate) fn device_attack_score(input: device_attack::Score, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::DeviceAttackScore, native, || input.adjusted(), || format!("\"{input:?}\""))
}

pub(crate) fn reactive_blessing(input: reactive_speed::Blessing, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::ReactiveBlessing, native, || input.worthwhile(), || format!("\"{input:?}\""))
}

pub(crate) fn reactive_speed_projection(input: reactive_speed::SpeedProjection, native: fn(reactive_speed::SpeedProjection) -> i32) -> i32 {
    decide_with_native(Entry::ReactiveSpeedProjection, || native(input), || input.adjusted(), || format!("\"{input:?}\""))
}

pub(crate) fn reactive_speed_use(input: reactive_speed::SpeedUse, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::ReactiveSpeedUse, native, || input.worthwhile(), || format!("\"{input:?}\""))
}

pub(crate) fn trip_new_opportunity(input: trip_policy::NewOpportunity, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::TripNewOpportunity, native, || input.available(), || format!("\"{input:?}\""))
}

pub(crate) fn trip_learning(input: trip_policy::LearningOpportunity, native: impl FnOnce() -> trip_policy::Learning) -> trip_policy::Learning {
    decide_with_native(Entry::TripLearning, native, || input.classify(), || format!("\"{input:?}\""))
}

pub(crate) fn threat_reach(input: threat_reach::Reach, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::ThreatReach, native, || input.allowed(), || format!("\"{input:?}\""))
}

pub(crate) fn threat_reach_adjustment(input: threat_reach::Adjustment, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::ThreatReachAdjustment, native, || input.adjusted(), || format!("\"{input:?}\""))
}

pub(crate) fn defensive_ward_check(input: defensive_wards::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::DefensiveWardCheck, native, || input.matches(), || format!("\"{input:?}\""))
}

pub(crate) fn defensive_ward_score(input: defensive_wards::Score, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::DefensiveWardScore, native, || input.adjusted(), || format!("\"{input:?}\""))
}

pub(crate) fn projectile_priority(input: combat::ProjectilePriority, native: fn(combat::ProjectilePriority) -> i32) -> i32 {
    decide_with_native(Entry::ProjectilePriority, || native(input), || input.adjusted(), || format!("\"{input:?}\""))
}

pub(crate) fn bolt_target_check(input: bolt_targets::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::BoltTargetCheck, native, || input.matches(), || format!("\"{input:?}\""))
}

pub(crate) fn bolt_target_score(input: bolt_targets::Score, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::BoltTargetScore, native, || input.adjusted(), || format!("\"{input:?}\""))
}

pub(crate) fn projectile_unmapped(input: projectile_path::Unmapped, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::ProjectileUnmapped, native, || input.blocks_unknown(), || format!("\"{input:?}\""))
}

pub(crate) fn projectile_miss(previous: i32, native: impl FnOnce() -> projectile_path::Miss) -> projectile_path::Miss {
    decide_with_native(Entry::ProjectileMiss, native, || projectile_path::miss(previous), || previous.to_string())
}

pub(crate) fn projectile_stopped_score(radius: i32, partial: i32, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::ProjectileStoppedScore, native, || projectile_path::stopped_score(radius, partial), || {
        format!("[{radius},{partial}]")
    })
}

pub(crate) fn projectile_collateral(input: projectile_path::Collateral, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::ProjectileCollateral, native, || input.penalty(), || format!("\"{input:?}\""))
}

pub(crate) fn projectile_control_check(input: projectile_control::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::ProjectileControlCheck, native, || input.matches(), || format!("\"{input:?}\""))
}

pub(crate) fn projectile_control_reduction(input: projectile_control::Reduction, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::ProjectileControlReduction, native, || input.score(), || format!("\"{input:?}\""))
}

pub(crate) fn area_spell_cost(input: spell_attack::AreaSpellCost, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::AreaSpellCost, native, || input.adjusted(), || format!("\"{input:?}\""))
}

pub(crate) fn breath_choice(scores: &[i32], native: fn(&[i32]) -> usize) -> usize {
    decide_with_native(Entry::BreathChoice, || native(scores), || combat::first_best_breath(scores), || format!("{scores:?}"))
}

pub(crate) fn special_melee_check(input: special_melee::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::SpecialMeleeCheck, native, || input.matches(), || format!("\"{input:?}\""))
}

pub(crate) fn special_melee_blows(input: special_melee::Blows, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::SpecialMeleeBlows, native, || input.count(), || format!("\"{input:?}\""))
}

pub(crate) fn teleport_other_check(input: teleport_other::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::TeleportOtherCheck, native, || input.matches(), || format!("\"{input:?}\""))
}

pub(crate) fn teleport_other_failure(danger: i32, avoidance: i32, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::TeleportOtherFailure, native, || teleport_other::failure(danger, avoidance), || {
        format!("[{danger},{avoidance}]")
    })
}

pub(crate) fn teleport_other_sources(native: impl FnOnce() -> teleport_other::Sources) -> teleport_other::Sources {
    decide_with_native(Entry::TeleportOtherSources, native, teleport_other::sources, || "null".into())
}

pub(crate) fn emergency_defence_check(input: emergency_defence::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::EmergencyDefenceCheck, native, || input.allowed(), || format!("\"{input:?}\""))
}

pub(crate) fn emergency_defence_projection(input: emergency_defence::Projection, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::EmergencyDefenceProjection, native, || input.adjusted(), || format!("\"{input:?}\""))
}

pub(crate) fn banishment_check(input: banishment::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::BanishmentCheck, native, || input.allowed(), || format!("\"{input:?}\""))
}

pub(crate) fn mass_banishment_projection(input: banishment::MassProjection, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::MassBanishmentProjection, native, || input.adjusted(), || format!("\"{input:?}\""))
}

pub(crate) fn morgoth_defence_check(input: morgoth_defence::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::MorgothDefenceCheck, native, || input.allowed(), || format!("\"{input:?}\""))
}

pub(crate) fn morgoth_teleport_score(input: i32, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::MorgothTeleportScore, native, || morgoth_defence::teleport_score(input), || input.to_string())
}

pub(crate) fn morgoth_banishment_weight(distance: i32, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::MorgothBanishmentWeight, native, || morgoth_defence::banishment_weight(distance), || distance.to_string())
}

pub(crate) fn banishment_symbol_rank(previous: banishment::SymbolRank, candidate: banishment::SymbolThreat, native: impl FnOnce() -> banishment::SymbolRank) -> banishment::SymbolRank {
    decide_with_native(Entry::BanishmentSymbolRank, native, || previous.advance(candidate), || {
        format!("\"{previous:?}, {candidate:?}\"")
    })
}

pub(crate) fn evil_banishment_projection(input: banishment::EvilProjection, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::EvilBanishmentProjection, native, || input.adjusted(), || format!("\"{input:?}\""))
}

pub(crate) fn reactive_detection_check(input: reactive_detection::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::ReactiveDetectionCheck, native, || input.allowed(), || format!("\"{input:?}\""))
}

pub(crate) fn reactive_detection_sources(execution: bool, native: impl FnOnce() -> reactive_detection::Sources) -> reactive_detection::Sources {
    decide_with_native(Entry::ReactiveDetectionSources, native, || reactive_detection::sources(execution), || execution.to_string())
}

pub(crate) fn reactive_detection_duration(source: reactive_detection::Source, native: impl FnOnce() -> reactive_detection::Duration) -> reactive_detection::Duration {
    decide_with_native(Entry::ReactiveDetectionDuration, native, || reactive_detection::duration(source), || format!("\"{source:?}\""))
}

pub(crate) fn defensive_position_check(input: defensive_position::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::DefensivePositionCheck, native, || input.allowed(), || format!("\"{input:?}\""))
}

pub(crate) fn defensive_panel_direction(
    horizontal: defensive_position::PanelAxis,
    vertical: defensive_position::PanelAxis,
    native: impl FnOnce() -> i32,
) -> i32 {
    decide_with_native(
        Entry::DefensivePanelDirection,
        native,
        || defensive_position::direction(horizontal, vertical),
        || format!("\"{horizontal:?}, {vertical:?}\""),
    )
}

pub(crate) fn throwing_check(input: throwing::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::ThrowingCheck, native, || input.passes(), || format!("\"{input:?}\""))
}

pub(crate) fn throwing_score(input: throwing::Score, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::ThrowingScore, native, || input.value(), || format!("\"{input:?}\""))
}

pub(crate) fn defensive_terrain_check(input: defensive_terrain::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::DefensiveTerrainCheck, native, || input.allowed(), || format!("\"{input:?}\""))
}

pub(crate) fn defensive_door_penalty(input: defensive_terrain::Grid, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::DefensiveDoorPenalty, native, || input.door_penalty(), || format!("\"{input:?}\""))
}

pub(crate) fn attack_target_check(input: attack_targets::Check, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::AttackTargetCheck, native, || input.matches(), || format!("\"{input:?}\""))
}

pub(crate) fn unseen_spell_fear(
    player: unseen_fear::Player,
    spell: u32,
    native: impl FnOnce() -> unseen_fear::Report,
) -> unseen_fear::Report {
    decide_with_native(Entry::UnseenSpellFear, native, || player.fear(spell), || {
        format!("\"{spell}, {player:?}\"")
    })
}

pub(crate) fn fear_grid_spread(level: i32, score: i32, native: impl FnOnce() -> fear_spread::GridPlan) -> fear_spread::GridPlan {
    decide_with_native(Entry::FearGridSpread, native, || fear_spread::GridPlan::based_on(level, score), || {
        format!("[{level}, {score}]")
    })
}

pub(crate) fn fear_region_spread(y: i32, x: i32, score: i32, native: impl FnOnce() -> fear_spread::RegionPlan) -> fear_spread::RegionPlan {
    decide_with_native(Entry::FearRegionSpread, native, || fear_spread::RegionPlan::based_on(y, x, score), || {
        format!("[{y}, {x}, {score}]")
    })
}

pub(crate) fn missile_affinity(input: combat::Affinity, previous: i32, native: impl FnOnce() -> i32) -> i32 {
    decide_with_native(Entry::MissileAffinity, native, || input.best(previous), || {
        format!("\"{input:?}, {previous}\"")
    })
}

pub(crate) fn recovery_cure_gate(input: recovery::cures::Gate, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::RecoveryCureGate, native, || input.allowed(), || format!("\"{input:?}\""))
}

pub(crate) fn recovery_rest_gate(input: recovery::RestGate, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::RecoveryRestGate, native, || input.allows_rest(), || format!("\"{input:?}\""))
}

pub(crate) fn healing_guard(input: healing_ladder::Guard, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::HealingGuard, native, || input.matches(), || format!("\"{input:?}\""))
}

pub(crate) fn town_ware_needs(input: town_ware::Needs, native: impl FnOnce() -> town_ware::NeedList) -> town_ware::NeedList {
    decide_with_native(Entry::TownWareNeeds, native, || input.ordered(), || format!("\"{input:?}\""))
}

pub(crate) fn town_ware_reduction(input: town_ware::Role, unit: i64, native: impl FnOnce() -> town_ware::Reduction) -> town_ware::Reduction {
    decide_with_native(Entry::TownWareReduction, native, || input.reduction(unit), || format!("\"{input:?}, {unit}\""))
}

pub(crate) fn trip_learning_gate(input: trip_policy::LearningGate, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::TripLearningGate, native, || input.allowed(), || format!("\"{input:?}\""))
}

pub(crate) fn town_admission(input: town_ware::Admission, native: impl FnOnce() -> bool) -> bool {
    decide_with_native(Entry::TownAdmission, native, || input.matches(), || format!("\"{input:?}\""))
}
