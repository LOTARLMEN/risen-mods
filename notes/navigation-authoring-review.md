# Navigation authoring review — Rev.2045

Review the 14 classes and 18 historical frames documented in [Navigation wire and schema review](navigation-review.md). Use the field roles below when defining edit profiles. Retain every field until a specific profile defines its value domain, owners, dependencies and tests. Preserve the class and property headers, old fields, array order, proxy metadata and raw dates. Keep project authoring and saved-game navigation state separate.

## Field roles

The input column includes coupled geometry and historical metadata. Preserve those values as a unit where the source of a derived component is uncertain. A field can feed the compiler and still have a storage role in the project. The last column records the strongest reviewed dependency for each class.

| Class | Project or coupled inputs | Cached, runtime or normalized state | Dependency |
|---|---|---|---|
| gCCollisionCircle_PS | `EnabledAsObstacle`, `DefaultRadius`, `Offset`, `Radius`, `Type` | `CircleCount`, `ZoneEntityProxies` | `EnabledAsObstacle` changes registration. `OnPostRead` derives the count from the offsets and replaces a zero default radius with 200. Preserve count, offsets and radii together. Compiled records store transformed offsets, radii, type and area IDs. |
| gCDynamicCollisionCircle_PS | `Radius` | — | Navigation creates and attaches the runtime obstacle using the actor and its current zone. Check the actor, creator and movement peers. |
| gCNavigation_PS | `Routines`, `OnEnterWater`, `OnLeaveWater`, `OnWater` | `StartPosition`, `CurrentRoutine`, `CurrentDestinationPointProxy`, `CurrentZoneEntityProxy`, `LastZoneEntityProxy`, `LastUseableNavigationPosition`, `LastUseableNavigationZoneProxy`, `LastUseableNavigationZoneIsPath`, `Trail`, `BackTrail`, `VisitedNavClusters`, `GuideWalkMode` | Preserve startup and save-state fields together. Routines also occur in saved state. `OnPostRead` calls `GameReset` and supplies a Start routine when absent. Check routine points, script roles and actor peers. Preserve historical absent fields and alternate trail types. |
| gCNavZone_PS | `Point`, `Radius`, `RadiusOffset`, `ZoneIsCCW`, `CostFactor`, `TopToleranz`, `BottomToleranz`, `LinkInnerArea`, `LinkInnerTopArea`, `LinkInnerBottomArea` | `NavTestResult` | Treat radius/offset/winding as coupled shape metadata. The owner matrix, zone geometry and path intersections feed the grid and graph. `CostFactor` is baked into zone weights. The cache restores test result, network index and geometry lists. |
| gCNegZone_PS | `Point`, `Radius`, `RadiusOffset`, `ZoneIsCCW` | `ZoneEntityProxy`, `NavTestResult` | Retain coupled shape data. Zone detection derives the binding and the cache carries the transformed polygon, zone ID and test result. |
| gCNavPath_PS | `Point`, `Radius`, `UnlimitedHeight`, `CostFactor`, `TopToleranz`, `BottomToleranz`, `LinkInnerArea`, `LinkInnerTopArea`, `LinkInnerBottomArea`, `OnlyPlayerAsTarget` | `ZoneAEntityProxy`, `ZoneBEntityProxy`, `ZoneAIntersectionMargin1`, `ZoneAIntersectionMargin2`, `ZoneAIntersectionCenter`, `ZoneBIntersectionMargin1`, `ZoneBIntersectionMargin2`, `ZoneBIntersectionCenter`, `NavTestResult` | Keep points and radii paired. The compiler derives endpoint IDs and intersections. The loader restores intersection vectors and test results and separately restores graph bindings. `CostFactor` and local path lengths determine path weights. Keep `OnlyPlayerAsTarget` absent in v42. |
| gCPrefPath_PS | `Point`, `PointRadius`, `Radius`, `RadiusOffset` | `ZoneEntityProxy`, `NavTestResult` | Keep point and radius arrays paired and scalar radius/offset coupled. Zone detection and compiled geometry use the owner and its world matrix. The cache retains the derived area binding and test result. |
| gCNavHelper_PS | `LinkedToEntityProxy`, `LinkedToSecondEntityProxy` | — | The first proxy supplies a door path search position. All second proxies are empty in the mounted corpus. The native compiler writes separate Door and NavPath runtime bindings. See the NavHelper link review below. |
| gCNavOffset_PS | `OffsetCircle`, `OffsetPose`, `AniDirection` | `NavTestResult` | Keep motion poses and animation directions paired. Positions contribute to bounds. The compiled test depends on the interaction owner and current navigation areas. |
| gCAnchor_PS | `AnchorType`, `MaxUsers`, `PatrolIndex` | — | Direct child events and Interaction creation maintain membership. Anchor creation registers the set. Anchor removal also clears linked Interaction pointers. |
| gCAIHelper_FreePoint_PS | — | `NavTestResult` | Pose, name and peers belong to the owner. Routine and script consumers can refer to the point. The cache restores test results, including unnamed numeric values. |
| gCAIHelper_Label_PS | — | — | The empty property list has no value edit. Owner identity, names, pose, template binding and FreePoint/MapInfo peers still matter for presence. |
| gCAIZone_PS | `Guild`, `Group`, `SecurityLevelFunc` | — | The wrappers read these three fields from the live property set. SecurityLevelFunc is a script proxy. Check the selected project's scripts and retained NavZone, portal-room or arena peers as appropriate. |
| gCArena_PS | — | `Status` | Arena has save relevance 2 and script-visible state. A matching set in the base entity is required for the saved-set replacement. |

The extra eight-byte modification date in CollisionCircle, NavZone, NavPath, NegZone and PrefPath is metadata. Retain it exactly with the class version. Setters and some cache writebacks stamp the date in memory. The normal new-game and saved-game paths bypass the date/count freshness check. The archived cache therefore needs its own source and dependency checks when an operation changes data it consumes.

## Independent value candidates

OpenSpec 2.4c1 implements replacement of the existing `Guild` on mounted layer owners with exactly `gCAIZone_PS` and `gCNavZone_PS`. Use `property_sets::plan_layer_in_project` with one replacement donor. The original and proposed guilds use the five reviewed encodings (0, 1, 4, 5 and 6). The plan preserves the original headers, string table, `Group`, `SecurityLevelFunc` and all NavZone bytes. The final transaction verifies owner and ancestor records, the resolved creator chain, unique selected-world registration and the effective XNAV bytes.

The inventory contains 1,114 instances of this two-class signature. A direct layer scan found 1,113 instances, each with a serialized creator reference. The stock `Testlevel_Nav.lrent` staging and restore test resolves the creator and selected world. It changes one byte, rereads the staged output and compares the mounted source and XNAV with their originals. The test is opt-in through `RISEN_AIZONE_GAME` and `cargo test -p risen-formats --lib aizone_guild_mounted_stock_layer_stages_and_restores -- --ignored`. The standard test run uses isolated temporary trees for both staged and installed saves. AIZone templates, portal-room signatures and arena signatures each need a reviewed profile.

The official script API supplies the field roles. `Script.dll` `Entity::GetAIZoneGuild` at `0x2085a0` looks up type 74 and reads `+0x28`. `GetAIZoneGroup` at `0x2084a0` copies `+0x30`. `PSAIZone::GetSecurityLevel` at `0x2173e0` checks the proxy at `+0x38`, returns zero when the check fails, and otherwise calls the script proxy. Game `IsReferencedByTemplate` and `GetSaveGameRelevance` return false and zero for AIZone. The editor still needs to verify the creator binding of an existing layer owner because the owner envelope can change independently of the AIZone set.

### AIZone Group consumers

`GetAttitudeToRoomOf` reads the observing NPC's Group and the other entity's room Group. With a valid room AIZone, an exact nonempty NPC Group match returns `gEAttitude_Friendly` (1). Empty or unequal groups use the guild comparison. `PerceivePlayerRoom` uses Group on its distinct-room branch. It rejects unequal or empty groups and continues its other perception checks for an equal nonempty group. Two entities in the same room bypass this comparison. `OnGetEntityDebugLines` displays the room string as `R-Group`.

Both script getters copy the string at AIZone `+0x30` and return an empty string when the set is missing. `SharedBase.dll` compares the stored string bytes without folding case. The Game setter copies the supplied string between the two property notifications. Five direct stock Script_Game reads reach the three consumers above. Both wrapper setter calls reach the Game setter. The check covers direct imported calls and jumps in the pinned stock binaries.

The mounted survey finds 1,211 AIZones. All 54 populated Groups are on the 94 portal-room owners. Ordinary AIZone/NavZone pairs, arena owners and all other AIZone records have empty Groups. World contains all 42 nonempty labels. Of those, 39 also occur in World NPC Group values, covering 47 room records and 79 NPC records. Seven labels occur in multiple rooms. `DonHut02`, `Nov11` and `Sara` have no exact NPC Group match in World. A rule that requires an NPC match would exclude `Sara`, a label shared by five rooms.

Treat group values as exact relationship labels. A new string can change both a room's attitude match with an NPC and which distinct rooms satisfy the perception check. The reviewed AIZone replacement keeps Group fixed. Use `navigation_owner_survey GAME --aizone-group` to inspect Group values and planner refusals. Run `tools/check-navigation-aizone-group.py` to repeat the native checks. Reports are under `build/tests/navigation-development/step4-aizone-group`.

### AIZone SecurityLevelFunc dispatch

`Entity::GetAIZoneSecurityLevel` checks property-set type 74 and calls the PSAIZone getter. The getter checks the script proxy at `+0x38`. A missing set or invalid proxy returns `0`. A valid proxy calls its resolved script with null self, null other and argument zero, and forwards the script result. The lookup trims both ends and compares the remaining name exactly against the registered Script table.

The stock Script_Game helper at `0xeebd0` checks the entity's separate security property names first. It uses the room AIZone if there is no matching override or the override returns zero. The review finds 12 direct calls to this helper, including `AssessPlayerRoom`, `AssessPlayerUseBed` and `AssessTheft`. `AssessPlayerRoom` branches on levels `1`, `2` and `>=3`. `SL_Public` returns `1`, `SL_Watched` returns `2` and `SL_Forbidden` returns `3`. `SL_DonTemple` can return `0`, `1` or `3` according to `CAP`, `DonTemple_Public` and the harbour quest result. Registration alone does not establish equivalent room behavior.

The stock Script table contains 1,238 names, including 14 `SL_` registrations. Of 1,211 mounted AIZones, 1,125 have no callback. All 86 populated callbacks belong to portal rooms. World has 84 and Testlevel has two. The 83 resolved proxies use 12 names. `SL_Casern` and `SL_Vulcan` are registered and absent from the mounted AIZone field. Three World proxies contain the unregistered `SL_None` in `Levelmesh_Harbour.lrent` (entities 20 and 27) and `Levelmesh_Monastery.lrent` (entity 30). Retain the authored name. Replacing it with `SL_Public` changes the getter result from the unresolved fallback `0` to `1`.

Use `navigation_owner_survey GAME --aizone-security` to inspect authored proxies and five planner refusals. Pass the resulting report to `tools/check-navigation-aizone-security.py --game GAME --owners REPORT --out RESULT`. The checks preserve the mounted sources and the existing Guild-only policy. Evidence is under `build/tests/navigation-development/step4-aizone-security`.

### Arena Status initialization and restore

`gCArena_PS::StaticConstructor` registers `None` as `0` and `Running` as `1`. The constructor copies the default `None` to `+0x28`. The class-specific project reader and writer only consume and emit the version-1 word. `Status` is in the reflected property list. `PSArena` reads it from a type-50 set and returns `0` if the set is missing. Its setter delegates to Game.

The arena branch of `gCQuest::SetStatus` writes `Running` when the quest status is `1` and writes `None` otherwise. `gCQuest::OnLeave` checks `Running` in two branches. `SelectRoutineDestination` returns early for a running arena and `SelectRoutineTask` selects `ZS_Arena`. A further combat-state branch stops and resumes the routine when its arena is idle. These paths treat `Running` as active quest and routine state.

The Arena set is persistable and returns save relevance `2`. The entity writer serializes the full reflected Arena object. The reader looks up the currently attached property set by type. For a matching relevance-2 set it removes the current class, reads the saved object and attaches the decoded replacement. The inherited `OnPostRead` is empty. When the current set is absent, the reader consumes the saved payload and moves on. This branch therefore cannot restore an Arena set removed from the base entity. These are findings from the native path. The survey does not load a saved game.

`Arena_Don` and `Arena_Monastery` are selected in World, both with entity save-relevance flag `1` and the same direct creator `Nav_Zone_Arena`. The two layer instances and the template have the same Arena/Anchor/AIZone/NavZone signature and `Status = None`. Use `navigation_owner_survey GAME --arena-status` for two-layer and one-template coverage. The planner refuses all nine probes for replacing `Status` with `Running`, removing Arena, and adding it to an owner copy. Run `tools/check-navigation-arena-status.py` to repeat the native checks. Evidence is under `build/tests/navigation-development/step4-arena-status`.

### Anchor registration and Interaction membership

Engine sends child events `1` and `2` from `eCEntity::OnAttachChild` and `OnDetachChild` to the immediate parent's listeners. The event carries the child. The Anchor listener reads type `40` (Interaction) from that child. It supplies the current Anchor owner on attach and clears the child's Anchor on detach. An Interaction set's own add event registers it with the navigation map, gets its immediate parent, and attempts the same binding. Its own remove event deregisters it from the map and clears the Anchor proxy.

Engine sends property-set events `3` and `4` from `AddPropertySet` and `RemovePropertySetAt`. The add event follows insertion. The remove event runs before Engine detaches the set. The Anchor listener registers its own added set in the NavigationAdmin list and returns. Existing children need a binding event of their own. On removal, Anchor deregisters itself and clears each linked Interaction in reverse order. `SetAnchorPoint` removes the old list entry and clears the proxy at `+0x198`. It requires type `65` on a new target before appending the Interaction and writing the new proxy. Membership uses a duplicate-checked pointer array. `MaxUsers` is outside the membership add path.

The mounted survey checks 229 layer Anchors and nine templates. It finds 448 direct Interaction children under 226 Anchors and zero deeper Interaction descendants with an Anchor ancestor. Of the 145 Anchor records with `MaxUsers = 0`, 133 have at least one direct Interaction child. All children match full property IDs in the selected world's XNAV Interaction rows. World has 442 children and 1,000 rows. Testlevel has six children and seven rows. All 1,007 rows carry an area on another owner. The XNAV load branch sets the area at Interaction `+0x1e8`; the hierarchy events set the Anchor at `+0x198`. The current Interaction project writer emits the version and object-list data. The current Anchor writer emits the version word. Both membership directions are rebuilt in memory.

