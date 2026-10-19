# Moving crate support

## Continued 2026-10-19

**Current result:** idle hanging is fixed in host 0.8.1 (build 07:57:14,
backup/deploy-20261019-075831). Besides deferred floor invalidation, the handler calls native
SetMovementMode(4) for an idle hero whose rigid support moved. Normal locomotion and collision/height
checks then run; the engine returns to idle after landing. No mass/gravity/pose writes.
15 callback checks, 11 API exports and four PE identities passed; full build clean.

At 07:59 user confirmed a 1 m drop: "Да, я упал вместе с ящиком", but hero fell slightly slower.
At 08:01 user confirmed a 2 m drop: "Да, приземлился сверху". Both without player movement during drop.
Crate `{7261B631-83E7-440B-9674-DA6047B3E0B2}`: initial Y=101 / 201, hero Y=172 / 272;
crate landed at -2.1, native top/floor 68.66. This is independent descent, not rigid attachment.
2 m samples show a temporary gap: about 44.72 cm at 488 ms, 8.61 cm at 1035 ms. Hero and crate reads
are sequential, so these are approximate gaps. See `build/tests/live-support/20261019-0754/drop-2m.json`
and `automatic-wake-RisenMods.log`. Other shapes, rotating/horizontal platforms and save/load untested.
Game left running. User requested future interaction tests for physical crates/slabs; tracked in TODO.

### Earlier attempts during this session

Host 0.8.0 `support.cpp` installed (build 07:37:28, backup/deploy-20261019-073828).
The Game.dll GetEntityFlags IAT hook filters exactly the return address in character OnProcess
(+0x8eda84). For an idle hero with rigid support whose matrix differs from native SaveFrameStates
(PS+0x210), MarkSpatialStateAsUninited(false) only requests the normal floor query later in that frame.
PE identities, call sites and field layouts are checked. `live support [on|off]` reports counters.
No pointers/poses are retained and CanBePushedWhileIdle stays false.

FAILED live test 07:47: hero stood idle on crate `{F0464A40-DA34-4E87-8BDA-7AEDDEE56A2E}` at Y=171.79,
crate Y=101. On release crate landed at -2.1; hero remained at 171.79. Floor updated to 68.66;
133 floor invalidations prove the callback ran. USER CONFIRMED "Да, герой висит".
Explicit `floor check` also did not release him in this test. Cache invalidation alone is insufficient.

Further native findings: ContributeFloorMovements discards support point velocities >=100 cm/s
(Game +0x8dfdd5 constant at +0xf63330 is 100.0). ProcessControledTranslation's idle branch zeros velocity,
and native idle body flags can remain applied. Preparing an explicit `floor wake` experiment using
SetMovementMode(4), the same transition CheckChangedMovementStates uses when idle support is invalid.
Verbs 0.9.6 built 07:51:41, backup/deploy-20261019-075358, hot-reloaded; 89 exports/95 handler checks.
At 07:56, after another drop (hero 172.00, floor 68.66), `floor wake` changed native mode 1->4;
after 800 ms hero was 68.66, native mode 1 again. This demonstrates the idle branch blocks translation.
No continuous riding success claimed from this one-shot release. Preparing host 0.8.1 which calls this
native setter together with deferred floor invalidation only when the idle hero's rigid support moved.
Evidence: `build/tests/live-support/20261019-0754/cache-only-RisenMods.log`.

## Previous session (2026-10-17 14:25)

User asked to defer further investigation because the five-hour quota was almost exhausted. Do not call
this solved. The desired final test is a hero standing still on a crate while it falls, remaining on top
after landing. Warn and coordinate with the user before every drop. Keep the game running for live work.

## Confirmed state

- Testlevel_Plane, crate GUID `{584D172F-B62B-42F4-94B9-05486207C360}`.
- Native 25 kg body, collision PS Group=Dynamic(2), two identical boxes in one actor: original Static(1)
  for character support and a cloned Dynamic(2) box for ground contacts. No extra proxy entity.
- User confirmed: falls onto the plane; can be pushed and rolls/moves; character side collision works;
  can stand securely on top and climb onto the raised crate. These are separate from successful riding.
- FAILED riding: crate falls, idle hero remains hanging at the old height. One small player step releases
  the hero downward. Latest game state was left running, crate released, hero still at Y=168.66.
- Installed payload `bin/mods/live/live_verbs.dll` 0.9.4, build **14:19:05**;
  backup `backup/deploy-20261017-141934/manifest.json`. Host stays 0.7.0. 22 other mod DLL/INI hashes preserved.
