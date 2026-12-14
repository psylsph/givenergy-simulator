//! GivEnergy Plant Simulator — headless CLI.
//!
//! `giv-sim simulate --inverter Gen3Hybrid --batteries 2 --battery-size 9.5`
//! `giv-sim run scenario.yaml`
//! `giv-sim serve plant_state.json --modbus 0.0.0.0:8899`
//!
//! Outputs: JSON report, JUnit XML, CSV traces, JSONL recording.

#![allow(clippy::too_many_arguments, clippy::collapsible_if, clippy::ptr_arg)]

use chrono::NaiveDate;
use clap::Parser;
use sim_core::{
    BatteryEngine, Command, InverterEngine, LoadEngine, LoadProfile, PlantState, SimulationEngine,
    SolarEngine, WeatherCondition,
};
use sim_faults::FaultEngine;
use sim_models::DeviceModel;
use sim_recording::{RecordingFrame, write_csv, write_frame, write_json_report, write_junit_xml};
use sim_scenarios::{AssertionResult, ScenarioResult, parse_named_scenario};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

/// Wrapper for import/export of plant configuration.
#[derive(serde::Serialize, serde::Deserialize)]
struct PlantConfig {
    plant: sim_models::PlantState,
    schedule: Option<sim_core::Schedule>,
}

