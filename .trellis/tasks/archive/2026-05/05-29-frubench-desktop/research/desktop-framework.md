# Research: Desktop GUI Framework Selection for FRUBench

- **Query**: Compare desktop GUI frameworks (Tauri / Electron / native alternatives) for a cross-platform ipmitool-wrapping FRU ops tool with a frontend/backend split.
- **Scope**: external (synthesis) + internal (repo constraint check)
- **Date**: 2026-05-29

## Repo Constraints Confirmed (internal)

- Greenfield: no `package.json` / `Cargo.toml` / `go.mod` / `*.csproj` exist (`Glob` found none). Spec scaffolding is empty placeholders.
- `.trellis/spec/frontend/` ships `hook-guidelines.md`, `component-guidelines.md`, `state-management.md`, `type-safety.md` → strongly implies a **web frontend (React/TS-flavored)**.
- `.trellis/spec/backend/` ships `database-guidelines.md` (ORM), `logging-guidelines.md`, `error-handling.md` → implies a **structured logic layer with a local DB** (fits the batch task-queue + per-host result persistence in `docs/REQUIREMENTS.md`).
- `docs/REQUIREMENTS.md` confirms: structured (non-shell) `ipmitool` args, many `raw` byte commands, Redfish HTTPS with self-signed toggle + GET-ETag→POST `If-Match`, FRU `.bin` read/write, CSV batch, dry-run command preview, task queue. Cross-platform Windows + Linux (engineer machines).

The frontend/backend spec split makes the **web-frontend + separate-logic-core** family (Tauri / Electron / Wails) the natural fit; native-UI stacks (WPF/Qt/Flutter) fit the split poorly.

## Comparison Table