Use `navigation_owner_survey GAME --anchor-membership` to inspect the authored hierarchy and compare cached areas. Six mounted profiles cover twelve planner refusals for removing Anchor and adding it to an owner copy. Run `tools/check-navigation-anchor-membership.py` to repeat the native event and listener checks. Evidence is under `build/tests/navigation-development/step4-anchor-membership`.

### Anchor MaxUsers and PatrolIndex

`gCInteraction::CanInteractWith` checks the selected point's occupant first. If the point has an Anchor, it uses positive `MaxUsers` directly and substitutes the current membership count for zero. It counts occupied member slots except the acting entity. The capacity check passes when that count plus one is within the limit. `PSAnchor::GetMaxUserCount` instead limits a positive `MaxUsers` to the current membership count. `SelectRoutineDestination` subtracts `PSAnchor::GetUserCount`, which counts occupied slots with no excluded entity. The script checks for at least one free slot before considering an Anchor and again before requesting its points. Keep both calculations distinct.

The 229 layer records have 136 automatic capacities, 12 explicit limits below the number of direct points, 72 equal to that number, and nine above it. For the nine above it, the two formulas yield different limits when fed the authored direct-child counts. The survey uses candidate counts from the mounted hierarchy. Runtime occupancy and active membership still determine the result of a given interaction.

`Entity::GetNextPatrolPoint` scans the current registered Anchor list for type `Patrol` and an exact name match. It retains the last point with `PatrolIndex = current + 1` and the last point with index zero. It returns the successor when present and the index-zero point otherwise. `SelectRoutineDestination` invokes the helper on the same-name Patrol branch. Duplicate indices can make registration order observable.

The mounted World has 57 Patrol Anchors grouped by 20 exact names. Thirty-four points have successor candidates and 23 fall back to index zero. Four fallback choices have two candidates. The duplicate-zero groups are `Anchor_Patrol_Sergio` and `Anchor_Patrol_HarbourGuard_03`. The latter also lacks index `1`. `Anchor_Patrol_Monastery_Library` lacks index `2`, so index `1` wraps before index `3`. Preserve the authored indices. The survey reports all possible candidates and leaves live registration order unresolved.

Use `navigation_owner_survey GAME --anchor-values` to run four replacement probes on mounted layers. Pass its report to `tools/check-navigation-anchor-values.py --game GAME --owners REPORT --out RESULT`. The planner refuses the four changes. Capacity edits need current membership and occupancy semantics. Patrol edits need the complete selected-world group and its successor and fallback effects. Evidence is under `build/tests/navigation-development/step4-anchor-values`.

### AnchorType and routine destinations

`PSNavigation::GetRoutinePoint` reads the current Navigation routine. Time 0 requests its sleeping point. Time 2 requests its relaxing point. Both use the working point when the requested proxy returns null. Other times use the working point. `SelectRoutineDestination` gets the Anchor of the requested point through its Interaction set and its live Anchor proxy. When that lookup returns None, the requested point itself enters destination selection. The separate `SelectHumanRoutineTask` path reads the requested Interaction's `RoutineTask` script.

The script keeps the current destination if its Anchor is the same as the requested one and the type is Local (0) or Event (3). Roam (1) scans the registered Roam Anchors for an exact name match, excludes the current Anchor and requires a free slot. The script chooses randomly from the remaining group before requesting its Interaction points. Patrol (2) runs the next-point helper from the current Anchor when the names match. The subsequent capacity check applies to the selected Anchor before the script gets its Interaction points. These branches depend on loaded membership and occupancy.

World contains 127 Local, 43 Roam and 57 Patrol Anchors. Testlevel contains two Roam Anchors. The 45 Roam Anchors form 18 groups by selected world and exact name. The 57 Patrol Anchors form 20 groups in World. The corpus has one Event Anchor, in a template. The survey finds 516 authored working, relaxing and sleeping references on 132 source entities that reach 247 direct Interaction children under 163 Anchors. All target IDs resolve uniquely within a shared selected world and their metadata matches. None of these references points directly to an Anchor. Local accounts for 428 references, Roam for 47 and Patrol for 41.

Use `navigation_owner_survey GAME --anchor-type` and `tools/check-navigation-anchor-type.py --game GAME --owners REPORT --out RESULT`. Verify the four refusal probes for changing the type. The stock cases cover three layer types and the Event template. Preserve the type until an edit profile can check the affected routine points, exact-name group and live selection. The survey covers authored Navigation routines. Scripts and saved games can supply additional points. Reports are under `build/tests/navigation-development/step4-anchor-type`.

### Navigation routine selection and saved state

`gCNavigation_PS::SetRoutine` searches the ordered `Routines` array from index zero. It writes the index of the first exact name match and returns true. A miss leaves the index intact and returns false. The script wrapper requires Navigation on its entity. The dialogue command compares the current and requested names and can mark `ScriptRoutine.RoutineChanged` before calling `SetRoutine`. The separate reflected `SetCurrentRoutine` setter writes the supplied signed index. The name and point getters compare that index as unsigned against the list count, so negative and out-of-range indices return an empty name or a null point.

The v40 native save writer stores the signed `CurrentRoutine` at payload offset 14, followed by the array marker, count and ordered records. Every record contains a version, inline name and working, relaxing and sleeping entity proxies. Engine finds the current property set by saved type ID and dispatches Navigation through relevance 1 to `ReadSaveGame` on that object. The reader replaces the index and resizes and fills the ordered list from the save. The save and project post-read hooks reset transient state. Both append `Start` only when the list is empty. The audited reset and append branches leave the index intact.

The mounted corpus contains 2,253 layer and 443 template Navigation sets. All have an in-range index and unique names within their lists. Of the layer sets, 109 have multiple routines and 16 select a nonzero index. The eight local saves contain 10,981 Navigation records. All 10,977 records with a matching mounted owner have identical ordered routine names and point IDs, including proxy presence and ID metadata. In 68 of those comparisons the saved index selects a different routine. Four saved records have no mounted owner match and remain outside the list comparison.

Use `navigation_owner_survey GAME --routines SAVE_DIRECTORY` to repeat the read-only comparison. Verify the native selection and save dispatch with `tools/check-navigation-routines.py --game GAME --out RESULT`. The three mounted probes for index change, name change and list reorder refuse. Keep the index and list coupled and require a saved-state policy before authorizing any replacement. Evidence is under `build/tests/navigation-development/step4-navigation-routines`.

### Navigation destination and area proxies

The four native v40 save reference paths `field_70`, `field_80`, `field_90` and `field_b0` match `CurrentDestinationPointProxy`, `CurrentZoneEntityProxy`, `LastZoneEntityProxy` and `LastUseableNavigationZoneProxy`. The save writer puts `LastUseableNavigationPosition` between the previous and last usable area proxies. It writes the path flag immediately after the last usable area proxy. The reader restores the same sequence. The save post-read hook calls `GameReset`, which clears transient fields and preserves these four proxies and their path flag. The base save post-read hook returns immediately.

`UpdateZoneIDs` queries the navigation map at the owner's current position. A valid result updates the last usable position, area and path flag together. When the new area resolves to a different entity pointer, the old current proxy becomes the previous area and the new proxy becomes current. `SetLastUseableNavPosition` checks for a resolved entity and uses the flag to choose the path or zone set on it. The separate `Reset` operation can call `UpdateZoneIDs`. The script setter can write the destination proxy directly.

The 2,696 authored Navigation sets have empty destination, current area and previous area proxies. The last usable area is empty in 112 sets and has one of three unresolved IDs in 2,584 sets. One ID occurs 2,580 times. All authored path flags are clear.

Across 10,981 saved records, 349 destination proxies resolve to 245 FreePoints and 104 other Interaction entities. The current area resolves to 10,387 zones and 20 paths. In the remaining 574 records it has a presence byte of one and a zero GUID. The previous area has 595 resolved targets, 23 present zero GUIDs and 10,363 absent proxies. The last usable area has 10,766 zones, 26 paths and 189 absent proxies. All 26 saved path flags pair with resolved paths. Resolution uses the mounted reference index. The survey compares 10,977 saved owners with their mounted layer values.

Use `navigation_owner_survey GAME --state-proxies SAVE_DIRECTORY` and `tools/check-navigation-state-proxies.py --game GAME --out RESULT`. Preserve the wire distinction between absence and a present zero GUID. The five mounted replacement probes refuse. Evidence is under `build/tests/navigation-development/step4-navigation-state-proxies`.

### Navigation water callbacks

Navigation registers three ordinary script proxies at `+0x20` (`OnEnterWater`), `+0x30` (`OnLeaveWater`) and `+0x40` (`OnWater`). The constructor leaves the proxies empty. The project proxy reader resolves nonempty names through the registered Script table. The lookup trims both ends and compares names exactly. The dispatch guard requires a resolved record with a function pointer.

`DetectWaterContact` stores the signed depth and water-zone entity on a hit and can call the zone's own `OnContact`. In Navigation `OnProcess`, a depth below zero means water contact. Entry calls the separate `CheckAutoLootWater` proxy before testing and calling `OnEnterWater`. Continued contact tests `OnWater`. Exit after prior contact tests `OnLeaveWater`. Each Navigation callback receives the actor as self, the last detected water entity as other and the depth truncated to a signed integer. The process records the new contact flag after this branch. The native save payload includes the previous-contact flag, while `GameReset` clears that flag and the last water entity during post-read.

The two stock player boundary callbacks select and start water effects. The entry callback resets the emitter and the exit callback destroys it. The continued-contact callback moves the emitter, updates its particle rate and forwards to `PlayerInDeepWater`. If that returns zero, it also considers `PlayerInFlatWater` at a depth of `-150` or below. All six script functions traced here are registered. `CheckAutoLootWater` skips the player and tests the other actor's ScriptRoutine AI mode before proceeding.

Of 2,696 mounted Navigation sets, 62 historical class-v1 records lack all three fields. Another 2,630 have three absent proxies. The remaining four sets contain the full registered player callback triple. They are the three `PC_Hero` layer owners in World, Testlevel and Testlevel_Plane and the `PC_Hero` template. The planner refuses activation of each player callback on a mounted ordinary owner and clearing each callback on a mounted hero.

Use `navigation_owner_survey GAME --water-callbacks` and `tools/check-navigation-water-callbacks.py --game GAME --owners REPORT --out RESULT`. Preserve omitted historical fields and proxy presence. Require a reviewed actor and phase-specific policy before editing the callbacks. Evidence is under `build/tests/navigation-development/step4-navigation-water-callbacks`.

### Navigation trail and visited-network history

`SetLastUseableNavPosition` reads the resolved zone or path's signed network index, skips negative indices and searches `VisitedNavClusters` for a matching index. It updates the position in place or appends a new index and position. Each record therefore tracks the latest recorded position for one network.

`UpdateBackTrail` uses CharacterMovement and samples a new pose when the list is empty or horizontal displacement exceeds 25 cm. When an empty list also has a valid last usable area ID, the function seeds it with the last usable position. It records a movement-mode tag, with fallback code 6 in the reviewed branch, and a zero marker. It drops oldest entries above 200 for the player or 600 for other actors. The reviewed `OnProcess` branch clears a non-player's BackTrail when the current area resolves and otherwise calls the updater.

The v40 native save writes both arrays in order. Visited entries carry version 1, an index and a vector. BackTrail entries carry version 1, a 28-byte pose, an integer tag and a marker byte. The reader replaces the ordered arrays and the post-read `GameReset` preserves them. The native save reader before v39 copies legacy poses and supplies zero tags and markers. Preserve the separate historical project property `Trail` with its original `bCMotion` elements and framing.

All 63 authored `Trail`, 2,633 `BackTrail` and 2,575 `VisitedNavClusters` arrays are empty. The eight saves contain 10,796 visited entries and 2,756 BackTrail poses. Each of the 10,795 World entries uses a network index present in the effective World cache. The remaining entry is in `EditorPlay01`, which has no effective cache in the mounted data. All visited lists have unique indices. All sampled BackTrail markers are zero. The survey checks index membership in the cache and compares stored arrays by exact numeric bits.

Use `navigation_owner_survey GAME --trail-state SAVE_DIRECTORY` and `tools/check-navigation-trail-state.py --game GAME --owners REPORT --out RESULT`. The planner refuses all three mounted array changes. Keep the runtime history and historical project frames intact when defining edit policies. Evidence is under `build/tests/navigation-development/step4-navigation-trail-state`.

### Navigation GuideWalkMode and guided movement

The Navigation property container starts at `+0xe8` and stores the enum at `+0xf0`. The constructors initialize it from the registered `Run` default, code 2. The Script wrapper reads that number and calls the reflected setter for writes. `gCQuest` owns a separate property with the same name at `+0x90`.

`StartGuidePlayer` calls `SetCurrentDestinationPoint`, assigns its fourth argument to the guide's `GuideWalkMode` and sets its Party member type to `PlayerGuide`. `ZS_GuidePlayer_Loop` reads the guide's mode and destination and passes both to `_AI_Goto_Ext`. `sAIGotoStart` requires Navigation and CharacterMovement. It converts Sneak, Walk, Run and Sprint from walk codes 0–3 to movement codes 2–5, then assigns the character's actual mode and Navigation's wished mode. `OnGuidePlayer` can stop that goto and enter the wait state. `StopGuidePlayer` clears the guide party type. The separate follower loop derives its movement request from distance.

All 2,253 mounted layer sets and 443 template sets store `Run` across the reviewed frames. All layer owners have CharacterMovement, ScriptRoutine and Party. One template lacks CharacterMovement. The native v40 Navigation save reader and writer omit `GuideWalkMode`. The save post-read `GameReset` leaves it in place. The full payload scan consumed 10,981 type-5 records in eight saves. It matched 10,977 records to mounted owners, all with authored `Run`. The remaining four owner IDs were missing. This establishes the Navigation payload layout and leaves active guide behavior across a reload unverified.

Use `navigation_owner_survey GAME --guide-walk SAVE_DIRECTORY` and `tools/check-navigation-guide-walk.py --game GAME --owners REPORT --out RESULT`. The planner refuses all three replacements of the mounted `Run` value. Evidence is under `build/tests/navigation-development/step4-navigation-guide-walk`.

