//! The Track R boundary exposes typed policy and optional replay observation.
//! Assessment cannot read the engine, draw RNG, or enqueue keys.

use std::fs::OpenOptions;
use std::io::{self, BufWriter, Write};
use std::path::Path;
use std::sync::{Mutex, OnceLock};

pub(crate) const PATCHED_V17: bool =
    cfg!(all(feature = "patched-v17", not(feature = "vanilla-angband")));
pub(crate) const PATCHED_V19: bool =
    cfg!(all(feature = "patched-v19", not(feature = "vanilla-angband")));
pub(crate) const STOCK_CAUTION: bool =
    cfg!(all(feature = "vanilla-angband", not(feature = "test-frozen-vanilla-caution")));

pub(crate) mod observations;
pub(crate) mod execution;
pub(crate) mod assessment;
pub(crate) mod caution;
pub(crate) mod combat;
pub(crate) mod weapon_brands;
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
pub(crate) mod home_capabilities;
pub(crate) mod home_equipment;
pub(crate) mod home_power;
pub(crate) mod home_supplies;
pub(crate) mod inventory_power;
pub(crate) mod inventory_valuation;
pub(crate) mod item_activation;
pub(crate) mod item_analysis;
pub(crate) mod item_price;
pub(crate) mod item_traits;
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
pub(crate) mod spell_casting;
pub(crate) mod flow_spread;
pub(crate) mod projection_geometry;
pub(crate) mod cave_light_geometry;
pub(crate) mod cave_view_geometry;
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
pub(crate) mod equipment_closeout;
pub(crate) mod racial_traits;
pub(crate) mod bow_shots;
pub(crate) mod equipment_traits;
pub(crate) mod stat_modifiers;
pub(crate) mod main_weapon;
pub(crate) mod equipment_speed;
pub(crate) mod equipment_activations;
pub(crate) mod equipment_item;
pub(crate) mod equipment_stats_slays;
pub(crate) mod equipment_modifiers;
pub(crate) mod equipment_curses;
pub(crate) mod equipment_defences;
pub(crate) mod equipment_armour;
pub(crate) mod equipment_enchantments;
pub(crate) mod equipment_senses;
pub(crate) mod equipment_vulnerabilities;
pub(crate) mod ammo_enchantments;
pub(crate) mod ammo_scan;
pub(crate) mod inventory_food;
pub(crate) mod inventory_potions;
pub(crate) mod inventory_scrolls;
pub(crate) mod inventory_devices;
pub(crate) mod inventory_pack_supplies;
pub(crate) mod inventory_capabilities;
pub(crate) mod inventory_closeout;
pub(crate) mod notice_closeout;
pub(crate) mod equipment_attributes;
pub(crate) mod swap_item_flags;
pub(crate) mod store_buy_eligibility;
pub(crate) mod store_sell_eligibility;
pub(crate) mod store_stacking;
pub(crate) mod home_trade;
#[cfg(test)]
mod home_trade_donor;
#[cfg(test)]
mod store_eligibility_donor;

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
    EquipmentCloseout,
    RacialTraits,
    BowShots,
    StatModifiers,
    MainWeapon,
    EquipmentSpeed,
    EquipmentActivations,
    EquipmentItem,
    EquipmentStatsSlays,
    EquipmentModifiers,
    EquipmentCurses,
    EquipmentDefences,
    EquipmentArmour,
    EquipmentEnchantments,
    EquipmentSenses,
    EquipmentVulnerabilities,
    AmmoEnchantments,
    AmmoScan,
    InventoryFood,
    InventoryPotions,
    InventoryScrolls,
    InventoryRods,
    InventoryWands,
    InventoryStaves,
    InventoryBooks,
    InventoryFuel,
    InventoryDiggers,
    InventoryUtilityCapabilities,
    InventorySafetyCapabilities,
    InventoryOilAmmo,
    InventorySupplyNeeds,
    NoticeSwapResistances,
    NoticeEncumbrance,
    NoticeFinalFightStock,
    SwapItemFlags,
    MinimumRoute,
    EquipmentCursePenalties,
    EquipmentStatProjection,
    EquipmentHpAdjustment,
    EquipmentSpellAdjustments,
    StoreBuyEligibility,
    StoreSellEligibility,
    StoreStackCompatible,
    StoreDuplicateHolding,
    HomeGrabRoom,
    HomeExistingSwapSlot,
    HomeDepositCandidate,
    HomeSwapCandidate,
    HomeConsiderGrab,
    HomeConsiderSwap,
    HomeSwapWare,
    HomeIncreasesPower,
    HomePreservesPower,
    FollowKillVisibility,
    FollowKillStart,
    FollowKillAfterNote,
    FollowKillDraw,
    FollowKillDestination,
    FollowKillRelocation,
    NearMonsterDistance,
    NearMonsterUnique,
    NearMonsterSummoner,
    NearMonsterThreat,
    LocateExistingMonster,
    LocateConversionCandidate,
    TrackedMonsterAppearance,
    NewMonsterFear,
    TrackedFloorItemGlyph,
    NewFloorItemValue,
    SpellCastReadiness,
    SpellFailureRate,
    SpellBookStatus,
    FlowSpreadBlocked,
    BackupSwapProtection,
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
    Entry::EquipmentCloseout,
    Entry::RacialTraits,
    Entry::BowShots,
    Entry::StatModifiers,
    Entry::MainWeapon,
    Entry::EquipmentSpeed,
    Entry::EquipmentActivations,
    Entry::EquipmentItem,
    Entry::EquipmentStatsSlays,
    Entry::EquipmentModifiers,
    Entry::EquipmentCurses,
    Entry::EquipmentDefences,
    Entry::EquipmentArmour,
    Entry::EquipmentEnchantments,
    Entry::EquipmentSenses,
    Entry::EquipmentVulnerabilities,
    Entry::AmmoEnchantments,
    Entry::AmmoScan,
    Entry::InventoryFood,
    Entry::InventoryPotions,
    Entry::InventoryScrolls,
    Entry::InventoryRods,
    Entry::InventoryWands,
    Entry::InventoryStaves,
    Entry::InventoryBooks,
    Entry::InventoryFuel,
    Entry::InventoryDiggers,
    Entry::InventoryUtilityCapabilities,
    Entry::InventorySafetyCapabilities,
    Entry::InventoryOilAmmo,
    Entry::InventorySupplyNeeds,
    Entry::NoticeSwapResistances,
    Entry::NoticeEncumbrance,
    Entry::NoticeFinalFightStock,
    Entry::SwapItemFlags,
    Entry::MinimumRoute,
    Entry::EquipmentCursePenalties,
    Entry::EquipmentStatProjection,
    Entry::EquipmentHpAdjustment,
    Entry::EquipmentSpellAdjustments,
    Entry::StoreBuyEligibility,
    Entry::StoreSellEligibility,
    Entry::StoreStackCompatible,
    Entry::StoreDuplicateHolding,
    Entry::HomeGrabRoom,
    Entry::HomeExistingSwapSlot,
    Entry::HomeDepositCandidate,
    Entry::HomeSwapCandidate,
    Entry::HomeConsiderGrab,
    Entry::HomeConsiderSwap,
    Entry::HomeSwapWare,
    Entry::HomeIncreasesPower,
    Entry::HomePreservesPower,
    Entry::FollowKillVisibility,
    Entry::FollowKillStart,
    Entry::FollowKillAfterNote,
    Entry::FollowKillDraw,
    Entry::FollowKillDestination,
    Entry::FollowKillRelocation,
    Entry::NearMonsterDistance,
    Entry::NearMonsterUnique,
    Entry::NearMonsterSummoner,
    Entry::NearMonsterThreat,
    Entry::LocateExistingMonster,
    Entry::LocateConversionCandidate,
    Entry::TrackedMonsterAppearance,
    Entry::NewMonsterFear,
    Entry::TrackedFloorItemGlyph,
    Entry::NewFloorItemValue,
    Entry::SpellCastReadiness,
    Entry::SpellFailureRate,
    Entry::SpellBookStatus,
    Entry::FlowSpreadBlocked,
    Entry::BackupSwapProtection,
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
            Self::EquipmentCloseout => "equipment_closeout",
            Self::RacialTraits => "racial_traits",
            Self::BowShots => "bow_shots",
            Self::StatModifiers => "stat_modifiers",
            Self::MainWeapon => "main_weapon",
            Self::EquipmentSpeed => "equipment_speed",
            Self::EquipmentActivations => "equipment_activations",
            Self::EquipmentItem => "equipment_item",
            Self::EquipmentStatsSlays => "equipment_stats_slays",
            Self::EquipmentModifiers => "equipment_modifiers",
            Self::EquipmentCurses => "equipment_curses",
            Self::EquipmentDefences => "equipment_defences",
            Self::EquipmentArmour => "equipment_armour",
            Self::EquipmentEnchantments => "equipment_enchantments",
            Self::EquipmentSenses => "equipment_senses",
            Self::EquipmentVulnerabilities => "equipment_vulnerabilities",
            Self::AmmoEnchantments => "ammo_enchantments",
            Self::AmmoScan => "ammo_scan",
            Self::InventoryFood => "inventory_food",
            Self::InventoryPotions => "inventory_potions",
            Self::InventoryScrolls => "inventory_scrolls",
            Self::InventoryRods => "inventory_rods",
            Self::InventoryWands => "inventory_wands",
            Self::InventoryStaves => "inventory_staves",
            Self::InventoryBooks => "inventory_books",
            Self::InventoryFuel => "inventory_fuel",
            Self::InventoryDiggers => "inventory_diggers",
            Self::InventoryUtilityCapabilities => "inventory_utility_capabilities",
            Self::InventorySafetyCapabilities => "inventory_safety_capabilities",
            Self::InventoryOilAmmo => "inventory_oil_ammo",
            Self::InventorySupplyNeeds => "inventory_supply_needs",
            Self::NoticeSwapResistances => "notice_swap_resistances",
            Self::NoticeEncumbrance => "notice_encumbrance",
            Self::NoticeFinalFightStock => "notice_final_fight_stock",
            Self::SwapItemFlags => "swap_item_flags",
            Self::MinimumRoute => "minimum_route",
            Self::EquipmentCursePenalties => "equipment_curse_penalties",
            Self::EquipmentStatProjection => "equipment_stat_projection",
            Self::EquipmentHpAdjustment => "equipment_hp_adjustment",
            Self::EquipmentSpellAdjustments => "equipment_spell_adjustments",
            Self::StoreBuyEligibility => "store_buy_eligibility",
            Self::StoreSellEligibility => "store_sell_eligibility",
            Self::StoreStackCompatible => "store_stack_compatible",
            Self::StoreDuplicateHolding => "store_duplicate_holding",
            Self::HomeGrabRoom => "home_grab_room",
            Self::HomeExistingSwapSlot => "home_existing_swap_slot",
            Self::HomeDepositCandidate => "home_deposit_candidate",
            Self::HomeSwapCandidate => "home_swap_candidate",
            Self::HomeConsiderGrab => "home_consider_grab",
            Self::HomeConsiderSwap => "home_consider_swap",
            Self::HomeSwapWare => "home_swap_ware",
            Self::HomeIncreasesPower => "home_increases_power",
            Self::HomePreservesPower => "home_preserves_power",
            Self::FollowKillVisibility => "follow_kill_visibility",
            Self::FollowKillStart => "follow_kill_start",
            Self::FollowKillAfterNote => "follow_kill_after_note",
            Self::FollowKillDraw => "follow_kill_draw",
            Self::FollowKillDestination => "follow_kill_destination",
            Self::FollowKillRelocation => "follow_kill_relocation",
            Self::NearMonsterDistance => "near_monster_distance",
            Self::NearMonsterUnique => "near_monster_unique",
            Self::NearMonsterSummoner => "near_monster_summoner",
            Self::NearMonsterThreat => "near_monster_threat",
            Self::LocateExistingMonster => "locate_existing_monster",
            Self::LocateConversionCandidate => "locate_conversion_candidate",
            Self::TrackedMonsterAppearance => "tracked_monster_appearance",
            Self::NewMonsterFear => "new_monster_fear",
            Self::TrackedFloorItemGlyph => "tracked_floor_item_glyph",
            Self::NewFloorItemValue => "new_floor_item_value",
            Self::SpellCastReadiness => "spell_cast_readiness",
            Self::SpellFailureRate => "spell_failure_rate",
            Self::SpellBookStatus => "spell_book_status",
            Self::FlowSpreadBlocked => "flow_spread_blocked",
            Self::BackupSwapProtection => "backup_swap_protection",
        }
    }
}

