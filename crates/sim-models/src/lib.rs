//! Device model trait, tick context, and plant state types.
//!
//! All device models (solar, load, battery, inverter) implement
//! [`DeviceModel`], called once per simulation tick with mutable access
//! to [`PlantState`].

use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Dongle misbehaviour simulation
// ---------------------------------------------------------------------------

/// Modes for simulating a faulty inverter dongle on the Modbus TCP port.
///
/// Real dongles sometimes return bad, stale, empty, or no data. This enum
/// lets the GUI toggle between failure modes so client apps can be tested
/// against realistic fault conditions.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub enum DongleMisbehaviourMode {
    /// Normal operation — return real register data.
    #[default]
    Off,
    /// Return all zeros for every register read (no data).
    EmptyData,
    /// Return stale/frozen data — registers never update after first read.
    StaleData,
    /// Return random/garbage values for every register.
    GarbageData,
    /// Drop the TCP connection on read attempts (no response).
    DropConnection,
    /// Intermittent failures — randomly return zeros ~50% of reads.
    Intermittent,
}

// ---------------------------------------------------------------------------
// Inverter identity and capability catalogue
// ---------------------------------------------------------------------------

/// Return the GivEnergy device-type code (HR 0) for a simulator inverter name.
///
/// Names intentionally describe the actual hardware family. In particular,
/// 0x81xx is the three-phase GIV-HY-10.0-G3-HV family, not an All-in-One.
pub fn inverter_dtc_for(inverter_type: &str) -> u16 {
    match inverter_type {
        "Gen1Hybrid" | "Gen2Hybrid" | "Gen3Hybrid" => 0x2001,
        "Hybrid4600" => 0x2002,
        "Hybrid3600" => 0x2003,
        "Polar5kW" => 0x2101,
        "Polar4600" => 0x2102,
        "Polar3600" => 0x2103,
        "Polar6kW" => 0x2104,
        "Polar7kW" => 0x2105,
        "Polar8kW" => 0x2106,
        "Gen3Plus5kW" => 0x2201,
        "Gen3Plus4600" => 0x2202,
        "Gen3Plus3600" => 0x2203,
        "Gen3Plus6kW" => 0x2204,
        "Gen3Plus7kW" => 0x2205,
        "Gen3Plus8kW" => 0x2206,
        "PVInverter5kW" => 0x2301,
        "PVInverter4600" => 0x2302,
        "PVInverter3600" => 0x2303,
        "PVInverter6kW" => 0x2304,
        "ACCoupled" => 0x3001,
        "ACCoupled2" => 0x3002,
        "ThreePhase" => 0x4001,
        "ThreePhase8kW" => 0x4002,
        "ThreePhase10kW" => 0x4003,
        "ThreePhase11kW" => 0x4004,
        "CommercialAllInOne30kW" => 0x4101,
        "EMS" => 0x5001,
        "EmsCommercial" => 0x5101,
        "ACCoupledThreePhase6kW" => 0x6001,
        "Gateway12kW" => 0x7001,
        "AllInOne6" => 0x8001,
        "AllInOne" => 0x8002,
        "AllInOne5" => 0x8003,
        "Gen3HvHybrid6kW" => 0x8101,
        "Gen3HvHybrid8kW" => 0x8102,
        "Gen3HvHybrid10kW" => 0x8103,
        "AIOHybrid6kW" => 0x8201,
        "AIOHybrid8kW" => 0x8202,
        "AIOHybrid10kW" => 0x8203,
        "AIOHybrid12kW" => 0x8204,
        "Gen4Hybrid6kW" => 0x8304,
        _ => 0x2001,
    }
}

/// Whether the device exposes the three-phase HR 1000-1124 / IR 1000-1413 banks.
///
/// The HV Gen3 hybrids (0x81xx) and the AIO Hybrid (0x82xx) are HV but
/// physically single-phase, and read/write the single-phase register map, as
/// GivTCP does (issue #432): the AIO Hybrid rejects the 1000-range reads
/// (britkat1980/giv_tcp#621), and the first 0x81xx capture answered them with
/// zeros (hass#295), which looked like a live but idle plant.
pub fn is_three_phase_inverter_type(inverter_type: &str) -> bool {
    inverter_type.starts_with("ThreePhase")
        || matches!(
            inverter_type,
            "CommercialAllInOne30kW" | "ACCoupledThreePhase6kW"
        )
}

/// Whether the simulated pack uses the 24S HV voltage curve rather than the
/// 16S LFP one (see `EnergyTracker`'s terminal-voltage estimate).
///
/// True for the three-phase layouts and for the HV hybrids that GivTCP reads
/// as single-phase (0x81xx / 0x82xx). The residential All-in-Ones keep the
/// single-phase curve they have always used here.
pub fn battery_voltage_uses_hv_scale(inverter_type: &str) -> bool {
    is_three_phase_inverter_type(inverter_type)
        || matches!(
            inverter_type,
            "Gen3HvHybrid6kW"
                | "Gen3HvHybrid8kW"
                | "Gen3HvHybrid10kW"
                | "AIOHybrid6kW"
                | "AIOHybrid8kW"
                | "AIOHybrid10kW"
                | "AIOHybrid12kW"
        )
}

/// Whether battery discovery uses an HV BCU/BMU stack rather than LV packs.
pub fn is_hv_inverter_type(inverter_type: &str) -> bool {
    inverter_type.starts_with("ThreePhase")
        || matches!(
            inverter_type,
            "ACCoupledThreePhase6kW"
                | "AllInOne6"
                | "AllInOne"
                | "AllInOne5"
                | "Gen3HvHybrid6kW"
                | "Gen3HvHybrid8kW"
                | "Gen3HvHybrid10kW"
                | "AIOHybrid6kW"
                | "AIOHybrid8kW"
                | "AIOHybrid10kW"
                | "AIOHybrid12kW"
        )
}

/// Whether the device has the HR 300-359 AC-output configuration block.
pub fn has_ac_config_block(inverter_type: &str) -> bool {
    matches!(
        inverter_type,
        "ACCoupled" | "ACCoupled2" | "AllInOne6" | "AllInOne" | "AllInOne5"
    )
}

/// Whether the device is AC-coupled (no integrated DC solar input path).
pub fn is_ac_coupled_inverter_type(inverter_type: &str) -> bool {
    matches!(
        inverter_type,
        "ACCoupled" | "ACCoupled2" | "ACCoupledThreePhase6kW"
    )
}

/// Lowest single-phase AC ARM firmware that takes the pause mode (GivTCP's
/// `AC_PAUSE_MIN_ARM_FW`, confirmed by its users).
pub const AC_PAUSE_MIN_ARM_FW: u16 = 200;

/// Lowest Gen1 ARM firmware that takes the pause mode (GivTCP's
/// `GEN1_PAUSE_MIN_ARM_FW`).
pub const GEN1_PAUSE_MIN_ARM_FW: u16 = 187;

/// The ARM firmware (HR 21) a model reports when none is overridden. Its
/// century (fw / 100) is what clients use to tell the 0x2001 hybrids apart:
/// 2xx Gen1, 3xx Gen3, 8xx Gen2.
pub fn default_arm_firmware_for(inverter_type: &str) -> u16 {
    if is_three_phase_inverter_type(inverter_type) {
        return 612;
    }
    match inverter_type {
        "Gen1Hybrid" => 252,
        "Gen2Hybrid" => 852,
        // D318-A318, 26-Aug-2025.
        "Gen3Hybrid" => 318,
        "Gen3Plus5kW" | "Gen3Plus4600" | "Gen3Plus3600" | "Gen3Plus6kW" | "Gen3Plus7kW"
        | "Gen3Plus8kW" => 452,
        _ => 318,
    }
}

/// The ARM firmware a model reports: the override when `arm_fw` is non-zero
/// (see `InverterState::arm_firmware_version`), else the type default. This
/// is the one place HR 21, IR 1000-range ARM version, the GUI and the pause
/// rule all get their firmware from, so none can drift from another.
pub fn effective_arm_firmware(inverter_type: &str, arm_fw: u16) -> u16 {
    if arm_fw != 0 {
        arm_fw
    } else {
        default_arm_firmware_for(inverter_type)
    }
}

/// Which of the battery pause registers (HR 318-320) a model has.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum PauseSupport {
    /// No pause registers: HR 318-320 refuse writes.
    None,
    /// HR 318 (the mode) alone; the window registers refuse writes and the
    /// mode pauses all day.
    ModeOnly,
    /// HR 318 plus the HR 319/320 window.
    ModeAndWindow,
}

/// The pause registers a model has, as GivTCP gives them (the contract in
/// `sim-registers/tests/fixtures/givtcp-model-contract.json`). This is the
/// one place that rule lives: the register store uses it to accept or refuse
/// a write, and the battery engine to decide whether a mode pauses all day,
/// so the two cannot disagree (home-energy-manager #433).
///
/// It is an allowlist, as GivTCP's `PAUSE_MODELS` is:
///
/// - the All-in-One, Gateway, Gen2, Gen3, Gen3 HV and AIO Hybrid take the
///   mode and the window;
/// - the single-phase AC (ARM 200+) and the Gen1 (ARM 187+) take the mode
///   alone;
/// - everything else (Polar, Gen3 Plus, Gen4, three-phase hybrids, EMS, PV
///   and any unrecognised type) has none.
///
/// Where the simulator knowingly differs from GivTCP:
///
/// - the AC three-phase takes the window, because HEM serves Timed Discharge
///   there;
/// - the 0x2002/0x2003 hybrids, which the contract has no row for, are
///   resolved by ARM firmware century as givenergy-modbus `resolve_model`
///   does for every "20" hybrid (3xx Gen3 and 8xx/9xx Gen2 take the window,
///   any other century is a Gen1). The 0x2001 hybrids are keyed by their type
///   name (`Gen1Hybrid`/`Gen2Hybrid`/`Gen3Hybrid`) and only the minimum
///   firmware is read, so overriding the ARM firmware does not change which
///   generation they are;
/// - the bare `"Gen3"` is `PlantConfig`'s legacy default, a generic Gen3-style
///   hybrid.
///
/// `arm_fw` is resolved with [`effective_arm_firmware`], so 0 is the type's
/// default and never counts as too old.
pub fn pause_support(inverter_type: &str, arm_fw: u16) -> PauseSupport {
    let arm_fw = effective_arm_firmware(inverter_type, arm_fw);
    // A Gen1 takes the mode alone from ARM 187.
    let gen1_pause = |arm_fw: u16| {
        if arm_fw >= GEN1_PAUSE_MIN_ARM_FW {
            PauseSupport::ModeOnly
        } else {
            PauseSupport::None
        }
    };
    match inverter_type {
        "ACCoupled" | "ACCoupled2" => {
            if arm_fw >= AC_PAUSE_MIN_ARM_FW {
                PauseSupport::ModeOnly
            } else {
                PauseSupport::None
            }
        }
        "Gen1Hybrid" => gen1_pause(arm_fw),
        "Hybrid4600" | "Hybrid3600" => match arm_fw {
            300..=399 | 800..=999 => PauseSupport::ModeAndWindow,
            _ => gen1_pause(arm_fw),
        },
        "Gen3"
        | "Gen2Hybrid"
        | "Gen3Hybrid"
        | "AllInOne6"
        | "AllInOne"
        | "AllInOne5"
        | "Gateway12kW"
        | "Gen3HvHybrid6kW"
        | "Gen3HvHybrid8kW"
        | "Gen3HvHybrid10kW"
        | "AIOHybrid6kW"
        | "AIOHybrid8kW"
        | "AIOHybrid10kW"
        | "AIOHybrid12kW"
        | "ACCoupledThreePhase6kW" => PauseSupport::ModeAndWindow,
        _ => PauseSupport::None,
    }
}

/// Whether this model's firmware ignores the battery reserve (HR 110) and
/// discharges down to the cutoff (HR 114) instead (home-energy-manager #540).
///
/// The original Gen 1 firmware line, 4xx (eg. D0.450-A0.451, the last one
/// GivEnergy published), has this fault: owners report the battery carrying on
/// past the reserve and stopping only at the 4% cutoff. GivEnergy's Gen 1
/// (A1xx-D1xx) firmware log lists a "Reserve limit fix" in the newer 1xx line.
/// The numbering isn't chronological: 1xx and 2xx are newer than 4xx.
///
/// Gen 1 only. The 0x2002/0x2003 hybrids resolve by firmware century as in
/// [`pause_support`], so on 4xx they are a Gen 1 too. `arm_fw` is resolved
/// with [`effective_arm_firmware`]; no type defaults to a 4xx Gen 1.
pub fn ignores_battery_reserve(inverter_type: &str, arm_fw: u16) -> bool {
    on_original_gen1_firmware(inverter_type, arm_fw)
}

/// Whether the inverter answers a read of the pause mode (HR 318).
///
/// A Gen 1 on the original 4xx firmware takes an HR 318 write (and pauses)
/// but never answers a read of it: the client times out (GivTCP #673, put
/// back in #698 because Predbat relies on the write). Everything else
/// answers, whether or not it has the register.
pub fn answers_pause_mode_read(inverter_type: &str, arm_fw: u16) -> bool {
    !on_original_gen1_firmware(inverter_type, arm_fw)
}

/// A Gen 1 (or a 0x2002/0x2003 hybrid resolving to one, as in
/// [`pause_support`]) on the original 4xx ARM firmware line. The one rule
/// behind [`ignores_battery_reserve`] and [`answers_pause_mode_read`].
fn on_original_gen1_firmware(inverter_type: &str, arm_fw: u16) -> bool {
    let arm_fw = effective_arm_firmware(inverter_type, arm_fw);
    match inverter_type {
        "Gen1Hybrid" | "Hybrid4600" | "Hybrid3600" => arm_fw / 100 == 4,
        _ => false,
    }
}

/// The SOC a battery stops discharging at: the higher of its reserve (HR 110)
/// and the cutoff (HR 114), or the cutoff alone on firmware that ignores the
/// reserve ([`ignores_battery_reserve`]). The cutoff applies to every
/// discharge (Eco, exports, calibration), as on a real inverter.
pub fn discharge_floor_soc(reserve: f64, cutoff: f64, ignores_reserve: bool) -> f64 {
    if ignores_reserve {
        cutoff
    } else {
        reserve.max(cutoff)
    }
}

// ---------------------------------------------------------------------------
// UK EREC G98 / G99 standard grid-export limits
// ---------------------------------------------------------------------------
//
// Per EREC G98 (Issue 1 Amendment 7, October 2022, ENA), a "Micro-generator"
// is limited to 16 A per phase: 3680 W single-phase (16 A × 230 V) or
// 11 040 W three-phase (3 × 16 A × 230 V).
//
// NOTE on the three-phase export limit: HR 1102 `export_power_limit` is the
// real limit, a plain uint16 of watts switched on by HR 1103
// `enable_export_limit`. HR 1063 is `export_power_rate`, a percentage of rated
// power in 0.1 % units, and is not modelled by the plant. The three-phase
// default below predates that and is kept at 6500 W.

/// Default UK single-phase G98 Micro-generator limit: 16 A × 230 V = 3680 W.
pub const DEFAULT_G98_SINGLE_PHASE_EXPORT_W: f64 = 3680.0;

/// Default three-phase export limit, in watts (the limit is served raw at
/// HR 1102). Kept at 6500 W from when HR 1063 was modelled as watts x 10; the
/// UK G98 three-phase figure would be 11 040 W.
pub const DEFAULT_G98_THREE_PHASE_EXPORT_W: f64 = 6500.0;

/// Default grid-export limit for a new plant, in watts.
pub fn default_export_limit_w_for(inverter_type: &str) -> f64 {
    if is_three_phase_inverter_type(inverter_type) {
        DEFAULT_G98_THREE_PHASE_EXPORT_W
    } else if inverter_type == "EMS" || inverter_type == "EmsCommercial" {
        0.0
    } else {
        DEFAULT_G98_SINGLE_PHASE_EXPORT_W
    }
}

