# Live bridge — drive the running game from a shell (TODO 7.1)

Dev-only, never packaged (no README). Steam Risen x64 Rev. 2045; host 0.7.0, installed verbs 0.9.4 (14:19:05).
In-game results and remaining limitations are recorded below and in DEVELOPMENT_LOG.md.

## Parts
| File | Role | Replace while the game runs? |
|---|---|---|
| `bin\mods\live_bridge.dll` (`mods/live-bridge`) | host: named pipe, game-thread hand-over, `reload` | no (loaded by the loader) |
| `bin\mods\live\live_verbs.dll` (`mods/live-verbs`) | engine verbs, API resolution, JSON (host owns reload/frame) | **yes**, then `risen live reload` |
| `risen live` (`rust/risen-cli/src/live.rs`) | client | — |

The host loads a shadow copy `live_verbs.loaded-<pid>-<n>.dll`, so the deployed file is never locked; `reload`
copies + loads the new file first and frees the old copy only if the new one is compatible (exports
`LiveHandle`, `LiveVersion`, `LiveReplySize`). Old copies are deleted at the next start. `build.bat deploy`
puts `live_verbs.dll` into `bin\mods\live\` (the loader must never load it: it is not a mod).

Rules for `live_verbs.dll`: no hooks, threads, window subclassing or hub registrations, and no engine pointer
kept between calls — it can be unloaded after any request. Anything that needs a hook (frame capture via the
D3D9 hook, IAT hooks) belongs to the host, which then needs a game restart to update.

## Protocol
Pipe `\\.\pipe\RisenLive`, local clients only, one client at a time. One JSON line in, one JSON line out:
`{"cmd":"<verb>","args":["..",..]}` → `{"ok":true,...}` / `{"ok":false,"err":"..."}`. At most 8 args,
63 bytes each. Requests run in the game window procedure; if the game thread does not answer in 2 s (loading
screen) the reply is `timeout`. `frame` waits for Present directly instead; encoding runs on the pipe worker.
Host requests reject malformed JSON, duplicate/unknown fields, >8 args or strings exceeding their limits;
oversized lines are rejected, never executed as a truncated prefix.
Every request + reply (first 300 chars) + time is one line in `RisenMods.log`.
The game never sends anything by itself.

## Verbs
Positions are cm, Y up; yaw degrees, 0 = +Z, 90 = +X (confirmed by walking). `~` = relative (`~0 ~200 ~0`).

| Verb | Reply / effect |
|---|---|
| `ping` | verbs version, game build check (PE timestamps of Game/Script/Engine) |
| `status` | world (`G3_Startup` = main menu), hero pos + yaw or null, dialog, day, time |
| `teleport x y z [yaw]` | Entity::MoveTo on the hero; camera follows, physics/navigation in sync |
| `look <yaw\|~d>` | turn the hero in place |
| `near [--radius 2000] [--limit 20] [--kind item\|npc\|object] [--name part] [--all]` | nearest entities: guid, name, kind, pos, distance; default = spawned (processing range) and not carried |
| `show <guid>` | one entity: dynamic, processing, carried, pos, yaw, rotation rows (with scale), distance |
| `move <guid> x y z` | Entity::MoveTo, rotation kept; collision follows (user jumped onto a moved crate) |
| `rotate <guid> <yaw\|~d>` | around world Y, tilt and scale kept |
| `time HH:MM` | world clock (saved with the game, affects NPC schedules) |
| `weather on\|off\|list\|<state>` | via World Debug (must be on; a test start enables it). `Stormy_Rain` = rain + thunderstorm, `Foggy` = fog |
| `reload` | host verb: load a new `live_verbs.dll` |
| `frame [--width 960]` | host verb: one game backbuffer to `build/live/frame-<time>-<pid>-<n>.png`; reply `{"ok":true,"path":"<absolute UTF-8 path>"}` |
| `spawn <template> [x y z [yaw]]` | one entity from an exact engine template name; defaults to 300 cm ahead and 50 cm up from hero; `~` relative to hero; reply GUID/name/kind/pos |
| `climbable <guid> [on\|off]` | query/toggle the collision shape's native IsClimbable property; reply previous, stored and effective flags |
| `freeze <guid>` / `release <guid>` | lock/unlock a loose rigid-body item or dynamic object; release enables gravity and wakes it; reply flags/physics/gravity |
| `rigid <guid> [mass-kg]` | add a native body, initially frozen (default 25 kg); unit-scale dynamic object with one instance-owned box collider only |
| `physics <guid>` | inspect body flags/mass, actor/shape groups and scene collision filters; also works on cached-out entities |
| `recover <guid> x y z` | freeze and return a fallen rigid object; destination within 100 m of hero, source within 100 m horizontally; NPCs/items refused |
| `rigid-repair <guid>` | repair a previous crate conversion's shape filter; leave frozen before a separate release |
| `floor [refresh\|check\|wake\|idle-on\|idle-off]` | hero/floor Y, native mode, current/previous support and idle-push permission; default read-only; wake is an explicit idle-to-locomotion diagnostic |
| `nav-target <npc-guid> <path-guid> [x y z]` | compare native route queries with the flag clear and set, then restore the live flag |
| `nav-target start` | post a standard new-game request from the startup menu for the route probe |
| `nav-door <door-guid>` | read both NavHelper proxies, query the marker position, and show the live Door/NavPath pairing in World |
| `nav-door marker <marker-guid>` | query the native area at a named `Nav_Path_Door_Helper` Billboard in World |
| `nav-door compare <door-guid> <marker-guid>` | compare the live segment and both factor fields with the native marker projection and count Door owners of the path |
| `nav-path-edit start` | start the configured test world through the test-start module from the startup menu |
| `nav-path-edit test` | compare the one reviewed Testlevel path before and after a temporary point move and after exact restoration |
| `nav-path-edit loaded` | read the fixture points, compiled-data mode, network index and six intersection vectors without changing the path |
| `nav-path-edit door [gate]` | compare the blue door or temple gate's live path binding, bounds-point projection and cached Interaction area in Testlevel |
| `nav-path-edit monastery test` or `nav-path-edit monastery-exclusion test` | compare the reviewed World paths before, during and after the temporary first-point move. Check the live Door bindings. Replace `test` with `loaded` to read the stock geometry and cache state. |
| `nav-path-edit crossing <zone> <six float words>` | run the native first-crossing query in a reviewed zone of the loaded fixture world with two X/Y/Z points encoded as eight-digit float words |
| `nav-label [name [GUID]]` | Read `SP_Monastery` by default in World. Compare name and GUID lookup and report Label presence, pose, compiled mode and the stored and fresh FreePoint results. Verbs 0.9.21 also read the reviewed `SP_Start` owners in World and Testlevel. Give each `SP_EnterBeach` owner's GUID to read it individually. |
| `nav-label-names <name>` | Read the first name lookup result and the full ordered script result for `SP_Start`, `SP_EnterBeach` or `SP_EnterHarbour` in World or Testlevel. Verbs 0.9.24 also accept `Hlp_Story_RupertParty_04a` for the World marker check. |
| `nav-label-guid <GUID>` | Read a FreePoint by its full entity ID in World or Testlevel. Return the actual name, exact pose, Label presence, compiled mode, and stored and fresh navigation results. Available in verbs 0.9.22. |
| `nav-guard-point <NPC_GUID>` | Read the NPC's GuardPoint in World. Return the NPC ID, the ID stored in its entity proxy and the ID resolved by the native getter. Available in verbs 0.9.22. |
| `nav-story-point <GUID>` | Read a story FreePoint and its MapInfo bitmap name, tooltip key and rotation flag. Available in verbs 0.9.24. |
| `nav-story-quest <name>` | Resolve a loaded World quest's markers through a private native map. Return marker owner IDs and exact projected coordinate bits. Available in verbs 0.9.24. |
| `mesh-bounds <GUID> [prefetch 0-3]` | Read the four static mesh slots, their states and exact box bits. Compare the current mesh callback box with the owner's stored local, world and tree boxes. In Testlevel, `prefetch` requests a synchronous native load for a header or pending slot and returns both snapshots. Available in verbs 0.9.26. |
| `mesh-bounds <GUID> refresh` | Run `UpdateBoundary` twice on the reviewed Testlevel church fixture. Return the mesh, local, world and tree boxes, the parent and child trees, and the owner transform. Available in verbs 0.9.27. |
| `collider-adapt spawn` then `collider-adapt <GUID> off\|local\|tree` | Spawn a temporary crate in Testlevel_Plane. Resolve its attached box on every request. Read back the live center and half-extents around the native boundary callback and restore the mode and scale. Available in verbs 0.9.30. |
| `collider-adapt <GUID> replay-local\|replay-local-tree\|replay-tree-local` | Use the crate from `collider-adapt spawn`. Fill its empty buffer with the native append functions. Compare the live shape before and after native execution. Available in verbs 0.9.33. |
| `collider-adapt <GUID> queued-local\|queued-local-tree\|queued-tree-local` | Use the same crate in an armed Testlevel_Plane test. Hold the native SDK lock with a Test Start 0.2 worker while the game thread calls the collider callback. Release and fetch before executing the queued commands. Available in verbs 0.9.34. |
| `collider-adapt spawn-capsule\|spawn-sara`, then use the same mode commands | Spawn Chicken or Sara in Testlevel_Plane. Read the live center, radius and cylinder height. The final word in the geometry array is zero for a capsule. Available in verbs 0.9.37. |
| `collider-adapt <GUID> replay-tall` | Use a spawned capsule fixture in Testlevel_Plane. Submit the explicit source box in `fixture_box` through the native append functions and read the live geometry after execution. Available in verbs 0.9.37. |
| `collider-adapt <GUID> add-sphere`, then use the same mode commands | Add a temporary sphere to the crate and rebuild its physics object in Testlevel_Plane. Read the live center and radius. The two unused geometry words are zero. Available in verbs 0.9.39. |
| `collider-adapt <GUID> attachment` | Use the temporary one-box crate in Testlevel_Plane. Check five native skip conditions. Read the live shape and queue counts after restoring each temporary field. Available in verbs 0.9.39. |
| `collider-adapt spawn-triangle\|spawn-convex`, then use the same mode commands | Spawn the stock ship or Oldmine gate in Testlevel_Plane. Read the live position and compare the cooked mesh reference within each request. The three unused geometry words are zero. Available in verbs 0.9.40. |
| `template-bounds <GUID>` | Read the creator ID, attached set count, matrices and boxes of an exact dynamic owner in Testlevel_Plane. Returns up to 16 nodes in breadth-first order with sibling order preserved. Available in verbs 0.9.41. |
| `spawn-compound-fixture <fixture> [x y z [yaw]]` | Load a stock template by its virtual path and verify the root ID before temporary creation in Testlevel_Plane. Returns the root GUID for `template-bounds`. `stone` selects `MT_Nature_Stone_01.tple` since 0.9.42. Verbs 0.9.43 adds `urn` for `Obj_Dec_Temple_Urn_01(2).tple` and `bones` for `Obj_Nat_Bone_Pile_01(2).tple`. |
| `spawn-anchor-fixture anchor\|point [x y z [yaw]]` | Create a temporary `Anchor_Event` or `FP_Pace` by exact template name in Testlevel_Plane. Available in verbs 0.9.44. |
| `anchor-bounds <anchor GUID> <point GUID>` | Inspect Anchor membership and boundary results before and after attaching the temporary point, after an explicit refresh, and after restoring its original parent. Requires the two exact temporary fixtures in Testlevel_Plane. Available in verbs 0.9.44. |
| `spawn-particle-fixture independent\|relative [x y z [yaw]]` | Create a temporary stock fire emitter in Testlevel_Plane. `independent` uses world coordinates and `relative` uses owner coordinates. Available in verbs 0.9.45. |
| `particle-bounds <fixture GUID> [reset]` | Read the particle records, callback box and refreshed owner boxes for the temporary emitter in Testlevel_Plane. The optional reset clears the fixture's particle buffer before readback. Available in verbs 0.9.45. |
| `spawn-particle-master-fixture titan [x y z [yaw]]` | Create a temporary stock Titan appearance emitter in Testlevel_Plane. Available in verbs 0.9.48. |
| `particle-master-bounds state` or `particle-master-bounds owner <master GUID>` | Read the Titan creator's shared master registry or check a temporary owner's kill flag and queue membership in Testlevel_Plane. Available in verbs 0.9.48. |
| `particle-master-bounds <fixture GUID> [marker\|remove]` | Read delegated and refreshed boxes on a registered temporary Titan instance. `marker` measures a temporary asymmetric master box and restores both local boxes. `remove` requests native deletion of the instance. Available in verbs 0.9.48. |
| `light-streaks-bounds` | Compare two stock mesh rebuilds and a length-only edit on a detached LightStreaks set in Testlevel_Plane. Report resource states, cached boxes, and closing-vertex observations. Tail diagnostics require verbs 0.9.51 or later. |
| `tree-billboard-bounds` | Exercise six resource bindings on a detached tree billboard in Testlevel_Plane. Report the assigned name, bound resource state and both boundary callback results. Requires verbs 0.9.55 or later. |
| `tree-billboard-owner-bounds 0\|1` | Exercise a billboard attached to a private dynamic child in Testlevel_Plane. Compare its callback, local and world boxes, and the parent tree before and after explicit refresh. Select the translated or rotated pose. Requires verbs 0.9.56 or later. |
| `physics-scene` | Read the active scene in G3_Startup, Testlevel_Plane or Testlevel_Physics. Return the World_MCP scene class, gravity, timing, SDK parameters, shape-group pairs and actor-pair notification flags. Requires verbs 0.9.57 or later. |
| `body-actor-rebuild <GUID>` | Exercise attachment, removal and native actor rebuild on the temporary crate from `collider-adapt spawn` in Testlevel_Plane. Return the actor and body binding at each step, then restore the crate's static physics. Requires verbs 0.9.61 or later. |
| `body-actor-state <GUID>` | Read the crate creator, authored body mass, collider groups and native actor binding in Testlevel_Plane. Requires verbs 0.9.62 or later. |
| `spawn-light-streaks-fixture window [x y z [yaw]]` | Create the temporary stock window in Testlevel_Plane. Pair it with the owner probe in verbs 0.9.53. |
| `light-streaks-owner-bounds <fixture GUID>` | Capture the temporary window's initial bounds, change MaxLenght and Mesh, and compare immediate and explicit owner refresh. Available in verbs 0.9.53. |
| `support [on\|off]` | host: query/toggle native idle-support update; process/floor-invalidation counters; installed on the first game-thread bridge request |

Refusals: no hero / dialog camera; `move`/`rotate` refuse the hero, carried items, not spawned entities and
anything farther than 100 m. Changes are live only: they vanish unless the user saves; a save keeps them
(not tested for moved objects yet).

## NavPath target probe

Verbs 0.9.7 adds the Rev.2045 route probe for a loaded World. Pass the native entity and path GUIDs. With coordinates, the probe checks point queries. Omit coordinates to compare a point query at the hero's position and an entity query to the hero. The source must have Navigation and occupy a different area. The requested destination must resolve to the exact path ID. Both flag values are tested synchronously and the original byte is restored on exit from the call. No game object pointer is retained.

Run `python -I tools/check-live-nav-target.py` to check the nine native exports, seven runtime byte guards and player argument forwarding. The four stock sample paths and results are documented in `notes/navigation-authoring-review.md`.

Run `python -I tools/check-live-nav-door.py` to verify the Door/NavPath accessors and
match the marker query arguments with the native door compiler. The probe includes
loaded doors from disabled sectors. The reply includes
the property ID metadata, the path stored on the Door, and the entity resolved by
the reciprocal NavPath proxy.

## Spawn from template (v1)
`risen live spawn Chicken` or `risen live spawn Obj_Dec_Crate_01 ~200 ~100 ~0 45`. One entity per request,
at most 100 m from the hero, finite coordinates/yaw; refuses no hero, dialog, wrong game build, unready
system sector/layer, empty/invalid name or a missing template. Names contain ASCII letters/digits/`_`/`-`,
without path or `.tple`. Find names with offline `risen templates <filter>`; the template must be registered
in the running engine. Placement is literal: no collision avoidance/ground snap, and a template's own
physics flags may leave it suspended (e.g. a placed shield). Normal entities are created with temporary=false;
new-game persistence requires a separate bake feature. Save/load of live-spawned entities is not yet verified.

Native path: Script `Template(const char*)` resolves the engine name and selects the single reference child
as vanilla scripts do. `Entity::Spawn(Template, const bCMatrix&, bool)` creates in gCWorld's system layer,
CreateFromTemplate, copies the name, SetInsertType(0), SetToWorldMatrix; true additionally SetTemporary.
Template is an 8-byte owning eCTemplateEntityProxy. The low-level spawn ABI takes hidden result in rcx,
pointer to a by-value Template copy in rdx, matrix in r8, bool in r9b; it destroys that copy on both return
branches. Keep a scoped source, native-copy a separate consumed argument, free only the source afterwards.
No entity/template pointers survive the command or DLL reload. Preflight checks mirror the native
CreateDynamicEntity refusal on world flag +0x71 and require system-sector data + system-layer context.
`tools/check-live-spawn.bat`: installed exports/ABI/import calls/proxy layout plus fake-API handler tests.

Agent verified 2026-10-17: Testlevel_Plane crate (yaw 45), shield and Chicken created with distinct GUIDs,
processing=true on crate, all visible in one game frame, requests 16 ms. Missing template/menu calls refuse.
Hot reload after creation succeeds; the crate is found by GUID afterwards. Hands-on physics/pickup and
save/load results are tracked separately in TODO/DEVELOPMENT_LOG.
User confirmed shield pickup/Chicken behaviour; could not jump onto the first crate. Its template box
Y bounds are -0.8643..70.7699 cm, IsClimbable=0; at spawn Y=99 its top was about 170 cm above the plane.
Ground-height retest uses `spawn Obj_Dec_Crate_01 ~200 ~2 ~0 0` (top about 72 cm): user confirmed an ordinary
jump onto it and standing on top. No climbing/mantling animation reported; the template flag stays unchanged.

## Freeze/release
Verbs 0.8.0: reuse `shared/rigid_body.h` (also used by World Debug). Enable physics, stop motion, assign
BodyFlag through the native Script property setter, set wake counter, sleep/wake. Freeze sets 0x7e frozen
axes and clears kinematic 0x80; release clears 0x7e/0x80/no-gravity 0x01 and preserves other bits.
Refuse no hero/dialog, NPC/hero, carried/unprocessed/more than 100 m away, missing rigid body or wrong build.
Read back BodyFlag and PhysicsEnabled. No entity/PS pointers survive the command or reload.
2026-10-17: shield C91FBE2C... held at Y=199 after move; release flags=0/gravity=true then Y=-3. User confirmed
fall/pickup: "всё отлично". Evidence `build/tests/live-physics/freeze-release-RisenMods.log`.

## Native body conversion and collision filters
CreateObject post-initializes eCRigidBody_PS (factory reference 1). AddPropertySet takes another reference;
release the factory reference on every path. SetTotalMass/PhysicsEnabled, freeze through the shared helper,
set collision PS Group=Dynamic(2), rebuild the static NxActor through DestroyPhysicObject/CreatePhysicObject.
Check native IsValid, restore pose, enter the new PS's processing range and freeze again. Failure removes
the new PS and rebuilds the original actor/groups; no persistent game pointers.

The collision PS group and each shape's group are independent. 0.9.0 changed only the former: the crate
fell through the plane (Y=101 -> -3785). Scene filter confirmed Static/Static=false, Dynamic/Static=true.
0.9.1 recovered the same GUID, changed its box group Static(1)->Dynamic(2), then the crate landed at Y=-2.1;
USER CONFIRMED landing, but could walk through it. Native Game GetSweepTestGroups includes 1,6,9,12,20,
excluding Dynamic(2). 0.9.2 selected Movement(6): scene query confirmed Movement/Static=true,
Door/Static=false. USER: side collision works, but falling through the top and becoming stuck. The
character's floor-ray selection differs from its sweep groups; the sweep list alone is insufficient.

0.9.3 keeps/restores the original Static(1) box for character floor queries and adds an identical Dynamic(2)
box to the SAME actor for physical ground contacts. bCObjectBase::Clone uses the native factory; AddShape
sets the new owner and takes a reference. Release the factory clone reference, remove the shape on rollback.
TotalMass stays 25 kg; no separate entity/proxy actor, global filter edits or pointers retained across calls.
0.9.3 (14:13:13, backup/deploy-20261017-141347) applied this to the original crate. USER CONFIRMED standing
on top, climbing onto it after a 100 cm lift, and pushing/moving the released crate. Riding drop FAILED:
crate fell, hero hung at the old height (user report + game frame `build/live/frame-20261017-141521-145-16264-1.png`).
Do not treat standing/pushing as successful moving-platform support.

0.9.4 adds floor diagnostics: native GetSpatialState's first float is FloorY (Script GetFloorY proves ABI).
Explicit refresh calls MarkSpatialStateAsUninited(true), just as the Script getter does. CanBePushedWhileIdle
uses the native property getter/setter with notifications. Default hero value was false; native controlled
movement freezes the idle body (body flag 0x0e) when velocity is zero and this permission is false. Enabled
live for a separate riding-drop retest: FAILED, user still hangs until taking a small step. A no-input test
confirmed cached floor Y=168.66; explicit refresh changed it to 68.66 but hero Y stayed 168.66, standing=true.
Restored CanBePushedWhileIdle=false at 14:25. Work deferred at user's request; resume details and evidence:
`notes/live-moving-support.md`. Those earlier versions did not solve idle hanging.

Host 0.8.1 (2026-10-19) fixes idle hanging: filter native character OnProcess's GetEntityFlags call,
compare rigid support's matrix against SaveFrameStates snapshot; on change call deferred floor-dirty
and native SetMovementMode(4) for the idle hero. Normal locomotion/collision runs once per game cycle,
returning to idle after landing. Dirty cache alone (0.8.0) failed; idle translation still zeroed velocity.
Native ContributeFloorMovements also skips support point velocities >=100 cm/s. User confirmed 1 m/2 m
drops without input, landing atop crate; hero descends slower than crate, with no rigid pose attachment.
Other shapes, horizontal/rotating supports and save/load remain untested. Guards and evidence:
`notes/live-moving-support.md`; `tools/check-live-support.bat`: 15 cases, 11 exports, 4 PE identities.

Shape mutations use the native PS SetShapeGroup (notifications + actor state buffer). OnCopyFrom of the PS
clones each shape and assigns its source PS; conversion additionally checks GetSourceShapePS==instance PS,
enabled collision/response, one box and no scale. Templates and the global filter matrix are not modified.
`tools/check-live-spawn.bat` verifies 89 exports/native ABI and runs 95 command checks, including rollback,
shape ownership/reference release, recovery bounds, dual-box repair and floor query/refresh/idle guards.
Evidence `build/tests/live-physics/`.

## Live climbable flag
Verbs 0.7.1: resolve a nearby, processing, uncarried entity by GUID on every call; refuse hero/NPC/dialog,
wrong build, missing collision shape or >100 m. Script `PSCollisionShape::operator->` gets the PS, Engine
`SetIsClimbable(bool const&)` invokes native before/after property notifications around the store at +0x44.
Read back `GetIsClimbable` and query effective `IsClimbable`; no field write or pointer retained across calls.
The flag grants permission; the game chooses the motion according to height/clearance and input.
`tools/check-live-spawn.bat` verifies all 43 resolved exports/native setter and runs 39 spawn/climbable checks.
Enabled live on test crate 584D172F-B62B-42F4-94B9-05486207C360: stored/effective false -> true confirmed;
at Y=1 no animation; after `move <guid> ~0 ~100 ~0` to Y=101 (top ~172 cm), user confirmed animation appeared.
Crate left enabled/raised, game running; exact animation mode and save/load not separately verified.
This changes the instance, not its template or on-disk world files.

## Frame capture (B5)
Only an explicit request arms capture; there is no frame stream or background sampling. Width 64..2560,
default 960, never upscale; keep aspect ratio. No Present in 2 s (e.g. minimized) returns an error and cancels
the pending read. A readback already running finishes before its buffer can be reused. A pending capture at
device Reset returns an error. D3D surfaces are local to one callback and released before it returns.

`mods/live-bridge/frame.cpp` uses `shared/d3d9_hook`'s `onBeforePresent` outside BeginScene/EndScene. Read only
GetBackBuffer; optionally resolve MSAA to a matching non-MSAA render target, then GetRenderTargetData to a
matching SYSTEMMEM surface. Supported formats: X8R8G8B8/A8R8G8B8. Copy BGRA rows with pitch, force opaque
alpha, then release D3D surfaces. The pipe worker uses Windows Imaging Component (Fant scaler, RGB PNG);
copied pixel storage is released after encoding. No desktop/window screenshot APIs. The PNG is the game's
backbuffer at our Present hook; effects applied later by a wrapper need not be included.

Hook chaining: a D3D9 factory vtable can be shared between multiple Direct3DCreate9 results. Once our
CreateDevice hook has been installed, never patch that slot again when another mod has chained above it:
that would replace our saved native target with the other mod and form a recursion loop. Publish original
targets before exposing the replacement. `tools/check-live-frame.bat` exercises this with a second fake mod,
as well as actual parser/PNG code, no-frame timeout and cancellation on reset.

Verified 2026-10-17 with installed menu.dll + ReShade d3d9.dll: main menu and Testlevel_Plane PNGs 960x540,
explicit 640 -> 640x360; requests 47–78 ms, menu overlay visible. First startup exposed the chaining loop
(evidence `build/tests/crash-20261017-131408`); fixed and regression-tested before the successful rerun.
Actual MSAA and a real device Reset during capture are not yet tested; reset cancellation is covered by a
unit check. Microsoft API constraints: [GetRenderTargetData](https://learn.microsoft.com/en-us/windows/win32/api/d3d9/nf-d3d9-idirect3ddevice9-getrendertargetdata),
[StretchRect](https://learn.microsoft.com/en-us/windows/win32/api/d3d9/nf-d3d9-idirect3ddevice9-stretchrect).

## Engine facts used (Rev. 2045)
- World name: `eCProcessibleElement::GetFileBaseName` on `gCWorld::GetCurrentWorld()` (base at offset 0,
  the copied bCString is at +0x18 — bytes checked).
- Pose: Script `Entity::GetPose` / `Entity::MoveTo(bCMatrix)`; bCMatrix = 64 bytes row-major, X axis +0x00,
  Z axis (at) +0x20, translation +0x30. Translation is cross-checked with `GetPosition` before writing.
  MoveTo = `SetToWorldMatrix` + `PSRigidBody::SetPose` + `PSNavigation::ResetAll` + `StopMovement`
  (the vanilla `Entity::Teleport` calls it).
- All entities: Game `gCWorld::EnumEntities(bool(*)(eCEntity*,void*), ctx, 1)` — enabled sectors, every layer,
  statics included; false from the callback stops. World ≈ 19800 entities, well under 16 ms.
- GUID: virtual `GetID`; its slot (41) is found at init in both `??_7eCEntity@@6B@` and
  `??_7eCDynamicEntity@@6B@`. Printed like `risen-formats::props::format_guid` (`{XXXXXXXX-...}`).
- Spawned vs loaded: entities of disabled sectors stay loaded (Testlevel_Plane lists NPCs nobody sees) but
  `Entity::IsProcessingRangeEntered` is false. Carried = item with `Entity::GetOwner` or
  `PSInteraction::IsAttachedToSlot` (hero's `Hero_Head_Player`, `It_Armor_Player`).
- Script `Entity::GetEntities` / `GetEntitiesByDistance` only cover gCInteractionAdmin entities (interactive
  objects, items, NPCs), not statics — not used.