### Navigation StartPosition and restore order

`StartPosition` is the three-component vector at `+0x50`. `Invalidate` sets it to positive zero. The ordinary constructor calls `Invalidate`, and the copy constructor calls it before reflected copying. The Navigation add event can register the attached non-template owner. With a running session, `RegisterNavigationPS` copies the owner's world position if all three stored components compare equal to zero. The session's separate `GotoStartPosition` command creates the player and places it at the world position of an entity resolved by a configured name.

`StartGotoRoutine` uses `StartPosition` as the goto target when the current destination entity is absent. `ZS_Ambient` tests the single-precision squared length against zero. On a zero result it assigns the actor's world position through the Navigation setter and uses that position for the goto. `ZS_Ambient_Loop` uses the vector as the center for a random navigation point. `ZS_AmbientObserve` uses it as a point target when its on-destination test permits movement.

Navigation save v40 writes `StartPosition` immediately after the version, followed by `CurrentRoutine`. The relevance-1 read assigns the saved vector. Both project and save post-read then call `GameReset`, which clears it to positive zero and refreshes a separate transient vector at `+0x230`. The ordinary `Reset` called by `OnPostCopy` also refreshes that transient vector and leaves `StartPosition` in place. Later registration and ambient script execution can seed `StartPosition` again. This trace establishes the values written by the individual stages. The first nonzero value after resuming a live session remains unmeasured.

All 2,253 mounted layer sets and 443 template sets store positive zero. The eight saves contain 7,753 zero and 3,228 finite nonzero values in 10,981 Navigation records. Among the 10,977 matched owners, 7,750 saved vectors match the authored field bit for bit and 3,137 match the mounted world position bit for bit. The two sample layer proposals to substitute either the owner's position or another finite position both refuse.

Use `navigation_owner_survey GAME --start-position SAVE_DIRECTORY` and `tools/check-navigation-start-position.py --game GAME --owners REPORT --out RESULT`. Evidence is under `build/tests/navigation-development/step4-navigation-start-position`.

### Last usable Navigation position and NPC recovery

The attached Navigation set can seed `LastUseableNavigationPosition` at `+0xa0` from its owner's world position. Valid map results in zone updates, advanced navigation, standard travel and script goto update the position, last area proxy and path flag together. The combined setter also updates visited-network history when the area resolves to the indicated class and has a nonnegative network index. `UpdateBackTrail` can seed an empty trail from the position after an `IsValid` check on the area's ID.

`RunNPCTeleportToNavArea` requires an active game session and an unresolved current area. It uses the last usable vector unless the wanted network index matches an entry in visited history. A matching entry supplies the candidate and clears the wanted index. Both branches require a resolved last area and exclude the player. For finite coordinates, the displacement gate passes above 10 cm horizontally or at 100 cm vertically and above. The function also checks the movement set, movement mode, fixed-floor state and internal motion flags. On success it applies a translation matrix to the owner and its rigid body if present, stops movement and calls `Reset(true, true, true)`.

Entering and leaving processing range and correcting a goto status can call this recovery path. The v40 save reader restores the position, area and flag before calling the save post-read hook. `GameReset` preserves that trio and resets the wanted index to `-1`. The reader sets a separate marker that skips the entry recovery attempt once. The conditions and mutation order come from the binary trace. An actual teleport under those conditions remains untested in a live session.

In the mounted corpus, the vector matches the world position bit for bit on 2,250 of 2,253 layer owners. Three differ, including a Testlevel actor whose stored vector is zero. All 443 template vectors match their stored owner coordinates. The eight saves contain 10,981 finite nonzero vectors with 10,766 resolved zones, 26 resolved paths and 189 absent last area proxies. Of 10,977 matched owners, 1,405 saved vectors differ from the authored vector. The 189 records with absent proxies all match their authored vector. The two donor replacements refuse. The separate entity placement path already synchronizes the recorded position with the moved owner's world position and clears the old area proxy.

Use `navigation_owner_survey GAME --last-usable-position SAVE_DIRECTORY` and `tools/check-navigation-last-usable-position.py --game GAME --owners REPORT --out RESULT`. Evidence is under `build/tests/navigation-development/step4-navigation-last-usable-position`.

### NavOffset pose and animation-direction pairing

The destination lookup asks the resolved entity for its own NavOffset set and enters the offset branch only when a pose is present. The attachment events register and deregister the attached set with the navigation map. The class's post-read hook delegates to the base hook.

In ordinary target selection the engine transforms each local position by the destination's world matrix. It tests the candidate against the resolved zone or path and selects by horizontal distance. It composes the selected pose's rotation with the owner's rotation and applies the fixed 3.14 radian Y rotation. The selected pose index addresses `AniDirection`. If the index is outside the direction list, the engine uses code 1 or swaps 3 and 4 from its first entry. This fallback leaves editing of partially paired project frames unreviewed.

The circular branch starts with pose zero, uses it to establish a radius and orientation, and requests direction index zero or code 1 when the array is empty. Both branches write the next animation direction on Navigation. Arrival can copy it to the current direction. The stock `UseLockPick` script passes that current value into the animation lookup.

The map tester checks the owner origin in circular mode. In ordinary mode it scans transformed poses until it gets a valid area. The result written by this tester is either 0 or 16. The compiled cache records the helper's test result separately from the cached Interaction area rows.

All 1,359 mounted sets pair the two arrays. Of these, 1,039 have one pair and 320 have two. All 140 circular sets have one pair. An Interaction set is present on 1,222 of the 1,254 layer owners and 102 of the 105 template owners. Three layer owners have an Interaction set both on themselves and on their immediate parent. Among 1,247 cached helper rows, 1,215 match cached Interaction rows by the full same-owner ID. The remaining 32 owners have neither a same-owner nor an immediate-parent Interaction. There are 129 differences between archived and compiled test results. All eight sampled layer and template replacements refuse, including the unmatched array sizes. The survey verifies the source inputs and cached records. Live target selection and animation playback remain untested.

Use `navigation_owner_survey GAME --offset-pairs` and `tools/check-navigation-offset-pairs.py --game GAME --owners REPORT --out RESULT`. Evidence is under `build/tests/navigation-development/step4-navoffset-pairs`.

Zone and path `CostFactor` changes require stable topology. The stock zone values are 1, 10 and 100. The stock path values are 1, 3, 3.5 and 10. Each changed layer and its effective XNAV must travel in one transaction. Check owner selection, factors, graph incidence, matrices, path points, both directions of every affected edge and unchanged bytes elsewhere. Reject missing, ambiguous or unsupported cache bindings. A fresh layer date supplies no cache compatibility guarantee.

### Path cost preview

Use `navigation_owner_survey GAME --path-cost-preview` to compare the path owner, resolved creator, selected world, topology property ID and both graph endpoints. Require exact endpoint zone IDs including ID metadata. Compare the cached and mounted centers after projection with the stored graph positions. Require one matching through-path edge per endpoint and check the existing weight against the sum of local segment lengths multiplied by the stock factor.

| Cache | Graph paths | Paths passing the preview checks | Stock alternatives evaluated | Reciprocal cost fields verified |
|---|---:|---:|---:|---:|
| Testlevel | 16 | 9 | 27 | 18 |
| World | 1,188 | 952 | 2,856 | 1,904 |

Projected mounted positions differ on 242 paths. Two World paths have a different endpoint zone property ID. One path meets both exclusion conditions. A separate World path in `Game_Start_NPC_01.lrent#11` is absent from the effective grid and graph. Use the effective archive and current layer together when assessing a path.

The preview computes every alternative from the local segment lengths with single-precision arithmetic. It applies one alternate factor per passing path to a copy of the XNAV in memory. The copy changes 7,344 bytes within the 1,922 cost fields. Rereading checks every graph weight and restoring those fields reproduces the complete original archive. Keep zone edges, padding, topology, dates and string indices exact.

Two runs agree byte for byte across both archives and 3,092 mounted documents. Removing the new preview section reproduces the earlier graph input report. The independent check and test output are in `build/tests/navigation-development/step4-path-cost/`. All 16 XNAV tests pass.

### Guarded path cost save

Use `xnav::plan_path_cost` for one mounted path. Supply its layer, entity index, stock factor and optional staging directory. The layer changes only the existing `CostFactor`. The XNAV changes only the matching forward and reverse path weights. A matching factor produces no save. The selected sector and world bind the cache to the opened layer. The plan verifies the complete mounted layer and creator snapshots, registry and effective cache before applying.

Use the two outputs as one document transaction and keep their backup together. An installed cache resolves to `data/compiled/navigation/compiled_navigation_<world>.xnav`. Both staged files share one output directory. The guarded path-cost operation owns XNAV writes. The ordinary document write and override-removal APIs reject independent cache changes. Restore both files from the reported backup. If a later edit supersedes one file, restore refuses before changing either file.

Both stock XNAV archives pass full validation. The opt-in test stages the path at index 74 of `Testlevel_MainRoom_Interacts.lrent` with factor 3 and restores both outputs. The mounted inputs match their original bytes after the test. Isolated installed tests lock each destination in turn and verify the original contents after both failures. They also cover stale cache, template, sector and restore checks. Run the stock test with `RISEN_PATH_COST_GAME` and `cargo test -p risen-formats --lib path_cost_pair_stock_archives_round_trip_and_testlevel_stages -- --ignored`. The 569 passing tests include that test. Evidence is in `build/tests/navigation-development/step4-path-cost-save/`.

### Zone cost preview

Use `navigation_owner_survey GAME --zone-cost-preview` to evaluate the existing stock factors 1, 10 and 100. Bind the ordinary AIZone/NavZone pair, resolved creator and selected world. Match the full zone property ID in the mounted layer, grid, zone topology and graph. For each transition, compare the mounted path's zone ID and projected center for that endpoint with the cache. Use the positions of that zone's own transition nodes to compute its weights.

| Cache | Graph zones | Zones without edges | Zones passing the preview | Stock alternatives | Reciprocal cost fields per alternative |
|---|---:|---:|---:|---:|---:|
| Testlevel | 20 | 10 | 2 | 4 | 4 |
| World | 1,089 | 407 | 508 | 1,016 | 3,174 |

Every distinct unordered node pair has two corresponding zone edges. The review checks the stored weight as the distance between graph positions multiplied by the mounted factor. The survey records 211 zones with different mounted projections and two with different mounted endpoint IDs. Two World arena signatures require their own profile. Exclusion reasons can overlap.

The preview applies each alternative to a fresh in-memory copy. It rereads every graph weight and restores the original archive bytes. Path edges, edge padding, topology and the rest of the archive are preserved. A persistent zone edit needs the existing guarded layer and XNAV transaction and a final check of the zone's transition inputs.

The two runs on 3,092 mounted documents match byte for byte. An independent calculation checks 5,664 original directed zone weights. The previous path-cost report matches after normalizing Windows line endings. All 19 targeted tests pass. See `build/tests/navigation-development/step4-zone-cost/verification.json`.

### Guarded zone cost save

Use `xnav::plan_zone_cost` with a mounted layer, an entity index and a stock factor. Supply a staging directory to write a copy of the layer and the selected world's XNAV. The existing AIZone and all other layer data remain byte-identical. For each transition, the planner reads its mounted path and checks the full zone ID and the position projected from both the mounted and cached centers. It requires one matching zone edge per direction for every pair of distinct nodes and rejects edges crossing the zone's incidence.

The path and zone planners use the same paired document transaction. A zone edit replaces only the zone edge weights. Path edges, padding, timestamps and other cache records retain their original bytes. The save reopens the virtual file system and checks the layer, transition sources, creator sources, world registry, active cache and output baselines. Both outputs share a backup. Use that backup to restore the pair.

The stock test stages Testlevel and World and verifies 2 and 12 directed weight fields. Both staged pairs restore exactly, and the mounted originals remain byte-identical. Isolated installed-copy tests verify rollback with each target held open. They also verify refusal for a missing reverse edge, a changed mounted center, a stale cache and a changed staged destination. See `build/tests/navigation-development/step4-zone-cost-save/verification.json`.

### NavPath target flag

`OnlyPlayerAsTarget` is a live NavPath boolean at offset `+0x51`. `FindAndBuildWayAdvanced` and `CanGoto` read it after they resolve the destination's path property set. `InitializeWayList` and `FindTheShortestWay` also read it when consuming a path from a transition proxy. The checks use a caller-supplied bypass. The standard `FindWay` branch can set that bypass when an indirect target resolves to the session player. The branch also accepts a separate target condition. Keep this behavior distinct from unrestricted traversal and from `UnlimitedHeight` at `+0x50`.

The native setter notifies the property system. The generic post-change callback can recalculate path heights and stamp the date. Both `OnRead` and `OnPostRead` default the flag to false for a path frame older than v43. Keep the historical v42 field list intact. The reviewed XNAV path topology and graph have no dedicated flag field, and the bounded compiler disassembly has no direct flag operand or accessor call. The route checks read the live set even when their transitions came from the graph.

Run `navigation_owner_survey GAME --path-target-flag` to inspect all 1,209 authored paths. It reverses 1,191 flag bytes in memory across 30 files after exact readback. The other 18 records use v42. Of the 18 true flags, 16 are in World layers and two are template records. Four layer paths resolve to `Nav_Path_Attack_Low.tple` and twelve to `Nav_Path_Attack_High.tple`. All 16 are present in the World grid, path topology and graph. All 16 Testlevel cache paths use v42.

The evidence establishes project encoding and consumer branches. See `build/tests/navigation-development/step4-path-target-flag/verification.json`.

### Live NavPath route comparison

The dev bridge calls both native `Entity::CanGoto` overloads with the same character and destination position. The point overload submits coordinates. The entity overload submits the session player and lets Script.dll derive the bypass. The probe checks that the destination resolves to the requested full NavPath ID and that the source area differs. It accesses the live flag through the native accessor and restores its original byte before the game thread resumes. This avoids the setter's height/date notification.

Use Henson in a new World session. On `Game_Start_Nav#170` (`Nav_Path_Attack_Low`) and `Wild_Outdoor_Nav#132` (`Nav_Path_Attack_High`), the point query returns true with the flag clear and false with it set. The player query returns true in both cases. Three paired runs on each path agree. Point-only controls on two more paths agree. The 32 native queries restore the original flag value of 1 after every probe.

