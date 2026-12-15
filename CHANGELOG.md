# Changelog

All notable changes to the GivEnergy Plant Simulator are documented here.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Security

- Bump `cookie` 0.18.1 → 0.18.3 (transitive via `tauri` / `wry`) for
  GHSA-8wcq-xq25-7fhm: private cookie nonces can repeat in processes that
  fork. Lockfile-only.

## [0.19.0] - 2026-12-14

Aligns the three-phase and temperature registers with the reference library
(britkat1980/givenergy-modbus b0926a1, the fork GivTCP 3.7.0 pins), so
home-energy-manager's local e2e tests exercise what real inverters serve,
and models the Battery Cutoff and the Gen 1 4xx reserve fault
(home-energy-manager #540).

### Added

- **Battery Cutoff is a discharge floor** (home-energy-manager #540). HR 114
  `battery_discharge_min_power_reserve` was stored but never acted on: every
  discharge (Eco, exports, calibration) now stops at the higher of the reserve
  (HR 110) and the cutoff, shared by `BatteryEngine`, the discharge ceiling,
  calibration's discharge stage and the export window through
  `sim_models::discharge_floor_soc` and `PlantState::min_discharge_soc`.
- **Gen 1 4xx firmware ignores the reserve** (#540). A Gen 1 (or a
  0x2002/0x2003 hybrid resolving to one) on the original 4xx ARM firmware line
  (eg. 451) discharges past HR 110 and stops only at the cutoff, as owners
  report and GivEnergy's 1xx "Reserve limit fix" confirms
  (`sim_models::ignores_battery_reserve`). No type defaults to 4xx, so existing
  plants are unchanged.
- **Gen 1 4xx firmware doesn't answer a pause-mode read** (#540). Like the
  real units (GivTCP #673/#698), it takes an HR 318 write and pauses, but a
  read covering HR 318 gets no reply at all, so the client times out; the
  connection stays open and later requests are answered in step
  (`RegisterStore::holding_read_unanswered`,
  `sim_models::answers_pause_mode_read`).
- **`giv-sim simulate --arm-firmware`** overrides the ARM firmware (HR 21),
  eg. `--inverter Gen1Hybrid --arm-firmware 451`.
- **The GUI shows the Battery Cutoff** (#540). The Limits card lists the
  cutoff under Minimum SOC and the SOC discharging actually stops at; on 4xx
  firmware Minimum SOC is struck through and the floor says the reserve is
  ignored.

### Fixed

- **Three-phase export limit.** The limit was served at HR 1063 as watts x 10.
  HR 1063 is `export_power_rate`, a percentage of rated power in 0.1 % units
  (raw 0-1000), and is now a plain read/write register defaulting to 1000
  (100.0 %) that round-trips and is not tied to the limit. The limit is HR 1102
  `export_power_limit` (raw watts, clamped to 65534) switched on by HR 1103
  `enable_export_limit`. A write to HR 1102 sets the limit, a write to HR 1103
  turns it on or off and keeps the watts (new `inverter.export_limit_enabled`,
  default on, old saves load enabled; a disabled limit no longer caps export in
  Export Limit mode; new `Command::SetExportLimitEnabled`). The GUI label and
  hint name HR 1102, and the three-phase cap in the GUI commands is the u16
  range (65534 W) instead of 6500 W. The three-phase default limit stays 6500 W.
- **Three-phase battery current** (IR 1140) is served in 0.01 A units, as the
  library decodes it (it was 0.1 A). Sign is unchanged: negative = charging.
- **Sub-zero temperatures** are served as signed two's-complement deci-degrees:
  inverter heatsink IR 41, charger IR 55, battery IR 56, three-phase IR
  1128-1130, EMS inverter temperatures IR 2062-2065, LV BMS cell groups IR
  76-79, `t_bms_mosfet` IR 81 and t_max / t_min IR 103-104, and HV BMU cell
  temperatures IR 90-113. A negative reading used to saturate to 0.0 C.
  BMS `t_min` is now always at or below `t_max`.
- **HR 114 writes had no effect.** The register accepted a write, but neither
  write path (`sim-tauri`, `sim-api`) routed it to the plant. It now applies
  `Command::SetBatteryDischargeMinPowerReserve`, which now keeps 0-100 %
  (it raised anything under 4 to 4; 0 is a valid register value).

### Tests

- The discharge floor (reserve vs cutoff, firmware that ignores the reserve);
  `ignores_battery_reserve` per model and firmware (4xx boundaries, firmware
  0, the resolved 0x20xx hybrids); the discharge ceiling at a raised cutoff;
  the battery engine holding at a cutoff above the reserve, still charging
  below it, a Gen 1 on 451 draining through its reserve to the cutoff and
  holding at a raised one, fixed firmware honouring the reserve; calibration
  finishing at the cutoff; the cutoff command keeping 0-100; HR 114 projection and
  write routing in both write paths (each proven by removing the route); the
  `--arm-firmware` flag and override; which reads a 4xx Gen 1 leaves
  unanswered, that it still takes the HR 318 write, and on the wire that the
  read times out while the same connection answers the next read (and ARM 252
  still answers).
- HR 1063 default, round trip and independence from the limit; HR 1102 watts,
  clamping and 0 W; HR 1103 follows the flag; 1102/1103 catalogued inside the
  polled HR 1080-1124 block and refused on single-phase models; write routing
  in `sim-tauri` and `sim-api`; the flag's default, old-save load and effect
  on the export cap; IR 1140 scale and sign; -3.5 C as 0xFFDD on every
  register above.

## [0.18.11] - 2026-11-24

### Fixed

- The Gateway bank now matches a live Gateway (home-energy-manager #456).
  There was never a "V2" layout: IR(1603) holds the version's last digits as
  bytes (`GAAA0014` is `0x0104`), and GivTCP's pinned library dropped the
  `>= 10` test after its first live capture. The simulator now reports
  `GAAA0014`, always writes `uint32` totals high register first, and puts the
  AIO serials in a five-register stride from IR 1841 (aio1 1841-1845, aio2
  1846-1850, aio3 1851-1855). The old serial positions are no longer used.

### Removed

- `PlantConfig.gateway_fw_version` and the V2 byte-order and serial paths it
  selected. Saved plants that still carry the field load as before.

### Tests

- Live version words, high-word-first totals (including a total above 65535
  split across both words) and the new serial addresses, in
  `sim-registers` and the protocol test.

### Docs

- The Gateway docs no longer describe a V1/V2 variant, and open with a
  correction explaining why the `IR(1603) >= 10` test was wrong.

## [0.18.10] - 2026-11-15

### Fixed

- Battery serials now belong to the battery, not to its slot or to the
  simulator. `BatteryState` gains a persisted `serial` (`#[serde(default)]`),
  and plants created by the GUI (`create_plant`, the Gateway AIO stack
  included) and by `giv-sim simulate` give each module one built from a
  random per-plant tag (`BATK3F9Q01`, ...). A re-created plant (a new pack)
  or a second simulator no longer continues an old pack's history in a
  client that keys batteries by serial, and a module that changes slot keeps
  its serial (home-energy-manager #476 follow-up). The LV BMS (IR 110-114),
  the HV BMU (IR 114-118) and HR 8-12 all report it. Plants saved before
  this, and the scenario/test fixtures, have no serial and keep the
  positional `BAT0000001` / `BMU000118` they read in 0.18.9.

### Tests

- Serial defaults, old-save loading, save/load round trip, assignment
  (keeps existing serials, never duplicates), plant-tag shape and spread;
  projection of an assigned serial to every serial register and across a
  slot change; GUI and CLI plant creation give per-plant serials.

## [0.18.9] - 2026-11-15

### Fixed

- The LV battery serial (BMS IR 110-114) no longer changes with the SOC.
  It carried the SOC in hex, so every SOC change read as a new battery and
  home-energy-manager's Battery Health grew a line per serial
  (home-energy-manager #476). Each module now reports a fixed serial,
  `BAT0000001`, `BAT0000002`, and so on.
- The inverter's first-battery serial (HR 8-12) now matches module 0's BMS
  serial. It was hard-coded to `BAT00001`, so a client reading both saw two
  names for one battery.

### Changed

- One helper, `encode_serial_regs`, packs every battery serial into its five
  registers (HR 8-12, the LV BMS and the HV BMU), and the LV and HV serial
  formats each live in one function.

### Tests

- The LV and HV BMU serials stay fixed whatever the SOC and differ per
  module; HR 8-12 equals module 0's IR 110-114; serial packing pads with
  spaces and cuts at 10 characters.

## [0.18.8] - 2026-11-10

### Fixed

- A battery reserve above the SOC (or a charge limit below it) no longer moves
  the SOC to the limit. `BatteryEngine` holds the SOC where it is, as an
  inverter does; home-energy-manager pauses discharge with reserve = 100 and
  the SOC used to jump to 100%. A SOC already outside the band now stays put
  until charging or discharging moves it back in.
- A module whose SOC sits on its reserve (discharging) or its limit
  (charging) now reports no power, instead of feeding the house, throughput
  count and heat model with energy that never left it; the grid covers the
  difference.

### Tests

- Battery clamp cases (reserve above/limit below the SOC, inverted limits)
  and the first `CalibrationEngine` tests: discharge stops at the reserve,
  completes untouched under a reserve above the SOC, charge reaches the hold.

## [0.18.7] - 2026-11-08

### Changed

- The battery pause registers (HR 318-320) now follow GivTCP per model, and
  the rule lives in one place, `sim_models::pause_support`, used by both the
  register store and the battery engine so they cannot disagree
  (home-energy-manager #433). It is an allowlist like GivTCP's
  `PAUSE_MODELS`: the All-in-One, Gateway, Gen 2, Gen 3, Gen 3 HV and AIO
  Hybrid take the mode and the window; the single-phase AC (ARM 200+) and the
  Gen 1 (ARM 187+) take the mode alone; the Polar, Gen 3 Plus, Gen 4,
  three-phase hybrids, EMS and PV inverters refuse all three registers. The AC
  three-phase keeps the window (HEM serves Timed Discharge there). The
  0x2002/0x2003 hybrids, which the contract has no row for, are resolved by
  ARM firmware century as givenergy-modbus `resolve_model` does for every
  "20" hybrid: century 3 (Gen3) and 8/9 (Gen2) take the window, any other
  (Gen1) takes the mode alone from ARM 187. Writes to the
  models that lose the registers now return illegal-address where they were
  ACKed before. This supersedes the 0.18.6 note that the simulator's recorded
  pause differences (Gen 1 window, Gen 4, three-phase, EMS) remain: they are
  gone, and the contract fixture no longer lists them.
- A mode-only model (Gen 1, single-phase AC) pauses all day whatever
  HR 319/320 hold: those registers refuse writes there, so a client cannot
  clear a leftover window, and a lone HR 318 must still pause. Below the
  model's minimum firmware the mode does not pause all day.
- One helper, `sim_models::effective_arm_firmware` (the override, else the
  type default), now supplies the ARM firmware to HR 21, the three-phase ARM
  version register, the GUI value and the pause rule. They were three copies,
  and the GUI one showed 318 on three-phase models whose registers say 612.
- A register store nothing has projected yet no longer refuses the pause
  registers for want of a model.

### Known limitations

- HEM's "all-day" pause window is 0000-2359 with an exclusive end, so the
  last minute of the day (23:59) is not paused on models that take the window.
  Not changed: whether real inverters treat 2359 as inclusive is unconfirmed.

### Tests

- `sim-models` pins the allowlist (every model, the inclusive firmware
  minimums, firmware 0); `sim-registers` covers the Gen 1, unprojected stores
  and Polar/Gen 3 Plus/PV; the contract test checks the models without a
  fixture row against `PAUSE_MODELS`.
- `sim-api/tests/pause_contract.rs` walks every contract row through the
  store and the battery engine for charge, discharge and both modes, requires
  every pause row to be walked, and checks the GivTCP no-pause rows refuse the
  writes. Mutation-checked by reverting the engine's mode-only rule.

## [0.18.6] - 2026-11-08

### Tests

- The GivTCP model contract is synced with home-energy-manager v1.10.0, which
  now pauses the Gen 1 (ARM 187+, mode only), Gen 2, Gen 3 on any firmware and
  both AC models (ARM 200+) as GivTCP does. Only HEM's side of the contract
  changed; the simulator's own recorded differences (the pause on the Gen 1
  window, Gen 4, three-phase and EMS) are as before.

## [0.18.5] - 2026-11-06

### Fixed

- `simulate` now builds the plant at the instant its wall-clock anchor will
  project, so the day-counter seed and the first tick agree. It seeded at
  midnight of `--date` (zero), and the first anchored tick then jumped the
  clock to today's date, which the midnight rollover read as a new day — so
  every `today_*` register read 0 kWh and a client such as home-energy-manager
  showed "No energy recorded yet today".
- `simulate --date` is honoured again in the default (anchored) mode: the
  plant and the anchor both use `--date` with the host's time-of-day.
  `--date` is now optional — omitted, the host's date is used (as before in
  practice); with `--fast` it still defaults to 2025-06-21 and day-burns from
  midnight.
- `simulate` waits out the last seconds before midnight when reading the host
  clock, so the seed and the engine's first tick can't straddle a date change.

### Tests

- `SimulateClock` (start instant + clock mode) is unit-tested, including the
  seed→anchor→tick sequence `simulate` runs; `sim-core` pins the tracker's
  rollover contract for fresh, same-date and restored (`serve-config`) plants.

## [0.18.4] - 2026-11-06

### Fixed

- The Gen3 HV hybrids (`0x81xx`) and the AIO Hybrid (`0x82xx`) are read and
  written single-phase, as GivTCP does (home-energy-manager #432): the
  charge/discharge slots live at HR 94/95, 31/32, 56/57 and 44/45 with
  `enable_charge` at HR 96, the rate limits are the DC-hybrid HR 111/112
  scale, and the three-phase HR 1000-1124 bank is refused. Before, a slot
  saved through the simulator was written to HR 1113/1114, so the AIO Hybrid
  never charged. They also report one CT clamp instead of three and keep
  simulating the HV pack voltage.

## [0.18.3] - 2026-11-04

### Fixed

- A charge slot whose target SOC is already reached now holds the battery
  until the slot ends, as GivEnergy inverters do: no grid charging and no
  discharging, with the grid covering the house and surplus solar still
  charging the battery. Before, the battery discharged into the house
  inside the slot. HEM's charge cap (home-energy-manager #426) relies on
  a slot charging to its own target.
- The AC Coupled now pauses as GivTCP drives it: HR 318 (pause mode) is
  accepted only from ARM firmware 200, the pause window (HR 319/320) is
  refused, and the pause mode applies all day on the AC Coupled and AC
  Coupled Mk2.

### Tests

- `crates/sim-registers/tests/givtcp_contract.rs` checks every model
  against HEM's GivTCP model contract, an identical copy of
  `tests/fixtures/givtcp-model-contract.json`. A pause or three-phase
  difference from GivTCP fails unless the contract records it with an issue
  and a reason.

## [0.18.2] - 2026-11-03

### Fixed

- A Gateway's IR 1616 (`p_ac1`) now carries the metered grid power
  (+ export, - import), as GivTCP publishes it, instead of a copy of the
  aggregate AIO power. HEM v1.4.0 reads grid from it.
- A Gateway no longer mirrors the AIO's schedule and battery settings in
  its own holding registers. A capture from a real Gateway + AIO install
  (home-energy-manager #428) showed the AIO charging from slot 1 while the
  Gateway read its schedule as empty, with its own reserve (10%), AC
  limits (100/100%), power rate (100%) and EPS (off). The Gateway's
  schedule, enable flags, reserve, power rate, AC limits, EPS and pause
  registers now read back what a client wrote to the Gateway, or those
  defaults. Settings changed on the plant directly (as on the AIO) no
  longer show up on the Gateway, and writes to those registers stay on
  the Gateway instead of driving the plant: on the same install, a slot
  saved to the Gateway read back there but never reached the AIO.

## [0.18.1] - 2026-11-01

### Changed

- Dependabot cleanup: `npm audit fix` for the ui toolchain pulls
  `vite` 6.4.3 → 6.4.5 (fixes a dev-server security cluster: cross-origin
  script execution through Vite custom middleware GHSA-9jrq-w75r-8gcw,
  `server.fs.allow` bypass GHSA-rq7h-c2jc-7f22 and the launch-editor
  advisories) and `source-map-js` 1.2.1 → 1.2.2 (event-loop DoS through
  indexed source-map section offsets, GHSA-68fv-2mgg-jv7q — the high
  alert Dependabot opened against the default branch). Lockfile-only;
  declared ranges (`vite: ^6.0.0`) already cover both bumps.

### Tests

- Regression gates re-run green on the bumped toolchain: 549 Rust,
  5/5 scenario regressions, 49/49 Playwright (no new tests required —
  dependency-only change).

## [0.18.0] - 2026-11-01

### Added

- `BatteryState::apply_soh` (`sim-models`): one shared helper that sets a
  module's SoH (floored at `BATTERY_MIN_SOH`, 0.5) and derives usable
  capacity, throughput, cycle count and 0.7C power limits (capped at the
  module's share of the inverter's **battery** rating) from it.
- CLI `giv-sim simulate --battery-soh <percent>` (default 100 = new pack).

### Changed

- Default plant is now an **AC Coupled (0x3001)** inverter with
  **2 × 8.2 kWh** battery modules (previously Gen1 Hybrid / 1 × 9.5 kWh in
  the GUI form and Gen3Hybrid / 1 × 9.5 kWh as the `create_plant` fallback).
  Applies to the GUI Plant Setup form and to `create_plant` when
  `inverter_type`, `battery_modules` or `battery_count` are omitted;
  `battery_count` alone now yields 8.2 kWh modules. CLI defaults unchanged.
- Plant creation is consistent across entry points: the GUI, the Gateway
  AIO stack and CLI `simulate` all honour a requested SoH (default 100%)
  via `apply_soh` instead of seeding a 3-year-old pack, so the same config
  reads the same IR(6-7)/IR(36) whichever way it was built. The
  `PlantState::new` / `with_battery_count` constructors keep the 3-year
  seed as the scenario-runner (`giv-sim run`) and test baseline.
- `scripts/run-ci.sh` writes scenario output to `target/ci-scenarios/`
  on the project disk (not `/tmp` tmpfs) and deletes each scenario's
  output as soon as it passes — failed scenarios' output is kept for
  triage. `CI_OUTPUT_DIR` / `CI_SCENARIOS_DIR` environment overrides.

### Fixed

- Setting a battery's SOC appeared to reset its SoH. Root cause:
  `create_plant` treated the default SoH of 100% as "no preference" and
  quietly seeded a 3-year-old pack (SoH ~80%, ~990 cycles), while the
  sidebar SoH sliders kept showing 100% until the next full sync (triggered
  by an SOC change). `create_plant` now honours the requested SoH, and the
  GUI fully syncs the sidebar after Create Plant. The sidebar picks each
  module's size from its rated (`nominal_capacity_kwh`) capacity, not the
  SoH-reduced one, so a re-create no longer shrinks the pack.
- `set_battery_soh` capped per-module power by the inverter's AC rating
  (e.g. 5 kW instead of 2.5 kW on a Gen1 Hybrid), left `cycle_count` stale
  and skipped syncing `state.battery`; it now uses `apply_soh`.
- CLI `simulate` left `capacity_kwh` at the full nominal size while seeding
  SoH ~80%, so the module was inconsistent until the first tick.

### Tests

- 3 `sim-models` tests for `apply_soh`; 11 `sim-tauri` tests covering the
  `create_plant` defaults, SoH handling and the extracted
  `build_plant_state` (default plant, count-only, explicit, Gateway) —
  mutation-checked by restoring the old `Gen3Hybrid` fallback; 4 `sim-api`
  tests for the `simulate` battery build and `--battery-soh` default.
- 3 Playwright tests (GUI form defaults, sidebar SoH/size sync after create,
  post-create form state). The Playwright `create_plant` mock now echoes the
  requested inverter and modules.

## [0.17.7] - 2026-08-28

### Fixed — island-mode battery reconciliation

`BatteryEngine::reconcile_ac_power_flow` rewrote `grid.power_w` and
`inverter.ac_power_w` unconditionally — including when the battery was idle
(previously a no-op) and from the battery-pause early-return. With the grid
disconnected this conjured phantom import/export through a dead grid
corrupting the daily energy totals (e.g. island at night with an empty
battery reported 2 kW import). Reconciliation now guards on `grid.connected`:
island surplus beyond battery absorption is curtailed, unmet deficit sheds
load, and grid flow stays exactly zero. Also fixes the pre-existing variant
where a discharge curtailed by the percentage limit leaked the shortfall as
phantom grid import.

### Tests

- New property-style invariant checker
  (`sim-core/tests/power_balance_invariants.rs`): exact bus balance
  `solar + grid == load + battery` when connected, zero grid flow and
  source-bounded AC output in island mode, finiteness — asserted across a
  5,832-combination scenario sweep and two 2-day soaks. Mutation-validated:
  disabling the island guard fails the checker.
- 5 new pause/island regression tests (pause→grid redirection in both
  directions, island idle/derated/paused battery), 517 total.

## [0.17.8] - 2026-08-28

### Fixed

- HR 1109 (`tph_battery_soc_reserve` — the three-phase mirror of HR 110 per
  the givenergy-modbus manifest) was previously routed through the schedule
  write path but never consumed by `Schedule::apply_modbus_updates`, so a
  three-phase client writing the SoC reserve saw an acknowledged write with
  no state change. Now routed to `SetMinSoc` alongside HR 110 in both
  binaries; 1109 removed from the schedule register list.
- HR 2062-2070 (EMS export slots 1/2/3) were modelled, projected, and honoured
  by `ScheduleEngine`, but the write path never applied them and no raw
  preservation existed, so an EMS client configuring export windows got an
  acked write that did nothing and the read-back showed defaults. The apply
  path now consumes them with the same hhmm parsing and -1 sentinel as the
  other slot families; the time registers are in `is_schedule_time_register`
  for uniform later-firmware validation; the projection uses `raw_time_or`
  so accepted-but-unusual values (e.g. 1560 with minutes=60) round-trip
  exactly.
- The export-window gate in `ScheduleEngine` now activates either via the
  explicit `enable_export_schedule` flag OR when any export slot is
  configured via Modbus, matching upstream where the slots are active by
  being present (no separate enable register exists in the EMS allowlist).

### Dependencies

- Rust: `plist` 1.9.0 → 1.10.0 pulls `quick-xml` 0.39.4 → 0.41.0, fixing
  RUSTSEC-2026-0194 (quadratic duplicate-attribute check, DoS) and
  RUSTSEC-2026-0195 (unbounded `NsReader` namespace allocation, DoS). Both
  high-severity; `cargo audit` now reports 0 vulnerabilities.
- npm: `npm audit fix` clears two high-severity postcss advisories in the
  ui toolchain.
- Dependabot alert for `glib` 0.18.5 (RUSTSEC-2024-0429, medium,
  `glib::VariantStrIter` unsoundness) is **dismissed with justification**:
  the vulnerable API requires `glib::Variant::iter()` which sim-tauri never
  calls; the only `glib` use is transitive via the Tauri/GTK3 stack for
  windowing/webview, neither of which exposes untrusted GLib variants to
  the simulator. Bumping glib requires a GTK3→GTK4 migration (Tauri 2.x
  is locked to gtk 0.18; out of scope for this release).

### Tests

- 6 new regression tests covering the slot-logic fixes (tauri routing,
  sim-api routing, sim-models apply path + raw preservation, sim-registers
  projection round-trip, sim-core export-window activation). 523 total.
- Total suite: 523 passed (up from 517 at the 0.17.7 release).

### Docs & tooling

- TDD workflow codified in `AGENTS.md`; standard release procedure documented
  (pre-flight checks, scenario + GUI regression, version-sync list, changelog
  roll-up, annotated tag, approval-gated push).
- Repo-wide markdownlint config (`.markdownlint.jsonc`) with rationale for
  every relaxation; all 29 markdown files cleaned and enforced in CI.
- `crates/sim-tauri/tauri.conf.json` version re-synced with the workspace
  version (was stale at 0.17.5 after the 0.17.6 bump).

### Changed — inverter identity & classification overhaul

Fixed a family of inverter mis-identifications discovered by cross-referencing
the authoritative GivEnergy `app_4.0.7_inventory.json`, `_DTC_RATED_POWER`,
and `givenergy-modbus` `manifest.py` capability tables. The inverter
catalogue (DTC, AC/battery power limits, DSP firmware, three-phase / HV /
AC-coupled classification) is now centralized in `sim-models`
(`inverter_dtc_for`, `max_ac_watts_for`, `max_batt_w_for_inverter`,
`dsp_firmware_for_inverter`, `is_three_phase_inverter_type`,
`is_hv_inverter_type`, `is_ac_coupled_inverter_type`); every other crate and
the JS frontend delegate to it, eliminating the per-crate match tables that
had drifted apart.

- **0x81xx reclassified** from single-phase "AIO" to three-phase HV Gen3
  hybrids (`AIO6kW/8kW/10kW` → `Gen3HvHybrid6kW/8kW/10kW`, DTC
  `GIV-HY-10.0-G3-HV`). They now serve the HR 1000-1124 / IR 1000-1413
  three-phase banks, use 76.8 V nominal battery voltage, 3 CT clamps, and the
  three-phase schedule/export-limit register set.
- **0x82xx** (`AIOHybrid*`, "All in One-HY") and **0x4101**
  (`AIOCommercial` → `CommercialAllInOne30kW`, 30 kW) and **0x6001**
  (`ACThreePhase` → `ACCoupledThreePhase6kW`) are likewise classified as
  three-phase per `manifest.py`.
- **0x2102 corrected**: was `Gen3Hybrid10kW` rated 10 kW — the inventory and
  `_DTC_RATED_POWER` both say it is a **4.6 kW** unit ("ALPS HY6.0k-GL/PZ8000
  4.6KW"). Renamed to `Polar4600` (4600 W AC). There is no single-phase 10 kW
  DTC. `Gen3Hybrid8kW` → `Polar8kW` (0x2106, 8 kW) and the Gen3 Plus lineup
  was relabelled to match ratings (`Gen3Plus6kW` 0x2201 → `Gen3Plus5kW`,
  `Gen3Plus6kW2` 0x2204 → `Gen3Plus6kW`).
- CT-clamp count (`meter_slaves_from_store`) now returns 3 for the 0x41/0x81/
  0x82 DTC families in addition to 0x40/0x60.
- `GridPortPowerFamily` (Rust + JS `gridPortPowerFamily` mirror) reclassified
  via the central three-phase predicate.
- `AllInOne` (0x8002) AC/battery limit corrected 6000 W → 3600 W
  (`_DTC_BATPOWER["8002"] = 3600`).

### Known follow-up (not in this release)

Upstream `givenergy-modbus` (e9def9e) renamed HR 1063 `p_export_limit`
(watts, max=6500) → `export_power_rate` (0–100 % of rated power, `C.deci`,
raw 0–1000), matching the v4.1.6 `BackflowPowerRateSet` name. The simulator
still models HR 1063 as watts × 10 for round-trip consistency; the three-phase
export-limit default stays at the 6500 W wire ceiling. Converting the
projection + Modbus write path to the rate-based model is tracked separately.

## [0.17.5] - 2026-07-16

### Changed

- **Later-firmware schedule time validation** — charge/discharge start and end
  registers accept and retain raw values from 0000 through 2399, including
  minute components 60-99. Values above 2399 are acknowledged but ignored,
  leaving the previously stored value unchanged.

## [0.17.4] - 2026-07-16

### Added

- **Grid Export Limit display** — the sidebar now shows the live export limit
  and explains the family-specific wire register: HR 102/26 for single-phase,
  HR 1063 for three-phase, and HR 2071 for EMS/Gateway. The GUI display is
  read-only; Modbus writes and backend commands remain available for clients
  that need a non-default limit.

- **Register projections** — three new register defs / projection branches
  in `sim-registers`:
  - `tph_hr_p_export_limit` (HR 1063, Holding, ReadWrite, ×0.1) for
    three-phase / HV / AIO, projected from `state.inverter.export_limit_w`.
  - `ems_export_power_limit` (HR 2071) now projected from the live
    `state.inverter.export_limit_w` instead of `schedule.export_power_limit_w`
    so user edits via the new control take effect immediately. The
    schedule engine still drives the value during export windows via
    `SetExportLimit` (unchanged). The schedule projection no longer
    overwrites HR 2071.
  - `modbus_address_to_command` (both `sim-tauri` and `sim-api`) now
    routes HR 102 → `SetExportLimit`, HR 1063 → `SetExportLimit(value / 10)`,
    and HR 2071 → `SetExportLimit(value)`, so a Modbus client write
    reaches the same state field as the GUI.
  - `set_grid_port_max_power` clamps per family: HR 1063 caps at 6500 W
    (givenergy-modbus `max=6500`); HR 2071 caps at 65535 W (16-bit u16
    register ceiling; givenergy-modbus does not constrain this register).
    The old single-clamp of 6500 W blocked EMS users from setting a
    reasonable high cap and produced a value/range mismatch in the GUI's
    help text. The helpers `GridPortPowerFamily::max_w` and
    `clamp_watts` carry the per-family limits and are unit-tested in
    `sim-tauri::commands::tests`.

### Changed

- **Schedule Modbus handling is centralized** in `sim-models`, removing the
  duplicated Tauri and CLI update paths. Schedule enable flags now gate the
  configured windows instead of being inferred from whether times are present.
- **Simulation accounting corrections** cover force-charge AC flow, island-mode
  surplus, PV1/PV2 override splitting, and seeded totals at high minimum SOC.
- **Shared inverter capability tables** now provide battery limits, AC limits,
  and DSP firmware defaults to both GUI and CLI paths.
- **Persistence/export writes are atomic**, and the HTTP bridge rejects
  oversized request bodies and arbitrary server-side scenario paths.
- **`is_schedule_register`** in `sim-tauri::commands` and `sim-api::main`
  no longer matches HR 2071. The schedule accumulator would otherwise
  race the new direct-projection path. The address mapping
  `2062..=2071` becomes `2062..=2070`.

- **`scripts/run-pi.sh`** — a launcher script that exports the WebKitGTK
  env vars (`WEBKIT_DISABLE_COMPOSITING_MODE=1`,
  `WEBKIT_DISABLE_DMABUF_RENDERER=1`) needed to work around the
  garbled-display issue seen when running the Tauri GUI on Raspberry Pi 4
  with Raspberry Pi OS (Debian trixie). The script accepts `cargo` as the
  first argument to launch `cargo tauri dev` with the same fixes, and a
  `GIVSIM_FORCE_GPU=1` opt-out for users who want GPU compositing back.
  Documented in the README under the "Raspberry Pi / Linux desktop"
  quick-start section.

### Fixed

- **Charge/discharge schedule enable registers (issue #2).** HR 96
  (`ENABLE_CHARGE`) and HR 59 (`ENABLE_DISCHARGE`) now toggle schedule execution
  without modifying HR 94-95 or HR 56-57. Disabled schedules remain disabled
  across subsequent projections, configured times survive disable/re-enable
  cycles, and arbitrary raw `u16` slot values are preserved exactly across
  ticks and save/load rather than normalized to `00:60`.
- **Partial battery-pause writes** to HR 318-320 preserve untouched live fields,
  so a mode-only write no longer clobbers the configured pause window.
- **Modbus register-range overflow validation** now rejects ranges beyond the
  16-bit address space while still allowing a one-register read at HR 65535.
- **Timed Discharge (HR 318-320 battery-pause slot) GUI.** Two display
  bugs:
  - `ScheduleDto::from_state` hard-coded the pause-slot fields
    (`battery_pause_mode` / `pause_slot_start` / `pause_slot_end`) to the
    disabled sentinels (0 / 60 / 60), so Modbus writes to HR 318-320 never
    surfaced in the GUI even though `PlantState` was updated correctly.
    The DTO now reads them from the live state, so a client write is
    visible after the next refresh.
  - The schedule card (renamed **"Pause Slot" → "Timed Discharge"**) had
    an inverted visibility rule — it appeared for everything *except*
    AC-coupled inverters. It now renders only for inverter families that
    actually serve the HR 318-320 block: AC-coupled (0x3001/0x3002),
    AC three-phase (0x60xx), residential All-in-One (0x80xx), **and the
    Gen3 Hybrid (0x2001 with ARM FW 3xx)** — confirmed by reading the raw
    HR registers on a physical Gen3 Hybrid (FW 318) after toggling the
    portal's Timed Discharge preset, and consistent with givenergy-modbus,
    which declares `battery_pause_mode` (HR 318) in the single-phase
    inverter getter. Gen1 (0x2001, FW 2xx) and Gen2 (0x2001, FW 8xx)
    stay hidden pending confirmation; three-phase/HV register-bank
    families (40xx/41xx/81xx/82xx) and others are hidden. Covered by new
    Rust unit tests (`ScheduleDto` pause slot) and 13 Playwright tests
    across inverter families.

## [0.14.4] - 2026-06-06

### Added

- **Three-phase force charge/discharge registers now correct**: HR 1122
  (`FORCE_DISCHARGE_ENABLE`) and HR 1123 (`FORCE_CHARGE_ENABLE`) now set
  inverter mode to `ForceDischarge`/`ForceCharge` instead of being conflated
  with the scheduled charge/discharge flags. HR 1112 (`AC_CHARGE_ENABLE`)
  continues to control scheduled AC charging. Updated register projection
  to reflect inverter mode state.
- **Missing three-phase energy total (lifetime) registers**: Added 30 new
  RegisterDef entries for the three-phase IR 1360-1413 energy block:
  `e_inverter_out_today`/`total` (IR 1360-1363),
  `e_pv1_total` (IR 1368-1369), `e_pv2_total` (IR 1372-1373),
  `e_pv_total` (IR 1374-1375), `e_ac_charge_today`/`total` (IR 1376-1379),
  `e_import_total` (IR 1382-1383), `e_export_total` (IR 1386-1387),
  `e_battery_discharge_total` (IR 1390-1391),
  `e_battery_charge_total` (IR 1394-1395),
  `e_load_total` (IR 1398-1399),
  `e_export2_today`/`total` (IR 1400-1403),
  `e_pv_today` (IR 1412-1413).
  All project from the same cumulative EnergyTotals bucket (the simulator
  has no separate daily-reset counter).

### Fixed

- **Three-phase force charge/discharge register routing**: HR 1122 and
  HR 1123 are no longer treated as schedule registers in the Modbus write
  drain loop. They are now handled by `modbus_address_to_command` in both
  the Tauri and CLI code paths, enqueuing `SetInverterMode(ForceDischarge)`
  / `SetInverterMode(ForceCharge)`. Register projection reads inverter mode
  to set `tph_force_discharge_enable` / `tph_force_charge_enable`.

### Tests

- Updated `threephase_11kw_publishes_live_data_on_tph_input_registers` to
  verify all new energy total registers.
- 245 total (unchanged).

## [0.14.3] - 2026-06-06

### Changed

- **Battery C-rate raised from 0.3C to 0.7C**: The 0.3C continuous-current
  cap was strangling normal configurations — e.g. a 9.5 kWh battery on a
  Gen3 hybrid (0x2001, 3600 W inverter cap) was clamped to ~2850 W
  instead of the inverter's full 3600 W. 0.7C is realistic for LFP
  modules and lets every battery ≥ 5.2 kWh hit the inverter cap on a
  Gen3 hybrid. Updated in all five sites: `create_plant`, `set_battery_soh`,
  `SetBatterySoH` command handler, `BatteryEngine::update` scaling, and
  the `combo_*` test helper.

### Tests

- Updated `battery_engine_treats_100_percent_as_full_power_and_50_as_half_power`
  to use the new c-rate cap (7 kW at 10 kWh × 0.7C).
- 245 total (unchanged).

## [0.14.2] - 2026-06-05

### Added

- **Non-zero starter energy totals for testing**: New plants, saved-plant
  loads, and `giv-sim serve` now boot with small non-zero daily energy
  counters (PV today 8.5 kWh, grid import 1.5 kWh, grid export 2.5 kWh,
  battery charge 3.5 kWh, battery discharge 4.5 kWh, load consumption 6.5 kWh,
  AC charge 0.7 kWh). Lets external clients and tests read realistic values
  from all energy registers (single-phase IR 17/25/26/36/37/44 and the
  three-phase high IR 1366-1397 block) before a full day of simulation has
  run. Real simulated values still take precedence — the fixture only kicks
  in when every energy bucket is exactly zero.
- `EnergyTotals::non_zero_test_fixture()`, `is_all_zero()`, and
  `seed_for_testing_if_zero()` helpers in `sim-models`.

### Tests

- 245 total (244 → 245). New test
  `zero_energy_state_projects_fixture_energy_registers_for_all_inverter_types`
  exercises PV/grid/battery/load energy registers across 24 inverter types,
  including the three-phase high IR energy block.

## [0.14.1] - 2026-06-05

### Fixed

- **ACThreePhase nominal voltage** (HR 55): ACThreePhase (0x6001) now uses
  76.8V battery capacity voltage like other three-phase variants.
- **ACThreePhase ARM firmware** (HR 21, IR 1327): Now defaults to 612
  instead of falling through to the Gen3 hybrid default of 318.
- Three-phase `starts_with("ThreePhase")` guards also check
  `== "ACThreePhase"` for consistency.

### Tests

- 244 total (243 → 244).

This release adds the three-phase **Input Register** block (IR 1001-1413) so
clients can read PV, grid, battery, EPS, firmware and energy-total data from
the correct three-phase addresses. Also fixes the three-phase battery-capacity
nominal voltage and adds CT/meter import/export registers.

### Added

#### Three-phase Input Register block (IR 1001-1413)

3-phase clients read all live data from these high input-register addresses
rather than the single-phase IR 0-59 block:

- **PV**: IR 1001/1002 (voltage), 1009/1010 (current), 1017-1020
  (power, uint32 ×0.1W) — mirrors single-phase IR 1/2/8/9/18/20
- **Grid**: IR 1061-1063 (per-phase voltage 240V), 1064-1066
  (per-phase current), 1067 (frequency), 1068 (power factor),
  1069-1070 (inverter output, int32 ×0.1W), 1073-1074 (apparent power),
  1075 (system mode), 1076 (status)
- **CT / Meter power** (IR 1079-1080 import, 1081-1082 export,
  1240-1241 export alt, 1244-1245 second meter) — positive-only uint32
  split by direction, mirroring single-phase's signed IR 30
- **Load**: IR 1083-1085 (per-phase, each ⅓ of demand), 1089-1090 (total,
  uint32 ×0.1W)
- **Battery**: IR 1124 (DC status), 1128 (inverter temperature),
  1131 (BMS voltage), 1132 (SoC), 1136-1137 (discharge power),
  1138-1139 (charge power), 1140 (battery current)
- **EPS**: IR 1180 (nominal frequency), 1181-1183 (per-phase output
  voltage) — all 0 when EPS inactive
- **Firmware**: IR 1325-1326 (DSP version), 1327 (ARM version) — mirrors
  HR 19/21
- **Energy totals**: IR 1366-1367 (PV1 today), 1370-1371 (PV2 today),
  1380-1381 (import today), 1384-1385 (export today),
  1388-1389 (battery discharge today), 1392-1393 (battery charge today),
  1396-1397 (load today) — all uint32 ×0.1kWh

#### Three-phase register catalogue

- 56 new `RegisterDef` entries covering the IR 1001-1413 three-phase block

### Fixed (three-phase)

- **HR 55 battery capacity Ah**: the `ThreePhase8kW`/`10kW`/`11kW` variants
  now use 76.8V nominal voltage (was falling through to 51.2V single-phase
  default, giving a 50% over-count that could trigger BMS alarms).
  Uses `starts_with("ThreePhase")` guard.

### Tests (three-phase)

- 8 new tests (235 → 243 total): three-phase DTC, phase-count byte, 76.8V
  battery capacity, HR 1108/1110 limit mirrors, HR 1113-1121 schedule
  mirrors, HR 1111 charge-target mirror, comprehensive live-data register
  projection, CT import/export sign convention.

## [0.13.0] - 2026-06-05

This release broadens upstream register coverage (mapped against
`givenergy-modbus`, `giv_tcp`, and `givenergy-local`), corrects the
HR111/HR112 battery power-limit semantics, and adds the missing
register mirrors that 3-phase clients read for the same fields.

### Added

#### Register catalogue

- ~190 additional register definitions across Input / Holding /
  3-phase / High-Energy / Metering address spaces, including:
  - PV totals, alt-format energy registers, combined-generation counters
  - Inverter input/output, charger temperature, EPS voltage & frequency
  - Work-time counter (IR 47-48) projected from a new
    `InverterState.work_time_hours` runtime field that ticks forward
    every simulation step
  - Fault code (IR 39-40) driven by `state.active_faults`
  - Load demand (IR 42), AC power (IR 24/43), alt battery throughput
    registers (IR 180-183, 247-248)
  - High-Energy alt holding block (HR 4107-4142) for solar peak,
    battery charge/discharge, export totals
  - 3-phase metering registers (HR 1000-1099) — voltages, currents,
    active/reactive/apparent power per phase and total
- **HR199** `enable_inverter_parallel_mode` — modelled end-to-end:
  new `Command::SetEnableInverterParallelMode`, new
  `PlantState.enable_inverter_parallel_mode`, projection and Modbus
  write routing (Tauri + CLI)
- **BMS extension registers** (IR 90, 94, 101-102, 115) — charge
  status byte, warning code, design-capacity mirror, USB-inserted
  flag — all projected from `BatteryState`
- **DTC aliases** for `ThreePhase8kW/10kW/11kW`, `ACThreePhase`, plus
  Polar / Plus variants where previously missing

#### UI

- "Reserve" label renamed to **"Minimum SOC"** in the Limits & Control
  card
- New read-only rows in Limits & Control:
  - **Charge Power Limit** (% of max)
  - **Discharge Power Limit** (% of max)
  - **Inverter Max Output** (W)
- New `PlantStateDto` fields feed the new rows:
  `inverter_max_output_w`, `charge_power_limit_percent`,
  `discharge_power_limit_percent`

### Changed

#### Battery power-limit semantics

- **HR111 / HR112 now use 0-100% where 100 = full power.**
  Previously the simulator treated them as 0-50 with 50 as full
  power, which contradicted the UI labels and led to clients
  under-charging / under-discharging after a fresh boot.
  - `PlantState::new()` / `with_battery_count()` defaults are now
    `100.0` (was `50.0`)
  - Serde default for old persisted state is also `100.0`
  - `Command::SetBatteryChargeLimit` / `SetBatteryDischargeLimit`
    clamp to `0..=100` (was `0..=50`)
  - `BatteryEngine` scaling divides by `100.0` (was `50.0`)
- **HR313 / HR314 (AC-coupled) and HR1108 / HR1110 (3-phase) battery
  limit mirrors** now project from the same source field as HR111/112.
  Previously these catalogue entries had no projection rule, so
  3-phase clients reading them saw `0%` and refused to charge or
  discharge at full power.

#### DTO defensive defaulting

- `PlantStateDto` reports charge / discharge power limits as `100%`
  when the underlying state value is `<= 0.0` — protects against stale
  persisted state or transient zero values surfacing in the UI as
  `0%`.
- Frontend `pctOrDefault()` does the same guard for missing / null /
  non-positive payloads.

### Tests

- 12 new tests covering the changes above (223 → 235 total):
  - `sim-core`: defaults at 100%, command clamping, scaling at 100%
    vs 50%, work-time tick increment, parallel-mode command
  - `sim-registers`: HR111/112/313/314/1108/1110 default to 100%,
    new IR projections (24/42/43/47/48/180-183/247-248/39-40),
    HR199 writable, HR4107-4142 alt block, BMS IR 90/94/101-102/115
  - `sim-tauri`: DTO exposes new fields, zero→100% fallback

## [0.12.0] - 2026-06-04

This release closes several gaps in the inverter identification protocol,
adds full DSP firmware reporting, polishes the schedule UI for the
10-slot EXTENDED_SLOTS inverters, and rounds out the GivEVC simulator
that shipped in 0.11.0.

### Added

#### Inverter identification & firmware

- **Gen2Hybrid** inverter type — DTC 0x2001 with ARM firmware 852
  (century 8), 5000W AC / 3600W battery limit. Matches the reference
  refinement logic in `givenergy-modbus` / `giv_tcp`.
- **DSP firmware reporting** (HR 19)
  - `InverterState.dsp_firmware_version` field (serde-defaulted for
    backward compatibility with existing save files)
  - Catalogue entry for HR 19 (read-only Holding register)
  - Live projection from `state.inverter.dsp_firmware_version`
  - Per-inverter-type defaults: Gen1=110, Gen2=230, Gen3=449, Plus=510,
    AC=305, ThreePhase=612, AIO=1010
- **ARM firmware runtime override** (HR 21)
  - `InverterState.arm_firmware_version` (0 = use type default)
  - When non-zero, takes precedence over the per-type century default,
    letting you flip Gen1/Gen2/Gen3 identification against the shared
    0x2001 family DTC at runtime
- **Runtime DSP firmware override** via `set_dsp_firmware(version)`
- **Runtime ARM firmware override** via `set_arm_firmware(version)`
- Firmware info shown live in the GUI 'Limits & Control' card with
  ARM century hint (e.g. "ARM FW: 352 (century 3)")
- Firmware override inputs in the sidebar (ARM FW / DSP FW + Set buttons)

#### Schedule display

- All 10 charge + discharge slots now rendered inline for inverters that
  support EXTENDED_SLOTS (Gen3Hybrid, Gen2Hybrid, Plus, AllInOne, AIO,
  Polar, ThreePhase). Gen1Hybrid and AC-coupled still show 2 slots only.
- Slots 3–10 rendered as color-coded mini-cards with green (charge) /
  orange (discharge) left borders, grouped under labelled headers in a
  4-column grid
- Disabled slots (HHMM 60/60 sentinel) rendered at 35% opacity with an
  empty dot (◯); active slots get a filled dot (●) at full opacity
- Legend in section header: "◯ disabled  ● active"
- Global `enable_charge` / `enable_discharge` flags surfaced as coloured
  badges in the Limits & Control card instead of being incorrectly shown
  as "enabled" on every slot card

### Changed

#### 0x2001 is now a family code (was Gen3-specific)

Per upstream `givenergy-modbus` / `giv_tcp`, the actual generation is
decided by `HR(21) / 100` (the "century"):

| Century (HR(21)/100) | Detected as |
|---|---|
| 2 (200-299) | Gen1Hybrid |
| 3 (300-399) | Gen3Hybrid |
| 4-7 | Gen1Hybrid (default) |
| 8-9 (800-999) | Gen2Hybrid |

- Gen1Hybrid (was 0x1001) → 0x2001 with arm_fw 252 (century 2)
- Gen2Hybrid (new) → 0x2001 with arm_fw 852 (century 8)
- Gen3Hybrid → 0x2001 with arm_fw 352 (century 3)
- Gen3 Plus variants → arm_fw 452 (century 4)

Frontend dropdown labels updated to show the FW century, e.g.
"Gen 2 Hybrid (0x2001, FW 8xx)".

#### Schedule card per-slot state

Slot cards used to share a single `enable_charge` / `enable_discharge`
flag, so writing any charge slot made BOTH slot 1 and slot 2 display as
enabled. Each card now derives state purely from its own window
(● Active / ◯ Idle).

### Fixed

- Slot 3–10 Modbus write routing — HR 246–269 (charge) and HR 276–299
  (discharge) writes are now translated into the Schedule struct fields,
  matching the EXTENDED_SLOTS layout. Previously only the projection was
  correct; client writes were silently dropped.
- All three slot maps now align with `givenergy-modbus` upstream:
  - SINGLE_PHASE: charge (94,95),(31,32); discharge (56,57),(44,45)
  - EXTENDED: adds (246,247)...(267,268) and (276,277)...(297,298)
  - THREE_PHASE: slots 1–2 at HR 1113–1121, slots 3–10 reuse EXTENDED

### Tests

- `slot_3_triggers_charge_during_window`
- `slot_10_triggers_discharge_during_window`
- `gen2_hybrid_shares_family_dtc_but_reports_century_8_firmware`
- `dsp_firmware_projects_from_inverter_state`
- `arm_firmware_override_takes_precedence_over_type_default`
- `arm_firmware_falls_back_to_type_default_when_zero`
- Total: **223 tests** (was 217)

## [0.11.0] - 2026-06-04

### Added

- **GivEVC (Electric Vehicle Charger) simulation** — full wallbox simulator
  - `EvcState` struct (enabled, charging_state, cable_status, error_code,
    active_power_w, L1/L2/L3 currents, charge_current_setting, charge_control,
    charging_mode, energy_kwh)
  - `EvcEngine` device model — simulates charging state machine, draws from grid
  - **Standard Modbus TCP server** on port 8898 (not proprietary framing)
    - FC 0x03 (read HR), 0x06 (write single), 0x10 (write multiple)
    - Serves HR 0-119 for the EVC wallbox
  - 6 new Tauri commands: `set_evc_enabled`, `set_evc_charge_control`,
    `set_evc_charge_current`, `set_evc_charging_mode`, `set_evc_cable_status`,
    `get_evc_state`
  - EVC control card in frontend (Enable/Plug/Start/Stop/Mode/Amps)
- **Slot 3-10 Modbus write routing** — HR 246-269 (charge) and HR 276-299
  (discharge) writes are now translated into the Schedule struct fields,
  matching the EXTENDED_SLOTS layout from `givenergy-modbus`

### Fixed

- Slot 3-10 schedule accumulator gap — writes to HR 246-299 were not being
  applied to the schedule (only projection was correct)
- All three slot maps align with `givenergy-modbus` upstream:
  - SINGLE_PHASE_SLOTS: charge (94,95),(31,32); discharge (56,57),(44,45)
  - EXTENDED_SLOTS: adds (246,247)...(267,268) and (276,277)...(297,298)
  - THREE_PHASE_SLOTS: slots 1-2 at HR 1113-1121, slots 3-10 reuse EXTENDED

### Tests

- New `slot_3_triggers_charge_during_window` test
- New `slot_10_triggers_discharge_during_window` test
- Total: 219 tests (was 217)

## [0.10.0] - 2026-06-04

### Added

- CT clamp meter simulation (IR 60-89) with per-phase V/I/P, totals, PF, frequency, energy
- Meter registers served on Modbus slave addresses 0x01-0x08
- MeterState struct derived from PlantState grid data
- 30 meter input register definitions in catalogue
- Export limit scheduling with 3 time windows (HR 2062-2071)
- Scenario fuzzer (proptest-based property testing)

### Fixed

- App renamed consistently to "GivEnergy Plant Simulator" across UI, CLI, and config
- Tauri config version synced (was stale at 0.6.0)
- Footer no longer shows stale hardcoded version
- cargo fmt + clippy clean

## [0.9.0] - 2026-06-03

### Added

- Extended charge/discharge slots 3-10 (HR 246-299) with per-slot target SOCs
  — Schedule model expanded; ScheduleEngine uses macro-driven 10-slot check
- 9 new inverter DTC variants: Gen3Plus (0x2201-2204), ThreePhase8/10kW
  (0x4002-4003), AIOHybrid (0x8201-8203) — all with correct power limits
- HR 166 (enable_rtc), 311 (export_priority), 317 (enable_eps) command routing
- Smart Load slots (HR 554-573) in register catalogue
- High registers (HR 4107-4114) in catalogue with projection

### Changed

- Register catalogue expanded from 177 to 249 entries (+72)
- is_schedule_register updated to cover HR 246-269 and 276-299
- Test count: 216

## [0.8.0] - 2026-06-03

### Added

- Heartbeat (main function 0x01) support in Modbus server — keeps client connections alive
- FC 0x16 (Read Meter Product Registers) support in Modbus server
- Battery pause mode enforcement — battery power zeroed during pause window when mode=1
- Battery charge/discharge limit enforcement (HR 111/112) scaled from 0-50 range
- `enable_charge_target` flag gates global charge target in ScheduleEngine
- New PlantState fields: `battery_discharge_min_power_reserve`, `enable_rtc`, `export_priority`, `enable_eps`
- New commands: `SetEnableRtc`, `SetBatteryDischargeMinPowerReserve`, `SetExportPriority`, `SetEnableEps`
- `scheduled_charge` / `scheduled_discharge` now excluded from JSON persistence (`#[serde(skip)]`)
- AC-coupled inverter detection — discharge slots, pause slot, and charge slot 2 hidden in GUI and disabled in engine
- `project_schedule_for()` method accepting inverter type for AC-coupled-aware register projection
- `apply_schedule_updates()` helper shared between `run_scenario` and `serve_config`

### Fixed

- `create_plant` now resets stored schedule to default — old schedule no longer leaks from previous session
- `serve_config` now passes and updates shared battery state vector — BMS registers read real data
- Pause slot writes (HR 319-320) routed to `SetBatteryPause` in both Tauri drain loops
- BMS reads return battery state in `serve_config` mode (was always empty Vec)
- HR 114 (`battery_discharge_min_power_reserve`) projects from correct PlantState field
- HR 166, 311, 317 added to catalogue with projection
- Duplicate HR 166 catalogue entry removed
- `ScheduleDto::from_state` HHMM conversion now matches register projector — 0.0 → disabled (60)
- `enable_charge`/`enable_discharge` in DTO correctly computed: requires `start > 0.0` to be active
- `run_scenario` now runs a ScheduleEngine and accumulates Modbus schedule writes
- Test count: 216

## [0.7.1] - 2026-06-03

### Added

- Gen 1 Hybrid inverter type (0x1001, 2500W battery limit)
- Dual PV array support with 45/55 power split
- PV2 peak capacity configurable in plant creation
- 12 inverter types with correct datasheet battery limits
- SOH adjustment recalculates charge/discharge limits
- Time sync accumulator for HR 35-40 across drain cycles
- Solar override applies before night check

### Fixed

- Battery charge/discharge capped by inverter max AC power in all modes
- PV2 voltage register (IR 2) returns 350V when PV2 configured
- All clippy warnings resolved (zero warnings from `cargo clippy --all-targets`)
- All formatting issues resolved (`cargo fmt --check` clean)
- Inverter dropdown and presets ordered by DTC hex value

### Changed

- `SolarState` split into `pv1_w` / `pv2_w` (generation_w = total)
- CI pipeline clippy filter improved
- Test count: 211

## [0.7.0]

- Dual PV array support — PV1 and PV2 modelled as independent arrays with 45/55 power split
- PV2 peak capacity configurable in plant creation dialog (0 = disabled)
- Solar override now applies before night check, respecting array split
- Inverter throughput limits corrected for all 12 inverter types per official datasheets
- Gen 1 Hybrid added with 2500W battery charge/discharge limit
- Battery charge/discharge rates capped by inverter max AC power across all modes
- SOH adjustment recalculates battery charge/discharge limits
- Time sync from Modbus client now processed correctly across drain cycles
- Deterministic tick-loop simulation engine with pluggable device models
- Solar PV generation with sinusoidal irradiance, latitude/day-of-year, weather modifiers
- Battery SOC tracking, C-rate limits, charge/discharge efficiency (95%), thermal model with derating
- Inverter with 5 priority modes: Normal, Eco, Force Charge, Force Discharge, Export Limit
- Load profiles: Minimal, Family, EV, HeatPump, Custom
- Multi-battery support (1–3 modules) with even power distribution
- Timed charge/discharge schedules with SOC targets and midnight-wrapping
- Manual solar and load overrides for testing specific scenarios
- Battery SOH (state of health) — degrades with cycling, reduces effective capacity, adjustable per module
- Inverter DC power cap — battery charge/discharge limited by inverter type (Gen3 Hybrid 5 kW, AC Coupled 3 kW)
- Energy totals tracking — cumulative import, export, charge, discharge, solar, consumption kWh
- Fault injection — grid loss, inverter trip, battery over-temperature
- Save/load plant state to JSON with full roundtrip persistence

### Modbus Protocol

- GivEnergy proprietary Modbus TCP server — data-adapter framing (not standard Modbus)
- Read Input Registers (fn 0x04) and Read Holding Registers (fn 0x03)
- Write Single Register (fn 0x06) with command dispatch
- 75+ register catalogue: live readings (0–59), configuration (0–320), internal state (100–705)
- Proper TCP buffering with MBAP length framing
- Register projection from simulation state — registers update every tick

### GUI (Tauri v2)

- Desktop app with real-time dashboard
- Energy flow diagram, battery SOC gauge, power timeline chart, cumulative kWh cards
- Sidebar controls: inverter type, battery module count/capacity/SOH, inverter mode, weather, tick speed, solar/load overrides
- Start/pause/reset simulation controls
- Fault injection and clear buttons
- Battery module capacity dropdowns with float-precision matching
- SOH slider per module (50–100%)
- Save/load plant state buttons
- State sync on load only (doesn't overwrite user input during simulation)

### Headless CLI

- `giv-sim run scenario.yaml` with Modbus server support
- `--battery-count`, `--modbus`, `--output` flags
- Multi-day scenarios with `days: N`
- Exit code 1 on assertion failure (CI-friendly)

### Scenario DSL

- YAML event timeline with timed solar, load, mode, weather, fault events
- 13 assertion types for automated validation
- Multi-day support with daily event repetition

### Testing

- 215 tests across all crates
- Modbus integration tests covering GivEnergy protocol framing
- Persistence serialization tests
- Playwright GUI test scaffolding

### Output Formats

- JSON Lines recording (every tick)
- CSV energy export
- JUnit XML for CI
- JSON summary report

### Examples

- `basic_day.yaml`, `grid_outage.yaml`, `force_charge.yaml`, `weather_change.yaml`, `two_day_clear.yaml`