/// Physical AC output capability of a given inverter type, in watts.
pub fn max_ac_watts_for(inverter_type: &str) -> f64 {
    match inverter_type {
        "Polar8kW" => 8000.0,
        "Gen3Plus5kW" => 5000.0,
        "Gen3Plus4600" => 4600.0,
        "Gen3Plus3600" => 3600.0,
        "Gen3Plus6kW" => 6000.0,
        "Gen3Plus7kW" => 7000.0,
        "Gen3Plus8kW" => 8000.0,
        "AllInOne6" => 6000.0,
        "AllInOne" => 3600.0,
        "AllInOne5" => 5000.0,
        "Gen3HvHybrid6kW" => 6000.0,
        "Gen3HvHybrid8kW" => 8000.0,
        "Gen3HvHybrid10kW" => 10000.0,
        "AIOHybrid6kW" => 6000.0,
        "AIOHybrid8kW" => 8000.0,
        "AIOHybrid10kW" => 10000.0,
        "AIOHybrid12kW" => 12000.0,
        "ThreePhase" => 6000.0,
        "ThreePhase8kW" => 8000.0,
        "ThreePhase10kW" => 10000.0,
        "ThreePhase11kW" => 11000.0,
        "CommercialAllInOne30kW" => 30000.0,
        "ACCoupled" => 3000.0,
        "ACCoupled2" => 3000.0,
        "ACCoupledThreePhase6kW" => 6000.0,
        "Gen1Hybrid" | "Gen2Hybrid" | "Gen3Hybrid" | "Polar5kW" => 5000.0,
        "Polar4600" | "Hybrid4600" => 4600.0,
        "Polar3600" | "Hybrid3600" | "PVInverter3600" => 3600.0,
        "Polar6kW" | "PVInverter6kW" | "Gen4Hybrid6kW" => 6000.0,
        "Polar7kW" => 7000.0,
        "PVInverter5kW" => 5000.0,
        "PVInverter4600" => 4600.0,
        // Gateway aggregates one 6 kW residential All-in-One.
        "Gateway12kW" => 6000.0,
        _ => 5000.0,
    }
}

/// Convert a single-phase DC hybrid HR111/112 raw value (0–50) to the
/// simulator's normalized 0–100% battery power limit.
///
/// GivEnergy's single-phase DC register bank uses 50 as its maximum, unlike
/// the AC-coupled HR313/314 and three-phase HR1110/1108 registers, which use
/// direct 0–100 percentages.
pub fn dc_battery_limit_raw_to_percent(raw: u16) -> f64 {
    f64::from(raw.min(50)) * 2.0
}

/// Convert the simulator's normalized battery power limit to a DC hybrid
/// HR111/112 raw register value.
pub fn battery_limit_percent_to_dc_raw(percent: f64) -> f64 {
    percent.clamp(0.0, 100.0) / 2.0
}

/// Whether the inverter's HR111/112 limit is a percentage of *battery
/// capacity* (register 50 = 0.5C) rather than of the inverter's maximum.
///
/// True for the single-phase DC families that expose the 0-50 HR111/112
/// registers. AC-coupled (HR313/314), three-phase / HV (HR1110/1108) and the
/// Gateway use direct percentages of the inverter maximum.
///
/// Source of truth is GivTCP, the only reference validated on hardware:
/// `write.py` stores `watts / (capacity / 2) * 50` and `read.py` reads back
/// `min(reg / 100 * capacity_w, inverter_max)` for every non-three-phase,
/// non-Gateway model, while the direct banks use `batmaxrate * limit / 100`.
pub fn battery_limit_is_capacity_relative(inverter_type: &str) -> bool {
    !is_three_phase_inverter_type(inverter_type)
        && !is_ac_coupled_inverter_type(inverter_type)
        && inverter_type != "Gateway12kW"
}

/// Power ceiling (W) the battery charge/discharge limit imposes, given the
/// normalized 0-100 limit (`dc_battery_limit_raw_to_percent` for HR111/112),
/// the hardware maximum and the pack capacity.
///
/// Capacity-relative families (see [`battery_limit_is_capacity_relative`])
/// ceiling at `limit/200 * capacity` (register 50 = 0.5C), never above the
/// hardware maximum. With no capacity there is nothing to scale by, so the
/// limit falls back to a fraction of the maximum.
pub fn battery_limit_ceiling_w(
    inverter_type: &str,
    limit_percent: f64,
    max_w: f64,
    capacity_kwh: f64,
) -> f64 {
    let fraction = (limit_percent / 100.0).clamp(0.0, 1.0);
    if battery_limit_is_capacity_relative(inverter_type) && capacity_kwh > 0.0 {
        (fraction * capacity_kwh * 1000.0 / 2.0).min(max_w)
    } else {
        max_w * fraction
    }
}

/// Physical battery (DC-side) power limit per inverter type, in watts.
///
/// This is the *hardware* cap on battery charge/discharge throughput
/// (continuous), derived from each inverter's datasheet. Distinct from
/// [`max_ac_watts_for`] (the AC cap) and from the user's
/// `battery_charge_limit_percent` / `battery_discharge_limit_percent`
/// percentage limits (HR 111/112).
///
/// Both `sim_tauri::commands::create_plant` and `sim_api::main::configure_inverter`
/// previously maintained their own match tables; the tables have been
/// merged here so the inverter catalogue has a single source of truth.
pub fn max_batt_w_for_inverter(inverter_type: &str) -> f64 {
    match inverter_type {
        // Gen 1 Hybrid 5.0: 2500W charge/discharge
        "Gen1Hybrid" => 2500.0,
        // Gen2 Hybrid 5.0: 3600W charge/discharge (same DC limit as Gen3)
        "Gen2Hybrid" => 3600.0,
        // Gen3 Hybrid 3.6/5.0: charge 3300W, discharge 3600W. Use 3600 as
        // the DC battery limit (the more conservative figure).
        "Gen3Hybrid" => 3600.0,
        "Polar8kW" => 8000.0,
        // Gen3 Plus variants: 2600W (per datasheet)
        "Gen3Plus5kW" | "Gen3Plus4600" | "Gen3Plus3600" | "Gen3Plus6kW" | "Gen3Plus7kW"
        | "Gen3Plus8kW" => 2600.0,
        // AC Coupled / Mk2
        "ACCoupled" | "ACCoupled2" => 3000.0,
        "ACCoupledThreePhase6kW" => 6000.0,
        // Residential All-in-One variants
        "AllInOne6" => 6000.0,
        "AllInOne" => 3600.0,
        "AllInOne5" => 5000.0,
        // Gen3 high-voltage hybrid variants
        "Gen3HvHybrid6kW" => 6000.0,
        "Gen3HvHybrid8kW" => 8000.0,
        "Gen3HvHybrid10kW" => 10000.0,
        // All-in-One hybrid variants
        "AIOHybrid6kW" => 6000.0,
        "AIOHybrid8kW" => 8000.0,
        "AIOHybrid10kW" => 10000.0,
        "AIOHybrid12kW" => 12000.0,
        // Three-phase variants
        "ThreePhase" => 6000.0,
        "ThreePhase8kW" => 8000.0,
        "ThreePhase10kW" => 10000.0,
        "ThreePhase11kW" => 11000.0,
        "CommercialAllInOne30kW" => 30000.0,
        // Gateway: aggregates an All-in-One (6kW continuous) behind it.
        "Gateway12kW" => 6000.0,
        // Fallback: 3600W (the default for unlisted hybrid inverters).
        _ => 3600.0,
    }
}

/// DSP firmware version per inverter type, projected to HR 19. Mirrors
/// the table previously living in both `sim_tauri::commands::create_plant`
/// and `sim_api::main::configure_inverter`.
pub fn dsp_firmware_for_inverter(inv_type: &str) -> u16 {
    match inv_type {
        "Gen1Hybrid" => 110,
        "Gen2Hybrid" => 230,
        "Gen3Hybrid" => 449,
        "Gen3Plus5kW" | "Gen3Plus4600" | "Gen3Plus3600" | "Gen3Plus6kW" => 510,
        "ACCoupled" | "ACCoupled2" => 305,
        "ThreePhase"
        | "ThreePhase8kW"
        | "ThreePhase10kW"
        | "CommercialAllInOne30kW"
        | "ACCoupledThreePhase6kW"
        | "Gen3HvHybrid6kW"
        | "Gen3HvHybrid8kW"
        | "Gen3HvHybrid10kW"
        | "AIOHybrid6kW"
        | "AIOHybrid8kW"
        | "AIOHybrid10kW"
        | "AIOHybrid12kW" => 612,
        "ThreePhase11kW" => 11043,
        "AllInOne6" | "AllInOne" | "AllInOne5" => 1010,
        _ => 449,
    }
}

// ---------------------------------------------------------------------------
// Calibration state
// ---------------------------------------------------------------------------

/// Battery calibration stages (matches GivEnergy HR 29 values).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub enum CalibrationStage {
    #[default]
    Off = 0,
    /// Stage 1: Force charge to 100%
    ChargeToFull = 1,
    /// Stage 2: Hold at 100% for BMS settling (30 min real-time)
    HoldingFull = 2,
    /// Stage 3: Discharge to reserve SOC
    DischargeToEmpty = 3,
    /// Calibration complete
    Complete = 4,
}

impl CalibrationStage {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::ChargeToFull,
            2 => Self::HoldingFull,
            3 => Self::DischargeToEmpty,
            4 => Self::Complete,
            _ => Self::Off,
        }
    }
    pub fn as_u8(self) -> u8 {
        self as u8
    }
}

/// Tracks calibration progress for the battery bank.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CalibrationState {
    /// Current calibration stage.
    pub stage: CalibrationStage,
    /// Target module index (None = all modules).
    pub module: Option<usize>,
    /// Simulated seconds elapsed in current stage.
    pub stage_elapsed_secs: f64,
    /// Total simulated seconds for the full calibration cycle.
    pub total_elapsed_secs: f64,
}

// ---------------------------------------------------------------------------
// Tick context
// ---------------------------------------------------------------------------

/// Context provided to every device model on each tick.
pub struct TickContext {
    /// Current simulation timestamp.
    pub now: NaiveDateTime,
    /// Tick duration in fractional hours (e.g. 0.008_333 for 30 s).
    pub dt_hours: f64,
}

// ---------------------------------------------------------------------------
// Device model trait
// ---------------------------------------------------------------------------

/// A pluggable device model.
///
/// Implementors read from and write to [`PlantState`] each tick.
/// Devices are called in registration order — the simulation engine
/// must register them as: Solar → Load → Inverter → Battery.
pub trait DeviceModel: Send {
    /// Advance the model by one tick.
    fn update(&mut self, ctx: &TickContext, state: &mut PlantState);
    /// Downcast support for schedule updates.
    /// Default returns a leaked `Box<()>` so that unexpected downcasts
    /// return `None` instead of panicking.
    /// Only [`ScheduleEngine`](sim_core::ScheduleEngine) overrides this.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        // Leak a () so the reference is valid for 'static. This is fine
        // because there are at most N device models (single digits).
        Box::leak(Box::new(()))
    }
}

// ---------------------------------------------------------------------------
// Inverter mode
// ---------------------------------------------------------------------------

/// Inverter operating mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InverterMode {
    Normal,
    Eco,
    ForceCharge,
    ForceDischarge,
    ExportLimit,
}

/// Source of the current effective inverter mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModeSource {
    /// Set directly by user via UI or Modbus.
    User,
    /// Overridden by active schedule window.
    Schedule,
    /// Forced by an active fault.
    Fault,
}

/// Composite mode state: the effective mode and why it is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModeState {
    pub effective: InverterMode,
    pub source: ModeSource,
    /// When `source == Schedule`, the mode the schedule wants.
    pub scheduled_mode: Option<InverterMode>,
}

impl Default for ModeState {
    fn default() -> Self {
        // Default to Eco so a freshly-created plant reports `battery_mode = Eco`
        // (rather than the catch-all `ExportPaused` arm in the GUI projection).
        // Users who want full solar-to-battery priority can switch to Normal
        // explicitly; the inverter's factory mode is treated as a deliberate
        // user choice rather than a silent default.
        Self {
            effective: InverterMode::Eco,
            source: ModeSource::User,
            scheduled_mode: None,
        }
    }
}

impl ModeState {
    pub fn set_user(&mut self, mode: InverterMode) {
        self.effective = mode;
        self.source = ModeSource::User;
        self.scheduled_mode = None;
    }

    pub fn set_schedule(&mut self, mode: InverterMode) {
        self.effective = mode;
        self.source = ModeSource::Schedule;
        self.scheduled_mode = Some(mode);
    }

    pub fn set_fault(&mut self, mode: InverterMode) {
        self.effective = mode;
        self.source = ModeSource::Fault;
        self.scheduled_mode = None;
    }
}

// ---------------------------------------------------------------------------
// Sub-system state snapshots
// ---------------------------------------------------------------------------

/// Inverter state snapshot.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InverterState {
    pub mode_state: ModeState,
    /// AC power output in watts (positive = generating).
    pub ac_power_w: f64,
    /// Export limit in watts (only relevant in ExportLimit mode).
    pub export_limit_w: f64,
    /// Whether the export limit is applied. Three-phase inverters switch
    /// `export_power_limit` (HR 1102, watts) on and off with
    /// `enable_export_limit` (HR 1103); disabling keeps the configured watts
    /// so enabling restores them. Plants saved before this existed always
    /// applied their limit, so a missing value loads as enabled.
    #[serde(default = "default_true")]
    pub export_limit_enabled: bool,
    /// Inverter temperature in °C.
    pub temperature_celsius: f64,
    /// Manual inverter temperature override in °C. When `Some(t)` the
    /// inverter thermal model is bypassed and `temperature_celsius` is held
    /// at `t` every tick — useful for holding a fixed temperature to exercise
    /// derating / over-temperature behaviour. Set to `None` to restore the
    /// thermal model. Driven by the `SetInverterTemperature` command (GUI +
    /// CLI `--inverter-temperature`). Not a Modbus-writable register (IR 41
    /// is input/read-only on real hardware), so there is no HR write route.
    #[serde(default)]
    pub temperature_override: Option<f64>,
    /// DSP firmware version (HR 19). Defaults to a value appropriate to the
    /// inverter type (449 for most hybrids) but can be overridden at runtime.
    #[serde(default = "default_dsp_firmware")]
    pub dsp_firmware_version: u16,
    /// ARM firmware version (HR 21). When set to 0 the projection falls back
    /// to a default per inverter type (which encodes the 'century' used by
    /// upstream clients to disambiguate the 0x2001 hybrid family).
    /// Set non-zero to override.
    #[serde(default)]
    pub arm_firmware_version: u16,
    /// Total powered-on runtime in hours (IR 47-48).
    #[serde(default)]
    pub work_time_hours: f64,
    /// HR 104: Battery self-heating enabled (hardware/batch-gated on real units).
    #[serde(default)]
    pub battery_self_heating: bool,
    /// HR 172: Manual battery heater enabled (hardware-gated like 104).
    #[serde(default)]
    pub manual_battery_heater: bool,
}

fn default_dsp_firmware() -> u16 {
    449
}

