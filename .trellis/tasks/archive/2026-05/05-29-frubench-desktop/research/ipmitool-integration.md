# Research: Safely Invoking ipmitool from a Desktop App (FRU read/write safety patterns)

- **Query**: Best practices for structured `ipmitool` invocation + dry-run/backup/read-back/write-protect safety patterns for a FRU read/write desktop tool
- **Scope**: external (synthesized knowledge) + internal (`docs/REQUIREMENTS.md`, task PRD)
- **Date**: 2026-05-29

> NOTE ON SOURCING: The Exa web-search tools were unavailable in this environment, so the external guidance below is synthesized from stable, well-established knowledge of ipmitool's documented CLI behavior, OS process-listing semantics, and standard subprocess APIs (Rust `std::process`, Node `child_process`, Go `os/exec`). Items to re-verify against live docs before final design are flagged **[VERIFY]**. Internal facts come from `docs/REQUIREMENTS.md` and `.trellis/tasks/05-29-frubench-desktop/prd.md`.

## Findings

### Internal anchors

| File Path | Description |
|---|---|
| `docs/REQUIREMENTS.md` | Authoritative FRU command inventory: base cmd, 6 profiles, field-write/raw/block-write commands, A+X & HuaKun write-protect hooks |
| `.trellis/tasks/05-29-frubench-desktop/prd.md` | Brainstorm: core loop connect→read→edit→preview→backup→write→verify; flags password-in-argv leak + `must_run_on_failure` lock-back as correctness-critical |

Key internal constraints driving this research:
- Base cmd is `ipmitool -H <host> -I lanplus -C <cipher> -U <user> -P <password> <sub...>` and MUST be passed as a structured argv array, never a concatenated shell string.
- FRU writes are HIGH-RISK / potentially irreversible → require preview, backup, read-back verify.
- `openbmc-ax` Post-write lock-back hooks are `must_run_on_failure=true` (MUST run even when the write fails).

---

## 1. Structured / array-based subprocess invocation (no shell injection)

The single most important rule: spawn the binary with an **argument vector**, never via a shell. When you pass an argv array directly to the OS `exec`, the kernel hands each element to the child as a separate `argv[i]`; there is no shell parsing, so metacharacters (`;`, `|`, `$()`, backticks, quotes, spaces) in a FRU value or hostname are inert. Shell injection is only possible when you build ONE string and hand it to `/bin/sh -c` (Rust `Command::new("sh").arg("-c")`, Node `exec`, Go `exec.Command("sh","-c", ...)`).

**Rust — `std::process::Command`**
```rust
use std::process::Command;
let out = Command::new("ipmitool")        // resolved on PATH; no shell
    .args(["-H", host, "-I", "lanplus", "-C", &cipher.to_string(),
           "-U", user, "-E",              // -E => read pw from IPMI_PASSWORD (see §2)
           "fru", "edit", &fru_id.to_string(),
           "field", section, &index.to_string(), value]) // value passed verbatim
    .env("IPMI_PASSWORD", password)
    .output()?;                            // captures stdout/stderr; no shell involved
```
Notes: `Command` does NOT invoke a shell — each `.arg()`/`.args()` element is one literal `argv`. Tauri's `tauri-plugin-shell` `Command`/sidecar wraps the same exec model and supports an allowlist/scope. **Do not** use `sh -c`.

**Node — `child_process.spawn` (args array)**
```js
const { spawn } = require("node:child_process");
const args = ["-H", host, "-I", "lanplus", "-C", String(cipher),
              "-U", user, "-E", "fru", "edit", String(fruId),
              "field", section, String(index), value];
const child = spawn("ipmitool", args, {
  shell: false,                 // CRITICAL: default, but set it explicitly
  env: { ...process.env, IPMI_PASSWORD: password },
});
```
Rules: use `spawn`/`execFile` with an args array, **never** `exec`/`execSync` (those run a shell). Never set `shell: true` — that re-enables metacharacter parsing.