static CALLS: Mutex<[u64; ENTRIES.len()]> = Mutex::new([0; ENTRIES.len()]);

static EFFECTS: Mutex<Vec<effects::Effect>> = Mutex::new(Vec::new());

pub(crate) fn observing() -> bool {
    static OBSERVE: OnceLock<bool> = OnceLock::new();
    *OBSERVE.get_or_init(|| match std::env::var_os("BORG_SHADOW").as_deref() {
        None => false,
        Some(mode) if mode == "full" => true,
        Some(_) => {
            eprintln!("borg: BORG_SHADOW expects full");
            std::process::exit(2);
        }
    })
}

pub(crate) fn observe(effect: effects::Effect) {
    if observing() {
        EFFECTS.lock().unwrap().push(effect);
    }
}

fn decide<T>(entry: Entry, candidate: impl FnOnce() -> T) -> T {
    let record = observing();
    let value = candidate();
    if record {
        CALLS.lock().unwrap()[entry as usize] += 1;
    }
    value
}

fn decide_observed<I, T>(
    entry: Entry,
    input: impl FnOnce() -> I,
    candidate: impl FnOnce(I) -> T,
) -> T {
    decide(entry, || candidate(input()))
}

pub(crate) fn wall_like(feature: u8) -> bool {
    decide(
        Entry::WallLike,
        || assessment::wall_like(feature.into()),
    )
}

pub(crate) fn monster_danger(
    input: assessment::MonsterDanger,
) -> i32 {
    decide(Entry::MonsterDanger, || input.score())
}

pub(crate) fn grid_danger(input: assessment::GridDanger) -> i32 {
    decide(Entry::GridDanger, || input.score())
}

pub(crate) fn protection_from_evil(
    input: assessment::EvilProtection,
) -> bool {


    decide(Entry::ProtectionFromEvil, || input.applies())
}

pub(crate) fn sleep_danger(
    input: assessment::SleepDanger,
) -> bool {


    decide(Entry::SleepDanger, || input.applies())
}

pub(crate) fn crush_danger(
    input: assessment::CrushDanger,
) -> bool {


    decide(Entry::CrushDanger, || input.applies())
}

pub(crate) fn sleeping_adjustment(
    input: assessment::SleepingDanger,
) -> i32 {
    decide(Entry::SleepingAdjustment, || input.adjusted())
}

pub(crate) fn condition_adjustment(
    input: assessment::ConditionDanger,
) -> i32 {
    decide(Entry::ConditionAdjustment, || input.adjusted())
}

pub(crate) fn fear_weight(input: assessment::FearWeight) -> i32 {
    decide(Entry::FearWeight, || input.score())
}

pub(crate) fn regional_fear_limit(
    input: assessment::RegionalFear,
) -> i32 {
    decide(Entry::RegionalFearLimit, || input.limited())
}

pub(crate) fn threat_pressure(
    input: assessment::ThreatPressure,
) -> i32 {
    decide(Entry::ThreatPressure, || input.adjusted())
}

pub(crate) fn threat_speed(
    input: assessment::ThreatSpeed,
) -> assessment::EffectiveSpeed {
    decide(Entry::ThreatSpeed, || input.effective())
}

pub(crate) fn player_cadence(
    input: assessment::PlayerCadence,
) -> i32 {
    decide(Entry::PlayerCadence, || input.turns())
}

pub(crate) fn monster_moves(
    input: assessment::MonsterMoves,
) -> i32 {
    decide(Entry::MonsterMoves, || input.energy())
}

pub(crate) fn recovery_is_dangerous(
    input: recovery::RecoveryRisk,
) -> bool {
    decide(Entry::RecoveryRisk, || !input.allows_recovery())
}

pub(crate) fn recovery_roll(
    input: recovery::RecoveryRoll,
) -> i32 {
    decide(Entry::RecoveryRoll, || input.adjusted())
}

pub(crate) fn recovery_rest(
    kind: recovery::RestKind,
) -> recovery::RestPlan {
    let entry = match kind {
        recovery::RestKind::Healing => Entry::HealingRest,
        recovery::RestKind::Mana => Entry::ManaRest,
        recovery::RestKind::RechargeRod => Entry::RodRest,
    };
    decide(entry, || kind.plan())
}

pub(crate) fn escape_casting_risk(
    input: escape::CastingRisk,
) -> i32 {
    decide(Entry::EscapeCastingRisk, || input.allowed_failure())
}

pub(crate) fn escape_threshold(
    input: escape::EscapeThreshold,
) -> i32 {
    decide(Entry::EscapeThreshold, || input.danger())
}

pub(crate) fn landing_is_scary(
    input: escape::LandingRisk,
) -> bool {
    decide(Entry::LandingRisk, || !input.allowed())
}

pub(crate) fn stair_plan(
    approach: caution::StairApproach,
    distance: i32,
) -> caution::StairPlan {
    decide(
        Entry::DesperateStairs,
        || approach.plan(distance),
    )
}

pub(crate) fn retreat_route(rule: caution::RetreatRouteRule) -> bool {
    decide(Entry::RetreatRoute, || rule.allowed())
}

pub(crate) fn retreat_step_is_dangerous(
    step: caution::RetreatStep,
) -> bool {
    decide(Entry::RetreatStep, || !step.allowed())
}

pub(crate) fn caution_goal(
    active: bool,
) -> caution::GoalPlan {
    decide(Entry::CautionGoal, || caution::GoalPlan::start(active))
}

pub(crate) fn caution_response(
    response: caution::CautionResponse,
) -> caution::ResponsePlan {
    decide(Entry::CautionResponse, || response.plan())
}

pub(crate) fn combat_selection(input: combat::CombatSelection) -> combat::CombatChoice {
    let entry = match input.domain {
        combat::CombatDomain::Attack => Entry::AttackSelection,
        combat::CombatDomain::Defence => Entry::DefenceSelection,
    };
    decide(entry, || input.winner())
}

pub(crate) fn melee_score(input: combat::MeleeScore) -> i32 {
    decide(Entry::MeleeScore, || input.score())
}

pub(crate) fn melee_target(input: combat::MeleeTarget) -> bool {
    decide(Entry::MeleeTarget, || input.preferred())
}

pub(crate) fn melee_damage(input: combat::MeleeDamage) -> i32 {
    decide(Entry::MeleeDamage, || input.damage())
}

pub(crate) fn melee_hit(input: combat::MeleeHit) -> i32 {
    decide(Entry::MeleeHit, || input.expected_damage())
}

pub(crate) fn melee_priority(input: combat::MeleePriority) -> i32 {
    decide(Entry::MeleePriority, || input.score())
}

pub(crate) fn projectile_damage(
    rule: combat::ProjectileRule,
    damage: i32,
) -> i32 {
    decide(Entry::ProjectileDamage, || rule.damage(damage))
}

pub(crate) fn ranged_target(input: combat::RangedTarget) -> bool {
    decide(Entry::RangedTarget, || input.preferred())
}

pub(crate) fn ammo_choice(input: combat::AmmoChoice) -> bool {
    decide(Entry::AmmoChoice, || input.preferred())
}

pub(crate) fn spell_cost(input: combat::SpellCost) -> i32 {
    decide(Entry::SpellCost, || input.score())
}

pub(crate) fn defence_failure(input: combat::DefenceFailure) -> i32 {
    decide(Entry::DefenceFailure, || input.allowed())
}

pub(crate) fn defence_improvement(
    input: combat::DefenceImprovement,
) -> bool {
    decide(Entry::DefenceImprovement, || input.useful())
}

pub(crate) fn defence_window(input: combat::DefenceWindow) -> bool {
    decide(Entry::DefenceWindow, || input.allows_buff())
}

pub(crate) fn resistance_projection(
    profile: combat::ResistanceProfile,
) -> combat::ResistancePlan {
    decide(Entry::ResistanceProjection, || profile.plan())
}

pub(crate) fn attack_wait(input: combat::AttackWait) -> combat::WaitDecision {
    decide(Entry::AttackWait, || input.decision())
}

pub(crate) fn attack_wait_effects() -> combat::WaitEffects {
    decide(Entry::AttackWaitEffects, combat::WaitEffects::plan)
}

pub(crate) fn attack_roll(input: combat::AttackRoll) -> bool {
    decide(Entry::AttackRoll, || input.skip())
}

pub(crate) fn device_failure(input: item::DeviceFailure) -> i32 {
    decide(Entry::DeviceFailure, || input.chance())
}

pub(crate) fn device_ready(
    purpose: item::DeviceUse,
    failure: i32,
) -> bool {
    decide(Entry::DeviceReadiness, || purpose.ready(failure))
}

pub(crate) fn activation_match(
    rule: item::ActivationRule,
    item: item::ActivationItem,
) -> bool {
    decide(Entry::ActivationMatch, || rule.matches(item))
}

pub(crate) fn pack_slot<I: Iterator<Item = item::PackItem>>(
    request: item::PackRequest,
    items: impl Fn() -> I,
) -> i32 {
    decide(Entry::PackSlot, || request.select(items()))
}

pub(crate) fn wear_selection_check(input: wear_selection::Check) -> bool {
    decide(Entry::WearSelectionCheck, || input.matches())
}

pub(crate) fn wear_preferred(
    input: equipment::WearPreference,
) -> bool {
    decide(Entry::WearPreference, || input.preferred())
}

pub(crate) fn backup_swap(input: equipment::BackupSwap) -> i32 {
    decide(Entry::BackupSwap, || input.choice())
}

pub(crate) fn trade_quantity(input: town::TradeQuantity) -> i32 {
    decide(Entry::TradeQuantity, || input.amount())
}

pub(crate) fn store_price(input: town::StorePrice) -> i32 {
    decide(Entry::StorePrice, || input.total())
}

pub(crate) fn trade_preferred(
    input: town::TradePreference,
) -> bool {
    decide(Entry::TradePreference, || input.preferred())
}