impl Default for InverterState {
    fn default() -> Self {
        let mut s = Self {
            mode_state: ModeState::default(),
            ac_power_w: 0.0,
            // UK EREC G98 single-phase Micro-generator limit: 16 A × 230 V
            // = 3680 W. See DEFAULT_G98_SINGLE_PHASE_EXPORT_W for the source.
            // `default_export_limit_w_for(inverter_type)` should be preferred
            // at plant-creation time so three-phase / EMS plants get the
            // correct per-family default.
            export_limit_w: DEFAULT_G98_SINGLE_PHASE_EXPORT_W,
            export_limit_enabled: true,
            temperature_celsius: 35.0,
            temperature_override: None,
            dsp_firmware_version: default_dsp_firmware(),
            arm_firmware_version: 0,
            work_time_hours: 0.0,
            battery_self_heating: false,
            manual_battery_heater: false,
        };
        // Seed work_time_hours to a 3-year-old baseline so IR(47-48) reads
        // a plausible mid-life runtime from the moment a plant is built,
        // matching the battery throughput/SOH seed pattern.
        seed_inverter_for_age(&mut s, INVERTER_DEFAULT_AGE_YEARS);
        s
    }
}

/// Battery state snapshot.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatteryState {
    /// State of charge 0.0–100.0.
    pub soc_percent: f64,
    /// Capacity in kWh (degrades with cycling).
    pub capacity_kwh: f64,
    /// Original capacity in kWh (before degradation).
    pub nominal_capacity_kwh: f64,
    /// Max charge rate in kW.
    pub max_charge_kw: f64,
    /// Max discharge rate in kW.
    pub max_discharge_kw: f64,
    /// Min SOC (%).
    pub min_soc: f64,
    /// Max SOC (%).
    pub max_soc: f64,
    /// Net power flow in kW: positive = charging, negative = discharging.
    pub power_kw: f64,
    /// One-way charging efficiency (0.0–1.0). Default 0.95.
    /// Round-trip efficiency is charge_efficiency × discharge_efficiency ≈ 0.9025 (90.25%).
    pub charge_efficiency: f64,
    /// One-way discharging efficiency (0.0–1.0). Default 0.95.
    /// Round-trip efficiency is charge_efficiency × discharge_efficiency ≈ 0.9025 (90.25%).
    pub discharge_efficiency: f64,
    /// Battery temperature in °C.
    pub temperature_celsius: f64,
    /// Cumulative energy throughput in kWh (for cycle counting).
    pub throughput_kwh: f64,
    /// State of Health (0.0–1.0). 1.0 = new, degrades over time.
    pub soh: f64,
    /// Equivalent full cycles (throughput / nominal_capacity).
    pub cycle_count: f64,
    /// Terminal voltage in volts.
    #[serde(default)]
    pub voltage_v: f64,
    /// Terminal current in amps (signed: positive = charging).
    #[serde(default)]
    pub current_a: f64,
    /// The module's serial (10 characters), its identity to clients, which
    /// key battery history by it (home-energy-manager #427/#476). Assigned
    /// once at plant creation (`PlantState::assign_battery_serials`) and
    /// persisted. Empty = unassigned (plants saved before it existed, and the
    /// scenario/test fixtures): the register projection then falls back to
    /// the positional `BAT0000001`, `BAT0000002`, ...
    #[serde(default)]
    pub serial: String,
}

// ---------------------------------------------------------------------------
// Battery age / throughput seed constants and helpers.
//
// Used by the `PlantState::new` / `PlantState::with_battery_count`
// constructors so a model-level fixture ships with `throughput_kwh` at a
// realistic mid-life value (and `soh` consistent with it). These
// constructors are the baseline for the scenario runner (`giv-sim run`) and
// the test suite.
//
// User-facing plant creation (GUI `create_plant`, the Gateway AIO stack,
// CLI `giv-sim simulate`) does NOT use this age seed: it honours a requested
// SoH (default 100% = new pack) via `BatteryState::apply_soh`, so the same
// plant config reads the same IR(6-7)/IR(36) whichever entry point built it.
//
// The three constants below MUST stay in sync with the runtime degradation
// model in `sim_core::BatteryEngine`:
//   `degradation_per_cycle` (default 0.0002 → 0.02%/cycle)
//   `min_soh` (default 0.5)
// so a seeded plant never reports a (throughput, soh) pair that the engine
// would immediately contradict on its first aging tick.
// ---------------------------------------------------------------------------

/// Baseline battery age (years) used when a fresh plant is created without
/// any user-supplied SOH or age. Three years is the canonical "mid-life"
/// reference: ~1000 cycles, around 80% of the design-cycle envelope.
pub const BATTERY_DEFAULT_AGE_YEARS: f64 = 3.0;

/// Equivalent full charge/discharge cycles per year for a typical residential
/// LFP battery bank. Used to convert age in years → cumulative cycles.
pub const BATTERY_CYCLES_PER_YEAR: f64 = 330.0;

/// Per-cycle capacity loss (fraction). Must match
/// `sim_core::BatteryEngine::degradation_per_cycle` (default 0.0002 = 0.02%).
pub const BATTERY_DEGRADATION_PER_CYCLE: f64 = 0.0002;

/// Derive a realistic `throughput_kwh` seed for a battery module of the given
/// age, in internal agreement with the degradation model. The runtime
/// `BatteryEngine` accumulates further throughput tick by tick; IR(6-7)
/// therefore climbs naturally from this baseline.
///
/// `nominal_capacity_kwh` is clamped to >= 0.1 to keep the math well-defined
/// for the empty / placeholder packs some tests construct.
pub fn seed_battery_throughput_for_age(years: f64, nominal_capacity_kwh: f64) -> f64 {
    let cycles = (years.max(0.0) * BATTERY_CYCLES_PER_YEAR).max(0.0);
    cycles * nominal_capacity_kwh.max(0.1)
}

/// Companion to [`seed_battery_throughput_for_age`]: derive the SOH that
/// matches a `throughput_kwh` value computed for the given age, clamped to
/// the `[MIN_SOH, 1.0]` band the runtime degradation uses.
pub fn seed_battery_soh_for_age(years: f64) -> f64 {
    let cycles = (years.max(0.0) * BATTERY_CYCLES_PER_YEAR).max(0.0);
    let soh = 1.0 - cycles * BATTERY_DEGRADATION_PER_CYCLE;
    soh.clamp(BATTERY_MIN_SOH, 1.0)
}

/// Lower bound for SOH used when seeding a freshly-created plant. Matches
/// `sim_core::BatteryEngine::min_soh` (default 0.5) so the runtime
/// degradation never immediately contradicts the seed.
pub const BATTERY_MIN_SOH: f64 = 0.5;

/// Apply the throughput + SOH seed to every module in `batteries` so they
/// look like a `years`-old pack at construction time. Convenience wrapper for
/// the two `PlantState` constructors; mutates
/// `throughput_kwh` and `soh` in place.
pub fn seed_batteries_for_age(batteries: &mut [BatteryState], years: f64) {
    let throughput = seed_battery_throughput_for_age(years, 1.0);
    // Per-module throughput scales with capacity; SOH is uniform.
    let soh = seed_battery_soh_for_age(years);
    for b in batteries.iter_mut() {
        b.throughput_kwh = throughput * b.nominal_capacity_kwh.max(0.1);
        b.soh = soh;
    }
}

// ---------------------------------------------------------------------------
// Inverter age / work-time seed.
//
// The inverter's `work_time_hours` field projects to IR(47-48) — the
// powered-on runtime hours the GivEnergy portal shows as the device's
// lifetime operational counter. A brand-new plant constructed via
// `PlantState::new` / `with_battery_count` would otherwise read `0` on
// day one, which is implausible for any real installation and shows up
// immediately when a client connects.
//
// Seed it to a 3-year-old continuous-runtime baseline so the register
// reads as a believable mid-life unit from the moment the plant is built,
// and `SimulationEngine::tick` accumulates further runtime from there.
// ---------------------------------------------------------------------------

/// Baseline inverter age (years) used when a fresh plant is created without
/// any user-supplied runtime override. Mirrors `BATTERY_DEFAULT_AGE_YEARS`
/// so a default plant looks like a coherent 3-year-old installation.
pub const INVERTER_DEFAULT_AGE_YEARS: f64 = 3.0;

/// Powered-on hours per calendar year. Real residential inverters sit at
/// standby for parts of the day, so a true installation would accrue
/// fewer than this; we use the continuous figure as a clean upper-bound
/// baseline that lines up with `INVERTER_DEFAULT_AGE_YEARS × HOURS_PER_YEAR
/// = 26_280` (a recognisable "3 calendar years" total).
pub const INVERTER_HOURS_PER_YEAR: f64 = 8760.0;

/// Derive the inverter's seeded `work_time_hours` for the given age. Mirrors
/// `seed_battery_throughput_for_age`: a realistic mid-life runtime figure so
/// IR(47-48) doesn't read `0` on a freshly-built plant.
pub fn seed_inverter_work_time_for_age(years: f64) -> f64 {
    (years.max(0.0) * INVERTER_HOURS_PER_YEAR).max(0.0)
}

/// Apply the work-time seed to `state.inverter.work_time_hours`. Mutates in
/// place; `SimulationEngine::tick` continues to accumulate `dt_hours` from
/// the seeded baseline.
pub fn seed_inverter_for_age(inverter: &mut InverterState, years: f64) {
    inverter.work_time_hours = seed_inverter_work_time_for_age(years);
}

impl BatteryState {
    /// Set the module's state of health and derive everything that depends
    /// on it, so the module is self-consistent from the next tick:
    ///
    /// - `soh` is clamped to `[BATTERY_MIN_SOH, 1.0]` (the engine never
    ///   degrades below the floor; NaN is treated as the floor);
    /// - `capacity_kwh = nominal_capacity_kwh × soh`;
    /// - `throughput_kwh` / `cycle_count` follow the degradation model
    ///   (`BATTERY_DEGRADATION_PER_CYCLE`), so SoH 100% is a brand-new pack;
    /// - charge/discharge limits are 0.7C of usable capacity, capped at
    ///   10 kW and at `per_module_max_kw` (the module's share of the
    ///   inverter's battery rating).
    ///
    /// Shared by every plant-creation entry point (GUI `create_plant`,
    /// Gateway stack, CLI `simulate`) and the GUI SoH slider.
    pub fn apply_soh(&mut self, soh: f64, per_module_max_kw: f64) {
        let soh = if soh >= BATTERY_MIN_SOH {
            soh.min(1.0)
        } else {
            BATTERY_MIN_SOH
        };
        let nominal = self.nominal_capacity_kwh.max(0.1);
        self.soh = soh;
        self.capacity_kwh = nominal * soh;
        let cycles = (1.0 - soh) / BATTERY_DEGRADATION_PER_CYCLE;
        self.cycle_count = cycles;
        self.throughput_kwh = cycles * nominal;
        let limit_kw = (self.capacity_kwh * 0.7).min(10.0).min(per_module_max_kw);
        self.max_charge_kw = limit_kw;
        self.max_discharge_kw = limit_kw;
    }
}

impl Default for BatteryState {
    fn default() -> Self {
        Self {
            soc_percent: 50.0,
            capacity_kwh: 9.5,
            nominal_capacity_kwh: 9.5,
            max_charge_kw: 3.0,
            max_discharge_kw: 3.0,
            min_soc: 4.0,
            max_soc: 100.0,
            power_kw: 0.0,
            charge_efficiency: 0.95,
            discharge_efficiency: 0.95,
            temperature_celsius: 25.0,
            throughput_kwh: 0.0,
            soh: 1.0,
            cycle_count: 0.0,
            voltage_v: 48.0,
            current_a: 0.0,
            serial: String::new(),
        }
    }
}

/// Give every module in `batteries` without a serial one built from
/// `plant_tag` (`BAT` + tag + module number: `BATK3F9Q01`, ...), keeping any
/// serial a module already has and never reusing one. See
/// `PlantState::assign_battery_serials`, which also syncs `battery`.
pub fn assign_battery_serials(batteries: &mut [BatteryState], plant_tag: &str) {
    let mut next = 1usize;
    for i in 0..batteries.len() {
        if !batteries[i].serial.is_empty() {
            continue;
        }
        let serial = loop {
            let candidate = format!("BAT{plant_tag}{next:02}");
            next += 1;
            if !batteries.iter().any(|b| b.serial == candidate) {
                break candidate;
            }
        };
        batteries[i].serial = serial;
    }
}

/// A random 5-character plant tag (digits and capitals) that makes one
/// plant's battery serials differ from another's, so a re-created plant (a
/// new pack) or a second simulator does not continue an old pack's history
/// in a client. Uses std's per-call randomly keyed `RandomState`, so no RNG
/// dependency.
pub fn new_plant_tag() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    h.write_u128(nanos);
    let mut n = h.finish();
    (0..5)
        .map(|_| {
            let d = (n % 36) as u8;
            n /= 36;
            char::from(if d < 10 { b'0' + d } else { b'A' + d - 10 })
        })
        .collect()
}

/// Solar / PV state snapshot.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolarState {
    /// Current total generation in watts (pv1_w + pv2_w).
    pub generation_w: f64,
    /// PV array 1 generation in watts.
    pub pv1_w: f64,
    /// PV array 2 generation in watts.
    pub pv2_w: f64,
}

impl Default for SolarState {
    fn default() -> Self {
        Self {
            generation_w: 0.0,
            pv1_w: 0.0,
            pv2_w: 0.0,
        }
    }
}

/// Grid connection state snapshot.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GridState {
    /// Grid import (+) / export (−) in watts.
    pub power_w: f64,
    /// Whether the grid connection is live.
    pub connected: bool,
}

impl Default for GridState {
    fn default() -> Self {
        Self {
            power_w: 0.0,
            connected: true,
        }
    }
}

/// Household load state snapshot.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoadState {
    /// Current household consumption in watts.
    pub demand_w: f64,
}

impl Default for LoadState {
    fn default() -> Self {
        Self { demand_w: 0.0 }
    }
}

// ---------------------------------------------------------------------------
// Energy totals
// ---------------------------------------------------------------------------

/// Cumulative energy totals in kWh.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnergyTotals {
    /// Total energy imported from grid (kWh).
    pub grid_import_kwh: f64,
    /// Total energy exported to grid (kWh).
    pub grid_export_kwh: f64,
    /// Total energy charged into batteries (kWh).
    pub battery_charge_kwh: f64,
    /// Total energy discharged from batteries (kWh).
    pub battery_discharge_kwh: f64,
    /// Total solar energy generated (kWh).
    pub solar_generation_kwh: f64,
    /// Total energy consumed by household load (kWh).
    pub load_consumption_kwh: f64,
    /// Energy used for AC/grid charging today (kWh).
    #[serde(default)]
    pub ac_charge_kwh: f64,
    /// Total inverter AC output energy (kWh). Distinct from solar_generation:
    /// for hybrid inverters this includes battery-discharge contribution to AC.
    #[serde(default)]
    pub inverter_output_kwh: f64,
    /// **Lifetime** solar generation in kWh — never reset by `EnergyTracker`,
    /// never zeroed at midnight. Projected to the IR 11-12 / IR 1374-1375
    /// "PV lifetime total" registers so clients see a stable lifetime figure
    /// rather than a daily bucket re-zeroed every night. Plant creation seeds
    /// this to a baseline so the registers read plausibly non-zero from the
    /// moment a plant is built.
    #[serde(default)]
    pub solar_lifetime_kwh: f64,
}

impl EnergyTotals {
    /// Small non-zero starter totals used **only by tests** that want to assert
    /// non-zero energy registers without running a full day of simulation.
    ///
    /// This is deliberately NOT used at runtime or in register projection: daily
    /// energy registers (PV energy today, import/export today, etc.) are a true
    /// power-integral accumulated by `EnergyTracker` and reset at midnight, so a
    /// fresh / early-morning plant legitimately reads zero and climbs smoothly
    /// with power. Injecting this fixture caused daily registers to jump to a
    /// fixed non-zero value the instant a client polled.
    /// registers immediately testable before a full day of simulation has run.
    pub fn non_zero_test_fixture() -> Self {
        Self {
            grid_import_kwh: 1.5,
            grid_export_kwh: 2.5,
            battery_charge_kwh: 3.5,
            battery_discharge_kwh: 4.5,
            solar_generation_kwh: 8.5,
            load_consumption_kwh: 6.5,
            ac_charge_kwh: 0.7,
            inverter_output_kwh: 8.0,
            solar_lifetime_kwh: 0.0,
        }
    }