Use this result as evidence for route queries on the reviewed attack paths. Movement and saved-game compatibility remain separate checks. The installed bridge verbs DLL was restored after the session. See `build/tests/navigation-development/step4-path-target-live/verification.json`.

### Guarded attack-path flag save

Use `property_sets::plan_layer_in_project` with a replacement donor for an existing `Nav_Path_Attack_Low` or `Nav_Path_Attack_High` owner. Use a single NavPath set and a resolved matching stock creator. The recipient and donor must carry the v43 field. Change only its boolean. Preserve the property headers, raw date, endpoint proxies and geometry. Use a separate profile to change topology.

The save guard verifies the path and both endpoints against the selected World navigation cache. It rechecks the creator chain, the layer and endpoint registrations, the retained owner and zone records, and the effective XNAV before writing. Only the layer is an output. The ordinary document backup restores it.

All four Low and twelve High stock replacements change one byte. The stock test saves and restores one copy of each source layer and checks the effective XNAV afterward. The isolated tests also exercise both directions of the flag change and refuse late changes to the creator, endpoint, sector and cache. Run the stock check with `RISEN_NAV_TARGET_GAME` and `cargo test -p risen-formats --lib nav_target_stock_attack_paths_stage_and_restore -- --ignored`. See `build/tests/navigation-development/step4-path-target-save/verification.json`.

### Label presence on FreePoint owners

Run `navigation_owner_survey GAME --label-presence` to compare Label presence with the
serialized creator chain. All 212 mounted layer Labels have FreePoint and resolve to a
creator with Label. Across layers and templates, 170 Label owners also carry MapInfo.
All 951 layer FreePoints without Label resolve to a creator without Label. Six of the 35
FreePoint templates carry Label. The decoded reference index finds incoming GUID references
on nine layer Label owners and all six Label templates.

The XNAV v6 helper records address the full IDs of all 212 layer Label owners as FreePoint:
11 in Testlevel and 201 in World. Both cache string tables omit the Label class. The Label
and FreePoint native boundary callbacks both supply an origin-centered box with a 50 cm
extent on each axis. Label inherits base listener and processing callbacks and has save
relevance zero. FreePoint retains its own registration and cached result.

Label is a template-referenced class. When `eCTemplateEntity::PatchEntity` transfers a
source with Label, it clones the set and passes it to `SetPropertySet`. The missing-type
branch appends the clone. The same patch removes destination sets whose types are absent
from the source. A layer-only presence change can therefore be reversed when template
patching runs. Keep the editor's refusal until a profile covers the affected creator,
all dependent instances and the conditions that invoke patching.

The survey checks four removal cases across the two stock signatures and both document
kinds, plus a layer addition on a FreePoint whose creator lacks Label. The planner refuses
all five. See `build/tests/navigation-development/step4-label-presence/verification.json`.

### Preview Label removal across a template family

Run `navigation_owner_survey GAME --label-removal-preview`. Follow incoming
layer creator and template reference edges from each direct Label template.
List the selected worlds and count GUID, name and unknown-namespace references
outside those edges. Compare cached FreePoint and Interaction rows by full
property ID.

| Template | Layer owners | Documents in the family | World and Testlevel |
|---|---:|---:|---|
| `Hlp_Guard` | 20 | 9 | 19 and 1 |
| `Hlp_Story` | 169 | 29 | 163 and 6 |
| `SP_Don` | 10 | 2 | 10 and 0 |
| `SP_Harbour` | 2 | 2 | 2 and 0 |
| `SP_Monastery` | 1 | 2 | 1 and 0 |
| `SP_Start` | 10 | 3 | 6 and 4 |

Across the six families, 218 owners in 39 unique documents keep their exact
local bounds when Label is removed. The in-memory proposals round-trip and
reverse exactly. Each layer Label frame is 33 bytes and each template frame
is 39 bytes. Both caches cover all 212 layer GUIDs as FreePoints. There are no
matching Interaction rows or indirect template aliases. Nine NPC `GuardPoint`
references target members of the `Hlp_Guard` family. The `Hlp_Story` owners keep
their MapInfo sets.

The smallest fixture is `SP_Monastery.tple#1` and
`World/_System/_Startpoints.lrent#4`. `Script_Game.dll` `ZS_Statistics`
also passes `SP_Monastery`, `SP_Don` and `SP_Harbour` to `Entity::Teleport`
by name. That overload resolves the target through `eCSceneAdmin::GetEntityByName`.
The entity overload gets the target's world matrix for the move. Preserve the
entity name and pose. Two reports match on all 3,092 exact documents.
See `build/tests/navigation-development/step4-label-removal-preview/verification.json`.

### Load SP_Monastery with and without Label

Use the ignored test `sp_monastery_pair_for_retail_load` with the game root
in `RISEN_LABEL_GAME` and a staging directory in `RISEN_LABEL_STAGE`. Check
the exact mounted template, layer and World XNAV and the single creator
link. The stage removes 33 layer bytes and 39 template bytes. Both outputs
reparse and reinsertion recovers the originals exactly. Use `RISEN_LABEL_INSTALL=1`
with a closed game to install the already staged pair under one document backup.

Use live verbs 0.9.18 and `tools/check-live-nav-label.py` to compare two
reads per load. `SP_Monastery` resolves to the same full ID by name and
by GUID in both loads. Its exact pose, compiled mode, stored FreePoint
result and native test result match. Both results are `0`. The native
area is `{0244007D-0E90-4E19-9977-A68B561925A2} / 0`, a zone. The loaded
Label tracks the pair. The test restored both files with one backup and
verified the original archives, saves and temporary settings. See
`build/tests/navigation-development/step4-label-monastery-load/verification.json`.

### Save the reviewed SP_Monastery removal

Use `property_sets::navigation::plan_sp_monastery_label_removal` with a
mounted game and an optional staging directory. The profile checks the
reviewed layer, direct template and XNAV bytes. It requires the unique
SP_Monastery owner in the selected World, the exact creator reference and
the compiled FreePoint entry. Both output hashes match the pair checked in
the retail game. Apply rereads the mounted reference and registry snapshots
and the current XNAV. The layer and template share one document backup.

Run the `nav_label_fixture` tests with `RISEN_LABEL_GAME` and
`RISEN_LABEL_STAGE`. Set `RISEN_LABEL_VERIFIED_PAIR` to the earlier retail
stage directory for an independent byte comparison. The isolated installation
checks stale cache, changed references and paired restore.

### Add Label back to the reviewed SP_Monastery pair

Use `property_sets::navigation::plan_sp_monastery_label_addition` when the
mounted layer and template both match the reviewed removal. The planner reads
each original Label frame from the stock PAK copy beneath its loose override.
It inserts both frames at index 0 and checks the resulting stock hashes. Apply
rechecks both donors, the active World, the creator and name references, and the
effective XNAV. Use the returned document backup to restore both inputs together.

The isolated tests compare the staged and installed outputs against the exact
stock bytes and restore both edited inputs. They check refusal with a missing
donor, changed donor after planning, and a partially edited pair. The tests also
compare the original removal with the previous retail fixture.
Evidence: `build/tests/navigation-development/step4-label-monastery-addition/`.

### Remove Label from the SP_Harbour template and both World instances

Use `property_sets::navigation::plan_sp_harbour_label_removal` from the exact
stock World layer and template. The two direct creator links are
`_StartPoints.lrent#1` (SP_Harbour) and `#19` (SP_Sound). The operation
removes their 33-byte Label frames and the template's 39-byte Label frame in
one document transaction. Both name bindings must remain unique. Apply
reopens the mounted project and references and checks the World XNAV baseline.

The retail test reads each owner twice in stock and edited World. The lookup
by name and by full ID, matrix bits, and zones agree. SP_Harbour reports 0 for
both stored and fresh FreePoint results. SP_Sound retains stored result 12
and gets 0 from the fresh test. Both owners lose Label in the edited load.
The two overrides restore from one backup. Both shutdowns match the 31 known
SharedBase frames and have saved dumps.

Run the ignored test `sp_harbour_pair_for_retail_load` with the stock game
and a staging directory. Point `RISEN_LABEL_VERIFIED_PAIR` to the earlier
retail stage to compare bytes. See
`build/tests/navigation-development/step4-label-harbour-load/` and
`build/tests/navigation-development/step4-label-harbour-writer/`.

### Add Label back to the reviewed SP_Harbour pair

Use `property_sets::navigation::plan_sp_harbour_label_addition` with the
verified edited layer and template mounted over their stock archive copies.
The planner takes the original frame for each of the two owners and the
template from those packed donors. It checks both reconstructed files against
the stock hashes. Apply reopens the world, reference graph, cache and donors.
The document backup contains both inputs to the addition.

The isolated test starts with the edited pair and its mounted donors. It
checks staged and installed stock output and paired restore. It also verifies
refusal with SP_Sound still carrying Label, with the template donor absent,
and with the layer donor changed after planning. Evidence is in
`build/tests/navigation-development/step4-label-harbour-addition/`.

### Edit Label presence for the SP_Don template and its World owners

Use `property_sets::navigation::plan_sp_don_label_removal` on the stock pair.
It removes ten 33-byte Label frames in `_StartPoints.lrent` and one 39-byte
frame in `SP_Don.tple`. The owner indices are 2, 5 and 11 through 18.
Use `plan_sp_don_label_addition` on the verified edited pair to put all
eleven frames back from the two packed donors. Both operations require
exactly ten creator links, unique names, the registered World and the same
XNAV FreePoint rows. One backup covers both documents per transaction.

Live verbs 0.9.20 read all ten names twice in stock and edited World.
All forty reads matched the expected full IDs, pose bits and corresponding
zones. Both FreePoint values were 0 for each owner. The two overrides were
restored together. Both shutdowns match the known 31-frame SharedBase stack.

The ignored test `sp_don_pair_for_retail_load` compares the library output
with the retail stage when `RISEN_LABEL_VERIFIED_PAIR` points to it.
The isolated test verifies both addition destinations, exact rollback and
refusal with an eleventh creator link before and after planning. See
`build/tests/navigation-development/step4-label-don-load/` and
`build/tests/navigation-development/step4-label-don-writer/`.

### Save the three reviewed start-point Label edits together

Use `plan_start_point_label_group_removal` on the exact stock World layer and
the SP_Monastery, SP_Harbour and SP_Don templates. The layer loses thirteen
33-byte frames. Each template loses one 39-byte frame and matches its own
reviewed removal. Use `plan_start_point_label_group_addition` on the exact
combined result to add all sixteen frames back from the original packed
documents. Both saves share one backup per operation for all four files.

Two quiet World loads compare two reads of every owner per load. All 52
reads agree by name, full ID, matrix, area and both FreePoint results.
The isolated test checks byte-identical stock reconstruction, staged and
installed restore, and refusal before any output when the last donor changes.
Evidence is in
`build/tests/navigation-development/step4-label-group-load/` and
`build/tests/navigation-development/step4-label-group-writer/`.

### Check the shared SP_Start template in World and Testlevel

The creator has six direct owners in World and four in Testlevel. The
fixture stages three documents in one transaction. It removes 198 bytes
from the World layer, 132 from the Testlevel layer and 39 from the template.
All eleven local callback bounds match and reinserting the frames restores
the exact original bytes. The fixture checks both World registrations, both
XNAV files and the exact creator links before writing.

`Script_Game.dll+0x175f87` calls `Entity::GetEntitiesByName` for
SP_EnterHarbour or SP_EnterBeach. It takes the first result as the initial
candidate and replaces it only for a strictly smaller distance. The script
wrapper preserves the scene list order. `gCSession::GotoStartPosition`
reads the configured `/Game/PlayerStart` name before its scene lookup.

In World, SP_EnterBeach returns layer indices 20, 21, 22 and 24 in that
order before and after the edit. The single lookup returns index 20.
Testlevel returns an empty list. SP_EnterHarbour resolves to World index
23 and returns no Testlevel result. SP_Start resolves to World index 3
and Testlevel index 1 in their respective sessions.

Live verbs 0.9.21 check the two stock and two edited loads. Forty owner
reads and 24 name-list reads match. The three overrides restore together.
Use the ignored runtime fixture `sp_start_three_files_for_retail_load`
and set `RISEN_LABEL_GAME` and `RISEN_LABEL_STAGE`. Use
`tools/check-live-nav-label.py --start-points` for the native code checks.
See `build/tests/navigation-development/step4-label-sp-start-load/`.

Use `property_sets::navigation::plan_sp_start_label_removal` to save the
verified World layer, Testlevel layer and shared template under one document
backup. The planner checks all ten creator links, the reviewed owners sharing
each name, both world registrations and both XNAV caches. Each layer keeps
its original entity order. Both caches keep their original bytes.

Use `plan_sp_start_label_addition` with the three exact edited documents and
their original packed copies mounted beneath them. The planner verifies that
removing Label from those copies reproduces the effective edit. Apply reopens
the mounted documents, registries, caches and all three donors. Restore the
three inputs together from the returned backup.

Run the `sp_start_` tests in `nav_label_fixture` with `RISEN_LABEL_GAME`,
`RISEN_LABEL_STAGE` and `RISEN_LABEL_VERIFIED_PAIR` set to the retail stage for
the byte comparison. The isolated test covers staged and installed restoration,
partial edits, extra names and late cache and donor changes.
See `build/tests/navigation-development/step4-label-sp-start-writer/`.

### Check the NPC references to Hlp_Guard

`PSNpc::GetGuardPoint` checks property-set type 30 and resolves the NPC's
entity proxy at offset `+0x118`. The ordinary Engine proxy returns its
stored entity pointer. The getter reads the NPC's proxy and has no Label
query. `AssessPlayerAtGate` exits when the returned entity equals None.
It uses the same guard point for the player's and the guard's distances.
`IsGateGuard` skips guard status 3 and then compares the resolved entity
with None. The three direct script calls are at `0xb9232`, `0xb9265`
and `0xb96f0` in the pinned Rev.2045 Script_Game binary.

The relevance-1 NPC save writer and reader move directly from the proxy
at `+0x108` to guard status at `+0x128`. The GuardPoint proxy lives on the
base NPC. Its target identity and position must survive the Label edit.