pub(crate) fn trade_keys(menu: town::TradeMenu) -> town::TradeKeys {
    decide(Entry::TradeKeys, || menu.keys())
}

pub(crate) fn flow_risk(input: navigation::FlowRisk) -> i32 {
    decide(Entry::FlowRisk, || input.limit())
}

pub(crate) fn flow_budget(input: navigation::FlowBudget) -> bool {
    decide(Entry::FlowBudget, || input.can_expand())
}

pub(crate) fn flow_tie(
    input: navigation::FlowTie,
) -> navigation::FlowTiePlan {
    decide(Entry::FlowTie, || input.plan())
}

pub(crate) fn flow_cell(
    input: navigation::FlowCell,
) -> navigation::FlowCellPlan {
    decide(Entry::FlowCell, || input.plan())
}

pub(crate) fn stair_allowed(
    input: navigation::StairEligibility,
) -> bool {
    decide(Entry::StairEligibility, || input.allowed())
}

pub(crate) fn up_stair_search(
    input: navigation::UpStairSearch,
) -> navigation::StairSpread {
    decide(Entry::UpStairSearch, || input.spread())
}

pub(crate) fn dungeon_plan(
    phase: dungeon::DungeonPhase,
) -> dungeon::DungeonPlan {
    decide(Entry::DungeonPlan, || phase.plan())
}

pub(crate) fn level_stay(input: dungeon::LevelStay) -> i32 {
    decide(Entry::LevelStay, || input.turns())
}

pub(crate) fn level_timeout(
    input: dungeon::LevelTimeout,
) -> dungeon::TimeoutAction {
    decide(Entry::LevelTimeout, || input.action())
}

pub(crate) fn shop_rotation_hold(
    input: dungeon::ShopRotationHold,
) -> bool {
    decide(Entry::ShopRotationHold, || input.applies())
}

pub(crate) fn level_exit_start(
    input: dungeon::LevelExitStart,
) -> dungeon::ExitStartAction {
    decide(Entry::LevelExitStart, || input.action())
}

pub(crate) fn heading_check(
    input: departure::HeadingCheck,
) -> bool {
    decide(Entry::DepartureHeading, || input.applies())
}

pub(crate) fn return_check(
    input: departure::ReturnCheck,
) -> bool {
    decide(Entry::DepartureReturn, || input.applies())
}

pub(crate) fn travel_check(
    input: departure::TravelCheck,
) -> bool {
    decide(Entry::DepartureTravel, || input.applies())
}

pub(crate) fn town_restock(
    input: departure::TownRestock,
) -> bool {
    decide(Entry::TownDeparture, || input.applies())
}

pub(crate) fn town_recall(
    input: departure::TownRecall,
) -> departure::TownRecallStatus {
    decide(Entry::TownDeparture, || input.status())
}

pub(crate) fn startup_clock(
    now: i32,
) -> startup::ClockAction {
    decide(Entry::DungeonStartup, || startup::clock_action(now))
}

pub(crate) fn startup_check(input: startup::StartupCheck) -> bool {
    decide(Entry::DungeonStartup, || input.applies())
}

pub(crate) fn light_check(input: light::LightCheck) -> bool {
    decide(Entry::EmergencyLight, || input.applies())
}

pub(crate) fn light_grid(
    input: light::LightGrid,
) -> light::GridLightAction {
    decide(Entry::EmergencyLight, || input.action())
}

pub(crate) fn scum_check(input: fallback::ScumCheck) -> bool {
    decide(Entry::StairScumming, || input.applies())
}

pub(crate) fn bravery_check(
    input: fallback::BraveryCheck,
) -> bool {
    decide(Entry::BraveryFallback, || input.applies())
}

pub(crate) fn bravery_escape_plan(
    stage: fallback::EscapeStage,
) -> fallback::EscapePlan {
    decide(Entry::BraveryFallback, || stage.plan())
}

pub(crate) fn restock(
    input: prepared::Restock,
) -> Option<&'static str> {
    decide(
        Entry::Restock,
        || prepared::SupplyReason(input.reason()),
    ).0
}

pub(crate) fn preparation_check(
    input: prepared::PreparationCheck,
) -> bool {
    decide(Entry::Preparation, || input.applies())
}

pub(crate) fn minimum_route<S>(
    state: &mut S,
    depth: i32,
    ready_morgoth: impl FnOnce(&S) -> i32,
    write_ready: impl FnMut(&mut S, i32),
    king: impl FnOnce(&S) -> bool,
    early: impl FnOnce(&S) -> minimum::EarlyMinimum,
    late: impl FnOnce(&S, bool) -> minimum::LateMinimum,
) -> Option<&'static str> {
    decide(Entry::MinimumRoute, || {
        minimum::run(state, depth, ready_morgoth, write_ready, king, early, late)
    })
}

pub(crate) fn minimum_early(
    input: minimum::EarlyMinimum,
) -> Option<&'static str> {
    decide(
        Entry::MinimumEarly,
        || prepared::SupplyReason(input.reason()),
    ).0
}

pub(crate) fn minimum_late(
    input: minimum::LateMinimum,
) -> Option<&'static str> {
    decide(
        Entry::MinimumLate,
        || prepared::SupplyReason(input.reason()),
    ).0
}

pub(crate) fn weapon_power(
    input: impl FnOnce() -> power::WeaponPower,
) -> i32 {
    decide_observed(Entry::WeaponPower, input, |input| input.score()).total()
}

pub(crate) fn launcher_power(
    input: impl FnOnce() -> power::LauncherPower,
) -> i32 {
    decide_observed(Entry::LauncherPower, input, |input| input.score()).total()
}

pub(crate) fn mobility_power(
    input: impl FnOnce() -> power::MobilityPower,
) -> i32 {
    decide_observed(Entry::MobilityPower, input, |input| input.score()).total()
}

pub(crate) fn attribute_power(
    input: power::AttributePower,
) -> i32 {
    decide(
        Entry::AttributePower,
        || input.score(),
    ).total()
}

pub(crate) fn equipment_flags(
    input: impl FnOnce() -> power::EquipmentFlags,
) -> i32 {
    decide_observed(Entry::EquipmentFlags, input, |input| input.score()).total()
}

pub(crate) fn activation_power(
    ids: &crate::borg_item_activation::ActivationIds,
    class: equipment_details::ScoringClass,
    level: i32,
    counts: &[i32],
) -> i32 {
    decide(
        Entry::ActivationPower,
        || equipment_details::activation_power(ids, class, level, counts),
    )
}

pub(crate) fn equipment_protection(
    input: equipment_details::EquipmentProtection,
) -> i32 {
    decide(
        Entry::EquipmentProtection,
        || input.score(),
    ).total()
}

pub(crate) fn inventory_supplies(
    input: impl FnOnce() -> inventory_power::InventorySupplies,
) -> i32 {
    decide_observed(Entry::InventorySupplies, input, |input| input.score()).total()
}

pub(crate) fn inventory_stats(
    input: inventory_valuation::StatPower,
) -> i32 {
    decide(Entry::InventoryStats, || input.score())
}

pub(crate) fn inventory_utility(
    input: inventory_valuation::PackUtility,
) -> i32 {
    decide(Entry::InventoryUtility, || input.score())
}

pub(crate) fn digger_power(
    input: inventory_valuation::DiggerPower,
) -> i32 {
    decide(Entry::DiggerPower, || input.score())
}

pub(crate) fn book_power(
    input: inventory_valuation::BookPower<'_>,
) -> i32 {
    decide(Entry::BookPower, || input.score())
}

pub(crate) fn pack_encumbrance(
    input: inventory_valuation::Encumbrance,
) -> i32 {
    decide(Entry::PackEncumbrance, || input.score())
}

pub(crate) fn formula_adjustments(
    input: inventory_valuation::FormulaAdjustments,
) -> i32 {
    decide(Entry::FormulaAdjustments, || input.score())
}

pub(crate) fn home_equipment(
    input: home_power::HomeEquipment<'_>,
) -> i32 {
    decide(Entry::HomeEquipment, || input.score())
}

pub(crate) fn home_inventory(
    input: home_power::HomeInventory<'_>,
) -> i32 {
    decide(Entry::HomeInventory, || input.score())
}

pub(crate) fn bounce(
    input: dungeon_checks::Bounce,
) -> dungeon_checks::BounceResponse {
    decide(Entry::Bounce, || input.response())
}

pub(crate) fn breeders(
    input: dungeon_checks::Breeders,
) -> dungeon_checks::BreederResponse {
    decide(Entry::Breeders, || input.response())
}

pub(crate) fn dungeon_guard(
    input: dungeon_checks::DungeonGuard,
) -> bool {
    decide(Entry::DungeonGuard, || input.applies())
}

pub(crate) fn money_rest_turns(level: i32) -> i32 {
    decide(Entry::MoneyRest, || dungeon_checks::money_rest_turns(level))
}

pub(crate) fn money_movement(
    input: dungeon_checks::MoneyMovement,
) -> bool {
    decide(Entry::MoneyMovement, || input.applies())
}

pub(crate) fn excavation_plan() -> dungeon_checks::ExcavationPlan {
    decide(Entry::ExcavationPlan, dungeon_checks::ExcavationPlan::choose)
}

pub(crate) fn swap_value<'a>(input: impl FnOnce() -> swap_power::SwapPower<'a>) -> i32 {
    decide_observed(Entry::SwapValue, input, |input| input.score())
}

pub(crate) fn swap_preferred(
    input: swap_power::SwapPreference,
) -> bool {
    decide(Entry::SwapPreference, || input.preferred())
}

pub(crate) fn swap_check(
    input: swap_power::SwapCheck,
) -> bool {
    decide(Entry::SwapCheck, || input.applies())
}

pub(crate) fn swap_enchant(
    input: swap_power::SwapEnchant,
) -> i32 {
    decide(Entry::SwapEnchant, || input.target())
}

pub(crate) fn shop_urgency(
    input: shop_route::ShopNeeds,
) -> shop_route::ShopUrgency {
    decide(Entry::ShopUrgency, || input.urgency())
}

pub(crate) fn shop_guard(
    input: shop_route::ShopGuard,
) -> bool {
    decide(Entry::ShopGuard, || input.applies())
}

pub(crate) fn shop_plan(
    input: shop_route::ShopPhase,
) -> shop_route::ShopPlan {
    decide(Entry::ShopPlan, || input.plan())
}

pub(crate) fn sell_greed(input: sell_count::SellGreed) -> i32 {
    decide(Entry::SellGreed, || input.threshold())
}

pub(crate) fn disposal_check(input: disposal::DisposalCheck) -> bool {
    decide(Entry::DisposalCheck, || input.applies())
}

pub(crate) fn disposal_value(input: disposal::DisposalValue) -> i32 {
    decide(Entry::DisposalValue, || input.score())
}

pub(crate) fn use_check(input: use_items::UseCheck) -> bool {
    decide(Entry::UseCheck, || input.applies())
}

pub(crate) fn use_order() -> use_items::UseOrder {
    decide(Entry::UseOrder, use_items::utility_order)
}

pub(crate) fn magic_play_check(input: magic_play::Check) -> bool {
    decide(Entry::MagicPlayCheck, || input.applies())
}