    /// True when every energy bucket is exactly zero.
    pub fn is_all_zero(&self) -> bool {
        self.grid_import_kwh == 0.0
            && self.grid_export_kwh == 0.0
            && self.battery_charge_kwh == 0.0
            && self.battery_discharge_kwh == 0.0
            && self.solar_generation_kwh == 0.0
            && self.load_consumption_kwh == 0.0
            && self.ac_charge_kwh == 0.0
    }

    /// Replace an all-zero total set with the non-zero testing fixture.
    /// Test-only — never call from runtime/projection code.
    pub fn seed_for_testing_if_zero(&mut self) {
        if self.is_all_zero() {
            *self = Self::non_zero_test_fixture();
        }
    }
}

impl Default for EnergyTotals {
    fn default() -> Self {
        Self {
            grid_import_kwh: 0.0,
            grid_export_kwh: 0.0,
            battery_charge_kwh: 0.0,
            battery_discharge_kwh: 0.0,
            solar_generation_kwh: 0.0,
            load_consumption_kwh: 0.0,
            ac_charge_kwh: 0.0,
            inverter_output_kwh: 0.0,
            solar_lifetime_kwh: 0.0,
        }
    }
}

// ---------------------------------------------------------------------------
// Plant configuration
// ---------------------------------------------------------------------------

/// Static configuration parameters for the simulation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlantConfig {
    /// Installed solar peak capacity in watts.
    pub solar_peak_watts: f64,
    /// Site latitude in degrees.
    pub latitude: f64,
    /// Tick interval in seconds.
    pub tick_interval_secs: u64,
    /// Inverter type identifier (e.g. "Gen3", "Gen3_8kW", "AC_Coupled").
    #[serde(default = "default_inverter_type")]
    pub inverter_type: String,
    /// Maximum AC output power in watts (set by inverter type).
    #[serde(default = "default_max_ac_watts")]
    pub max_ac_watts: f64,
    /// Peak capacity of PV array 2 in watts (0 = disabled).
    #[serde(default)]
    pub pv2_peak_watts: f64,
    /// Whether an external CT clamp meter is installed on slave 0x01.
    /// When false, IR 60-89 on slave 0x01 returns all zeros
    /// so the client's meter probe (`validate_meter_data`) fails.
    /// The inverter's built-in grid CT data still reports via IR 30,
    /// IR 42-43 on the inverter slave (0x32/0x31).
    #[serde(default = "default_true")]
    pub ct_meter_installed: bool,
    /// Number of parallel AIO units behind the Gateway (1-3).
    /// Controls how the battery stack is partitioned into per-AIO registers.
    /// Only meaningful for gateway inverters.
    #[serde(default = "default_parallel_aio_num")]
    pub parallel_aio_num: u16,
}

fn default_inverter_type() -> String {
    "Gen3".to_string()
}
fn default_max_ac_watts() -> f64 {
    5000.0
}
fn default_percent_100() -> f64 {
    100.0
}
fn default_percent_4() -> f64 {
    4.0
}
fn default_disabled_hhmm() -> u16 {
    60
}
fn default_true() -> bool {
    true
}
fn default_parallel_aio_num() -> u16 {
    1
}

impl Default for PlantConfig {
    fn default() -> Self {
        Self {
            solar_peak_watts: 5000.0,
            latitude: 51.5,
            tick_interval_secs: 30,
            inverter_type: default_inverter_type(),
            max_ac_watts: default_max_ac_watts(),
            pv2_peak_watts: 0.0,
            ct_meter_installed: true,
            parallel_aio_num: 1,
        }
    }
}

// ---------------------------------------------------------------------------
// PlantState — the authoritative simulation state
// ---------------------------------------------------------------------------

/// Top-level simulation state. Register banks are projections of this.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlantState {
    pub timestamp: NaiveDateTime,
    pub inverter: InverterState,
    /// First battery module (convenience, also in `batteries[0]`).
    /// Kept for backward compatibility; always reflects `batteries[0]`.
    pub battery: BatteryState,
    /// Up to 3 battery modules. Index 0 matches `battery`.
    pub batteries: Vec<BatteryState>,
    pub solar: SolarState,
    pub load: LoadState,
    pub grid: GridState,
    /// Active fault IDs.
    pub active_faults: Vec<String>,
    /// Current weather condition (serde string representation).
    pub weather: String,
    /// Cumulative energy totals.
    pub energy_totals: EnergyTotals,
    /// GivEVC (Electric Vehicle Charger) simulation state.
    #[serde(default)]
    pub evc: EvcState,
    /// Static plant configuration.
    pub config: PlantConfig,
    /// Manual override for solar generation (watts). None = use engine.
    #[serde(default)]
    pub solar_override: Option<f64>,
    /// Manual override for load demand (watts). None = use engine.
    #[serde(default)]
    pub load_override: Option<f64>,
    /// Battery calibration state.
    #[serde(default)]
    pub calibration: CalibrationState,
    /// Set by ScheduleEngine each tick when a charge schedule window is active.
    /// InverterEngine reads this to charge from grid while staying in Eco/Normal mode.
    /// Never serialized — resets every tick, so persisted state would always be stale.
    #[serde(skip)]
    pub scheduled_charge: bool,
    /// Set by ScheduleEngine each tick when a discharge schedule window is active.
    /// Never serialized — resets every tick.
    #[serde(skip)]
    pub scheduled_discharge: bool,
    /// Set by ScheduleEngine each tick while an enabled charge slot is in
    /// force but its target SOC is already reached: the battery holds (no
    /// grid charging, no discharging; solar surplus still charges it) and
    /// the grid covers the house until the slot ends, as on GivEnergy
    /// inverters. Never serialized — resets every tick.
    #[serde(skip)]
    pub scheduled_hold: bool,
    /// HR20 enable charge target flag.
    #[serde(default)]
    pub enable_charge_target: bool,
    /// HR50 active power rate percentage.
    #[serde(default = "default_percent_100")]
    pub active_power_rate_percent: f64,
    /// Normalized battery charge limit (0–100%). Projected as 0–50 in the
    /// single-phase DC HR111 register and directly in HR313/HR1110.
    #[serde(default = "default_percent_100")]
    pub battery_charge_limit_percent: f64,
    /// Normalized battery discharge limit (0–100%). Projected as 0–50 in the
    /// single-phase DC HR112 register and directly in HR314/HR1108.
    #[serde(default = "default_percent_100")]
    pub battery_discharge_limit_percent: f64,
    /// HR318 battery pause mode.
    #[serde(default)]
    pub battery_pause_mode: u16,
    /// HR319 battery pause slot start (HHMM).
    #[serde(default = "default_disabled_hhmm")]
    pub battery_pause_slot_start: u16,
    /// HR320 battery pause slot end (HHMM).
    #[serde(default = "default_disabled_hhmm")]
    pub battery_pause_slot_end: u16,
    /// HR114 battery discharge min power reserve (%).
    #[serde(default = "default_percent_4")]
    pub battery_discharge_min_power_reserve: f64,
    /// HR166 enable RTC (for persisting settings to EEPROM).
    #[serde(default)]
    pub enable_rtc: bool,
    /// HR311 export priority (0=Battery First, 1=Grid First, 2=Load First).
    ///
    /// **Gap (LOW-5):** This field is stored and projected to registers but no
    /// device model reads it. InverterEngine always uses Normal/Eco/Force
    /// priority irrespective of this setting.
    #[serde(default)]
    pub export_priority: u16,
    /// HR317 enable EPS (Emergency Power Supply) mode.
    #[serde(default)]
    pub enable_eps: bool,
    /// HR199 enable inverter parallel mode.
    #[serde(default)]
    pub enable_inverter_parallel_mode: bool,
    /// When true, EMS (Energy Management System) slot registers (HR 2044-2061)
    /// control the charge/discharge schedule instead of inverter-native slots.
    ///
    /// **Gap (LOW-6):** This flag is stored and projected but no logic switches
    /// between EMS slot offsets (2044-2061) and inverter-native slots (94-95,
    /// 56-57, etc.). ScheduleEngine always reads the native slot fields on
    /// Schedule. Implement offset switching based on this flag.
    #[serde(default)]
    pub ems_enabled: bool,
    /// When `Some(tick_count)`, the BatteryEngine must not change SOC for this many
    /// remaining ticks. Set by the GUI when the user manually drags the SOC slider.
    /// Allows the user's value to "stick" for a short wall-clock period before the
    /// simulation resumes normal battery physics.
    #[serde(skip)]
    pub manual_soc_hold_ticks: u64,
    /// Simulate a faulty inverter dongle on the Modbus TCP port.
    /// Defaults to `Off` (normal operation).
    #[serde(default)]
    pub dongle_misbehaviour: DongleMisbehaviourMode,
}

impl PlantState {
    /// Create a default state at the given timestamp.
    /// The single battery is seeded as a `BATTERY_DEFAULT_AGE_YEARS`
    /// (3-year-old) pack so IR(6-7) reads a realistic value on day one and
    /// the runtime `BatteryEngine` continues to accumulate from there.
    pub fn new(timestamp: NaiveDateTime) -> Self {
        let mut default_battery = BatteryState::default();
        seed_batteries_for_age(
            std::slice::from_mut(&mut default_battery),
            BATTERY_DEFAULT_AGE_YEARS,
        );
        Self {
            timestamp,
            inverter: InverterState::default(),
            battery: default_battery.clone(),
            batteries: vec![default_battery],
            solar: SolarState::default(),
            load: LoadState::default(),
            grid: GridState::default(),
            active_faults: Vec::new(),
            weather: "Clear".to_string(),
            energy_totals: EnergyTotals::default(),
            solar_override: None,
            load_override: None,
            config: PlantConfig::default(),
            calibration: CalibrationState::default(),
            scheduled_charge: false,
            scheduled_discharge: false,
            scheduled_hold: false,
            enable_charge_target: false,
            active_power_rate_percent: 100.0,
            battery_charge_limit_percent: 100.0,
            battery_discharge_limit_percent: 100.0,
            battery_pause_mode: 0,
            battery_pause_slot_start: 60,
            battery_pause_slot_end: 60,
            battery_discharge_min_power_reserve: 4.0,
            enable_rtc: false,
            export_priority: 0,
            enable_eps: false,
            enable_inverter_parallel_mode: false,
            manual_soc_hold_ticks: 0,
            ems_enabled: false,
            evc: EvcState::default(),
            dongle_misbehaviour: DongleMisbehaviourMode::Off,
        }
    }

    /// Create a state with the given number of battery modules (1–6).
    /// Each module is seeded as a `BATTERY_DEFAULT_AGE_YEARS` (3-year-old)
    /// pack: `throughput_kwh` and `soh` are pre-populated from the
    /// degradation model so IR(6-7) and the GUI's battery-card read
    /// realistic values immediately instead of `0` / `1.0`. Runtime
    /// `BatteryEngine` accumulates further throughput from that baseline.
    pub fn with_battery_count(timestamp: NaiveDateTime, count: usize) -> Self {
        let count = count.clamp(1, 6);
        let mut batts: Vec<BatteryState> = (0..count).map(|_| BatteryState::default()).collect();
        seed_batteries_for_age(&mut batts, BATTERY_DEFAULT_AGE_YEARS);
        Self {
            timestamp,
            inverter: InverterState::default(),
            battery: batts[0].clone(),
            batteries: batts,
            solar: SolarState::default(),
            load: LoadState::default(),
            grid: GridState::default(),
            active_faults: Vec::new(),
            weather: "Clear".to_string(),
            energy_totals: EnergyTotals::default(),
            solar_override: None,
            load_override: None,
            config: PlantConfig::default(),
            calibration: CalibrationState::default(),
            scheduled_charge: false,
            scheduled_discharge: false,
            scheduled_hold: false,
            enable_charge_target: false,
            active_power_rate_percent: 100.0,
            battery_charge_limit_percent: 100.0,
            battery_discharge_limit_percent: 100.0,
            battery_pause_mode: 0,
            battery_pause_slot_start: 60,
            battery_pause_slot_end: 60,
            battery_discharge_min_power_reserve: 4.0,
            enable_rtc: false,
            export_priority: 0,
            enable_eps: false,
            enable_inverter_parallel_mode: false,
            manual_soc_hold_ticks: 0,
            ems_enabled: false,
            evc: EvcState::default(),
            dongle_misbehaviour: DongleMisbehaviourMode::Off,
        }
    }

    /// Aggregate SOC across all battery modules (capacity-weighted average).
    pub fn aggregate_soc(&self) -> f64 {
        if self.batteries.is_empty() {
            return 0.0;
        }
        let total_cap: f64 = self.batteries.iter().map(|b| b.capacity_kwh).sum();
        if total_cap <= 0.0 {
            return 0.0;
        }
        self.batteries
            .iter()
            .map(|b| b.soc_percent * b.capacity_kwh / total_cap)
            .sum()
    }

    /// Total battery capacity in kWh.
    pub fn total_battery_capacity(&self) -> f64 {
        self.batteries.iter().map(|b| b.capacity_kwh).sum()
    }

    /// Aggregate max charge rate in kW.
    pub fn total_max_charge_kw(&self) -> f64 {
        self.batteries.iter().map(|b| b.max_charge_kw).sum()
    }

    /// Aggregate max discharge rate in kW.
    pub fn total_max_discharge_kw(&self) -> f64 {
        self.batteries.iter().map(|b| b.max_discharge_kw).sum()
    }

    /// Effective max charge rate in watts, after applying the HR 111 / 313 / 1110 limit
    /// (capacity-relative on single-phase DC hybrids; see [`battery_limit_ceiling_w`]).
    /// Used by InverterEngine so power allocation respects user-configured limits.
    pub fn effective_max_charge_w(&self) -> f64 {
        battery_limit_ceiling_w(
            &self.config.inverter_type,
            self.battery_charge_limit_percent,
            self.total_max_charge_kw() * 1000.0,
            self.total_battery_capacity(),
        )
    }

    /// Effective max discharge rate in watts, after applying HR 112 percentage limit.
    /// Used by InverterEngine so power allocation respects user-configured limits.
    pub fn effective_max_discharge_w(&self) -> f64 {
        battery_limit_ceiling_w(
            &self.config.inverter_type,
            self.battery_discharge_limit_percent,
            self.total_max_discharge_kw() * 1000.0,
            self.total_battery_capacity(),
        )
    }

    /// Max charging power (W) the battery bank can absorb *right now*: the
    /// hardware C-rate scaled by the user's charge-power-limit %, clamped to 0
    /// at the SOC ceiling so a full battery stops absorbing and surplus flows
    /// to the grid instead.
    ///
    /// This replaces the old `soc_headroom` term, which computed *energy*
    /// remaining (Wh) but used it as a *power* cap (W) — a units mismatch that
    /// throttled charging far too early (e.g. a 10 kWh bank at 80% SOC has
    /// 2 kWh of headroom, which the old code read as a 2 kW charge cap). The
    /// `BatteryEngine` keeps SOC inside `[min_soc, max_soc]` once it is there
    /// (a SOC already outside the band is held, not moved), so only the
    /// boundary needs guarding here.
    ///
    /// Does NOT include the inverter AC throughput cap — callers apply that.
    pub fn charge_power_ceiling_w(&self) -> f64 {
        if self.aggregate_soc() >= self.max_aggregate_soc() - 1e-3 {
            return 0.0;
        }
        self.effective_max_charge_w().max(0.0)
    }

