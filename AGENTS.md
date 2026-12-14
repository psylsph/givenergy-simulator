# Agent Guide — GivEnergy Plant Simulator

This file captures project conventions, gotchas, and workflow rules for AI coding agents.

## Golden Rule

**Always run `cargo fmt --check`, `cargo clippy --all-targets`, AND `cargo test` before every commit and push.** Never commit with formatting diffs, linter warnings, or failing tests.

- `cargo fmt --all -- --check` — must be clean (no diff).
- `cargo clippy --all-targets` — must produce **zero** warnings.
- `cargo test` — must be green. The suite is fast (~3s, 500+ tests). Don't move on without green tests.

## Test-Driven Development (TDD)

**Always write the test first.** Every change — bug fix, new feature, new branch in existing
logic, new register, new command — starts with a failing test, then the implementation that
makes it pass. Never write code and "add tests later"; tests are part of the change.

1. **Red** — write a test that captures the desired behaviour and watch it fail (this proves
   the test actually exercises the change).
2. **Green** — write the minimal implementation that makes the test pass.
3. **Refactor** — clean up with tests green; re-run `cargo test` after each step.

Practical rules:

- A bug fix **must** include a regression test that fails on the old code and passes on the
  new code — validate the test itself by reverting the fix and watching it fail (see
  `sim-core/tests/power_balance_invariants.rs` for a checker whose sensitivity was proven
  exactly this way, by disabling the island guard under mutation).
- New behaviour without a test is an incomplete change — do not commit it.
- Cover the edge cases: boundary values, zero/idle states, midnight/wrap-around windows,
  empty collections, and failure paths.
- Where a change touches multiple layers (model, register store, DTO, physics, persistence),
  each layer gets coverage — see the 0.17.5 release notes for the expected pattern.
- Keep tests fast and deterministic: no real time, no network, no sleeps. The suite must
  stay in the ~3s range.

## External Communication

**Never post comments, close/reopen tickets, create releases, push commits/tags, or
otherwise communicate externally without the user's explicit permission for that
specific action.** Draft the proposed response or action locally and ask first.

## Workspace

```text
crates/
  sim-models/    — DeviceModel trait, PlantState (with solar_override/load_override), all sub-state types
  sim-core/      — SimulationEngine, Command enum (29 variants), all device model implementations
  sim-registers/ — RegisterDef, RegisterStore, RegisterSpace (Input/Holding), 500+ register catalogue
  sim-modbus/    — GivEnergy proprietary Modbus TCP server, CRC-16, transparent-message framing
  sim-scenarios/ — YAML DSL parser, assertion checking engine
  sim-faults/    — Fault definitions, FaultEngine device model
  sim-recording/ — JSON Lines recording, CSV export, JUnit XML, JSON report
  sim-storage/   — File I/O for recording load/save
  sim-api/       — Headless CLI binary (`giv-sim run`, `giv-sim replay`)
  sim-tauri/     — Tauri v2 desktop GUI (30 IPC commands, vanilla JS frontend)
ui/              — Web frontend (Vite + vanilla JS, served by Tauri on port 1420)
```

## Version