| Criterion | **Tauri 2.x** (Rust core + web UI) | **Electron** (Node core + web UI) | **Wails v2/v3** (Go core + web UI) | .NET MAUI / WPF (C#) | Qt / PySide6 (C++/Py) | Flutter desktop (Dart) |
|---|---|---|---|---|---|---|
| Spawn CLI, array args, no shell | Excellent — `std::process::Command` array args; shell plugin is opt-in/scoped | Good — `child_process.execFile`/`spawn(cmd, [args])`; just avoid `exec` | Excellent — `os/exec.Command(name, args...)`, Go's process mgmt is a strength | Good — `Process` + `ArgumentList` (array, .NET Core 2.1+) | Good — `QProcess.start(prog, [args])` / Py `subprocess([...])` | Good — `Process.start(exe, [args])` |
| HTTP + self-signed toggle | Excellent — `reqwest.danger_accept_invalid_certs(true)`; clean ETag/If-Match | Good — Node `undici`/`https` `rejectUnauthorized:false` or session cert handler | Excellent — `tls.Config{InsecureSkipVerify:true}` | Good — `HttpClientHandler.ServerCertificateCustomValidationCallback` | Good — `QSslConfiguration` / Py `requests verify=False` | Good — `HttpClient.badCertificateCallback` |
| Binary file I/O (.bin) | Excellent — `std::fs` + `Vec<u8>` | Good — `fs` + `Buffer` | Excellent — `os`/`io` `[]byte` | Good — `File`/`byte[]` | Good — `QFile` / Py `open('rb')` | Good — `dart:io File` bytes |
| Bundle size (installed) | Small ~5-15 MB (uses system WebView2 / WebKitGTK) | Large ~85-150 MB (bundles Chromium + Node) | Small ~10-25 MB (system webview) | Medium ~40-80 MB self-contained | Medium-large ~40-90 MB (PyInstaller/static Qt) | Medium ~25-45 MB (bundles Skia engine) |
| Win + Linux packaging | Good — built-in bundler: MSI/NSIS + .deb/.rpm/.AppImage; signing supported | Excellent — electron-builder/forge, most mature multi-target story | Fair-Good — NSIS on Win; Linux packaging more DIY (nfpm) | Poor — **WPF = Windows only; MAUI has no Linux desktop target** | Fair — Qt IFW / fpm / pyinstaller, more manual | Fair-Good — `flutter build`; installers need msix/snap/flatpak extras |
| OS keychain | Good — `keyring` crate / `tauri-plugin-stronghold` (Win Cred Mgr, Secret Service) | Good — built-in `safeStorage` (DPAPI / libsecret-kwallet); keytar is archived | Good — `zalando/go-keyring` / `99designs/keyring` | Win-only `SecureStorage` (DPAPI); Linux weak | Good — QtKeychain / Py `keyring` | Good — `flutter_secure_storage` (DPAPI / libsecret) |
| Ecosystem / maturity | Mature since v2 (2024-25); smaller than Electron | Largest, most battle-tested | Solid; smaller community; v3 still alpha | Mature on Windows; Linux desktop not a target | Very mature, decades old | Maturing; desktop younger than mobile |
| Learning curve | Higher — Rust ramp-up for the core | Lowest for a JS/TS team | Low-Medium — Go is approachable | Medium (C#/XAML) | Medium-High (C++) / Medium (Py) | Medium (Dart + widget model) |
| Fit with repo's web FE/BE split | Excellent — IPC commands = clean Rust backend / web frontend boundary | Excellent — main process = backend, renderer = frontend | Excellent — Go bound methods exposed to web frontend | Poor — XAML UI, no web frontend layer | Poor — native widgets, in-process, not web | Poor — custom-rendered UI, not web tech |

## Key Caveats Per Candidate

- **Tauri**: Linux uses WebKitGTK, which has historical rendering/version-fragmentation quirks across distros — test on target distros early. Rust learning curve is the main adoption cost. Backend stack (DB/log) maps to `sqlx`/`SeaORM` + `tracing`.
- **Electron**: Must harden renderer (`contextIsolation:true`, `nodeIntegration:false`, preload bridge) — relevant since this app holds BMC creds and spawns privileged tooling. Large download for an internal tool. Backend = Node + `better-sqlite3`/Prisma + `pino`.
- **Wails**: Same system-webview caveat as Tauri on Linux. Smaller plugin ecosystem; v3 not yet stable. But Go's process + HTTP + single-binary story is ideal for an ipmitool wrapper. Backend = Go + GORM + `slog`.
- **.NET MAUI / WPF**: WPF is Windows-only and MAUI does not ship a Linux desktop target → **fails the cross-platform requirement** and the web FE/BE split. Excluded as primary.
- **Qt / PySide6**: Extremely capable and binary/process friendly, but native-widget UI does not match this repo's web-frontend spec scaffolding. Viable only if the team abandons the web-UI direction.
- **Flutter desktop**: Single codebase and good binary/process APIs, but custom-rendered (not web) UI and younger desktop tooling; also a poor fit for the FE/BE web split here.

## Comparable Real-World Tools (stack, where discoverable)

> Note: live web search was unavailable in this run; stacks below are from prior knowledge and should be spot-verified.

| Tool | Domain | Stack (from knowledge) | Relevance to FRUBench |
|---|---|---|---|
| **Supermicro IPMIView** | Cross-platform IPMI/BMC management desktop GUI | Java (Swing) | Closest domain analog: a cross-platform IPMI GUI front-end over BMC operations. Shows the niche has historically used a portable VM-based stack rather than web. |
| **balenaEtcher** | Cross-platform binary image flashing to hardware | Electron | Strong analog for **binary write + privileged hardware op + cross-platform packaging** with a web UI. Proves Electron handles this class well (and ships large). |
| **Raspberry Pi Imager** | Cross-platform binary image writer | Qt / QML (C++) | Analog for writing raw binary images cross-platform with a small native footprint; the non-web counterpoint to Etcher. |
| **Dell racadm / OpenBMC tooling** | BMC config | CLI (no GUI) | Confirms the incumbent UX is raw CLI — exactly what FRUBench is replacing, so any GUI stack is a net improvement. |

Takeaway from comparables: the domain splits between **portable VM/native stacks (Java Swing, Qt)** for legacy vendor tools and **web-UI shells (Electron)** for modern binary/hardware utilities. There is no dominant standard, so the choice can be driven by this repo's FE/BE-split intent rather than industry lock-in.

## Feasible Approaches Here (mapped to repo constraints)

### Approach A — Tauri 2.x (Rust core + React/TS frontend)  ← recommended
- **Pros**: Smallest footprint for engineer distribution; `std::process::Command` gives the safest array-arg spawning for the many `ipmitool raw` calls; `reqwest` makes self-signed + ETag/If-Match clean; strong typing end-to-end pairs with the `type-safety.md` frontend spec; IPC command boundary maps 1:1 to the `backend/`+`frontend/` split; DB/logging needs covered by `sqlx`/`SeaORM` + `tracing`.
- **Cons**: Rust ramp-up if the team is JS-only; Linux WebKitGTK quirks need early multi-distro testing.

### Approach B — Electron (Node core + React/TS frontend)  ← pragmatic fallback
- **Pros**: Fastest path if the team is already JS/TS; most mature Win+Linux packaging; `execFile` + `safeStorage` + Node `https` cover every hard requirement; one language across FE and BE lowers ramp-up.
- **Cons**: 85-150 MB bundle for an internal tool; must invest in renderer hardening because the app holds BMC credentials and runs privileged tooling.

### Approach C — Wails (Go core + React/TS frontend)  ← strong middle option
- **Pros**: Go is excellent at process spawning and HTTP/TLS; small single-binary output; lower learning curve than Rust; keeps the web FE/BE split.
- **Cons**: Smaller ecosystem; v3 still alpha; Linux packaging and the system-webview caveat are extra work.

## Top Recommendation

**Tauri 2.x (Rust core + React + TypeScript frontend).** It is the best technical fit for FRUBench's risk profile: the strongest, injection-resistant story for spawning many structured `ipmitool` / `raw` commands, a clean `reqwest`-based self-signed + ETag/If-Match HTTP path, trivial binary `.bin` I/O, the smallest distribution footprint for engineer machines, native OS-keychain credential storage, and an IPC boundary that maps directly onto this repo's `backend/` + `frontend/` spec split with end-to-end type safety.

**Decision hinge / honest fallback**: if the team has no Rust experience and must ship quickly, choose **Electron** instead — it satisfies every hard requirement with the lowest ramp-up and the most mature packaging, at the cost of bundle size and mandatory renderer hardening. **Wails** is the compromise if a small-binary Go core is preferred over Rust. Native stacks (WPF/MAUI/Qt/Flutter) are not recommended here: WPF/MAUI fail the Linux requirement, and Qt/Flutter clash with the repo's web-frontend spec scaffolding.

## Caveats / Not Found

- The exa web-search and code-context MCP tools were unavailable in this session, so external figures (bundle sizes, comparable-tool stacks) come from training knowledge (cutoff Jan 2026) and should be spot-verified before final sign-off — especially current Tauri/Wails versions and IPMIView's present stack.
- Bundle-size numbers are typical ranges, not measured for this app.
- No team skill profile (Rust vs Go vs JS familiarity) was provided; the top pick assumes willingness to adopt Rust, hence the explicit Electron fallback.