    /// Max discharging power (W) the battery bank can deliver *right now*: the
    /// hardware C-rate scaled by the user's discharge-power-limit %, clamped to
    /// 0 at the SOC floor so an empty battery stops discharging and load falls
    /// to the grid.
    ///
    /// Mirrors `charge_power_ceiling_w` (replaces the old `soc_available` Wh-as-W
    /// term). Does NOT include the inverter AC throughput cap.
    pub fn discharge_power_ceiling_w(&self) -> f64 {
        if self.aggregate_soc() <= self.min_discharge_soc() + 1e-3 {
            return 0.0;
        }
        self.effective_max_discharge_w().max(0.0)
    }

    /// Whether this plant's firmware ignores the reserve (HR 110) and stops
    /// only at the cutoff (HR 114). See [`ignores_battery_reserve`].
    pub fn ignores_battery_reserve(&self) -> bool {
        ignores_battery_reserve(
            &self.config.inverter_type,
            self.inverter.arm_firmware_version,
        )
    }

    /// The SOC a module with this reserve stops discharging at. See
    /// [`discharge_floor_soc`].
    pub fn discharge_floor_for(&self, reserve: f64) -> f64 {
        discharge_floor_soc(
            reserve,
            self.battery_discharge_min_power_reserve,
            self.ignores_battery_reserve(),
        )
    }

    /// The SOC the bank stops discharging at: the highest module floor, as
    /// [`Self::min_aggregate_soc`] is for the reserve alone.
    pub fn min_discharge_soc(&self) -> f64 {
        self.discharge_floor_for(self.min_aggregate_soc())
    }

    /// Aggregate net power in kW (positive = charging bank).
    pub fn total_battery_power_kw(&self) -> f64 {
        self.batteries.iter().map(|b| b.power_kw).sum()
    }

    /// Give every module without a serial one built from `plant_tag`:
    /// `BAT` + tag + the module number (`BATK3F9Q01`, ...). A module that
    /// already has a serial keeps it, and no number already taken is reused.
    /// Call once when a plant is created, with `new_plant_tag()`.
    pub fn assign_battery_serials(&mut self, plant_tag: &str) {
        assign_battery_serials(&mut self.batteries, plant_tag);
        self.sync_battery_from_vec();
    }

    /// Sync `self.battery` to reflect `self.batteries[0]`.
    pub fn sync_battery_from_vec(&mut self) {
        if let Some(first) = self.batteries.first() {
            self.battery = first.clone();
        }
    }

    /// Sync `self.batteries[0]` to reflect `self.battery`.
    /// Used by tests and CLI code that sets `state.battery.x` directly.
    pub fn sync_vec_from_battery(&mut self) {
        if !self.batteries.is_empty() {
            self.batteries[0] = self.battery.clone();
        }
    }

    /// Distribute total power_kw evenly across all battery modules.
    /// Updates `power_kw` on each module, then syncs `battery` from `batteries[0]`.
    pub fn distribute_battery_power(&mut self, total_power_kw: f64) {
        let n = self.batteries.len().max(1);
        let per_module = total_power_kw / n as f64;
        for b in &mut self.batteries {
            b.power_kw = per_module;
        }
        self.sync_battery_from_vec();
    }

    /// Maximum SOC across all modules.
    pub fn max_aggregate_soc(&self) -> f64 {
        self.batteries
            .iter()
            .map(|b| b.max_soc)
            .min_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
            .unwrap_or(100.0)
    }

    /// Minimum SOC across all modules.
    pub fn min_aggregate_soc(&self) -> f64 {
        self.batteries
            .iter()
            .map(|b| b.min_soc)
            .max_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
            .unwrap_or(0.0)
    }

    /// Average battery temperature across all modules.
    pub fn battery_temperature_celsius(&self) -> f64 {
        if self.batteries.is_empty() {
            return 25.0;
        }
        self.batteries
            .iter()
            .map(|b| b.temperature_celsius)
            .sum::<f64>()
            / self.batteries.len() as f64
    }
}

// ---------------------------------------------------------------------------
// MeterState — CT clamp meter data
// ---------------------------------------------------------------------------

/// State of a single CT clamp meter (grid import/export metering point).
/// Derived from PlantState.grid — stored separately for Modbus serving.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct MeterState {
    /// Per-phase voltage (V ×0.1). Single-phase: v_phase_1 only.
    pub v_phase_1: f64,
    pub v_phase_2: f64,
    pub v_phase_3: f64,
    /// Per-phase current (A ×0.01)
    pub i_phase_1: f64,
    pub i_phase_2: f64,
    pub i_phase_3: f64,
    pub i_total: f64,
    /// Per-phase active power (W, signed: +export / −import)
    pub p_active_phase_1: f64,
    pub p_active_phase_2: f64,
    pub p_active_phase_3: f64,
    pub p_active_total: f64,
    /// Per-phase reactive power (var)
    pub p_reactive_phase_1: f64,
    pub p_reactive_phase_2: f64,
    pub p_reactive_phase_3: f64,
    pub p_reactive_total: f64,
    /// Per-phase apparent power (VA)
    pub p_apparent_phase_1: f64,
    pub p_apparent_phase_2: f64,
    pub p_apparent_phase_3: f64,
    pub p_apparent_total: f64,
    /// Per-phase power factor (×0.001)
    pub pf_phase_1: f64,
    pub pf_phase_2: f64,
    pub pf_phase_3: f64,
    pub pf_total: f64,
    /// Grid frequency (Hz ×0.01)
    pub frequency: f64,
    /// Import/export active energy today (kWh ×0.1)
    pub e_import_active: f64,
    pub e_export_active: f64,
}

impl Default for MeterState {
    fn default() -> Self {
        Self {
            v_phase_1: 240.0,
            v_phase_2: 0.0,
            v_phase_3: 0.0,
            i_phase_1: 0.0,
            i_phase_2: 0.0,
            i_phase_3: 0.0,
            i_total: 0.0,
            p_active_phase_1: 0.0,
            p_active_phase_2: 0.0,
            p_active_phase_3: 0.0,
            p_active_total: 0.0,
            p_reactive_phase_1: 0.0,
            p_reactive_phase_2: 0.0,
            p_reactive_phase_3: 0.0,
            p_reactive_total: 0.0,
            p_apparent_phase_1: 0.0,
            p_apparent_phase_2: 0.0,
            p_apparent_phase_3: 0.0,
            p_apparent_total: 0.0,
            pf_phase_1: 1000.0,
            pf_phase_2: 0.0,
            pf_phase_3: 0.0,
            pf_total: 1000.0,
            frequency: 50.0,
            e_import_active: 0.0,
            e_export_active: 0.0,
        }
    }
}

impl From<&PlantState> for MeterState {
    /// Derive meter readings from the current plant state.
    fn from(state: &PlantState) -> Self {
        let grid_w = state.grid.power_w; // +import / −export
        let grid_v = 240.0;
        let _grid_i = grid_w.abs() / grid_v;
        // Single-phase: all power on phase 1
        // Positive = import (active power positive = importing)
        // For GivEnergy convention: +W = import, −W = export
        let p1 = grid_w;
        let p2 = 0.0;
        let p3 = 0.0;
        let pt = grid_w;
        let i1 = if grid_v > 0.0 { p1 / grid_v } else { 0.0 };

        Self {
            v_phase_1: grid_v,
            v_phase_2: 0.0,
            v_phase_3: 0.0,
            i_phase_1: i1,
            i_phase_2: 0.0,
            i_phase_3: 0.0,
            i_total: i1,
            p_active_phase_1: p1.clamp(-32768.0, 32767.0),
            p_active_phase_2: p2,
            p_active_phase_3: p3,
            p_active_total: pt.clamp(-32768.0, 32767.0),
            p_reactive_phase_1: 0.0,
            p_reactive_phase_2: 0.0,
            p_reactive_phase_3: 0.0,
            p_reactive_total: 0.0,
            p_apparent_phase_1: p1.abs(),
            p_apparent_phase_2: 0.0,
            p_apparent_phase_3: 0.0,
            p_apparent_total: pt.abs(),
            pf_phase_1: if pt.abs() > 1.0 { 1000.0 } else { 0.0 },
            pf_phase_2: 0.0,
            pf_phase_3: 0.0,
            pf_total: if pt.abs() > 1.0 { 1000.0 } else { 0.0 },
            frequency: 50.0,
            e_import_active: state.energy_totals.grid_import_kwh,
            e_export_active: state.energy_totals.grid_export_kwh,
        }
    }
}

// ---------------------------------------------------------------------------
// EvcState — GivEnergy Electric Vehicle Charger
// ---------------------------------------------------------------------------

/// State of a GivEVC (Electric Vehicle Charger) wallbox.
/// Communicates via STANDARD Modbus TCP on port 502 (not proprietary GivEnergy framing).
///
/// Register map matches GivTCP evc.py / EVCLut.evc_lut (115 holding registers, HR 0-114).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct EvcState {
    /// Whether the EVC simulation is enabled. When false, the engine is idle
    /// regardless of cable state or charge_control.
    pub enabled: bool,
    /// HR 0: Charging state enum (0=Unknown, 1=Idle, 2=Connected, 3=Starting,
    /// 4=Charging, 5=Startup Failure, 6=End of Charging, 7=System Failure,
    /// 8=Scheduled, 9=Updating, 10=Unstable CP)
    pub charging_state: u16,
    /// HR 2: Connection status (0=Not Connected, 1=Connected)
    pub connection_status: u16,
    /// HR 4: Error code (0=Clear, 11=CP voltage abnormal, etc.)
    pub error_code: u16,
    /// HR 6: L1 current in deci-Amps (÷10 for Amps)
    pub current_l1: f64,
    /// HR 8: L2 current in deci-Amps (÷10 for Amps)
    pub current_l2: f64,
    /// HR 10: L3 current in deci-Amps (÷10 for Amps)
    pub current_l3: f64,
    /// HR 13: Active power total (Watts)
    pub active_power_w: f64,
    /// HR 17: Active power L1 (Watts)
    pub active_power_l1: f64,
    /// HR 20: Active power L2 (Watts)
    pub active_power_l2: f64,
    /// HR 24: Active power L3 (Watts)
    pub active_power_l3: f64,
    /// HR 29: Meter energy total (÷10 kWh)
    pub meter_energy_kwh: f64,
    /// HR 32: EVSE max current (hardware limit, typically 32A)
    pub evse_max_current: u16,
    /// HR 34: EVSE min current (hardware limit, typically 6A)
    pub evse_min_current: u16,
    /// HR 36: Charge limit in deci-Amps (÷10 for Amps)
    pub charge_limit: f64,
    /// HR 38-68: Serial number (ASCII, each register = one char)
    pub serial_number: String,
    /// HR 72: Charge session energy (kWh)
    pub session_energy_kwh: f64,
    /// HR 79: Charge session duration (seconds)
    pub session_duration_secs: u64,
    /// HR 93: Plug and Go (0=enable, 1=disable)
    pub plug_and_go: u16,
    /// HR 94 / write HR 91: Charge control (0=Ready, 1=Start, 2=Stop)
    pub charge_control: u16,
    /// Write HR 91: Charge current limit (raw, ×10 deci-Amps)
    pub charge_current_limit: u16,
    /// HR 109: Voltage L1 (÷10 V)
    pub voltage_l1: f64,
    /// HR 111: Voltage L2 (÷10 V)
    pub voltage_l2: f64,
    /// HR 113: Voltage L3 (÷10 V)
    pub voltage_l3: f64,
}

impl Default for EvcState {
    fn default() -> Self {
        Self {
            enabled: false,
            charging_state: 1,    // Idle
            connection_status: 0, // Not Connected
            error_code: 0,        // Clear
            current_l1: 0.0,
            current_l2: 0.0,
            current_l3: 0.0,
            active_power_w: 0.0,
            active_power_l1: 0.0,
            active_power_l2: 0.0,
            active_power_l3: 0.0,
            meter_energy_kwh: 1234.5, // realistic cumulative total
            evse_max_current: 32,
            evse_min_current: 6,
            charge_limit: 32.0, // 320 ÷ 10 = 32.0A
            serial_number: "11288853538258".to_string(),
            session_energy_kwh: 0.0,
            session_duration_secs: 0,
            plug_and_go: 0,            // enabled
            charge_control: 0,         // Ready
            charge_current_limit: 320, // 32.0A × 10
            voltage_l1: 241.0,
            voltage_l2: 241.0,
            voltage_l3: 241.0,
        }
    }
}

// ---------------------------------------------------------------------------
// Schedule — moved from sim-core to break circular dependency
// ---------------------------------------------------------------------------

/// Schedule parameters — up to 10 independent charge and discharge windows.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Schedule {
    /// Charge slot 1 start (decimal hours, e.g. 2.5 = 02:30).
    pub charge_start: f64,
    /// Charge slot 1 end (decimal hours).
    pub charge_end: f64,
    /// Discharge slot 1 start (decimal hours).
    pub discharge_start: f64,
    /// Discharge slot 1 end (decimal hours).
    pub discharge_end: f64,
    /// Charge slot 2 start (decimal hours).
    pub charge_start_2: f64,
    /// Charge slot 2 end (decimal hours).
    pub charge_end_2: f64,
    /// Discharge slot 2 start (decimal hours).
    pub discharge_start_2: f64,
    /// Discharge slot 2 end (decimal hours).
    pub discharge_end_2: f64,
    /// Target SOC for scheduled charging, slot 1 (%).
    pub charge_target_soc: f64,
    /// Target SOC for scheduled charging, slot 2 (%).
    pub charge_target_soc_2: f64,
    /// Target SOC for scheduled discharging, slot 1 (%).
    pub discharge_target_soc: f64,
    /// Target SOC for scheduled discharging, slot 2 (%).
    pub discharge_target_soc_2: f64,
    // Slots 3-10 charge
    pub charge_start_3: f64,
    pub charge_end_3: f64,
    pub charge_target_soc_3: f64,
    pub charge_start_4: f64,
    pub charge_end_4: f64,
    pub charge_target_soc_4: f64,
    pub charge_start_5: f64,
    pub charge_end_5: f64,
    pub charge_target_soc_5: f64,
    pub charge_start_6: f64,
    pub charge_end_6: f64,
    pub charge_target_soc_6: f64,
    pub charge_start_7: f64,
    pub charge_end_7: f64,
    pub charge_target_soc_7: f64,
    pub charge_start_8: f64,
    pub charge_end_8: f64,
    pub charge_target_soc_8: f64,
    pub charge_start_9: f64,
    pub charge_end_9: f64,
    pub charge_target_soc_9: f64,
    pub charge_start_10: f64,
    pub charge_end_10: f64,
    pub charge_target_soc_10: f64,
    // Slots 3-10 discharge
    pub discharge_start_3: f64,
    pub discharge_end_3: f64,
    pub discharge_target_soc_3: f64,
    pub discharge_start_4: f64,
    pub discharge_end_4: f64,
    pub discharge_target_soc_4: f64,
    pub discharge_start_5: f64,
    pub discharge_end_5: f64,
    pub discharge_target_soc_5: f64,
    pub discharge_start_6: f64,
    pub discharge_end_6: f64,
    pub discharge_target_soc_6: f64,
    pub discharge_start_7: f64,
    pub discharge_end_7: f64,
    pub discharge_target_soc_7: f64,
    pub discharge_start_8: f64,
    pub discharge_end_8: f64,
    pub discharge_target_soc_8: f64,
    pub discharge_start_9: f64,
    pub discharge_end_9: f64,
    pub discharge_target_soc_9: f64,
    pub discharge_start_10: f64,
    pub discharge_end_10: f64,
    pub discharge_target_soc_10: f64,
    /// HR 96: enables charging according to the configured charge slots.
    pub enable_charge: bool,
    /// HR 59: enables discharging according to the configured discharge slots.
    pub enable_discharge: bool,
    /// Raw Modbus values for schedule time registers.
    ///
    /// Real inverters retain arbitrary `u16` values written to slot registers,
    /// even when they are not valid HHMM times. The simulation uses the parsed
    /// decimal-hour fields above for physics, while this map preserves the exact
    /// wire values for projection, persistence, and read-after-write behaviour.
    #[serde(default)]
    pub raw_time_registers: std::collections::BTreeMap<u16, u16>,
    /// Export limit scheduling — 3 time windows with per-window SOC targets.
    /// Outside any export window the user-set export limit applies.
    /// Inside a window, if SOC > the window's target, export is allowed up to export_power_limit_w.
    /// If SOC <= target, export is curtailed to 0 (battery reserves for backup).
    pub export_start_1: f64,
    pub export_end_1: f64,
    pub export_target_soc_1: f64,
    pub export_start_2: f64,
    pub export_end_2: f64,
    pub export_target_soc_2: f64,
    pub export_start_3: f64,
    pub export_end_3: f64,
    pub export_target_soc_3: f64,
    /// Global export power limit in watts (applied during any active export window).
    pub export_power_limit_w: f64,
    /// When true, export limit scheduling is active.
    pub enable_export_schedule: bool,
}