pub(crate) fn magic_test_prompt(
    effect: u32, aims: bool,
) -> magic_play::TestPrompt {
    decide(Entry::MagicTestPrompt, || magic_play::test_prompt(effect, aims))
}

pub(crate) fn floor_item_check(input: floor_items::Check) -> bool {
    decide(Entry::FloorItemCheck, || input.allowed())
}

pub(crate) fn floor_item_stair(input: floor_items::StairChoice) -> bool {
    decide(Entry::FloorItemStair, || input.preferred())
}

pub(crate) fn floor_item_capacity(slot_size: i32, fast_shots: bool) -> i32 {
    decide(Entry::FloorItemCapacity, || floor_items::quiver_capacity(slot_size, fast_shots))
}

pub(crate) fn floor_item_flow(purpose: floor_items::Purpose, viewable: bool) -> floor_items::Flow {
    decide(Entry::FloorItemFlow, || purpose.flow(viewable))
}

pub(crate) fn exploration_leash(input: navigation::ExplorationLeash) -> i32 {
    decide(Entry::ExplorationLeash, || input.distance())
}

pub(crate) fn route_leash(input: navigation::RouteLeash) -> bool {
    decide(Entry::RouteLeash, || input.applies())
}

pub(crate) fn stair_prep_order() -> stair_prep::PrepOrder {
    decide(Entry::StairPrepOrder, stair_prep::order)
}

pub(crate) fn stair_prep_check(input: stair_prep::Check) -> bool {
    decide(Entry::StairPrepCheck, || input.eligible())
}

pub(crate) fn stair_prep_failure() -> i32 {
    decide(Entry::StairPrepFailure, || stair_prep::FAILURE)
}

pub(crate) fn stair_prep_spells(prep: stair_prep::Prep) -> stair_prep::Spells {
    decide(Entry::StairPrepSpells, || prep.spells())
}

pub(crate) fn stair_prep_rest(prep: stair_prep::Prep) -> permanent_buffs::Rest {
    decide(Entry::StairPrepRest, || prep.rest())
}

pub(crate) fn monster_aim_check(input: monster_aim::Check) -> bool {
    decide(Entry::MonsterAimCheck, || input.allowed())
}

pub(crate) fn monster_aim_sources() -> monster_aim::Sources {
    decide(Entry::MonsterAimSources, monster_aim::sources)
}

pub(crate) fn monster_aim_offsets() -> monster_aim::Offsets {
    decide(Entry::MonsterAimOffsets, monster_aim::offsets)
}

pub(crate) fn monster_dig_check(input: monster_dig::Check) -> bool {
    decide(Entry::MonsterDigCheck, || input.allowed())
}

pub(crate) fn monster_dig_sources() -> monster_dig::Sources {
    decide(Entry::MonsterDigSources, monster_dig::sources)
}

pub(crate) fn monster_dig_placements() -> monster_dig::Placements {
    decide(Entry::MonsterDigPlacements, monster_dig::placements)
}

pub(crate) fn monster_dig_rank(input: monster_dig::DistanceRank) -> bool {
    decide(Entry::MonsterDigRank, || input.preferred())
}

pub(crate) fn monster_dig_range(route: monster_dig::Route) -> i32 {
    decide(Entry::MonsterDigRange, || monster_dig::range(route))
}

pub(crate) fn dark_target(feature: u32) -> dark_flow::Target {
    decide(Entry::DarkTarget, || dark_flow::target(feature))
}

pub(crate) fn dark_check(input: dark_flow::Check) -> bool {
    decide(Entry::DarkCheck, || input.allowed())
}

pub(crate) fn dark_clumsy(physical: i32, magical: i32, level: i32) -> bool {
    decide(Entry::DarkClumsy, || dark_flow::clumsy(physical, magical, level))
}

pub(crate) fn dark_methods(near: bool) -> dark_flow::Methods {
    decide(Entry::DarkMethods, || dark_flow::methods(near))
}

pub(crate) fn dark_extent(input: dark_flow::Extent) -> i32 {
    decide(Entry::DarkExtent, || input.distance())
}

pub(crate) fn terrain_flow_check(input: terrain_flow::Check) -> bool {
    decide(Entry::TerrainFlowCheck, || input.allowed())
}

pub(crate) fn terrain_flow_rock(twitch: i32) -> u8 {
    decide(Entry::TerrainFlowRock, || terrain_flow::minimum_vein(twitch))
}

pub(crate) fn terrain_flow_plan(route: terrain_flow::Route, nearness: i32, viewable: bool) -> terrain_flow::Plan {
    decide(Entry::TerrainFlowPlan, || route.plan(nearness, viewable))
}

pub(crate) fn recovery_flow_check(input: recovery_flow::Check) -> bool {
    decide(Entry::RecoveryFlowCheck, || input.allowed())
}

pub(crate) fn recovery_flow_shapes() -> recovery_flow::Shapes {
    decide(Entry::RecoveryFlowShapes, recovery_flow::shapes)
}

pub(crate) fn recovery_flow_radius() -> i32 {
    decide(Entry::RecoveryFlowRadius, || recovery_flow::SCAN_RADIUS)
}

pub(crate) fn secret_door_check(input: secret_door_flow::Check) -> bool {
    decide(Entry::SecretDoorCheck, || input.allowed())
}

pub(crate) fn secret_door_evidence(near: [secret_door_flow::Grid; 8]) -> secret_door_flow::Evidence {
    decide(Entry::SecretDoorEvidence, || secret_door_flow::evidence(near))
}

pub(crate) fn secret_door_value(input: secret_door_flow::SearchScore) -> i32 {
    decide(Entry::SecretDoorValue, || input.value())
}

pub(crate) fn secret_door_count(count: u8) -> u8 {
    decide(Entry::SecretDoorCount, || secret_door_flow::next_search_count(count))
}

pub(crate) fn rest_safety_check(input: rest_safety::Check) -> bool {
    decide(Entry::RestSafetyCheck, || input.allowed())
}

pub(crate) fn twitchy_methods() -> twitchy::Methods {
    decide(Entry::TwitchyMethods, twitchy::methods)
}

pub(crate) fn twitchy_draw(direction: i32, remaining: i32) -> twitchy::Draw {
    decide(Entry::TwitchyDraw, || twitchy::draw(direction, remaining))
}

pub(crate) fn twitchy_cell(input: twitchy::Cell) -> bool {
    decide(Entry::TwitchyCell, || input.passable())
}

pub(crate) fn twitchy_move(direction: i32, afraid: bool, boxed: bool) -> twitchy::Move {
    decide(Entry::TwitchyMove, || twitchy::movement(direction, afraid, boxed))
}

pub(crate) fn glyph_flow_check(input: glyph_flow::Check) -> bool {
    decide(Entry::GlyphFlowCheck, || input.applies())
}

pub(crate) fn glyph_center(input: glyph_flow::Center) -> i32 {
    decide(Entry::GlyphCenter, || input.value())
}

pub(crate) fn glyph_rim(cost: i32) -> i32 {
    decide(Entry::GlyphRim, || glyph_flow::rim_value(cost))
}

pub(crate) fn glyph_methods() -> glyph_flow::Methods {
    decide(Entry::GlyphMethods, glyph_flow::methods)
}

pub(crate) fn local_direction(input: local_navigation::DirectionInput) -> local_navigation::Directions {
    decide(Entry::LocalDirection, || input.directions())
}

pub(crate) fn local_shop_entry(x: i32, y: i32, player_x: i32, player_y: i32) -> local_navigation::ShopEntry {
    decide(Entry::LocalShopEntry, || local_navigation::shop_entry(x, y, player_x, player_y))
}

pub(crate) fn monster_pursuit_check(input: monster_pursuit::Check) -> bool {
    decide(Entry::MonsterPursuitCheck, || input.allowed())
}

pub(crate) fn monster_pursuit_stair(best: i32, distance: i32) -> bool {
    decide(Entry::MonsterPursuitStair, || monster_pursuit::closer_stair(best, distance))
}

pub(crate) fn monster_pursuit_hall_check(input: monster_pursuit::HallCheck) -> bool {
    decide(Entry::MonsterPursuitHallCheck, || input.applies())
}

pub(crate) fn monster_pursuit_hall_step(state: monster_pursuit::HallState, step: monster_pursuit::HallStep) -> monster_pursuit::HallState {
    decide(Entry::MonsterPursuitHallStep, || state.next(step))
}

pub(crate) fn buff_order() -> permanent_buffs::BuffOrder {
    decide(Entry::BuffOrder, permanent_buffs::order)
}

pub(crate) fn resistance_activation_order() -> permanent_buffs::ResistanceOrder {
    decide(Entry::ResistanceActivationOrder, permanent_buffs::resistance_order)
}

pub(crate) fn buff_gate(input: permanent_buffs::Gate) -> bool {
    decide(Entry::BuffGate, || input.eligible())
}

pub(crate) fn buff_allowed_failure(input: permanent_buffs::Threat) -> i32 {
    decide(Entry::BuffFailure, || input.allowed_failure())
}

pub(crate) fn buff_preferred(best: i32, candidate: permanent_buffs::Choice) -> bool {
    decide(Entry::BuffPreference, || permanent_buffs::preferred(best, candidate))
}

pub(crate) fn buff_result(buff: permanent_buffs::Buff, phase: permanent_buffs::Phase) -> permanent_buffs::Result {
    decide(Entry::BuffResult, || buff.result(phase))
}

pub(crate) fn decurse_eligibility(input: decurse::Eligibility) -> bool {
    decide(Entry::DecurseEligibility, || input.applies())
}

pub(crate) fn decurse_methods() -> decurse::Methods {
    decide(Entry::DecurseMethods, decurse::methods)
}

pub(crate) fn decurse_target(input: decurse::Request) -> decurse::Target {
    decide(Entry::DecurseTarget, || input.target())
}

pub(crate) fn maintenance_check(input: item_maintenance::Check) -> bool {
    decide(Entry::MaintenanceCheck, || input.applies())
}

pub(crate) fn identify_score(input: item_maintenance::IdentifyScore) -> i32 {
    decide(Entry::IdentifyScore, || input.score())
}

pub(crate) fn maintenance_plan(stage: item_maintenance::Stage) -> item_maintenance::Plan {
    decide(Entry::MaintenancePlan, || stage.plan())
}

pub(crate) fn use_plan(
    stage: use_items::UseStage,
) -> use_items::UsePlan {
    decide(Entry::UsePlan, || stage.plan())
}

pub(crate) fn cleanup_check(input: cleanup::CleanupCheck) -> bool {
    decide(Entry::CleanupCheck, || input.applies())
}

pub(crate) fn quiver_capacity(stack_limit: i32, slots: i32, martial: bool) -> i32 {
    decide(Entry::QuiverCapacity, || cleanup::quiver_capacity(stack_limit, slots, martial))
}

pub(crate) fn removal_preference(after: i32, baseline: i32) -> bool {
    decide(Entry::RemovalPreference, || cleanup::accepts_removal(after, baseline))
}

pub(crate) fn disposal_rank(input: disposal::DisposalCheck) -> bool {
    decide(Entry::DisposalRank, || input.applies())
}

pub(crate) fn junk_guard(input: junk::JunkGuard) -> bool {
    decide(Entry::JunkGuard, || input.applies())
}