Run `navigation_owner_survey GAME --label-removal-preview` and use
`tools/check-navigation-guard-points.py` to check the detailed bindings.
The report follows the nine serialized GuardPoint sources to their full
target IDs and records the common selected world and target matrix bits.
All nine links stay in World and point to distinct owners. Five target
owners have the exact name `Hlp_Guard`. Use the full ID to distinguish them.
The family has 20 layer instances across eight layers and one template.
All 21 removal probes keep exact local bounds and reverse byte for byte.
World and Testlevel contain 19 and one matching FreePoint rows.
Use those bindings alongside the existing FreePoint and exact reversal
checks when preparing the retail fixture.
See `build/tests/navigation-development/step4-label-guardpoints/`.

### Load Hlp_Guard with and without Label

Run the ignored test `hlp_guard_for_retail_load` in `nav_guard_label_fixture`.
Set `RISEN_LABEL_GAME`, `RISEN_LABEL_STAGE` and `RISEN_LABEL_AUDIT` to the
stock game, stage directory and mounted owner report. The fixture checks
20 direct creator links, all nine authored GuardPoint proxies and both
XNAV caches. It records exact source and output hashes for eight layers
and the template. The removed frames occupy 699 bytes. Set
`RISEN_LABEL_INSTALL=1` with the game closed to install only the already
staged variant under one document backup.

Use live verbs 0.9.22 and `tools/check-live-nav-label.py --guard-points`
to read each FreePoint and NPC proxy twice per load. Four quiet retail loads
cover stock and edited World and Testlevel. All 80 FreePoint reads keep
their exact owner IDs, names, pose bits, cached results and native area
results. The fresh FreePoint code is 0 for all 20 points. All 36 NPC reads
keep the nine stored and resolved GuardPoint IDs, including the five
same-name targets. The bridge sees Label only in the stock loads.

The installer restored all nine files from one backup. The test runner
restored the user configuration, developer Test settings and previous
bridge DLL. All four shutdowns match the known 31-frame SharedBase stack.
Evidence: `build/tests/navigation-development/step4-label-guard-stage/`
and `build/tests/navigation-development/step4-label-guard-load-20261126-135231/`.

### Save and restore the reviewed Hlp_Guard edit

Use `property_sets::navigation::plan_hlp_guard_label_removal` with the stock
template and eight layers. Use `plan_hlp_guard_label_addition` with the exact
nine-file removal and the original packed documents mounted underneath it.
Both directions check the selected worlds, both XNAV caches, all creator
links and the nine authored NPC GuardPoint sources. Use the full target IDs
for the five points named Hlp_Guard.

Pass a staging directory or omit it to prepare installed overrides. Apply
reopens the mounted registry, layer and template references, both caches
and, for addition, all nine packed donors. Restore the returned backup to
recover all nine previous files together.

Run the `hlp_guard_` tests in `nav_label_fixture` with `RISEN_LABEL_GAME`
and a staging directory in `RISEN_LABEL_STAGE`. Set `RISEN_LABEL_GUARD_STAGE`
to the previous retail fixture stage for the exact file comparison.
See `build/tests/navigation-development/step4-label-guard-writer/`.

### Check Hlp_Story quest markers before removing Label

Run `navigation_owner_survey GAME --story-markers`. The preview covers
the Hlp_Story template and all 169 direct instances on 28 layers. World
has 163 instances and Testlevel has six. All 170 owners keep their exact
local bounds, FreePoint peer and MapInfo bytes. The 29 documents reparse
and reverse exactly. Both navigation caches retain all 169 FreePoint IDs.
Every MapInfo uses `map_overlay_target_default`, an empty tooltip and
disabled rotation.

The mounted quest archive contains 370 quests and 386 actor records.
Eighteen quests have 26 target-role records that name 21 Hlp_Story points.
The destination fields of 35 quests name 32 points. All these names occur
in the selected World layers. The archive reads and re-encodes exactly.
The map inserts quest actors by name and selects the overlay by role. The
marker resolver reads the first loaded match in the scene name map. The
map and quest log read the match's MapInfo and calculate the marker position
from its world X/Z and the map bounds.

The selected layers give unique names for 164 instances. Five records in
`Dungeon_Gyrger_Graveyard_Dyn.lrent` share `Hlp_Story_RupertParty_04a`.
The compiled quest actor and destination lists contain no reference to that
name. Preserve all five full IDs and check the live name order and marker
resolution before enabling a save profile.

Run `tools/check-navigation-story-markers.py` against the survey JSON.
It checks both module hashes and 18 native byte ranges. Both stock surveys
read 3,092 project documents and produce identical reports. See
`build/tests/navigation-development/step4-label-story-markers/`.

### Load the reviewed Hlp_Story removal

Run the ignored `hlp_story_for_retail_load` test in `nav_guard_label_fixture`.
Set `RISEN_LABEL_GAME`, `RISEN_LABEL_STAGE` and `RISEN_LABEL_AUDIT` to the
game, staging directory and `--story-markers` report. The fixture checks
all 169 direct creators, both caches and the mounted quest archive. It
stages the template and 28 layers. Set `RISEN_LABEL_INSTALL=1` with the
game closed to install the exact staged bytes with one document backup.

Compare stock and edited World and Testlevel with bridge 0.9.24. All 676
point reads keep the full IDs, names, pose bits, navigation results and
MapInfo values. The 104 marker reads use `InsertQuest`, `GetMarkerEntity`
and `CalcMarkerData` on a temporary `gCMap_PS`. They match the 26 authored
target links in 18 quests and the independently projected coordinates.
The two variants return the same ordered five IDs for
`Hlp_Story_RupertParty_04a`, with `{485E7266-429F-4B0E-A7D3-540D1568BB0C}` first.
The bridge reports Label only in the stock loads.

The first stock attempt reproduced heap corruption in the probe's deleting
destructor. The native factory used `bCMemoryAdmin::NewObject` and the
deleting destructor reached the runtime heap free. Use the verified native
constructor and destructor with local storage. The four repeated loads passed
the readback. All four exits reproduced the known 31-frame SharedBase exit
fault and produced dumps. Keep the first attempt as separate evidence.

Restore all 29 documents together. Verify the original loose
`Game_Start_Dyn.lrent` byte for byte and confirm the other temporary overrides
are absent. Verify the archives, saves, original bridge and test settings.
Evidence: `build/tests/navigation-development/step4-label-story-load-20261126-145450/`.
The first attempt is in `step4-label-story-load-20261126-145116/`.

### Save and restore the reviewed Hlp_Story edit

Use `property_sets::navigation::plan_hlp_story_label_removal` to remove
Label from the template and its 169 instances. Use
`plan_hlp_story_label_addition` to put Label back into the exact 29-file
removal. Pass a staging directory or omit it to prepare installed writes.
Both operations save and restore the documents together.

The reviewed `Game_Start_Dyn.lrent` includes a prior loose edit. Match
its three Hlp_Story owners with the packed layer by full property ID.
Transfer the Label frames into the retained string table and compare the
result with the exact pre-edit bytes. Use the packed document as the full
donor on the other 28 targets.

Verify the selected-world names, full creator links and compiled FreePoint
IDs when preparing the transaction. Reopen the project registry, layer
and template sources, both XNAV caches and the mounted quest archive at
apply time. Recheck all required packed donors before restoring Label.

Set `RISEN_LABEL_STORY_STAGE` to the original retail fixture and run the
ignored `hlp_story` tests in `nav_label_fixture`. These compare the mounted
staging outputs and exercise both directions and rollback on an isolated
copy. See `build/tests/navigation-development/step4-label-story-writer/`.

### NavHelper links on doors

`gCNavHelper_PS` stores two version-1 entity proxies at native offsets `+0x20` and
`+0x30`. The v38 reader retains both fields from the property list. Older versions
migrate the deprecated property IDs into those same slots. The class returns false
for `IsReferencedByTemplate`. The mounted creator comparison still records the
authored inheritance chain and both property values.

`gCNavigationAdmin::CompileNavigationScene` iterates the Door list after the static
compiler succeeds. New Game and Load Game reach this pass even when the static compiler
loads XNAV. The pass looks up NavHelper type 12 on the door and resolves the proxy
at `+0x20`. It submits the target's world position to `gCNavigationMap::GetZone`.
The pass checks the returned area ID and path flag. It can query the parent position
when the parent has NavOffset and lacks Interaction, and can query geometry bounds.
A resolved path can update the separate
`gCDoor_PS::NavPathEntityProxy` and the path's reciprocal door proxy and segment
parameters. The `+0x30` writes in that loop address the Door set. The role of a
populated second NavHelper proxy remains unverified.

Run `navigation_owner_survey GAME --nav-helper-links` to inspect 159 layer owners and
19 templates. All 178 owners have Door and Mover. In layers, 109 first links resolve
locally, two resolve to another layer in World, one is missing and 47 are empty.
The missing link belongs to `BD_Don_Events.lrent#104`. One template points directly
to a World marker and 18 have empty first links. All 112 resolved links point to
Billboard-only markers with matching full IDs, including the property ID metadata.
The 159 layer creators resolve. The first proxy differs from its creator in 113
instances. All 178 second proxies are empty.

The report matches compiled Interaction rows against each door's full ID. Testlevel
has eight rows (three paths and five zones). World has 41 rows (nine paths, 26 zones
and six empty areas). The Testlevel_Plane door has no matching world archive. The
two archive string tables omit the NavHelper class. The rows identify the Interaction
peer and its cached area. The native pass uses the first marker to derive the Door
and NavPath binding separately.

Keep the current planner refusal for clearing the first link, populating the second,
and changing presence. A first-link edit profile requires evidence for the marker's
position and the resulting door/path pairing in the selected world. The five refusal
probes check both link fields, layer addition and layer and template removal. See
`build/tests/navigation-development/step4-nav-helper-links/verification.json`.

### Live World door and path bindings

Use `risen live nav-door <door-guid>` after loading a new World session. The probe
reads the Door and NavHelper on the game thread. It queries the marker position
with the compiler's two boolean arguments and radius. It reads the Door's path
proxy and resolves the NavPath's reciprocal door. The reply retains all property
ID metadata. On Rev.2045, the bridge uses enumeration flag 2 to include loaded
entities from disabled sectors. The ordinary enabled-sector walk finds only six
of the 139 reviewed doors in this session.

| First marker | Doors | Marker query returns the stored path | Door has a resolved NavPath | NavPath resolves back to this door |
|---|---:|---:|---:|---:|
| Same layer | 109 | 107 | 109 | 106 |
| Cross-layer | 2 | 2 | 2 | 2 |
| Empty | 27 | — | 23 | 22 |
| Missing target | 1 | — | 0 | 0 |

All live proxies match the mounted IDs. All 111 resolved marker positions match
the mounted positions to single-precision bits. The cross-layer samples are
`Druid_Outdoor_Events.lrent#1` pointing into Dungeon_Titan and
`BD_Don_Events.lrent#28` pointing into BD_Don_Nav. Both produce matching reciprocal
bindings. The missing target at `BD_Don_Events.lrent#104` retains its authored ID,
and the door path is empty. All nine cached Interaction path IDs for sampled doors
with that row kind match the live Door path IDs.

The 134 doors with paths resolve to 130 distinct NavPath sets. Three paths have
two, two and three doors respectively. A path retains one reciprocal door, so four
doors on those paths see a different door on readback. The direct marker query
returns no area for two BD_Waterfall doors that already have a reciprocal path.
An edit profile must verify the full set of owners sharing the path and the
resulting reciprocal binding after the native door pass.

Two complete passes agree byte for byte. The temporary bridge was restored after
the test. See `build/tests/navigation-development/step4-nav-door-live/`.

### Alternate stock door markers

Run `risen find --json Nav_Path_Door_Helper` and query each stock World result with
`risen live nav-door marker <marker-guid>`. The 111 mounted objects have the exact
stock name and carry only Billboard. Their positions agree with the native
positions to single-precision bits. The independent native query reproduces all
results for the 109 distinct markers already referenced by layer doors. Across
all 111 markers, 109 resolve to distinct paths and two return no area.
The two mounted reports and the two live reports each match byte for byte.

Compare the returned areas to the paths of all 139 reviewed NavHelper doors.
Every apparent alternate belongs to a door whose first proxy is empty.

| Door | Marker result |
|---|---|
| `BD_VulcanLeft_Events.lrent#100` | The marker of door `#11` reaches the path shared by both doors. |
| `BD_Waterfall_Events.lrent#50` | The marker reaches the path shared by three doors. |
| `BD_VulcanRight_Events.lrent#32` | Marker `#123` from the door's own creator template reaches the same reciprocal path. |

The other previously unreferenced marker, `Dungeon_Titan_Events.lrent#111`, reaches a path
outside the 139 reviewed bindings. The stock set supplies no replacement for
an existing marker that already reaches its door's path. The secret door's
empty-to-template link is an independent candidate. A future profile needs to
compare the fallback-derived and marker-derived path segment and interpolation
value, and check all Door owners of the path. See
`build/tests/navigation-development/step4-nav-helper-alternates/verification.json`.

### Secret door segment comparison

Run `risen live nav-door compare <door-guid> <marker-guid>` in World. Match
the marker's native area to the door's current full path ID and resolve the
reciprocal door. Scan loaded Door sets, including doors without NavHelper.
Count distinct owner IDs. Treat any proxy with the same path GUID or resolved
path entity as a claimant and report exact property ID agreement.

The probe copies the segment index and both single-precision fields from
`gCNavPath_PS` at offsets `+0x110`, `+0x114` and `+0x118`. It calls
`Test3DPointOnPath` with temporary outputs. `SetDoorEntity` copies the returned
factor into both float fields after a successful projection. The probe verifies
that the active editor check returns false in retail and verifies the import
thunk in Risen.exe. The projected fields are compared by their exact bits.
`HasOpenWay` reads the segment and both floats when it compares route endpoints
with the position of the door on the path.

The two passes scanned 152 Door sets. The secret door in
`BD_VulcanRight_Events.lrent#32` is the sole claimant of its reciprocal path.
Its creator marker keeps segment 0 and changes each float from
`0.4981900155544281` to `0.8130147457122803`. This moves the boundary used by
`HasOpenWay`. Keep the planner's NavHelper edit refusal for this candidate.
The original-marker control reproduces all three fields exactly. The shared-path
control finds two claimants, and the off-path control refuses before projection.
The before-and-after door observations match. See
`build/tests/navigation-development/step4-nav-door-segment/verification.json`.

## CollisionCircle obstacle registration