#[derive(clap::Parser)]
#[command(
    name = "giv-sim",
    version,
    about = "GivEnergy Plant Simulator",
    long_about = "GivEnergy Plant Simulator — simulates a GivEnergy solar battery system.\
\n\
Run a headless simulation with the 'simulate' subcommand (starts Modbus server automatically).\
\nRun a scenario YAML with 'run'. Load a saved plant config with 'serve'.\
\n\
\nINVERTER TYPES (use with --inverter):\
\n  Gen1Hybrid          DTC 0x2001  5kW AC, 2.5kW battery\
\n  Gen2Hybrid          DTC 0x2001  5kW AC, 3.6kW battery\
\n  Gen3Hybrid          DTC 0x2001  5kW AC, 3.6kW battery (default)\
\n  Polar5kW            DTC 0x2101  5kW AC, 3.6kW battery\
\n  Polar4600           DTC 0x2102  4.6kW AC, 3.6kW battery\
\n  Polar3600           DTC 0x2103  3.6kW AC, 3.6kW battery\
\n  Polar6kW            DTC 0x2104  6kW AC, 3.6kW battery\
\n  Polar7kW            DTC 0x2105  7kW AC, 3.6kW battery\
\n  Polar8kW            DTC 0x2106  8kW AC, 8kW battery\
\n  Gen3Plus5kW         DTC 0x2201  5kW AC, 2.6kW battery\
\n  Gen3Plus4600        DTC 0x2202  4.6kW AC, 2.6kW battery\
\n  Gen3Plus3600        DTC 0x2203  3.6kW AC, 2.6kW battery\
\n  Gen3Plus6kW         DTC 0x2204  6kW AC, 2.6kW battery\
\n  Gen3Plus7kW         DTC 0x2205  7kW AC, 2.6kW battery\
\n  Gen3Plus8kW         DTC 0x2206  8kW AC, 2.6kW battery\
\n  ACCoupled           DTC 0x3001  3kW AC, 3kW battery\
\n  ACCoupled2          DTC 0x3002  3kW AC, 3kW battery\
\n  ThreePhase          DTC 0x4001  6kW AC, 6kW battery\
\n  ThreePhase8kW       DTC 0x4002  8kW AC, 8kW battery\
\n  ThreePhase10kW      DTC 0x4003  10kW AC, 10kW battery\
\n  ThreePhase11kW      DTC 0x4004  11kW AC, 11kW battery\
\n  CommercialAllInOne30kW DTC 0x4101 30kW AC, 30kW battery\
\n  ACCoupledThreePhase6kW DTC 0x6001 6kW AC, 6kW battery\
\n  AllInOne6           DTC 0x8001  6kW AC, 6kW battery\
\n  AllInOne            DTC 0x8002  3.6kW AC, 3.6kW battery\
\n  AllInOne5           DTC 0x8003  5kW AC, 5kW battery\
\n  Gen3HvHybrid6kW     DTC 0x8101  6kW AC, 6kW battery (HV)\
\n  Gen3HvHybrid8kW     DTC 0x8102  8kW AC, 8kW battery (HV)\
\n  Gen3HvHybrid10kW    DTC 0x8103  10kW AC, 10kW battery (HV)\
\n  AIOHybrid6kW        DTC 0x8201  6kW AC, 6kW battery\
\n  AIOHybrid8kW        DTC 0x8202  8kW AC, 8kW battery\
\n  AIOHybrid10kW       DTC 0x8203  10kW AC, 10kW battery\
\n  AIOHybrid12kW       DTC 0x8204  12kW AC, 12kW battery\
\n\
\nBATTERY SIZES (kWh, use with --battery-size):\
\n  2.6, 3.4, 5.2, 6.8, 7.0, 8.2, 9.5, 10.2, 12.8, 13.6, 16.0, 17.0, 19.0, 20.4\
\n\
\nBATTERY COUNT: 1–6 modules (use with --batteries)\
\n\
\nBATTERY SOH: 50–100 % (use with --battery-soh; default 100 = new pack)\
\n\
\nLOAD PROFILES (use with --load-profile):\
\n  minimal    ~200W baseload\
\n  family     Typical family usage pattern (default)\
\n  ev         Family + EV charger pattern\
\n  heatpump   Family + heat pump pattern\
\n  <path>     Custom YAML file with {hour, watts} entries\
\n\
\nWEATHER (use with --weather):\
\n  clear           Full sun\
\n  partly-cloudy   Some cloud cover\
\n  overcast        Heavy cloud cover\
\n  storm           Very low solar generation\
\n\
\nEXAMPLES:\
\n  giv-sim simulate --inverter Gen3Hybrid --batteries 2 --battery-size 9.5\
\n  giv-sim simulate --inverter ThreePhase --batteries 3 --battery-size 13.6 \
\n                   --soc 80 --solar-peak 8000 --load-level 1500\
\n  giv-sim simulate --inverter AllInOne --modbus 0.0.0.0:8899\
\n  giv-sim simulate --inverter ACCoupled --batteries 2 --battery-size 8.2 --battery-soh 85\
\n  giv-sim simulate --inverter Gen3Hybrid --inverter-temperature 70\
\n  # --inverter-temperature pins the inverter temp (°C); omit for thermal model\
\n  giv-sim run scenario.yaml --modbus 0.0.0.0:8899 --output results/\
\n  giv-sim serve plant_state.json --modbus 0.0.0.0:8899\
\n  giv-sim replay recording.jsonl"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(clap::Subcommand)]
enum Commands {
    /// Start a headless simulation with auto-configured plant.
    ///
    /// Creates a plant from CLI parameters and starts ticking immediately.
    /// The Modbus TCP server starts automatically on 0.0.0.0:8899 (override with --modbus).
    /// Press Ctrl+C to stop and save the recording.
    Simulate {
        /// Inverter type name (see list above).
        ///
        /// Determines AC power limit, battery power limit, DTC code, and firmware versions.
        #[arg(long, default_value = "Gen3Hybrid")]
        inverter: String,

        /// Number of battery modules (1–6).
        ///
        /// Each module gets the capacity specified by --battery-size.
        /// Total capacity = modules × battery-size.
        #[arg(long, default_value = "1")]
        batteries: usize,

        /// Battery module capacity in kWh.
        ///
        /// Supported sizes: 2.6, 3.4, 5.2, 6.8, 7.0, 8.2, 9.5, 10.2,
        /// 12.8, 13.6, 16.0, 17.0, 19.0, 20.4
        /// Default: 9.5 kWh (GIV-BAT-9.5)
        #[arg(long, default_value = "9.5")]
        battery_size: f64,

        /// Battery state of charge as a percentage (0–100).
        ///
        /// Sets the initial SOC for all battery modules.
        #[arg(long, default_value = "50")]
        soc: f64,

        /// Battery state of health as a percentage (50–100).
        ///
        /// Sets the initial SoH for all battery modules. 100 = a new pack
        /// (zero throughput/cycles); lower values derive throughput and
        /// cycle count from the degradation model. Values below 50 are
        /// raised to 50 (the engine's end-of-life floor).
        #[arg(long, default_value = "100")]
        battery_soh: f64,

        /// Solar PV peak capacity in watts.
        ///
        /// Determines maximum generation under ideal conditions.
        /// The solar engine generates power based on time-of-day, latitude, and weather.
        #[arg(long, default_value = "5000")]
        solar_peak: f64,

        /// House load level in watts (sets a fixed load override).
        ///
        /// When set, the load engine uses this constant demand instead of
        /// the time-varying profile. Set to 0 to use the load profile instead.
        #[arg(long, default_value = "0")]
        load_level: f64,

        /// Load profile for time-varying demand: minimal, family, ev, heatpump, or path to YAML.
        ///
        /// Ignored if --load-level is non-zero.
        #[arg(long, default_value = "family")]
        load_profile: String,

        /// Weather condition: clear, partly-cloudy, overcast, storm.
        #[arg(long, default_value = "clear")]
        weather: String,

        /// Site latitude in degrees (positive = north).
        ///
        /// Affects solar generation curve — higher latitudes have shorter winter days.
        #[arg(long, default_value = "51.5")]
        latitude: f64,

        /// Start date (YYYY-MM-DD).
        ///
        /// Season affects solar generation (summer = longer days, winter = shorter).
        /// Omitted: the host's current date, or 2025-06-21 with `--fast`.
        #[arg(long)]
        date: Option<String>,

        /// Simulation tick interval in seconds.
        ///
        /// Each tick advances the simulation clock by this amount.
        /// Smaller values = finer resolution but more CPU.
        #[arg(long, default_value = "1")]
        tick_interval: u64,

        /// Modbus TCP server bind address.
        ///
        /// The GivEnergy proprietary Modbus protocol runs on this port.
        /// Default: 0.0.0.0:8899
        #[arg(long, default_value = "0.0.0.0:8899")]
        modbus: SocketAddr,

        /// Output directory for recording (JSONL + CSV). Created if it doesn't exist.
        #[arg(short, long)]
        output: Option<PathBuf>,

        /// PV array 2 peak capacity in watts (0 = single array).
        ///
        /// When > 0, solar generation splits 45% PV1 / 55% PV2.
        #[arg(long, default_value = "0")]
        pv2_peak: f64,

        /// Run in fast-forward (fixed-step) mode instead of real-time.
        ///
        /// By default the simulation clock is locked to the host wall clock so
        /// the served inverter time matches the computer's time exactly (no
        /// drift). Pass --fast to instead advance the clock by `tick_interval`
        /// seconds as fast as the loop allows — useful for burning through a
        /// full day quickly when you don't need wall-clock alignment.
        #[arg(long, default_value_t = false)]
        fast: bool,
        /// Simulate a faulty dongle (Off, EmptyData, StaleData, GarbageData,
        /// DropConnection, Intermittent).
        #[arg(long, default_value = "Off")]
        dongle_misbehaviour: String,
        /// ARM firmware version to report (HR 21), overriding the type default.
        ///
        /// Its century tells clients the 0x20xx hybrids apart, and it gates
        /// firmware behaviour: eg. `--inverter Gen1Hybrid --arm-firmware 451`
        /// is the original Gen 1 line, which ignores the battery reserve and
        /// stops discharging only at the cutoff (HEM #540).
        #[arg(long)]
        arm_firmware: Option<u16>,
        /// Pin the inverter temperature (°C), bypassing the thermal model.
        ///
        /// Useful for holding a fixed temperature to exercise derating /
        /// over-temperature behaviour (e.g. 70 to approach the over-temp
        /// threshold). Omit to let the thermal model vary it with load.
        #[arg(long)]
        inverter_temperature: Option<f64>,
        /// Enable the GivEVC wallbox and serve it on the EVC Modbus port
        /// (--evc-port, default 5020). The wallbox stays Idle until you also
        /// plug the cable (--evc-cable) and start a charge (--evc-start).
        #[arg(long, default_value_t = false)]
        evc_enabled: bool,
        /// Plug the EV charging cable (connection_status = Connected).
        #[arg(long, default_value_t = false)]
        evc_cable: bool,
        /// Start charging (charge_control = Start). Requires --evc-enabled
        /// and --evc-cable to actually draw power.
        #[arg(long, default_value_t = false)]
        evc_start: bool,
        /// EV charge current limit in amps (clamped 6–32). Default 32 A.
        #[arg(long, default_value_t = 32.0)]
        evc_charge_current: f64,
        /// Seed the charge session energy / HR 72 in kWh (clamped 0–6553.5).
        /// Projected on the wire as kWh×10 (deci-kWh). Default 0.
        #[arg(long, default_value_t = 0.0)]
        evc_session_energy: f64,
        /// EVC Modbus TCP port (standard Modbus, no envelope). Default 5020.
        #[arg(long, default_value_t = 5020)]
        evc_port: u16,
    },
    /// Run a scenario YAML file.
    Run {
        /// Path to the scenario file.
        #[arg(value_name = "SCENARIO")]
        scenario: PathBuf,
        /// Tick interval in seconds.
        #[arg(long, default_value = "1")]
        tick_interval: u64,
        /// Start date (YYYY-MM-DD).
        #[arg(long, default_value = "2025-06-01")]
        date: String,
        /// Solar peak capacity in watts.
        #[arg(long, default_value = "5000")]
        peak_watts: f64,
        /// Site latitude (degrees, positive = north).
        #[arg(long, default_value = "51.5")]
        latitude: f64,
        /// Load profile: minimal, family, ev, heatpump.
        #[arg(long, default_value = "family")]
        profile: String,
        /// Weather: clear, partly-cloudy, overcast, storm.
        #[arg(long, default_value = "clear")]
        weather: String,
        /// Output directory for reports and traces.
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Number of battery modules (1–6).
        #[arg(long, default_value = "1")]
        battery_count: usize,
        /// Also launch a Modbus TCP server on this address.
        #[arg(long)]
        modbus: Option<SocketAddr>,
        /// Simulate a faulty dongle (Off, EmptyData, StaleData, GarbageData,
        /// DropConnection, Intermittent).
        #[arg(long, default_value = "Off")]
        dongle_misbehaviour: String,
    },
    /// Replay a recording or diff two recordings.
    Replay {
        /// Path to recording file (JSON Lines format).
        recording: PathBuf,
        /// Optional second recording for diff.
        #[arg(long)]
        diff: Option<PathBuf>,
        /// Output format: summary, csv, json.
        #[arg(long, default_value = "summary")]
        format: String,
    },
    /// Load a plant config JSON and run headless with Modbus server.
    Serve {
        /// Path to plant config JSON file (exported from GUI).
        #[arg(value_name = "CONFIG")]
        config: PathBuf,
        /// Tick interval in seconds.
        #[arg(long, default_value = "1")]
        tick_interval: u64,
        /// Modbus TCP server address.
        #[arg(long, default_value = "0.0.0.0:8899")]
        modbus: SocketAddr,
        /// Output directory for recording frames.
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Simulate a faulty dongle (Off, EmptyData, StaleData, GarbageData,
        /// DropConnection, Intermittent).
        #[arg(long, default_value = "Off")]
        dongle_misbehaviour: String,
    },
}

// ---------------------------------------------------------------------------
// Inverter configuration helpers
// ---------------------------------------------------------------------------

/// Battery sizes supported by GivEnergy (kWh).
const BATTERY_SIZES: [f64; 14] = [
    2.6, 3.4, 5.2, 6.8, 7.0, 8.2, 9.5, 10.2, 12.8, 13.6, 16.0, 17.0, 19.0, 20.4,
];

/// Find the nearest supported battery size to the requested value.
fn nearest_battery_size(requested: f64) -> f64 {
    *BATTERY_SIZES
        .iter()
        .min_by(|a, b| {
            ((*a - requested).abs())
                .partial_cmp(&((*b - requested).abs()))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .unwrap_or(&9.5)
}

// The max-battery and max-AC tables now live in `sim_models` so the
// simulator, Tauri, and CLI entry points all share one source of truth
// (see `sim_models::max_batt_w_for_inverter` / `sim_models::max_ac_watts_for`).
// Local thin wrappers here preserve the call-site shape without re-implementing
// the tables.

/// Build the battery modules for `simulate`: `count` (clamped 1-6) modules
/// of the nearest supported size, at `soc_percent` (clamped 0-100) and
/// `soh_percent` (via `BatteryState::apply_soh`, floored at 50%), with
/// power limits capped at each module's share of the inverter's battery
/// rating. Each module gets a serial unique to this plant.
fn build_simulate_batteries(
    inv_type: &str,
    count: usize,
    battery_size: f64,
    soc_percent: f64,
    soh_percent: f64,
) -> Vec<sim_models::BatteryState> {
    let count = count.clamp(1, 6);
    let size = nearest_battery_size(battery_size);
    let per_module_max_kw = sim_models::max_batt_w_for_inverter(inv_type) / 1000.0 / count as f64;
    let mut batteries: Vec<_> = (0..count)
        .map(|_| {
            let mut b = sim_models::BatteryState {
                soc_percent: soc_percent.clamp(0.0, 100.0),
                nominal_capacity_kwh: size,
                ..sim_models::BatteryState::default()
            };
            b.apply_soh(soh_percent / 100.0, per_module_max_kw);
            b
        })
        .collect();
    // Each run is a new plant with its own battery serials (HEM #476).
    sim_models::assign_battery_serials(&mut batteries, &sim_models::new_plant_tag());
    batteries
}

/// Apply inverter-type configuration to a PlantState.
fn configure_inverter(state: &mut PlantState, inv_type: &str) {
    state.config.inverter_type = inv_type.to_string();
    state.config.max_ac_watts = sim_models::max_ac_watts_for(inv_type);
    // Seed the export limit at the standard UK EREC G98 default for this
    // family (3680 W single-phase, 6500 W three-phase wire ceiling, 0 W EMS).
    // See `sim_models::default_export_limit_w_for` for the source.
    state.inverter.export_limit_w = sim_models::default_export_limit_w_for(inv_type);
    state.inverter.dsp_firmware_version = sim_models::dsp_firmware_for_inverter(inv_type);
}

/// Override the ARM firmware (HR 21) when `--arm-firmware` is given; without
/// it the plant keeps 0, which reports the type default.
fn apply_arm_firmware(state: &mut PlantState, arm_firmware: Option<u16>) {
    if let Some(version) = arm_firmware {
        state.inverter.arm_firmware_version = version;
    }
}

fn parse_weather(s: &str) -> WeatherCondition {
    match s.to_lowercase().as_str() {
        "partly-cloudy" | "partly_cloudy" | "partlycloudy" => WeatherCondition::PartlyCloudy,
        "overcast" => WeatherCondition::Overcast,
        "storm" => WeatherCondition::Storm,
        _ => WeatherCondition::Clear,
    }
}

fn parse_profile(s: &str) -> LoadProfile {
    match s.to_lowercase().as_str() {
        "minimal" => LoadProfile::Minimal,
        "ev" => LoadProfile::EV,
        "heatpump" | "heat-pump" | "heat_pump" => LoadProfile::HeatPump,
        other => {
            // Try loading as a custom profile file
            let path = std::path::Path::new(other);
            if path.exists() {
                match load_custom_profile(path) {
                    Ok(profile) => profile,
                    Err(e) => {
                        tracing::warn!("Failed to load custom profile '{other}': {e}");
                        LoadProfile::Family
                    }
                }
            } else {
                LoadProfile::Family
            }
        }
    }
}

/// Load a custom load profile from a YAML file.
/// Format: list of `{hour: 0.0, watts: 200}` entries.
fn load_custom_profile(path: &std::path::Path) -> Result<LoadProfile, Box<dyn std::error::Error>> {
    let yaml = std::fs::read_to_string(path)?;
    let entries: Vec<LoadProfileEntry> = serde_yaml::from_str(&yaml)?;
    let mut points: Vec<(f64, f64)> = entries.into_iter().map(|e| (e.hour, e.watts)).collect();
    points.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    Ok(LoadProfile::Custom(points))
}

#[derive(serde::Deserialize)]
struct LoadProfileEntry {
    hour: f64,
    watts: f64,
}

fn parse_mode_cmd(s: &str) -> Option<sim_models::InverterMode> {
    use sim_models::InverterMode::*;
    match s {
        "Normal" => Some(Normal),
        "Eco" => Some(Eco),
        "ForceCharge" => Some(ForceCharge),
        "ForceDischarge" => Some(ForceDischarge),
        "ExportLimit" => Some(ExportLimit),
        _ => None,
    }
}

fn _parse_weather_cmd(s: &str) -> Option<WeatherCondition> {
    let w = sim_core::parse_weather_from_str(s);
    // Return None only if it looks like garbage; our parser defaults to Clear
    // so check if the input matches a known variant
    match s.to_lowercase().as_str() {
        "clear" | "partlycloudy" | "partly-cloudy" | "partly_cloudy" | "overcast" | "storm" => {
            Some(w)
        }
        _ => None,
    }
}

/// Translate a Modbus register write into a simulation Command.
fn modbus_command_to_sim(cmd: &sim_modbus::ModbusCommand) -> Option<Command> {
    match cmd.address {
        20 => Some(Command::SetEnableChargeTarget(cmd.value != 0)),
        27 => {
            let mode = match cmd.value {
                1 => sim_models::InverterMode::Eco,
                _ => sim_models::InverterMode::Normal,
            };
            Some(Command::SetInverterMode(mode))
        }
        29 => {
            if cmd.value == 0 {
                Some(Command::CancelCalibration)
            } else {
                Some(Command::StartCalibration { module: None })
            }
        }
        50 => Some(Command::SetActivePowerRate(cmd.value as f64)),
        110 | 1109 => Some(Command::SetMinSoc(cmd.value as f64)),
        // HR 114: the Battery Cutoff (`battery_discharge_min_power_reserve`),
        // the SOC the inverter stops discharging at (HEM #540).
        114 => Some(Command::SetBatteryDischargeMinPowerReserve(
            cmd.value as f64,
        )),
        // Single-phase DC HR111/112 use a 0-50 raw scale, while the
        // simulator stores normalized 0-100 limits.
        111 => Some(Command::SetBatteryChargeLimit(
            sim_models::dc_battery_limit_raw_to_percent(cmd.value),
        )),
        166 => Some(Command::SetEnableRtc(cmd.value != 0)),
        112 => Some(Command::SetBatteryDischargeLimit(
            sim_models::dc_battery_limit_raw_to_percent(cmd.value),
        )),
        // AC-coupled and three-phase battery limits are direct percentages.
        313 | 1110 => Some(Command::SetBatteryChargeLimit(cmd.value as f64)),
        314 | 1108 => Some(Command::SetBatteryDischargeLimit(cmd.value as f64)),
        163 => {
            if cmd.value == 100 {
                Some(Command::InverterReboot)
            } else {
                None
            }
        }
        199 => Some(Command::SetEnableInverterParallelMode(cmd.value != 0)),
        311 => Some(Command::SetExportPriority(cmd.value)),
        317 => Some(Command::SetEnableEps(cmd.value != 0)),
        2040 => Some(Command::SetEmsEnable(cmd.value != 0)),
        // HR 318/319/320 (battery pause mode + single pause slot) are merged
        // into PlantState together by the write-loop reconciliation so a lone
        // HR 318 write doesn't clobber the start/end window. See
        // `enqueue_pause_slot_update`.
        318..=320 => None,
        // HR 1122: Three-phase force discharge enable
        1122 => Some(Command::SetInverterMode(if cmd.value != 0 {
            sim_models::InverterMode::ForceDischarge
        } else {
            sim_models::InverterMode::Eco
        })),
        // HR 1123: Three-phase force charge enable
        1123 => Some(Command::SetInverterMode(if cmd.value != 0 {
            sim_models::InverterMode::ForceCharge
        } else {
            sim_models::InverterMode::Eco
        })),
        // HR 35-40: system time (year, month, day, hour, minute, second)
        // Handled separately via time register accumulation in the tick loop
        35..=40 => None,
        100 => {
            // inverter_mode: 0=Normal, 1=Eco, 2=ForceCharge, 3=ForceDischarge, 4=ExportLimit
            let mode = match cmd.value {
                0 => Some(sim_models::InverterMode::Normal),
                1 => Some(sim_models::InverterMode::Eco),
                2 => Some(sim_models::InverterMode::ForceCharge),
                3 => Some(sim_models::InverterMode::ForceDischarge),
                4 => Some(sim_models::InverterMode::ExportLimit),
                _ => None,
            }?;
            Some(Command::SetInverterMode(mode))
        }
        102 => {
            // inverter_export_limit_w
            Some(Command::SetExportLimit(cmd.value as f64))
        }
        1102 => {
            // tph_hr_export_power_limit — three-phase `export_power_limit`,
            // raw watts (C.uint16, no scaling).
            Some(Command::SetExportLimit(cmd.value as f64))
        }
        1103 => {
            // tph_hr_enable_export_limit — switches the limit on or off,
            // keeping the configured watts.
            Some(Command::SetExportLimitEnabled(cmd.value != 0))
        }
        // HR 1063 is `export_power_rate` (a percentage), not the export
        // limit: the register store keeps it and no command applies.
        2071 => {
            // ems_export_power_limit — EMS / EmsCommercial / Gateway. Raw
            // watts (C.uint16, no scaling).
            Some(Command::SetExportLimit(cmd.value as f64))
        }
        210 => {
            // battery_min_soc
            Some(Command::SetMinSoc(cmd.value as f64))
        }
        211 => {
            // battery_max_soc
            Some(Command::SetMaxSoc(cmd.value as f64))
        }
        602 => {
            // config_weather: 0=Clear, 1=PartlyCloudy, 2=Overcast, 3=Storm
            let w = match cmd.value {
                0 => Some(WeatherCondition::Clear),
                1 => Some(WeatherCondition::PartlyCloudy),
                2 => Some(WeatherCondition::Overcast),
                3 => Some(WeatherCondition::Storm),
                _ => None,
            }?;
            Some(Command::SetWeather(w))
        }
        _ => None,
    }
}

/// Parse a dongle misbehaviour mode string into an Arc<Mutex<DongleMisbehaviourMode>>.
fn parse_dongle_mode(
    s: &str,
) -> std::sync::Arc<std::sync::Mutex<sim_models::DongleMisbehaviourMode>> {
    use sim_models::DongleMisbehaviourMode;
    let mode = match s {
        "EmptyData" => DongleMisbehaviourMode::EmptyData,
        "StaleData" => DongleMisbehaviourMode::StaleData,
        "GarbageData" => DongleMisbehaviourMode::GarbageData,
        "DropConnection" => DongleMisbehaviourMode::DropConnection,
        "Intermittent" => DongleMisbehaviourMode::Intermittent,
        _ => DongleMisbehaviourMode::Off,
    };
    std::sync::Arc::new(std::sync::Mutex::new(mode))
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "giv_sim=info,sim_api=info".into()),
        )
        .init();

    let cli = Cli::parse();

    match cli.command {
        Commands::Simulate {
            inverter,
            batteries,
            battery_size,
            soc,
            battery_soh,
            solar_peak,
            load_level,
            load_profile,
            weather,
            latitude,
            date,
            tick_interval,
            modbus,
            output,
            pv2_peak,
            fast,
            dongle_misbehaviour,
            arm_firmware,
            inverter_temperature,
            evc_enabled,
            evc_cable,
            evc_start,
            evc_charge_current,
            evc_session_energy,
            evc_port,
        } => {
            simulate(
                &inverter,
                batteries,
                battery_size,
                soc,
                battery_soh,
                solar_peak,
                load_level,
                &load_profile,
                &weather,
                latitude,
                date.as_deref(),
                tick_interval,
                modbus,
                output.as_deref(),
                pv2_peak,
                fast,
                &dongle_misbehaviour,
                arm_firmware,
                inverter_temperature,
                evc_enabled,
                evc_cable,
                evc_start,
                evc_charge_current,
                evc_session_energy,
                evc_port,
            )
            .await
        }
        Commands::Run {
            scenario,
            tick_interval,
            date,
            peak_watts,
            latitude,
            profile,
            weather,
            output,
            modbus,
            battery_count,
            dongle_misbehaviour,
        } => {
            run_scenario(
                &scenario,
                tick_interval,
                &date,
                peak_watts,
                latitude,
                &profile,
                &weather,
                output.as_deref(),
                modbus,
                battery_count,
                &dongle_misbehaviour,
            )
            .await
        }
        Commands::Replay {
            recording,
            diff,
            format,
        } => replay_recording(&recording, diff.as_ref(), &format).await,
        Commands::Serve {
            config,
            tick_interval,
            modbus,
            output,
            dongle_misbehaviour,
        } => {
            serve_config(
                &config,
                tick_interval,
                modbus,
                output.as_deref(),
                &dongle_misbehaviour,
            )
            .await
        }
    }
}

/// Season used by `simulate --fast` when `--date` is not given.
const DEFAULT_SIMULATE_DATE: (i32, u32, u32) = (2025, 6, 21);

/// Where the `simulate` plant starts, and how its clock is driven.
///
/// `--fast` day-burns from midnight of `--date` (default 2025-06-21) with a
/// fixed-step clock. Otherwise the clock is anchored to the host wall clock,
/// and the plant is built at the instant the anchor will project — the host's
/// time-of-day on `--date` when given, else the host's date and time. The
/// day-total seed, the tracker's seed date and the first anchored tick then
/// all agree; seeding at midnight of another date made the first tick jump the
/// calendar day and the midnight rollover zero every `today_*` register.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SimulateClock {
    start_ts: chrono::NaiveDateTime,
    mode: ClockMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ClockMode {
    /// Fixed step per tick (`--fast`).
    Fixed,
    /// Locked to the host wall clock; the date, when given, is the calendar
    /// day to project the real time-of-day onto.
    Anchored(Option<NaiveDate>),
}

impl SimulateClock {
    fn plan(date: Option<NaiveDate>, fast: bool, wall_now: chrono::NaiveDateTime) -> Self {
        use chrono::Timelike;
        if fast {
            let (y, m, d) = DEFAULT_SIMULATE_DATE;
            let day = date.unwrap_or_else(|| NaiveDate::from_ymd_opt(y, m, d).unwrap());
            return Self {
                start_ts: day.and_hms_opt(0, 0, 0).unwrap(),
                mode: ClockMode::Fixed,
            };
        }
        // Same truncation as the engine's anchored `target_now`.
        let start_ts = match date {
            Some(d) => d
                .and_hms_opt(wall_now.hour(), wall_now.minute(), wall_now.second())
                .unwrap_or(wall_now),
            None => wall_now,
        };
        Self {
            start_ts,
            mode: ClockMode::Anchored(date),
        }
    }