pub(crate) fn junk_value(input: junk::JunkValue) -> i32 {
    decide(Entry::JunkValue, || input.score())
}

pub(crate) fn junk_preference(after: i32, best: i32) -> bool {
    decide(
        Entry::JunkPreference, || junk::prefers_trial(after, best),
    )
}

pub(crate) fn sell_count_check(
    input: sell_count::SellCountCheck,
) -> bool {
    decide(Entry::SellCountCheck, || input.applies())
}

pub(crate) fn stair_leash(
    input: navigation::StairLeash,
) -> navigation::LeashDecision {
    decide(Entry::StairLeash, || input.decision())
}

pub(crate) fn recall_wait(input: navigation::RecallWait) -> bool {
    decide(Entry::RecallWait, || input.should_wait())
}

pub(crate) fn direct_grid(
    path: navigation::DirectPath,
    distance: i32,
) -> navigation::DirectGrid {
    decide(Entry::DirectGrid, || path.grid(distance))
}

pub(crate) fn caution_move(
    step: caution::CautionStep,
) -> caution::MovePlan {
    decide(
        Entry::CautionMove,
        || step.plan(),
    )
}

pub(crate) fn critical_escape_plan() -> escape::CriticalEscapePlan {
    decide(Entry::CriticalEscape, escape::CriticalEscapePlan::new)
}

pub(crate) fn standard_escape_attempts(
    stage: escape::StandardEscapeStage,
    allow_fail: i32,
) -> impl Iterator<Item = escape::DirectEscape> {
    decide(Entry::StandardEscape, || stage.attempts(allow_fail))
}

pub(crate) fn emergency_plan() -> escape::EmergencyPlan {
    decide(Entry::EmergencyEscape, escape::EmergencyPlan::new)
}

pub(crate) fn combat_healing(
    input: recovery::CombatHealing,
) -> recovery::HealingAmounts {
    decide(Entry::CombatHealing, || input.amounts())
}

pub(crate) fn combat_healing_roll(
    input: recovery::CombatHealingRoll,
) -> bool {
    decide(Entry::CombatHealingRoll, || input.defer())
}

pub(crate) fn rest_needed(
    need: recovery::RestNeed,
) -> bool {
    decide(Entry::RestNeed, || need.needs_rest())
}

pub(crate) fn combat_cure(
    cure: recovery::cures::CombatCure,
) -> recovery::cures::CombatCurePlan {
    decide(Entry::CombatCure, || cure.plan())
}

pub(crate) fn cheap_recovery() -> recovery::cures::CheapPlan {
    decide(Entry::CheapRecovery, recovery::cures::CheapPlan::new)
}

pub(crate) fn later_recovery() -> recovery::cures::LaterPlan {
    decide(Entry::LaterRecovery, recovery::cures::LaterPlan::new)
}

pub(crate) fn reduced_blow(
    input: assessment::BlowDamage,
) -> i32 {
    decide(Entry::ReducedBlow, || input.reduced())
}

pub(crate) fn blow_hit_chance(
    input: assessment::BlowHit,
) -> i32 {
    decide(Entry::BlowHitChance, || input.chance())
}

pub(crate) fn elemental_blow(
    input: assessment::ElementalBlow,
) -> i32 {
    decide(Entry::ElementalBlow, || input.score())
}

pub(crate) fn status_blow(
    input: assessment::StatusBlow,
) -> i32 {
    decide(Entry::StatusBlow, || input.score())
}

pub(crate) fn loss_blow(
    input: assessment::LossBlow,
) -> i32 {
    decide(Entry::LossBlow, || input.score())
}

pub(crate) fn blow_armor(
    input: assessment::BlowArmor,
) -> i16 {
    decide(Entry::BlowArmor, || input.effective())
}

pub(crate) fn impact_blow(
    input: assessment::ImpactBlow,
) -> assessment::DamageThreat {
    decide(Entry::ImpactBlow, || input.score())
}

pub(crate) fn elemental_spell(
    input: assessment::ElementalSpell,
) -> assessment::DamageThreat {
    decide(Entry::ElementalSpell, || input.score())
}

pub(crate) fn summon_threat(
    input: assessment::SummonThreat,
) -> i32 {
    decide(Entry::SummonThreat, || input.fear())
}

pub(crate) fn spell_effect_threat(
    input: assessment::SpellEffectThreat,
) -> i32 {
    decide(Entry::SpellEffectThreat, || input.score())
}

pub(crate) fn spell_mean(
    input: assessment::SpellMean,
) -> i32 {
    decide(Entry::SpellMean, || input.score())
}

pub(crate) fn spell_score(
    input: assessment::SpellScore,
) -> i32 {
    decide(Entry::SpellScore, || input.score())
}

pub(crate) fn utility_spell(
    input: assessment::UtilitySpell,
) -> assessment::DamageThreat {
    decide(Entry::UtilitySpell, || input.score())
}

pub(crate) fn breath_threat(
    input: assessment::BreathThreat,
) -> assessment::DamageThreat {
    decide(Entry::BreathThreat, || input.score())
}

pub(crate) fn special_spell_threat(
    input: assessment::SpecialSpellThreat,
) -> assessment::DamageThreat {
    decide(Entry::SpecialSpellThreat, || input.score())
}

pub(crate) fn stair_rule(
    input: caution::StairRule,
) -> caution::StairChange {
    decide(Entry::StairRule, || input.change())
}

pub(crate) fn back_away_danger(
    input: caution::BackAwayDanger,
) -> bool {
    decide(Entry::BackAwayDanger, || input.accept())
}

pub(crate) fn back_away_tie(
    input: caution::BackAwayTie,
) -> bool {
    decide(Entry::BackAwayTie, || input.accept())
}

// Called by the build-only borgh adapter. Normal gameplay never opens a
// receipt. The per-process counters also cover multiple lives in one run.
#[allow(dead_code)]
pub(crate) fn write_receipt(summary: Option<&Path>) -> io::Result<()> {
    if !observing() {
        return Ok(());
    }
    let summary = summary.ok_or_else(|| io::Error::other("BORG_SHADOW requires -summary"))?;
    let path = summary.with_file_name("track-r.json");
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    let calls = CALLS.lock().unwrap();
    writeln!(
        file,
        "{{\"schema\":\"borg-rs/track-r@2\",\"mode\":\"full\",\"entries\":{{",
    )?;
    for (index, entry) in ENTRIES.iter().enumerate() {
        if index != 0 {
            writeln!(file, ",")?;
        }
        write!(
            file,
            "\"{}\":{{\"calls\":{},\"mismatches\":0,\"first\":null}}",
            entry.name(),
            calls[*entry as usize],
        )?;
    }
    writeln!(file, "}},\"legacy_policy_callbacks\":0}}")?;

    let path = summary.with_file_name("track-r-effects.jsonl");
    let mut trace = BufWriter::new(OpenOptions::new().write(true).create_new(true).open(path)?);
    for effect in EFFECTS.lock().unwrap().iter() {
        effect.write(&mut trace)?;
    }
    trace.flush()
}
pub(crate) fn shoot_scoot_check(input: shoot_scoot::Check) -> bool {
    decide(Entry::ShootScootCheck, || input.allowed())
}


pub(crate) fn light_upkeep(input: light_equipment::Light) -> light_equipment::Upkeep {
    decide(Entry::LightUpkeep, || input.upkeep())
}

pub(crate) fn beam_rays() -> light_equipment::Rays {
    decide(Entry::BeamRays, light_equipment::rays)
}

pub(crate) fn beam_bounds(ray: light_equipment::Ray, x: i32, y: i32, radius: i32, width: i32, height: i32) -> bool {
    decide(Entry::BeamBounds, || ray.inside(x, y, radius, width, height))
}

pub(crate) fn beam_allowed(dir: i32, available: bool, blocked: bool, near_panel_edge: bool) -> bool {
    decide(Entry::BeamAllowed, || light_equipment::beam_allowed(dir, available, blocked, near_panel_edge))
}

pub(crate) fn beam_sources() -> light_equipment::BeamSources {
    decide(Entry::BeamSources, light_equipment::beam_sources)
}


pub(crate) fn detection_eligibility(input: light_detection::Eligibility) -> bool {
    decide(Entry::DetectionEligibility, || input.allowed())
}

pub(crate) fn detection_order() -> light_detection::Order {
    decide(Entry::DetectionOrder, light_detection::order)
}

pub(crate) fn detection_needed(
    action: light_detection::Detection,
    panel: light_detection::Panel,
    time: light_detection::Cooldowns,
) -> bool {
    decide(Entry::DetectionNeeded, || action.needed(panel, time))
}


pub(crate) fn detection_sources(
    action: light_detection::Detection,
) -> light_detection::Sources {
    decide(Entry::DetectionSources, || action.sources())
}


pub(crate) fn room_light_check(input: room_lighting::Check) -> bool {
    decide(Entry::RoomLightCheck, || input.allowed())
}

pub(crate) fn room_light_scan(radius: i32, vanilla: bool) -> room_lighting::Scan {
    decide(Entry::RoomLightScan, || room_lighting::light_scan(radius, vanilla))
}

pub(crate) fn room_light_sources(action: room_lighting::Action) -> room_lighting::Sources {
    decide(Entry::RoomLightSources, || action.sources())
}


pub(crate) fn ring_check(input: rings::Check) -> bool {
    decide(Entry::RingCheck, || input.allowed())
}

pub(crate) fn ring_swap(input: rings::Fingers) -> rings::Swap {
    decide(Entry::RingSwap, || input.swap())
}

pub(crate) fn ring_score(one_ring: bool, measured: i32, baseline: i32) -> i32 {
    decide(Entry::RingScore, || rings::score(one_ring, measured, baseline))
}


pub(crate) fn wear_recharge_candidate(input: wear_recharge::Candidate) -> bool {
    decide(Entry::WearRechargeCandidate, || input.wanted())
}

pub(crate) fn wear_recharge_action(
    equipped: bool, rod: bool, wearable: bool,
) -> wear_recharge::Action {
    decide(Entry::WearRechargeAction, || wear_recharge::action(equipped, rod, wearable))
}

pub(crate) fn targeted_escape_check(input: targeted_escape::Check) -> bool {
    decide(Entry::TargetedEscapeCheck, || input.allowed())
}


pub(crate) fn live_town_check(input: live_town::Check) -> bool {
    decide(Entry::LiveTownCheck, || input.matches())
}

pub(crate) fn live_town_visit(depth: i32, disabled: bool, manual: Option<i16>) -> live_town::Visit {
    decide(Entry::LiveTownVisit, || live_town::visit(depth, disabled, manual))
}

pub(crate) fn live_town_destination(
    action: crate::borg_town_shadow::TownAction,
) -> live_town::Destination {
    decide(Entry::LiveTownDestination, || live_town::destination(action))
}

pub(crate) fn live_town_transaction(input: live_town::TransactionCheck) -> bool {
    decide(Entry::LiveTownTransaction, || input.matches())
}

pub(crate) fn live_town_dispatch(code: i64) -> live_town::Dispatch {
    decide(Entry::LiveTownDispatch, || live_town::dispatch(code))
}

pub(crate) fn trip_check(input: trip_policy::Check) -> bool {
    decide(Entry::TripCheck, || input.matches())
}