`SetEnabledAsObstacle` at Game.dll `0x4ae810` dispatches the property enter and
exit notifications around the write at `+0x20`. The exit callback at
`0x9266d0` updates the circle date and registers or deregisters the
property-set pointer. It also calls `gCDummyCollectorAdmin::RemoveEntity`
for the owner. Listener event 3 requires attached geometry, the matching
set and a true flag. Event 4 deregisters the matching attached set and
clears its compiled object when present. Registration deduplicates pointers.
Deregistration shifts subsequent entries in the registration list.
`GetBoundary` uses the visual state and the circle geometry arrays.

The full compile path creates circle objects from the registered sets.
The ordinary session can load a readable XNAV without the optional
freshness check. `ReadLists` reconstructs circle objects from cached geometry
and owner IDs and restores area and cluster links through the cached indices.
The circle date is outside the four-class maximum used by the optional
check. The header also has a registration count check. Two owner changes
that cancel out in the count therefore require an identity check.

The mounted layers contain 8,068 enabled and 7,028 disabled circles. All
241 template flags are enabled. Testlevel has 76 full-ID cache matches.
World has 7,888 matching enabled owners, 46 enabled owners outside the cache,
and 7,028 disabled owners outside the cache. World row 3243 still has one
area ID and one zone link. Its barrel owner exists in a hidden archive
copy of the layer, as established in the geometry survey. Three replacements
refuse, covering both directions on layers and disabling a template.

Run `navigation_owner_survey GAME --circle-obstacles` twice and save the output
as `owners-1.json` and `owners-2.json`. Run
`python -I tools/check-navigation-circle-obstacles.py --game GAME --evidence FOLDER`.
Use `build/tests/navigation-development/step4-circle-obstacles` for the reports.

## CollisionCircle count and geometry

On post-read, the game derives `CircleCount` from `Offset.len()` and uses
200 for a zero `DefaultRadius`. The `Offset` notification resynchronizes
the count. The `CircleCount` notification uses the old offset length to
apply its transitions. Going from zero to one creates an origin offset
and a default radius. Going from zero to two creates offsets at
`(+2 × DefaultRadius, 0, 0)` and `(-2 × DefaultRadius, 0, 0)` in that
order. Going from one to two appends an offset at
`(2 × (Radius[0] + DefaultRadius), 0, 0)` and a default radius. Going from
two to one removes the second pair. For a different requested count
outside one or two, the notification clears both arrays. A direct
`Radius` assignment copies that array.

In `CreatePSObject`, the game saves the owner's world Y separately.
It transforms each ordered offset by the full owner matrix.
The SharedBase transform divides by the fourth coordinate when the
matrix takes the projective branch. The native uniform scale measures
the first basis row and snaps a squared length close to one to exactly
one. The game multiplies every explicit radius by that scale. The cache
reader reconstructs the stored radii with a scale of one.

All 15,337 mounted sets have matching count, offset and radius lengths.
There are 8,382 one-circle sets and 6,955 two-circle sets. The survey
uses the projective branch for 1,319 owner matrices. All 11,733 compared
radii match bit for bit. World has eleven unequal offset components and
one unequal owner height. Their largest differences are 0.00390625 cm
and 0.00048828125 cm respectively. All compared Testlevel components
match exactly.

Two Testlevel anvils have a single authored circle and a cached pair.
They are `_Dyn/Testlevel_MainRoom_Interacts.lrent#21` (cached row 0) and
`_Testkram/Testlevel_Sebastien_01.lrent#2` (cached row 56). The cached
pairs contain distinct world positions and the same two radius values
of about 66 cm. Both link to one area. Keep both recorded shapes in a
comparison until the cache provenance is established.

All 28 replacement probes refuse. They include individual field changes,
inconsistent counts and paired resizes in both directions for layers and
templates. The two surveys cover 3,092 exact documents and both caches.

Run `navigation_owner_survey GAME --circle-shapes` twice and save both reports
as `owners-1.json` and `owners-2.json`. Run
`python -I tools/check-navigation-circle-shapes.py --game GAME --evidence FOLDER`.
Use `build/tests/navigation-development/step4-circle-shapes` for the reports.

## CollisionCircle type and area associations

The class registers `Obstacle = 0` and `Climbable = 1` in Game.dll.
`SetType` stores the authored code at property-set offset `+0x68`.
`SetZoneEntityProxies` copies the array at `+0x70`.
`CreatePSObject` copies the code and proxy IDs into the circle object.
`WriteLists` writes the code and the ordered area IDs. `ReadLists`
restores both fields from the cache.

`RunZoneDetectionForAllCCs` computes areas from the owners' transformed
offsets and 0.93 times the runtime radii. It uses the single-circle or
paired-circle area query. It replaces both the authored-format proxy array
in memory and the object's area ID array. With zero offsets, it clears
both arrays. The zone compiler builds cluster links by testing enabled
circles for intersections and adds both directions under the zone ID.
The reviewed zone point and segment tests use enabled and actor-circle
flags, and branch on the geometry. Those checks give no evidence for a
special `Climbable` behavior. The registered type remains a separate
field from the physical collider's climbability flag.

All 15,337 authored sets have `Type = 0` and an empty proxy array. All
7,965 cached circles also store code 0. Of these, 7,964 match their full
mounted owner IDs. Testlevel stores 73 zone associations. World stores
4,503 zone associations and 55 path associations. All resolve by full ID
against the selected worlds. Every cached zone association has a reciprocal
circle index in the zone topology. Both endpoints of all 6,606 cluster
links also match the full area ID. The four probe combinations and the
type-only case refuse on layers and templates.

Run `navigation_owner_survey GAME --circle-areas` twice and save the reports
as `owners-1.json` and `owners-2.json`. Run
`python -I tools/check-navigation-circle-areas.py --game GAME --evidence FOLDER`.
Use `build/tests/navigation-development/step4-circle-area-types` for the reports.

## DynamicCollisionCircle radius and actor state

The reflected `Radius` is the float at `+0x20`. `GetCurrentRadius`
returns it when the dynamic-circle gate at `+0xc8` equals 1. It returns
0.01 cm otherwise. Both actor-pair branches use that rule. The zone and
path point tests read and add the actor radii after their flag checks.
The separate enabled flag at `+0xe0` destroys the zone object when cleared.
The boundary callback clears its box.

Navigation resolves the type-6 set and the actor's CharacterMovement
set and binds their pointers. It registers the property set with the
current zone or path. In the wanted-pose update, CharacterMovement modes
2, 3, 4, 5, 8, 11, 12 and 13 go to the object-destruction branch. With
an eligible mode and a resolved zone, the creation function requires
the dynamic-circle gate and an authored radius above 30 cm. It also
checks the Navigation pointer and the prior zone. It attaches a
separate NPC circle with radius `min(Radius + 40, 80) * 1.1` in single
precision. The same-zone branch returns before applying a new radius.
The project post-read and processing-entry callbacks initialize pose
state from the owner.

The type-6 set inherits save relevance zero. The entity writer skips
its own record and the reader's relevance branches leave it outside
the per-set restore path. The class inherits the template-reference
predicate that permits the clone branch in the template patch. Among
2,181 layer circles, 2,140 resolve to creators with identical radius bits
and 41 lack a mounted creator. Of 2,548 total sets, 2,545 have both actor
peers and three lack both. The 45 sets with 10 cm fail the radius gate.
The 2,503 sets with 60, 120 or 150 cm calculate 88 cm at creation.

The eight copied saves contain 34,737 indexed entity records and 179,696
set records. There are 10,981 Navigation records, including all 10,977
matches to mounted dynamic-circle owners. No indexed set has type 6.
Six planner probes cover 0, 30 and 35 cm on layer and template donors.
An independent binary read confirms the save counts and the StartPosition
counts after the common reader change. Six previous reports match exactly.
The copied AutoSave and QuickSave hold different StartPosition values.

Run `navigation_owner_survey GAME --dynamic-circle SAVE_DIRECTORY` twice and
save the reports as `owners-1.json` and `owners-2.json`. Run
`python -I tools/check-navigation-dynamic-circle.py --game GAME --evidence FOLDER`.
Use `build/tests/navigation-development/step4-dynamic-circle-radius` for the reports.

## FreePoint results and Interaction area bindings

The FreePoint listener registers the attached property set on event 3
and deregisters it on event 4. Registration tracks property-set pointers.
`TestFreePoint` uses the owner position. It can return 12 for a missing
area, 13 for an intersecting negative zone, and 14 or 15 for a collision
circle, depending on the circle owner's Interaction. Use the raw result
code. The debug collector can retest and update the stored code or show
the existing value when the tester is unavailable.

The Interaction compiler at `0x902bf2` tests a same-owner FreePoint,
writes `NavTestResult` between property notifications, and stores a
resolved area and path flag on success. Other results take the
out-of-area ID branch in that pass. Cache loading applies the stored
Interaction binding and the FreePoint result in independent lists.
`TestPointAgainstFreepoints` checks the registered owner's Interaction
area and horizontal distance. The reviewed final-target branch uses the
target's live matrix and the zone's circle gateways.

Both caches contain all 1,162 selected FreePoints. The remaining
mounted layer point is in Testlevel_Plane, which has no effective cache.
Among the cached points, 950 have a same-owner Interaction and 212 lack
it. The 950 matches account for 1,828 stored rows. Four points bind
to paths. Of 43 differing result codes, all 33 cached code-14 results
and all three cached code-15 results retain a zone binding. The mounted
reference index finds 1,080 routine references and nine NPC GuardPoint
references. All ten sampled changes of value or presence refuse.

Run `navigation_owner_survey GAME --free-point-results` twice and save
`owners-1.json` and `owners-2.json`. Extract Testlevel and World as
`Testlevel.xnav` and `World.xnav`. Run
`python -I tools/check-navigation-free-point-results.py --game GAME --evidence FOLDER`.
Evidence: `build/tests/navigation-development/step4-free-point-results`.

## NegZone geometry and derived area associations

The listener registers NegZone on event 3. On removal, it deregisters
the set and destroys its runtime polygon. A property exit notification
can stamp the modification date. `OnStakesChanged` computes the local
center from the ordered vertex mean, takes the maximum 3D distance
from that center and updates the winding when the angle calculation
succeeds. The native vector division multiplies by one reciprocal.

`CreatePSObject` transforms each vertex and the stored center with the
owner world matrix. It copies the stored radius, winding, zone ID and
result. The compiler checks legality, assigns result 11 for an illegal
polygon and otherwise tests area containment. The outsider test starts
at the owner position with the stored radius and transforms the
vertices for its polygon checks. The compiler reports code 10 for the
outsider branch, writes the tested zone ID, and clears that ID for an
illegal polygon. At runtime a NavZone tests positions against its
linked negative-zone objects.

The 115 mounted layer polygons reproduce all 1,944 cached vertex
components, 345 center components and 115 stored radii bit for bit.
Winding and result codes agree. The local vertex-mean replay matches
all 115 stored layer centers, and the maximum-distance replay matches
99 stored radii bit for bit. The single template has one vertex. It
matches the replayed center and radius.

All 115 cached area IDs have an exact reciprocal topology link in World.
For the same owners, 103 authored proxies name different GUIDs and 12
proxies are absent. Testlevel contains no negative-zone cache entries.
The 12 layer and template field replacements refuse. This review
verifies stock geometry and area bindings. A write profile would also
need the compiler's polygon containment and legality checks.

Run `navigation_owner_survey GAME --negative-zones` twice and save
`owners-1.json` and `owners-2.json` next to the extracted Testlevel and
World XNAV archives. Run
`python -I tools/check-navigation-negative-zones.py --game GAME --evidence FOLDER`.
Evidence: `build/tests/navigation-development/step4-negative-zones`.

## PrefPath geometry and derived area associations

The PrefPath listener registers the attached set on event 3. Event 4
deregisters it and destroys the runtime object. The property exit
notification can stamp the modification date. `CreatePSObject` transforms
the ordered points and stored center with the owner world matrix. It
copies the ordered point radii and scalar radius without applying that
matrix to the radii. It also copies the stored area ID and test result.

The compiler and `TestPrefPath` return code 7 for fewer than two points.
Otherwise, they query an area from the owner position. An invalid area
gives code 5, and the collision-circle blocker check can give code 6.
The compiler copies the selected area ID into the property-set proxy and
runtime object and clears both IDs for code 7. The XNAV reader pairs the
stored owner and result with the geometry by record index.

`RunPreferredPath` scans the preferred-path objects linked from the
current NavZone. It keeps the smallest nonnegative score from the
reviewed candidate loop and calls `FillNextForPreferredPath` to enter
the selected path. It clears the selected pointer when that call fails.
The candidate test starts with the stored scalar radius and center.
The narrower segment tests use ordered point radii. Geometry edits
therefore affect both cache inputs and the runtime route.

All 81 mounted sets have paired arrays. The single template has one
point and one radius. World has 80 layer paths with 364 point/radius
pairs. All 1,092 projected coordinate components, 364 point radii,
240 projected center components and 80 scalar radii match the cache
exactly. All test results are zero in both sources. Each compiled path
has a reciprocal zone link by full ID. The layers hold 64 different
area GUIDs and 16 absent proxies. Testlevel has no cached PrefPath rows.
The planner refuses all 16 field and resize probes in layers and templates.

Run `navigation_owner_survey GAME --preferred-paths` twice and save the
results as `owners-1.json` and `owners-2.json`. Place both extracted XNAV
archives beside them, then run
`python -I tools/check-navigation-preferred-paths.py --game GAME --evidence FOLDER`.
The reports are in `build/tests/navigation-development/step4-preferred-paths`.

## NavPath point and radius geometry

`CountNavPathDeadEnds` starts with the first and last points in stored
order. At each end it transforms the endpoint and its adjacent point
with the owner matrix. It normalizes their difference, crosses it with
the up axis and normalizes again. It samples the center and both
lateral positions at the authored endpoint radius. The direction uses
world coordinates, while the radius is read directly from the layer.
The dead-end test requires a valid center area and the same area ID
at both margins.

`TestNavPath` and the compiler classify builds with fewer than two points
as code 4. The compiler writes both tested area proxies and the result.
When both ends pass, the blocker test can return code 3. The separate
`RunIntersectionDetection` path builds a world-space segment and checks
intersection with its zone. The compiled topology stores intersection
vectors and the final graph carries the transition position and zone ID.

The survey checks whether the zone from each graph node occurs in the
indexed cell of each replayed sample. Cell membership describes the
cache's candidates. The engine can also run geometry and height tests,
ray queries or a full-list fallback.

