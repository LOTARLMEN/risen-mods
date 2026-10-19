---
name: risen-live-bridge
description: Query and change the RUNNING Risen game from a shell through the dev live bridge (`risen live <verb>`) - hero status/teleport, entities near the hero by GUID, move/rotate objects, time and weather - and update the bridge's verbs without restarting the game. Use whenever a task needs live game state or an in-game check that a command can do instead of the user.
---

# Live bridge: work in the running game

Reference: `notes/live-bridge.md` (verbs, protocol, engine facts). Client: `.\rust\target\release\risen.exe live`
from the repo root (PowerShell). Needs the game running with `bin\mods\live_bridge.dll` and
`bin\mods\live\live_verbs.dll`; `ping` tells whether it is up.

## Context rules (user 2026-10-17: don't flood the context, don't waste tokens)
- Ask only what the step needs: `status` first; `near` with a small `--radius` / `--limit` (default 20 m, 20)
  and `--kind` / `--name` filters; `show <guid>` only for the one entity you act on.
- Never loop `near --all` over a big radius into the context; if you need bulk data, write a script that
  calls the bridge and prints a summary.
- Changing verbs answer in one line - don't re-query `show` after every change unless the value matters.
- The game never pushes data; there is nothing to poll. Verbose detail goes to `bin\mods\RisenMods.log`
  (one line per request): grep it, don't read it whole.
- `frame [--width 960]`: only on request, downscaled, one per visual check, game frame only.
  Reply is `{"ok":true,"path":"...png"}`; inspect that file with view_image when needed.
  Width 64..2560, never upscaled; PNGs in `build/live/`. No Present in 2 s -> timeout, no saved frame.
  A sandbox may deny the game's named pipe (OS error 5): use approved escalation for the CLI, don't change pipe ACLs.

## Typical flow
1. `risen live ping` → `risen live status` (world `G3_Startup` = main menu, hero null = no game loaded).
   The user starts a test world with the "Тест" button; the agent cannot click in the game.
2. Find: `risen live near --radius 1500 --kind object --name Crate` → take the GUID.
3. Act: `risen live move <guid> ~0 ~100 ~0`, `risen live rotate <guid> ~45`, `teleport`, `look`, `time 12:00`,
   `weather Stormy_Rain` / `weather off` (weather needs World Debug on).
   Create one: `risen live spawn Chicken` (3 m ahead/+50 cm) or `spawn Obj_Dec_Crate_01 ~200 ~2 ~0 45`.
   Exact engine name, no path/extension (find via offline `risen templates <filter>`); max 100 m from hero.
   Coordinates/yaw may be relative to hero. Reply GUID/name/kind/pos; no automatic ground snap or overlap test.
   Only one entity per command; ordinary template physics may leave placed objects suspended.
   `risen live climbable <guid> on|off` changes the native climbing permission (omit on/off to query).
   Reply includes stored/effective flags; motion selection still depends on height/clearance and player input.
   `risen live freeze <guid>` / `release <guid>` locks/unlocks loose rigid-body items or dynamic objects;
   release enables gravity and wakes the body. `rigid <guid> [mass-kg]` adds a body initially frozen to a
   unit-scale dynamic object with one enabled, instance-owned box. It keeps the Static support box and adds
   its Dynamic clone to the same actor: one group alone failed ground, character sides or standing tests.
   `physics <guid>` inspects filters. `recover <guid> x y z` freezes and returns a fallen rigid object;
   `rigid-repair <guid>` upgrades a previous single-box conversion, leaving it frozen.
   `floor` reads cached hero floor state; explicit `floor refresh` recomputes it with the native API.
   `floor idle-on|idle-off` changes CanBePushedWhileIdle (original hero value false; leave it false).
   Host 0.8.1 `support [on|off]` toggles native floor invalidation + idle-to-locomotion wake when rigid
   support moves. User confirmed 1 m/2 m drops, landing atop crate; hero falls slower, so do not claim
   rigid attachment or general moving platforms. `floor wake` is a one-shot diagnostic.
   See notes/live-moving-support.md for native guards, failed attempts and limits. Host changes need restart.
4. Warn the user before an in-game test and explain what to watch; coordinate short events (falling objects)
   so they are looking at the game before triggering them (user instruction 2026-10-17).
   Visual result = `risen live frame` + inspect the returned PNG for appearance; hands-on feel/collision judgement
   still comes from the user. Record agent visual checks and user-confirmed results separately per risen-devlog.
5. Live changes vanish without a save; don't save for the user. Latest user instruction 2026-10-19:
   close Risen after a completed test/test session without asking again. This replaces the earlier rule
   to leave it running after tests. Keep it open between steps of the same ongoing test/live reload,
   then close gracefully by exact bin/Risen.exe path and verify exit. Respect an explicit request to
   keep playing; loaded host/mod deployment, data edits or a restart test may require earlier closure.

## Changing verbs without a restart
1. Edit `mods/live-verbs/main.cpp` (keep its rules: no hooks/threads/subclassing, no pointers across calls),
   bump `kVersion`.
2. `cmd /c "<repo>\build.bat"` → exit 0, no warnings.
3. Back up `..\bin\mods\live\live_verbs.dll` into `backup\deploy-<time>\`, copy
   `build\bin\mods\live_verbs.dll` to `..\bin\mods\live\` - allowed while the game runs (the host uses a copy).
4. `risen live reload` → `{"ok":true,"verbs":"<new version>"}`; on an error the old verbs keep working.
Changes to `mods/live-bridge` (host), hooks or other mods still need the normal closed-game deploy
(skill risen-deploy-test). Never put `live_verbs.dll` into `bin\mods\` itself.