- Full C++ build passed without warnings; `tools/check-live-spawn.bat`: 85 native exports / 92 checks passed.
  These checks do not prove moving-platform gameplay. Work remains uncommitted.

## Evidence and hypotheses already tested

0.9.0 added the body but kept shape group Static(1): fell through the ground, Y=101 -> -3785.
0.9.1 changed shape group to Dynamic(2): lands at Y=-2.1, but hero walks through it.
0.9.2 used Movement(6): side collision works, but hero falls through the top and gets stuck.
0.9.3 added Static support plus a Dynamic box clone: standing/pushing work, riding still fails.
See `notes/live-bridge.md` for native factory/reference ownership and filter details.

0.9.4 diagnostic experiment: native CanBePushedWhileIdle was false. Enabling it did NOT solve riding.
Restored **false** with `floor idle-off` at 14:25; do not leave the experimental hero setting enabled.
The first apparent coordinate success happened after player movement; the controlled no-input retest failed:

| Sample | hero Y | cached/native floor Y | standing | push_idle |
|---|---:|---:|---|---|
| After crate drop, no player input | 168.66 | 168.66 | true | true |
| Immediately after explicit `floor refresh` | 168.66 | 68.66 | true | true |
| Next request, still no player input | 168.66 | 68.66 | true | true |
| After restoring `floor idle-off` | 168.66 | 68.66 | true | false |

Thus the native floor cache was stale, but recomputing it ONCE alone also does not move the idle hero.
Do not replace the desired continuous riding behavior with a post-drop teleport or a shell polling loop.

- Log snapshot: `build/tests/live-physics/rigid-body-RisenMods.log` (includes requests/replies and timestamps).
- User-requested game frame: `build/live/frame-20261017-141521-145-16264-1.png` (inspected: hero above crate).
- No-input retest frame: `build/live/frame-20261017-142414-009-16264-2.png` (captured before native refresh).
- Physical crate moved while user pushed it: last prepared lift position was roughly `[4968,168,2831]`,
  yaw ~57, rolled/tilted pose retained. Do not assume its initial `[1207,101,278]` position remains current.

## Next investigation

Inspect native idle movement/body state and the current floor entity, then fix normal update behavior.
Do not assume a successful floor-height query proves the hero mesh moved; capture before any player step.

- `floor` reads cached native FloorY, hero world Y, standing, idle permission and **goal-ground** GUID.
  Goal-ground is NOT the current floor entity (was empty); add a separate current-floor query if needed.
- Current floor entity is `gSSpatialState`'s proxy at +0x30; Script `GetFloorEntity` proves the layout, but
  that Script getter also recomputes spatial state. For a non-mutating query use native proxy GetEntity with
  verified layout/bytes. `gCCharacterMovement_PS::GetSpatialState const` returns PS+0x130; first float=FloorY.
- Game `CheckChangedMovementStates` (0x8e53f0) compares floor proxies at PS+0x160/+0x200 and world matrices,
  sets PS+0x1fb when the support moves (see 0x8e5848..0x8e5966). It also tests support entity-flags bit 0x100
  at 0x8e54e6..0x8e551f; its exact meaning was NOT established. Do not blindly modify flags/fields.
- `ContributeFloorMovements` (0x8dfd60) reads that flag and queries the support body's velocity at a point.
- `ProcessControledMovements` (0x8ed930) adds body flag 0x0e when idle and CanBePushedWhileIdle=false.
  The property setter alone might not clear an already-applied runtime flag; NOT yet verified.
- Native Engine exports exist for `RemoveBodyFlag`, `AddBodyFlag`, `ContainsBodyFlag`, Get/SetIsSleeping,
  plus the existing wake-counter API. Inspect/check before use; ordinary freeze/release deliberately refuses hero.
- `SetCurrentPosition` (0x8edfb0) drives the body and fixed-step translation; investigate the idle path before
  introducing hooks. `MarkSpatialStateAsUninited(true)` (0x8f4e60) is already exposed as `floor refresh`.

Relevant code: `mods/live-verbs/main.cpp` (MakeRigid/RepairRigid/FloorInfo), `shared/rigid_body.h`,
`tools/check-live-spawn.py`, `tools/live-spawn-check.cpp`. Recon helper `build/recon/character-fields.py`
finds references to PS fields 0xa8 and 0x1fb. Build/recon artifacts are local/ignored; evidence above matters.