    /// Applies the clock mode to a freshly built engine.
    fn apply(&self, engine: &mut SimulationEngine) {
        if let ClockMode::Anchored(pin) = self.mode {
            engine.anchor_to_wall_clock(pin);
        }
    }
}

/// The host wall clock, nudged clear of midnight. `simulate` reads the clock
/// once to build the plant and the engine reads it again on its first tick;
/// straddling midnight would put them on different dates and zero the seed.
async fn wall_now_clear_of_midnight() -> chrono::NaiveDateTime {
    use chrono::Timelike;
    let now = chrono::Local::now().naive_local();
    if now.time().num_seconds_from_midnight() >= 86_400 - 3 {
        tokio::time::sleep(std::time::Duration::from_secs(4)).await;
        return chrono::Local::now().naive_local();
    }
    now
}

/// Start a headless simulation from CLI parameters.
///
/// Creates a plant with the given configuration and starts ticking.
/// The Modbus TCP server starts automatically. Runs until Ctrl+C.
#[allow(clippy::too_many_arguments)]
async fn simulate(
    inv_type: &str,
    battery_count: usize,
    battery_size: f64,
    soc: f64,
    battery_soh: f64,
    solar_peak: f64,
    load_level: f64,
    load_profile: &str,
    weather: &str,
    latitude: f64,
    date: Option<&str>,
    tick_interval: u64,
    modbus_addr: SocketAddr,
    output_dir: Option<&std::path::Path>,
    pv2_peak: f64,
    fast: bool,
    dongle_misbehaviour: &str,
    arm_firmware: Option<u16>,
    inverter_temperature: Option<f64>,
    evc_enabled: bool,
    evc_cable: bool,
    evc_start: bool,
    evc_charge_current: f64,
    evc_session_energy: f64,
    evc_port: u16,
) -> Result<(), Box<dyn std::error::Error>> {
    let battery_count = battery_count.clamp(1, 6);
    let actual_battery_size = nearest_battery_size(battery_size);

    if (actual_battery_size - battery_size).abs() > 0.01 {
        tracing::info!(
            "Battery size {battery_size} kWh rounded to nearest supported size: {actual_battery_size} kWh"
        );
    }

    let pinned_date = date
        .map(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d"))
        .transpose()?;
    let clock = SimulateClock::plan(pinned_date, fast, wall_now_clear_of_midnight().await);
    let start_ts = clock.start_ts;

    // Build battery modules (SoH, capacity, history and power limits all
    // come from the shared `BatteryState::apply_soh`, same as the GUI).
    let mut state = PlantState::with_battery_count(start_ts, battery_count);
    state.batteries =
        build_simulate_batteries(inv_type, battery_count, battery_size, soc, battery_soh);
    state.sync_battery_from_vec();

    // Configure inverter
    configure_inverter(&mut state, inv_type);
    apply_arm_firmware(&mut state, arm_firmware);
    state.config.solar_peak_watts = solar_peak;
    state.config.latitude = latitude;
    state.config.tick_interval_secs = tick_interval;
    state.config.pv2_peak_watts = pv2_peak;
    state.weather = format!("{:?}", parse_weather(weather));

    // Apply load override if specified
    if load_level > 0.0 {
        state.load_override = Some(load_level);
    }

    // Pin inverter temperature if requested (bypasses the thermal model).
    if let Some(t) = inverter_temperature {
        state.inverter.temperature_override = Some(t);
        state.inverter.temperature_celsius = t.clamp(-10.0, 80.0);
    }

    // Configure the GivEVC wallbox from CLI flags. The EVC Modbus server
    // (started below) shares this state; EvcEngine advances the state
    // machine and accumulates session energy each tick.
    state.evc.enabled = evc_enabled;
    if evc_cable {
        state.evc.connection_status = 1; // Connected
    }
    if evc_start {
        state.evc.charge_control = 1; // Start
        // Jump straight into Charging so the session is immediately active.
        // This also skips the Idle→Connected→Starting transitions, whose
        // Starting→Charging step calls start_charging() and would reset a
        // seeded --evc-session-energy back to 0.
        state.evc.charging_state = 4; // Charging
    }
    state.evc.charge_current_limit = (evc_charge_current.clamp(6.0, 32.0) * 10.0) as u16;
    state.evc.session_energy_kwh = evc_session_energy.clamp(0.0, 6553.5);

    let load_profile = parse_profile(load_profile);

    // Seed daily energy totals from 00:00 → `now` so daily registers read
    // realistic values immediately rather than climbing from zero. Stamps
    // `last_reset_date = now.date()` on the EnergyTracker so the engine doesn't
    // clobber the seed on its first tick.
    let seed_params = sim_core::EnergySeedParams {
        peak_w: solar_peak,
        pv2_peak_w: pv2_peak,
        latitude,
        weather_str: &state.weather,
        batteries: &state.batteries,
        max_ac_watts: state.config.max_ac_watts,
        inverter_type: &state.config.inverter_type,
        battery_charge_limit_percent: state.battery_charge_limit_percent,
        battery_discharge_limit_percent: state.battery_discharge_limit_percent,
    };
    state.energy_totals = sim_core::seed_energy_totals_for_time_of_day(
        state.timestamp,
        load_profile.clone(),
        &seed_params,
    );
    let seed_date = state.timestamp.date();

    let initial_schedule = sim_models::Schedule::default();
    let devices: Vec<Box<dyn DeviceModel>> = vec![
        Box::new(sim_core::ScheduleEngine::new(initial_schedule.clone())),
        Box::new(SolarEngine::new(solar_peak, latitude)),
        Box::new(LoadEngine::new(load_profile)),
        // EvcEngine runs AFTER LoadEngine and BEFORE InverterEngine so the
        // inverter sees the combined household + EV demand and routes spare
        // solar/battery output to the EV first.
        Box::new(sim_core::EvcEngine::new()),
        Box::new(InverterEngine::new()),
        Box::new(FaultEngine::new()),
        Box::new(BatteryEngine::new()),
        Box::new(sim_core::EnergyTracker::new().with_last_reset_date(seed_date)),
    ];
    let mut engine = SimulationEngine::new(state, devices, tick_interval);
    // By default lock the sim clock to the host wall clock so the served
    // inverter time matches the computer's time (no drift). --fast keeps the
    // original fixed-step behaviour for quick day-burns.
    clock.apply(&mut engine);
    let mut schedule_opt: Option<sim_models::Schedule> = Some(initial_schedule);

    let reg_cat = sim_registers::default_register_catalogue();
    let mut reg_store = sim_registers::RegisterStore::new(reg_cat);

    if let Some(dir) = output_dir {
        std::fs::create_dir_all(dir)?;
    }

    let mut recording: Vec<RecordingFrame> = Vec::new();

    let total_capacity = actual_battery_size * battery_count as f64;
    let max_ac_w = sim_models::max_ac_watts_for(inv_type);
    let max_batt_w = sim_models::max_batt_w_for_inverter(inv_type);
    tracing::info!("Starting GivEnergy Plant Simulator");
    tracing::info!("  Inverter:       {inv_type} ({max_ac_w:.0}W AC, {max_batt_w:.0}W battery)");
    tracing::info!(
        "  Batteries:      {battery_count} × {actual_battery_size} kWh = {total_capacity:.1} kWh total"
    );
    tracing::info!("  Initial SOC:    {:.0}%", engine.state.battery.soc_percent);
    tracing::info!("  Battery SoH:    {:.0}%", engine.state.battery.soh * 100.0);
    let pv2_info = if pv2_peak > 0.0 {
        format!(" + PV2 {pv2_peak:.0}W")
    } else {
        String::new()
    };
    tracing::info!("  Solar PV:       {solar_peak:.0}W peak{pv2_info}");
    if load_level > 0.0 {
        tracing::info!("  House load:     {load_level:.0}W (fixed override)");
    } else {
        tracing::info!("  House load:     profile-based");
    }
    tracing::info!("  Weather:        {:?}", parse_weather(weather));
    tracing::info!("  Latitude:       {latitude}°");
    tracing::info!("  Start date:     {}", start_ts.date());
    tracing::info!("  Tick interval:  {tick_interval}s");
    if let Some(version) = arm_firmware {
        tracing::info!("  ARM firmware:   {version} (override)");
    }
    if let Some(t) = inverter_temperature {
        tracing::info!("  Inv temp:       {t:.0}°C (pinned, thermal model off)");
    }
    if evc_enabled {
        tracing::info!(
            "  EVC:            enabled, {:.0}A, cable {}, charge {}",
            evc_charge_current.clamp(6.0, 32.0),
            if evc_cable { "plugged" } else { "unplugged" },
            if evc_start { "Start" } else { "Ready" }
        );
        if evc_session_energy > 0.0 {
            tracing::info!("  EVC session:    {evc_session_energy:.1} kWh seeded (HR 72)");
        }
    } else {
        tracing::info!("  EVC:            disabled (server still listens on {evc_port})");
    }
    tracing::info!("  Modbus server:  {modbus_addr}");

    // Initial register projection
    reg_store.project_from_state(&engine.state);

    // Start Modbus TCP server
    let store = Arc::new(tokio::sync::Mutex::new(reg_store.clone()));
    let server_store = store.clone();
    let battery_shared = Arc::new(tokio::sync::Mutex::new(Vec::new()));
    let batt_server = battery_shared.clone();
    let (cmd_tx, mut cmd_rx) = tokio::sync::mpsc::unbounded_channel();
    let dongle_mode = parse_dongle_mode(dongle_misbehaviour);
    let dongle_server = dongle_mode.clone();
    tokio::spawn(async move {
        if let Err(e) = sim_modbus::run_modbus_server(
            modbus_addr,
            server_store,
            cmd_tx,
            batt_server,
            dongle_server,
        )
        .await
        {
            tracing::error!("Modbus server error: {e}");
        }
    });
    tracing::info!("Modbus TCP server running on {modbus_addr}");

    // Start the GivEVC wallbox standard Modbus TCP server. It shares the
    // engine's EVC state so Modbus reads see live session/power values and
    // Modbus writes (HR 91/93/95) feed back into the engine each tick (see
    // the EVC sync in the tick loop below).
    let evc_state = Arc::new(tokio::sync::Mutex::new(engine.state.evc.clone()));
    let evc_server_state = evc_state.clone();
    tokio::spawn(async move {
        if let Err(e) = sim_modbus::run_evc_modbus_server(evc_server_state, evc_port).await {
            tracing::error!("EVC Modbus server error: {e}");
        }
    });
    tracing::info!("EVC Modbus server running on 0.0.0.0:{evc_port}");
    tracing::info!("Simulation running... Press Ctrl+C to stop.");

    let mut tick_count: u64 = 0;
    let start = std::time::Instant::now();

    loop {
        // Drain Modbus write commands
        let mut sched_updates: std::collections::HashMap<u16, u16> =
            std::collections::HashMap::new();
        while let Ok(cmd) = cmd_rx.try_recv() {
            if is_schedule_register(cmd.address) || matches!(cmd.address, 318..=320) {
                sched_updates.insert(cmd.address, cmd.value);
            } else if let Some(sim_cmd) = modbus_command_to_sim(&cmd) {
                engine.enqueue(sim_cmd);
            }
        }

        // Apply schedule updates
        if !sched_updates.is_empty() {
            let mut sched = schedule_opt.clone().unwrap_or_default();
            apply_schedule_updates(&mut sched, &sched_updates);
            engine.enqueue(Command::SetSchedule(Box::new(sched.clone())));
            schedule_opt = Some(sched);
            enqueue_pause_slot_update(&mut engine, &sched_updates);
        }

        // Sync EVC command inputs (Modbus writes to HR 91/93/95) into the
        // engine before the tick.
        if let Ok(evc) = evc_state.try_lock() {
            engine.state.evc.charge_control = evc.charge_control;
            engine.state.evc.charge_current_limit = evc.charge_current_limit;
            engine.state.evc.plug_and_go = evc.plug_and_go;
            engine.state.evc.enabled = evc.enabled;
            engine.state.evc.connection_status = evc.connection_status;
        }

        engine.tick();
        tick_count += 1;

        reg_store.project_from_state(&engine.state);
        if let Ok(mut ms) = store.try_lock() {
            ms.project_from_state(&engine.state);
            if let Some(ref sched) = schedule_opt {
                ms.project_schedule_for(sched, &engine.state.config.inverter_type);
            }
        }
        // Update battery snapshot for Modbus BMS reads
        if let Ok(mut bs) = battery_shared.try_lock() {
            *bs = engine.state.batteries.clone();
        }
        // Sync the full EVC state back out so Modbus reads see the engine's
        // state-machine transitions, power, and accumulated session energy.
        if let Ok(mut evc) = evc_state.try_lock() {
            *evc = engine.state.evc.clone();
        }

        recording.push(RecordingFrame {
            timestamp: engine.state.timestamp,
            plant_state: engine.state.clone(),
            register_snapshot: reg_store.snapshot(),
        });

        if tick_count.is_multiple_of(1000) {
            let elapsed = start.elapsed();
            let soc_now = engine.state.aggregate_soc();
            tracing::info!(
                "[{tick_count}] tick/s={:.0} SOC={soc_now:.1}% solar={:.0}W load={:.0}W grid={:.0}W batt={:.0}W",
                tick_count as f64 / elapsed.as_secs_f64().max(0.001),
                engine.state.solar.generation_w,
                engine.state.load.demand_w,
                engine.state.grid.power_w,
                engine.state.total_battery_power_kw() * 1000.0,
            );
        }

        tokio::select! {
            _ = tokio::signal::ctrl_c() => {
                tracing::info!("Shutdown requested. Saving output...");
                break;
            }
            // Real-time mode throttles to one tick per tick_interval seconds
            // (the clock is anchored to wall time, so the sleep only sets the
            // refresh cadence). --fast mode polls as tightly as possible.
            _ = tokio::time::sleep(if fast {
                std::time::Duration::from_millis(10)
            } else {
                std::time::Duration::from_secs(tick_interval.max(1))
            }) => {}
        }
    }

    let elapsed = start.elapsed();
    let final_soc = engine.state.aggregate_soc();
    tracing::info!(
        "Simulation ran for {:.1}s ({tick_count} ticks, avg {:.0} tick/s). Final SOC={final_soc:.1}%",
        elapsed.as_secs_f64(),
        tick_count as f64 / elapsed.as_secs_f64().max(0.001),
    );

    if let Some(dir) = output_dir {
        let jsonl_path = dir.join("simulate.jsonl");
        let mut f = std::fs::File::create(&jsonl_path)?;
        for frame in &recording {
            write_frame(&mut f, frame)?;
        }
        tracing::info!(
            "Recording: {} ({} frames)",
            jsonl_path.display(),
            recording.len()
        );

        let csv_path = dir.join("simulate.csv");
        let mut f = std::fs::File::create(&csv_path)?;
        write_csv(&mut f, &recording)?;
        tracing::info!("CSV traces: {}", csv_path.display());
    }

    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn run_scenario(
    scenario_path: &Path,
    tick_interval: u64,
    date: &str,
    peak_watts: f64,
    latitude: f64,
    profile: &str,
    weather: &str,
    output_dir: Option<&std::path::Path>,
    modbus: Option<SocketAddr>,
    battery_count: usize,
    dongle_misbehaviour: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let yaml = std::fs::read_to_string(scenario_path)?;
    let scen = parse_named_scenario(&yaml)?;

    let start_date = NaiveDate::parse_from_str(date, "%Y-%m-%d")?;
    let start_ts = start_date.and_hms_opt(0, 0, 0).unwrap();

    let mut state = PlantState::with_battery_count(start_ts, battery_count);
    state.config.solar_peak_watts = peak_watts;
    state.config.latitude = latitude;
    state.config.tick_interval_secs = tick_interval;
    state.weather = format!("{:?}", parse_weather(weather));

    let solar = SolarEngine::new(peak_watts, latitude);

    let load_profile = parse_profile(profile);

    // Order: Solar → Load → Inverter → Faults → Battery → EVC → EnergyTracker
    let initial_schedule = sim_models::Schedule::default();
    let devices: Vec<Box<dyn DeviceModel>> = vec![
        Box::new(sim_core::ScheduleEngine::new(initial_schedule.clone())),
        Box::new(solar),
        Box::new(LoadEngine::new(load_profile)),
        Box::new(sim_core::EvcEngine::new()),
        Box::new(InverterEngine::new()),
        Box::new(FaultEngine::new()),
        Box::new(BatteryEngine::new()),
        Box::new(sim_core::EnergyTracker::new()),
    ];

    let mut engine = SimulationEngine::new(state, devices, tick_interval);
    let mut schedule_opt: Option<sim_models::Schedule> = Some(initial_schedule);

    // Register store for Modbus and recording
    let reg_cat = sim_registers::default_register_catalogue();
    let mut reg_store = sim_registers::RegisterStore::new(reg_cat);

    // Create output directory if needed
    if let Some(dir) = output_dir {
        std::fs::create_dir_all(dir)?;
    }

    // Recording buffer
    let mut recording: Vec<RecordingFrame> = Vec::new();
    let mut scenario_result = ScenarioResult {
        name: scen.name.clone(),
        passed: 0,
        failed: 0,
        assertions: Vec::new(),
    };

    tracing::info!(
        "Running scenario '{}' ({} events, {} days, tick={}s, profile={}, weather={:?}, batteries={})",
        scen.name,
        scen.events.len(),
        scen.days,
        tick_interval,
        profile,
        parse_weather(weather),
        battery_count,
    );

    // Initial register projection so Modbus clients see non-zero values immediately.
    reg_store.project_from_state(&engine.state);

    // Optional: launch Modbus server in background
    let (modbus_store, mut modbus_rx) = if let Some(addr) = modbus {
        let store = std::sync::Arc::new(tokio::sync::Mutex::new(reg_store.clone()));
        let server_store = store.clone();
        let (cmd_tx, cmd_rx) = tokio::sync::mpsc::unbounded_channel();
        let dongle_mode = parse_dongle_mode(dongle_misbehaviour);
        let dongle_server = dongle_mode.clone();
        tokio::spawn(async move {
            if let Err(e) = sim_modbus::run_modbus_server(
                addr,
                server_store,
                cmd_tx,
                Arc::new(tokio::sync::Mutex::new(Vec::new())),
                dongle_server,
            )
            .await
            {
                tracing::error!("Modbus server error: {e}");
            }
        });
        tracing::info!("Modbus TCP server starting on {addr}");
        (Some(store), Some(cmd_rx))
    } else {
        (None, None)
    };

    // Run ticks, applying scenario events at matching times (repeat for each day)
    let num_days = scen.days.max(1);
    let mut time_regs: [Option<u16>; 6] = [None; 6];

    // Initial register projection so Modbus clients see non-zero values immediately.
    reg_store.project_from_state(&engine.state);

    for day in 0..num_days {
        let day_offset = chrono::TimeDelta::days(day as i64);
        let day_label = if num_days > 1 {
            format!(" (day {})", day + 1)
        } else {
            String::new()
        };

        for (time, event) in &scen.events {
            let target = start_date.and_time(*time) + day_offset;
            while engine.state.timestamp < target {
                // Drain Modbus write commands
                if let Some(ref mut rx) = modbus_rx {
                    let mut sched_updates: std::collections::HashMap<u16, u16> =
                        std::collections::HashMap::new();
                    while let Ok(cmd) = rx.try_recv() {
                        if is_schedule_register(cmd.address) || matches!(cmd.address, 318..=320) {
                            sched_updates.insert(cmd.address, cmd.value);
                        } else if let Some(sim_cmd) = modbus_command_to_sim(&cmd) {
                            engine.enqueue(sim_cmd);
                        }
                    }
                    if !sched_updates.is_empty() {
                        let mut sched = schedule_opt.clone().unwrap_or_default();
                        apply_schedule_updates(&mut sched, &sched_updates);
                        engine.enqueue(Command::SetSchedule(Box::new(sched.clone())));
                        schedule_opt = Some(sched);
                        enqueue_pause_slot_update(&mut engine, &sched_updates);
                    }
                }

                engine.tick();

                // Project state into registers and record frame
                reg_store.project_from_state(&engine.state);
                if let Some(ref modbus_store) = modbus_store {
                    if let Ok(mut ms) = modbus_store.try_lock() {
                        ms.project_from_state(&engine.state);
                    }
                }
                recording.push(RecordingFrame {
                    timestamp: engine.state.timestamp,
                    plant_state: engine.state.clone(),
                    register_snapshot: reg_store.snapshot(),
                });
            }

            // Apply event overrides
            if let Some(solar_w) = event.solar {
                engine.state.solar.generation_w = solar_w;
            }
            if let Some(load_w) = event.load {
                engine.state.load.demand_w = load_w;
            }
            if let Some(fault) = &event.fault {
                engine.enqueue(Command::InjectFault(fault.clone()));
            }
            if let Some(fault) = &event.clear_fault {
                engine.enqueue(Command::ClearFault(fault.clone()));
            }
            if let Some(mode_str) = &event.mode {
                if let Some(mode) = parse_mode_cmd(mode_str) {
                    engine.enqueue(Command::SetInverterMode(mode));
                }
            }
            if let Some(limit) = event.export_limit {
                engine.enqueue(Command::SetExportLimit(limit));
            }
            if let Some(weather_str) = &event.weather {
                if let Some(w) = _parse_weather_cmd(weather_str) {
                    engine.enqueue(Command::SetWeather(w));
                }
            }

            // Tick once to let the event take effect
            // Also drain any pending Modbus commands
            if let Some(ref mut rx) = modbus_rx {
                let mut sched_updates: std::collections::HashMap<u16, u16> =
                    std::collections::HashMap::new();
                while let Ok(cmd) = rx.try_recv() {
                    match cmd.address {
                        35 => time_regs[0] = Some(cmd.value),
                        36 => time_regs[1] = Some(cmd.value),
                        37 => time_regs[2] = Some(cmd.value),
                        38 => time_regs[3] = Some(cmd.value),
                        39 => time_regs[4] = Some(cmd.value),
                        40 => time_regs[5] = Some(cmd.value),
                        _ => {}
                    }
                    if is_schedule_register(cmd.address) || matches!(cmd.address, 318..=320) {
                        sched_updates.insert(cmd.address, cmd.value);
                    } else if let Some(sim_cmd) = modbus_command_to_sim(&cmd) {
                        engine.enqueue(sim_cmd);
                    }
                }
                if !sched_updates.is_empty() {
                    let mut sched = schedule_opt.clone().unwrap_or_default();
                    apply_schedule_updates(&mut sched, &sched_updates);
                    engine.enqueue(Command::SetSchedule(Box::new(sched.clone())));
                    schedule_opt = Some(sched);
                    enqueue_pause_slot_update(&mut engine, &sched_updates);
                }
                if time_regs.iter().all(|r| r.is_some()) {
                    let y = time_regs[0].unwrap() as i32;
                    let m = time_regs[1].unwrap() as u32;
                    let d = time_regs[2].unwrap() as u32;
                    let h = time_regs[3].unwrap() as u32;
                    let min = time_regs[4].unwrap() as u32;
                    let s = time_regs[5].unwrap() as u32;
                    if let Some(dt) = chrono::NaiveDate::from_ymd_opt(y, m, d)
                        .and_then(|date| date.and_hms_opt(h, min, s))
                    {
                        engine.enqueue(Command::SetSimulationTime(dt));
                    }
                    time_regs = [None; 6];
                }
            }
            engine.tick();
            reg_store.project_from_state(&engine.state);
            if let Some(ref modbus_store) = modbus_store {
                if let Ok(mut ms) = modbus_store.try_lock() {
                    ms.project_from_state(&engine.state);
                }
            }
            recording.push(RecordingFrame {
                timestamp: engine.state.timestamp,
                plant_state: engine.state.clone(),
                register_snapshot: reg_store.snapshot(),
            });

            // Check assertions
            if let Some(expect) = &event.expect {
                let time_str = format!("{}{day_label}", time);
                match sim_scenarios::check_assertions(expect, &engine.state) {
                    Ok(()) => {
                        tracing::info!(
                            "[{}] ✓ assertions passed (SOC={:.1}%)",
                            time_str,
                            engine.state.aggregate_soc(),
                        );
                        scenario_result.passed += 1;
                        scenario_result.assertions.push(AssertionResult {
                            time: time_str,
                            passed: true,
                            messages: vec![],
                        });
                    }
                    Err(failures) => {
                        tracing::error!("[{}] ✗ assertion failures: {:?}", time_str, failures,);
                        scenario_result.failed += 1;
                        scenario_result.assertions.push(AssertionResult {
                            time: time_str,
                            passed: false,
                            messages: failures,
                        });
                    }
                }
            }
        }
    }

    tracing::info!("Scenario complete.");
    tracing::info!(
        "Final state: SOC={:.1}%, solar={:.0}W, load={:.0}W, grid={:.0}W",
        engine.state.aggregate_soc(),
        engine.state.solar.generation_w,
        engine.state.load.demand_w,
        engine.state.grid.power_w,
    );

    // Write outputs
    if let Some(dir) = output_dir {
        let base_name = scenario_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("output");

        // JSONL recording
        let jsonl_path = dir.join(format!("{base_name}.jsonl"));
        let mut f = std::fs::File::create(&jsonl_path)?;
        for frame in &recording {
            write_frame(&mut f, frame)?;
        }
        tracing::info!(
            "Recording: {} ({} frames)",
            jsonl_path.display(),
            recording.len()
        );

        // CSV traces
        let csv_path = dir.join(format!("{base_name}.csv"));
        let mut f = std::fs::File::create(&csv_path)?;
        write_csv(&mut f, &recording)?;
        tracing::info!("CSV traces: {}", csv_path.display());

        // JUnit XML
        let junit_path = dir.join(format!("{base_name}.xml"));
        let mut f = std::fs::File::create(&junit_path)?;
        write_junit_xml(&mut f, &scenario_result)?;
        tracing::info!("JUnit XML: {}", junit_path.display());

        // JSON report
        let report_path = dir.join(format!("{base_name}_report.json"));
        let mut f = std::fs::File::create(&report_path)?;
        write_json_report(&mut f, &scenario_result)?;
        tracing::info!("JSON report: {}", report_path.display());
    }

    if scenario_result.failed > 0 {
        std::process::exit(1);
    }

    Ok(())
}

/// Replay a recording or diff two recordings.
async fn replay_recording(
    path: &PathBuf,
    diff_path: Option<&PathBuf>,
    format: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let frames = sim_storage::load_recording(path)?;
    tracing::info!(
        "Loaded recording: {} ({} frames)",
        path.display(),
        frames.len()
    );

    if let Some(diff) = diff_path {
        let other = sim_storage::load_recording(diff)?;
        tracing::info!(
            "Loaded diff recording: {} ({} frames)",
            diff.display(),
            other.len()
        );

        let diffs = sim_recording::diff_recordings(&frames, &other);

        if diffs.is_empty() {
            tracing::info!("Recordings are identical");
        } else {
            tracing::info!("Recordings differ at {} frame(s):", diffs.len());
            for idx in diffs.iter().take(10) {
                let a = &frames[*idx.min(&(frames.len() - 1))];
                let b = &other[*idx.min(&(other.len() - 1))];
                tracing::info!(
                    "  Frame {}: a={} (SOC={:.1}%) vs b={} (SOC={:.1}%)",
                    idx,
                    a.timestamp,
                    a.plant_state.aggregate_soc(),
                    b.timestamp,
                    b.plant_state.aggregate_soc(),
                );
            }
            if diffs.len() > 10 {
                tracing::info!("  ... and {} more", diffs.len() - 10);
            }
        }
    } else {
        match format {
            "csv" => {
                let csv_path = path.with_extension("replay.csv");
                let mut f = std::fs::File::create(&csv_path)?;
                write_csv(&mut f, &frames)?;
                tracing::info!("CSV output: {}", csv_path.display());
            }
            "json" => {
                let json = serde_json::to_string_pretty(&frames)?;
                let json_path = path.with_extension("replay.json");
                std::fs::write(&json_path, json)?;
                tracing::info!("JSON output: {}", json_path.display());
            }
            _ => {
                // Summary
                let first = frames
                    .first()
                    .map(|f| f.timestamp.to_string())
                    .unwrap_or_default();
                let last = frames
                    .last()
                    .map(|f| f.timestamp.to_string())
                    .unwrap_or_default();
                let first_soc = frames
                    .first()
                    .map(|f| f.plant_state.aggregate_soc())
                    .unwrap_or(0.0);
                let last_soc = frames
                    .last()
                    .map(|f| f.plant_state.aggregate_soc())
                    .unwrap_or(0.0);
                let first_solar = frames
                    .first()
                    .map(|f| f.plant_state.solar.generation_w)
                    .unwrap_or(0.0);
                let last_solar = frames
                    .last()
                    .map(|f| f.plant_state.solar.generation_w)
                    .unwrap_or(0.0);

                let totals = frames.last().map(|f| &f.plant_state.energy_totals);

                println!("=== Recording Summary ===");
                println!("Frames:     {}", frames.len());
                println!("Duration:   {} → {}", first, last);
                println!("SOC:        {:.1}% → {:.1}%", first_soc, last_soc);
                println!("Solar:      {:.0}W → {:.0}W", first_solar, last_solar);
                if let Some(et) = totals {
                    println!("Grid import:  {:.2} kWh", et.grid_import_kwh);
                    println!("Grid export:  {:.2} kWh", et.grid_export_kwh);
                    println!("Solar gen:    {:.2} kWh", et.solar_generation_kwh);
                    println!("Load cons:    {:.2} kWh", et.load_consumption_kwh);
                    println!("Batt charge:  {:.2} kWh", et.battery_charge_kwh);
                    println!("Batt disch:   {:.2} kWh", et.battery_discharge_kwh);
                }
            }
        }
    }

    Ok(())
}

/// Load a plant config JSON and run headless with Modbus server.
///
/// Creates the simulation engine from the saved plant state (including overrides),
/// starts the Modbus TCP server, and ticks indefinitely until Ctrl+C.
async fn serve_config(
    config_path: &std::path::Path,
    tick_interval: u64,
    modbus_addr: std::net::SocketAddr,
    output_dir: Option<&std::path::Path>,
    dongle_misbehaviour: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let json = std::fs::read_to_string(config_path)?;
    let cfg: PlantConfig = serde_json::from_str(&json)?;

    let mut state = cfg.plant;
    let mut schedule_opt = cfg.schedule;
    state.config.tick_interval_secs = tick_interval;

    let peak_watts = state.config.solar_peak_watts;
    let latitude = state.config.latitude;
    // Build devices — ScheduleEngine is always included so Modbus schedule
    // writes can take effect even when the initial config has no schedule.
    let initial_sched = schedule_opt.clone().unwrap_or_default();
    let devices: Vec<Box<dyn DeviceModel>> = vec![
        Box::new(sim_core::ScheduleEngine::new(initial_sched)),
        Box::new(SolarEngine::new(peak_watts, latitude)),
        Box::new(LoadEngine::new(LoadProfile::Family)),
        Box::new(sim_core::EvcEngine::new()),
        Box::new(InverterEngine::new()),
        Box::new(FaultEngine::new()),
        Box::new(BatteryEngine::new()),
        // No seed date: the first tick records the restored plant's date, so
        // totals saved today are kept and ones saved on an earlier day roll
        // over (see `restored_plant_keeps_todays_totals_but_rolls_over_stale_ones`).
        Box::new(sim_core::EnergyTracker::new()),
    ];

    let mut engine = SimulationEngine::new(state, devices, tick_interval);
    // Lock the served clock to the host wall clock — same rationale as `simulate`.
    engine.anchor_to_wall_clock(None);

    let reg_cat = sim_registers::default_register_catalogue();
    let mut reg_store = sim_registers::RegisterStore::new(reg_cat);

    if let Some(dir) = output_dir {
        std::fs::create_dir_all(dir)?;
    }

    let mut recording: Vec<sim_recording::RecordingFrame> = Vec::new();

    tracing::info!(
        "Serving plant config '{}' on {modbus_addr} (tick={tick_interval}s)",
        config_path.display(),
    );

    // Initial register projection so Modbus clients see non-zero values immediately.
    reg_store.project_from_state(&engine.state);

    let store = std::sync::Arc::new(tokio::sync::Mutex::new(reg_store.clone()));
    let server_store = store.clone();
    let battery_shared = std::sync::Arc::new(tokio::sync::Mutex::new(Vec::new()));
    let batt_server = battery_shared.clone();
    let (cmd_tx, mut cmd_rx) = tokio::sync::mpsc::unbounded_channel();
    let dongle_mode = parse_dongle_mode(dongle_misbehaviour);
    let dongle_server = dongle_mode.clone();
    tokio::spawn(async move {
        if let Err(e) = sim_modbus::run_modbus_server(
            modbus_addr,
            server_store,
            cmd_tx,
            batt_server,
            dongle_server,
        )
        .await
        {
            tracing::error!("Modbus server error: {e}");
        }
    });
    tracing::info!("Modbus TCP server running on {modbus_addr}");

    let mut tick_count: u64 = 0;
    let start = std::time::Instant::now();

    loop {
        // Phase 1: drain Modbus write commands, collecting schedule registers
        let mut sched_updates: std::collections::HashMap<u16, u16> =
            std::collections::HashMap::new();
        while let Ok(cmd) = cmd_rx.try_recv() {
            if is_schedule_register(cmd.address) {
                sched_updates.insert(cmd.address, cmd.value);
            } else if let Some(sim_cmd) = modbus_command_to_sim(&cmd) {
                engine.enqueue(sim_cmd);
            }
        }

        // Phase 2: apply schedule updates
        if !sched_updates.is_empty() {
            let mut sched = schedule_opt.clone().unwrap_or_default();
            sched.apply_modbus_updates(&sched_updates);
            engine.enqueue(Command::SetSchedule(Box::new(sched.clone())));
            schedule_opt = Some(sched);
        }

        engine.tick();
        tick_count += 1;

        reg_store.project_from_state(&engine.state);
        if let Ok(mut ms) = store.try_lock() {
            ms.project_from_state(&engine.state);
            if let Some(ref sched) = schedule_opt {
                ms.project_schedule_for(sched, &engine.state.config.inverter_type);
            }
        }
        // Update battery snapshot for Modbus BMS reads
        if let Ok(mut bs) = battery_shared.try_lock() {
            *bs = engine.state.batteries.clone();
        }

        recording.push(sim_recording::RecordingFrame {
            timestamp: engine.state.timestamp,
            plant_state: engine.state.clone(),
            register_snapshot: reg_store.snapshot(),
        });

        if tick_count.is_multiple_of(1000) {
            let elapsed = start.elapsed();
            let soc = engine.state.aggregate_soc();
            tracing::info!(
                "[{tick_count}] tick/s={:.0} SOC={soc:.1}% solar={:.0}W load={:.0}W grid={:.0}W",
                tick_count as f64 / elapsed.as_secs_f64().max(0.001),
                engine.state.solar.generation_w,
                engine.state.load.demand_w,
                engine.state.grid.power_w,
            );
        }

        tokio::select! {
            _ = tokio::signal::ctrl_c() => {
                tracing::info!("Shutdown requested. Saving output...");
                break;
            }
            // Real-time mode: throttle to one tick per tick_interval seconds
            // (clock is anchored to wall time; this only sets refresh cadence).
            _ = tokio::time::sleep(std::time::Duration::from_secs(tick_interval.max(1))) => {}
        }
    }

    let elapsed = start.elapsed();
    tracing::info!(
        "Server ran for {:.1}s ({tick_count} ticks, avg {:.0} tick/s). Final SOC={:.1}%",
        elapsed.as_secs_f64(),
        tick_count as f64 / elapsed.as_secs_f64().max(0.001),
        engine.state.aggregate_soc(),
    );

    if let Some(dir) = output_dir {
        let base_name = config_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("serve");

        let jsonl_path = dir.join(format!("{base_name}.jsonl"));
        let mut f = std::fs::File::create(&jsonl_path)?;
        for frame in &recording {
            sim_recording::write_frame(&mut f, frame)?;
        }
        tracing::info!(
            "Recording: {} ({} frames)",
            jsonl_path.display(),
            recording.len()
        );

        let csv_path = dir.join(format!("{base_name}.csv"));
        let mut f = std::fs::File::create(&csv_path)?;
        sim_recording::write_csv(&mut f, &recording)?;
        tracing::info!("CSV traces: {}", csv_path.display());
    }

    Ok(())
}

/// Check if a register address is a schedule-related holding register.
///
/// HR 2071 (`ems_export_power_limit`) is excluded: the projection moved to
/// `project_from_state` and Modbus writes land directly in
/// `state.inverter.export_limit_w` via `SetExportLimit` (see
/// `crates/sim-modbus/src/lib.rs`). Routing it through the schedule accumulator
/// would race the GUI / client write with the schedule's window logic.
fn is_schedule_register(addr: u16) -> bool {
    matches!(
        addr,
        31..=32 | 44..=45 | 56..=57 | 59 | 94..=96 | 116
            | 242..=245 | 272 | 275
            | 246..=269 | 276..=299
            | 1111..=1116 | 1118..=1121
            | 2062..=2070
            | 2044..=2061
    )
}

/// Apply schedule register updates to a Schedule struct.
/// Shared between run_scenario and serve_config.
/// Reconcile HR 318/319/320 (battery pause mode + single pause slot) writes
/// into one `SetBatteryPause` command, preserving whichever of mode/start/end
/// wasn't written this cycle. Mirrors the Tauri write-loop reconciliation so a
/// Modbus client can set the pause window one register at a time (as the
/// GivEnergy portal does) without earlier writes being lost.
fn enqueue_pause_slot_update(
    engine: &mut SimulationEngine,
    updates: &std::collections::HashMap<u16, u16>,
) {
    if updates.contains_key(&318) || updates.contains_key(&319) || updates.contains_key(&320) {
        let mode = updates
            .get(&318)
            .copied()
            .unwrap_or(engine.state.battery_pause_mode);
        let start = updates
            .get(&319)
            .copied()
            .unwrap_or(engine.state.battery_pause_slot_start);
        let end = updates
            .get(&320)
            .copied()
            .unwrap_or(engine.state.battery_pause_slot_end);
        engine.enqueue(Command::SetBatteryPause { mode, start, end });
    }
}

fn apply_schedule_updates(
    sched: &mut sim_models::Schedule,
    updates: &std::collections::HashMap<u16, u16>,
) {
    sched.apply_modbus_updates(updates);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_phase_export_limit_writes_route_to_hr_1102_and_1103_not_1063() {
        let route =
            |address, value| modbus_command_to_sim(&sim_modbus::ModbusCommand { address, value });
        // HR 1102: export limit in raw watts (no x0.1).
        assert!(matches!(
            route(1102, 17000),
            Some(Command::SetExportLimit(w)) if w == 17000.0
        ));
        // HR 1103: enable / disable, keeping the watts.
        assert!(matches!(
            route(1103, 0),
            Some(Command::SetExportLimitEnabled(false))
        ));
        assert!(matches!(
            route(1103, 1),
            Some(Command::SetExportLimitEnabled(true))
        ));
        // HR 1063 is the export power rate (percent), not the limit.
        assert!(route(1063, 755).is_none());
    }

    #[test]
    fn simulate_batteries_default_to_a_new_pack() {
        // Regression: `simulate` seeded a 3-year-old pack (SoH ~80%,
        // ~990 cycles) — and left capacity_kwh at the full nominal size, so
        // the module was inconsistent until the first tick — while the GUI
        // builds a new pack. Both entry points now share apply_soh.
        let batts = build_simulate_batteries("ACCoupled", 2, 8.2, 50.0, 100.0);
        assert_eq!(batts.len(), 2);
        let per_module_kw = sim_models::max_batt_w_for_inverter("ACCoupled") / 1000.0 / 2.0;
        for b in &batts {
            assert_eq!(b.soc_percent, 50.0);
            assert_eq!(b.nominal_capacity_kwh, 8.2);
            assert_eq!(b.capacity_kwh, 8.2);
            assert_eq!(b.soh, 1.0);
            assert_eq!(b.throughput_kwh, 0.0);
            assert_eq!(b.cycle_count, 0.0);
            assert!(b.max_charge_kw <= per_module_kw + 1e-9);
        }
    }

    #[test]
    fn simulate_batteries_each_carry_a_serial_for_this_plant() {
        let a = build_simulate_batteries("ACCoupled", 3, 8.2, 50.0, 100.0);
        let b = build_simulate_batteries("ACCoupled", 3, 8.2, 50.0, 100.0);
        let sa: Vec<&str> = a.iter().map(|m| m.serial.as_str()).collect();
        let sb: Vec<&str> = b.iter().map(|m| m.serial.as_str()).collect();
        assert!(sa.iter().all(|s| s.len() == 10), "{sa:?}");
        let unique: std::collections::HashSet<_> = sa.iter().collect();
        assert_eq!(unique.len(), 3, "{sa:?}");
        assert_ne!(sa, sb, "each simulate run is its own plant");
    }

    #[test]
    fn simulate_batteries_honour_battery_soh_percent() {
        let batts = build_simulate_batteries("Gen1Hybrid", 1, 9.5, 30.0, 90.0);
        let mut expected = sim_models::BatteryState {
            nominal_capacity_kwh: 9.5,
            ..sim_models::BatteryState::default()
        };
        expected.apply_soh(
            0.9,
            sim_models::max_batt_w_for_inverter("Gen1Hybrid") / 1000.0,
        );
        let b = &batts[0];
        assert_eq!(b.soc_percent, 30.0);
        assert_eq!(b.soh, expected.soh);
        assert_eq!(b.capacity_kwh, expected.capacity_kwh);
        assert_eq!(b.throughput_kwh, expected.throughput_kwh);
        assert_eq!(b.cycle_count, expected.cycle_count);
        assert_eq!(b.max_charge_kw, expected.max_charge_kw);
    }

    #[test]
    fn simulate_batteries_clamp_count_size_and_soh() {
        let batts = build_simulate_batteries("ACCoupled", 9, 8.0, 120.0, 10.0);
        assert_eq!(batts.len(), 6);
        assert!(
            batts.iter().all(|b| b.nominal_capacity_kwh == 8.2),
            "nearest size"
        );
        assert!(batts.iter().all(|b| b.soc_percent == 100.0));
        assert!(batts.iter().all(|b| b.soh == sim_models::BATTERY_MIN_SOH));
    }

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn wall() -> chrono::NaiveDateTime {
        d(2026, 11, 6).and_hms_opt(14, 52, 7).unwrap()
    }

    #[test]
    fn clock_default_starts_at_the_host_instant_and_anchors_unpinned() {
        let c = SimulateClock::plan(None, false, wall());
        assert_eq!(c.start_ts, wall());
        assert_eq!(c.mode, ClockMode::Anchored(None));
    }

    #[test]
    fn clock_explicit_date_is_honoured_with_the_host_time_of_day() {
        // --date must not be dropped: plant and anchor both land on it.
        let c = SimulateClock::plan(Some(d(2025, 12, 21)), false, wall());
        assert_eq!(c.start_ts, d(2025, 12, 21).and_hms_opt(14, 52, 7).unwrap());
        assert_eq!(c.mode, ClockMode::Anchored(Some(d(2025, 12, 21))));
    }

    #[test]
    fn clock_start_date_always_matches_the_anchored_date() {
        // The invariant behind "No energy recorded yet today": the seed date
        // (start_ts.date()) is the date the first anchored tick will project.
        for date in [None, Some(d(2025, 6, 21)), Some(d(2024, 2, 29))] {
            let c = SimulateClock::plan(date, false, wall());
            let ClockMode::Anchored(pin) = c.mode else {
                panic!("not anchored");
            };
            assert_eq!(c.start_ts.date(), pin.unwrap_or(wall().date()));
        }
    }

    #[test]
    fn clock_fast_day_burns_from_midnight_unanchored() {
        let c = SimulateClock::plan(Some(d(2025, 12, 21)), true, wall());
        assert_eq!(c.start_ts, d(2025, 12, 21).and_hms_opt(0, 0, 0).unwrap());
        assert_eq!(c.mode, ClockMode::Fixed);
        // No --date: the original 2025-06-21 season.
        let c = SimulateClock::plan(None, true, wall());
        assert_eq!(c.start_ts, d(2025, 6, 21).and_hms_opt(0, 0, 0).unwrap());
    }

    #[test]
    fn clock_pinned_at_midnight_wall_keeps_the_pinned_date() {
        // Wall time 00:00:00 on another day still lands on --date.
        let midnight = d(2026, 11, 7).and_hms_opt(0, 0, 0).unwrap();
        let c = SimulateClock::plan(Some(d(2025, 6, 21)), false, midnight);
        assert_eq!(c.start_ts, d(2025, 6, 21).and_hms_opt(0, 0, 0).unwrap());
    }

    /// Drives the real seed -> engine -> `clock.apply` sequence `simulate`
    /// uses and returns the day totals before and after three ticks.
    fn seed_then_tick(clock: SimulateClock) -> (serde_json::Value, serde_json::Value) {
        let mut state = PlantState::new(clock.start_ts);
        state.energy_totals = sim_models::EnergyTotals::non_zero_test_fixture();
        let seed = serde_json::to_value(&state.energy_totals).unwrap();
        let devices: Vec<Box<dyn DeviceModel>> = vec![Box::new(
            sim_core::EnergyTracker::new().with_last_reset_date(clock.start_ts.date()),
        )];
        let mut engine = SimulationEngine::new(state, devices, 1);
        clock.apply(&mut engine);
        engine.run_for(3);
        (
            seed,
            serde_json::to_value(&engine.state.energy_totals).unwrap(),
        )
    }

    #[test]
    fn simulate_with_an_explicit_date_keeps_its_seeded_day_totals() {
        // A pinned date keeps the calendar day fixed whatever the host clock
        // says, so this is deterministic. Reverting the start to midnight of a
        // different date (the old bug) zeroes the totals and fails here.
        let clock = SimulateClock::plan(Some(d(2025, 6, 21)), false, wall());
        let (seed, after) = seed_then_tick(clock);
        assert_eq!(after, seed);
    }

    #[test]
    fn simulate_fast_keeps_its_seeded_day_totals() {
        let clock = SimulateClock::plan(Some(d(2025, 6, 21)), true, wall());
        let (seed, after) = seed_then_tick(clock);
        assert_eq!(after, seed);
    }

    #[test]
    fn simulate_with_a_midnight_start_on_another_date_would_lose_the_seed() {
        // Documents the old shape: plant at midnight of --date, anchored to
        // a different date.
        let mut clock = SimulateClock::plan(Some(d(2025, 6, 22)), false, wall());
        clock.start_ts = d(2025, 6, 21).and_hms_opt(0, 0, 0).unwrap();
        let (seed, after) = seed_then_tick(clock);
        assert_ne!(after, seed);
    }

    /// Regression: HR 114 (the Battery Cutoff) was acknowledged but never
    /// applied, as HR 1109 once was (HEM #540).
    #[test]
    fn battery_cutoff_hr114_routes_to_the_cutoff_command() {
        match modbus_command_to_sim(&sim_modbus::ModbusCommand {
            address: 114,
            value: 15,
        }) {
            Some(Command::SetBatteryDischargeMinPowerReserve(value)) => assert_eq!(value, 15.0),
            other => {
                panic!("HR 114 must route to SetBatteryDischargeMinPowerReserve, got {other:?}")
            }
        }
    }

    #[test]
    fn simulate_arm_firmware_flag_defaults_to_the_type_default() {
        use clap::Parser;
        let arm_of = |c: Cli| match c.command {
            Commands::Simulate { arm_firmware, .. } => arm_firmware,
            _ => panic!("not simulate"),
        };
        let none = Cli::try_parse_from(["giv-sim", "simulate"]).unwrap();
        assert_eq!(arm_of(none), None);
        let some = Cli::try_parse_from([
            "giv-sim",
            "simulate",
            "--inverter",
            "Gen1Hybrid",
            "--arm-firmware",
            "451",
        ])
        .unwrap();
        assert_eq!(arm_of(some), Some(451));
    }

    #[test]
    fn an_arm_firmware_override_reaches_the_plant() {
        let mut state = PlantState::new(
            NaiveDate::from_ymd_opt(2025, 6, 21)
                .unwrap()
                .and_hms_opt(12, 0, 0)
                .unwrap(),
        );
        configure_inverter(&mut state, "Gen1Hybrid");
        apply_arm_firmware(&mut state, None);
        assert_eq!(state.inverter.arm_firmware_version, 0, "type default");
        apply_arm_firmware(&mut state, Some(451));
        assert_eq!(state.inverter.arm_firmware_version, 451);
        assert!(sim_models::ignores_battery_reserve(
            &state.config.inverter_type,
            state.inverter.arm_firmware_version
        ));
    }

    #[test]
    fn simulate_date_flag_is_optional() {
        use clap::Parser;
        let none = Cli::try_parse_from(["giv-sim", "simulate"]).unwrap();
        let some = Cli::try_parse_from(["giv-sim", "simulate", "--date", "2025-12-21"]).unwrap();
        let date_of = |c: Cli| match c.command {
            Commands::Simulate { date, .. } => date,
            _ => panic!("not simulate"),
        };
        assert_eq!(date_of(none), None);
        assert_eq!(date_of(some).as_deref(), Some("2025-12-21"));
    }

    #[test]
    fn simulate_cli_battery_soh_defaults_to_100() {
        use clap::Parser;
        let cli = Cli::try_parse_from(["giv-sim", "simulate"]).unwrap();
        match cli.command {
            Commands::Simulate { battery_soh, .. } => assert_eq!(battery_soh, 100.0),
            _ => panic!("expected simulate"),
        }
    }

    #[test]
    fn modbus_dc_battery_limits_normalize_zero_to_fifty_registers() {
        let command =
            |address, value| modbus_command_to_sim(&sim_modbus::ModbusCommand { address, value });

        match command(111, 50) {
            Some(Command::SetBatteryChargeLimit(value)) => assert_eq!(value, 100.0),
            other => panic!("unexpected HR111 command: {other:?}"),
        }
        match command(112, 25) {
            Some(Command::SetBatteryDischargeLimit(value)) => assert_eq!(value, 50.0),
            other => panic!("unexpected HR112 command: {other:?}"),
        }
        match command(313, 50) {
            Some(Command::SetBatteryChargeLimit(value)) => assert_eq!(value, 50.0),
            other => panic!("unexpected HR313 command: {other:?}"),
        }
    }

    /// Regression: HR 1109 (TPH SoC reserve, shadows HR 110 per the
    /// givenergy-modbus manifest) must route to SetMinSoc so three-phase
    /// clients can configure the reserve. Previously the write was
    /// acknowledged but the state never changed (same class as the 0.17.2
    /// pause-slot CLI bug).
    #[test]
    fn tph_soc_reserve_hr1109_routes_to_set_min_soc() {
        let command =
            |address, value| modbus_command_to_sim(&sim_modbus::ModbusCommand { address, value });
        match command(1109, 10) {
            Some(Command::SetMinSoc(value)) => assert_eq!(value, 10.0),
            other => panic!("HR 1109 must route to SetMinSoc, got {other:?}"),
        }
        match command(110, 15) {
            Some(Command::SetMinSoc(value)) => assert_eq!(value, 15.0),
            other => panic!("HR 110 must route to SetMinSoc, got {other:?}"),
        }
    }
}
