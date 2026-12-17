# Reference implementations — "how is X done here"

Start here before writing a new hook, button, page or world edit: find the closest row, read the reference code,
copy its pattern. Every entry was verified in game on Steam Risen x64 Rev. 2045 unless marked otherwise.
Add a row when a new technique is confirmed (user-tested or log-verified) — one line of "how" + where + gotchas;
long findings stay in the topic notes linked here.

## Process and infrastructure
| Need | Reference | How / gotchas |
|---|---|---|
| New mod DLL | any `mods/<name>/main.cpp`, e.g. `mods/test-start/main.cpp` | Folder `mods/foo-bar` → `bin\mods\foo_bar.dll`, built by `build.bat`'s loop. `DllMain`: `ModInit(instance, "foo_bar")`, then `Log("Risen Foo 0.1")`. No README.txt = dev-only, `tools\package.ps1` skips it. |
| Log, INI | `shared/common.h` | One shared `bin\mods\RisenMods.log`, lines tagged `[mod]`. `IniPath(kDefaultIni)` creates `mods\<mod>.ini` from defaults; `IniInt/IniString/IniKey`; `IniChanged()` for hot reload (`mods/menu/main.cpp`). Never overwrite an installed user INI on deploy. |
| Run on the game thread | `mods/world-debug/main.cpp` (`SubclassWindow`, `WM_DEBUG_*`) | Subclass the game window, post `WM_APP + 0xNNxx` from a worker; each mod has its own 0xNNxx block (list in `shared/common.h`). Engine calls only from the window proc / script callbacks. |
| Close the game window | `mods/window/main.cpp`, `tools/check-window-exit.py` | Route `WM_CLOSE` on the verified application window through `eCMessageHandler::Terminate(true)`. Forward the engine's later close message during teardown. Check process exit separately from window visibility. |
| Keys, input capture | `shared/input_capture.h`, `IniKey` | Input capture blocks the game while rebinding (`mods/menu/native_page.cpp`, `ReleaseInputAfterRebind`). |
| ImGui overlay | `shared/d3d9_hook.h`, `mods/menu/overlay.cpp` | `Direct3DCreate9` IAT hook in Engine.dll; callbacks Init/Draw/BeforeReset/AfterReset. Game look via `shared/risen_style.h`. |
| Capture one game frame | `mods/live-bridge/frame.cpp`, `notes/live-bridge.md` | `onBeforePresent` outside BeginScene: backbuffer -> optional MSAA resolve -> SYSTEMMEM -> copied BGRA. Worker resizes/encodes PNG with WIC. Shared factory vtables must be hooked once, preserving other mods' chains; regression `tools/check-live-frame.bat`. |
| F10 menu page for a mod | `shared/hub_client.h`, `shared/hub_api.h` | `HubGet()` after the game window exists; the page's items are INI keys, menu.dll writes them and calls `onChanged`. `HubBusy()` → skip hotkeys. |
| Crash evidence | `loader/`, `notes/crash-diagnostics.md`, skill `risen-crash-triage` | Crash lines with module+offset stack in the log, reports in `bin\mods\crashes\`. A FIRST-CHANCE line alone is no crash. |

## Hooks (no executable bytes patched)
| Need | Reference | How / gotchas |
|---|---|---|
| Idle hero loses rigid support | `mods/live-bridge/support.cpp`, `notes/live-moving-support.md` | Filter Game OnProcess's GetEntityFlags call, compare support matrix to native snapshot, defer floor query and native mode 1->4. User-tested 1 m/2 m drops; native descent lags, no rigid attachment/general platform claim. `tools/check-live-support.bat`. |
| Replace an imported engine function | `shared/iat_patch.h` `PatchImport`; `mods/autoloot/focus_name.cpp` | Patch the importing module's IAT; keep the returned previous entry as "original" (chains with other mods). |
| Hook only ONE call site | `mods/test-start/main.cpp` (`CommandLine`, `PlayVideo`, `ExistsGameVariable`), `mods/world-debug/main.cpp` `CameraRotationInit` | IAT hook + `_ReturnAddress() == module + <rva after the call>`. Before patching, `memcmp` the call bytes (`ff 15 rel32`) and a neighbouring identifying instruction / string; on mismatch log "unexpected code (other version?)" and skip. |
| Find callers of a function | `python -I tools/pe_disasm.py ../bin/<dll> <rva\|export> [lines]`, `tools/pe_symbol.py` | Disassembly annotates imports and strings. For xrefs, scan the code section for `E8/E9 rel32` to the target (small script; not in tools yet). |
| Compare an in-game resource rebuild on a detached property set | `mods/live-verbs/light_streaks_probe.h`, `tools/check-special-boundaries.py` | Resolve both stock resources before their setters run. Capture the boundary and the class payload through its native writer. Compare cached boxes and polygon observations across launches. |
| Call a game script (ScriptCall) | `mods/autoloot/game.cpp` `ScriptCall` | `eCScriptProxyScript(bCString)` + `operator()(self, other, param)`; e.g. `CanOpenLock`, `AutoLoot`, `InvFilter_Loot`. |
| Strings | `??0bCString@@QEAA@PEBD@Z` (ctor), `??4bCString@@QEAAAEAV0@PEBD@Z` (assign), `?GetText@bCString@@QEBAPEBDXZ`, `??1bCString@@QEAA@XZ` | bCString = one pointer (allocate 16 bytes, aligned 8). Functions returning bCString by value take a hidden return pointer. `bCUnicodeString` the same for GUI text. |
| Change what New Game loads | `mods/test-start/main.cpp` | `GetDefaultWorldName` (Game +0x87bd70, only caller NewGame) parses `eCApplication::GetCommandLineA`; serve a copy with `-worldfile=<World>` at that call site only. Launch options can't do it (Risen.exe hard-codes `-worldfile=World`). |

## Native game GUI
| Need | Reference | How / gotchas |
|---|---|---|
| Own script names for GUI handlers | `scripts/risenmods/main.cpp` → `bin\scripts\Script_RisenMods.dll` | `ScriptInit` descriptor adds `RM_*` names; every call is forwarded to `RisenScriptEvent` exported by menu.dll. Add a name in BOTH `RM_SCRIPT(...)` and `kScripts`. Existing names win, so always prefix `RM_`. |
| Add a button / tab to a vanilla page | `mods/menu/native_page.cpp` `BuildTab` (options tab), `BuildTestButton` (DLG_MENU_GAME) | Find the page (`gCHudSystem2::FindPage(id)`, ids in `notes/ui-recon.md`), find the template by class + exact position/size (`FindTemplate`), `Clone(template, page)`, `SetOnClick(clone, "RM_...")`, `SetText`, re-layout with `Place` (1365-wide coordinates, `g_dx` for 4:3), `BringToFront`. Check the expected layout first, log and skip otherwise. Re-check every tick that the clone is still a child of the page (pages can be rebuilt) and re-set the text when the page is shown. |
| Wrap a vanilla button's action | `RM_OnClick_Settings`, `RM_OnClick_NewGame` in `native_page.cpp` | Repoint the vanilla button's OnClick to our `RM_` name, do our part, then `CallVanilla("<vanilla script>", self, other, args)`. Read the vanilla name with `OnClickName` and verify it before repointing. |
| Start a New Game without "Start a new game?" | `StartNewGame` in `native_page.cpp` | Vanilla `OnClick_NewGame` (Script_Game +0x1547e0) always asks on PC (`GUI2::ModalNewGame`); its yes-path is `GUI2::SetPageMode(7, true)` + `World::NewGame` (exports of Script.dll; `gui2` / `world` are data exports: GetProcAddress gives the object). |
| Own page inside a vanilla page | `native_page.cpp` (Mods tab → "Параметры игры" page in mods mode) | Hide the page's own controls, show cloned label + `gCSpinButton` rows (`RM_OnSpin_NN`, one name per row), give them back on leave. Don't hide a button inside its own click handler: queue the action for the next tick. Radio buttons of a group can fire a stray click on another one: debounce. |
| Inspect the live GUI tree | `mods/ui-lab/`, `notes/ui-tree-rev2045.txt` | Dev mod dumping pages/windows with RTTI class, id, position, size, text. |
| Dev-only UI | `BuildTestButton` + `mods/test-start/` | The UI shows only while the dev DLL is loaded (`GetModuleHandleA("test_start.dll")` + its export); release zips never contain it. |

## World, assets, data (Rust CLI `risen.exe`)
| Need | Reference | How / gotchas |
|---|---|---|
| Non-corpus editor boundary review (static/offline) | `tools/check-editor-boundaries.py`, example `editor_boundary_survey`, `tools/check-editor-boundary-evidence.py`, `notes/property-set-bounds-review.md` | Six inherited vtables and mounted absence checked; Editor output retention and native +/-100 fallback are separate from the diagnostic +/-50 cube. Brush mode-selected radii do not authorize complete schemas, contribution models or structural edits. |
| Spatial mesh refresh dependencies (read-only) | `bounds/spatial.rs::mesh_dependency/mesh_header_boundary`, `mesh_lod::cache_boundaries`, example `spatial_mesh_survey`, `tools/check-spatial-mesh.py`, same bounds review | Full Occluder3/Room3/4 authored frames; stored/file/cache boxes stay separate. Room OnPostRead refreshes only an invalid stored box; setter/matrix/state/geometry dependencies remain. Native IsValid checks all 380 boxes; 332 missing Room4 mesh dependencies are retained without repair or a native load-failure claim. |
| PortalRoom triangle plane input (read-only) | `bounds::spatial::portal_room_mesh_input`, `spatial_mesh_survey --room-inputs`, `tools/check-portal-room-inputs.py`, same bounds review | Explicit mesh and world matrix give ordered world positions and native reversed-winding planes. Isolated SharedBase agrees for 232 positions and 116 planes from nine rooms. BSP splitting and cells remain separate dependencies. |
| PortalRoom root split (read-only) | `bounds::spatial::portal_room_root_split`, `spatial_mesh_survey --room-split`, `tools/check-portal-bsp-split.py`, same bounds review | Native ±1 side tolerance, splitter ranking and clipping produce the ordered child polygon lists. The survey compares the root and child evidence with existing snapshots. |
| PortalRoom recursive nodes and spheres (read-only) | `bounds::spatial::portal_room_tree`, `spatial_mesh_survey --room-tree`, same verifier and bounds review | Preview ordered leaf point merges and negative-then-positive child sphere merges. Keep stored sphere bits as separate observations. Portal link construction remains open. |
| Stored portal cell links (read-only) | `bounds::spatial::stored_portal_cell`, `portal_link_survey`, `tools/check-portal-links.py`, same bounds review | Read complete room and occluder frames. Preserve record order and proxy metadata. Isolated arithmetic verifies boxes and two-triangle areas. Keep mounted target candidates and stored differences explicit. |
| Portal opening from an explicit frustum (read-only) | `bounds::spatial::portal_room_frustum`, `spatial_mesh_survey --room-frustum`, `tools/check-portal-frustum.py`, same bounds review | Clip in six-plane and tree order. Select the best normal alignment and intersect the selected polygon plane with the face edges. Compare negative and positive routing, corner bits, and all six faces. |
| Occluder triangle input (read-only) | `bounds::spatial::occluder_mesh_input`, `Mesh::read_xmsh_submeshes`, `spatial_mesh_survey --occluder-inputs`, `tools/check-occluder-inputs.py`, same bounds review | Follow submesh index ranges. Merge exact local points in reversed winding order. Check local area and world normal and point arithmetic before edge pairing. |
| Occluder directed edges (read-only) | `bounds::spatial::occluder_edges`, `spatial_mesh_survey --occluder-edges`, `tools/check-occluder-edges.py`, same bounds review | Pair each side with the first unused reverse in its submesh. Refuse the first edge that remains open. Replay the stored pass using stored triangle order and shape IDs. |
| Occluder connected groups (read-only) | `bounds::spatial::occluder_shape_groups`, `spatial_mesh_survey --occluder-groups`, `tools/check-occluder-groups.py`, same bounds review | Traverse paired edges in source triangle groups. Check signed plane distances with the group-wide tolerance and compare group membership with stored shape IDs. |
| Occluder sorted shape arrays (read-only) | `bounds::spatial::occluder_geometry`, `spatial_mesh_survey --occluder-geometry`, `tools/check-occluder-geometry.py`, same bounds review | Follow native tie order and merge points in sorted triangle order. Rebuild shape-keyed edges and compare contiguous ranges and sphere values. |
| Portal marker frustum provenance (read-only) | `tools/check-portal-importer.py`, same bounds review | Follow `Importer.dll` from source transform and mesh streams to ordered cell dispatch. Compare explicit probe volumes against stored room trees and keep the stored link geometry. |
| Portal marker volume preview (read-only) | `bounds::spatial::PortalMarkerMesh`, `portal_marker_frustum`, `spatial_mesh_survey --portal-markers`, same bounds review | Decode the compiled position and normal streams in vertex order. Apply an explicit source scene matrix. Pass the resulting planes to `portal_room_frustum` for each available room tree. |
| Occluder frustum selection and reciprocal openings (read-only) | `bounds::spatial::occluder_frustum_hit`, `occluder_portal_opening`, `spatial_mesh_survey --occluder-frustum`, same bounds review | Check the attached owner's world node box and test triangles in cell order. Build the opposite side from the target room tree. Preserve the room's point order for the area calculation. |
| Ordered portal cell replay (read-only) | `bounds::spatial::PortalCellOrder`, `portal_link_survey --registration-order`, same bounds review | Register at the end. Remove the last matching entry. Scan every entry before requesting ordered outdoor or reciprocal calls. Supply registration events and intersection results explicitly. |
| Mixed portal marker dispatch (read-only) | `PortalCellOrder::preview_marker`, `spatial_mesh_survey --portal-marker-dispatch`, `tools/check-portal-marker-dispatch.py`, same bounds review | Supply the scene matrix and the geometry and state of each registered cell. Count room clips and occluder hits before requesting openings. Retain the request order and any requests without geometry. |
| Dynamic parent boundary preview (read-only) | `bounds::hierarchy::preview_parent_boundary_update`, `property_set_bounds_audit --parent-boundary`, `tools/check-parent-boundary.py`, same bounds review | Merge explicit child tree boxes in sibling order. An old endpoint shared with the parent requests a rebuild. Otherwise use containment to retain or widen the parent box. Report root context updates from explicit attachment state. |
| Dynamic boundary propagation (read-only) | `bounds::hierarchy::preview_parent_boundary_chain`, `notes/property-set-bounds-review.md` | Supply stable ancestor snapshots. Replace the updated child at its original sibling position on a rebuild. Report native tree setter order, spheres and the resulting context box. |
| Read immediate live box adaptation | `mods/live-verbs/collider_adapt_probe.h`, `notes/property-set-bounds-review.md` | Pin the native box vtable and read the center and half-extents before and after the callback. Supply explicit owner bounds and scale for the Rust preview. |
| Verify buffered live box adaptation | `mods/live-verbs/collider_adapt_queue.h`, `tools/check-collider-queue.py`, same bounds review | Fill the temporary crate's empty buffer with native append functions. Read the live box around `Execute`. Opcode `0x22` drains box requests from last to first. |
| Verify collider callback submission under SDK lock contention | `mods/test-start/physics_contention.h`, `mods/live-verbs/collider_adapt_queue.h`, same bounds review | Hold the reviewed native lock on a test worker while the game thread calls the collider callback. Join before fetch. Check queued boxes and execute on the game thread. Read box half-extents, capsule radius and cylinder height, or sphere radius through verified SDK getters. |
| Verify triangle and convex collider adaptation | `mods/live-verbs/collider_adapt_probe.h`, `tools/check-collider-queue.py`, same bounds review | Spawn the two reviewed stock templates. Read the local shape position and compare the native cooked mesh reference across immediate and queued callbacks. Compare owner boxes to the mounted render headers and captured matrices. |
| Attached dynamic world node preview (read-only) | `bounds::hierarchy::preview_world_node_update`, `property_set_bounds_audit --world-node`, `tools/check-world-node-boundary.py`, same bounds review | Reproduce the affine midpoint/extent path and projective corner order. Compare the candidate box and validity flags before computing the sphere to write. |
| Dynamic matrix dependency preview (read-only) | `bounds::hierarchy::preview_matrix_dependencies`, `property_set_bounds_audit --matrix-dependencies`, `tools/check-matrix-dependencies.py`, same bounds review | The root starts a child union from the empty box. An attached world matrix change forces the node setter and descendant update even when the box compares equal. |
| Direct dynamic root boundary review | `root_boundary_survey`, `tools/check-root-boundary.py`, same bounds review | The direct parentless callback reads an indeterminate stack box before merging child trees. Context versions below 210 can reach it through `UpdateAll`. The matrix callback uses an explicit empty box. |
| Prefetch boundary preview (read-only) | `bounds::hierarchy::preview_prefetch_update`, `prefetch_survey`, `tools/check-prefetch-boundary.py`, same bounds review | Supply the node sphere, ranges and registration state. Use a positive cache-in range directly or expand the node radius by the view or admin range. Keep the original sphere for the scene entry. |
| Mesh resource state preview (read-only) | `bounds::mesh_lod::{preview_mesh_prefetch, preview_mesh_boundary}`, `mesh_resource_state_survey`, `tools/check-mesh-resource-state.py`, same bounds review | Select one slot by the backward range scan. Submit only with the selected resource and cache. Merge all present, nonzero-state resource boxes in slot order to calculate local bounds. |
| Mesh cache transition preview (read-only) | `bounds::mesh_lod::preview_mesh_cache_event`, `mesh_resource_state_survey --cache-transitions`, `tools/check-mesh-cache-transitions.py`, same bounds review | Supply the open or load outcome. A blocked pending completion stays queued. Loaded prefetch dispatch follows the state readback. Eviction retains the header box, and failed state zero removes the slot from the next boundary query. |
| Mesh assignment and dynamic local refresh previews (read-only) | `bounds::mesh_lod::preview_mesh_assignment`, `bounds::hierarchy::preview_dynamic_local_boundary`, `mesh_resource_state_survey --mesh-assignment`, `tools/check-mesh-assignment.py`, same bounds review | Bind supplied lookup results up to the first failure. Merge effective callback boxes in reverse set order and use a 1 cm half-extent at the local translation for an empty union. |
| Empty-name mesh removal preview (read-only) | `bounds::mesh_lod::preview_mesh_removal`, `mesh_removal_survey`, `tools/check-mesh-removal.py`, same bounds review | Supply the type index, cache flag and listener predicates. Dispatch to the old set array before detaching. Recheck the listener flag on the retained array after cache-in. Template patching dispatches its boundary refresh separately. |
| Retained physical bounds refresh (read-only) | `bounds::physical::preview_physical_local_boundary`, `physical_boundary_refresh_survey`, `tools/check-physical-boundary-refresh.py`, same bounds review | Replay retained collider, rigid body and illumination with a shared output box. Preserve empty shape boxes. For a patched instance, supply the post-transfer sets and pose. |
| Attached bounds refresh through the parent decision (read-only) | `bounds::hierarchy::preview_attached_boundary_refresh`, `physical_boundary_refresh_survey`, same bounds review | Merge the owner tree from the stored world node and child trees. The parent callback reads the tree written by the node refresh when that setter runs. |
| Read game files the way the game does | `rust/risen-formats/src/vfs.rs`, `risen vfs`, `notes/vfs-rev2045.md` | Mounted VFS priorities, not "all PAKs". Loose overrides need `[Root] NoPhysical=false`. |
| Add/move/remove entities, layers | `risen layer-create`, `notes/world-editing.md`, skill `risen-world-edit` | Loose files under `..\data\`, backup in `backup\world-edits\<id>`, undo `world-restore`. `--dry-run` / `--out-dir build\tests\...` first. |
| Enable/disable world sectors (strip a world) | `risen sector-set`, `rust/risen-formats/src/project.rs` `plan_sectors` | Test world = `Testlevel_Plane` stripped to hero, plane, nav, sky (TODO 5.23). |
| Shared installation and restore API | `rust/risen-formats/src/project.rs`, `asset_bundle.rs`, `document.rs`; `notes/editor-core-inventory.md` | CLI uses library plans/transactions; world/asset scopes and old manifests retained, library does not print. Ordinary layer/template/TAB saves and explicit outputs use document-restore; exact before/after results, stale-file protection and override removal. |
| Typed property value editing | `rust/risen-formats/src/value.rs`, `value/{object,structured,interpolator,accessor}.rs`, `notes/typed-properties.md`, example `typed_values_check` | Checked scalars, navigation/water records, mover keys and exact reference arrays; atomic strings/refusals and retained donor headers/class data/table prefixes. Ref arrays use u32 count without a presence byte. Neutral names for unconfirmed fields; document dependencies need their own operations. |
| Structural property-set edits (offline) | `rust/risen-formats/src/property_sets.rs`, `notes/property-sets.md`, example `property_sets_check` | Donor add/remove/replace for five reviewed visual classes; native type IDs differ from serialized class versions. Atomic remap/self refs, resource and bounds checks, document save/restore; gameplay/physics/navigation peers and unresolved external refs refuse. No in-game behaviour claim. |
| Sole-mesh removal for independent layer leaves | `property_sets/last_source.rs`, `references::SaveGuard`, `notes/property-set-bounds-review.md` | Check the unnamed leaf, creator, save relevance, and bounds. Retain illumination. Write the native owner fallback and rebuild the layer aggregate. Check the original destination and final reference graph before backup. |
| Spheres after property-set geometry edits | `lrent.rs::replace_entity_bounds`, `bounds::hierarchy::native_boundary_sphere`, `tools/check-world-node-boundary.py` | Keep the serialized sphere for an equal box. Calculate changed spheres in native order from the new box. Validate the result before committing the edit. |
| Native bounds predicates and contributions | `bounds.rs`, `data/property-set-boundaries-rev2045.json`, `tools/check-property-set-boundary-catalogue.py`, `notes/property-set-bounds-review.md` | RTTI excludes non-PS collectors. Native IsVisual includes !EditorBillboard and runtime-unknown predicates; constants/circle geometry follow native callbacks. Nonvisual colliders without owner scale remain approximate; zero-point-only and navigation structural edits still refuse. |
| Checked mesh LOD boundaries and save dependencies | `bounds/mesh_lod.rs`, `GameVfs::mesh_lods`, `object_bounds_with_loader`, `tools/check-mesh-lod.py`, `tools/probe-mesh-lod-names.py`, `tools/check-mesh-lod-evidence.py` | Native case-sensitive L01/last-extension naming, first absent level, cap four; unique mounted inline/cache boundaries must agree. Immutable snapshot/index caching retains ambiguity; fresh final-save checks cover mount/cache/resource bytes, stopping absence and every merged chain. A closure-only loader remains approximate for L01; owner eligibility is separate. |
| Inline mesh input for a geometry save | `property_sets::Resources::inline_mesh_bounds`, `bounds/mesh_lod.rs`, `notes/property-set-bounds-review.md` | Keep the mounted file used for the boundary. Recheck the unique name and full bytes before writing a layer or template. Staged and installed transactions use the same check. |
| Ordinary mesh cache agreement | `mesh_resource_state_survey --inline-cache`, `bounds/mesh_lod.rs`, same bounds review | Compare the inline box with the extensionless cache key. Recheck the relevant cache record before saving a layer or template. The survey also compares stored local boxes on simple layer owners. |
| Attached-owner collider boundary inspection (read-only) | `bounds/collider.rs`, `layer_bounds_with_loader`, `tools/check-collider-boundary-context.py`, example `collider_boundary_survey`, `notes/property-set-bounds-review.md` | Native first world-axis magnitude scales the nonvisual merged raw box with a squared-length epsilon check; visual overrides stay unscaled. Strict wire/finite checks, 12 native arithmetic probes and repeated mounted census; template/context-free and structural policies stay separate. No runtime test. |
| Direct template attachment versus instance creators (read-only) | `template_attached_bounds_with_loader`, `bounds/{collider,simple}.rs`, example `template_boundary_survey`, `tools/check-template-boundaries.py`, `tools/check-template-boundary-evidence.py`, same bounds review | Native cast/flag/pointer attachment is separate from an instance creator. Template collider uses unscaled overrides only; body skips visual suppression but retains collider lookup. Ref-template owners refuse; generic planners keep unknown context. Serialized creator GUID/role/date census does not reconstruct native loading/patching or enable structural edits. |
| Serialized template chains and native patch dependencies (read-only) | `references::Index::authored_template_chain`, `references/template_chain.rs`, example `template_chain_survey`, `tools/check-template-patch.py`, `tools/check-template-patch-evidence.py`, same bounds review | Ordered creator/ref_template edges preserve metadata, template namespace and explicit missing/ambiguous/cyclic terminals in an immutable snapshot; 1024-node fixture without recursion. Native early alias/late overlay, clone-versus-CopyFrom and owner/boundary dispatch are distinct. A direct terminal does not authorize construction, resource adaptation or save policies. |
| Native template load and boundary timing (static) | `tools/check-template-loading.py`, same bounds review | Header registration precedes deferred content loading. ReadAll follows the attached tree. The shared ID lookup ignores its type argument, and template reference and patch callers cast the result. Instance child attachment precedes the recursive patch. The template and dynamic boundary sweeps use different callback modes. |
| Live AABB setter argument previews (read-only) | `bounds/collider/adaptation.rs`, example `collider_adaptation_survey`, `tools/check-collider-adaptation.py`, `tools/check-collider-adaptation-evidence.py`, same bounds review | Explicit local box and live matching primitive kind; native quarter factors, sphere GetMaxExtend minimum/half and f32 order. Capsule height stays unknown without stable live radius readback. Copy/backpointer/cache-reset and buffered update gates are separate; no invented runtime fields, resource/cooking result, stored-box rewrite or structural permission. |
| CM00 headers versus cooked collision geometry (read-only) | `bounds/collider/resource.rs`, example `collider_resource_survey`, `tools/check-collider-resources.py`, `tools/check-collider-resource-evidence.py`, same bounds review | Complete inline/catalogue frames, ordered fields and indexed arrays; preserve invalid/nonfinite box bits. Missing indexed entry retains native caller-output uncertainty, with no aggregate/cooked fallback. Explicit extensionless cache comparison keys and VFS ambiguity preserved. Prefetch/SDK loading/cooking/SaveAs paths are static evidence; no geometry repair or structural permission. |
| Accessor/reference versus full/patch-only object copying (read-only) | `tools/check-property-copy.py`, `tools/probe-property-copy.py`, `tools/check-property-copy-evidence.py`, same bounds review | Accessor CopyFrom rebinds references. Clone invokes a factory and full object copy; patch-only filters descriptors then uses a separate class callback. Collider inherits a no-op patch callback; its full callback appends nested clones. 22 isolated SharedBase synthetic cases, no Engine execution. Descriptor side effects, real factories, resource/adaptation state and constructed bounds stay open. |
| Physical descriptors, notifications and factory initialization (read-only) | `tools/check-physical-copy.py`, `tools/probe-physical-copy.py`, `tools/data/physical-copy-rev2045.json`, `tools/check-physical-copy-evidence.py`, same bounds review | Only collider Group/Range are patchable. Generated setters bracket writes with notifications that can update/create physics. BindPOType initializes all descriptors, then Create/postinit; registered source copy differs from fresh raw-state initialization. 37 fields, three static factory paths, 86-byte body raw projection and 22 isolated SharedBase cases. No Engine allocation/setter/resource execution or structural permission. |
| Short authored bounds and attached RigidBody suppression (read-only) | `bounds/simple.rs`, `tools/check-short-boundaries.py`, example `short_boundary_survey`, `tools/check-short-boundary-evidence.py`, same bounds review | AreaBox and canonical Range/Offset, distinct finite sky/light constants, body visual/collider suppression. Native f32 billboard arithmetic and masked-overflow refusals; fresh Strip OnRead clears history. Repeated corpus and native probes; no new structural classes or runtime proof. |
| Weather and cached portal/occluder boundary inspection (read-only) | `bounds/spatial.rs`, `strs::class_reference_layout`, `tools/check-spatial-boundaries.py`, example `spatial_boundary_survey`, same bounds review | Four weather branches use canonical Shape201 and outer dimensions; 2D Y is signed g_fHuge and zero signs follow subtraction. Stored spatial boxes require full nested framing and remain approximate because matrix updates rebuild from meshes. Occluder v2 prefix is ignored natively. No structural expansion. |
| Authored navigation boundary callbacks (read-only) | `bounds/navigation.rs`, `tools/check-navigation-boundaries.py`, example `navigation_boundary_survey`, `tools/check-navigation-boundary-evidence.py`, same bounds review | Strict historical schemas; origin plus motion positions/zone points or full3D path radii. Strict merge comparisons preserve zero bits; malformed/paired-array refusals cannot be masked. Native probes and repeated 3882-set census; XNAV, path legality and structural operations remain separate. |
| Partial Anchor boundary diagnostics (read-only) | `bounds/anchor.rs`, `tools/check-anchor-boundaries.py`, example `anchor_boundary_survey`, same bounds review | Strict v2 schema gates the native +/-300 seed. Runtime Interaction membership supplies world positions and is not serialized in v2; IsVisual depends on application state. Diagnostics always remain approximate, including zero MaxUsers or a matching stored box; structural peers still refuse. |
| Particle state and partial SpeedTree headers (read-only) | `bounds/tree.rs`, `strs.rs::particle_scale`, `tools/check-runtime-boundaries.py`, example `runtime_boundary_survey`, `tools/check-runtime-boundary-evidence.py` | Strict ST01 file/cache framing and exact mounted Boundary comparisons; general tree diagnostics stay approximate without loaded-state proof. Particle live buffers/master determine bounds; curve version1 arrays differ from discarded legacy blobs. Count mismatches and the known short stock tail still refuse copying; structural profiles stay separate. |
| SpeedTree and billboard cached resource bounds (read-only) | `bounds::tree::{preview_cached_boundary, preview_billboard_mesh_change}`, `tools/check-runtime-boundaries.py --tree-survey` | Supply the bound resource and its state. Verify native name assignment, resource retention, cache-out and state gates on private objects. Compare state-one tree boxes with the mounted headers. |
| Partial Animation and tree billboard diagnostics (read-only) | `bounds/animation.rs`, `tools/check-animation-boundaries.py`, example `animation_boundary_survey`, `tools/check-animation-boundary-evidence.py` | Strict authored/MA02/cache and complete opaque BB-array framing. Runtime pose/fallback/BodyPart list remain separate; BodyPart's helper is not its base-invalid virtual callback. Eight native expansion probes; 32 cache/file disagreements stay observations. Header support does not enable structural peers. |
| Animation bounds from actor snapshots (read-only) | `bounds::animation::preview_animation_boundary`, `animation_boundary_survey --pose-snapshots`, `tools/check-animation-boundaries.py --pose-snapshots` | Supply the pose, fallback and ordered attached BodyParts after any resource refresh. Check native fallback, expansion and ordered merge on private records. Preserve standalone BodyPart virtual invalidation. |
| Specialized cache and grid diagnostics (read-only) | `bounds/special.rs`, `strs/coverage.rs`, `tools/check-special-boundaries.py`, example `special_boundary_survey` | Read the stored LightStreaks and Vegetation grid2 boxes after full framing. Reconstruct the grid1 node union in slot order. Retain the aggregate across Vegetation reinsertion. Preview explicit refresh from current node boxes. Verify native grid stages with `--grid-v1` and `--grid-reinsertion`. Keep generic results approximate. |
| LightStreaks property and polygon diagnostics (read-only) | `bounds::special::{preview_streak_property_change, streak_polygon_boundary}`, `special_boundary_survey --light-streaks`, `tools/check-special-boundaries.py --light-streaks` | Replay the mounted class payload and check native notifications. Supply a resolved mesh outcome for rebuild previews. Compare the stored box with the serialized vertex union and the mounted mesh box. |
| LightStreaks bounds during template cloning | `tools/check-special-boundaries.py --light-streaks-clone`, `notes/property-set-bounds-review.md` | Observe the native factory and descriptor notifications on private property sets. Compare the mesh box widened by the initialized 200 cm with the captured bounds of the attached clone. |
| NPC wire/schema inspection (read-only) | `property_sets/npc.rs::check_npc_schema`, example `npc_survey`, `tools/check-gameplay-npc.py`, `notes/gameplay-npc-review.md` | Eight exact observed property lists and version pairs; preserve historical enum types/numbers, report legacy fields, refuse malformed headers/values/payloads. Native u16-only class data and 32 accessor offsets checked; schema acceptance alone does not authorize donor edits. |
| Constrained NPC donor edits (offline) | `property_sets/npc.rs`, `references.rs::SaveGuard`, example `gameplay_npc_check`, `notes/gameplay-npc-review.md` | Current-list fresh-state donors; character replacements retain appearance and peers. Presence changes are metadata-only; unnamed isolated removals and mounted final-save peer/name/absence guards. 1000 stock metadata replacements, fixture save cycles; no stock add candidates or safe actor removals claimed. |
| NPC native consumer evidence (read-only) | `tools/check-gameplay-npc-consumers.py`, `notes/gameplay-npc-review.md` | Constant-type lookup scan stable at gaps 16/64, first wrapper guards, IAT callers, nullable casts and inherited lifecycle slots; preserve explicit scan/CFG limits. Voice/Info use NPC unchecked; Entity::IsNPC tests Navigation instead. Do not infer owner requirements from an interaction script reading its actor. |
| Dialog wire/schema and consumers (read-only) | `property_sets/dialog.rs::check_dialog_schema`, example `dialog_survey`, `tools/check-gameplay-dialog*.py`, `notes/gameplay-dialog-review.md` | Two exact lists, embedded gCSkillRange headers/fields/data, raw historical TradeCategory; type55/relevance2 Object save profile. Native Info uses Dialog unchecked twice; bounded scan and guarded wrapper evidence do not authorize donor edits. |
| Constrained Dialog donor edits (offline) | `property_sets/dialog.rs`, `references.rs::SaveGuard`, example `gameplay_dialog_check`, `notes/gameplay-dialog-review.md` | Current fresh-state donors, observed trade/teaching values, unchanged party bindings and peers. Presence changes need unnamed scriptless non-actors; final authored-value/peer/string/save-envelope checks run before backup. 1499 stock metadata replacements; successful add/remove save cycles are fixtures, not stock actor removals. |
| Reference checks for staged property-set outputs | `property_sets::Plan::save_plan`, `document::FileChange`, `references.rs::SaveGuard`, Dialog staging tests | Standalone output carries its opened virtual source through document composition; final graph sees staged bytes and merged incoming links. Duplicate virtual-source outputs refuse. Original mounted bytes remain guarded and unchanged. |
| Damage/Door schema, consumers and constrained donors (offline) | `property_sets/damage_door.rs`, examples `damage_door_survey GAME CLASS` / `gameplay_damage_door_check`, `tools/check-gameplay-damage-door*.py`, `notes/gameplay-damage-door-review.md` | Damage current fresh-state donors preserve type/script; physical Door replacements preserve Status. Presence/status transitions require unnamed isolated scriptless metadata owners without active systems. Mounted final-save guards compare full peer frames/string meanings and save conditions; HitBone/nav-path proxy stay runtime-only. Fixture cycles are not stock/runtime success. |
| CharacterMovement inspection (read-only) | `property_sets/character_movement.rs::check_character_movement_schema`, example `character_movement_survey`, `tools/check-gameplay-character-movement.py`, `notes/gameplay-character-movement-review.md` | Four exact v79 lists; legacy AniVelocityInertia stays distinct, missing fields stay absent. Native 58 registrations/60 simple accessors; ApplyGravity and reports/sensors are runtime-only. Relevance0, concrete movement callbacks and cached body/collider/NPC need separate consumer/owner review before donors. |
| CharacterMovement consumers/lifecycle (read-only) | `tools/check-gameplay-character-movement-consumers.py`, `notes/gameplay-character-movement-review.md` | Stable gap128/256 scan catches long register-save cases; imported API + virtual calls, separate nullable tail getter, delayed/unused/repeated results. Concrete combat/sensor/navigation uses and world-matrix body dependency; shape setup mutates collider state. Bounded evidence, not complete CFG or donor authorization; default Damage/Door scan report unchanged. |
| CharacterMovement tuning/owner correlations (read-only) | `tools/check-gameplay-character-movement-tuning.py`, example `character_movement_owner_survey`, the same review note | Native mode getters/setters return/select modifiers and differ at raw modes6/15; directional speed blends three maxima and other multipliers. Exact non-speed scalar families, creator/reference/envelope census, joint NPC keys and string-aware full body-object comparison. Three comparator tests; scalar-only stock matches are not approved donor operations or numeric domains. |
| CharacterMovement animation arithmetic and donor construction probes (offline) | `tools/check-gameplay-character-movement-animation.py`, example `character_movement_donor_probe`, the same review note | Selected desired/measured velocity path, filename-derived nominal divisors, NPC/routine/combat selection and playback scaling. Mounted motion-name census; self-derived 0.5/0.75 speed candidates preserve all other document bytes through reparse/restoration. Experimental factors are not approved edit domains; no public donor operations/final-save/runtime proof. |
| Constrained CharacterMovement replacements (offline) | `property_sets/character_movement.rs`, `references/movement.rs`, example `gameplay_character_movement_check`, `tools/generate-character-movement-profiles.py`, the same review note | Exact 22 complete current/fresh tuples; retain 55 non-speed fields, forward cap, Movement wrapper and all actor peers. Mounted final-save frames/strings/owner/ancestor/hierarchy/creator-chain guards; missing creators refuse. 255 stock changed replacements and two staged restores. Missing-field upgrades are described below; actor presence, experimental scaling and runtime compatibility remain unreviewed. |
| CharacterMovement native-default upgrades (offline) | `character_movement.rs::SavePolicy::check_missing_field_upgrade`, `tools/check-gameplay-character-movement-transitions.py`, example `character_movement_transition_survey`, the same review note | Factory/BindPOType/PostInitializeProperties and exact missing defaults pinned; all three historical lists may receive a complete approved donor while every existing registered property/wrapper stays exact; only the natively skipped AniVelocityInertia (ReadData -> PropertyReadSkip, pinned) is dropped, never aliased. No simultaneous speed change. Common-field projection and actor-peer census remain diagnostics; actor construction/add/remove and runtime behaviour are still open. |
| Project GUID references (offline) | `rust/risen-formats/src/references.rs`, `notes/project-references.md`, example `references_check` | Mounted snapshots, typed/raw references and incoming index; generic entity proxies also accept templates. Missing/ambiguous targets and coverage gaps remain explicit. Project-resolved property-set saves retain read guards through document merge/apply; no world deletion or runtime completeness claim. |
| Registry and entity-name dependencies (offline) | `rust/risen-formats/src/registry.rs`, `registry/{edit,structural,entities}.rs`, `notes/project-registry.md`, examples `registry_edits_check` / `registry_structural_check` / `entity_hierarchy_check` / `entity_deletion_check` | EditPlan merge/preview/then → one document::Plan with final GUID/name/registry assessment. Register/unregister, rename, layer reparent and sector transfer; full baseline guards. Entity reparent/transfer preserves subtree GUIDs/names/world poses; nested nodes, checked string remap, same nonempty world membership. Checked subtree deletion assesses final retained GUID/name refs and gaps against baseline identities, without remapping strings or removing the LRENT override. `lrent/hierarchy.rs` preserves authored bounds and inputs on refusal. Runtime/script/savegame dependencies remain open. |
| Enum domains and labels | `rust/risen-formats/src/enums.rs`, `rust/risen-formats/data/enum-catalog-rev2045.json`, `notes/enum-catalog.md` | Reference + offline corpus evidence: 66 schemas including mover PlayBackMode, 15 unresolved, explicit mask/count policies; gESkill_None is selectable by an exact reviewed policy. Unknown observations do not enlarge domains. No in-game behaviour claim. |
| Place on the ground / contacts | `notes/geometry-placement.md`, `tools/test-*.ps1` | cm, Y up; mesh and collider can differ. |
| Own models / collision | `risen asset-install` / `asset-restore`, `notes/asset-editing.md` | Both compiled mesh/collision catalogues must match; asset backups ≠ world backups. |
| New empty world project | `registry::Index::create_world`, `WorldDonors`, `registry/creation.rs`, `notes/world-creation.md`, example `world_create_check` | Checked WRL/SEC/plain-DRE donors, fresh lists and DRE GUID, explicit local selection, ContextBox reset. One EditPlan/document transaction + restore; no inherited registrations or missing-edge capture. VFS loose destinations guard absent outputs against missing/remapped/conflicting mounts. No hero/startup/playability claim. |
| New world with sector persistence (offline) | `Index::create_world_with_persistence`, `registry/{creation,persistence}.rs`, `notes/world-creation.md`, example `persistence_donor_check` | Fresh SysDyn_{GUID} SEC/LRENT and World_MCP with only reviewed persistence set, fresh IDs/strings, explicit initial Main/SysDyn=true. SysDyn stays selected in optional local list; preview/then transfer carries persisted state. Donor gameplay/weather/scripts are not copied; startup and old-save compatibility remain untested. |
| Explicit compatibility scope (offline) | `EditPlan::compatibility/save_with_policy`, `registry/compatibility.rs`, `notes/project-compatibility.md`, example `compatibility_check` | Compare final composed plan to original effective bytes, GUID/name candidate lists and registrations. PreserveExistingProject refuses existing project/TPLE changes; identical PAK reveal can pass. OfflineAuthoring makes no script/save migration claim. Ordinary guarded document plans reject later project edits after merge before backup. Native filename lookup proof: `tools/check-savegame-compatibility.py`. |
| Checked entity rename (offline) | `registry::Index::rename_entity`, `NameReferencePolicy`, `lrent/names.rs`, example `entity_names_check`, `notes/project-registry.md` | RejectIncoming or RewriteLayers; shared schema-backed name sites only, preserve original table/unknown bytes. Final references pair by owner GUID + field and retain the old target GUID/namespace. Missing/ambiguous/gap dependencies refuse; TPLE incoming references remain unmodified and block save. Uses the same registry EditPlan/document guards and restore. |
| TPLE name rewrite / donor name guards (offline) | `Index::rename_entity_with_templates`, `EditPlan::preview_references`, `property_sets::plan_{layer,template}_with_name_dependencies`, example `template_names_check` | Bound template baselines, merge/then with registry and reference previews, schema sites only. Donor names explicitly retain exact text + target GUID/namespace; final merged transaction rejects changed/missing/ambiguous targets. Ordinary donor APIs still reject names; raw GUID rebind stays unsupported. 3092 byte-identical round trips / 3 isolated real-donor restores; full stock save still refuses retained gaps. |
| Edit an existing mounted template | `property_sets::plan_template_edit`, `Donor::set_property`, `tools/check-template-loading.py`, `notes/world-editing.md` | Use one document save for the registered entity name and reviewed typed or set edits. Bind the mounted path and shared GUID. Recheck old/new name usage and conflicts in the final overlay. |
| Full mounted reference coverage (offline) | `strs/coverage.rs`, `references::Index::retains_missing_reference`, `notes/reference-coverage.md`, `tools/check-reference-layouts.py`, example `reference_coverage_check` | 635→0 gaps: context own-ID schema + seven reviewed raw profiles; 620 portal refs added. Read-only layouts do not authorize geometry transfer. Exact stock particle short-tail profile retained without repair; other malformed payloads refuse. Rename/delete preserve only proven unchanged missing GUID/name dependencies; candidate sets/order/locations remain guarded. Active VFS spelling fixes absent Windows loose-path case mismatch. |
| Sector startup / persistence (offline) | `Index::register_sector_with_persistence`, `notes/sector-activation.md`, `tools/check-savegame-compatibility.py` | Fresh activation uses EnabledOnStartup; persistence applies under the savegame-read gate. Explicit registration chooses entry/value/absence in one transaction and leaves SEC/startup bytes intact. |
| Savegame layer-block index (read-only) | `savegame::SaveGame`, `notes/savegames.md`, `compatibility_check --savegames` | RISNSG01/zlib with bounded/checksummed decoding, logical offsets, exact filename keys, removed IDs and checked context size/count headers. Entity/set/module/image payloads stay opaque; no writer or migration. |
| EditPlan versus a concrete save (read-only) | `EditPlan::savegame_impact`, `registry/savegame.rs`, `notes/savegame-impacts.md` | Original/final registered layer candidates, exact/case-variant keys, effective input and world-context changes; expose uncertain spellings/coverage. Checks mounted project baseline; saved entities/removed IDs/runtime remain unchecked. |
| Saved entity headers and target candidates (read-only) | `SaveGame::entity_records`, `EditPlan::savegame_impact_with_identities`, `notes/savegames.md`, `notes/savegame-impacts.md` | Checked 65-byte headers; self/parent/creator/removed GUIDs compare world entities and separate mounted templates before/after. Shared saved-ID table retains all record/removed matches and duplicates; null stays explicit. Full mounted reference baseline required; property sets, native load order and runtime resolution remain open. |
| Saved set envelopes / first semantic payload (read-only) | `EntityRecord::decode_payload`, `SavedSet::{object,sector_persistence}`, `savegame/payload.rs`, `notes/savegame-payloads.md` | Version 214, optional 232-byte geometry, bounded type/version/size frames; 19 concrete native encoding profiles. Inline strings/objects preserve opaque values/class data, duplicates and logical ranges; SectorPersistence exposes ordered saved sector states. Native vtables/getters and 7-save byte reconstruction checked; EditPlan binding is a separate opt-in API below. |
| Saved sets and sector state vs. EditPlan (read-only) | `EditPlan::savegame_impact_with_payloads`, `registry/saved_payloads.rs`, `notes/savegame-impacts.md` | GUID/class project-set candidates before/after, name/type property slots, canonical input comparisons that tolerate string remap; orphaned inputs and opaque/ambiguous values remain explicit. Saved persistence names bind only the world's main list; authored entries and saved flags stay separate. Native state, remaining reference payloads and migration remain unverified. |
| Saved GUID/name wire references (read-only) | `SavedSet::references`, `savegame/references.rs`, `SavedSetImpact::reference_scan`, `notes/savegame-payloads.md`, `tools/check-savegame-references.py` | Reviewed Navigation/NPC/ScriptRoutine/Interaction and inline properties, native Inventory stack/slot objects, Party/StateGraph/SectorPersistence names. Preserve exact ranges, proxy kinds/presence/extra and unknown data; shared item/depth budget. 349 tests and independent byte re-encoding of 363139 fields / 7 saves; runtime resolution remains open. |
| Native savegame load order vs. EditPlan (read-only) | `EditPlan::savegame_impact_with_load_order`, `registry/savegame/load.rs`, `notes/savegames.md` (Native порядок загрузки), `notes/savegame-impacts.md`, `compatibility_check --savegame-load-impacts` | Removed kills first, SaveGameRelevant sectors in SysDyn-first main-list order, SEC layer order, exact saved key; per-record Applied/MissingSelf/Spawned/MissingCreator before/after. Unknown inputs are Uncertain; context/ID-map/SetID conditions stay listed as unverified. |
| Constrained CombatSystem replacements (offline) | `property_sets/combat_system.rs`, example `gameplay_combat_system_check`, `notes/gameplay-combat-system-review.md` | Change only resolving species/Active/PassiveFightAI names on NPC owners without Item; preserve frozen state/wrappers/peers. Mounted final-save frames, string meanings, owner/ancestor envelopes and fresh library resolution; presence/mixed edits and document writes to the library refuse. No runtime/save migration claim. |
| Skills wire inspection (read-only) | `property_sets/skills.rs::check_skills_schema`, examples `skills_survey` / `gameplay_set_survey`, `tools/check-gameplay-skills.py`, `notes/gameplay-skills-review.md` | Empty ordinary list, matching v1/v4 headers, 34 signed raw base values; native modifiers and 274-byte save payload stay separate. Preserve signed observations and exact bytes; unknown versions/lengths refuse. Schema acceptance does not authorize donors or define value ranges. |
| Effect schema and lifecycle inspection (read-only) | `property_sets/effect.rs::check_effect_schema`, examples `gameplay_set_survey` / `effect_owner_survey`, `tools/check-gameplay-effect*.py`, `notes/gameplay-effect-review.md` | Four exact v1 lists; project u16-only data vs Native Enabled bool. Main quality fallback differs from separate script-started runtime map; StopMode can Decay/Kill the owner. 818 library envelopes re-encode exactly, command bodies opaque; lowercase extensionless keys, two stock unresolved names. Schema alone grants no edit or transitive dependency/runtime proof. |
| Constrained Effect replacements (offline) | `property_sets/effect.rs` (`EffectLibrary`, `check_effect_values`, `SavePolicy`), example `gameplay_effect_check`, same review note | Current-list three names/Offset/Enabled only; ASCII case-insensitive library keys or empty fallback, Self/Decay target/termination, no script/Item/Projectile. Freeze metadata/wrappers/modes/ranges/peers; shared-prefix remap retains duplicate indices. Mounted final-save frames/strings/owner/ancestor and fresh-library resolution; presence/mixed edits refuse. No sequence-body or runtime proof. |
| Constrained Skills value replacements (offline) | `property_sets/skills.rs` (`check_skills_values`, `NATIVE_RANGES`, `xp_next`), example `gameplay_skills_check`, `tools/check-gameplay-skills-domain.py`, `notes/gameplay-skills-review.md` | Judge only changed words against the native min/max table, HP/MP current<=max, XP below GetXPNext; NPC owners without Item; presence/mixed edits refuse; final-save frame/envelope/rule recheck. No runtime balance/save claim. |
| Constrained Party replacements (offline) | `property_sets/party.rs` (`check_party_values`, `check_area_name`, `SavePolicy`), example `gameplay_party_check`, `tools/check-gameplay-party*.py`, `notes/gameplay-party-review.md` | Change only PartyMemberType/Waiting/AutoRejoin/PartyArea of v3 sets on NPC owners; class data byte-exact; PartyArea must be an exact project area name, rechecked against the final merged project. Legacy, presence and mixed edits refuse. No runtime party claim. |
| Constrained ScriptRoutine replacements (offline) | `property_sets/script_routine.rs` (`check_routine_values`, `SavePolicy`), example `gameplay_routine_check`, `tools/check-gameplay-routine-domain.py`, `notes/gameplay-routine-review.md` | Only Routine on current-list NPC owners without Item; exact ContinueRoutine + 30 native Rtn_* names, nonempty old/new proxies, runtime fields/wrappers/peers retained. Shared-prefix remap keeps duplicate string indices; mounted final-save frames, strings and owner/ancestor envelopes guarded. Legacy, presence and mixed edits refuse; no runtime AI claim. |
| Skills consumers and owners (read-only) | `tools/check-gameplay-skills-consumers.py`, example `skills_owner_survey`, the same review note | Local unchecked combat/Info/control uses; nullable RTTI is not a downstream guard. Missing GetTotal=-1 and negative protection can cancel damage. Setter/callback/HP-MP-XP coupling differs from raw OnRead and saved-array restoration. Special NPC/Routine exceptions and nonpositive corpse HP stay explicit; no edit, construction or save-compatibility authorization. |

## Dev workflows

PhysicsScene read-only inspection: `property_sets/physics_scene.rs`,
`tools/check-physics-scene.py`, `tools/check-physics-scene-consumers.py`,
`gameplay_set_survey GAME eCPhysicsScene_PS` and `physics_scene_owner_survey`;
`notes/physics-scene-review.md`. Strict v211/ten-field schema, u16-only payload;
native missing-set construction, singleton/INI application and registered World_MCP census.
Accepted gravity-only authoring: `physics_scene::check_physics_scene_values`, `physics_scene/save.rs`,
`gameplay_physics_scene_check` and `tools/check-physics-scene-evidence.py`. Only existing layer
World_MCP Y in -981..0, exact defaults/peers/envelopes, shared checked Clock world registry and
fresh/final-save guards. Atomic installed/staged refusals/restores; no presence/runtime claim.

Navigation read-only schemas: `property_sets/navigation.rs`, `navigation_set_survey`,
`tools/check-navigation-wire.py` and `tools/generate-navigation-schemas.py`;
`notes/navigation-review.md`. Eighteen exact version/list frames, independent outer/internal
versions and preserved raw date bits. Legacy Trail stays distinct from BackTrail; inspection
does not enable donors or authorize navigation geometry/cache changes.

Navigation dependency checkpoint: `navigation_owner_survey`, `tools/check-navigation-consumers.py`,
`tools/check-navigation-lifecycle.py`, `tools/check-navigation-pipeline.py`,
`tools/check-navigation-dependency-evidence.py` and
`notes/navigation-review.md`. Bounded immediate/LEA scans retain a false cross-function hit,
a false nonzero-base LEA and a genuine split-pdata lookup separately. Mounted owner/GUID/world
census, paired array sizes and opaque XNAV archive round trips with a native-confirmed header;
timestamp/count observations do not prove graph invalidation or authorize edits.

Compiled navigation grid inspection uses `xnav::Grid`, `navigation_owner_survey --grid`
and `tools/check-navigation-grid.py`. Read ordered zone/path proxies and the six X/Z grid
parameters. Look up candidates with the native indexed arithmetic. Compare IDs with
mounted world sectors and keep the rest of the graph verbatim. See `notes/navigation-review.md`.

Compiled navigation geometry inspection uses `Grid::geometry`, `navigation_owner_survey --geometry`
and `tools/check-navigation-geometry.py`. Read the cached negative zones, collision circles and
preferred paths in stream order. Pair the separate metadata by position. Compare owner and area
IDs with mounted world sectors. Preserve the following topology bytes. See `notes/navigation-review.md`.

Compiled zone topology inspection uses `Geometry::zone_topology`,
`navigation_owner_survey --zone-topology` and `tools/check-navigation-zone-topology.py`.
Pair zone test results by position. Resolve property-set proxy type through the archive string table.
Check the three geometry index lists against the corresponding cache arrays. Keep network indices
and links verbatim. Compare with the grid, geometry area IDs and mounted owners. See `notes/navigation-review.md`.

Compiled circle cluster inspection uses `ZoneTopology::circle_clusters`,
`navigation_owner_survey --circle-clusters` and `tools/check-navigation-circle-clusters.py`.
Read ordered direct neighbors for each circle and area ID. Check both circle indices against
the geometry array. Compare reciprocal links with circle area IDs and zone membership.
See `notes/navigation-review.md`.

Compiled path topology inspection uses `CircleClusters::path_topology`,
`navigation_owner_survey --path-topology` and `tools/check-navigation-path-topology.py`.
Pair cached test results by position. Read the path proxy, network index and six ordered
intersection vectors. Compare float bits with the corresponding mounted path properties.
See `notes/navigation-review.md`.

Compiled Interaction binding inspection uses `PathTopology::interaction_bindings`,
`navigation_owner_survey --interaction-bindings` and `tools/check-navigation-interaction-bindings.py`.
Read ordered Interaction and area proxy pairs with their original class indices and IDs.
Keep empty or repeated rows. Compare owners with selected layers and areas with the grid.
See `notes/navigation-review.md`.

Compiled navigation helper results use `InteractionBindings::helper_test_results`,
`navigation_owner_survey --helper-test-results` and `tools/check-navigation-helper-test-results.py`.
Read separate ordered FreePoint and NavOffset arrays with raw result numbers and proxy IDs.
Compare cached statuses with the mounted property sets. See `notes/navigation-review.md`.

Compiled area graph inspection uses `HelperTestResults::area_graph`,
`navigation_owner_survey --area-graph` and `tools/check-navigation-area-graph.py`.
Read area incidence, transition coordinates and weighted adjacency through the end of XNAV v6.
Check the node indices and preserve the original edge padding. See `notes/navigation-review.md`.

Compiled area graph input diagnostics use `navigation_owner_survey --area-graph-inputs`
and `tools/check-navigation-area-graph-inputs.py`. Compare cached and layer centers under the
mounted matrix, compare endpoint IDs and calculate path and zone weights on the cached incidence.
Verify position and distance arithmetic with isolated SharedBase exports. See `notes/navigation-review.md`.

XNAV freshness diagnosis uses `navigation_owner_survey --cache-freshness` and
`tools/check-navigation-cache-freshness.py`. Compare mounted date maxima with header dates and
counts. Trace the New Game and Load Game bypass and keep cache load, in-memory recompilation
and the write gate distinct. See `notes/navigation-review.md`.

Navigation authoring evidence is in `notes/navigation-authoring-review.md`. Check all 80 fields
against the 18 historical frames. Bind final plans to the merged mounted project and the cache
inputs for each operation. Use the profile review in OpenSpec 2.4c before enabling replacements.

Use `property_sets/aizone.rs` for the reviewed AIZone Guild replacement. Use
`Index::from_vfs_after` in `registry.rs` to resolve the selected sector and layer from combined
document changes. Verify staged readback, installed-copy rollback and dependency conflicts with
`property_sets/aizone_tests.rs`. See `notes/navigation-authoring-review.md`.

Use `navigation_owner_survey --path-cost-preview` to compare mounted path inputs with
both reciprocal XNAV edges. Check array markers, decoded targets and edge padding against
the original bytes. Reopen the in-memory archive and restore the changed weights.
See `notes/navigation-authoring-review.md`.

Use `xnav::plan_path_cost` to save a path factor with its selected world's XNAV. Use the
shared selected-layer lookup in `registry.rs` and the paired document plan in
`document.rs`. Use the document backup to restore both files. See
`notes/navigation-authoring-review.md`.

Use `navigation_owner_survey --zone-cost-preview` to check every directed edge inside
a zone. Match the positions and zone IDs of its mounted transition endpoints. Use
`cost_preview.rs` in the survey to verify the XNAV field offsets, readback and reversal.
See `notes/navigation-authoring-review.md`.

Use `xnav::plan_zone_cost` to save a zone factor with all reciprocal zone weights.
Use the same paired document transaction and restore procedure as for path factors.
See `notes/navigation-authoring-review.md`.

Use `Grid::path_cells` to compare registered two-point path footprints in world coordinates.
Use the typed topology and graph writers in `xnav/` to assemble the verified Testlevel pair.
Check reciprocal weights and preserve unrelated record bytes. See the paired save test and
`notes/navigation-authoring-review.md`.

Use `xnav::plan_testlevel_path_endpoint_move` to plan the reviewed 25 cm endpoint move.
Check the selected project and template inputs, exact cache and reciprocal Door
projection before building the paired document plan. Replay the outer zone contour
and linked exclusions using `xnav/path_crossing.rs`. Compare the stock vectors
before writing. See `notes/navigation-authoring-review.md`.

Use `tools/check-navigation-nav-path-edit-preview.py --world World` to survey
25 cm endpoint moves. Check compiled consumers, zone samples, exclusions and
the reciprocal graph. Verify the cache rewrite and reversal in memory. See
`notes/navigation-authoring-review.md`.

Use `xnav::plan_monastery_path_endpoint_move` with the full path ID to save
one reviewed World move. Use `xnav::plan_monastery_path_endpoint_moves` to
save both reviewed moves from the same stock snapshot. Check the exact
mounted inputs and both output hashes. Save the layer and XNAV under the
shared document backup. See `notes/navigation-authoring-review.md`.

Use `nav-path-edit door` and `nav-path-edit door gate` to compare both Testlevel Door
owners after a paired load. Read the cached Interaction ID separately. Replay the
native bounds point and compare the stored threshold with the reciprocal owner's
projection. See `tools/check-live-nav-path-edit.py`.

Use `navigation_owner_survey --path-target-flag` to inspect the live target restriction
in authored NavPath records. Compare full path IDs across the XNAV grid, topology and graph.
Verify the Rev.2045 route checks with `tools/check-navigation-path-target-flag.py`.
See `notes/navigation-authoring-review.md`.

Use `nav-target` in the dev bridge to compare the native point and player route queries
at the same position. Verify the destination area before the synchronous flag probe.
See `mods/live-verbs/nav_target_probe.h` and `notes/live-bridge.md`.

Use `navigation_owner_survey --label-presence` to compare Label creator chains,
incoming references and cached FreePoint IDs. Check both native template transfer
branches with `tools/check-navigation-label-presence.py`.
See `notes/navigation-authoring-review.md`.

Use `navigation_owner_survey --label-removal-preview` to follow the creator
and template references to all affected owners. Compare callback bounds and
verify exact reversal of the proposed bytes. See `notes/navigation-authoring-review.md`.

Use `tools/check-navigation-guard-points.py` with the removal preview report
to verify serialized NPC GuardPoint links to Hlp_Guard and their native script
consumers. Match the full target ID for owners with the same name.
See `notes/navigation-authoring-review.md`.

Use `property_sets::navigation::plan_hlp_guard_label_removal` and
`plan_hlp_guard_label_addition` for the nine-file edit. Check both XNAV
caches and the NPC GuardPoint sources before applying the transaction.
See `notes/navigation-authoring-review.md`.

Use `nav-label` to read the SP_Monastery name lookup, exact pose and native
FreePoint result from a loaded World. Use `tools/check-live-nav-label.py` to
compare the stock and paired loads. See `notes/navigation-authoring-review.md`.

Use `property_sets::navigation::plan_sp_monastery_label_removal` to save
the verified layer and template under one document backup. Check the mounted
creator, selected World and compiled FreePoint before applying the pair.
See `notes/navigation-authoring-review.md`.

Use `property_sets::navigation::plan_sp_start_label_removal` and
`plan_sp_start_label_addition` for a shared template with owners in two
worlds. Check both selected layers, both caches and the full set of names
and creator links before saving all three documents. See
`notes/navigation-authoring-review.md`.

Use `navigation_owner_survey --nav-helper-links` to inspect both NavHelper proxies,
their resolved markers and compiled Interaction rows on doors. Reproduce the native
door/path consumer checks with `tools/check-navigation-nav-helper-links.py`.
See `notes/navigation-authoring-review.md`.

Use `risen live nav-door <door-guid>` to compare the native marker query with the
Door's stored path and its reciprocal door. Verify the accessors and the broader
loaded-sector lookup with `tools/check-live-nav-door.py`.
Use `risen live nav-door marker <marker-guid>` for standalone stock marker queries
with the same native arguments.
Use `risen live nav-door compare <door-guid> <marker-guid>` to compare the native
projection by exact bits and count all loaded Door owners of the resolved path.

Use the mounted property-set replacement in `property_sets/nav_target.rs` for the
existing v43 flag on stock attack paths. Reuse `property_sets/navigation_save.rs`
for the creator, registration and cache checks. See `notes/navigation-authoring-review.md`.

Use `navigation_owner_survey --anchor-type` to follow authored Navigation routine
points to direct Interaction children and their Anchor owners. Compare exact-name
Roam and Patrol groups per selected world. Verify the destination branches and
replacement refusals with `tools/check-navigation-anchor-type.py`.
See `notes/navigation-authoring-review.md`.

Use `navigation_owner_survey GAME --routines SAVE_DIRECTORY` to compare the
authored index and ordered Navigation routine list with saved type-5 records.
Reuse `SavedSet::references` for ordered saved names and point proxies. Check
selection and relevance-1 restore with `tools/check-navigation-routines.py`.
See `notes/navigation-authoring-review.md`.

Use `navigation_owner_survey GAME --state-proxies SAVE_DIRECTORY` to compare
authored and saved Navigation destination and area proxies. Preserve the
presence marker and ID metadata. Check the save slots and area updates with
`tools/check-navigation-state-proxies.py`. See `notes/navigation-authoring-review.md`.

Use `navigation_owner_survey GAME --water-callbacks` to count omitted, empty and
named Navigation water callbacks. Check exact Script registrations and the three
contact branches with `tools/check-navigation-water-callbacks.py`.
See `notes/navigation-authoring-review.md`.

Use `navigation_owner_survey GAME --trail-state SAVE_DIRECTORY` to inspect
legacy Trail, saved BackTrail and visited-network indices. Match saved indices
with the effective navigation cache for the save's world. Check native update,
eviction and save framing with `tools/check-navigation-trail-state.py`.
See `notes/navigation-authoring-review.md`.

Use `navigation_owner_survey GAME --guide-walk SAVE_DIRECTORY` to count stored
guide modes and check actor peers and complete v40 Navigation payloads. Verify
the registered guide states, destination command and native movement conversion
with `tools/check-navigation-guide-walk.py`. See `notes/navigation-authoring-review.md`.

Use `navigation_owner_survey GAME --start-position SAVE_DIRECTORY` to compare
the exact authored and saved Navigation vectors and mounted owner coordinates.
Verify registration, script inputs and the save read/reset order with
`tools/check-navigation-start-position.py`. See `notes/navigation-authoring-review.md`.

Use `navigation_owner_survey GAME --last-usable-position SAVE_DIRECTORY` to
compare last usable Navigation vectors by stored area role. Verify movement,
trail seeding and NPC recovery gates with `tools/check-navigation-last-usable-position.py`.
See `notes/navigation-authoring-review.md`.

Use `navigation_owner_survey GAME --offset-pairs` to compare NavOffset pose and
direction counts and match helper cache rows with Interaction owners. Verify
target selection, animation and area testing with `tools/check-navigation-offset-pairs.py`.
See `notes/navigation-authoring-review.md`.

RigidBody read-only inspection: `property_sets/rigid_body.rs`, `tools/check-physics-rigidbody.py`,
`gameplay_set_survey GAME eCRigidBody_PS`, `notes/physics-rigidbody-review.md`. Exact v65 header,
13 own plus inherited PhysicsEnabled fields and 86-byte class state; raw vectors/blocks retain
their bits, schema acceptance enables no donor edits. 5917 stock sets / 3092 exact documents.
Consumers: `tools/check-physics-rigidbody-consumers.py`, `physics_rigidbody_owner_survey` and
the same note pin actor caches, interpolation steps, template clone/replacement and inventory/
script state changes. Inspection or native setter fallback alone does not authorize actor
construction or old-save compatibility.

Accepted RigidBody mass replacements: `property_sets/rigid_body/save.rs`,
`check_rigid_body_values`, `tools/generate-rigidbody-profiles.py`, `gameplay_rigidbody_check`
and `rigidbody_binding_audit`. Only existing ordinary Item TotalMass in layers/templates,
finite old/new 0.2..300; 13 pinned peer signatures, frozen raw/peer/owner/creator envelopes and
fresh resource checks before backup/write. 144 atomic late refusals, eight composed positive
saves; 2393 eligible layer / 503 template no-ops and replacements, exact report repeat and staged
save/restore. No implicit template propagation, live-mass or old-save persistence claim.

Paired crate conversion fixture: `rigid_body_cold_load --verify-conversion` and
`notes/physics-rigidbody-review.md`. Combine two document plans and assess the
post-reverse reference graph before deleting a dedicated creator. Compare the
complete scratch tree on each refusal and verify both directions by readback and restore.

Repeated snapshot owner queries: `references::Document::{layer,template}` lazily decode immutable
baseline bytes behind shared Arcs. Changed/composed documents get their own caches; fresh VFS,
resource and final-save checks still run. Do not use these caches for mutable documents or live pointers.

| Need | Reference |
|---|---|
| Build → deploy → launch → read log | skill `risen-deploy-test`; `tools/deploy-world-debug.ps1` |
| Start a quick test game | DLG_MENU_GAME → "Тест"/"Test" (needs `bin\mods\test_start.dll` + menu.dll): `[Test] World` from `test_start.ini`, no intro video, no wake-up scene. Normal "Новая игра" loads the island. |
| Object/camera/time controls in game | `mods/world-debug/`, `notes/world-debug.md` |
| Query / drive the running game from a shell | `notes/live-bridge.md`, skill `risen-live-bridge`; host `mods/live-bridge/`, verbs `mods/live-verbs/` (hot reload: `risen live reload`) + `risen live <verb>` (`rust/risen-cli/src/live.rs`): pipe `\\.\pipe\RisenLive`, one JSON line each way, verbs run in the window proc. `status` = world, hero pos/yaw (0 = +Z, 90 = +X), day/time; `teleport`/`look`, `near`/`show`, `move`/`rotate` by GUID |
| Walk all entities of the loaded world | `Near`/`FindEntity` in `mods/live-bridge/main.cpp` | Game `gCWorld::EnumEntities(bool(*)(eCEntity*,void*), ctx, 1)` (enabled sectors, statics included; return false = stop). GUID: virtual GetID, slot looked up in the `??_7eCEntity`/`??_7eCDynamicEntity` vtables. Spawned = Script `Entity::IsProcessingRangeEntered`; disabled-sector entities stay loaded but outside it |
| Move / turn an entity with physics + navigation in sync | `Teleport`/`Look` in `mods/live-bridge/main.cpp` | Script `Entity::GetPose` → edit the row-major bCMatrix (X +0x00, at +0x20, translation +0x30) → `Entity::MoveTo(bCMatrix)` (world matrix + rigid body pose + nav reset + stop). Hero: camera follows; a static-collision crate: collision moves too (both user-confirmed) |
| RE patch procedure | skill `risen-re-patch` |
| Fast mounted-corpus operation census | `rust/risen-formats/examples/census/mod.rs` (`#[path]` module of `gameplay_{base,lock,inventory}_check`) | Real-owner operations per document on worker threads (own GameVfs each), merged in document order; result-dependent additions stay sequential, so JSON matches a sequential run byte for byte. Threads = cores − 4 or `RISEN_CENSUS_THREADS`; process sets below-normal priority itself. |
| Change climbing permission live | `Climbable`/`ClimbInit` in `mods/live-verbs/main.cpp` | Resolve collision PS via Script PSCollisionShape::operator->; Engine SetIsClimbable invokes property notifications. Read stored/effective flags back; instance only, no pointers between commands. User confirmed animation on enabled crate with top ~172 cm. |
| Spawn a live entity from a template | `Spawn`/`SpawnInit` in `mods/live-verbs/main.cpp`, `notes/live-bridge.md` | Native Script Template(name) + Entity::Spawn(matrix,false), system layer. Template proxy is 8 bytes: copy-construct a consumed by-value argument, native Spawn frees it; free the scoped source once. Guard ABI/world readiness first. Crate/shield/Chicken visible in Testlevel_Plane; check `tools/check-live-spawn.bat`. |
| Construct and inspect a stock compound template fixture | `LoadCompoundBoundsFixture` and `ProbeTemplateBounds` in `mods/live-verbs/template_bounds_probe.h`, `notes/property-set-bounds-review.md` | Load the exact virtual path with mode 1. Check the returned template class and root ID. Assign the native root to the scoped proxy and reuse `Entity::Spawn` with the temporary flag. Compare parent links, sibling order and creator IDs with the mounted template. Compute tree boxes from the leaves to the root. |
| Verify Anchor bounds after a membership change | `ProbeAnchorBounds` in `mods/live-verbs/anchor_bounds_probe.h`, `template_owner_bounds --anchor`, `notes/property-set-bounds-review.md` | Check both membership directions after moving the temporary point. Read the callback and all three stored boxes before explicit `UpdateBoundary`. Restore the common parent and repeat the readback. Use world positions for the callback preview and the owner's matrix for the stored world node. |
| Verify a noninstanced particle boundary offline | `bounds::particle::preview_particle_boundary`, `tools/check-particle-bounds.py`, `template_owner_bounds --particle` | Pin Engine and SharedBase. Replay ordered records against the native callback on private buffers. Apply the inverse owner matrix only to a nonempty world union. Keep authored bounds approximate. |
| Check the instanced particle master lookup offline | `tools/check-particle-bounds.py --master-lookup`, `runtime_boundary_survey` | Check the cached lookup on private structures and the missing-creator fallback. Use the mounted creator ID to select a live fixture. A lookup can create a master when the registered entry has no cached master. |
| Check live shared particle bounds and registry removal | `mods/live-verbs/particle_master_probe.h`, `template_owner_bounds --particle-master`, `notes/property-set-bounds-review.md` | Read the cache entry before calling the boundary callback. Compare the callback with the master box and transform it at each instance pose. Track the master owner by GUID after the registry entry disappears. |