All 1,209 sets have paired point and radius arrays across four
document/version combinations. The compiled graph covers 1,204 layer
paths. All 7,224 sample positions match the SharedBase export replay
bit for bit. The bound zone appears in every sampled cell, with
reciprocal incidence at all 2,408 graph nodes. Two authored endpoint
bindings differ. Side B of Pirate Coast's `Nav_Path_High` points to a
different zone and side A of Gyrger Island's `Nav_Path_Low` is absent.
The loose start-layer `Nav_Path_Low` is outside both the compiled grid
and graph. All 32 geometry, resize, proxy and center probes refuse.

Run `navigation_owner_survey GAME --nav-path-geometry` twice and save
`owners-1.json` and `owners-2.json` beside the two extracted XNAV archives.
Run `python -I tools/check-navigation-nav-path-geometry.py --game GAME --evidence FOLDER`.
The verifier uses the isolated SharedBase math exports and reads
the compiled grid and graph separately from the Rust survey.
The reports are in `build/tests/navigation-development/step4-nav-path-geometry`.

## NavZone containment and height tolerances

`CalcZoneHeights` transforms the stored vertices through the owner matrix.
For three or more vertices, it accumulates the world Y values in stored
order and retains their mean and the differences to the extrema.
`OnStakesChanged` refreshes these values after updating the local center,
radius and winding. The top and bottom getters reconstruct the extrema
from the stored differences and apply their respective tolerances.

`CalcAbsHeightDiffFlagAndPrioFlag` tests above the upper edge before
testing below the lower edge. Both bounds are inclusive for a regular
band. The function returns a signed distance and the in-band flag.
Its separate priority flag comes from `LinkInnerArea` in the band,
`LinkInnerTopArea` above it or `LinkInnerBottomArea` below it.

`Test3DPointInZone` projects the query through the inverse owner
matrix and tests the local X/Z contour by summing signed angles.
An exact vertex hit or an angle within 0.001 radians of pi uses
the caller's boundary flag. Other cases use the absolute angle sum.
The verifier uses the native vector and matrix exports for this
replay, with inside, outside, edge and vertex fixtures.

All 8,491 vertex heights from 1,115 mounted layer zones match the
native matrix export replay. The 5,575 height probes match the
independent arithmetic. Of the 2,408 compiled transitions, all lie
within the height band, 2,407 lie inside the horizontal contour,
and one World transition falls on the boundary. Two layer zones use
a 300 cm top tolerance. Other layer zones use 150 cm, and all use
100 cm at the bottom. All three priority flags are false in the
mounted data. A separate test enables each flag and checks selection
above, below and at both limits. The planner refuses all 18 changes
of geometry, tolerances and priority flags.

Run `navigation_owner_survey GAME --nav-zone-geometry` twice and save
`owners-1.json` and `owners-2.json` beside the two extracted XNAV archives.
Run `python -I tools/check-navigation-nav-zone-geometry.py --game GAME --evidence FOLDER`.
The reports are in `build/tests/navigation-development/step4-nav-zone-geometry`.

## NavPath world and segment height gates

`CalcPathHeights` (Game.dll RVA `0x937ab0`) projects each point through the
owner matrix and accumulates world Y in authored order. With at least two
points, it stores the mean and its differences from both extrema. Fewer
points leave all three values zero. The top and bottom getters reconstruct
the edges and apply their respective tolerances. The property change
notification recalculates the values when a geometry owner exists and also
updates the path date.

`GetZoneFromLists` (path branch at `0x8ff821`) checks that world band
before testing path geometry. It selects the inside, top or bottom
priority flag according to the query height. Without the selected priority
flag, the path proceeds only if the query is inside the band and the
zone-selection state allows a path fallback.

`Test3DPointOnPath` transforms the query through the inverse owner
matrix. For a path with two or more points, it checks the segment's
cylinder and then sends the local query Y and both local endpoint Ys
to `TestSegmentHeight` (`0x937c00`). The local band includes both
edges. Outside it, the matching top or bottom flag can accept the
height. The inner flag is also a fallback on either side. The
one-point path uses a separate cylinder test. The reviewed world and
segment height gates do not read the `UnlimitedHeight` byte.

A path geometry or placement edit needs both gates checked in addition
to endpoint sampling and the grid and graph update. The graph's world
transition classification and the separate local segment probes cover
those two height calculations. The report does not simulate competing
zone selection, the cylinder test or endpoint intersection recalculation.
Keep height, priority and `UnlimitedHeight` replacements guarded until
the relevant routing and mounted dependencies are verified.

All 1,209 stock layer and template paths use 150 cm above and 100 cm
below. Their three priority flags are clear. The `UnlimitedHeight` flag
is set on 453 sets. Both passes match byte for byte on 3,092 documents.
The verifier checks 2,742 world vertex projections and 6,148 local
segment probes. All 2,408 graph transitions lie inside their path's
world band. The planner refuses all 24 height and priority probes
across the four observed frames, alongside the 32 earlier geometry
and endpoint probes.

Run `navigation_owner_survey GAME --nav-path-geometry` twice and save the
reports and both extracted caches as in the endpoint review. Run
`python -I tools/check-navigation-nav-path-geometry.py --game GAME --evidence FOLDER --require-heights`.
The verifier checks the height-gate machine code, reprojects vertices with the
isolated SharedBase export, and reads graph transition Y and path IDs from XNAV.
Height evidence is in `build/tests/navigation-development/step4-nav-path-height`.

## NavPath compiled endpoint intersections

`CalculatePathZoneIntersections` visits paths with at least two points
and finds the registered zone for each endpoint proxy. In
`RunIntersectionDetection`, the center stretch goes from the endpoint
to its adjacent point. Each margin stretch applies the same local
sideways direction at both ends, scaled by each point's own radius.
The side direction comes from the inward local segment crossed with
the vertical axis. Margin 1 adds the offset and margin 2 subtracts it.

The compiler projects each stretch into world space. Its distance cap
is the world stretch length minus 0.1 cm, with a minimum of zero. It
tests the zone boundary and registered negative zones separately for
each stretch. The latter use an infinite cylinder for the initial check,
then test the actual exclusion contour. At the cap the writer uses the
local stretch start. Below the cap it subtracts 1.5 cm from the selected
distance, multiplies by the normalized local stretch direction and
adds the local start.

All 7,224 cached vectors are compatible, bit for bit, with the clipped
writer and a nonnegative distance below the cap. All 2,408 cached
centers project to the exact XNAV graph node position with the mounted
matrix. Only 2,263 of the 7,224 corresponding layer vectors match the
cache byte for byte. Of the authored vectors, 2,328 fall outside the
reviewed output range. Keep the cache and authored vectors distinct.
The distance search establishes representability. Recomputing the
distance itself requires zone selection, the boundary crossing and
the registered negative-zone checks. Preserve the refusal for direct
donor replacements of all six derived vectors.

Save the two `navigation_owner_survey GAME --nav-path-geometry` runs as
`owners-1.json` and `owners-2.json` in
`build/tests/navigation-development/step4-nav-path-intersections`.
Put `Testlevel.xnav` and `World.xnav` in the same directory.
Run `python -I tools/check-navigation-nav-path-intersections.py --game GAME --evidence FOLDER`.
The verifier independently reads the topology and graph. It uses native
SharedBase math and checks the rounded coordinates in all three lanes.

### Replay the crossing distance

For the first-crossing branch of `NavZone::IntersectsStretch`, project
the zone stakes into world X/Z. Test a start point 0.5 cm backward first,
then 0.5 cm forward. Use the original start if neither nudge lies strictly
inside the horizontal contour. The engine projects each stake onto the
normal of the original stretch and evaluates the straddling edges.
It also handles vertices on the line. Keep nonnegative crossing distances
with at least 0.1 cm remaining in the adjusted segment. Use the nearest
accepted crossing. With no crossing, the compiler's distance remains zero.

For an associated negative zone, use the same native cylinder test and
endpoint checks as the compiler. The contour calculation uses the
original stretch. The compiler retains the shortest distance from the
outer boundary, the stretch cap and the accepted negative-zone results.
The synthetic blocker crosses at 4 cm and moves the stored point to
2.5 cm after the compiler's 1.5 cm offset.

All 7,224 outputs on the two cached worlds match exactly using the
mounted path and zone polygons. The outer boundary supplies a crossing
for 7,179 stretches. The compiler takes the zero-distance result for 45.
World has 807 stretches in zones with exclusions. Of 1,482 cylinder
checks, 50 reach the contour test and 47 return a distance. None of
these distances reduces the outer cutoff in the stock data.

Reuse the paired reports from `step4-nav-path-intersections` and
`step4-nav-zone-geometry`. Run
`python -I tools/check-navigation-nav-path-zone-crossings.py --game GAME --evidence FOLDER`
with `FOLDER` named `step4-nav-path-zone-crossings` beside those directories.
The replay uses endpoint zone IDs and negative-zone associations from
the matching cache. A geometry write still needs to re-evaluate those
bindings, update affected graph positions and weights, and verify the
layer and cache in one transaction.

### Preview a Testlevel endpoint move

The preview shifts the first point of a two-point path in local X/Z.
It keeps the radii and world-height axis fixed. It reproduces native
path registration by projecting each point, adding and subtracting
its radius on both grid axes and taking the bounding cell rectangle.
Both versions must match the path's existing cell registrations.
Verify that each of the six endpoint samples stays at the same height
and in the same cell, with only the bound zone containing it within
its height band. Apply the same uniqueness check to the new graph
positions. Refuse paths whose segment envelopes can overlap a cached
collision circle. The selected Testlevel snapshot has no negative zones.

Use the reviewed compiler crossing calculation to regenerate both
centers and all four margins. Reproject the centers. Recompute the
reciprocal through-path weight from total local path length and the
reciprocal within-zone weights from distances between graph positions.
Verify the original vectors, node positions and affected weights
before applying a candidate. Reparse the in-memory cache, verify stable
graph incidence and check exact reversal.

Of 64 Testlevel moves, 45 meet the guards and change at least one node
and both kinds of edge weight. Fifteen refuse at a guard. Four fall
short of the required set of changes.
For `{F2389BA6-9207-421A-92B4-8F3E5DBBC528} / 0`, adding 25 cm to local
X changes both graph nodes and six directed weights. Exactly 83 cache
bytes change. A zero move, vertical move and changed grid footprint
each refuse on this path.

Use `tools/check-navigation-nav-path-edit-preview.py` with the same
`--game` and `--evidence` arguments. Set the evidence directory to
`build/tests/navigation-development/step4-nav-path-edit-preview`.
It reuses the paired endpoint, zone and graph-input surveys. The
in-memory preview uses the cached circles and mounted zone polygons.
The editor's live ray and blocker collection and the paired layer
and cache save remain separate verification requirements.

### Preview endpoint moves in World

Use `tools/check-navigation-nav-path-edit-preview.py --world World`. Inspect
all four 25 cm moves on each of the 1,188 compiled paths. Check the path
footprint and both height bands. Require a unique interior zone among the
registered cell candidates. Refuse an endpoint sample or transition in the
horizontal bounds of a linked exclusion. Replay the actual exclusion contour
for each intersection vector.

Refuse paths with cached Interaction rows, collision-circle associations or
groups, or a path in the repeated Door observations. Compare both authored
endpoint IDs with the graph bindings. The geometry-only preview relies on
cached blockers and the recorded doors. Runtime blocker and Door checks
remain part of authorizing a World write.

Of 4,752 moves, 1,668 on 451 paths pass the guards and change a position and
both kinds of weight. Of those, 374 have linked exclusions. None shortens a
stretch at an exclusion. The guard refuses 3,073 moves, and 11 more fall short
of the required output changes.

The two readback cases are both `Nav_Path_Low` in `Monastery_Nav.lrent`. At
index 3 the move changes 86 cache bytes and ten directed weights. At index 43
with one linked exclusion at end B, it changes 82 bytes and six weights.
Both move 25 cm along local X and keep cell (6, 5). Reparse the modified cache
and reverse both edits exactly in memory. Both World reports match byte for
byte. The effective mounted XNAV matches the survey archive. The Testlevel
control reproduces its previous report exactly. See
`build/tests/navigation-development/step4-nav-path-edit-world-preview/`.

### Replay both Monastery moves in the retail World

Use live verbs 0.9.17 and run
`tools/check-live-nav-path-edit.py --world World --live --evidence FOLDER`.
Set the evidence directory beside the repeated World preview reports. Start
the ordinary World through `risen live nav-target start` at the startup menu.
The verifier matches both fixture definitions to the mounted survey and
requires the original point, radius and matrix words before changing a point.

Both passes on each path return native test result 0 in stock, edited and
restored states. The two full zone IDs stay equal. All 48 native crossing
queries match the preview's distance words and yield the same derived vectors.
Both paths report compiled mode and network index 1. Two reads per pass
confirm the original points and all six cached vectors before and after the
change. The scan of 152 loaded Door sets finds no owner, and both path
backlinks resolve to null. The linked exclusion does not shorten the reviewed
stretch. This check exercises the retail tester and restores the point in
memory.
See `build/tests/navigation-development/step4-nav-path-edit-world-live/`.

### Save one reviewed Monastery move with its World cache

Pass a full property ID to `xnav::plan_monastery_path_endpoint_move`. It
plans a 25 cm local-X move of the first point on either reviewed path.
Each plan starts from the stock World snapshot and edits one path. The
snapshot signature covers the selected world registrations, layers and
transitively referenced templates. The exact layer and XNAV hashes bind
the inputs to the offline and runtime checks. Apply rechecks the mounted
reference and registry snapshots and the original XNAV bytes.

Preserve cell (6, 5) and both bound zones. Check for cached Interaction and
circle bindings. Replay the stock and edited crossings, including the
linked exclusion for index 43. Update the point, layer bounds and six
vectors. Update the two indexed graph positions and reciprocal weights.
The two variants change 83 and 85 layer bytes and 86 and 82 cache bytes.
Both caches match the independent preview hashes. The staged pairs each
reparse and restore from one document backup.

Run `monastery_navpath_geometry_pairs_stage_and_restore` with the mounted
game in `RISEN_NAV_PATH_EDIT_GAME` and the World preview report directory
in `RISEN_NAV_PATH_EDIT_EVIDENCE`. Pass `--ignored --nocapture` to the Rust
test runner. Set `RISEN_NAV_PATH_EDIT_OUTPUT` to keep the staged files.
See `build/tests/navigation-development/step4-nav-path-edit-world-save/`.