impl Schedule {
    /// Apply Modbus schedule register writes without coupling enable flags to
    /// slot storage. Raw time values are retained exactly; invalid HHMM values
    /// are represented as `-1.0` in the parsed physics model.
    pub fn apply_modbus_updates(&mut self, updates: &std::collections::HashMap<u16, u16>) {
        // Later firmware accepts raw 0000-2399 values verbatim (including
        // minute fields 60-99), but acknowledges and ignores larger values.
        let accepted_updates: std::collections::HashMap<u16, u16> = updates
            .iter()
            .filter(|(address, value)| schedule_time_write_is_accepted(**address, **value))
            .map(|(&address, &value)| (address, value))
            .collect();
        let updates = &accepted_updates;
        self.record_raw_time_writes(updates);
        // Charge slot 1 (HR 94-95) — primary
        if let Some(&v) = updates.get(&94) {
            self.charge_start = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&95) {
            self.charge_end = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        // Charge slot 2 (HR 31-32, GivTCP Gen3 aliases HR 243-244)
        if let Some(&v) = updates.get(&31).or_else(|| updates.get(&243)) {
            self.charge_start_2 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&32).or_else(|| updates.get(&244)) {
            self.charge_end_2 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        // Discharge slot 1 (HR 56-57) — primary
        if let Some(&v) = updates.get(&56) {
            self.discharge_start = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&57) {
            self.discharge_end = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        // Discharge slot 2 (HR 44-45)
        if let Some(&v) = updates.get(&44) {
            self.discharge_start_2 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&45) {
            self.discharge_end_2 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        // Charge target SOC (HR 116)
        if let Some(&v) = updates.get(&116) {
            self.charge_target_soc = v as f64;
        }
        // Charge target SOC slot 1 per-slot (HR 242)
        if let Some(&v) = updates.get(&242) {
            self.charge_target_soc = v as f64;
        }
        // Charge target SOC slot 2 per-slot (HR 245)
        if let Some(&v) = updates.get(&245) {
            self.charge_target_soc_2 = v as f64;
        }
        // Discharge target SOC slot 1 per-slot (HR 272)
        if let Some(&v) = updates.get(&272) {
            self.discharge_target_soc = v as f64;
        }
        // Discharge target SOC slot 2 per-slot (HR 275)
        if let Some(&v) = updates.get(&275) {
            self.discharge_target_soc_2 = v as f64;
        }
        // Charge slot 3-10 (HR 246-268, alternating start/end)
        if let Some(&v) = updates.get(&246) {
            self.charge_start_3 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&247) {
            self.charge_end_3 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&248) {
            self.charge_target_soc_3 = v as f64;
        }
        if let Some(&v) = updates.get(&249) {
            self.charge_start_4 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&250) {
            self.charge_end_4 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&251) {
            self.charge_target_soc_4 = v as f64;
        }
        if let Some(&v) = updates.get(&252) {
            self.charge_start_5 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&253) {
            self.charge_end_5 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&254) {
            self.charge_target_soc_5 = v as f64;
        }
        if let Some(&v) = updates.get(&255) {
            self.charge_start_6 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&256) {
            self.charge_end_6 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&257) {
            self.charge_target_soc_6 = v as f64;
        }
        if let Some(&v) = updates.get(&258) {
            self.charge_start_7 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&259) {
            self.charge_end_7 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&260) {
            self.charge_target_soc_7 = v as f64;
        }
        if let Some(&v) = updates.get(&261) {
            self.charge_start_8 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&262) {
            self.charge_end_8 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&263) {
            self.charge_target_soc_8 = v as f64;
        }
        if let Some(&v) = updates.get(&264) {
            self.charge_start_9 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&265) {
            self.charge_end_9 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&266) {
            self.charge_target_soc_9 = v as f64;
        }
        if let Some(&v) = updates.get(&267) {
            self.charge_start_10 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&268) {
            self.charge_end_10 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&269) {
            self.charge_target_soc_10 = v as f64;
        }
        // Discharge slot 3-10 (HR 276-298, alternating start/end)
        if let Some(&v) = updates.get(&276) {
            self.discharge_start_3 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&277) {
            self.discharge_end_3 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&278) {
            self.discharge_target_soc_3 = v as f64;
        }
        if let Some(&v) = updates.get(&279) {
            self.discharge_start_4 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&280) {
            self.discharge_end_4 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&281) {
            self.discharge_target_soc_4 = v as f64;
        }
        if let Some(&v) = updates.get(&282) {
            self.discharge_start_5 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&283) {
            self.discharge_end_5 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&284) {
            self.discharge_target_soc_5 = v as f64;
        }
        if let Some(&v) = updates.get(&285) {
            self.discharge_start_6 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&286) {
            self.discharge_end_6 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&287) {
            self.discharge_target_soc_6 = v as f64;
        }
        if let Some(&v) = updates.get(&288) {
            self.discharge_start_7 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&289) {
            self.discharge_end_7 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&290) {
            self.discharge_target_soc_7 = v as f64;
        }
        if let Some(&v) = updates.get(&291) {
            self.discharge_start_8 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&292) {
            self.discharge_end_8 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&293) {
            self.discharge_target_soc_8 = v as f64;
        }
        if let Some(&v) = updates.get(&294) {
            self.discharge_start_9 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&295) {
            self.discharge_end_9 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&296) {
            self.discharge_target_soc_9 = v as f64;
        }
        if let Some(&v) = updates.get(&297) {
            self.discharge_start_10 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&298) {
            self.discharge_end_10 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&299) {
            self.discharge_target_soc_10 = v as f64;
        }
        // EMS discharge slots 1-3 (HR 2044-2052)
        if let Some(&v) = updates.get(&2044) {
            self.discharge_start = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&2045) {
            self.discharge_end = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&2046) {
            self.discharge_target_soc = v as f64;
        }
        if let Some(&v) = updates.get(&2047) {
            self.discharge_start_2 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&2048) {
            self.discharge_end_2 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&2049) {
            self.discharge_target_soc_2 = v as f64;
        }
        if let Some(&v) = updates.get(&2050) {
            self.discharge_start_3 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&2051) {
            self.discharge_end_3 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&2052) {
            self.discharge_target_soc_3 = v as f64;
        }
        // EMS charge slots 1-3 (HR 2053-2061)
        if let Some(&v) = updates.get(&2053) {
            self.charge_start = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&2054) {
            self.charge_end = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&2055) {
            self.charge_target_soc = v as f64;
        }
        if let Some(&v) = updates.get(&2056) {
            self.charge_start_2 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&2057) {
            self.charge_end_2 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&2058) {
            self.charge_target_soc_2 = v as f64;
        }
        if let Some(&v) = updates.get(&2059) {
            self.charge_start_3 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&2060) {
            self.charge_end_3 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&2061) {
            self.charge_target_soc_3 = v as f64;
        }

        // HR 96/59 toggle schedule execution without modifying stored slots.
        if let Some(&v) = updates.get(&96) {
            self.enable_charge = v != 0;
        }
        if let Some(&v) = updates.get(&59) {
            self.enable_discharge = v != 0;
        }
        // TPH charge target SOC (HR 1111) — same as HR 116
        if let Some(&v) = updates.get(&1111) {
            self.charge_target_soc = v as f64;
        }
        if let Some(&v) = updates.get(&1112) {
            self.enable_charge = v != 0;
        }
        if let Some(&v) = updates.get(&1113) {
            self.charge_start = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&1114) {
            self.charge_end = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&1115) {
            self.charge_start_2 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&1116) {
            self.charge_end_2 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&1118) {
            self.discharge_start = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&1119) {
            self.discharge_end = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&1120) {
            self.discharge_start_2 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&1121) {
            self.discharge_end_2 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        // EMS export slots 1-3 (HR 2062-2070)
        if let Some(&v) = updates.get(&2062) {
            self.export_start_1 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&2063) {
            self.export_end_1 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&2064) {
            self.export_target_soc_1 = v as f64;
        }
        if let Some(&v) = updates.get(&2065) {
            self.export_start_2 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&2066) {
            self.export_end_2 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&2067) {
            self.export_target_soc_2 = v as f64;
        }
        if let Some(&v) = updates.get(&2068) {
            self.export_start_3 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&2069) {
            self.export_end_3 = hhmm_to_schedule_hours(v).unwrap_or(-1.0);
        }
        if let Some(&v) = updates.get(&2070) {
            self.export_target_soc_3 = v as f64;
        }
    }

    /// Preserve exact raw values for all Modbus schedule start/end registers.
    pub fn record_raw_time_writes(&mut self, updates: &std::collections::HashMap<u16, u16>) {
        for (&address, &value) in updates {
            if is_schedule_time_register(address) {
                self.raw_time_registers.insert(address, value);
            }
        }
    }

    /// Return a preserved raw value, falling back to a value derived from the
    /// parsed schedule model when the register has not been written directly.
    pub fn raw_time_or(&self, address: u16, derived: u16) -> u16 {
        self.raw_time_registers
            .get(&address)
            .copied()
            .unwrap_or(derived)
    }

    /// Whether any charge-slot endpoint has been written directly over Modbus,
    /// including an invalid value that should suppress always-on fallback.
    pub fn has_raw_charge_times(&self) -> bool {
        self.raw_time_registers.keys().any(|address| {
            matches!(
                address,
                31..=32 | 94..=95 | 243..=244 | 246..=269
                    | 1113..=1116 | 2053..=2061
            )
        })
    }

    /// Whether any discharge-slot endpoint has been written directly over
    /// Modbus, including invalid values.
    pub fn has_raw_discharge_times(&self) -> bool {
        self.raw_time_registers.keys().any(|address| {
            matches!(
                address,
                44..=45 | 56..=57 | 276..=299 | 1118..=1121 | 2044..=2052
            )
        })
    }
}

fn hhmm_to_schedule_hours(value: u16) -> Option<f64> {
    if value == 60 {
        return None;
    }
    let hours = value / 100;
    let minutes = value % 100;
    (hours <= 23 && minutes <= 59).then_some(hours as f64 + minutes as f64 / 60.0)
}

/// Whether an address is a charge/discharge schedule start/end register.
pub fn is_schedule_time_register(address: u16) -> bool {
    matches!(
        address,
        31..=32 | 44..=45 | 56..=57 | 94..=95
            | 243..=244 | 246..=247 | 249..=250 | 252..=253
            | 255..=256 | 258..=259 | 261..=262 | 264..=265 | 267..=268
            | 276..=277 | 279..=280 | 282..=283 | 285..=286
            | 288..=289 | 291..=292 | 294..=295 | 297..=298
            | 1113..=1116 | 1118..=1121
            | 2044..=2045 | 2047..=2048 | 2050..=2051
            | 2053..=2054 | 2056..=2057 | 2059..=2060
            | 2062 | 2063 | 2065 | 2066 | 2068 | 2069
    )
}

/// Later-firmware schedule validation: time registers accept the raw numeric
/// range 0000-2399 without separately validating the minute component.
pub fn schedule_time_write_is_accepted(address: u16, value: u16) -> bool {
    !is_schedule_time_register(address) || value < 2400
}

impl Default for Schedule {
    fn default() -> Self {
        Self {
            charge_start: 0.0,
            charge_end: 0.0,
            discharge_start: 0.0,
            discharge_end: 0.0,
            charge_start_2: 0.0,
            charge_end_2: 0.0,
            discharge_start_2: 0.0,
            discharge_end_2: 0.0,
            charge_target_soc: 100.0,
            charge_target_soc_2: 100.0,
            discharge_target_soc: 4.0,
            discharge_target_soc_2: 4.0,
            charge_start_3: 0.0,
            charge_end_3: 0.0,
            charge_target_soc_3: 100.0,
            charge_start_4: 0.0,
            charge_end_4: 0.0,
            charge_target_soc_4: 100.0,
            charge_start_5: 0.0,
            charge_end_5: 0.0,
            charge_target_soc_5: 100.0,
            charge_start_6: 0.0,
            charge_end_6: 0.0,
            charge_target_soc_6: 100.0,
            charge_start_7: 0.0,
            charge_end_7: 0.0,
            charge_target_soc_7: 100.0,
            charge_start_8: 0.0,
            charge_end_8: 0.0,
            charge_target_soc_8: 100.0,
            charge_start_9: 0.0,
            charge_end_9: 0.0,
            charge_target_soc_9: 100.0,
            charge_start_10: 0.0,
            charge_end_10: 0.0,
            charge_target_soc_10: 100.0,
            discharge_start_3: 0.0,
            discharge_end_3: 0.0,
            discharge_target_soc_3: 4.0,
            discharge_start_4: 0.0,
            discharge_end_4: 0.0,
            discharge_target_soc_4: 4.0,
            discharge_start_5: 0.0,
            discharge_end_5: 0.0,
            discharge_target_soc_5: 4.0,
            discharge_start_6: 0.0,
            discharge_end_6: 0.0,
            discharge_target_soc_6: 4.0,
            discharge_start_7: 0.0,
            discharge_end_7: 0.0,
            discharge_target_soc_7: 4.0,
            discharge_start_8: 0.0,
            discharge_end_8: 0.0,
            discharge_target_soc_8: 4.0,
            discharge_start_9: 0.0,
            discharge_end_9: 0.0,
            discharge_target_soc_9: 4.0,
            discharge_start_10: 0.0,
            discharge_end_10: 0.0,
            discharge_target_soc_10: 4.0,
            enable_charge: false,
            enable_discharge: false,
            raw_time_registers: std::collections::BTreeMap::new(),
            export_start_1: 0.0,
            export_end_1: 0.0,
            export_target_soc_1: 50.0,
            export_start_2: 0.0,
            export_end_2: 0.0,
            export_target_soc_2: 50.0,
            export_start_3: 0.0,
            export_end_3: 0.0,
            export_target_soc_3: 50.0,
            export_power_limit_w: 0.0,
            enable_export_schedule: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn serial_test_ts() -> NaiveDateTime {
        chrono::NaiveDate::from_ymd_opt(2026, 6, 21)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap()
    }

    #[test]
    fn export_limit_is_enabled_by_default_and_old_saves_load_enabled() {
        // `export_limit_enabled` models the three-phase HR 1103 flag. A plant
        // saved before it existed carries a configured limit that was always
        // applied, so it must load enabled.
        assert!(InverterState::default().export_limit_enabled);
        let mut v = serde_json::to_value(InverterState::default()).unwrap();
        v.as_object_mut().unwrap().remove("export_limit_enabled");
        let i: InverterState = serde_json::from_value(v).unwrap();
        assert!(i.export_limit_enabled);

        let off = InverterState {
            export_limit_enabled: false,
            ..InverterState::default()
        };
        let back: InverterState =
            serde_json::from_str(&serde_json::to_string(&off).unwrap()).unwrap();
        assert!(!back.export_limit_enabled, "a disabled flag round-trips");
    }

    #[test]
    fn battery_serial_defaults_to_unassigned_and_old_saves_load_without_one() {
        assert_eq!(BatteryState::default().serial, "");
        // A plant saved before 0.18.10 has no `serial`: it loads as unassigned,
        // so the projection keeps the positional BAT0000001 it always read.
        let mut v = serde_json::to_value(BatteryState::default()).unwrap();
        v.as_object_mut().unwrap().remove("serial");
        let b: BatteryState = serde_json::from_value(v).unwrap();
        assert_eq!(b.serial, "");
    }

    #[test]
    fn battery_serial_survives_a_save_and_load() {
        let mut state = PlantState::with_battery_count(serial_test_ts(), 2);
        state.assign_battery_serials("K3F9Q");
        let json = serde_json::to_string(&state).unwrap();
        let back: PlantState = serde_json::from_str(&json).unwrap();
        assert_eq!(back.batteries[0].serial, "BATK3F9Q01");
        assert_eq!(back.batteries[1].serial, "BATK3F9Q02");
        assert_eq!(back.battery.serial, "BATK3F9Q01");
    }

    #[test]
    fn assign_battery_serials_gives_each_module_ten_alphanumerics_from_the_plant_tag() {
        let mut state = PlantState::with_battery_count(serial_test_ts(), 6);
        state.assign_battery_serials("K3F9Q");
        let serials: Vec<&str> = state.batteries.iter().map(|b| b.serial.as_str()).collect();
        assert_eq!(
            serials,
            [
                "BATK3F9Q01",
                "BATK3F9Q02",
                "BATK3F9Q03",
                "BATK3F9Q04",
                "BATK3F9Q05",
                "BATK3F9Q06"
            ]
        );
        // `battery` mirrors `batteries[0]`.
        assert_eq!(state.battery.serial, "BATK3F9Q01");
    }

    #[test]
    fn assign_battery_serials_keeps_a_module_s_serial_and_never_duplicates_one() {
        // A module already carrying a serial keeps it (it is that battery's
        // identity); new modules take the next free number.
        let mut state = PlantState::with_battery_count(serial_test_ts(), 3);
        state.batteries[1].serial = "BATK3F9Q01".into();
        state.assign_battery_serials("K3F9Q");
        let serials: Vec<&str> = state.batteries.iter().map(|b| b.serial.as_str()).collect();
        assert_eq!(serials, ["BATK3F9Q02", "BATK3F9Q01", "BATK3F9Q03"]);
    }

    #[test]
    fn new_plant_tag_is_five_alphanumerics_and_differs_between_plants() {
        let tags: std::collections::HashSet<String> = (0..50).map(|_| new_plant_tag()).collect();
        assert!(tags.len() >= 49, "plant tags collide: {tags:?}");
        for t in &tags {
            assert_eq!(t.len(), 5, "{t:?}");
            assert!(
                t.chars()
                    .all(|c| c.is_ascii_digit() || c.is_ascii_uppercase()),
                "{t:?}"
            );
        }
    }

    #[test]
    fn pause_is_an_allowlist_of_the_models_givtcp_gives_it() {
        use PauseSupport::{ModeAndWindow, ModeOnly, None as NoPause};
        // GivTCP `PAUSE_MODELS` (window), plus the AC and Gen1 (mode only).
        for model in [
            "Gen3", // PlantConfig's legacy default
            "Gen2Hybrid",
            "Gen3Hybrid",
            "AllInOne6",
            "AllInOne",
            "AllInOne5",
            "Gateway12kW",
            "Gen3HvHybrid6kW",
            "Gen3HvHybrid8kW",
            "Gen3HvHybrid10kW",
            "AIOHybrid6kW",
            "AIOHybrid12kW",
            // The one knowing difference: HEM serves Timed Discharge here.
            "ACCoupledThreePhase6kW",
        ] {
            assert_eq!(pause_support(model, 612), ModeAndWindow, "{model}");
        }
        // Not in `PAUSE_MODELS`: Polar, Gen3 Plus, Gen4, three-phase, EMS, PV.
        for model in [
            "Polar5kW",
            "Polar4600",
            "Polar3600",
            "Polar6kW",
            "Polar7kW",
            "Polar8kW",
            "Gen3Plus5kW",
            "Gen3Plus4600",
            "Gen3Plus3600",
            "Gen3Plus6kW",
            "Gen3Plus7kW",
            "Gen3Plus8kW",
            "Gen4Hybrid6kW",
            "ThreePhase",
            "ThreePhase8kW",
            "ThreePhase10kW",
            "ThreePhase11kW",
            "CommercialAllInOne30kW",
            "EMS",
            "EmsCommercial",
            "PVInverter5kW",
            "PVInverter4600",
            "PVInverter3600",
            "PVInverter6kW",
            "SomethingUnknown",
        ] {
            assert_eq!(pause_support(model, 612), NoPause, "{model}");
        }
        assert_eq!(pause_support("ACCoupled", 200), ModeOnly);
        assert_eq!(pause_support("ACCoupled2", 200), ModeOnly);
        assert_eq!(pause_support("Gen1Hybrid", 252), ModeOnly);
    }

    #[test]
    fn pause_firmware_minimums_are_inclusive() {
        use PauseSupport::{ModeOnly, None as NoPause};
        assert_eq!(pause_support("ACCoupled", 199), NoPause);
        assert_eq!(pause_support("ACCoupled", 200), ModeOnly);
        assert_eq!(pause_support("Gen1Hybrid", 186), NoPause);
        assert_eq!(pause_support("Gen1Hybrid", 187), ModeOnly);
    }

    // --- Battery cutoff and the Gen 1 4xx reserve fault (HEM #540) ---

    #[test]
    fn gen1_on_the_4xx_firmware_line_ignores_the_reserve() {
        assert!(ignores_battery_reserve("Gen1Hybrid", 449));
        assert!(ignores_battery_reserve("Gen1Hybrid", 451));
        assert!(ignores_battery_reserve("Gen1Hybrid", 400));
        assert!(ignores_battery_reserve("Gen1Hybrid", 499));
        // The 1xx/2xx line carries the "Reserve limit fix".
        assert!(!ignores_battery_reserve("Gen1Hybrid", 187));
        assert!(!ignores_battery_reserve("Gen1Hybrid", 252));
        assert!(!ignores_battery_reserve("Gen1Hybrid", 399));
        assert!(!ignores_battery_reserve("Gen1Hybrid", 500));
        // Firmware 0 is the type default (252), which is not 4xx.
        assert!(!ignores_battery_reserve("Gen1Hybrid", 0));
    }

    #[test]
    fn the_resolved_20xx_hybrids_follow_the_gen1_rule_on_4xx() {
        // As in `pause_support`: century 4 resolves to a Gen1.
        assert!(ignores_battery_reserve("Hybrid4600", 451));
        assert!(ignores_battery_reserve("Hybrid3600", 451));
        assert!(!ignores_battery_reserve("Hybrid4600", 318));
        assert!(!ignores_battery_reserve("Hybrid4600", 852));
    }

    #[test]
    fn no_other_model_ignores_the_reserve() {
        for model in [
            "Gen2Hybrid",
            "Gen3Hybrid",
            "Gen3",
            "Gen3Plus5kW",
            "ACCoupled",
            "ACCoupled2",
            "AllInOne",
            "Gen3HvHybrid8kW",
            "AIOHybrid10kW",
            "ThreePhase",
            "Gateway12kW",
            "Polar5kW",
        ] {
            assert!(!ignores_battery_reserve(model, 451), "{model} on 451");
            assert!(!ignores_battery_reserve(model, 0), "{model} default");
        }
    }

    #[test]
    fn a_gen1_on_4xx_firmware_does_not_answer_a_pause_mode_read() {
        // GivTCP #673/#698: ARM 451 takes the HR 318 write but never answers
        // a read of it.
        assert!(!answers_pause_mode_read("Gen1Hybrid", 451));
        assert!(!answers_pause_mode_read("Gen1Hybrid", 449));
        assert!(!answers_pause_mode_read("Hybrid4600", 451));
        assert!(answers_pause_mode_read("Gen1Hybrid", 187));
        assert!(answers_pause_mode_read("Gen1Hybrid", 252));
        assert!(answers_pause_mode_read("Gen1Hybrid", 0));
        for model in [
            "Gen2Hybrid",
            "Gen3Hybrid",
            "ACCoupled",
            "AllInOne",
            "Hybrid4600",
        ] {
            assert!(answers_pause_mode_read(model, 0), "{model}");
        }
    }

    #[test]
    fn the_discharge_floor_is_the_higher_of_reserve_and_cutoff() {
        assert_eq!(discharge_floor_soc(15.0, 4.0, false), 15.0);
        assert_eq!(discharge_floor_soc(15.0, 20.0, false), 20.0);
        assert_eq!(discharge_floor_soc(4.0, 4.0, false), 4.0);
    }

    #[test]
    fn firmware_that_ignores_the_reserve_stops_only_at_the_cutoff() {
        assert_eq!(discharge_floor_soc(15.0, 4.0, true), 4.0);
        assert_eq!(discharge_floor_soc(15.0, 15.0, true), 15.0);
        assert_eq!(discharge_floor_soc(15.0, 20.0, true), 20.0);
    }

    fn plant_with_soc(soc: f64, reserve: f64, cutoff: f64) -> PlantState {
        let mut state = PlantState::new(
            chrono::NaiveDate::from_ymd_opt(2025, 6, 21)
                .unwrap()
                .and_hms_opt(12, 0, 0)
                .unwrap(),
        );
        state.batteries[0].soc_percent = soc;
        state.batteries[0].min_soc = reserve;
        state.battery_discharge_min_power_reserve = cutoff;
        state.sync_battery_from_vec();
        state
    }

    #[test]
    fn a_cutoff_above_the_reserve_stops_the_discharge_ceiling() {
        let state = plant_with_soc(15.0, 4.0, 15.0);
        assert_eq!(state.min_discharge_soc(), 15.0);
        assert_eq!(state.discharge_power_ceiling_w(), 0.0);
        // Above it, discharge is allowed as before.
        let state = plant_with_soc(30.0, 4.0, 15.0);
        assert!(state.discharge_power_ceiling_w() > 0.0);
    }

    #[test]
    fn a_gen1_4xx_discharges_through_its_reserve_down_to_the_cutoff() {
        let mut state = plant_with_soc(10.0, 15.0, 4.0);
        state.config.inverter_type = "Gen1Hybrid".into();
        state.inverter.arm_firmware_version = 451;
        assert_eq!(state.min_discharge_soc(), 4.0);
        assert!(state.discharge_power_ceiling_w() > 0.0);
        // The same plant on fixed firmware holds at the reserve.
        state.inverter.arm_firmware_version = 252;
        assert_eq!(state.min_discharge_soc(), 15.0);
        assert_eq!(state.discharge_power_ceiling_w(), 0.0);
    }

    #[test]
    fn effective_arm_firmware_is_the_override_or_the_type_default() {
        assert_eq!(effective_arm_firmware("Gen1Hybrid", 0), 252);
        assert_eq!(effective_arm_firmware("Gen2Hybrid", 0), 852);
        assert_eq!(effective_arm_firmware("Gen3Hybrid", 0), 318);
        assert_eq!(effective_arm_firmware("Gen3Plus5kW", 0), 452);
        assert_eq!(effective_arm_firmware("Gen3Plus8kW", 0), 452);
        assert_eq!(effective_arm_firmware("ThreePhase", 0), 612);
        assert_eq!(effective_arm_firmware("ACCoupledThreePhase6kW", 0), 612);
        assert_eq!(effective_arm_firmware("ACCoupled", 0), 318);
        assert_eq!(effective_arm_firmware("Hybrid4600", 0), 318);
        assert_eq!(effective_arm_firmware("Gen3", 0), 318);
        // A non-zero override always wins.
        assert_eq!(effective_arm_firmware("Gen1Hybrid", 852), 852);
        assert_eq!(effective_arm_firmware("ThreePhase", 99), 99);
    }

    #[test]
    fn pause_uses_the_effective_firmware_for_firmware_zero() {
        // 0 resolves to the type default before the minimums apply, so the
        // result is the same as passing that default explicitly.
        for model in [
            "Gen1Hybrid",
            "Gen2Hybrid",
            "Gen3Hybrid",
            "Hybrid4600",
            "Hybrid3600",
            "ACCoupled",
            "ACCoupled2",
            "Polar5kW",
            "ThreePhase",
        ] {
            assert_eq!(
                pause_support(model, 0),
                pause_support(model, effective_arm_firmware(model, 0)),
                "{model}"
            );
        }
    }

    #[test]
    fn the_0x2002_and_0x2003_hybrids_are_resolved_by_firmware_century() {
        // givenergy-modbus `resolve_model` files every "20" hybrid by ARM
        // firmware century: 3 -> Gen3, 8/9 -> Gen2, anything else -> Gen1.
        use PauseSupport::{ModeAndWindow, ModeOnly, None as NoPause};
        for model in ["Hybrid4600", "Hybrid3600"] {
            // Gen3 / Gen2: the window, whatever the minor version.
            for fw in [300, 318, 399, 800, 852, 999] {
                assert_eq!(pause_support(model, fw), ModeAndWindow, "{model} {fw}");
            }
            // Gen1 (any other century): the mode alone from 187.
            for fw in [187, 252, 452, 612] {
                assert_eq!(pause_support(model, fw), ModeOnly, "{model} {fw}");
            }
            for fw in [1, 186] {
                assert_eq!(pause_support(model, fw), NoPause, "{model} {fw}");
            }
            // Firmware 0 is the type default (318, century 3).
            assert_eq!(pause_support(model, 0), ModeAndWindow, "{model} default");
        }
    }

    #[test]
    fn pause_firmware_zero_means_the_model_default_not_too_old() {
        // `arm_firmware_version` 0 is "the per-type default" (or a register
        // store nothing has projected yet), never a real firmware.
        assert_eq!(pause_support("Gen1Hybrid", 0), PauseSupport::ModeOnly);
        assert_eq!(pause_support("ACCoupled", 0), PauseSupport::ModeOnly);
        assert_eq!(pause_support("ACCoupled2", 0), PauseSupport::ModeOnly);
    }

    #[test]
    fn apply_soh_new_pack_has_zero_history() {
        let mut b = BatteryState {
            nominal_capacity_kwh: 8.2,
            ..BatteryState::default()
        };
        b.apply_soh(1.0, 1.5);
        assert_eq!(b.soh, 1.0);
        assert_eq!(b.capacity_kwh, 8.2);
        assert_eq!(b.throughput_kwh, 0.0);
        assert_eq!(b.cycle_count, 0.0);
        assert_eq!(b.max_charge_kw, 1.5);
        assert_eq!(b.max_discharge_kw, 1.5);
    }

    #[test]
    fn apply_soh_derives_consistent_history_and_limits() {
        let mut b = BatteryState {
            nominal_capacity_kwh: 8.2,
            ..BatteryState::default()
        };
        b.apply_soh(0.8, 10.0);
        assert!((b.soh - 0.8).abs() < 1e-12);
        assert!((b.capacity_kwh - 8.2 * 0.8).abs() < 1e-9);
        let cycles = 0.2 / BATTERY_DEGRADATION_PER_CYCLE;
        assert!((b.cycle_count - cycles).abs() < 1e-6);
        assert!((b.throughput_kwh - cycles * 8.2).abs() < 1e-6);
        // 0.7C on usable capacity, below the per-module cap.
        assert!((b.max_charge_kw - 8.2 * 0.8 * 0.7).abs() < 1e-9);
        assert_eq!(b.max_charge_kw, b.max_discharge_kw);
    }

    #[test]
    fn apply_soh_is_floored_at_min_soh() {
        for requested in [0.3, 0.0, -1.0, f64::NAN] {
            let mut b = BatteryState {
                nominal_capacity_kwh: 8.2,
                ..BatteryState::default()
            };
            b.apply_soh(requested, 10.0);
            assert_eq!(b.soh, BATTERY_MIN_SOH, "requested {requested}");
        }
        let mut b = BatteryState::default();
        b.apply_soh(1.7, 10.0);
        assert_eq!(b.soh, 1.0);
    }

    /// Regression: the EMS export-slot registers (HR 2062-2070) were
    /// modelled, projected, and honoured by `ScheduleEngine`, but
    /// `Schedule::apply_modbus_updates` never consumed them — so an EMS
    /// client configuring export windows saw an acknowledged write with no
    /// state change AND the read-back (which projects from the Schedule
    /// fields) showed the defaults. Same class as the 0.17.2 pause-slot
    /// CLI bug and the 0.17.4 schedule persistence fixes.
    #[test]
    fn ems_export_slot_writes_apply_to_schedule_and_persist_raw() {
        let mut schedule = Schedule::default();
        let mut updates: HashMap<u16, u16> = HashMap::new();
        updates.insert(2062, 1600); // slot 1 start
        updates.insert(2063, 1800); // slot 1 end
        updates.insert(2064, 50); // slot 1 target SOC
        updates.insert(2065, 1560); // slot 2 start (minutes=60, accepted raw 0-2399)
        updates.insert(2067, 30); // slot 2 target

        schedule.apply_modbus_updates(&updates);
        schedule.record_raw_time_writes(&updates);

        // Parsed hours: slot 1 normal, slot 2 invalid -> -1.
        assert_eq!(schedule.export_start_1, 16.0 + 0.0 / 60.0);
        assert_eq!(schedule.export_end_1, 18.0);
        assert_eq!(schedule.export_target_soc_1, 50.0);
        assert_eq!(schedule.export_start_2, -1.0);
        assert_eq!(schedule.export_target_soc_2, 30.0);

        // Raw values are preserved verbatim for read-back, including the
        // invalid-but-accepted 1560 (mirrors the 0.17.5 contract for other
        // schedule time registers).
        assert_eq!(schedule.raw_time_or(2062, 60), 1600);
        assert_eq!(schedule.raw_time_or(2063, 60), 1800);
        assert_eq!(schedule.raw_time_or(2065, 60), 1560);
        // Time-register family membership so later-firmware validation
        // (>2399 ignored) applies uniformly to EMS export slots too.
        assert!(is_schedule_time_register(2062));
        assert!(is_schedule_time_register(2063));
        assert!(is_schedule_time_register(2065));
        assert!(is_schedule_time_register(2066));
        assert!(is_schedule_time_register(2068));
        assert!(is_schedule_time_register(2069));
        assert!(!is_schedule_time_register(2064)); // target SOCs aren't time registers

        // Later-firmware accept/reject: values 0-2399 pass, >=2400 rejected.
        assert!(schedule_time_write_is_accepted(2062, 2399));
        assert!(!schedule_time_write_is_accepted(2062, 2400));
    }

    #[test]
    fn dc_battery_limit_register_uses_zero_to_fifty_scale() {
        assert_eq!(dc_battery_limit_raw_to_percent(0), 0.0);
        assert_eq!(dc_battery_limit_raw_to_percent(25), 50.0);
        assert_eq!(dc_battery_limit_raw_to_percent(50), 100.0);
        assert_eq!(dc_battery_limit_raw_to_percent(51), 100.0);

        assert_eq!(battery_limit_percent_to_dc_raw(0.0), 0.0);
        assert_eq!(battery_limit_percent_to_dc_raw(50.0), 25.0);
        assert_eq!(battery_limit_percent_to_dc_raw(100.0), 50.0);
    }

    // GivTCP `write.py` (set charge rate): for a DC hybrid the HR111/112
    // register holds `watts / (capacity / 2) * 50`, i.e. a percentage of battery
    // *capacity* where 50 means 0.5C. `read.py` inverts it as
    // `min(reg / 100 * capacity_w, inverter_max)`. The expected watts below come
    // from that arithmetic, not from this crate's own formula.
    fn dc_limit_w(inverter_type: &str, raw: u16, max_w: f64, capacity_kwh: f64) -> f64 {
        battery_limit_ceiling_w(
            inverter_type,
            dc_battery_limit_raw_to_percent(raw),
            max_w,
            capacity_kwh,
        )
    }

    #[test]
    fn dc_hybrid_limit_register_is_a_percentage_of_battery_capacity() {
        // Issue #346: Gen1 Hybrid, 9.5 kWh. reg 17 = 17% of 9500 Wh = 1615 W.
        assert!((dc_limit_w("Gen1Hybrid", 17, 2600.0, 9.5) - 1615.0).abs() < 1e-6);
        // reg 10 = 950 W.
        assert!((dc_limit_w("Gen1Hybrid", 10, 2600.0, 9.5) - 950.0).abs() < 1e-6);
        // reg 0 stops charging.
        assert_eq!(dc_limit_w("Gen1Hybrid", 0, 2600.0, 9.5), 0.0);
    }

    #[test]
    fn dc_hybrid_limit_above_the_inverter_maximum_does_not_throttle() {
        // The reporter's reg 31 asks for 2945 W on a 9.5 kWh pack, above the
        // 2600 W inverter, so the inverter's own ceiling applies and the
        // observed 2.4 kW overnight charge was correct behaviour.
        assert_eq!(dc_limit_w("Gen1Hybrid", 31, 2600.0, 9.5), 2600.0);
        assert_eq!(dc_limit_w("Gen1Hybrid", 50, 2600.0, 9.5), 2600.0);
    }

    #[test]
    fn dc_hybrid_limit_on_a_small_pack_reaches_full_scale_at_register_50() {
        // 5.12 kWh: reg 50 = 0.5C = 2560 W, still within the 2600 W inverter.
        assert!((dc_limit_w("Gen1Hybrid", 50, 2600.0, 5.12) - 2560.0).abs() < 1e-6);
        assert!((dc_limit_w("Gen1Hybrid", 25, 2600.0, 5.12) - 1280.0).abs() < 1e-6);
    }

    #[test]
    fn single_phase_hv_hybrids_use_the_dc_rate_scale_and_the_hv_curve() {
        // Issue #432: the 0x81xx / 0x82xx families keep the single-phase
        // DC-hybrid HR 111/112 (0-50) rate registers, and still simulate the
        // 24S HV pack voltage curve.
        for inv in [
            "Gen3HvHybrid6kW",
            "Gen3HvHybrid8kW",
            "Gen3HvHybrid10kW",
            "AIOHybrid6kW",
            "AIOHybrid8kW",
            "AIOHybrid10kW",
            "AIOHybrid12kW",
        ] {
            assert!(!is_three_phase_inverter_type(inv), "{inv}");
            assert!(battery_limit_is_capacity_relative(inv), "{inv}");
            assert!(battery_voltage_uses_hv_scale(inv), "{inv}");
        }
        for inv in [
            "ThreePhase",
            "ACCoupledThreePhase6kW",
            "CommercialAllInOne30kW",
        ] {
            assert!(is_three_phase_inverter_type(inv), "{inv}");
            assert!(!battery_limit_is_capacity_relative(inv), "{inv}");
            assert!(battery_voltage_uses_hv_scale(inv), "{inv}");
        }
        assert!(!battery_voltage_uses_hv_scale("Gen3Hybrid"));
        assert!(!battery_voltage_uses_hv_scale("AllInOne6"));
    }

    #[test]
    fn direct_percentage_banks_stay_a_percentage_of_the_inverter_maximum() {
        // AC-coupled HR313/314 and three-phase HR1110/1108 are direct
        // percentages of the inverter maximum (GivTCP `batmaxrate * limit / 100`),
        // whatever the pack size.
        for inverter_type in ["ACCoupled", "ThreePhase", "Gateway12kW"] {
            assert!(!battery_limit_is_capacity_relative(inverter_type));
            let ceiling = battery_limit_ceiling_w(inverter_type, 62.0, 3000.0, 20.0);
            assert!(
                (ceiling - 1860.0).abs() < 1e-6,
                "{inverter_type}: {ceiling}"
            );
        }
    }

    #[test]
    fn every_single_phase_dc_family_uses_the_capacity_relative_limit() {
        for inverter_type in [
            "Gen1Hybrid",
            "Gen2Hybrid",
            "Gen3Hybrid",
            "Gen3Plus5kW",
            "Polar8kW",
            "AllInOne6",
            "AllInOne",
            "Gen4Hybrid6kW",
        ] {
            assert!(
                battery_limit_is_capacity_relative(inverter_type),
                "{inverter_type}"
            );
        }
    }

    #[test]
    fn battery_limit_ceiling_handles_degenerate_inputs() {
        // Out-of-range percentages clamp; no capacity means no capacity-relative
        // ceiling can be computed, so fall back to the hardware maximum.
        assert_eq!(
            battery_limit_ceiling_w("Gen1Hybrid", 150.0, 2600.0, 9.5),
            2600.0
        );
        assert_eq!(
            battery_limit_ceiling_w("Gen1Hybrid", -5.0, 2600.0, 9.5),
            0.0
        );
        assert_eq!(
            battery_limit_ceiling_w("Gen1Hybrid", 50.0, 2600.0, 0.0),
            2600.0 * 0.5
        );
    }

    #[test]
    fn g98_single_phase_default_is_3680_w() {
        // UK EREC G98: 16 A × 230 V = 3680 W is the single-phase
        // Micro-generator Registered Capacity. The constant is the source
        // of truth — the helper must return exactly that value for every
        // single-phase inverter family.
        assert_eq!(DEFAULT_G98_SINGLE_PHASE_EXPORT_W, 3680.0);

        for inv in &[
            "Gen1Hybrid",
            "Gen2Hybrid",
            "Gen3Hybrid",
            "Polar5kW",
            "Polar4600",
            "Polar3600",
            "Polar6kW",
            "Polar7kW",
            "Polar8kW",
            "Gen3Plus5kW",
            "Gen3Plus4600",
            "Gen3Plus3600",
            "Gen3Plus6kW",
            "Gen3Plus7kW",
            "Gen3Plus8kW",
            "PVInverter5kW",
            "PVInverter4600",
            "PVInverter3600",
            "PVInverter6kW",
            "ACCoupled",
            "ACCoupled2",
            "AllInOne6",
            "AllInOne",
            "AllInOne5",
            "Gen4Hybrid6kW",
            "Hybrid3600",
            "Hybrid4600",
            "Gateway12kW",
            // The HV hybrids are physically single-phase and use HR 26
            // (issue #432).
            "Gen3HvHybrid6kW",
            "Gen3HvHybrid8kW",
            "Gen3HvHybrid10kW",
            "AIOHybrid6kW",
            "AIOHybrid8kW",
            "AIOHybrid10kW",
            "AIOHybrid12kW",
        ] {
            assert_eq!(
                default_export_limit_w_for(inv),
                3680.0,
                "single-phase {inv} should default to UK G98 3680 W"
            );
        }
    }

    #[test]
    fn three_phase_default_is_6500_w() {
        // The three-phase default is 6500 W, a value kept from when HR 1063
        // was modelled as watts × 10. The limit now lives at HR 1102 as raw
        // watts (so 11 040 W would also round-trip); changing the default is
        // a separate decision.
        assert_eq!(DEFAULT_G98_THREE_PHASE_EXPORT_W, 6500.0);
        for inv in &[
            "ThreePhase",
            "ThreePhase8kW",
            "ThreePhase10kW",
            "ThreePhase11kW",
            "ACCoupledThreePhase6kW",
            "CommercialAllInOne30kW",
        ] {
            assert_eq!(
                default_export_limit_w_for(inv),
                6500.0,
                "{inv} should default to 6500 W"
            );
        }
    }

    #[test]
    fn ems_default_is_zero_until_operator_configures() {
        // EMS / EmsCommercial / Gateway use HR 2071, a full 16-bit register
        // with no G98 cap on the wire. The simulator mustn't pretend a
        // specific "legal default" applies — return 0 so the export-limit
        // code path is disabled until an operator sets it explicitly.
        for inv in &["EMS", "EmsCommercial"] {
            assert_eq!(
                default_export_limit_w_for(inv),
                0.0,
                "{inv} should default to 0 (operator-configured)"
            );
        }
    }

    #[test]
    fn inverter_state_default_uses_g98_single_phase_limit() {
        // `InverterState::default()` is reached whenever a plant snapshot
        // is reconstructed without an explicit inverter_type — e.g. test
        // fixtures. It must produce a sensible UK G98 single-phase value
        // (3680 W), not the old 3600 W.
        let s = InverterState::default();
        assert_eq!(s.export_limit_w, 3680.0);
    }

    #[test]
    fn schedule_enable_writes_do_not_modify_slots() {
        let mut schedule = Schedule {
            charge_start: 1.5,
            charge_end: 4.0,
            discharge_start: 17.0,
            discharge_end: 21.0,
            enable_charge: true,
            enable_discharge: true,
            ..Schedule::default()
        };

        schedule.apply_modbus_updates(&[(96, 0), (59, 0)].into());

        assert!(!schedule.enable_charge);
        assert!(!schedule.enable_discharge);
        assert_eq!((schedule.charge_start, schedule.charge_end), (1.5, 4.0));
        assert_eq!(
            (schedule.discharge_start, schedule.discharge_end),
            (17.0, 21.0)
        );
    }

    #[test]
    fn schedule_accepts_0000_to_2399_and_ignores_larger_times() {
        let mut schedule = Schedule::default();
        schedule.apply_modbus_updates(&[(94, 2360), (95, 2399), (96, 1)].into());

        assert_eq!(schedule.raw_time_or(94, 60), 2360);
        assert_eq!(schedule.raw_time_or(95, 60), 2399);
        assert_eq!(schedule.charge_start, -1.0);
        assert_eq!(schedule.charge_end, -1.0);
        assert!(schedule.enable_charge);

        schedule.apply_modbus_updates(&[(94, 2400), (95, u16::MAX)].into());
        assert_eq!(schedule.raw_time_or(94, 60), 2360);
        assert_eq!(schedule.raw_time_or(95, 60), 2399);
        assert_eq!(schedule.charge_start, -1.0);
        assert_eq!(schedule.charge_end, -1.0);
    }

    #[test]
    fn ac_coupled_keeps_3kw_ac_output_but_gets_3680w_grid_export_limit() {
        // Regression guard: a 3 kW AC-coupled inverter physically can't
        // produce more than 3 kW AC, so `max_ac_watts` must stay at 3000
        // (representing the inverter's hardware cap). But the UK EREC G98
        // grid-port export limit is a regulatory cap on what can flow
        // *out* to the grid — that's 16 A × 230 V = 3680 W regardless of
        // how big the inverter is. The two are distinct concepts and must
        // not be conflated: `max_ac_watts` is the inverter's *capability*,
        // `export_limit_w` is the DNO-facing *export limit*. A user with a
        // 3 kW AC-coupled inverter in the UK still gets a 3680 W export
        // limit set as the default — they're free to lower it for their
        // own DNO arrangement, but they shouldn't see "3000 W" as the
        // *grid* limit just because that's how big the inverter is.
        for inv in &["ACCoupled", "ACCoupled2"] {
            assert_eq!(
                max_ac_watts_for(inv),
                3000.0,
                "{inv} must keep its 3 kW physical AC output"
            );
            assert_eq!(
                default_export_limit_w_for(inv),
                3680.0,
                "{inv} grid-port export limit must default to UK G98 3680 W"
            );
            assert!(
                default_export_limit_w_for(inv) > max_ac_watts_for(inv),
                "{inv}: export limit ({}) must exceed physical AC output ({}) so a 3 kW inverter \
                 isn't artificially capped below what its hardware can do.",
                default_export_limit_w_for(inv),
                max_ac_watts_for(inv),
            );
        }
    }
}