pub(crate) fn trip_decision(
    input: &crate::borg_trip::TripInputs, params: &crate::borg_trip::TripParams,
) -> crate::borg_trip::Decision {
    decide(Entry::TripDecision, || trip_policy::decision(input, params))
}

pub(crate) fn trip_heading(
    action: crate::borg_trip::Action, input: trip_policy::Heading,
) -> trip_policy::Heading {
    decide(Entry::TripHeading, || trip_policy::apply(action, input))
}

pub(crate) fn best_equipment_slot(index: i32, wield: i32) -> u16 {
    decide(Entry::BestEquipmentSlot, || best_equipment::slot_at(index, wield))
}

pub(crate) fn best_equipment_check(input: best_equipment::Check) -> bool {
    decide(Entry::BestEquipmentCheck, || input.allowed())
}

pub(crate) fn best_equipment_next(input: best_equipment::Step) -> bool {
    decide(Entry::BestEquipmentNext, || input.matches())
}

pub(crate) fn best_equipment_move(home: bool, occupied: bool) -> best_equipment::Movement {
    decide(Entry::BestEquipmentMove, || best_equipment::movement(home, occupied))
}

pub(crate) fn flow_contact_check(input: flow_contact::Check) -> bool {
    decide(Entry::FlowContactCheck, || input.matches())
}

pub(crate) fn flow_terrain_check(input: flow_terrain::Check) -> bool {
    decide(Entry::FlowTerrainCheck, || input.matches())
}

pub(crate) fn flow_digging_threshold(feature: u32, twitch: i32) -> i32 {
    decide(Entry::FlowDiggingThreshold, || flow_terrain::digging_threshold(feature, twitch))
}

pub(crate) fn flow_melt_sources() -> flow_terrain::MeltSources {
    decide(Entry::FlowMeltSources, flow_terrain::melt_sources)
}

pub(crate) fn caution_lifecycle_check(input: caution_lifecycle::Check) -> bool {
    decide(Entry::CautionLifecycleCheck, || input.matches())
}

pub(crate) fn caution_bailout_order() -> caution_lifecycle::BailoutOrder {
    decide(Entry::CautionBailoutOrder, caution_lifecycle::bailout_order)
}

pub(crate) fn late_caution_check(input: late_caution::Check) -> bool {
    decide(Entry::LateCautionCheck, || input.matches())
}

pub(crate) fn late_cure_order(
    situation: late_caution::CureSituation,
) -> &'static [late_caution::Cure] {
    decide(Entry::LateCureOrder, || late_caution::cures(situation)).0
}

pub(crate) fn recall_check(input: recall::Check) -> bool {
    decide(Entry::RecallCheck, || input.matches())
}

pub(crate) fn recall_depth(input: recall::Depth) -> recall::Answer {
    decide(Entry::RecallDepth, || input.answer())
}

pub(crate) fn recall_order(stage: recall::Stage) -> &'static [recall::Method] {
    decide(Entry::RecallOrder, || recall::methods(stage)).0
}

pub(crate) fn caution_travel_check(input: caution_travel::Check) -> bool {
    decide(Entry::CautionTravelCheck, || input.matches())
}

pub(crate) fn caution_food_order() -> caution_travel::FoodOrder {
    decide(Entry::CautionFoodOrder, caution_travel::food_order)
}

pub(crate) fn escape_spacing_check(input: escape_spacing::Check) -> bool {
    decide(Entry::EscapeSpacingCheck, || input.matches())
}

pub(crate) fn escape_stair_proximity(distance: Option<i32>) -> i32 {
    decide(Entry::EscapeStairProximity, || escape_spacing::stair_proximity(distance))
}

pub(crate) fn escape_tier(
    input: impl FnOnce() -> escape_tiers::Threat, tier: escape_tiers::Tier,
) -> bool {
    decide_observed(Entry::EscapeTier, input, |input| input.eligible(tier))
}

pub(crate) fn escape_landing_check(input: escape_landing::Check) -> bool {
    decide(Entry::EscapeLandingCheck, || input.matches())
}

pub(crate) fn level_escape_check(input: level_escape::Check) -> bool {
    decide(Entry::LevelEscapeCheck, || input.matches())
}

pub(crate) fn level_escape_methods(allow_delayed: bool) -> level_escape::Methods {
    decide(Entry::LevelEscapeMethods, || level_escape::methods(allow_delayed))
}

pub(crate) fn healing_band(wound: healing_ladder::Wound, band: healing_ladder::Band) -> bool {
    decide(Entry::HealingBand, || wound.accepts(band))
}

pub(crate) fn healing_methods(band: healing_ladder::Band) -> healing_ladder::Methods {
    decide(Entry::HealingMethods, || healing_ladder::methods(band))
}

pub(crate) fn questor_stat_drains(input: questor_healing::Drains) -> i32 {
    decide(Entry::QuestorStatDrains, || input.urgency())
}

pub(crate) fn questor_healing_check(input: questor_healing::Check) -> bool {
    decide(Entry::QuestorHealingCheck, || input.matches())
}

pub(crate) fn questor_healing_order() -> questor_healing::Order {
    decide(Entry::QuestorHealingOrder, questor_healing::order)
}

pub(crate) fn buying_strategy(input: buying_strategy::Settings) -> buying_strategy::BuyingStrategy {
    decide(Entry::BuyingStrategy, || input.strategy())
}

pub(crate) fn buying_strategy_check(input: buying_strategy::Check) -> bool {
    decide(Entry::BuyingStrategyCheck, || input.matches())
}

pub(crate) fn consumable_check(input: consumable_attempts::Check) -> bool {
    decide(Entry::ConsumableCheck, || input.matches())
}

pub(crate) fn combat_condition_check(input: combat_conditions::Check) -> bool {
    decide(Entry::CombatConditionCheck, || input.matches())
}

pub(crate) fn combat_injury_check(input: combat_injury::Check) -> bool {
    decide(Entry::CombatInjuryCheck, || input.matches())
}

pub(crate) fn combat_injury_recipe(stage: combat_injury::Stage) -> combat_injury::Recipe {
    decide(Entry::CombatInjuryRecipe, || combat_injury::recipe(stage))
}

pub(crate) fn physical_defence_check(input: physical_defence::Check) -> bool {
    decide(Entry::PhysicalDefenceCheck, || input.matches())
}

pub(crate) fn physical_buff_result(
    buff: physical_defence::Buff,
) -> physical_defence::Result {
    decide(Entry::PhysicalBuffResult, || physical_defence::result(buff))
}

pub(crate) fn physical_berserk_order(simulation: bool) -> physical_defence::BerserkOrder {
    decide(Entry::PhysicalBerserkOrder, || physical_defence::berserk_order(simulation))
}

pub(crate) fn resistance_defence_sources(
    profile: combat::ResistanceProfile, execution: bool,
) -> resistance_defence::Sources {
    decide(Entry::ResistanceDefenceSources, || resistance_defence::sources(profile, execution))
}

pub(crate) fn resistance_defence_projection(input: resistance_defence::Projection) -> i32 {
    decide(Entry::ResistanceDefenceProjection, || input.adjusted())
}

pub(crate) fn spell_attack_check(input: spell_attack::Check) -> bool {
    decide(Entry::SpellAttackCheck, || input.matches())
}

pub(crate) fn spell_attack_profile(caster: spell_attack::Caster) -> spell_attack::Profile {
    decide(Entry::SpellAttackProfile, || spell_attack::profile(caster))
}

pub(crate) fn spell_attack_failure(unique: bool) -> i32 {
    decide(Entry::SpellAttackFailure, || spell_attack::failure(unique))
}

pub(crate) fn spell_attack_estimate(input: spell_attack::Estimate, level: i32) -> i32 {
    decide(Entry::SpellAttackEstimate, || input.value(level))
}

pub(crate) fn device_attack_check(input: device_attack::Check) -> bool {
    decide(Entry::DeviceAttackCheck, || input.matches())
}

pub(crate) fn device_attack_score(input: device_attack::Score) -> i32 {
    decide(Entry::DeviceAttackScore, || input.adjusted())
}

pub(crate) fn reactive_blessing(input: reactive_speed::Blessing) -> bool {
    decide(Entry::ReactiveBlessing, || input.worthwhile())
}

pub(crate) fn reactive_speed_projection(input: reactive_speed::SpeedProjection) -> i32 {
    decide(Entry::ReactiveSpeedProjection, || input.adjusted())
}

pub(crate) fn reactive_speed_use(input: reactive_speed::SpeedUse) -> bool {
    decide(Entry::ReactiveSpeedUse, || input.worthwhile())
}

pub(crate) fn trip_new_opportunity(input: trip_policy::NewOpportunity) -> bool {
    decide(Entry::TripNewOpportunity, || input.available())
}

pub(crate) fn trip_learning(input: trip_policy::LearningOpportunity) -> trip_policy::Learning {
    decide(Entry::TripLearning, || input.classify())
}

pub(crate) fn threat_reach(input: threat_reach::Reach) -> bool {
    decide(Entry::ThreatReach, || input.allowed())
}

pub(crate) fn threat_reach_adjustment(input: threat_reach::Adjustment) -> i32 {
    decide(Entry::ThreatReachAdjustment, || input.adjusted())
}

pub(crate) fn defensive_ward_check(input: defensive_wards::Check) -> bool {
    decide(Entry::DefensiveWardCheck, || input.matches())
}

pub(crate) fn defensive_ward_score(input: defensive_wards::Score) -> i32 {
    decide(Entry::DefensiveWardScore, || input.adjusted())
}

pub(crate) fn projectile_priority(input: combat::ProjectilePriority) -> i32 {
    decide(Entry::ProjectilePriority, || input.adjusted())
}

pub(crate) fn bolt_target_check(input: bolt_targets::Check) -> bool {
    decide(Entry::BoltTargetCheck, || input.matches())
}

pub(crate) fn bolt_target_score(input: bolt_targets::Score) -> i32 {
    decide(Entry::BoltTargetScore, || input.adjusted())
}

pub(crate) fn projectile_unmapped(input: projectile_path::Unmapped) -> bool {
    decide(Entry::ProjectileUnmapped, || input.blocks_unknown())
}

pub(crate) fn projectile_miss(previous: i32) -> projectile_path::Miss {
    decide(Entry::ProjectileMiss, || projectile_path::miss(previous))
}

pub(crate) fn projectile_stopped_score(radius: i32, partial: i32) -> i32 {
    decide(Entry::ProjectileStoppedScore, || projectile_path::stopped_score(radius, partial))
}

pub(crate) fn projectile_collateral(input: projectile_path::Collateral) -> i32 {
    decide(Entry::ProjectileCollateral, || input.penalty())
}

pub(crate) fn projectile_control_check(input: projectile_control::Check) -> bool {
    decide(Entry::ProjectileControlCheck, || input.matches())
}

pub(crate) fn projectile_control_reduction(input: projectile_control::Reduction) -> i32 {
    decide(Entry::ProjectileControlReduction, || input.score())
}

pub(crate) fn area_spell_cost(input: spell_attack::AreaSpellCost) -> i32 {
    decide(Entry::AreaSpellCost, || input.adjusted())
}

pub(crate) fn breath_choice(scores: &[i32]) -> usize {
    decide(Entry::BreathChoice, || combat::first_best_breath(scores))
}