**0.19.0** — Battery Cutoff and the Gen 1 4xx reserve fault
(home-energy-manager #540): every discharge stops at the higher of the reserve
(HR 110) and the Battery Cutoff (HR 114, writes now routed and kept 0-100); a
Gen 1 on the original 4xx ARM line ignores the reserve and leaves HR 318 reads
unanswered; `simulate --arm-firmware`; the GUI Limits card shows the cutoff and
the floor in force. Also the GivTCP slot alignment (#519) and three-phase
export limit / signed temperatures (#520). 675 Rust + 5/5 scenarios + 51 GUI
green.

**0.18.11** — The Gateway bank matches a live Gateway
(home-energy-manager #456): one layout, version `GAAA0014` (IR(1603) = `0x0104`, digits as bytes,
never a layout selector), `uint32` totals high register first, AIO serials in
a five-register stride from IR 1841. `gateway_fw_version` and the V2 paths are
gone. 629 Rust + 5/5 scenarios green.

**0.18.10** — Battery serials are persisted per module (follow-up to
home-energy-manager #476). `BatteryState.serial` (`#[serde(default)]`) is assigned once
at user-facing plant creation (`create_plant`, Gateway stack included, and
`simulate`) from `new_plant_tag()`: `BAT` + random 5-char tag + module number.
A re-created plant or a second simulator gets new serials, and a module that
changes slot keeps its own. LV BMS, HV BMU and HR 8-12 all report it; an empty
serial (old saves, fixtures) falls back to the positional `BAT0000001` /
`BMU000118`. 631 Rust + 5/5 scenarios + 49 Playwright green.

**0.18.9** — Battery serials are fixed per module (home-energy-manager #476).
The LV BMS serial (IR 110-114) carried the SOC in hex, so each SOC change
read as a new battery in HEM's Battery Health; it is now `BAT{:07}` of the
module number. HR 8-12 (inverter's first-battery serial) now equals module
0's BMS serial instead of a hard-coded `BAT00001`. One `encode_serial_regs`
helper packs HR 8-12, the LV BMS and the HV BMU serials. Known limitation:
serials follow the module's slot and are the same on every plant (no
persisted per-battery serial yet). 622 Rust + 5/5 scenarios green.

**0.18.8** — A reserve above the SOC holds it instead of lifting it
(home-energy-manager pauses discharge with reserve = 100; the SOC used to
jump to 100%). `BatteryEngine` clamps to `[min(min_soc, soc), max(max_soc,
soc)]`, so a SOC outside its band stays put until charge or discharge moves it
back in, and a module pinned on its reserve (discharging) or limit (charging)
reports zero power, the grid covering the difference (skipped during the
slider's `manual_soc_hold_ticks`). The first `CalibrationEngine` tests landed:
the clamp change does not affect calibration. 600+ Rust + 5/5 scenarios green.

**0.18.7** — Battery pause (HR 318-320) per model, as GivTCP gives it
(home-energy-manager #433). One allowlist, `sim_models::pause_support`, now
decides who has the registers and is used by both the register store and
`BatteryEngine`, so a model cannot take the write and carry on charging. The
Polar, Gen 3 Plus, Gen 4, three-phase hybrids, EMS and PV models refuse
HR 318-320; the Gen 1 (ARM 187+) and single-phase AC (ARM 200+) take HR 318
alone and pause all day whatever window is left; the 0x2002/0x2003 hybrids
follow `resolve_model`'s firmware century. `sim_models::effective_arm_firmware`
is now the single source of the ARM firmware (HR 21, the GUI and the pause
rule). Known limitation: the HEM 0000-2359 window leaves 23:59 unpaused.
603+ Rust + 5/5 scenarios + 49 Playwright green.

**0.18.6** — GivTCP model contract sync with home-energy-manager v1.10.0 (#433
there). Test fixture only: HEM's `hem_deviations` for the Gen 1, Gen 2, Gen 3
and AC models are gone, and the simulator's copy is identical again. No
simulator behaviour changed.

**0.18.5** — `simulate` day-counter seed fix (home-energy-manager "No energy
recorded yet today"). The plant was seeded at midnight of `--date`, then the
first wall-clock-anchored tick jumped the clock to the host's date and the
`EnergyTracker` midnight rollover zeroed every `today_*` register. A new
`SimulateClock` (`sim-api`) builds the plant at the instant the anchor
projects and pins `--date` when given, so `--date` is honoured again in the
default mode (and is now optional: omitted = host date, or 2025-06-21 with
`--fast`). The host clock is read clear of midnight. `sim-core` pins the
tracker's rollover contract (fresh, same-date and `serve-config` restored
plants). 583 Rust + 5/5 scenarios green.

**0.18.4** — The Gen3 HV hybrids (`0x81xx`) and the AIO Hybrid (`0x82xx`) are
read and written single-phase, as GivTCP does (home-energy-manager #432):
slots at HR 94/95, 31/32, 56/57 and 44/45 with `enable_charge` at HR 96, the
DC-hybrid HR 111/112 rate scale, and the three-phase HR 1000-1124 bank
refused. They report one CT clamp and keep the HV pack voltage curve. The
GivTCP contract copy drops their three-phase deviations. 571 Rust +
5/5 scenarios + 49 Playwright green.

**0.18.3** — Charge-slot hold and the AC Coupled's pause
(home-energy-manager #426). An enabled charge slot at its target SOC holds
the battery (`scheduled_hold`: no grid charging or discharging, grid covers
the house, solar surplus still charges). The AC Coupled takes HR 318 only
from ARM 200 and refuses HR 319/320; its pause mode applies all day
(AC Coupled and Mk2). `crates/sim-registers/tests/givtcp_contract.rs` holds
the models to an identical copy of HEM's GivTCP model contract. 568 Rust +
5/5 scenarios + 49 Playwright green.

**0.18.2** — Gateway fidelity (home-energy-manager #428). The Gateway keeps
its own copy of the schedule, enable flags, reserve, power rate, AC limits,
EPS and pause registers (`GATEWAY_OWN_HOLDING`): they read back what a
client wrote, or the defaults seen on hardware, and client writes to them
are ACKed but not forwarded to the plant (`forwards_to_plant`), as proven on
a real Gateway + AIO. IR 1616 `p_ac1` carries metered grid power. 558 Rust +
5/5 scenarios green.

**0.18.1** — Dependabot cleanup. `npm audit fix` for the ui toolchain:
`vite` 6.4.3 → 6.4.5 (dev-server security cluster: cross-origin script
execution GHSA-9jrq-w75r-8gcw, `server.fs.allow` bypass
GHSA-rq7h-c2jc-7f22, launch-editor advisories) and `source-map-js`
1.2.1 → 1.2.2 (event-loop DoS, GHSA-68fv-2mgg-jv7q — the new high alert
Dependabot raised against the default branch). Lockfile-only, within
the declared `^6.0.0` range; 549 Rust + 5/5 scenarios + 49 Playwright
re-run green.

**0.18.0** — Plant creation SoH consistency. One shared helper,
`BatteryState::apply_soh` (`sim-models`), now sets SoH and derives usable
capacity, throughput/cycle history and 0.7C power limits (capped at the
module's share of the inverter's **battery** rating) for every
plant-creation entry point — GUI `create_plant`, the Gateway AIO stack,
CLI `simulate` and the GUI SoH slider (`set_battery_soh`). Fixes a
family of "setting SOC seems to reset SoH" symptoms: `create_plant` used
to treat the default SoH of 100% as "no preference" and silently seed a
3-year-old pack (~80% SoH, ~990 cycles) while the sidebar showed 100%,
`set_battery_soh` capped per-module power by the AC rating and left
`cycle_count` stale, the Gateway stack and CLI `simulate` seeded
inconsistently sized/aged modules, and the sidebar wasn't re-synced
after Create Plant (it now full-syncs and sizes modules from rated
`nominal_capacity_kwh`, so a re-create no longer shrinks the pack). The
default plant is now **AC Coupled (0x3001) with 2 × 8.2 kWh** modules;
plant creation honours requested SoH (default 100% = new pack), and the
CLI gains `giv-sim simulate --battery-soh <percent>`. The
`PlantState::new` / `with_battery_count` constructors keep the 3-year
seed as the scenario-runner and test baseline. Also: `scripts/run-ci.sh`
output now lives under `target/ci-scenarios/` with per-scenario cleanup
on pass, and failed-scenario output is kept for triage. 29 new tests
(26 Rust + 3 Playwright); 549 Rust + 49 Playwright total.

**0.17.8** — Dependabot cleanup + slot-logic fixes. Bumps `plist` to clear
two high-severity RUSTSEC advisories in `quick-xml` (RUSTSEC-2026-0194/0195,
DoS) and `npm audit fix` for the ui toolchain; the remaining `glib`
unsoundness is **dismissed with justification** (the vulnerable API is
unreachable — sim-tauri never calls `glib::Variant::iter()` and the only
glib use is transitive via the Tauri/GTK3 stack). Two dropped-write bugs
in the slot pipeline: HR 1109 (`tph_battery_soc_reserve`, the three-phase
mirror of HR 110) now routes to `SetMinSoc`; HR 2062-2070 (EMS export
slots) now flow through `Schedule::apply_modbus_updates` with the same
hhmm parsing and raw preservation as the other slot families, and the
`ScheduleEngine` export gate activates when any export slot is configured
(matching upstream where the slots are active by being present). 6 new
regression tests; 523 total.

**0.17.7** — Island-mode grid reconciliation fix + conservation invariant
checker. `BatteryEngine::reconcile_ac_power_flow` no longer conjures phantom
grid import/export through a disconnected grid when the battery is idle,
paused, or curtailed: island surplus curtails, deficit sheds, grid stays at
exactly zero. New property-style checker (`sim-core/tests/power_balance_invariants.rs`)
asserts bus balance (connected), zero grid flow (island), and finiteness across
a 5,832-combination sweep + two 2-day soaks, mutation-validated. Also: TDD
workflow codified in this guide, repo-wide markdownlint config + cleanup,
markdownlint enforced in CI.

**0.17.6** — Inverter identity & classification overhaul. Fixed a family of
mis-identifications found by cross-referencing the GivEnergy
`app_4.0.7_inventory.json`, `_DTC_RATED_POWER`, and `givenergy-modbus`
`manifest.py`. The inverter catalogue (DTC, AC/battery limits, DSP firmware,
three-phase/HV/AC-coupled flags) is centralized in `sim-models`; all other
crates + the JS frontend delegate to it.

- **0x81xx** reclassified single-phase "AIO" → three-phase HV Gen3 hybrids
  (`AIO6/8/10kW` → `Gen3HvHybrid6/8/10kW`, `GIV-HY-10.0-G3-HV`). Now serves
  the HR 1000-1124 / IR 1000-1413 three-phase banks, 76.8 V nominal battery,
  3 CT clamps, three-phase schedule + export-limit registers.
- **0x82xx** (`AIOHybrid*`), **0x4101** (`AIOCommercial` →
  `CommercialAllInOne30kW`, 30 kW), **0x6001** (`ACThreePhase` →
  `ACCoupledThreePhase6kW`) likewise reclassified three-phase.
- **0x2102** corrected: was `Gen3Hybrid10kW` @ 10 kW — actually **4.6 kW**
  ("ALPS HY6.0k-GL/PZ8000 4.6KW"); renamed `Polar4600` (4600 W). No
  single-phase 10 kW DTC exists. `Gen3Hybrid8kW` → `Polar8kW` (0x2106, 8 kW);
  Gen3 Plus relabelled to ratings (`Gen3Plus6kW` 0x2201 → `Gen3Plus5kW`,
  `Gen3Plus6kW2` 0x2204 → `Gen3Plus6kW`).
- `AllInOne` (0x8002) limit 6000 W → 3600 W (`_DTC_BATPOWER`).
- `GridPortPowerFamily` (Rust + JS) + `meter_slaves_from_store` reclassified
  via the central predicates.
- Documented follow-up: upstream renamed HR 1063 `p_export_limit` (watts)
  → `export_power_rate` (0–100 %); simulator keeps watts×10 for now.

**0.17.1** — Timed Discharge (HR 318-320 battery-pause slot) GUI fixes.
The schedule card is renamed **"Pause Slot" → "Timed Discharge"** and two
bugs are fixed: (1) `ScheduleDto::from_state` hard-coded the pause-slot
fields to the disabled sentinels, so Modbus writes to HR 318-320 never
surfaced in the GUI even though `PlantState` was updated correctly — the
DTO now reads them from live state; (2) the card's visibility rule was
inverted, so it now renders only for the AC-output families that serve
the HR 318-320 block (AC-coupled 0x3001/0x3002, AC three-phase 0x60xx,
residential All-in-One 0x80xx) and is hidden for DC hybrids
(20xx/21xx/22xx) and three-phase/HV register-bank families
(40xx/41xx/81xx/82xx). Gen3 Hybrid (0x2001, ARM FW 3xx) is also visible
— confirmed against a physical inverter and givenergy-modbus, which
declares `battery_pause_mode` (HR 318) in the single-phase getter.
Gen1/Gen2 (0x2001, FW 2xx/8xx) stay hidden pending confirmation. Covered
by new Rust unit tests and 13 Playwright tests across inverter families.
See commit log for older changelogs.

**0.17.2** — Timed Discharge pause-window semantics fix. The `BatteryEngine`
pause evaluation only handled normal `[start, end)` windows; when the GivEnergy
portal writes "Timed Discharge" it sets `battery_pause_mode = 2` (PauseDischarge)
and writes the pause window as the **complement** of the desired discharge
slot, which wraps midnight (`start > end`, e.g. 03:00–04:00 discharge →
pause 04:00→03:00). The wrap-around case fell through to a dead `else { false }`
arm, so Timed Discharge had no effect. `sim-core` now honours both windows
(`hour >= start || hour < end` for the wrap case) and treats `start == end` as
disabled (covers our `60` sentinel and givenergy-modbus's `0`). Also fixed:
`modbus_address_to_command(318)` in both `sim-tauri` and `sim-api` returned a
`SetBatteryPause { start: 60, end: 60 }` that clobbered the window, and the
`sim-api` CLI path dropped HR 319/320 writes entirely — both now reconcile
318/319/320 into one `SetBatteryPause` preserving unwritten fields. Confirmed
against `britkat1980/giv_tcp` (`GivLUT.battery_pause_mode`, `baseinverter.py`
HR 318-320 = single `battery_pause_slot_1`). 8 new `sim-core` unit tests.

**0.17.3** — Inverter temperature override (GUI + CLI). Adds a way to pin
the inverter temperature, bypassing the `InverterEngine` thermal model —
useful for holding a fixed temperature to exercise derating / over-
temperature behaviour (e.g. hold 70 °C). New `InverterState.temperature_override:
Option<f64>` (serde `#[serde(default)]`, persists across save/load), driven by a
new `Command::SetInverterTemperature(Option<f64>)`. When `Some(t)` the
thermal model is skipped and `temperature_celsius` is held at `t` (clamped to
the model's [-10, 80] °C range); `None` restores the model. Exposed via:

- **GUI** — a new "Inv Temp °C" Set/Clear row in the sidebar (mirrors the
  ARM/DSP firmware overrides), the live temperature readout beside it, and a
  `🌡️` badge in the override indicator banner. New Tauri command
  `set_inverter_temperature` + REST bridge route (`POST /api/.../set_inverter_temperature`).
- **CLI** — `giv-sim simulate --inverter-temperature <°C>` (omit for the
  thermal model).

Not wired as a Modbus write: IR 41 (`ge_ir_inverter_temperature`) is
input/read-only on real hardware, so there is no HR write route (consistent
with the ARM/DSP firmware overrides). `PlantStateDto` now also exposes
`inverter_temperature_celsius` + `inverter_temperature_override`. 5 new
`sim-core` unit tests.

**0.17.4** — Schedule enable/register persistence fix (issue #2) plus the
validated accumulated WIP release. HR 96/59 now toggle execution without
clearing or implicitly re-enabling charge/discharge slots; exact raw `u16`
time values survive projection and persistence. Schedule write handling is
centralized in `sim-models`. Also includes atomic persistence/export writes,
HTTP request hardening, partial HR 318-320 reconciliation, shared inverter
capability tables, Modbus range-overflow validation, simulation accounting
corrections, and refreshed Playwright coverage.

**0.17.5** — Later-firmware schedule time validation. Charge/discharge time
registers accept raw values from 0000 through 2399 (including minute fields
60-99). Values above 2399 are acknowledged but ignored, retaining the previous
stored value. Covered at the model, register-store, integration, DTO, physics,
and persistence layers.

## Common Gotchas

### GivEnergy Modbus protocol is NOT standard Modbus TCP

The Wi-Fi dongle wraps all frames in a proprietary envelope:

```text
Bytes 0-1:   Transaction ID      — fixed 0x5959
Bytes 2-3:   Protocol ID         — fixed 0x0001
Bytes 4-5:   Length               — bytes after this field
Byte  6:     Unit ID              — fixed 0x01
Byte  7:     Function ID          — 0x02 (transparent message)
Bytes 8-17:  Data-adapter serial  — 10 bytes, Latin-1, space-padded
Bytes 18-25: Padding              — big-endian u64 value 8
Byte  26:    Slave address        — 0x32 (reads), 0x11 (writes)
Byte  27:    Inner function code  — 0x03/0x04 (read), 0x06 (write)
Bytes 28+:   Inner payload
Last 2 bytes: CRC-16/Modbus over bytes 26+
```

Reference: `givenergy-local` project's `src-tauri/src/modbus/framer.rs`.

### Read response payload format

The server must prepend the 10-byte inverter serial to the response payload:

```text
serial(10) + base_register(2) + register_count(2) + data(N×2)
```

The client parses this as: skip 10 bytes, read start/count, then register values.
Write responses follow the same pattern: `serial(10) + register(2) + value(2)`.

### Input vs Holding register spaces

Input registers (fn 0x04) and holding registers (fn 0x03) share addresses 0-119.
They are stored in separate internal ranges:

- Input: key = address (0-9999)
- Holding: key = address + 10000 (10000-19999)
Always use `store.read_by_space(addr, RegisterSpace::Input)` for IR and
`store.read_by_space(addr, RegisterSpace::Holding)` for HR.
`store.read(addr)` tries holding first, then input — use only for backward-compat.

### Battery power sign convention

Internal convention: `total_battery_power_kw` positive = charging.
GivEnergy wire convention: raw positive = discharging.
The register projection **negates** the value for IR 52 (battery power) and IR 51 (battery current).
The client decodes: `battery_power = -signed(raw)`, converting back to positive=charging.

### Battery protocol: LV packs vs HV cluster

There are **two distinct** battery wire protocols. Which one a client uses is decided
by the inverter DTC (family 4 = three-phase, 8 = All-in-One → HV; families 2/3 → LV).
The simulator serves **both** unconditionally; the client only probes the path that
matches the inverter's DTC.

**LV BMS protocol** (single packs, e.g. Gen1/Gen2/Gen3 hybrids):

- Slave `0x32`–`0x37`: one slave per battery module, IR 60–119 each.
- `project_battery_bms(battery, idx)` — 16 cells, validity via SOC.

**HV cluster protocol** (GIV-BAT-HV modular stacks, ThreePhase/AllInOne):
Discovered via a 3-step chain (matches `givenergy-modbus` client.py and giv_tcp
commands.refresh_plant_data):

1. Slave `0xA0` (BMS), IR(60,5) → IR(61) = number of BCUs.
2. Slave `0x70+i` (BCU), IR(60,60) → cluster data; IR(64) = modules; validity via
   `pack_software_version` (IR 60–63) decoding to a non-blank string (gateway_version
   converter).
3. Slave `0x50+m` (BMU), IR(60,60) → per-module 24 cells + serial; validity via
   `serial_number` (IR 114–118) decoding to a non-blank string.

**Per-module SoC is NOT exposed on the HV wire.** BMU data is cells
(IR 60–83, milli V) + temperatures (IR 90–113, deci °C) + serial (IR 114–118) only —
confirmed against both `givenergy-modbus` (model/hv_bcu.py `Bmu`) and giv_tcp
(model/hvbmu.py, read.py). SoC is **cluster-wide only**, packed at BCU IR(80) as
`duint8`: high byte = `battery_soc_max`, low byte = `battery_soc_min` across the
stack. `project_battery_bmu` correctly omits SoC; `project_battery_bcu` emits
IR(80) as the sole SoC signal.

Single-stack model: **1 BMS → 1 BCU → N BMUs** (N = `batteries.len()`), matching the
GIV-BAT-HV datasheet systems (1–6 × GIV-BAT-3.4-HV). A 5-module stack (GIV-BAT-17.0-HV)
needs 1 BCU + 5 BMU = **6 IR(60,60) reads per cycle**. Projectors:
`project_battery_bms_discovery`, `project_battery_bcu`, `project_battery_bmu`.

If battery data comes back empty for an HV inverter, the cluster path (not the LV
`0x32` path) is what needs serving — this was the original gap.

### Battery serials are persisted per module

`BatteryState.serial` is the module's identity on the wire (LV BMS IR
110-114, HV BMU IR 114-118, and module 0's at HR 8-12); clients key battery
history by it. User-facing plant creation (`create_plant`, `simulate`) calls
`assign_battery_serials(new_plant_tag())` once, giving `BAT` + 5-char plant
tag + module number. Never derive it from live state (SOC, slot): that made
HEM grow a Battery Health line per serial (#476). Empty = unassigned (old
saves, `PlantState::new` / `with_battery_count` fixtures): the projectors fall
back to the positional `BAT0000001` / `BMU000118`. Tests that need a known
serial pass an explicit tag.

### State sync pattern

`PlantState.battery` (singular) is a convenience field for `batteries[0]`.
Setting `state.battery` directly requires calling `state.sync_vec_from_battery()`.
Setting `state.batteries[i]` directly requires calling `state.sync_battery_from_vec()`.

### Energy totals are DAILY (midnight reset)

`PlantState.energy_totals` buckets (solar/import/export/charge/discharge/load/ac_charge)
are treated as **today** registers. `EnergyTracker` (last device in the update
order) accumulates `power × dt` each tick and **zeros every bucket at the first
tick of a new calendar day**, tracking `last_reset_date`. The first tick after
construction only records the date (no reset) so a plant restored from disk
keeps its totals.

**Plant-creation seed**: `create_plant` (Tauri) and `simulate` (CLI) call
`sim_core::seed_energy_totals_for_time_of_day(now, …)` at the moment a brand-new
plant is built, populating `energy_totals` with realistic values for the elapsed
portion of today so the IR/HR "energy today" registers don't read zero until
the engine has run long enough to climb from zero. The seeder:

- integrates the closed-form solar model from sunrise to `now`,
- integrates the piecewise-linear load profile from 00:00 to `now`,
- replays the inverter `normal_priority` rules per minute from a neutral 50% SoC,
- adds a single bookkeeping entry for the overnight grid-import that brought
  the bank from `min_soc` to 50% (omitted at exactly 00:00).

Callers must construct the `EnergyTracker` with
`EnergyTracker::new().with_last_reset_date(now.date())` so the engine doesn't
clobber the seed on its first tick (it takes the same-day no-op arm instead
of the first-tick record arm). The midnight rollover continues to work normally.

Do **not** seed at any other call site: `run_scenario`, `replay_recording`,
`serve_config`, and `EnergyTracker::update` itself must leave totals alone.
`EnergyTotals::non_zero_test_fixture()` / `seed_for_testing_if_zero()` are
**test-only** helpers and must never be called from runtime paths.

Note: `IR 11-12` (single-phase `ge_ir_pv_total`) and `IR 1374-1375`
(three-phase `tph_ir_e_pv_total`) are **lifetime** solar registers. They
read from `energy_totals.solar_lifetime_kwh`, which is **never** reset at
midnight and is seeded to `SOLAR_LIFETIME_BASELINE_KWH` (12,345 kWh) at
plant creation. Other "total"/"lifetime"-suffixed registers (`IR 21-22`,
`IR 29`, the gateway aggregation bank `IR 1641-1655`) still reuse the daily
buckets and follow the midnight reset — converting those to true lifetime
is a follow-up change.

### Device update order (critical)

```text
Solar → Load → Inverter → Faults → Battery → EnergyTracker
```

When schedules are active: `ScheduleEngine → Solar → ...`
Never reorder this. BatteryEngine must see finalized power values.

### Manual overrides

`PlantState.solar_override: Option<f64>` and `load_override: Option<f64>`.
When `Some(w)`, the SolarEngine/LoadEngine uses the fixed value instead of computing.
Set to `None` to restore engine control. Commands: `SetSolarOverride`, `SetLoadOverride`.
Survive serialization via `#[serde(default)]`.

`InverterState.temperature_override: Option<f64>` works the same way for the
inverter thermal model: `Some(t)` pins `temperature_celsius` (clamped to
[-10, 80] °C) and skips the heat/cool integration; `None` restores it.
Command: `SetInverterTemperature`. GUI sidebar "Inv Temp" row + CLI
`--inverter-temperature`. Not Modbus-writable (IR 41 is read-only).

### Solar override applies before night check

Override is checked at the top of `SolarEngine::update()`, before the night-time zeroing.
This means `solar_override = Some(3000)` works at midnight.

### Dual PV arrays

When `PlantConfig.pv2_peak_watts > 0`, SolarEngine splits generation 45% PV1 / 55% PV2.
Override also splits 45/55. `SolarState` has `pv1_w` and `pv2_w` (generation_w = total).
PV2 voltage (IR 2) returns 350 V whenever `pv2_peak_watts > 0` so clients detect PV2.

### Inverter throughput caps

All inverter types have `max_ac_watts` and `max_batt_w` limits defined in
`crates/sim-tauri/src/commands.rs` (`max_batt_w` / `max_ac_watts` functions).
Battery charge/discharge in ALL modes is capped by both `inv_max_w` and battery C-rate (0.7C continuous, realistic for LFP modules).
`SetBatterySoH` recalculates limits from new capacity.

### Inverter types (DTC hex order)

0x2001 is a **family code** shared by Gen1/Gen2/Gen3 hybrids. The actual
generation is decided by HR(21) ARM firmware century (fw/100):

- century 2 → Gen1Hybrid (arm_fw 252)
- century 3 → Gen3Hybrid (arm_fw 318)
- century 8/9 → Gen2Hybrid (arm_fw 852)
- other centuries → Gen1Hybrid (default)

| Inverter | DTC | AC max | Battery limit | ARM FW |
|---|---|---|---|---|
| Gen1Hybrid | 0x2001 | 5000W | 2500W | 252 |
| Gen2Hybrid | 0x2001 | 5000W | 3600W | 852 |
| Gen3Hybrid | 0x2001 | 5000W | 3600W | 318 |
| Hybrid4600 | 0x2002 | 4600W | 3600W | — |
| Hybrid3600 | 0x2003 | 3600W | 3600W | — |
| Polar5kW | 0x2101 | 5000W | 3600W | — |
| Polar4600 | 0x2102 | 4600W | 3600W | — |
| Polar3600 | 0x2103 | 3600W | 3600W | — |
| Polar6kW | 0x2104 | 6000W | 3600W | — |
| Polar7kW | 0x2105 | 7000W | 3600W | — |
| Polar8kW | 0x2106 | 8000W | 8000W | — |
| Gen3Plus5kW | 0x2201 | 5000W | 2600W | 452 |
| Gen3Plus4600 | 0x2202 | 4600W | 2600W | 452 |
| Gen3Plus3600 | 0x2203 | 3600W | 2600W | 452 |
| Gen3Plus6kW | 0x2204 | 6000W | 2600W | 452 |
| Gen3Plus7kW | 0x2205 | 7000W | 2600W | 452 |
| Gen3Plus8kW | 0x2206 | 8000W | 2600W | 452 |
| PVInverter5kW | 0x2301 | 5000W | N/A | — |
| PVInverter4600 | 0x2302 | 4600W | N/A | — |
| PVInverter3600 | 0x2303 | 3600W | N/A | — |
| PVInverter6kW | 0x2304 | 6000W | N/A | — |
| ACCoupled | 0x3001 | 3000W | 3000W | — |
| ACCoupled2 | 0x3002 | 3000W | 3000W | — |
| ThreePhase | 0x4001 | 6000W | 6000W | — |
| ThreePhase8kW | 0x4002 | 8000W | 8000W | — |
| ThreePhase10kW | 0x4003 | 10000W | 10000W | — |
| ThreePhase11kW | 0x4004 | 11000W | 11000W | — |
| CommercialAllInOne30kW | 0x4101 | 30000W | 30000W | — |
| EMS | 0x5001 | 5000W | 3600W | — |
| EMSCommercial | 0x5101 | 5000W | 3600W | — |
| ACCoupledThreePhase6kW | 0x6001 | 6000W | 6000W | — |
| Gateway12kW | 0x7001 | 6000W | 6000W | — |
| AllInOne6 | 0x8001 | 6000W | 6000W | — |
| AllInOne | 0x8002 | 3600W | 3600W | — |
| AllInOne5 | 0x8003 | 5000W | 5000W | — |
| Gen3HvHybrid6kW | 0x8101 | 6000W | 6000W | — |
| Gen3HvHybrid8kW | 0x8102 | 8000W | 8000W | — |
| Gen3HvHybrid10kW | 0x8103 | 10000W | 10000W | — |
| AIOHybrid6kW | 0x8201 | 6000W | 6000W | — |
| AIOHybrid8kW | 0x8202 | 8000W | 8000W | — |
| AIOHybrid10kW | 0x8203 | 10000W | 10000W | — |
| AIOHybrid12kW | 0x8204 | 12000W | 12000W | — |
| Gen4Hybrid6kW | 0x8304 | 6000W | 3600W | — |

Ratings come from `sim_models::max_ac_watts_for` / `max_batt_w_for_inverter`
(single source of truth). 0x2102 is a 4.6 kW unit ("ALPS HY6.0k-GL/PZ8000
4.6KW" per the app v4.0.7 inventory + `_DTC_RATED_POWER`); there is no
single-phase 10 kW DTC, so the old `Gen3Hybrid10kW` alias was a misnomer.

**Three-phase / HV families** (`is_three_phase_inverter_type`): `ThreePhase*`,
`CommercialAllInOne30kW` (0x41), `ACCoupledThreePhase6kW` (0x60), the Gen3 HV
hybrids `Gen3HvHybrid*` (0x81), and the AIO hybrids `AIOHybrid*` (0x82). These
serve the HR 1000-1124 / IR 1000-1413 banks, use 76.8 V nominal battery
voltage, 3 CT clamps, and the HV BCU/BMU battery-discovery protocol. The
residential All-in-One family (0x80xx) is single-phase HV (307 V nominal).

Dropdown and INVERTER_PRESETS are ordered by DTC hex value ascending.

### SolarEngine reads weather from PlantState.weather (string)

Weather is stored as a display string ("Clear", "PartlyCloudy", etc.), not as an enum field.
Set `state.weather = "Overcast".to_string()` to change weather.

### Schedule slots use HHMM encoding, disabled = 60

Charge/discharge slot registers use HHMM format (e.g. 1600 = 16:00, 630 = 06:30).
Value 60 is the "disabled" sentinel (minutes > 59 is invalid).

### Timed Discharge = battery PAUSE window (HR 318-320), wraps midnight

HR 318-320 is the **battery pause** register set (givenergy-modbus
`battery_pause_mode` + single `battery_pause_slot_1` start/end). It is **one**
slot — which is exactly why the portal gives "Timed Discharge" a single window
while Charge/Export get up to 10.

- **HR 318 mode** (0-3): `0`=Disabled, `1`=PauseCharge, `2`=PauseDischarge,
  `3`=PauseBoth (GivTCP `GivLUT.battery_pause_mode`).
- **HR 319/320** = pause-window start/end (HHMM, valid 0-2359).

The portal implements "Timed Discharge HH:MM-HH:MM" as `mode=2` with the pause
window set to the **complement/inverse** of the slot, which **wraps midnight**
(`start > end`). E.g. "Timed Discharge 03:00-04:00" is written as
`mode=2, start=400 (04:00), end=300 (03:00)` → pause everywhere *except*
03:00-04:00, so the battery only discharges in that window.

`BatteryEngine::update` must therefore honour both window shapes:

- `start < end` (normal): pause when `hour ∈ [start, end)`
- `start > end` (wrap-around): pause when `hour >= start || hour < end`
  (i.e. `[start, 24:00) ∪ [00:00, end)`)
- `start == end`: disabled / empty window (covers our `60` sentinel and
  givenergy-modbus's `0`). givenergy-modbus's valid range is `(0, 2359)` and
  it uses `0` to disable; our internal PlantState defaults use `60`.

**Which models have the registers** is `sim_models::pause_support` (an
allowlist matching GivTCP's `PAUSE_MODELS`; used by both the register store
and `BatteryEngine`, so they cannot disagree): All-in-One, Gateway, Gen2, Gen3,
Gen3 HV, AIO Hybrid and (HEM deviation) AC three-phase take the mode and the
window; the single-phase AC (ARM 200+) and Gen1 (ARM 187+) take HR 318 alone,
refuse HR 319/320, and pause all day whatever window is left; Polar, Gen3 Plus,
Gen4, three-phase hybrids, EMS and PV refuse all three. ARM firmware 0 (the
per-type default, via `sim_models::effective_arm_firmware`, the one source of
the ARM firmware for HR 21, the GUI and this rule) never counts as too old; an
unprojected store gates nothing. The
0x2002/0x2003 hybrids (no contract row) follow `resolve_model`'s firmware
century: 3xx/8xx/9xx take the window, any other century is a Gen1 (mode alone
from ARM 187). The 0x2001 hybrids are keyed by type name
(`Gen1Hybrid`/`Gen2Hybrid`/`Gen3Hybrid`), so overriding their ARM firmware
does not change their generation here.

Modbus writes to HR 318/319/320 are reconciled into one `SetBatteryPause`
command that preserves whichever fields weren't written this cycle (Tauri:
`commands.rs` write loop; CLI: `enqueue_pause_slot_update`). A lone HR 318 write
must NOT clobber the start/end window.

### Discharge floor = max(reserve, cutoff); Gen 1 4xx ignores the reserve

Every discharge (Eco, exports, calibration) stops at
`sim_models::discharge_floor_soc(reserve, cutoff, ignores_reserve)`: the higher
of the module's reserve (HR 110, `min_soc`) and the plant's Battery Cutoff (HR
114, `battery_discharge_min_power_reserve`, default 4 %, kept 0-100 on write:
0 is a valid register value, and only clients floor theirs at 4). On firmware that ignores the reserve it is the cutoff alone. Use
`PlantState::min_discharge_soc()` (bank) or `discharge_floor_for(reserve)`
(module), never `min_aggregate_soc()`, for anything that decides whether the
battery may discharge; `min_aggregate_soc()` stays the HR 110 read-back.

`sim_models::ignores_battery_reserve` is the one rule for the reserve fault
(home-energy-manager #540): a Gen 1, or a 0x2002/0x2003 hybrid resolving to
one, on the original 4xx ARM line (eg. 451). GivEnergy's 1xx line carries the
"Reserve limit fix"; the numbering isn't chronological (1xx/2xx are newer). No
type defaults to 4xx: reproduce it with `giv-sim simulate --inverter
Gen1Hybrid --arm-firmware 451`. Whether a cutoff raised above 4 % holds on real
4xx hardware is unconfirmed (the 1xx log also lists a "Cut-off limit fix"); the
simulator assumes it does.

A 4xx Gen 1 also never answers a read covering HR 318 but takes the write
(GivTCP #673/#698): `RegisterStore::holding_read_unanswered` (from
`sim_models::answers_pause_mode_read`) makes the Modbus server send no reply,
so the client times out, and keep the connection. Both 4xx behaviours share
one rule (`on_original_gen1_firmware` in `sim-models`).

### Time sync from Modbus writes (HR 35-40)

Clients write year/month/day/hour/min/sec one register at a time.
The accumulator (`pending_time_regs: [Option<u16>; 6]`) collects across drain cycles.
When all 6 are present, a `SetSimulationTime` command is enqueued and the buffer resets.
This applies in both Tauri (`Arc<Mutex<...>>`) and CLI (local variable).

### #[tauri::command] in lib targets

Tauri v2 proc macros conflict with rustc 1.95+ in lib crates.
All `#[tauri::command]` functions must live in a separate `mod commands {}` block.
The main `lib.rs` only calls `generate_handler![commands::fn_a, commands::fn_b, ...]`.

### Tauri setup hook for async runtime

`tokio::spawn()` panics before Tauri's runtime is active.
Use `tauri::async_runtime::spawn()` inside the `.setup(|app| { ... })` hook.
The `.setup()` closure needs `move` keyword to own captured variables.

### Edition 2024 / resolver 2

Workspace uses `edition = "2024"` and `resolver = "2"`.
The sim-tauri crate overrides to `edition = "2021"` for Tauri compatibility.
Integer→float conversion is explicit: `SolarEngine::new(5000.0, 51.5)` not `new(5000, 51)`.

### Register snapshot uses u32 keys

`RegisterStore::snapshot()` returns `HashMap<u32, u16>` (composite key).
`snapshot_holding()` returns `HashMap<u16, u16>` (holding-only, backward compat).
Tests accessing snapshot must use `10000u32 + address` for holding registers.

### Frontend querySelectorAll returns a STATIC NodeList

Never use `querySelectorAll` in a loop that modifies the DOM — it's not live.
Use `while (container.children.length > count)` with `removeChild` instead.

### Gateway device simulation (single-AIO projection model)

The Gateway (`Gateway12kW`, DTC `0x7001`) is an AC aggregation / backup-transfer hub,
NOT an inverter. It is simulated as a **projection mode**: the existing `PlantState`
models the child AIO's physics and `RegisterStore::project_gateway_bank()` derives
gateway registers from the same state. Detection: `GW`-prefixed serial (HR 13-17).
Serves IR 1600–1859 aggregation bank (V1 firmware variant `GA000009`). Key invariants:

- **Firmware variant V1**: IR(1603)=9, uint32 totals hi-reg-first, AIO serials at IR 1831+.
- **`p_load` excludes EV charger** — household-only, EVC tracked separately.
- **Battery power sign** follows GE wire convention (+ = discharging).
- Single-AIO topology: `parallel_aio_num = 1`, AIO2/AIO3 stay zero.

Full authoritative map at `docs/gateway-register-reference.md`.

### Register map

Input (IR 0-59) and Holding (HR 0-320) register definitions are in the source:
`crates/sim-registers/src/register_defs.rs`. Key points:

- IR 52 (battery power) and IR 51 (battery current) are **negated** per GE convention.
- HR 0 holds device type (DTC). HR 35-40 = system time. HR 56-57 = discharge slot 1, HR 94-95 = charge slot 1 (all HHMM, 60 = disabled).
- Gateway aggregation at IR 1600–1859 (served only for Gateway12kW).
- Simulator-internal registers at HR 100-705 (inverter, battery, PV, grid, energy, config, schedules).

### Grid port max power output (per-family register)

The wire register that carries the inverter's grid-port max power output
**depends on the inverter family** — there is no single register that
covers every model. The classification lives in
`crates/sim-tauri/src/commands.rs::GridPortPowerFamily::from_inverter_type`
and is mirrored in `ui/index.html::gridPortPowerFamily` so the GUI label,
register hint, and Set-button enabled-state all follow the inverter type
without an extra round trip.

| Inverter family | Wire register | Encoding | Writable? | Notes |
|---|---|---|---|---|
| Single-phase / AC-coupled / Gen1-4 / PV / Polar / Gen3+ / AIO / AIOHybrid | HR 26 (`ge_hr_grid_port_max_power_output`) | `C.uint16` (raw = watts, no scaling) | **Read-only** | givenergy-modbus defines no setter; clients can read but not write. Simulator mirrors `state.config.max_ac_watts`. |
| Three-phase / ACCoupledThreePhase6kW | HR 1102 (`export_power_limit`), enabled by HR 1103 (`enable_export_limit`) | `C.uint16` (raw = watts, no scaling; served clamped to 65534) | Yes | HR 1102 write → `SetExportLimit(value)`; HR 1103 write → `SetExportLimitEnabled(value != 0)` (disabling keeps the watts, `inverter.export_limit_enabled`). **HR 1063 is not the limit**: it is `export_power_rate`, a percentage of rated power in 0.1 % units (raw 0–1000, default 1000), a plain read/write register the plant ignores. |
| EMS / EmsCommercial / Gateway12kW | HR 2071 (`ems_export_power_limit`) | `C.uint16` (raw = watts, no scaling) | Yes | givenergy-modbus does not set a max — full 16-bit range (0–65535 W) is valid. The schedule engine previously wrote this register from `schedule.export_power_limit_w`; it now mirrors the live `state.inverter.export_limit_w` so user edits take effect immediately. The schedule still drives the value during export windows via `SetExportLimit`. |

The limit registers project from `state.inverter.export_limit_w` (or, for
HR 26, `state.config.max_ac_watts`). When the schedule's export window is
active, `sim_core::ScheduleEngine` copies `schedule.export_power_limit_w`
into `state.inverter.export_limit_w` per tick — the same scalar the GUI
displays and writes back, so a set-then-tick round trip is consistent.

The `/api/invoke/{get,set}_grid_port_max_power` Tauri commands wrap the
GUI side of this. Modbus client writes are routed via
`sim-tauri::commands::modbus_address_to_command` (and the `sim-api`
equivalent) — HR 102 → `SetExportLimit(value)`,
HR 1102 → `SetExportLimit(value)`, HR 1103 → `SetExportLimitEnabled(value != 0)`,
HR 2071 → `SetExportLimit(value)`. HR 1063 has no command (stored only).

### Inverter fault registers (bit conventions)

Named faults project to different registers by inverter family, using bit tables from
givenergy-modbus (`_inverter_fault_code` / `_inverter_fault_code2`) and giv_tcp.

**Single-phase** (Gen1/2/3 Hybrid, Polar, Gen3Plus, AC-coupled, PV, EMS, AIO, Gateway child):
register **HR(223)–HR(224)** (`inverter_errors`/`inverter_fault_messages`). IR(39)–IR(40)
mirrors as raw hex (no name decoder). Key fault bits:

| Fault | HR word bit | Decodes to |
|-------|-------------|------------|
| `grid_loss` | 7 | "No Utility" |
| `inverter_trip` | 23 | "Consistent Fault" |
| `battery_over_temp` | 0 | "Inverter NTC Fault" |
| `comm_timeout` | 24 | "ARM Comms Fault" |
| `sensor_drift` | 30 | *(reserved — non-zero, no name)* |

Auxiliary: inverter_trip → IR 0 status = 3 (Fault); grid_loss → IR 49 system mode = 1 (off-grid);
battery_over_temp → IR 57 charger_warning_code = 1.

**Three-phase** (`ThreePhase*`, `ACCoupledThreePhase6kW`): **IR(1300)–IR(1307)**, eight 16-bit words.
HR(223-224) stays 0. Key bits:

| Fault | Word (IR) | bit | Decodes to |
|-------|-----------|-----|------------|
| `grid_loss` | 1301 | 0 | "No Grid connection" |
| `inverter_trip` | 1305 | 4 | "Relay fault" |
| `battery_over_temp` | 1307 | 9 | "Battery over temperature" |
| `comm_timeout` | 1301 | 15 | "Gateway Comm fault" |
| `sensor_drift` | 1305 | 13 | "NTC open" |

## Running Tests

```bash
# Full suite (500+ tests)
cargo test

# Single crate
cargo test -p sim-modbus

# Single test
cargo test -p sim-core -- cell_balancing

# Modbus integration tests only
cargo test -p sim-modbus --test givenergy_protocol

# With output
cargo test -- --nocapture
```

## Running the GUI

```bash
cd ui && npm install && cd ..
cd crates/sim-tauri && cargo tauri dev
```

## Build & Smoke Test

```bash
cargo build && cargo test    # should complete in ~5s total
```

## Release Procedure

Versioning follows semver-ish `0.x.y`: **patch** for bug fixes, **minor** for
features, new registers, or UI changes. Every step is mandatory, in order:

1. **Pre-flight (Golden Rule)** — all four green before anything else:

   ```bash
   cargo fmt --all -- --check
   cargo clippy --all-targets          # zero warnings
   cargo test                          # full workspace, 500+ tests
   npx -y markdownlint-cli2 "**/*.md" "#**/node_modules/**" "#**/target/**"
   ```

2. **Scenario regression** — every `examples/*.yaml` must pass:

   ```bash
   ./scripts/run-ci.sh
   ```

3. **GUI tests (whenever `ui/` or `sim-tauri` changed)** — Playwright
   self-starts Vite on port 1421:

   ```bash
   cd ui && npx playwright test
   ```

4. **Version bump** — all release-tracked versions must agree:
   - Root `Cargo.toml` `[workspace.package] version` (crates inherit via
     `version.workspace = true`), then rebuild once so `Cargo.lock`
     refreshes.
   - `crates/sim-tauri/tauri.conf.json` `version` (desktop app version —
     this was missed for 0.17.6; don't repeat).
   - `ui/package.json` stays at `0.1.0` — it is not release-tracked.

5. **CHANGELOG.md** — rename `## [Unreleased]` → `## [0.x.y] - YYYY-MM-DD`
   (Keep-a-Changelog sections: Added / Changed / Fixed / Tests). New work
   accumulates under a fresh `## [Unreleased]`.

6. **AGENTS.md** — add the release blurb atop the `## Version` section;
   older entries stay for context.

7. **Commit + tag** — one release commit, then an annotated tag in the
   same style:

   ```bash
   git commit -m "release: v0.x.y <short summary>"
   git tag -a v0.x.y -m "v0.x.y <short summary>"
   ```

8. **Push — only with the user's explicit approval for that release**
   (external-communication rule; a tag push may trigger external
   automation):

   ```bash
   git push origin main && git push origin v0.x.y
   ```

## Persistence

Save path: `~/.local/share/com.givenergy.simulator/plant_state.json`
Format: `{ "plant": PlantState, "schedule": Option<Schedule> }`
Battery sizes: `BATTERY_SIZES = [2.6, 2.6, 3.4, 5.2, 6.8, 7.0, 8.2, 9.5, 10.2, 12.8, 13.6, 16.0, 17.0, 19.0, 20.4]` (nearest-value matching). Up to 6 battery modules supported (LV packs at slave 0x32–0x37, or HV stacks).

## Network ports

| Port | Protocol | Purpose |
|------|----------|---------|
| 8899 | GivEnergy proprietary Modbus TCP (with envelope) | Inverter + battery + grid registers |
| 5020 | Standard Modbus TCP (no envelope) | GivEVC wallbox (HR 0-114, configurable in UI or via `GIVSIM_EVC_PORT`) |
| 1420 | HTTP | Tauri dev server (UI, webview only) |
| 8001 | HTTP | Browser GUI — same frontend + REST bridge to all IPC commands (`GIVSIM_WEB_PORT` to override) |

### Dongle heartbeat

The simulator acts as the dongle. It sends heartbeat requests (func 0x01, 8-byte
frame `59 59 00 01 00 02 01 01`) every 3 minutes per TCP connection. The client
must echo the frame back. After 3 unanswered heartbeats the connection is closed.

### EVC port

Port 5020 is the default (non-privileged). The real GivEVC hardware
uses port 502 (which requires root or `CAP_NET_BIND_SERVICE` on Linux).
Set the port in the UI's EVC card, or set `GIVSIM_EVC_PORT=502` env var.

## Slot maps (per `givenergy-modbus` reference)

| Inverter class | Charge slots (start,end) | Discharge slots (start,end) |
|----------------|--------------------------|------------------------------|
| GEN1/GEN2 (2-slot) | (94,95), (31,32) | (56,57), (44,45) |
| AC-coupled (basic 1-slot) | (94,95) | (56,57) |
| EXTENDED/Gen3 (10-slot) | (94,95), **(243,244)**, (246,247), (249,250), (252,253), (255,256), (258,259), (261,262), (264,265), (267,268) | (56,57), (44,45), (276,277), ..., (297,298) |
| THREE_PHASE | (1113,1114), (1115,1116), (246,247), ..., (267,268) | (1118,1119), (1120,1121), (276,277), ..., (297,298) |
| EMS | (2053,2054), (2056,2057), (2059,2060) | (2044,2045), (2047,2048), (2050,2051) |

Target SOC register follows each slot's end register (e.g. HR 248 for charge slot 3).

### Gen3 charge slot 2 register quirk

Gen3 firmware (ARM FW century 3+) stores charge slot 2 at HR 243-244, NOT HR 31-32.
HR 31-32 on Gen3 contains stale/garbage data. The `uses_gen3_extended_slots()` helper
gates this: Gen1Hybrid/Gen2Hybrid → HR 31-32; all others → HR 243-244.
The `project_schedule_for` method writes to the correct address based on inverter type.

## Battery control logic (from `giv_tcp` reference)

Charge/discharge is gated by slot enable registers (HR 96 for charge, HR 59 for discharge)
and the slot timer registers (start/end in HHMM, 60=disabled). `giv_tcp`'s `setChargeSlot`
and `setDischargeSlot` write the start/end pair together in one function. `setEnableCharge`
writes 0 (AC coupling) or 1 (normal) — the actual semantics depend on inverter wiring mode.
Force charge is enabled by writing `battery_force_discharge_enable` / `battery_charge_enable`
in baseinverter.py.