**Go — `os/exec`**
```go
cmd := exec.Command("ipmitool",
    "-H", host, "-I", "lanplus", "-C", strconv.Itoa(cipher),
    "-U", user, "-E", "fru", "edit", strconv.Itoa(fruID),
    "field", section, strconv.Itoa(index), value)
cmd.Env = append(os.Environ(), "IPMI_PASSWORD="+password)
out, err := cmd.CombinedOutput()
```
`exec.Command` takes (name, args...) and never invokes a shell. Injection only appears if you do `exec.Command("sh","-c", built)`.

**Cross-stack rules of thumb**
- One binary + one argv slice. Numbers → stringify; values pass through untouched.
- Never interpolate user/FRU input into a single command string.
- Windows wrinkle: argv→command-line quoting is done by the CRT / `CreateProcess`; the language runtimes handle standard quoting, but `.bat`/`.cmd` wrappers re-parse via cmd.exe. Prefer the real `ipmitool` executable, not a batch wrapper.
- Do not log the full argv at info level (it contains `-P <pw>` when env isn't used) — see §3 masking.

---

## 2. The `-P <password>` process-list leak and its mitigations

**The risk (real and well-known):** On Unix-like systems any user can run `ps -ef` / `ps aux` (or read `/proc/<pid>/cmdline`) and see the full argv of running processes, including `-P supersecret`. On Windows, tools like Process Explorer / WMI (`Win32_Process.CommandLine`) expose the same. So `-P` should be treated as "leaks to anyone on the box for the lifetime of the call." ipmitool's own man page documents this and offers alternatives:

| Method | Flag | How it works | Leak surface |
|---|---|---|---|
| Inline arg | `-P <pw>` | Password is an argv element | **Visible in `ps`/proc** — avoid |
| Environment | `-E` | Reads password from `$IPMI_PASSWORD` (some builds also `$IPMITOOL_PASSWORD` **[VERIFY]**) | Env not shown in `ps` by default; readable via `/proc/<pid>/environ` only by same user/root → much smaller surface |
| Password file | `-f <file>` | Reads first line of a file | argv shows the *path*, not the secret; needs a real (or transient) file on disk with 0600 perms |
| Prompt / stdin | (no `-P`/`-f`/`-E`) | ipmitool prompts on the controlling TTY | No argv leak, but interactive prompt is awkward to automate from a GUI |

**Recommended default for FRUBench: `-E` (env var).**
- Set `IPMI_PASSWORD` only in the child's environment (Rust `.env()`, Node `spawn({env})`, Go `cmd.Env`), not in the parent/global process env, so it isn't inherited by unrelated children.
- It avoids touching disk (no temp file cleanup, no risk of leftover secret files) and avoids argv exposure.
- Caveat: `/proc/<pid>/environ` is readable by the same UID and root; on a shared engineering box that is a residual exposure but far smaller than world-readable argv. **[VERIFY]** exact env var name(s) honored by the target ipmitool build/version.

**Fallback: `-f <passwordfile>`** when an ipmitool build doesn't honor `-E`. Write to a 0600 temp file (or a tmpfs / `O_TMPFILE` / Windows temp with restrictive ACL), pass the path, and delete it in a guaranteed-teardown block (see §5). Do not reuse a long-lived file.

**Never** persist the password to disk in plaintext, never bake it into logs/argv dumps, and prefer keeping it only in memory for the session (the PRD lists credential storage as an open question — "session memory only" aligns best with this).

---

## 3. Dry-run / command preview (show the exact sequence, mask the secret)

Goal: render the precise command sequence the tool is about to run so an engineer can confirm a high-risk write — **without** printing the password.

Pattern: keep ONE structured representation of each step (the argv array + which element is the secret), and derive two renderings from it:
1. **Execution argv** — real values, fed to `spawn`/`Command` (with `-E`, the pw isn't even in argv).
2. **Display string** — same argv joined for humans, with the secret element replaced by a placeholder.

```
[step 1/5] ipmitool -H 10.0.0.7 -I lanplus -C 3 -U admin -E mc info
[step 2/5] ipmitool ... -E fru read 0 /tmp/frubench/backup-0-<ts>.bin   # backup
[step 3/5] ipmitool ... -E raw 0x3a 0x16 0x00                            # pre: unlock
[step 4/5] ipmitool ... -E fru edit 0 field b 2 "SN12345"               # write
[step 5/5] ipmitool ... -E raw 0x3a 0x11 0x05 148   (must_run_on_failure) # post: lock
```

Masking guidance:
- If using `-E`: the password is never in the rendered argv at all — preview is naturally safe. Show `-E` (or annotate "password via env") so the user understands auth is configured.
- If a build forces `-P`: replace the value with `********` (fixed-width, do NOT reveal length). Mask by *position* (the element after `-P`), not by string-matching the password value (string-matching can miss or over-mask).
- If `-f file`: show the path; the file content is the secret and isn't displayed.
- Also mask in any log sink, error messages, and crash reports — centralize masking in one "render argv for humans" function so it can't be bypassed.
- Quote/escape display values for readability (wrap values containing spaces in quotes) but mark clearly that this is a *display* rendering, not what is executed, to avoid implying shell semantics.
- Preview should enumerate ALL steps including hooks and the backup, with the `must_run_on_failure` steps flagged, so the operator sees the full blast radius before clicking confirm.

---

## 4. Backup-before-write + read-back-verify (the safe-write loop)

This mirrors how careful firmware/FRU scripts are structured. ipmitool gives you the primitives directly:

- **Snapshot before write:** `ipmitool <base> fru read <fru_id> <backup.bin>` dumps the raw FRU EEPROM image to a local binary file. Do this for every fru_id you're about to touch, to a timestamped path you keep (`backup-<host>-<fruid>-<ISO8601>.bin`). This is the rollback artifact: recovery is `fru write <fru_id> <backup.bin>`.
- **Write:** field write (`fru edit field` / OEM raw `0x30 0x90`) or block write (`fru write <fru_id> <bin>`), per profile.
- **Read-back verify:** after the write, re-read and compare. Two complementary checks:
  - *Field-level*: `fru print <fru_id>` (text) and assert the edited field now equals the intended value.
  - *Block-level*: `fru read <fru_id> <after.bin>` and diff against expectations. Note a full byte-diff vs the pre-write image will differ on purpose for the changed bytes; the meaningful check is "changed fields match intent AND untouched areas are unchanged." Comparing parsed areas is more robust than raw byte diff.

Recommended safe-write loop (pseudocode):
```
backup = fru_read(fru_id) -> save backup.bin            # ABORT if backup fails
preview_and_confirm(steps)                              # §3
run_pre_write_hooks(profile)                            # §5 (e.g. A+X unlock)
try:
    apply_write(field or block)
    after = fru_read(fru_id)                            # or fru print
    verify(after == intended, untouched areas stable)   # else mark FAILED
finally:
    run_post_write_hooks(profile)   # MUST run even on failure (lock-back)
report(success/failure, keep backup.bin either way)
```
Key principles seen in comparable safe-flash tooling:
- **Never delete the backup automatically**; it's the only recovery path for an irreversible write.
- **Abort early if backup fails** — no backup, no write.
- **Verify before declaring success**; an ipmitool exit code 0 does not guarantee the bytes landed (esp. with OEM raw / write-protect interplay), so the read-back is the real gate.
- For OEM raw flow (huawei/openubmc): the `0x06` commit is mandatory and the read (`0x05`) can be used for field-level verify; treat "commit succeeded" and "read-back matches" as separate checks.

---

## 5. Guaranteed "must-run-on-failure" cleanup (lock-back) hooks

The `openbmc-ax` post-write hooks (re-lock write protection) and the HuaKun BMC-board GPIO lock (`raw 0x3a 0x12 <gpio> 0x01`) MUST execute even if the write throws/fails — otherwise the device is left unlocked. This is classic guaranteed-teardown territory.

Patterns (by stack):
- **Rust:** RAII guard / `Drop` to run lock-back on scope exit, or `scopeguard::defer!`. Plain `?`-propagation will skip a normal post step, so the teardown must be in `Drop`/`defer`, not after the fallible call. Wrap so teardown runs on both `Ok` and `Err` and even on panic (Drop runs during unwind).
- **Node:** `try { write } finally { await lockBack() }`. Because cleanup is async, `finally` must `await`; don't put it after the `try` (a throw would skip it). Guard against the process exiting before teardown.
- **Go:** `defer lockBack()` immediately after a successful unlock; `defer` runs on normal return and on panic. Capture/return the teardown error too.

Design recommendations specific to FRUBench:
- Model hooks as an **ordered list of steps**, each tagged `{phase: pre|post, must_run_on_failure: bool}`. Run pre-hooks, then the write, then ALWAYS run post-hooks whose `must_run_on_failure` is true — independent of write success. This matches the requirement doc's explicit `must_run_on_failure=true` flag and keeps the policy data-driven per profile rather than hard-coded in control flow.
- **Teardown errors are themselves critical.** If lock-back fails, surface a loud, distinct error ("DEVICE MAY BE LEFT UNLOCKED — manual re-lock required: <cmd>") and record it; do not swallow it under the original write error. Consider best-effort retry of the lock-back step.
- **Pre-hook failure** should generally abort before the write (don't write into a half-unlocked state), but post-hooks for any pre-hook that *did* run may still need to fire to undo partial state — model each pre-step with its paired post-step.
- Avoid relying on a single shell `trap`; encode the teardown in the host language's guaranteed-cleanup primitive so a crash mid-sequence still attempts re-lock.
- For HuaKun's Redfish unlock (board fru_id 0): the unlock is a separate POST with `If-Match: <ETag>`; pair it with a corresponding re-lock POST as a must-run post-hook, and treat TLS/self-signed handling as a per-profile toggle.

---

## 6. Detecting ipmitool presence/version, and absence handling

- **Presence + version:** run `ipmitool -V`, which prints e.g. `ipmitool version 1.8.19` and exits 0. Use this as both a "is it installed / on PATH" probe and a version gate. If the spawn fails with ENOENT (Rust `ErrorKind::NotFound`, Node `error.code === 'ENOENT'`, Go `exec.ErrNotFound`/`errors.Is(err, exec.ErrNotFound)`), ipmitool isn't on PATH.
- **Capability gating by version:** some subcommands/options vary by version and build (e.g. `-E` handling, certain `fru edit field` behaviors, OEM raw availability). Parse the version from `-V` and gate features / warn. **[VERIFY]** the minimum version that reliably supports `fru edit field` and `-E` for the target distros.
- **Graceful absence:** on startup probe once; if missing, show an actionable message ("ipmitool not found on PATH — install via your package manager / point FRUBench at an ipmitool binary") and let the user configure an explicit path. Persist the resolved path. Don't crash; degrade to a clearly-disabled state.
- **Bundle vs require system install (tradeoffs):**
  - *Require system install*: simplest legally/maintenance-wise; ipmitool is GPL-licensed and ubiquitous on Linux (`apt install ipmitool`, `yum install ipmitool`). Risk: not present on Windows by default; version drift across machines.
  - *Bundle (sidecar)*: deterministic version, works on machines without it. Costs: must ship per-OS/arch binaries (Tauri sidecar / Electron extraResources), keep them patched, and respect ipmitool's GPL distribution terms (provide/offer source). Windows ipmitool builds exist but are less common and may behave differently. **[VERIFY]** Windows availability/behavior for `lanplus` + `fru` on the chosen build.
  - *Hybrid (recommended)*: prefer a user-configured path → bundled sidecar → PATH fallback. Always show the detected version in the UI so operators can confirm what they're driving.

---

## 7. Parsing `ipmitool fru print` output (semi-structured text)

`ipmitool fru print [<id>]` emits human-oriented text, NOT JSON/XML — there is **no built-in structured/JSON output** in stock ipmitool. **[VERIFY]** (no machine-readable flag exists in mainline as of known versions). Typical shape:
```
FRU Device Description : Builtin FRU Device (ID 0)
 Chassis Type          : Rack Mount Chassis
 Chassis Part Number   : R2208
 Chassis Serial        : CN12345
 Board Mfg             : Acme
 Board Product         : Mainboard
 Board Serial          : SN0001
 Product Manufacturer  : Acme
 Product Serial        : PSN999
 Product Asset Tag     : ASSET-1
```
Known gotchas when parsing:
- **`key : value` with variable whitespace.** Split on the FIRST ` : ` / first colon, then trim both sides. Don't assume fixed column widths.
- **Multiple FRU devices**: `fru print` (no id) lists several blocks separated by blank lines, each starting with `FRU Device Description : ... (ID N)`. Parse per-block; capture the ID.
- **Missing / empty fields are often omitted entirely** rather than shown blank — so absence of a line means "not present," which matters because `fru edit field` "can only edit existing, non-empty fields" (per requirements §1.3). The parser must distinguish "field absent" from "field empty."
- **Label drift across BMC vendors/versions**: labels like `Board Serial` vs `Board Serial Number`, custom/extra fields (`Board Extra`, OEM fields) vary. Map by canonical field via a per-profile alias table rather than exact English-string matching; cross-check against the section/index model in requirements §1.3.
- **Non-ASCII / spaces / trailing junk** in values: keep raw bytes for verify; the text print may not round-trip exotic bytes — for byte-exact verify prefer `fru read <id> <bin>` and compare the binary, using text print for human display only.
- **Localization / warnings**: error/warning lines (e.g. `Unable to read FRU`) can be interleaved; route stderr separately and don't feed it to the field parser.
- Recommendation: treat `fru print` as a display/field-level-verify source and treat `fru read` (binary) as the source of truth for backup and byte-level verification.

---

## Recommendations for FRUBench

1. **Always spawn ipmitool with an argv array** (Rust `Command::args`, Node `spawn`/`execFile`, Go `exec.Command`); never `sh -c` / `shell: true`. Keep ONE structured step model (argv + secret-position) as the source for execution, preview, and logs.
2. **Default to `-E` + per-child `IPMI_PASSWORD`** to keep the password out of `ps`/proc argv. Fall back to a 0600 temp `-f` file (deleted in guaranteed teardown) only if a build ignores `-E`. Keep the credential in session memory only; never log it.
3. **Preview every step, masked.** With `-E` the preview is naturally pw-free; centralize a "render-for-humans" masker (mask by argv position) so logs and errors are also safe. Show all steps including backup and `must_run_on_failure` hooks.
4. **Enforce backup → write → read-back-verify.** `fru read` to a kept, timestamped `.bin` before any write; abort if backup fails; verify by re-reading (field via `fru print`, bytes via `fru read`) before declaring success; never auto-delete backups.
5. **Encode hooks as a data-driven ordered list with `must_run_on_failure`,** executed via the language's guaranteed-teardown primitive (Rust `Drop`/`scopeguard`, Go `defer`, JS `try/finally` with `await`). Surface lock-back failures loudly ("device may be left unlocked").
6. **Probe `ipmitool -V` at startup**; handle ENOENT gracefully with a configurable path; prefer hybrid resolution (configured path → bundled sidecar → PATH) and display the detected version. Mind GPL terms if bundling and verify Windows `lanplus`/`fru` behavior.
7. **Parse `fru print` defensively** (split on first colon, per-block IDs, absent≠empty, per-profile label aliases); use binary `fru read` as the source of truth for backup and byte-exact verification.

## Caveats / Not Found

- External web/code search tools were unavailable this session; all external guidance is from established knowledge, not freshly fetched docs. Re-verify all **[VERIFY]** items against the live ipmitool man page and the specific build/version targeted (esp. `-E` env var name(s), version-gated `fru edit field`/`-E` support, Windows availability, and absence of any structured-output flag).
- No existing FRUBench source code to cite (greenfield; only `docs/REQUIREMENTS.md` + PRD). Code sketches above are illustrative patterns, not repo references.
- Profile-specific exact byte semantics (A+X `0x3a` opcodes, HuaKun GPIO numbers, Huawei OEM area/field maps) come from `docs/REQUIREMENTS.md` and were not independently verified against vendor docs.