pub(crate) fn special_melee_check(input: special_melee::Check) -> bool {
    decide(Entry::SpecialMeleeCheck, || input.matches())
}

pub(crate) fn special_melee_blows(input: special_melee::Blows) -> i32 {
    decide(Entry::SpecialMeleeBlows, || input.count())
}

pub(crate) fn teleport_other_check(input: teleport_other::Check) -> bool {
    decide(Entry::TeleportOtherCheck, || input.matches())
}

pub(crate) fn teleport_other_failure(danger: i32, avoidance: i32) -> i32 {
    decide(Entry::TeleportOtherFailure, || teleport_other::failure(danger, avoidance))
}

pub(crate) fn teleport_other_sources() -> teleport_other::Sources {
    decide(Entry::TeleportOtherSources, teleport_other::sources)
}

pub(crate) fn emergency_defence_check(input: emergency_defence::Check) -> bool {
    decide(Entry::EmergencyDefenceCheck, || input.allowed())
}

pub(crate) fn emergency_defence_projection(input: emergency_defence::Projection) -> i32 {
    decide(Entry::EmergencyDefenceProjection, || input.adjusted())
}

pub(crate) fn banishment_check(input: banishment::Check) -> bool {
    decide(Entry::BanishmentCheck, || input.allowed())
}

pub(crate) fn mass_banishment_projection(input: banishment::MassProjection) -> i32 {
    decide(Entry::MassBanishmentProjection, || input.adjusted())
}

pub(crate) fn morgoth_defence_check(input: morgoth_defence::Check) -> bool {
    decide(Entry::MorgothDefenceCheck, || input.allowed())
}

pub(crate) fn morgoth_teleport_score(input: i32) -> i32 {
    decide(Entry::MorgothTeleportScore, || morgoth_defence::teleport_score(input))
}

pub(crate) fn morgoth_banishment_weight(distance: i32) -> i32 {
    decide(Entry::MorgothBanishmentWeight, || morgoth_defence::banishment_weight(distance))
}

pub(crate) fn banishment_symbol_rank(previous: banishment::SymbolRank, candidate: banishment::SymbolThreat) -> banishment::SymbolRank {
    decide(Entry::BanishmentSymbolRank, || previous.advance(candidate))
}

pub(crate) fn evil_banishment_projection(input: banishment::EvilProjection) -> i32 {
    decide(Entry::EvilBanishmentProjection, || input.adjusted())
}

pub(crate) fn reactive_detection_check(input: reactive_detection::Check) -> bool {
    decide(Entry::ReactiveDetectionCheck, || input.allowed())
}

pub(crate) fn reactive_detection_sources(execution: bool) -> reactive_detection::Sources {
    decide(Entry::ReactiveDetectionSources, || reactive_detection::sources(execution))
}

pub(crate) fn reactive_detection_duration(source: reactive_detection::Source) -> reactive_detection::Duration {
    decide(Entry::ReactiveDetectionDuration, || reactive_detection::duration(source))
}

pub(crate) fn defensive_position_check(input: defensive_position::Check) -> bool {
    decide(Entry::DefensivePositionCheck, || input.allowed())
}

pub(crate) fn defensive_panel_direction(
    horizontal: defensive_position::PanelAxis,
    vertical: defensive_position::PanelAxis,
) -> i32 {
    decide(
        Entry::DefensivePanelDirection,
        || defensive_position::direction(horizontal, vertical),
    )
}

pub(crate) fn bow_shots(input: bow_shots::Bow, has_fast_shot: impl FnOnce() -> bool) -> bow_shots::BowTraits {
    decide(Entry::BowShots, || input.apply(has_fast_shot))
}

pub(crate) fn stat_modifiers(
    input: stat_modifiers::StatModifiers,
    write: impl FnMut(equipment_traits::Write),
    strength_hold: impl FnOnce(usize) -> i32,
) -> i32 {
    decide(Entry::StatModifiers, || input.apply(write, strength_hold))
}

pub(crate) fn main_weapon(input: main_weapon::MainWeapon) -> main_weapon::WeaponTraits {
    decide(Entry::MainWeapon, || input.apply())
}

pub(crate) fn equipment_speed(
    snapshot: reactive_speed::TimedSpeed,
    timed: impl FnMut(u32) -> i16,
) -> Option<equipment_traits::Write> {
    decide(Entry::EquipmentSpeed, || equipment_speed::write(PATCHED_V17, snapshot, timed))
}

pub(crate) fn equipment_activations(
    input: equipment_activations::EquipmentActivations<'_>,
    counts: &mut [i32],
) -> Option<equipment_traits::Write> {
    decide(Entry::EquipmentActivations, || input.apply(counts))
}

pub(crate) fn equipment_item(
    input: equipment_item::EquipmentItem<'_>,
    trait_value: impl FnMut(u32) -> i32,
) -> equipment_item::SlotNotice {
    decide(Entry::EquipmentItem, || input.apply(trait_value))
}

pub(crate) fn equipment_stats_slays(
    input: equipment_stats_slays::EquipmentStatsSlays<'_>,
    trait_value: impl FnMut(u32) -> i32,
) -> equipment_stats_slays::Contribution {
    decide(Entry::EquipmentStatsSlays, || input.contribution(trait_value))
}

pub(crate) fn equipment_modifiers(
    input: equipment_modifiers::EquipmentModifiers<'_>,
    launcher: &mut equipment_modifiers::LauncherBonuses,
    write: impl FnMut(equipment_traits::Write),
    has_flag: impl FnMut(&[u8], u32) -> bool,
) {
    decide(Entry::EquipmentModifiers, || input.apply(launcher, write, has_flag))
}

pub(crate) fn equipment_curses(
    input: equipment_curses::EquipmentCurses<'_>,
    write: impl FnMut(equipment_traits::Write),
    has_flag: impl FnMut(&[u8], u32) -> bool,
) {
    decide(Entry::EquipmentCurses, || input.apply(write, has_flag))
}

pub(crate) fn equipment_defences(
    input: equipment_defences::EquipmentDefences<'_>,
    write: impl FnMut(equipment_traits::Write),
    mark: impl FnMut(equipment_defences::TemporaryResistance),
    has_flag: impl FnMut(&[u8], u32) -> bool,
) {
    decide(Entry::EquipmentDefences, || input.apply(write, mark, has_flag))
}

pub(crate) fn equipment_armour(
    input: equipment_armour::EquipmentArmour<'_>,
) -> equipment_armour::Bonuses {
    decide(Entry::EquipmentArmour, || input.bonuses())
}

pub(crate) fn equipment_enchantments(
    slot: equipment_enchantments::Slot,
    item: &crate::borg_item::BorgItem,
    limit: i32,
    spell: impl FnOnce(crate::borg_headers::borg_magic_h::borg_spells, i32) -> bool,
    trait_value: impl FnMut(u32) -> i32,
) -> [Option<equipment_traits::Write>; 2] {
    decide(Entry::EquipmentEnchantments, || {
        slot.needs(item, limit, spell, trait_value)
    })
}

pub(crate) fn equipment_senses<S>(
    state: &mut S,
    see_inv: i16,
    trait_value: impl FnMut(&S, u32) -> i32,
    sense_invisible_legal: impl FnOnce(&S) -> bool,
    write: impl FnMut(&mut S, equipment_traits::Write),
) {
    decide(Entry::EquipmentSenses, || {
        equipment_senses::apply(state, see_inv, trait_value, sense_invisible_legal, write)
    })
}

pub(crate) fn equipment_vulnerabilities<S>(
    state: &mut S,
    trait_value: impl FnMut(&S, u32) -> i32,
    write: impl FnMut(&mut S, equipment_traits::Write),
) {
    decide(Entry::EquipmentVulnerabilities, || {
        equipment_vulnerabilities::apply(state, trait_value, write)
    })
}

pub(crate) fn inventory_rods<S>(
    state: &mut S,
    kinds: &inventory_devices::RodSvals,
    sval: i32,
    quantity: i32,
    failure: impl FnOnce(&mut S) -> i32,
    write: impl FnMut(&mut S, equipment_traits::Write),
) {
    decide(Entry::InventoryRods, || {
        inventory_devices::rods(state, kinds, sval, quantity, failure, write)
    })
}

pub(crate) fn inventory_wands<S>(
    state: &mut S,
    kinds: &crate::borg_item_val::ItemValState,
    sval: i32,
    charges: i32,
    max_depth: impl FnMut(&S) -> i32,
    write: impl FnMut(&mut S, equipment_traits::Write),
) {
    decide(Entry::InventoryWands, || {
        inventory_devices::wands(state, kinds, sval, charges, max_depth, write)
    })
}

pub(crate) fn inventory_staves<S>(
    state: &mut S,
    kinds: &inventory_devices::StaffSvals,
    sval: i32,
    quantity: i32,
    charges: i32,
    failure: impl FnOnce(&mut S) -> i32,
    write: impl FnMut(&mut S, equipment_traits::Write),
) {
    decide(Entry::InventoryStaves, || {
        inventory_devices::staves(state, kinds, sval, quantity, charges, failure, write)
    })
}

pub(crate) fn inventory_utility_capabilities<S>(
    state: &mut S,
    check: impl FnMut(&mut S, inventory_capabilities::Probe) -> bool,
    write: impl FnMut(&mut S, equipment_traits::Write),
) {
    decide(Entry::InventoryUtilityCapabilities, || {
        inventory_capabilities::utility(state, check, write)
    })
}

pub(crate) fn inventory_safety_capabilities<S>(
    state: &mut S,
    check: impl FnMut(&mut S, inventory_capabilities::Probe) -> bool,
    write: impl FnMut(&mut S, equipment_traits::Write),
) {
    decide(Entry::InventorySafetyCapabilities, || {
        inventory_capabilities::safety(state, check, write)
    })
}

pub(crate) fn inventory_oil_ammo(flasks: i32, level: i32) -> Option<i32> {
    decide(Entry::InventoryOilAmmo, || inventory_closeout::oil_ammo(flasks, level))
}

pub(crate) fn inventory_supply_needs(
    input: inventory_closeout::Needs,
) -> inventory_closeout::Adjustments {
    decide(Entry::InventorySupplyNeeds, || inventory_closeout::supply_needs(input))
}

pub(crate) fn notice_swap_resistances<S>(
    state: &mut S,
    armour: &crate::borg_trait_swap::SwapFlags,
    weapon: &crate::borg_trait_swap::SwapFlags,
    current: impl FnMut(&S, u32) -> i32,
    spell_legal: impl FnMut(&S, crate::borg_headers::borg_magic_h::borg_spells, i32) -> bool,
    write: impl FnMut(&mut S, u32, i32),
) {
    decide(Entry::NoticeSwapResistances, || {
        notice_closeout::swap_resistances(state, armour, weapon, current, spell_legal, write)
    })
}

pub(crate) fn notice_encumbrance(strength_index: i32, weight: i32, speed: i32) -> notice_closeout::Pace {
    decide(Entry::NoticeEncumbrance, || notice_closeout::encumbrance(strength_index, weight, speed))
}