Use `xnav::plan_monastery_path_endpoint_moves` to plan both moves from the
same stock snapshot. The four bound zone IDs differ. Recalculate both moves
in memory and save one layer and one cache under a shared backup. The combined
outputs each change 168 bytes. These changes match the disjoint byte changes
from the two single-path pairs. Every other byte matches stock.

Run `monastery_navpath_geometry_combines_and_restores` with the mounted game
in `RISEN_NAV_PATH_EDIT_GAME` and the single-path staged files in
`RISEN_NAV_PATH_EDIT_REFERENCE_PAIRS`. The test stages and restores the
combined pair. Set `RISEN_NAV_PATH_EDIT_OUTPUT` to keep the verified files.
See `build/tests/navigation-development/step4-nav-path-edit-world-combined-save/`.

### Load and restore the World pairs

Use `tools/check-live-nav-path-edit.py --world World --loaded stock` to
check the control launch. Use `--loaded edited --edited-world-path monastery`
or `--edited-world-path monastery-exclusion` to check a single edited pair.
The verifier checks both paths twice in each launch. The selected path reads
its edited point and six derived vectors. The other path reads its stock
point and vectors. All readings report compiled mode and network index 1.

The installed layers and caches matched the staged hashes. Restore each
pair with `document-restore` built from the current Rust sources. The older
release build predates XNAV support in document backups and refused the
first restore. The current build restored both pairs. The mounted archives,
saved games and temporary test settings matched their initial hashes.
See `build/tests/navigation-development/step4-nav-path-edit-world-load/`.

Use `--loaded edited --edited-world-path both` for the combined pair. The
developer Test start loads both edited paths on network 1. Both reads of
each path match its edited point and six vectors. Restore the layer and
cache using the single document backup. The archived inputs, saves, bridge
and test settings match their pre-test hashes. See
`build/tests/navigation-development/step4-nav-path-edit-world-combined-load/`.

### Verify the preview through the game

Use the Testlevel fixture `{F2389BA6-9207-421A-92B4-8F3E5DBBC528} / 0`.
The live probe checks the exact points, radii and matrix before calling
`gCNavigationMapTester::TestNavPath`. It changes only the first X word
on the game thread and restores it in a finally block. The stock,
changed and restored tests all return result 0 and the same two full
zone IDs. The native `IntersectsStretch` query reproduces all twelve
stock and changed distance words. The derived vectors match the
offline preview. Two complete passes produce identical results.

The probe exercises the retail tester and the native zone crossing queries.
The editor-mode ray and blocker branches and a full native graph rebuild
were not executed. Check those dependencies separately when needed for the
write profile. Stage the layer and cache together and verify readback
and restore before enabling persistence.

Build live verbs 0.9.13 for this check. Temporarily select Testlevel
in the test-start INI, start the game and call `risen live nav-path-edit start`
at the startup menu. Run `python -I tools/check-live-nav-path-edit.py --live --evidence FOLDER`
after the world and hero load. Place `FOLDER` beside the offline preview.
The run under `build/tests/navigation-development/step4-nav-path-edit-live`
restored the previous bridge and INI byte for byte after exit.

### Stage and restore the verified Testlevel pair

The opt-in Rust test `testlevel_navpath_geometry_pair_stages_and_restores`
uses the mounted `Testlevel_Nav.lrent#4` and the preview's
`verification.json`. Set `RISEN_NAV_PATH_EDIT_GAME` to the game root and
`RISEN_NAV_PATH_EDIT_EVIDENCE` to `step4-nav-path-edit-preview`. Set
`RISEN_NAV_PATH_EDIT_OUTPUT` to an optional evidence directory outside game
data. Run `cargo test -p risen-formats --lib testlevel_navpath_geometry_pair_stages_and_restores -- --ignored --nocapture`
from `rust/`.

The stock layer stores two slightly different B-side margin vectors. Check
these separately from the XNAV baseline. Write the verified intersections
to both destinations. The edited point increases the local X maximum from
360.20224 to 385.20224 cm. Recompute the world and tree bounds through the
existing dynamic-entity boundary routines. The layer changes 86 bytes.
The 83-byte XNAV change matches the independent preview's SHA-256.
Both files reparse and share one backup. The isolated installed copy
restores exactly after forced write failures on either target. A stale
save and a restore against a later cache both refuse without a partial change.

Find the two outputs and the hash report under
`build/tests/navigation-development/step4-nav-path-edit-save`.

### Load and restore the Testlevel pair

Use live verbs 0.9.14 and `nav-path-edit loaded` to read the fixture without
changing it. The mounted stock and edited Testlevel sessions each give two
identical reads. Both report compiled-data mode and network index 2. The
first point moves 25 cm on local X. The second point, both radii and the
owner matrix match the fixture. Each run reports all six expected XNAV
intersection vectors. The stock control's two B-side margins distinguish
the authored layer values from the values restored by the cache. The
installed document transaction restores both paths. The PAK hashes and
startup configuration match their pre-test values. See
`build/tests/navigation-development/step4-nav-path-edit-load`.

The retail game application slot `+0x508` forwards to
`eCApplication::IsEditorRunning`, which returns false. The tester's zone query
calls the navigation map in that mode. Its blocker check returns false. In
editor mode without a running game, the zone query instead collects ray
results through `eCIterator`. The blocker check collects scene entities in
the path volume and tests up to two offsets and radii from each resolved
collision-circle set. These branches require the matching scene collision
inputs for an editor-mode equivalent. The live load check reads the points,
network and intersection vectors. Graph positions and weights are verified
by the paired file readback.

### Verify typed writes and geometry dependencies

The paired save test writes the six intersections by decoded path index and
the two positions by graph node index. It derives the through-path weights
from the local segment length and the mounted path factor. It derives the
within-zone weights from the graph positions and the mounted zone factors.
The shared zone check verifies complete reciprocal incidence and compares
every original weight with the mounted calculation. The staged layer and
cache match the live-tested pair byte for byte.

The Rust check compares the registered cells with the original and moved
two-point footprints. It tests the old and new segment envelopes against
the cached circle geometry. A far move crosses the registered footprint and
a synthetic query at a cached circle fails the clearance check.

Require a horizontal move on an existing two-point path with a reviewed
transform, radii and one selected world. Preserve the endpoint zone IDs,
height bands and registered cells. Replay intersection and reciprocal graph
updates. Verify retained Interaction and helper results for the affected
area before enabling an editor operation. Five of the 16 Testlevel paths
have cached Interaction bindings. The fixture receives the binding from
`Obj_EVT_Door_Magic_Blue_Big_01` in `Testlevel_MainRoom_Interacts.lrent#83`,
full ID `{0A948F4B-51E8-42EB-9CE5-2A4ABD73B047} / 0`. The mounted GUID
reference index reports no incoming references to these 16 paths.
See `build/tests/navigation-development/step4-nav-path-edit-typed-save`.

### Compare both Door owners after the endpoint move

Scan 21 loaded Door sets in stock and edited Testlevel. Both the blue door
and `Obj_EVT_Gate_Temple_01` in `Testlevel_Events.lrent#109` bind the fixture
path by full ID. The path's reciprocal proxy resolves to that temple gate,
full ID `{80E5A764-518F-4E99-A3CB-1387CA403FCA} / 0`. The blue door's XNAV
Interaction area remains the fixture path with its path flag set. The temple
gate has an empty first NavHelper proxy and no Interaction set.

The compiler's fallback uses the center of the world node box in X/Z and
the owner's world Y. Both owners' points return the same path in both runs.
The temple gate's point gives exactly the stored segment and both threshold
fields. Segment 0 persists, and the threshold changes from 27.5285% to
28.2154%. The blue door's projection gives a different fraction. Preserve
the complete owner set and validate the recomputed threshold using the
reciprocal owner's source point. The door pass rebuilds this state on load.

Two observations per owner and variant match exactly. The test rereads the
points and XNAV vectors in each variant and restores the installed pair.
See `build/tests/navigation-development/step4-nav-path-edit-door-owners/`.

### Save the reviewed endpoint move from the editor library

Use `xnav::plan_testlevel_path_endpoint_move` for the 25 cm local-X move of the
first endpoint of the reviewed path. The profile checks the exact stock layer
and XNAV and a signature of 72 selected project documents and 659 transitively
referenced templates. The signature binds the two runtime Door owners and the
compiled helper results to the same inputs as the live check.

The planner checks the full blue door Interaction binding and compares both
projected temple gate thresholds with the measured values. It preserves the
registered path cell. It recomputes the stock centers and margins from the
mounted zone polygons, points and radii. It checks all six vectors against XNAV.
It repeats the calculation for the moved endpoint before computing the layer
bounds, transition positions and reciprocal weights. The Rust calculation
preserves the native nudge order, largest-component normalization and clipped
stretch offset. It checks the reciprocal compiled exclusion links by full ID.
It applies the cylinder projection gate at 93% of the stored radius and checks
both endpoints against the full radius. It tests the linked contour on the
original stretch and uses the shortest eligible distance. The planner checks
both serialized outputs against the live-tested pair. The standard navigation
document plan rechecks the mounted reference and registry snapshots at apply
time and uses one backup for both files.

The mounted test replays all 7,224 compiled vectors across the two caches.
It uses the compiled zone ID for the two World endpoints where the layer
records differ. World repeats 1,482 cylinder checks, 50 candidates and 47
contour results. The synthetic exclusion moves the written point from 9 cm
to 2.5 cm. The native verifier also pins the two SharedBase cylinder constants.
See `build/tests/navigation-development/step4-nav-path-exclusion-writer/`.

Evidence: `build/tests/navigation-development/step4-nav-path-edit-profile/`.

## Supported navigation writes

Use these profiles when exposing navigation operations in the editor. A profile
applies only when its planner accepts the mounted owner and all dependencies.
The planners verify their dependencies again before saving.

| Operation | Eligible input | Saved documents |
|---|---|---|
| Replace AIZone `Guild` | Ordinary mounted AIZone/NavZone pair. Values 0, 1, 4, 5 and 6. | One layer. Preserve the selected world's XNAV. |
| Replace NavPath `CostFactor` | Ordinary path with a resolved creator and matching endpoint and graph inputs. Values 1, 3, 3.5 and 10. | One layer and its XNAV. Update the two reciprocal path weights. |
| Replace NavZone `CostFactor` | Mounted AIZone/NavZone pair with matching transitions and reciprocal edges. Values 1, 10 and 100. | One layer and its XNAV. Update the reciprocal zone weights. |
| Replace NavPath `OnlyPlayerAsTarget` | Existing v43 World path from one of the two reviewed attack-path templates. | One layer. Preserve the selected world's XNAV. |
| Move a NavPath endpoint | Reviewed 25 cm local-X move in Testlevel or either reviewed Monastery path in World. A separate profile moves both World paths together. | One layer and its XNAV. Recompute endpoint intersections, graph positions and weights. |
| Remove or restore Label | Exact reviewed `SP_Monastery`, `SP_Harbour`, `SP_Don`, `SP_Start`, `Hlp_Guard` and `Hlp_Story` fixtures. A separate profile edits the first three families together. | The full template and instance file set in one transaction. Restore original frames from the packed donors and preserve both mounted caches. |

Keep the reviewed diagnostic fields available for inspection. Arbitrary topology
changes require a verified rebuild of the affected grid, geometry, helper tables
and graph. Actor navigation changes also require separate lifecycle and save-state
profiles. Use new owner and lifecycle evidence before enabling any of these writes.

## Final-save requirements

1. Bind each operation to a reviewed class, frame, field mask and owner signature. Keep the original GUID and namespace, owner envelope, ancestry, creator chain and selected world identity. Compare the final planned field values, retained peers and original string-table prefix. Retest a composed transaction after any edit to those dependencies.
2. Load a fresh mounted project snapshot at save time and overlay the entire proposed transaction. Use effective winning virtual file system entries, including the lower-priority file revealed by an override removal. Resolve every consumed sector, layer, template creator, entity ID and approved script against that merged view. Reject lost, changed, missing or ambiguous bindings where the profile requires a resolved target. Retain an existing tolerated missing proxy only for the same owner, semantic field, namespace, GUID and ID metadata. The ten observed strict missing targets remain outside that exception.
3. Recompute the dependencies that each approved operation consumes. For static navigation, compare geometry, transforms, incidence and needed cache records for the selected worlds. Treat unreviewed transforms, shape cardinalities, cache versions or registry changes as unresolved dependencies. Require a checked matching XNAV or an approved verified recompilation path for cache-affecting edits. For an AIZone-only replacement, verify that the cache inputs and navigation peers remain identical. For actor changes, keep separate project and saved-state requirements.
4. Validate all final dependencies and target baselines before creating backups or replacing any file. Group cache-affecting layer and XNAV changes with their mounted registration inputs in one operation. Require byte-identical readback, unrelated-data preservation and verified rollback on failure. Use one guarded backup for installed files. Apply equivalent baseline and dependency checks to staged output while keeping its destination separate. Preserve existing installed path-scope checks when adding a reviewed XNAV target.

### Required implementation checks

| Case | Expected result |
|---|---|
| Replace one approved Guild on an ordinary mounted AIZone | Apply only the approved value. Preserve the NavZone, script, creator and archive bytes. Reopen and restore the staged and installed test copies. |
| Compose an edit that changes selected sector, creator, required target or script | Refuse before writing any file. Apply the same result in either merge order. |
| Preserve a historical runtime proxy or original unknown value | Match the exact original spelling, field, bytes and resolution where applicable. Refuse a new missing or ambiguous target. |
| Change a path or zone cost with an old cache or changed incidence | Refuse the proposed file set. A date-only change leaves this requirement unsatisfied. |
| Change a reviewed cost on stable incidence with a matching layer and cache transaction | Recompute the affected reciprocal edge weights. Check all other graph records and archive bytes. Verify staged and installed readback and rollback. |
| Fail during a prepared multi-file installation | Restore every previous file or confirmed absence from the same transaction. Refuse stale restores when a later edit superseded the installed bytes. |

## Evidence

Compare the field matrix with the checked schema catalogue. The union covers 80 class-qualified properties across all 14 classes and 18 frames, with each field listed once. Check the class, field and owner counts against 27,509 accepted sets on 3,092 exact documents. Check eight Game.dll and Script.dll sites for the AIZone field accessors, script dispatch and save relevance. The source reports and exact-byte checks are under `build/tests/navigation-development/step1` and `step2`. The combined result is `build/tests/navigation-development/step3/verification.json`.