pub(crate) fn notice_final_fight_stock<S>(
    state: &mut S,
    max_depth: i32,
    home_and_pack_healing: impl FnOnce(&mut S) -> [i32; 6],
    home_and_pack_speed: impl FnOnce(&S) -> (i32, i32),
) -> bool {
    decide(Entry::NoticeFinalFightStock, || {
        notice_closeout::stocking_for_final_fight(state, max_depth, home_and_pack_healing, home_and_pack_speed)
    })
}

pub(crate) fn swap_item_flags(
    flags: &mut swap_item_flags::SwapFlags,
    item: &crate::borg_headers::borg_item_h::borg_item,
) {
    decide(Entry::SwapItemFlags, || swap_item_flags::apply(flags, item, PATCHED_V17));
}

pub(crate) fn equipment_curse_penalties<S>(
    state: &mut S,
    read: impl FnMut(&S, u32) -> i32,
    write: impl FnMut(&mut S, equipment_traits::Write),
) {
    decide(Entry::EquipmentCursePenalties, || {
        equipment_attributes::apply_curse_penalties(state, read, write)
    })
}

pub(crate) fn equipment_stat_projection(
    current: i32,
    equipment: i32,
    race: i32,
    class: i32,
    modify: impl FnOnce(i32, i32) -> i32,
) -> equipment_attributes::Stat {
    decide(Entry::EquipmentStatProjection, || {
        equipment_attributes::stat_projection(current, equipment, race, class, modify)
    })
}

pub(crate) fn equipment_hp_adjustment(base_hp: i32, index: i32, level: i32) -> i32 {
    decide(Entry::EquipmentHpAdjustment, || equipment_attributes::hp_adjustment(base_hp, index, level))
}

pub(crate) fn equipment_spell_adjustments(
    index: i32,
    level: i32,
    spell_first: i32,
) -> equipment_attributes::SpellAdjustments {
    decide(Entry::EquipmentSpellAdjustments, || {
        equipment_attributes::spell_adjustments(index, level, spell_first)
    })
}

pub(crate) fn home_grab_room(hole: i32, pack_slots: impl FnOnce() -> i32) -> bool {
    decide(Entry::HomeGrabRoom, || home_trade::grab_has_room(hole, pack_slots))
}

pub(crate) fn home_existing_swap_slot(slot: i32, power: i32) -> Option<i32> {
    decide(Entry::HomeExistingSwapSlot, || home_trade::existing_swap_slot(slot, power))
}

pub(crate) fn home_deposit_candidate(
    item: &crate::borg_headers::borg_item_h::borg_item,
    is_swap: impl FnOnce() -> bool,
    randarts: impl FnOnce() -> bool,
    purchases: impl Iterator<Item = crate::borg_store_buy::BoughtItem>,
) -> bool {
    decide(Entry::HomeDepositCandidate, || {
        home_trade::deposit_candidate(item, is_swap, randarts, purchases)
    })
}

pub(crate) fn store_stack_compatible(
    destination: &crate::borg_headers::borg_item_h::borg_item,
    source: &crate::borg_headers::borg_item_h::borg_item,
    note: impl FnMut(&crate::borg_headers::borg_item_h::borg_item) -> Vec<u8>,
    max_stack: impl FnOnce(usize) -> i32,
) -> bool {
    decide(Entry::StoreStackCompatible, || store_stacking::similar(destination, source, note, max_stack))
}

pub(crate) fn store_duplicate_holding<'a, I>(
    item: &crate::borg_headers::borg_item_h::borg_item,
    candidates: impl FnOnce() -> I,
) -> bool
where
    I: Iterator<Item = &'a crate::borg_headers::borg_item_h::borg_item>,
{
    decide(Entry::StoreDuplicateHolding, || store_stacking::has_duplicate(item, candidates))
}

pub(crate) fn store_buy_eligibility(
    buyer: &store_buy_eligibility::Buyer,
    item: &crate::borg_headers::borg_item_h::borg_item,
    store: i32,
    ids: &crate::borg_item_val::ItemValState,
    probe: impl FnMut(store_buy_eligibility::Probe) -> bool,
    book_copies: impl FnOnce() -> i32,
    dex_safe: impl FnOnce() -> i32,
    sales: impl Iterator<Item = (i32, i32, i32)>,
) -> store_buy_eligibility::Decision {
    decide(Entry::StoreBuyEligibility, || {
        buyer.evaluate(item, store, ids, probe, book_copies, dex_safe, sales)
    })
}

pub(crate) fn store_sell_eligibility<S>(
    seller: &store_sell_eligibility::Seller,
    state: &mut S,
    item: &crate::borg_headers::borg_item_h::borg_item,
    probe: impl FnMut(&mut S, store_sell_eligibility::Probe) -> bool,
    mana_supply: impl FnOnce(&S) -> i32,
) -> bool {
    decide(Entry::StoreSellEligibility, || {
        seller.evaluate(state, item, probe, mana_supply)
    })
}

pub(crate) fn inventory_books(
    counts: &mut [i16],
    quantity: i32,
    can_browse: impl FnOnce() -> bool,
    book_index: impl FnOnce() -> i32,
) {
    decide(Entry::InventoryBooks, || {
        inventory_pack_supplies::books(counts, quantity, can_browse, book_index)
    })
}

pub(crate) fn inventory_fuel(
    source: inventory_pack_supplies::Fuel<'_>,
    equipped: &crate::borg_item::BorgItem,
    quantity: i32,
) -> Option<equipment_traits::Write> {
    decide(Entry::InventoryFuel, || {
        inventory_pack_supplies::fuel(source, equipped, quantity)
    })
}

pub(crate) fn inventory_diggers(
    item: &crate::borg_item::BorgItem,
    digging: impl FnOnce() -> i32,
) -> Option<equipment_traits::Write> {
    decide(Entry::InventoryDiggers, || inventory_pack_supplies::digger(item, digging))
}

pub(crate) fn inventory_scrolls(
    sval: i32,
    quantity: i32,
    kinds: &crate::borg_item_val::ItemValState,
    remove_hunger: &mut i32,
    write: impl FnMut(equipment_traits::Write),
) {
    decide(Entry::InventoryScrolls, || {
        inventory_scrolls::observe(sval, quantity, kinds, remove_hunger, write)
    })
}

pub(crate) fn inventory_potions(
    sval: i32,
    quantity: i32,
    kinds: &crate::borg_item_val::ItemValState,
    stat_gains: &mut [i16; 5],
    write: impl FnMut(equipment_traits::Write),
) {
    decide(Entry::InventoryPotions, || {
        inventory_potions::observe(sval, quantity, kinds, stat_gains, write)
    })
}

pub(crate) fn inventory_food(
    item: &crate::borg_item::BorgItem,
    kinds: &crate::borg_item_val::ItemValState,
    capability_mode: bool,
    has_effect: impl FnMut(i32, i32) -> bool,
    write: impl FnMut(equipment_traits::Write),
) {
    decide(Entry::InventoryFood, || {
        inventory_food::observe(item, kinds, capability_mode, has_effect, write)
    })
}

pub(crate) fn ammo_scan<S>(
    state: &mut S,
    item: &crate::borg_item::BorgItem,
    slot: i32,
    quiver_start: impl FnOnce() -> i32,
    trait_value: impl FnMut(&S, u32) -> i32,
    write: impl FnMut(&mut S, equipment_traits::Write),
) -> bool {
    decide(Entry::AmmoScan, || {
        ammo_scan::observe(state, item, slot, quiver_start, trait_value, write)
    })
}

pub(crate) fn ammo_enchantments<S>(
    state: &mut S,
    item: &crate::borg_item::BorgItem,
    trait_value: impl FnMut(&S, u32) -> i32,
    can_brand: impl FnOnce(&mut S) -> bool,
    can_enchant: impl FnOnce(&S) -> bool,
    write: impl FnMut(&mut S, equipment_traits::Write),
) {
    decide(Entry::AmmoEnchantments, || {
        ammo_enchantments::apply(state, item, trait_value, can_brand, can_enchant, write)
    })
}

pub(crate) fn racial_traits(input: racial_traits::Racial) -> racial_traits::ActiveTraits {
    decide(Entry::RacialTraits, || input.traits())
}

pub(crate) fn equipment_closeout(input: equipment_closeout::Closeout) -> equipment_closeout::Traits {
    decide(Entry::EquipmentCloseout, || input.apply())
}

pub(crate) fn throwing_check(input: throwing::Check) -> bool {
    decide(Entry::ThrowingCheck, || input.passes())
}

pub(crate) fn throwing_score(input: throwing::Score) -> i32 {
    decide(Entry::ThrowingScore, || input.value())
}

pub(crate) fn defensive_terrain_check(input: defensive_terrain::Check) -> bool {
    decide(Entry::DefensiveTerrainCheck, || input.allowed())
}

pub(crate) fn defensive_door_penalty(input: defensive_terrain::Grid) -> i32 {
    decide(Entry::DefensiveDoorPenalty, || input.door_penalty())
}

pub(crate) fn attack_target_check(input: attack_targets::Check) -> bool {
    decide(Entry::AttackTargetCheck, || input.matches())
}

pub(crate) fn unseen_spell_fear(
    player: unseen_fear::Player,
    spell: u32,
) -> unseen_fear::Report {
    decide(Entry::UnseenSpellFear, || player.fear(spell))
}

pub(crate) fn fear_grid_spread(level: i32, score: i32) -> fear_spread::GridPlan {
    decide(Entry::FearGridSpread, || fear_spread::GridPlan::based_on(level, score))
}

pub(crate) fn fear_region_spread(y: i32, x: i32, score: i32) -> fear_spread::RegionPlan {
    decide(Entry::FearRegionSpread, || fear_spread::RegionPlan::based_on(y, x, score))
}

pub(crate) fn missile_affinity(input: combat::Affinity, previous: i32) -> i32 {
    decide(Entry::MissileAffinity, || input.best(previous))
}

pub(crate) fn recovery_cure_gate(input: recovery::cures::Gate) -> bool {
    decide(Entry::RecoveryCureGate, || input.allowed())
}

pub(crate) fn recovery_rest_gate(input: recovery::RestGate) -> bool {
    decide(Entry::RecoveryRestGate, || input.allows_rest())
}

pub(crate) fn healing_guard(input: healing_ladder::Guard) -> bool {
    decide(Entry::HealingGuard, || input.matches())
}

pub(crate) fn town_ware_needs(input: town_ware::Needs) -> town_ware::NeedList {
    decide(Entry::TownWareNeeds, || input.ordered())
}

pub(crate) fn town_ware_reduction(input: town_ware::Role, unit: i64) -> town_ware::Reduction {
    decide(Entry::TownWareReduction, || input.reduction(unit))
}

pub(crate) fn trip_learning_gate(input: trip_policy::LearningGate) -> bool {
    decide(Entry::TripLearningGate, || input.allowed())
}

pub(crate) fn town_admission(input: town_ware::Admission) -> bool {
    decide(Entry::TownAdmission, || input.matches())
}

#[cfg(test)]
mod entry_order {
    use super::ENTRIES;

    /// `CALLS` is indexed by an entry's discriminant, so `ENTRIES` must list the
    /// variants in declaration order. A swapped pair would credit one entry's
    /// calls to another in the receipt.
    #[test]
    fn entries_are_listed_in_declaration_order() {
        for (position, entry) in ENTRIES.iter().enumerate() {
            assert_eq!(*entry as usize, position, "{}", entry.name());
        }
    }
}
