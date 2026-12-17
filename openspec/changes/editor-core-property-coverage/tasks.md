# Tasks

## Completion checkpoints

Track the work items below as completion checkpoints. Close each parent
checkbox when its work is complete. Record supporting investigations and checks under
the existing item. Add a checkbox only for a newly agreed deliverable. Review a new
field or class only when it affects a remaining deliverable. Record the specific
operation and the decision it needs before doing that review.

| Item | Completion check |
|---|---|
| 2.2 Gameplay donor operations | Verify the remaining agreed add, remove and replace operations on mounted owners. Check save, readback and restore. |
| 2.3d Physics presence and construction | Define the remaining collider, rigid-body and scene operations. Implement the agreed operations and verify their atomic save and restore. |
| 2.4c2 Navigation donor operations | Identify the remaining operations needed for the editor. Verify owner and cache dependencies for each operation in that list. Check guards and restore for each supported write. |
| 3.1a2 Boundary contributions | Resolve the remaining resource and owner dependencies that affect supported boundary edits. Verify exact cases and preserve the documented conservative results for unresolved inputs. |
| 3.2 Aggregate narrowing | Verify exact narrowing where independent input identifies the contribution. Preserve unexplained extents and report when they affect the result. |

## 1. Enums

- [x] 1.1 Review the 15 enum types without reference schemas against native code; retain raw values
      without default domains when historical definitions cannot be established (user accepted 2026-10-23).
      Check: generator tests, corpus values all labelled or kept raw. All 719 values located in 57 test documents; 3446 packed
      documents round-trip exactly. Native review proves deprecated handling / mismatching NPC
      types, not complete old definitions. No domains/aliases added. Evidence: `notes/enum-catalog.md`,
      `build/tests/enum-native-development/` (6 Rust + 6 generator tests, 6 slots / 8 code sites).

## 2. Set classes

- [x] 2.1 Inventory gameplay/physics/navigation set classes in the corpus: class IDs, peers, layouts,
      external refs; pick the order with the user.
      User accepted gameplay next (2026-10-23), followed by physics/navigation. Mounted census:
      3092 exact round trips, 188762 sets / 70 classes, 69 known native IDs, zero reference gaps.
      Layout/peer/ref/refusal report: `examples/property_set_inventory`,
      `notes/property-set-inventory.md`, `build/tests/property-set-inventory-development/`.
- [ ] 2.2 Gameplay classes: donor add/remove/replace with guards. Check: real-owner add/remove cycles, corpus round trip.
      Coverage review (2026-12-01): document all 27 mounted gameplay classes and their
      supported operations in `notes/gameplay-property-sets.md`. Verify four stock
      template saves, readbacks and restores. Match the baseline operation report after
      line-ending normalization on 3,092 exact documents. Pass 211 property-set tests.
      Evidence: `build/tests/gameplay-coverage-20261201/`. The parent remains open for
      the scope decision on actor construction and removal through interdependent sets.
      Partial (2026-10-23): Book/Letter/Recipe/CastInfo edits implemented with unchanged-peer,
      layout, owner and reference guards. Native: 25 lifecycle slots and absolute recipe template
      lookups. All 471 real owners pass no-op/remove/changed replace; 32 cross-document add/remove
      cycles and 3092 exact round trips. Evidence: `build/tests/gameplay-sets-development/`,
      `notes/gameplay-property-sets.md`. Manual checks prepared separately, not yet passed.
      Resume: editing Item/Interaction themselves, then Lock/Inventory/StateGraph and remaining
      gameplay classes. The whole 2.2 checkbox stays open until those groups are implemented.
      Break checkpoint (2026-10-23): raw-reference transfer groundwork, read-only Item/Interaction
      survey and GUI bitmap resource lookup saved. Item/Interaction edits remain disabled pending
      their schema/owner/final-save guards. Resume details: `notes/gameplay-base-review.md`.
      Step 1 done (2026-10-23): strict Item/Interaction root + nested schemas, all corpus sets
      pass, fixture refusals. Step 2 done: Item-template class requirements for Recipe and
      ItemInventory targets at plan time and in the final merged save; fail-closed isolation
      guard for Item removal (end-to-end test pending until the profile exists). Step 3 done:
      Item/Interaction profiles enabled with owner, flag, save-relevance and icon guards;
      census `build/tests/gameplay-base-development/base-check.json`. Step 4 done: every real
      owner (11913) passes no-op; 2677 removals, 6964 changed replacements and 160 add cycles
      match the expected bytes, all other attempts are policy refusals (`cycles.json`);
      end-to-end merged-save isolation test; 384 workspace tests. Next: Lock/Inventory/StateGraph.
      Lock step 1 (2026-10-23): native layout/combination generator reviewed, read-only strict
      schema; 354/354 corpus sets valid, 351 combinations match the generator (3 chest templates
      do not). Not editable yet; next Key policy and peer review. `notes/gameplay-lock-review.md`.
      Lock steps 2-3 done (2026-10-23): profile enabled. Native consumer proof
      `tools/check-gameplay-lock.py` (missing Lock reads as Locked; SwingDoor never opens).
      Key null or Item template; inconsistent-combination donors refused; Lock requires
      Interaction; 15 Lock-reading Interaction scripts require Lock; StateGraph/Mover/Door/
      NavHelper/Inventory/Animation retained unchanged only for Lock-only edits; add uses the
      Item save envelope. Census `gameplay_lock_check`: 350 no-ops, 354 replacements, 80 add/
      remove cycles exact; stock removals refused by the script rule; 387 workspace tests.
      Next: Inventory/StateGraph, then remaining gameplay classes.
      Inventory step 1 (2026-10-24): native OnRead/OnWrite and stack/slot readers reviewed
      (load drops Amount 0/null/deleted stack templates, v3 keeps slot indices 1..14 only,
      v2 slot array unbounded, 21-bit Amount/Selection fields); read-only strict schema
      `check_inventory_schema`, 3097/3097 corpus sets valid (3 stack layouts, slot v3/v2).
      Slots 10/11/12 are head/body/helmet visuals, unrelated to stack EquipSlot. Not editable;
      next consumers/owner/template policy. `notes/gameplay-inventory-review.md`.
      Inventory step 2 (2026-10-24): native consumers `tools/check-gameplay-inventory.py`:
      40 Game.dll lookups, unchecked only in FilterStackIndex and Attach/DetachItemFromSkeleton
      (an NPC without Inventory can crash); Script.dll accessors and OpenLoot read a missing
      Inventory as empty; 354 Script_Game consumers. Next: step 3 policy (NPC requires
      Inventory, container loot scripts, Item targets, save envelope), then enable + cycles.
      Inventory step 3 (2026-10-24): profile enabled. Donors: native OnWrite layout (stack
      fields, slot v3) and corpus values only (124 legacy stock sets replaceable, not copyable);
      stack/slot Templates must be Item templates (plan + final save). Owner rules: Inventory
      requires Interaction, NPC requires Inventory, no Inventory next to Item, 32 Inventory-
      reading scripts (PSInventory consumers + 4 OpenLoot callers) require it; NPC/container
      peers retained unchanged for Inventory-only edits; Item save envelope for additions.
      Census `gameplay_inventory_check`: 3097 replacements, 2951 no-ops, 80 add/remove cycles
      exact; every removal refused by policy; Lock census unchanged; 391 workspace tests.
      `notes/gameplay-inventory-review.md`. Next: StateGraph, then remaining gameplay classes.
      StateGraph step 1 (2026-10-24): native tree reviewed (PS -> State -> Action -> Filter,
      inline transitions). PS and State OnRead cast nested objects unchecked (a wrong class
      crashes); FindPath dereferences unresolved transition targets unchecked; DefaultState,
      FollowState/TriggerState names and target indices are checked natively. Read-only strict
      schema `state_graph::check_state_graph_schema`: 736/736 corpus sets valid (8 action and
      4 filter classes, legacy Trigger/Wait layouts); tolerated stock shapes reported (32
      unresolved DefaultState, 8 sets with out-of-range indices, 50 null targets). Not
      editable; next native consumers (Script.dll/Script_Game, other sets), then policy.
      `notes/gameplay-stategraph-review.md`.
      StateGraph step 2 (2026-10-24): native consumers `tools/check-gameplay-stategraph.py`:
      one Game.dll lookup (TriggerState on its target, null-checked); 5 Script.dll accessors
      null-checked; unknown state names fail closed (no crash). 59 Script_Game consumers with
      literal state names (14 names; 28 interaction/telekinesis scripts) - removing the set or a
      named state silently breaks those interactions/quests. Recheck fixed the Inventory count
      (45 Game.dll lookups, 5 more Script.dll wrappers, all null-checked; policy unchanged).
      Next: step 3 policy (scripted owners require the named states, renames vs saves and
      TriggerState references), then enable + cycles.
      StateGraph step 3 (2026-10-24): profile enabled. Owner survey
      `examples/state_graph_owner_survey`; tool now also lists the 100 entity names consumers
      look up (Entity::GetEntity). Donors: strict schema + fully resolved graph (641/736 stock).
      TriggerState targets must have a StateGraph (plan + final save); replacement keeps every
      state name; addition carries the names of 32 owner Interaction scripts, uses the Item save
      envelope, PlayAni needs eCMover_PS; removal refused for scripted owners, 20 script-looked-up
      names and any referenced owner (isolation guard). Census `gameplay_state_graph_check`
      (70 s): 634 no-ops, 616 changed replacements, 137 removals, 80 additions exact, the rest
      policy refusals; script tables match consumers.json; Lock/Inventory censuses identical.
      Item/Interaction census not rerun (StateGraph is now a retained peer there).
      `notes/gameplay-stategraph-review.md`. Next: remaining gameplay classes.
      NPC step 1 (2026-10-24): native u16-only class payload (v80), type30, save relevance1,
      7 vtable slots and all 32 field accessors checked (`tools/check-gameplay-npc.py`).
      Read-only `npc::check_npc_schema`: 2699/2699 sets valid, 8 exact property lists with
      reviewed v78/79/80 combinations; 398 historical enum fields retained raw without aliases.
      `npc_survey`: 3092 byte-identical documents, peer/reference/value census (GuardPoint:
      9 FreePoint targets, 1 stock-missing; all other NPC proxies null). 402 workspace tests
      pass (5 new); Clippy has no warnings in new code. NPC edits remain disabled.
      Evidence: `notes/gameplay-npc-review.md`, `build/tests/gameplay-npc-development/`.
      Next: NPC native consumers/peer requirements, then owner/donor/final-save policy + cycles.
      NPC step 2 (2026-10-24): consumer proof `tools/check-gameplay-npc-consumers.py`.
      Bounded scan: 45 Game.dll lookups (8 field uses without local null checks; voice/Info
      have concrete null-dereference paths, animation has earlier selection guards), 114
      Script.dll lookups in 86 functions with first-lookup null tests (78 PSNpc), 584 PSNpc
      calls / 257 Script_Game exports / 55 imports. Entity::IsNPC tests Navigation, not NPC;
      CharacterMovement's cached NPC is rechecked by IsFloorFixed, NPC IsDown/IsDead/GetWeapon
      check their peers. Five inherited non-geometric callbacks checked; repeated native
      report exact. No Rust changes or new Cargo run; NPC edits remain disabled.
      `notes/gameplay-npc-review.md`. Next: NPC owner/donor/final-save policy + cycles.
      NPC step 3 (2026-10-24): constrained profile enabled. Current 31-field v79/v80 donors
      only, known enums, fresh transient state and null proxies/GuardPoint; replacement keeps
      species/gender/voice/animation/effect/damage bindings and all retained peers. Add/remove
      refuses character systems; additions need pre-existing Inventory/Interaction and save
      envelope, removals need unnamed isolated owners. Mounted final-save guards recheck
      required/absent peers, names and incoming refs; 4 native empty-name registration gates
      checked. Corpus: 2699 owners attempted, 2567 exact no-ops, 1000 real metadata replacements
      (1598 version-only candidates excluded), all removals refused; 3092 exact inputs, no
      eligible stock metadata-add owners. Successful LRENT/TPLE fixture save cycles and atomic
      late incoming-ref/name/peer failures; 407 workspace tests pass (1 existing ignored),
      no new Clippy warnings. Evidence: `build/tests/gameplay-npc-development/npc-check.json`,
      `notes/gameplay-npc-review.md`. Next: remaining gameplay classes; whole 2.2 stays open.
      Dialog steps 1-2 (2026-10-24): strict read-only schema of current/legacy TradeCategory
      lists and embedded gCSkillRange; 1501/1501 sets, 443 ranges, 16448 exact typed no-ops,
      3092 exact documents. Native wire proof checks 7 slots/11 accessors/base range codec;
      relevance2 matches the existing Object save profile. Consumer proof: 23 Game/34 Script
      lookups, 27 first-lookup-guarded wrappers, 43 PSDialog IAT calls under 37 export labels;
      two RuntimeInfo paths use Dialog unchecked. 412 workspace tests pass (1 existing ignored),
      no new Clippy warnings, repeated native reports identical. Evidence:
      `notes/gameplay-dialog-review.md`, `build/tests/gameplay-dialog-development/`.
      Dialog donor edits remain disabled. Next: current/legacy donor and actor/furniture-owner
      policy, Info/script/name dependencies, relevance2 edit/save conditions, then enable/cycles.
      Dialog step 3 (2026-10-24): constrained profile enabled. Current fresh-state donors,
      observed modifiers/44 teaching ranges; replacements preserve party/mob/slavery and peers.
      Presence changes require unnamed scriptless non-actors; additions use the reviewed save
      envelope without changing geometry flags, removals need isolation. Final SavePolicy checks
      authored values, peers/string meanings, names/scripts/classes, bindings and save flags.
      Census: 1438 exact no-ops, 1499 actual metadata replacements, 6004 outside-policy refusals,
      3092 exact inputs; all stock removals refused, no stock add candidates. Successful layer/
      template fixture save cycles restore bytes after dropping unused appended strings; late
      reference/name/peer/script/value/flag failures are atomic. Standalone --out changes carry
      their virtual source through composition; staged incoming links and duplicate sources
      refuse before writing. 419 workspace tests pass (1 existing ignored), including 12 Dialog
      tests; no new Clippy warnings. Evidence:
      `notes/gameplay-dialog-review.md`, `build/tests/gameplay-dialog-development/dialog-check.json`.
      Next: Damage/Door and remaining character/system gameplay classes; whole 2.2 stays open.
      Damage/Door steps 1-2 (2026-10-24): strict read-only schemas accept all 3030 Damage
      sets (v77 without multiplier / current v78) and 205 Door v1 sets; 18325 typed no-ops
      and 3092 document round trips exact. Native proof checks u16 wire, 8 accessors,
      7 registrations and 26 vtable slots, relevance0/2; old Damage loads multiplier=1,
      HitBone and Door nav-path proxy are runtime-only. Consumer scan includes virtual and
      imported GetPropertySet calls: Damage 10 Game/17 Script, 81 Script_Game calls under
      45 exports; Door 2/3, 6 calls under 6 exports. Reviewed lookups are guarded, with
      delayed Compare checks/repeated wrapper lookups distinguished. Door registers with
      navigation; missing Door reads as Open, missing Damage as zero/None/false; removal
      can break quests/combat without a crash. 423 workspace tests pass (1 existing ignored),
      regular workspace/new survey Clippy passes without new warnings; --all-targets
      hits an existing approx_constant error in curved_ground.rs:44. Native reports repeat
      exactly. Donor edits remain disabled. Evidence: `notes/gameplay-damage-door-review.md`,
      `build/tests/gameplay-damage-door-development/`. Next: step 3 current/legacy donor,
      combat/projectile/system and navigation/quest-owner policy, final-save guards + cycles.
      Damage/Door step 3 (2026-10-26): constrained donor profiles enabled. Current Damage
      keeps type/script with null aggressor, bonus0, multiplier1, amount0..200 and known
      observed types0..6; legacy inputs can receive current donors but cannot donate.
      System-owner changes refuse. Physical Door keeps Status; presence/status transitions
      require unnamed isolated scriptless metadata owners, direct children of empty roots
      without children or template indirection. Door addition retains relevance2 flags;
      Damage relevance0 does not manufacture save/geometry flags. Final composed saves
      recheck values, bindings, names, hierarchy, links, full peer frames/string meanings
      and consistent outer class/version headers before backups/writes. LRENT/TPLE save
      cycles, staged output and atomic late value/script/name/flag/hierarchy/ref/header
      refusals pass. 429 workspace tests pass (one existing ignored). Stock census evidence:
      `notes/gameplay-damage-door-review.md`, `build/tests/gameplay-damage-door-development/`.
      Final census: 3092 byte-identical/re-read documents, 3175 exact no-ops, 292 actual
      Damage amount replacements and 60 separately counted legacy upgrades; every stock
      removal refused, no stock add candidates. Add/remove saves and Door status changes
      are fixture-only evidence. Clippy has no new warnings in changed code; native repeat
      and OpenSpec strict checks pass. No installation/runtime test.
      Whole 2.2 remains open: next character movement/combat/skills/party/routine/system
      classes. Physical Door transitions, broader Damage values/scripts and runtime
      behaviour remain unverified/refused; metadata fixtures do not close those limits.
      CharacterMovement step 1 (2026-10-26): strict read-only schemas cover four exact v79
      lists (58/56/55/57 fields); historical AniVelocityInertia and absent levitation/fall
      damping stay unchanged. Native checker pins u16-only wire, relevance0, 58 registrations,
      60 simple accessors, ten vtable slots, PostRead reset transfer and cached body/collider/
      NPC stores. ApplyGravity/sensors/reports are runtime-only; no donor profile enabled.
      Four tests cover exact no-ops, list/header/payload refusals, negative finite values
      and nonfinite refusal without rewriting; 433 workspace tests pass (one existing
      ignored), Clippy has no new warnings. Corrected old NPC IsDown/IsDead type0x24 label
      to ScriptRoutine; CharacterMovement is type0x15, NPC native report unchanged.
      Evidence: `notes/gameplay-character-movement-review.md`,
      `build/tests/gameplay-character-movement-development/`. Corpus: all 2695 sets valid,
      156045 exact typed no-ops, canonical bool encodings, 3092 byte-identical documents;
      current field names/types/order agree with all native registrations. Native repeat
      and corrected NPC report are byte-identical; no installation/runtime test.
      Next: bounded consumers and
      concrete movement lifecycle review, then owner/donor/final-save guards and cycles.
      CharacterMovement step 2 (2026-10-26): bounded native consumer/lifecycle review done.
      Type21 calls: 50 Game/210 Script/1 Script_Game; 150 native IAT sites in Script,
      217 sites/79 Script_Game export labels. Stable windows128/256 include two real
      register-save cases missed by window16. Distinguishes delayed/first/repeated tests,
      nullable caches, two unused false IsSneaking stubs and local unchecked combat/sensor/
      navigation/control uses. Seven concrete lifecycle slots checked; ordinary OnProcess
      guards RigidBody, fixed-floor matrix path does not; shape setup mutates existing
      collider material/group state and builds capsules. Consumer repeat, wire and default
      Damage/Door reports are byte-identical; OpenSpec strict passes. Rust unchanged,
      Cargo not rerun; no installation/runtime test. Evidence: the same review note and
      `build/tests/gameplay-character-movement-development/consumers.json`. Next: owner,
      current/legacy donor, numeric/fresh-state and final-save guards + real-owner cycles;
      donor operations remain disabled, whole 2.2 stays open.
      CharacterMovement step 3a (2026-10-26): read-only correlated tuning/owner review.
      Native 16-mode getter/setter tables differ for raw modes6/15; selected directional
      speed/geometry/modifier arithmetic pinned. 2695 named actor owners, 2253 layer
      creators, 2656 incoming-GUID owners / 4 incoming-name owners; no duplicate classes
      or outer-header mismatches. 2565 current/fresh sets form 20 non-speed families /
      22 scalar profiles; 297 owners have scalar-only alternative speed candidates, but
      none shares the full NPC appearance key or separately compared joint kind/full
      Animation/RigidBody/CollisionShape objects with an alternative tuple. Exact matching
      is a conservative diagnostic, not a proven necessary invariant or safety verdict.
      3092 exact round trips/readbacks, 3 comparator tests, no example Clippy warnings;
      owner/tuning reports repeat exactly, old native reports unchanged. Evidence: same
      review note, `owner-survey.json` / `tuning-native.json` in the same development dir.
      Next: native numeric/animation coupling and donor construction that can demonstrate
      an actual compatible changed operation, then final-save guards and cycles. Do not
      enable a no-op-only profile or infer numeric domains from marginal stock ranges;
      no presence/legacy exception accepted, donor operations still disabled; 2.2 open.
      CharacterMovement step 3b (2026-10-26): selected numeric/animation path checked at
      34 byte sites, 18 direct edges and 8 imports; desired speed enters motion selection,
      filename-derived nominal speed divides requested speed, stopping distance uses
      -2 * MoveDecceleration. Mounted census: 2333 motion names, 2328 tagged / 5 untagged;
      zero suffixes do not establish a reachable division fault or a numeric edit domain.
      Self-derived experimental 0.5/0.75 speed probes produce 5130 changed candidates on
      2565 current/fresh owners (130 historical skipped), 15390 changed fields / 854
      document variants. Full reparse/restore equality preserves every unrelated byte;
      3092 inputs round-trip/read back exactly. Four targeted tests and release build pass,
      no example Clippy warnings; probe/native repeat and old native reports exact.
      Evidence: same review note, `animation-native.json` / `donor-probe.json`. This is
      construction evidence, not approved donor/planner/final-save/runtime operations.
      Next: constrained value/donor policy with reachable animation/numeric dependencies,
      then mounted final-save guards and real operation cycles; presence/legacy still
      require review. No edit profile enabled, no game changes; whole 2.2 stays open.
      CharacterMovement step 3c (2026-10-26): constrained replacements enabled. Donors and
      recipients use 22 reproducibly frozen complete current/fresh profiles; retain 55
      non-speed fields, forward cap, Movement wrapper/header and every actor peer. No
      marginal ranges or experimental factors. Thirteen required actor peers, nineteen
      permitted classes; mixed edits and add/remove/legacy changes refuse. Mounted final
      saves retain all frames/string meanings, owner/ancestor envelopes, hierarchy/context
      and acyclic resolved creator/template chains before backups/writes. All 3092 inputs
      round-trip/read back exactly: 2565 no-ops, 255 changed replaces (241 LRENT / 14 TPLE),
      42 scalar candidates blocked by missing creators, every removal refused; one real
      layer and template pass staged guarded save/readback/restore. Six new tests, 439
      workspace passes (one existing ignored), no new Clippy warnings; native evidence,
      catalogue and census reproduce (native summaries updated only). Evidence: same
      review note, `replacement-check.json` / `replacement-workspace-tests.log`.
      Next: Movement presence and historical policy, then remaining gameplay groups;
      no actor construction/removal exception, runtime success or full 2.2 completion claimed.
      CharacterMovement step 3d (2026-10-26): factory/BindPOType/PostInitializeProperties
      dispatch and three omitted-field defaults pinned; CreateDependantPSets only caches
      existing body/collider/NPC peers. Complete read-only missing-set/legacy census:
      24 missing-only historical tuples match native-initialized approved profiles;
      105 keep unmapped AniVelocityInertia, one missing-only layer is outside the catalogue.
      One template without Movement has all thirteen actor peers, a construction-review
      candidate only; no presence exception enabled. The two missing-only lists can now
      upgrade only by adding exact native defaults while every old field/wrapper stays
      exact, with the same mounted owner/ancestor/creator/final-frame guards. All 3092
      inputs round-trip/re-read exactly: 24 actual template upgrades; 105 inertia and one
      unmatched layer migration refuse; current 2565 no-ops / 255 changed replacements
      unchanged. Three stock staged saves/restores (current layer/template, legacy template);
      layer upgrades remain fixture-only. 441 workspace tests pass (one existing ignored),
      plus one projection test; release examples/Clippy pass without new warnings; native
      and survey reports repeat exactly. Evidence: same review note, `transitions-native.json`,
      `transitions-survey.json`, `upgrade-check.json` / `upgrade-workspace-tests.log`.
      No installation/runtime success. Next: Movement presence/construction and unmapped
      historical review, then remaining combat/skills/party/routine/system groups. Whole
      2.2 remains open; no actor add/remove cycles claimed from upgrades.
      CharacterMovement step 3e (2026-10-26): native unregistered-name path pinned in the
      transitions checker: ReadData resolves no property for AniVelocityInertia, logs it and
      PropertyReadSkip discards exactly its payload via the base deprecated handler; later
      fields still resolve by name. LegacyAnimationInertia may now upgrade by dropping only
      that field (no value transfer/alias) plus the three native defaults; dropping any
      registered field refuses. Census `inertia-upgrade-check.json` (repeat identical): 128
      upgrades (35 layer / 93 template; 104 of 105 inertia sets, one refuses on a missing
      creator), unmatched Philipp_01 layer and all removals refuse, 2565 no-ops / 255 changed
      replacements unchanged; stock layer and template upgrades pass staged save/restore.
      No installation/runtime success. Next: Movement presence/construction review, then
      remaining combat/skills/party/routine/system groups; whole 2.2 stays open.
      CharacterMovement step 3f (2026-10-26): presence closed by policy (user decision): add/remove
      refused - CreateDependantPSets constructs no peers, native consumers use the lookup unchecked;
      actors come from whole-entity/template copies. Census `presence-check.json` (repeat identical):
      all 2695 removals and all four additions to NPC owners without Movement refuse, operations
      unchanged; 441 workspace tests, no new Clippy warnings. Movement in 2.2 = replacements and
      upgrades only, no add/remove cycles. Next: remaining combat/skills/party/routine/system groups.
  - [x] 2.2a gCCombatSystem_PS (type 96, 2715 actor sets): native wire/schema, consumers, edit policy.
        Done (2026-10-27): steps 3a–3d below; constrained offline NPC replacements, presence
        refused by policy. Runtime/animation/save compatibility is not established.
        Step 1 (2026-10-26): base eCEntityPropertySet wire (u16 2 + RenderingEnabled), 6 native
        registrations/accessors, species cache and lower-cased gCCombatAdmin lookup pinned
        (`tools/check-gameplay-combat-system.py`); strict read-only schema, all 2715 sets valid; generic
        `gameplay_set_survey` example. Next: consumers, then edit policy. `notes/gameplay-combat-system-review.md`.
        Step 2 (2026-10-26): consumers `tools/check-gameplay-combat-system-consumers.py`: 25 Game / 104 Script
        lookups all guarded (3 delayed tests), 53 guarded Script groups, 78 Script / 256 Script_Game IAT sites.
        GetSpecies (lower-cased doc file key): 35 callers, 10 dereference it unchecked in active-move code
        (incl. the other combatant) -> unresolved species = possible crash. GetCurrentFightAI resolves
        Active/Passive (mode 0/else, empty -> style default) case-insensitively in the species FightAI list;
        all 9 callers null-safe. GetEffectMaterial needs an NPC peer (19 Item owners lack it).
        `combat_resolution_survey`: 21 species parsed exactly; 2714 species resolve via lower-cased key,
        1 empty (test level); 2 FightAIs unresolved (test templates Erni/Bert). Repeats identical, Rust
        library unchanged, no new Clippy warnings. Next: step 3 edit policy (resolving replacements, NPC
        owners only, presence refused, final-save recheck).
    - [x] 3a Library: combat species/FightAI loader in risen-formats (lower-cased key, exact class-data
          parse, refusals) and a name-resolution check; survey example switched to it. Check: unit tests
          on synthetic archives, mounted census unchanged.
          Done (2026-10-26): `CombatLibrary` (ASCII lower-cased title key, exact OnRead lists, 8 refusal
          cases) + `check_combat_names`; census fields unchanged, check accepts exactly 2712 resolved
          sets / refuses 3 test sets, repeat identical; 445 workspace tests (1 existing ignored), no new
          Clippy warnings. No edit profile enabled.
    - [x] 3b Replacement profile: only CombatSpecies (nonempty, resolving) and Active/PassiveFightAI
          (empty or in the target species list) change; other fields/header/class data exact; NPC owners
          only, Item owners and presence (add/remove) refused. Check: plan-time unit tests and refusals.
          Done (2026-10-27): common LRENT/TPLE planners accept only the three resolving names;
          frozen state/wrappers, non-NPC/Item owners, presence and mixed edits covered by fixtures.
    - [x] 3c Mounted final-save guard: recheck resolution against the mounted library, retained peers and
          frames before backups/writes. Check: LRENT/TPLE fixture save cycles, atomic late refusals.
          Done (2026-10-27): installed/staged LRENT/TPLE save/restore, ten atomic late authored
          failures and mounted-library invalidation; 450 workspace tests pass (one existing ignored).
          Library writes remain outside the existing document scope.
          A CombatSystem-only shared-prefix remap preserves duplicate string indices in self-derived
          donors; its fixture proves exact prepared output without widening other profiles.
    - [x] 3d Corpus census: no-ops, changed replacements, refusals, repeat; spec/notes update.
          Done (2026-10-27): 3092 exact inputs, 2715 no-ops, 2696 self-derived name replacements
          (2253 layer / 443 template), 19 Item refusals, all 2715 removals and 3 additions refused;
          real layer/template staged save/restore, repeat byte-identical. Native reports unchanged;
          450 tests, same 29 Clippy diagnostics, strict specs. `notes/gameplay-combat-system-review.md`.
  - [x] 2.2b gCSkills_PS (type 86, 2715 actor sets, 138-byte class data, versions 1/4).
        Done (2026-10-28): steps 1-3; narrow NPC-only value replacements, presence refused.
        Runtime balance/level-up/save compatibility is not established.
    - [x] 1 Native wire/version/base-vs-modifier review and strict read-only schema; corpus inspection
          and exact reconstruction. No edit profile is enabled by schema acceptance.
          Done (2026-10-27): 34 raw signed base longs, empty property list, separate native modifiers;
          strict matching v1/v4 pairs accept 2715/2715 sets, 92310 exact words and 3092 exact files.
          453 tests, same 29 Clippy diagnostics; native and both surveys repeat byte-identically.
          `notes/gameplay-skills-review.md`; 2.2b remains open for consumers and edit policy.
    - [x] 2 Native consumers/owner dependencies and save/runtime semantics.
          Done (2026-10-27): 30 Game/35 Script lookups, six locally unchecked Game uses, 17
          guarded Script groups, 34 fixed-index wrapper pairs and 221 Script_Game IAT sites.
          Missing GetTotal=-1/negative-protection damage branch, setter/save coupling and owner
          exceptions pinned. 3092 exact inputs, native/owner repeats exact, prior reports unchanged;
          no new Clippy diagnostics. `notes/gameplay-skills-review.md`; no edit profile enabled.
    - [x] 3 Donor/add/remove/replace policy, mounted final-save guards and corpus operation census.
          Policy chosen by the user 2026-10-28 ("narrow"): NPC owners only; Item owners and presence
          add/remove refused; version, headers and empty property list unchanged; per-index value
          replacement (a whole-set copy from another NPC is the same operation under the same rules).
          Changed words >= 0; authored -1 protections (10..15) are kept only while unchanged, a new
          negative is refused. Atrib_HP(0) <= Stat_HP(5) and Atrib_MP(1) <= Stat_MP(6) after the edit;
          the 49 authored Stat_HP <= 0 owners stay as they are unless that word is edited. Stat_LV(2),
          Stat_XP(3) and Stat_LP(4) change only under the relation pinned in 3a, otherwise refused.
      - [x] 3a Value-domain evidence: XP/level/LP relation (OnSkillChangedCallback, SetSkillsToLevel),
            native metadata min/max (static initializer, ms_arrSkillInfos), whether a changed Stat_HP/
            Stat_MP may be 0 (percentage division), per-index corpus ranges. Output: exact rule table
            in `notes/gameplay-skills-review.md`; no edit profile yet.
            Done (2026-10-28): `tools/check-gameplay-skills-domain.py` evaluates all 34 initializer
            calls and matches `skills::NATIVE_RANGES`; max <= 0 disables both GetSkillValue clamps;
            XP max = GetXPNext = 250*(LV+1)*(LV+2), level-up only via the setter callback.
            `skills_domain_survey`: no value above a positive max, no current > max, XP/LP all 0,
            LV 0 in 53 sets, Stat_HP <= 0 in 49, Stat_MP 0 in 2004; HP = LV*30 is not an invariant.
            Seven-rule table (changed words only; LV/XP via xp_next, LP non-negative). 454 tests
            (1 existing ignored), same 29 Clippy diagnostics, reports repeat byte-identically.
      - [x] 3b Replacement profile: common LRENT/TPLE planners apply the 3a rule table; plan-time
            unit tests for every refusal (Item owner, presence, negatives, HP/MP over max, LV/XP/LP,
            mixed edits, frozen header/version).
            Done (2026-10-28): `skills::check_skills_values` + `SavePolicy` (NPC owner without Item,
            reviewed peers, same version, only the 34 words differ); planners refuse presence and
            mixed edits and need a project snapshot. `tests/property_sets/skills.rs`: 9 accepted and
            16 refused value cases with exact reasons, authored outliers kept while unchanged but not
            carried by donors, wrapper/version/owner/presence refusals, LRENT/TPLE staged and
            installed save/restore. The final-save recheck (`SaveGuard::require_skills_policy`) is
            wired; its late-refusal fixtures are 3c. 458 tests (1 existing ignored), same 29 Clippy.
      - [x] 3c Mounted final-save guard: recheck owner class, rules and retained peers before backups/
            writes. Check: LRENT/TPLE fixture save cycles and atomic late refusals.
            Done (2026-10-28): `SavePolicy::validate` rechecks planned frames, string prefix, owner/
            ancestor envelope and the rule table. Unit fixture: 11 late changes (reverted words,
            peer/own magic, flags, position, name, hierarchy, ancestor, string meaning, STR 201,
            removed set) all refuse from the Skills policy in validate and in a real guarded
            document write, file unchanged, no backup. Frame comparison catches rule violations
            before the value recheck. 459 tests (1 existing ignored).
      - [x] 3d Corpus census: no-ops, self-derived replacements, refusals, repeat; staged save/restore;
            spec and notes update; 2.2b closes after this.
            Done (2026-10-28): `gameplay_skills_check`: 3092 exact inputs, 2715 no-ops, 2696 STR+-1
            replacements (2253 layer / 443 template), refusals: 19 Item (peer review), 2715 STR 201,
            2715 removals, 3 additions; real layer/template staged save/restore; repeat identical.
            Spec requirements, proposal and notes updated.
  - [x] 2.2c gCParty_PS (type 64, 2696 sets, versions 1/2/3, 2635 GUID refs).
    - [x] 1 Native wire/version review (OnWrite/OnRead, StaticConstructor properties, save relevance)
          and strict read-only schema; corpus inspection and exact reconstruction. No edit profile.
          Done (2026-10-28): `tools/check-gameplay-party.py` pins 27 sites (repeat identical);
          `property_sets::party` accepts the four observed layouts (2696/2696), `check_owner_proxy`
          passes for all 2635 v3 sets; `gameplay_set_survey` uses the schema; 462 tests (1 ignored),
          lib Clippy same 29; `notes/gameplay-party-review.md`. `profile` stays None.
          Findings: type 64, GetVersion 3, save relevance 2 (savegame catalogue: Object),
          IsReferencedByTemplate false. OnWrite = u16 3, party name bCString (gCPartyAdmin party at
          +0x40, empty if none), bool IsLeader, proxy of GetEntity() (vtable +0xF8) = the OWNER, not
          the leader. OnRead: v1 = u8 + u32 count + count member proxies (discarded); v0/v2 nothing;
          v>=3 name/bool/owner proxy, a nonempty name joins via gCPartyAdmin::QueryParty(name, owner),
          IsLeader=1 calls SetPartyLeaderEntity. StaticConstructor: accessor PartyName/IsLeader, then
          PartyMemberType (None/Party/Mob/Slave), Waiting, AutoRejoin, PartyArea.
          Corpus (`examples/party_survey`): 2696 NPC sets; v1 60 (only Testlevel_Stefan + Testkram_Thorsten
          templates, `01 00 01 00000000`, legacy PartyLeaderEntity property), v2 1 (`02 00`, legacy
          PartyName/IsLeader properties), v3 2635 (28 bytes: name "" , IsLeader 0, owner proxy v1 present,
          extra 0 — all point to the owner itself). Layouts: 2590 + 45 current (AutoRejoin absent).
          Values: PartyMemberType 0, Waiting/AutoRejoin false, PartyArea "" or 7 names.
          Fix: `strs.rs` walked v1 as bCString + proxy, so a transfer could remap the u8/count bytes
          as a string index; now v1 = u8 + empty count (nonempty refused), v0/v2 empty. Two synthetic
          fixtures moved to the v3 layout; survey walker unknowns 0.
          Next: step 2 (gCPartyAdmin and Script/Script_Game consumers).
    - [x] 2 Native consumers (gCPartyAdmin, Script/Script_Game users), member/leader GUID semantics,
          save/runtime coupling; owner dependencies. Split 2026-10-28 (context budget):
      - [x] 2a Import census and gCPartyAdmin semantics (QueryParty, AddToParty, SetPartyName,
            SetPartyLeaderEntity, GetNewPartyName, Invalidate, admin save).
            Done (2026-10-28, disassembly + scratch scans; pinned in 2b): only Game.dll and
            bin\Script.dll reference Party (byte scan of bin DLLs outside mods); Script.dll imports
            10 gCParty_PS methods (+ gCDialog_PS::SetPartyEnabled) behind 33 type-64 lookups in the
            PSParty wrappers and Entity::CanGoto. Script_Game imports no gCParty_PS, but 14 PSParty
            wrapper imports in 99 calls (JoinPlayerParty/Mob/Slavery: SetPartyLeader + Waiting/
            AutoRejoin/MemberType; Dismiss*: SetPartyName + same; Kill, summons, routines, follow
            states; PSDialog PartyEnabled in 9 dismiss/story calls). Game.dll: 12 type-64 lookups
            (7 gCInfo::AreConditionsFulfilled, 1 gCRuntimeInfo::PrepareExecute PartyArea, 2
            navigation, 2 inside AddToParty/SetPartyLeaderEntity).
            Admin (singleton via module lookup sub_707240): parties = pointer array at +0x18
            (data +0x20, count +0x28); party: name +8, member proxies bTObjArray +0x10 (16-byte
            entries, count +0x18), leader index +0x20. StaticConstructor empty, no OnRead/OnWrite:
            the admin has no persistent data; Invalidate/Destroy free only the pointer array.
            Parties exist only at runtime, rebuilt from each member's v3 name at load.
            QueryParty: case-sensitive name match, creates when absent and the proxy is valid,
            adds a missing member. ReleaseParty: removes the member (leader index adjusted) and
            deletes the party when empty; an invalid proxy deletes the party outright (other
            members keep their pointer; runtime effect not established). SetPartyName: no-op on
            the same name, else release old, then QueryParty for a nonempty name. AddToParty: a
            partyless owner first gets GetNewPartyName ("<entity name>_<n>", unique; "PartyAdmin_<n>"
            without an entity), then the target's own Party PS joins by name (true even if the
            target has no Party PS). SetPartyLeaderEntity: valid leader not yet a member -> the
            leader's PS sets itself leader, this PS joins the leader's party by name; member ->
            leader index; invalid -> leaves (empty name). SetEntity re-queries the bound name with
            the new owner; OnListenEntityEvent type 4 for this PS leaves the party.
      - [x] 2b `tools/check-gameplay-party-consumers.py` pin of the findings, owner-survey (NPC peers,
            Dialog PartyEnabled coupling) and the edit-policy questions for step 3.
            Done (2026-10-28): the checker pins 30 Game.dll sites (admin not persistent, Release/
            SetPartyName/AddToParty/SetPartyLeaderEntity/GetNewPartyName, SetEntity, event 4,
            leader index), lookups Game 12 / Script 33 (incl. tail-jump vtable+0x198 in
            PSParty::operator->) / Script_Game 0, gap16 = gap128, Script 17 calls to 11 imports,
            Script_Game 99 calls to 14 imports from 43 functions; repeat identical.
            `examples/party_owner_survey`: 2696 owners, all NPC (2253 layer / 443 template), 7 peer
            signatures; NPC without Party: 3 (Tideworm x2, Inferno); 1487 without Dialog;
            PartyEnabled true only Wombat (2 sets, area empty); 38 named PartyArea sets all
            PartyEnabled false, 61 legacy sets without PartyArea; PC_Hero has a stock Party set
            (4 owners, all defaults). Repeat identical, inputs unchanged.
            Questions for step 3: (a) scope = the four plain properties only (PartyMemberType,
            Waiting, AutoRejoin, PartyArea) with the class data kept byte-exact, or also the v3
            name/IsLeader (a nonempty name forms a party at every load); (b) owners = NPC only,
            PC_Hero excluded or allowed; (c) add/remove of the set (donor proxy must be rebound to
            the new owner) or replacements only, as for Skills.
    - [x] 3 Edit policy chosen with the user, then planners, mounted final-save guards and corpus census.
          Policy (user 2026-10-28): (a) replacements of the four plain properties only
          (PartyMemberType, Waiting, AutoRejoin, PartyArea); class data (name/IsLeader/owner
          proxy) byte-exact; editing the v3 name is a possible later separate task; (b) NPC owners
          including PC_Hero; (c) replacements only, add/remove refused (recommended by the agent:
          3 NPC lack Party, a moved set needs owner-proxy rebinding, scripts expect the set),
          confirmed by the user 2026-10-28. Split like Skills 3a-3d:
      - [x] 3a Value domain (enum 0..6, bool raw bytes, PartyArea string incl. empty) and edit
            rule table; legacy v1/v2 layouts refused for edits.
            Done (2026-10-28): `tools/check-gameplay-party-domain.py` pins 12 sites (repeat
            identical): setters are plain stores (type +0x28, Waiting +0x30, AutoRejoin +0x31,
            PartyArea +0x38) without range checks; gCRuntimeInfo::PrepareExecute refuses an NPC
            info (IS_2_Running_NotAllowedPartyArea) when a nonempty PartyArea does not contain the
            NPC; eCAreaAdmin::IsInAreaWithProperty = box test + case-sensitive name match.
            `examples/party_domain_survey` (repeat identical, inputs unchanged): 143
            eCArea_StringProperty_PS sets, 57 area names; all 38 named PartyArea values match
            exactly; raw PartyMemberType `c9 00` + u32 0 (2696), Waiting/AutoRejoin `00`.
            Rule table for 3b:
            R1 owner has gCNPC_PS (PC_Hero included), otherwise refused;
            R2 class version 3 with one of the two current property lists; v1/v2 refused;
               AutoRejoin only where present (no property insertion);
            R3 class data byte-exact, owner proxy = owner before and after;
            R4 PartyMemberType 0..6, enum container header unchanged;
            R5 Waiting/AutoRejoin raw byte 0 or 1;
            R6 PartyArea empty or an exact eCArea_StringProperty_PS name of the mounted corpus
               (case-only matches refused); a new string-table entry is allowed;
            R7 replacements of these four properties only; set add/remove, other properties and
               mixed edits with other classes refused (as Skills).
            Not established: gameplay of a non-None member type without a party/leader, and of a
            named PartyArea (the NPC talks only inside that area).
      - [x] 3b Narrow replacement profile + final-save hook, integration tests.
            Done (2026-10-28): `party::check_party_values` (R2–R5) and `party::SavePolicy` (R1, R6, R7;
            PartyArea checked against `references::Index::area_property_names` at plan time in
            bind_owner and again at final save); profile `Some(false)`, project snapshot required.
            The v3 owner proxy rebinds donor-self -> recipient through `rebind_sites`, then the
            class data must equal the recipient's. Noncanonical bools are refused already at donor
            decode. Tests: `tests/property_sets/party.rs` (11 accepted / 7 refused values, wrappers,
            presence, mixed, owners, snapshot, layer+template staged save/restore) and a unit test
            for legacy/property-list refusals; 466 passed (1 ignored), lib Clippy same 29.
            Not covered yet: a donor from another NPC (rebind path) and late final-save refusals (3c).
      - [x] 3c Late-refusal fixtures for the final save.
            Done (2026-10-28): unit fixture `party_final_policy_rechecks_frames_rules_and_merged_project_areas`
            (TPLE owner + separate areas template): R6 refuses at bind_owner and again in validate
            when the area is missing; 13 late owner changes (reverted values, peer/own magic, flags,
            position, name, hierarchy, ancestor, string meaning, member type 7, case-only "camp",
            IsLeader 1, removed set) refuse in validate and in a real guarded write; the planned
            owner bytes merged with an areas edit that drops "Camp" or deletes the areas file refuse
            with the PartyArea reason (frames unchanged, only the area recheck catches it). Files
            unchanged, no backup. 467 tests (1 ignored), lib Clippy same 29.
      - [x] 3d Corpus census (no-op/replacement/refusal), real layer/template staged save/restore,
            spec/proposal/notes update; close 2.2c.
            Done (2026-10-28): `gameplay_party_check`: 3092 exact inputs, 2696 owners (2253 layer /
            443 template) all exact no-ops; 2635 Waiting flips and 666 layer PartyArea replacements
            to real area names accepted (only that property differs, reparse exact); refusals: 61
            legacy, 2635 member type 7, 2635 unknown area, 2696 removals, 3 additions; real layer
            and template staged save/restore; repeat identical
            (`build/tests/gameplay-party-development/step3/`). Spec requirements, proposal and notes
            updated. 2.2c closed as an offline profile; no runtime party or save claim.
  - [x] 2.2d gCScriptRoutine_PS (type 36, 2708 sets, 25 properties).
        Done (2026-10-28): steps 1–3; narrow current-list NPC Routine replacements, final-save
        guards and full mounted census/repeat. Offline profile only; runtime AI/save compatibility open.
        Split 2026-10-28 like 2.2c:
    - [x] 1 Native wire/version review (OnWrite/OnRead, StaticConstructor, save relevance/Native
          savegame payload) and strict read-only schema; corpus inspection. No edit profile.
          Done 2026-10-28: `tools/check-gameplay-routine.py` pins type/version/relevance, the u16-only
          wire, the 23-property registration order and the enums (gEAction and the legacy
          Action/LockDamageInterrupt are not Rev.2045 registrations); `property_sets::script_routine`
          accepts the 7 layouts, 2708/2708 corpus sets via the survey hook; notes/gameplay-routine-review.md.
          Started (2026-10-28): type 36, GetVersion 1, save relevance 1, savegame encoding Native,
          IsReferencedByTemplate false. Project OnWrite = u16 1 only; OnRead reads a u16 and
          discards it. StaticConstructor registers Routine ("The start routine script"),
          CurrentTask, TaskTime, TaskPosition, StateTime, StatePosition, CommandTime,
          LockAIInterrupt, LockAIResult, AIDelay, LastTask, CurrentState, CurrentBreakBlock,
          AniState, FallbackAniState, ActionString, ActionTarget, AmbientAction, AIMode, LastAIMode,
          EndAttackTimestamp, HitDirection, RoutineChanged (gEAniState/gEAmbientAction/gEAIMode/
          gEHitDirection enums); most are runtime AI state.
          Corpus (`gameplay_set_survey gCScriptRoutine_PS` ->
          `build/tests/gameplay-routine-development/gameplay-set-survey.json`): 2708 sets (2261 layer /
          447 template), one header, class data `01 00` in all, 7 property layouts: current 23-field
          list 1869; without EndAttackTimestamp 709 / 59 (no RoutineChanged) / 8 (RoutineChanged as
          bTPropertyContainer<bool>); legacy with Action (gEAction 24) 61 + 1 + 1 (the last has
          LockDamageInterrupt). Values: everything stock (strings "", ints/floats 0, AniState 2,
          enums 0, ActionTarget none) except Routine (eCScriptProxyScript: ContinueRoutine 2607,
          12 Rtn_* names 101, none 2), ActionString "None" 4, LockAIResult true 20. Owners: 2699 NPC,
          9 other (system/sky owners with Clock/GameScript/SectorPersistence).
    - [x] 2 Native consumers (Routine start/script lookup, runtime state fields), owner survey.
          Done (2026-10-28): `tools/check-gameplay-routine-consumers.py` pins 37 sites: default
          ContinueRoutine (+0x20), GameReset on project/save load keeps Routine and zeroes runtime
          fields, DetectDailyRoutineTask calls Routine only when IsScriptValid (unregistered = silent
          no-op), QueryScript = trimmed case-sensitive lookup in the Script table, LoadScriptDLL
          descriptor order. ScriptInit census of Script_Game: AIState 246 / AIFunction 304 /
          AICallback 79 / Script 1238 (30 Rtn_*), names unique. Corpus `Rtn_Titan` (1 set) is not
          registered. Daily routines are gCNavigation_PS `Routines`; dialog SetRoutine changes those
          and sets RoutineChanged. Lookups Game 56 / Script 105 / Script_Game 0; Script.dll writes
          Routine only via PSRoutine::SetRoutine. `examples/routine_owner_survey`: 2708 owners (2699
          NPC, 9 non-NPC without Navigation), PC_Hero Rtn_Player. Evidence:
          `build/tests/gameplay-routine-development/step2/`, notes/gameplay-routine-review.md.
          Questions for step 3: allowed names = Script table (1238, includes non-routine scripts)
          or only ContinueRoutine + Rtn_*; owner classes (NPC only?); legacy layouts; presence.
    - [x] 3 Edit policy chosen with the user, then planners, final-save guards and corpus census.
          Done (2026-10-28): 3a–3d below; 476 workspace tests (1 existing ignored), same 29
          library Clippy warnings, strict OpenSpec validation and byte-identical census repeat.
          Policy direction (user 2026-10-28, agent's recommendation): replacements of `Routine`
          only, to a real routine script name; all runtime AI state properties and class data stay
          byte-exact. What counts as a valid routine name (script lookup, owner classes, legacy
          layouts, presence) is decided after step 2 and confirmed with the user.
          Policy accepted by the user (2026-10-28), rules:
          R1 owner has gCNPC_PS (PC_Hero included); non-NPC owners refused.
          R2 current layouts only (Current, WithoutEndAttack, WithoutRoutineChanged,
             RoutineChangedContainer); the 63 LegacyAction/Delay/LockDamage sets refused as legacy.
          R3 only `Routine` may differ; every other property, header and class data byte-exact.
          R4 old and new value are both nonempty names from the allowed list: ContinueRoutine plus the
             30 registered Rtn_* scripts (Script_Game ScriptInit, exact case, no surrounding spaces);
             empty/absent Routine is neither filled nor cleared; other Script-table names refused.
          R5 recheck at final save (owner, layout, untouched properties, allowed list).
          A stock invalid value (Rtn_Titan) may be replaced by an allowed name, not kept as a target.
      - [x] 3a Native pin of the allowed list (generated from the registration census, not typed by
            hand) and value rules R2-R4 in the library; unit tests for accepted/refused values.
            Done (2026-10-28): `tools/check-gameplay-routine-domain.py` reuses the consumers checker's
            ScriptInit census (Game.dll/Script_Game SHA pinned, ContinueRoutine default site and
            registration, 1238 Script names without case collisions) and compares ContinueRoutine +
            the 30 sorted Rtn_* names with `script_routine::ALLOWED_ROUTINES`; `--print-rust` emits
            the constant (identical to the source); 1207 other Script-table names refused; repeat
            identical (`build/tests/gameplay-routine-development/step3/domain.json`).
            `script_routine::check_routine_values` (R2-R4): legacy layouts refused (also as no-op),
            same layout, only Routine may differ with the proxy header kept, both old and new names
            present and nonempty, new one exact in the list; old value may be unregistered
            (Rtn_Titan -> allowed accepted). Returns the new name or None for a no-op. Unit tests:
            all 31 names on the 4 current layouts accepted; Rtn_Titan, GetXPNext, case/whitespace
            variants, clear/fill/empty, header, TaskTime/LockAIResult, layout change and the 3
            legacy layouts refused. 4 script_routine tests pass, lib Clippy same 29.
      - [x] 3b Edit profile: planners for Routine replacement, owner rule R1, profile wiring.
            Done (2026-10-28): `gameplay::routine` joins `editable` (profile `Some(false)`);
            donor and recipient pass `check_script_routine_schema`; a ScriptRoutine edit must be the
            only edit and a Replace (add/remove refused). `script_routine::SavePolicy` = R2-R4 via
            `check_routine_values`, wrappers/headers byte-exact (recipient props swapped back must
            reproduce the old bytes), R1 gCNPC_PS owner without Item and all peers in the shared
            actor PEERS list (all 14 NPC signatures of the owner survey fit); project snapshot
            required; SaveGuard `require_routine_policy` binds the owner envelope and rechecks
            frames/strings/R2-R4/envelope at final save. Tests `tests/property_sets/script_routine.rs`:
            no-op and all 31 names accepted (current layout) plus the 3 other current layouts and
            Rtn_Titan -> Rtn_Titan_01; refused Rtn_Titan/GetXPNext/case/space/empty/absent targets,
            filling an absent proxy, TaskTime/LockAIResult/AniState next to a Routine change,
            layout change, legacy layout, wrapper magic, add/remove/mixed, missing snapshot, Item /
            unreviewed / non-NPC owners; layer+template staged save/restore. The generic refusal
            fixture now uses gCMapInfo_PS (still unreviewed). Crate tests 474 passed (1 ignored),
            lib Clippy same 29. Late final-save refusals are covered by 3c.
      - [x] 3c Final-save late-refusal fixtures (R5).
            Done (2026-10-28): `script_routine_final_policy_rechecks_frames_rules_owner_ancestors_and_strings`
            validates the planned state and an unused appended string; 19 late changes (reverted
            Routine, peer/own magic, flags, position, name, hierarchy, ancestor, string meaning,
            non-routine/case/empty/absent names, TaskTime, LockAIResult, class data, removed Routine,
            removed NPC and Item peer) refuse both direct validation and real guarded writes with
            a ScriptRoutine diagnostic. File unchanged, no backup; targeted test passes.
      - [x] 3d Corpus census (no-op/replacement/refusal), real layer/template staged save/restore,
            spec/proposal/notes update; close 2.2d.
            Done (2026-10-28): `gameplay_routine_check`: 3092 exact inputs, 2708 exact no-ops,
            2636 Routine changes (2218 layer / 418 template); 63 legacy and 9 non-NPC changed
            replacements refused. GetXPNext/empty/TaskTime probes (2708 each), clears (2706),
            all removals (2708) and 3 additions refused. Real LRENT/TPLE staged save/readback/
            restore; two reports identical (SHA256 57d25e973360f7c6e4d912d141fc23c3d28afff6553a57a98751023caab70975).
            Census exposed duplicate-string normalization of ActionString; scoped shared-prefix
            remap fixed it and the regression test preserves duplicate name/value indices.
            Evidence `build/tests/gameplay-routine-development/step3/`; spec/proposal/notes updated.
  - [x] 2.2e gCEffect_PS (type 76, 6898 sets, 30 peer classes).
        Done (2026-10-28): steps 1–3; accepted narrow current-list five-field replacement profile,
        fresh-library/final-state guards, full corpus repeat and staged saves. Offline only;
        sequence commands/transitive dependencies and runtime/old-save compatibility remain unproven.
        Split 2026-10-28 like the preceding gameplay sets; preserve the existing ScriptRoutine work.
    - [x] 1 Native project/save wire, version/relevance, registrations and strict read-only schema;
          mounted corpus inspection, typed no-ops and byte-identical document round trips.
          No edit profile is enabled by schema acceptance.
          Done (2026-10-28): `tools/check-gameplay-effect.py` pins type76/v1/relevance1, project
          u16-only data, separate Native Enabled bool, 15 registrations/getter offsets and enums;
          repeat identical. `effect::check_effect_schema`: 4 exact lists, all 6898 sets accepted,
          103001 exact typed no-ops and 3092 byte-identical files; survey repeat identical and
          pre-schema observations unchanged. 84 library unit tests (1 existing ignored), same
          29 Clippy warnings; `notes/gameplay-effect-review.md`. Edit profile remains None.
    - [x] 2 Native consumers/lifecycle, effective quality names, script/resource dependencies and
          owner survey; pin findings with a repeatable checker and corpus report.
          Done (2026-10-28): `check-gameplay-effect-consumers.py` pins 51 sites in five modules;
          bounded gap128/256 scan: 2 Game/20 Script lookups, 57 Script_Game calls in 21 labels.
          Main/runtime effects separate; quality fallback, target script/parent, owner StopMode
          Decay/Disable/Kill, unordered Range1 interpolation and lowercase library keys reviewed.
          `effect_owner_survey`: 6898 owners / 28 signatures, 818 exact library envelopes,
          two unresolved Effect names, 14 Parent targets, 10 StopMode Kill and 3 DecayMode Kill
          templates. Reports repeat byte-identically, inputs unchanged; Clippy no new warnings.
          Sequence commands/transitive resources/scripts remain opaque; resolution is not their
          safety proof or edit authorization. Details in `notes/gameplay-effect-review.md`.
    - [x] 3 Choose the donor/presence/value policy with the user after steps 1–2, then implement
          planners, mounted final-save guards, refusal fixtures and full operation census/repeat.
          Done (2026-10-28): 3a–3d below; 486 workspace tests (1 existing ignored), same 29
          library Clippy warnings, strict OpenSpec validation and byte-identical census repeat.
          Accepted by the user (2026-10-28): the recommended narrow profile, three effect names
          plus Offset/Enabled; current-list replacements only, reviewed retained peers, no Item/
          Projectile, TargetMode Self, absent TargetScript, DecayMode/StopMode Decay. Rule table:
          R1 only an existing current 15-field list may be replaced; presence/mixed edits refuse.
          R2 before/after TargetMode=0, TargetScript proxy absent, DecayMode=0, StopMode=0;
             reviewed LoopMode 0..2 is frozen along with Static, all ranges and UseMaxRepeats.
          R3 only Effect/EffectMedium/EffectHigh, Offset and Enabled may differ; class data,
             wrappers, property name/type/version indices and every other value stay byte-exact.
          R4 Offset is a finite f32 vector; Enabled is a canonical bool; no invented numeric cap.
          R5 a changed name is empty (native fallback/no main effect) or resolves by exact ASCII
             lowercase key in the mounted effect library, no whitespace trimming; unchanged stock
             unresolved names are retained without repair. Commands/transitive dependencies opaque.
          R6 no gCItem_PS/gCProjectile2_PS; only reviewed peer classes, all retained unchanged.
          R7 mounted snapshot required; final save rechecks frames/string meanings/owner/ancestor
             envelope/hierarchy and R1–R6, with a fresh mounted library read before backup/write.
      - [x] 3a Library name catalogue and value rules R2–R5 with unit tests; owner survey reuses parser.
            Done (2026-10-28): `effect::EffectLibrary` validates framed ASCII .xeff titles/classes,
            unique lowercase keys, counts/indices/tails; command bodies opaque. `check_effect_values`
            enforces R2–R5 including exact property metadata; 5 Effect tests pass. Production parser
            matches the independent 818-document re-encoder and previous owner report byte-for-byte
            (`owners-production-parser.json`). Profile wiring/final-save checks follow in 3b.
      - [x] 3b Replacement profile, R1/R6 owner guards and R7 final-save hook; layer/template fixtures.
            Done (2026-10-28): Effect-only Replace profile, shared-prefix string remap, R1–R6
            SavePolicy and mandatory mounted catalogue/snapshot; final frames/strings/envelope
            and fresh-library checks wired through SaveGuard. Four integration tests cover all
            five fields, empty/case-insensitive names, retained unresolved stock names, 10 frozen/
            target cases, historical lists, owners/wrappers/presence/mixed/snapshot refusals,
            duplicate indices and LRENT/TPLE staged/installed fixture save/readback/restore.
      - [x] 3c Final-save late refusals (frames/owner/strings/library), actual atomic writes and restores.
            Done (2026-10-28): unit fixture rejects 25 late changes both directly and through real
            guarded writes (planned values, peers/wrappers/metadata, owner/ancestor flags/pose/name/
            hierarchy, string meanings, modes/ranges and presence). Missing planned name or missing
            mounted library rejects installed/staged writes despite the cached catalogue; inputs
            unchanged, no backup/output. Document library writes refuse. Six Effect unit tests pass.
      - [x] 3d Full mounted operation census/repeat, real layer/template staged save/restore;
            spec/proposal/notes update and close 2.2e as an offline profile.
            Done (2026-10-28): `gameplay_effect_check`: 3092 exact sources, 6898 exact no-ops,
            6705 changed five-field replacements (6323 layer / 382 template), 193 refused
            changed owners; all 6898 unknown-name and removal probes, plus 3 additions refused.
            Each accepted result reparses; restoring only the five payloads recovers every
            original byte after string-tail truncation. Real layer/template staged save/restore;
            full repeat identical (2592 bytes, SHA256
            82f0d68058bc8c1ae9cca57871c3b4bf3a4399998cbb003fab804cc6c630fa35).
            Evidence `build/tests/gameplay-effect-development/step3/`; native reports unchanged,
            486 tests (1 ignored), lib/census/owner Clippy same 29, spec/proposal/notes current.
  - [x] 2.2f gCMapInfo_PS (103, 177 sets) and gCMap_PS (68, 12 sets, PC_Hero name refs).
        Split 2026-10-28 like the preceding gameplay sets; both classes go through each step.
    - [x] 1 Native project/save wire, version/relevance, registrations and strict read-only schemas
          (including gCMapEntry); mounted corpus inspection, typed no-ops and byte-identical
          document round trips. No edit profile is enabled by schema acceptance.
          Done (2026-10-28): `tools/check-gameplay-map.py` pins 63 sites: MapInfo type103/v1 and
          Map type68/v2 u16-only project data (Map v1 legacy list read and discarded), inherited
          save relevance 0 / IsReferencedByTemplate true, 3 + 8 registrations and accessor offsets,
          gCMapEntry bCObjectBase u16 201 codec with Entity (name proxy)/Overlay; repeat identical.
          `map::check_map_info_schema`/`check_map_schema`: one list per class, all 177 + 12 sets
          accepted, 531 + 96 typed no-ops, 3092 byte-identical files; every Marker list is one
          {PC_Hero, ""} entry. Survey repeats identical, pre-schema report unchanged apart from
          the schema counts. 90 library unit tests (1 existing ignored), same 29 Clippy warnings;
          `notes/gameplay-map-review.md`. Edit profiles remain None.
    - [x] 2 Native/GUI/script consumers (markers, PC_Hero name resolution, CanUse, Priority,
          CalcRotation, map bounds), resource/loc dependencies and owner survey; repeatable
          checker and corpus report.
          Done (2026-10-28): `check-gameplay-map-consumers.py` pins 29 sites: lookups MapInfo 7 /
          Map 36 (one SetEffectsByMode type-76 false positive excluded), 11 wrapper re-lookups,
          map GUI uses its Map result unchecked (GetInfo, Image); Script_Game 4 functions/13 calls
          incl. runtime CON_MapEdit Insert/RemoveEntity; marker names resolved at use, MapInfo
          CalcRotation read, bounds divided without a zero guard, CanUse default true.
          `map_owner_survey`: 170 FreePoint quest targets, 4 PC_Hero (one per world/template),
          3 test NPCs; Map heights all negative, no zero extent. Reports repeat identically.
          Bitmap/loc/script names are not resolved; runtime marker persistence unproven.
          Details in `notes/gameplay-map-review.md`.
    - [x] 3 Choose the donor/presence/value policy with the user after steps 1–2, then implement
          planners, mounted final-save guards, refusal fixtures and full operation census/repeat.
          Done (2026-10-29): 3a–3d below; offline profile, no runtime/old-save claim.
          Accepted by the user (2026-10-28): the recommended narrow replacement profile. Rules:
          R1 only an existing set with the reviewed list may be replaced; adding/removing either
             set (map GUI needs Map on map items, markers need MapInfo on the marked entity),
             presence and mixed edits refuse.
          R2 MapInfo: MapImage only one of the three stock names (map_overlay_target_default,
             map_marker_player, map_marker_head); ToolTip empty or an existing key of the mounted
             localisation; CalcRotation a canonical bool.
          R3 Map: Title an existing nonempty localisation key; Priority 0..=i32::MAX; CanUse an
             absent proxy or a registered script name (ScriptRoutine registration census);
             TopLeft/BottomRight finite with width > 0 and height < 0 (stock orientation).
          R4 Marker, Image, DefaultMarkerImage, property name/type/version indices, class data,
             wrappers and every other byte stay exact (markers change at runtime; no bitmap check).
          R5 owners: MapInfo on reviewed FreePoint/NPC owners, Map only on gCItem_PS map items;
             peers retained unchanged.
          R6 mounted snapshot required; final save rechecks frames/string meanings/owner/ancestor
             envelope/hierarchy and R1–R5 with fresh localisation/script lookups before backup/write.
      - [x] 3a Value rules R2–R4 with localisation/script name lookups; unit tests.
            Done (2026-10-28): `loc::LocCatalogue` reads the 17 `data/ini/loc.ini` tables through the
            VFS; keys match like native CFXTableMap::HasKey (no `:` -> every table, ToLower), only
            ASCII, no prefix form or trimming. `tools/check-gameplay-map-domain.py` pins 13 Engine/
            FFC sites and generates `map::ALLOWED_CAN_USE` = the 6 registered `CanUse_Map_*` scripts
            (narrower than any of 1238 Script names; all stock CanUse values). `check_map_info_values`
            / `check_map_values` enforce R2–R4 on changed fields; unchanged stock values retained.
            `map_value_domain`: 24214 keys, all 177 + 12 stock values inside the domains; repeats
            identical. 94 lib tests pass (1 existing ignored), property_sets 92, lib Clippy same 29.
      - [x] 3b Replacement profile, R1/R5 owner guards and R6 final-save hook; layer/template fixtures.
            Done (2026-10-28): MapInfo/Map Replace-only profile (single edit, shared-prefix string
            remap); `map::SavePolicy` checks R2–R4, byte-exact wrappers and R5 owners: MapInfo peers
            = the 20 classes of the 177 mounted owners with gCNPC_PS or gCAIHelper_FreePoint_PS, Map
            peers = the 7 classes of the 12 map items with gCItem_PS. Mounted catalogue required
            (`Index::loc_catalogue`); SaveGuard `require_map_policy` binds the owner envelope and at
            final save rechecks frames/strings/R2–R4/envelope with a freshly loaded catalogue and
            refuses a transaction that also writes `data/compiled/strings`. Tests
            `tests/property_sets/map.rs`: all fields on NPC/FreePoint/item owners, clearing ToolTip/
            CanUse, 14 value refusals, add/remove/mixed, 5 owner refusals, missing loc.ini; LRENT/TPLE
            staged and installed save/readback/restore. Generic refusal fixture now uses
            gCProjectile2_PS. 496 workspace tests (1 ignored), lib Clippy same 29.
      - [x] 3c Final-save late refusals (frames/owner/strings/lookups), actual atomic writes and restores.
            Done (2026-10-28): unit fixture `map_final_save_refuses_late_owner_changes_and_reloads_the_
            mounted_catalogue` (MapInfo on NPC, Map on item, TPLE): 17 generic late changes (reverted
            values, peer/own magic, flags, position, name, hierarchy, ancestor, string meaning, class
            data, removed set/peer, wrong/unreviewed peer, duplicate name string, set id, root flags)
            plus 6 MapInfo / 10 Map late values (refused ones and allowed-but-unplanned ones) refuse
            both direct validation and real guarded writes with the class name; file unchanged, no
            backup. A removed planned loc key, missing loc.ini or missing table refuse installed and
            staged saves although the plan's cached catalogue still approves; load errors now say
            "MapInfo/Map final save". A string-table write merged into the transaction (changed or
            unchanged) refuses. Restored state saves and restores. Map integration 4/4, lib Clippy 29.
      - [x] 3d Full mounted operation census/repeat, real layer/template staged save/restore;
            spec/proposal/notes update and close 2.2f as an offline profile.
            Done (2026-10-29): `gameplay_map_check`: 3092 exact sources; all 177 MapInfo (173 layer /
            4 template) and 12 Map (1 / 11) owners accept exact no-ops and changed all-field
            replacements; restoring only those payloads recovers every byte. 2 MapInfo / 6 Map value
            probes and removal refused per owner, 3 additions per class refused. Finding: stock
            Marker {PC_Hero} (4 owners) failed the generic donor name check even for no-ops; frozen
            gCMap_PS.Marker names are now skipped there (SavePolicy keeps Marker exact), regression
            in the 3c fixture. Real staged save/restore for layer/template of both classes; repeat
            identical (4180 bytes, SHA256 6d69512741f86f5efe1dbb33568600916f6a02b1bb7f90877478d286451cc253).
            Native reports unchanged; 497 tests (1 ignored), lib Clippy 29, census example clean.
            Evidence `build/tests/gameplay-map-development/step3/`.
  - [x] 2.2g gCProjectile2_PS (type 70, 40 sets, no class data).
        Split 2026-10-29 like the preceding gameplay sets.
    - [x] 1 Native project/save wire, version/relevance, registrations and strict read-only schema
          (including the embedded flight path objects); mounted corpus inspection, typed no-ops and
          byte-identical document round trips. No edit profile is enabled by schema acceptance.
          Done (2026-10-29): `tools/check-gameplay-projectile.py` pins 38 sites: type70/v1, OnRead/
          OnWrite without payload (empty class data), own IsReferencedByTemplate true, inherited save
          relevance 0, 15 registrations/accessors, gEFlightPathType 0/1, Ballistic 3 / Seeking 1
          properties with bCObjectBase version 201 and no class data; repeat identical.
          `projectile::check_projectile_schema`: 4 observed layouts (28 current, 2 without spinning,
          9 also without DistanceToImpact, 1 also without the sweep pair), all 40 sets accepted,
          564 typed no-ops, 3092 byte-identical files; survey repeats identical. 2 unit tests, lib
          Clippy same 29; `notes/gameplay-projectile-review.md`. Edit profile remains None.
    - [x] 2 Native consumers (Shoot/OnProcess/hit scripts, GetDependencies, flight path selection,
          sweep/pivot use), script/effect dependencies and owner survey; repeatable checker and report.
          Done (2026-10-29): `check-gameplay-projectile-consumers.py` pins 32 sites: type-70 lookups
          only in 60 Script.dll PSProjectile wrappers; Shoot shoots only for FlightPathType 0/1;
          EnableSweepTest picks sweep (SweepTestRadius) or ray; OnIntersect/OnHit scripts run only if
          registered (else accept hit / stop and deactivate); DistanceToImpact is runtime state;
          Seeking TargetEntity cleared at init; GetDependencies empty; Script_Game sets StartVelocity,
          Ballistic Gravity/VelocityLoss and DistanceToImpact at runtime. 3 stock script names
          unregistered (Fireball_Shoot/OnIntersect/OnHit). `projectile_owner_survey`: 27 item
          owners, 12 magic/Titan templates, 1 test missile; the only Seeking owner is the legacy
          Obj_EVT_Projectile_FireBall_01; one unresolved test-layer ShootEffect. Reports repeat
          identically. Details in `notes/gameplay-projectile-review.md`.
    - [x] 3 Choose the donor/presence/value policy with the user after steps 1-2, then implement
          planners, mounted final-save guards, refusal fixtures and full operation census/repeat.
          Done (2026-10-29): 3a-3d below; offline profile, no runtime/old-save claim.
          Accepted by the user (2026-10-29): the recommended narrow replacement profile. Rules:
          R1 only an existing set in a non-legacy layout (Current, WithoutSpining,
             WithoutDistanceToImpact) may be replaced; adding/removing the set, adding missing
             properties, presence and mixed edits refuse; WithoutSweepTest is legacy and refused.
          R2 editable values: StartVelocity finite > 0; PivotOffset, PivotStuckOffset and Ballistic
             VelocityLoss/DeactivationVelocity/Gravity finite; SweepTestRadius finite > 0;
             EnableSweepTest/EnableSpining canonical bools; SpiningSpeed finite vector.
          R3 ShootEffect empty or an exact-lowercase key of the mounted effect library (no trim);
             an unchanged stock unresolved name is retained without repair.
          R4 scripts absent or a registered Script name used in stock for the same role: Shoot
             {OnShoot_Base}, Intersect {OnIntersect_Arrow, OnIntersect_Base, OnIntersect_Magic},
             OnHit the 12 registered stock names; generated from the native census, not by hand.
          R5 frozen: FlightPathType (0 Ballistic), FlightPathSeeking, DistanceToImpact (runtime),
             property name/type/version indices, embedded headers, class data and wrappers.
          R6 owners: the 7 stock peer signatures, peers retained unchanged; the legacy Seeking event
             template is refused by R1/R5.
          R7 mounted snapshot required; final save rechecks frames/string meanings/owner/ancestor
             envelope/hierarchy and R1-R6 with a fresh mounted effect library before backup/write.
      - [x] 3a Native pin of the R4 script domains; value rules R1-R5 in the library; unit tests.
            Done (2026-10-29): `tools/check-gameplay-projectile-domain.py` derives per role the stock
            names registered in the Script_Game Script table (1238, exact case, no case-fold
            collisions) and compares them with generated `projectile::ALLOWED_{SHOOT,INTERSECT,HIT}_
            SCRIPTS` (1/3/12); the only refused stock names are the 3 Fireball_* scripts; `--stock`
            proves its stock lists equal the corpus. `check_projectile_values`: same non-legacy
            layout, byte-exact metadata, StartVelocity/SweepTestRadius > 0 (finiteness from the typed
            decode), Ballistic only its 3 floats (re-encode must give the new bytes), ShootEffect
            empty or `EffectLibrary::contains` (lowercase key, no trim), scripts absent or in the
            role list; FlightPathType/Seeking/DistanceToImpact frozen; unchanged stock values kept.
            `projectile_value_domain`: 40 sets, outside the domains only the legacy Seeking event
            template (layout, type 1, 3 scripts) and the test-layer MagicMissile effect. Reports
            repeat identically. 2 new unit tests (12 field acceptances x 3 layouts, 25 refusals,
            legacy no-op and layout change); 99 lib tests (1 ignored), lib Clippy same 29.
      - [x] 3b Replacement profile, R6 owner guards and R7 final-save hook; layer/template fixtures.
            Done (2026-10-29): Projectile2 Replace-only profile (single edit, shared-prefix string
            remap, schema checked for donor and recipient); `projectile::SavePolicy` checks R1-R5,
            byte-exact wrappers and R6: the owner's other sets must form one of the 7 stock
            `PEER_SIGNATURES` (generic peer list `projectile::PEERS`). Mounted effect library
            required (`Index::effect_library`); SaveGuard `require_projectile_policy` binds the owner
            envelope and at final save rechecks frames/strings/R1-R6/envelope with a freshly loaded
            library (shared with Effect policies). Tests `tests/property_sets/projectile.rs`: all
            fields on 4 owner signatures/3 layouts, clearing ShootEffect/scripts, 9 value refusals,
            layout change and legacy layout, add/remove/mixed, 4 owner refusals, missing library;
            LRENT/TPLE staged and installed save/readback/restore. The generic "not reviewed"
            removal fixture now uses gCWaterZone_PS. 504 workspace tests (1 ignored), lib Clippy 29.
      - [x] 3c Final-save late refusals (frames/owner/strings/library), actual atomic writes and restores.
            Done (2026-10-29): unit fixture `projectile_final_save_refuses_late_owner_changes_and_
            reloads_the_mounted_library` (TPLE owner {gCEffect_PS}): 31 late changes - 17 generic
            (reverted values, peer/own magic, flags, position, name, hierarchy, ancestor, string
            meaning, class data, removed set/peer, unreviewed peer, duplicate name string, set id,
            root flags, dropped properties) and 14 Projectile2 values (refused: missing effect,
            StartVelocity 0, SweepTestRadius < 0, wrong-role/unregistered scripts, FlightPathType,
            DistanceToImpact, Ballistic header rebinding; allowed-but-unplanned: PivotOffset,
            EnableSpining, SpiningSpeed, EnableSweepTest, another StartVelocity) refuse both direct
            validation and real guarded writes with the class name; file unchanged, no backup. A
            removed planned effect or a missing library refuses installed and staged saves although
            the plan's cached library still approves. The planned state saves (staged and installed)
            and restores byte-exact. 100 lib tests (1 ignored), integration 3/3, lib Clippy 29.
      - [x] 3d Full mounted operation census/repeat, real layer/template staged save/restore;
            spec/proposal/notes update and close 2.2g as an offline profile.
            Done (2026-10-29): `gameplay_projectile_check`: 3092 exact sources; all 40 owners (18 layer /
            22 template) accept exact no-ops; 39 accept a changed replacement of StartVelocity,
            pivots, EnableSweepTest, Ballistic Gravity, ShootEffect and OnHitScript, and restoring only
            those payloads recovers every byte; the legacy WithoutSweepTest template refuses.
            Unknown-effect, unregistered-script, FlightPathType and removal probes refuse per owner, 3
            additions refused. Real staged save/restore for a layer and a template; repeat identical
            (2491 bytes, SHA256 843032c51363d7f5103e85591488ddf6af5ba935e515c20ef5a08b08807b6234).
            Native step 1/2 reports unchanged; 504 tests (1 ignored), lib Clippy 29, census example
            clean. Evidence `build/tests/gameplay-projectile-development/step3/`.
  - [x] 2.2h gCWaterZone_PS (type 91, 37 layer sets, 42 refs).
        Split 2026-10-29 like the preceding gameplay sets.
    - [x] 1 Native project/save wire, version/relevance, registrations and strict read-only schema
          (including the embedded sub-zone payload); mounted corpus inspection, typed no-ops and
          byte-identical document round trips. No edit profile is enabled by schema acceptance.
          Done (2026-10-29): `tools/check-gameplay-waterzone.py` pins 41 sites: type91/v79, OnWrite
          stores and writes u16 1 (OnRead reads it unchecked into +0x58), own IsReferencedByTemplate
          false, inherited save relevance 0, 7 + 8 registrations/offsets (proxies via Set*),
          defaults wade/"water"/200, GetEmitter -> CreateEmitter; gCWaterSubZone_PS v201 with its
          own payload (CoveringPoint u8 1 + always-read u32 count); repeat identical.
          `water_zone::check_water_zone_schema`: one layout, class data `01 00`, raw sub-zone wire
          (v201, CoveringPoint u8 1), native sub-zone names; all 37 sets (layers only) accepted,
          259 typed no-ops, 3092 byte-identical files; survey repeats identical. 2 unit tests, 102
          lib tests (1 ignored), property_sets 98, lib Clippy same 29;
          `notes/gameplay-waterzone-review.md`. Edit profile remains None.
    - [x] 2 Native consumers (OnTouch/OnUntouch/OnIntersect and OnContact script, wade movement,
          EffectMaterial use, Create/Destroy/CreateEmitter, navigation admin registration,
          GetBoundary/sub-zone tests), material/template/emitter dependencies and owner survey;
          repeatable checker and report.
          Done (2026-10-29): `check-gameplay-waterzone-consumers.py` pins 56 sites: registration in
          gCNavigationAdmin on entity events 3/4; GetBoundary fixed unit box; touch handlers
          inherited; DetectWaterContact (3 Game callers + Script HasWaterContact) tests MinX..MaxZ,
          RadiusOffset/SquareRadius, -DepthRange < depth < 0 and the covering polygon, stores
          depth/LastWaterContact and runs OnContact (self = navigating entity); FaceNormal used
          only if y > 0.95. Contact zone: wade mode 11 only for UseWadeMovement == 1, melee
          HitWater uses EffectMaterial; Script.dll builds `eff_env_<EffectMaterial>_<action>_
          <size>_01`; CreateEmitter respawns Emitter from EmitterTemplate; OnTouchLava (registered)
          kills the entity. FillProperties (all sub-zone caches from CoveringPoint) is called only
          by editor-only CreateNewWaterSubZone (no callers); no GetDependencies/OnPostRead.
          `water_zone_owner_survey`: 37 layer owners {eCMesh_PS, eCIlluminated_PS} in 10 level-mesh
          layers; water 16 (15 with VFX_EMT_Water_Col_01), lava 15 (OnTouchLava, no template), fog
          6 (no wade, VFX_EMT_Col_Player_Fog_01, no `eff_env_fog_*` effects); all 21 set Emitters
          missing; 77 sub-zones (4..21 points), caches consistent with the points in all 77; one
          set without sub-zones. Reports repeat identically. Details in the review note.
    - [x] 3 Choose the donor/presence/value policy with the user after steps 1-2, then implement
          planners, mounted final-save guards, refusal fixtures and full operation census/repeat.
          Accepted by the user (2026-10-29): the recommended narrow replacement profile. Rules:
          R1 only an existing set in a layer may be replaced (single observed layout, class data
             `01 00`); adding/removing the set, template owners, presence and mixed edits refuse.
          R2 editable values: UseWadeMovement canonical bool; DepthRange finite > 0.
          R3 EffectMaterial exactly one of the stock materials {water, lava, fog} (no trim/case).
          R4 OnContact absent or the registered stock script OnTouchLava.
          R5 EmitterTemplate empty or one of the 2 stock emitter templates (VFX_EMT_Water_Col_01,
             VFX_EMT_Col_Player_Fog_01) resolved by GUID in the mounted templates.
          R6 frozen: SubZones (geometry caches derived only by editor FillProperties), Emitter
             (runtime cache; an unchanged missing target is retained), class data, property
             name/type/version indices.
          R7 owners: stock signature {eCMesh_PS, eCIlluminated_PS} unchanged; mounted snapshot
             required; final save rechecks frames/strings/owner/envelope/hierarchy and R1-R6 with
             freshly resolved emitter templates before backup/write.
      - [x] 3a Native/stock pin of the R3-R5 domains (materials, OnTouchLava registration, emitter
            template GUIDs) and value rules R1-R6 in the library; unit tests.
            Done (2026-10-29): `tools/check-gameplay-waterzone-domain.py`: OnTouchLava registered
            exactly among 1238 Script_Game Script names (no case-fold twin); `water_zone::
            ALLOWED_CONTACT_SCRIPTS` (1), `ALLOWED_MATERIALS` (fog/lava/water) and the names of
            `EMITTER_TEMPLATES` (2) equal the mounted corpus via `--stock`. `water_zone_value_domain`:
            both R5 GUIDs resolve to their named templates, no stock value outside the domains.
            `check_water_zone_values`: byte-exact metadata, DepthRange > 0, exact stock material,
            OnContact absent/OnTouchLava, EmitterTemplate empty or a stock GUID (extra 0) found by
            the caller's mounted resolver; SubZones/Emitter frozen; unchanged stock values kept.
            2 new unit tests (all fields, 19 refusals, unresolved stock template); 104 lib tests
            (1 ignored), lib Clippy same 29, examples clean; reports repeat identically.
      - [x] 3b Replacement profile, R7 owner guards and final-save hook; layer fixtures.
            Done (2026-11-02): layer-only existing-set replacement, sole edit and mandatory mounted
            context (including exact no-ops). `water_zone::SavePolicy` applies R1-R6, exact peer
            signature {eCMesh_PS, eCIlluminated_PS} and wrapper retention; SaveGuard binds the
            owner/ancestor envelope and rechecks planned frames/strings plus values against the
            final merged template graph before backup/write. Frozen missing Emitter is retained
            without generic donor rebinding. Three integration tests cover every editable field,
            clearing proxies, domain/frozen/wrapper/owner/presence/mixed/context/template refusals
            and actual staged/installed fixture saves with parse/readback and exact restore.
            512 workspace tests pass (1 ignored), lib Clippy unchanged at 29; strict OpenSpec valid.
            Evidence: `build/tests/gameplay-waterzone-development/step3/3b/`. No game data changed.
      - [x] 3c Final-save late refusals (frames/owner/strings/templates), actual atomic writes and restores.
            Done (2026-11-02): `water_zone_save_tests::water_zone_final_save_refuses_late_state_
            and_template_changes_atomically`: 30 late owner/frame/string/value/wrapper/hierarchy
            variants refuse direct validation and actual installed/staged writes. With planned
            owner bytes intact, composed template removal, GUID change and duplicate GUID also
            refuse; mounted template replacement/removal after planning refuses despite the cached
            target resolving. All 70 guarded refusals leave sources/outputs/backup state unchanged.
            Four positive installed/staged cycles (owner alone and owner plus unrelated template
            value change) save/read back and restore both documents exactly; unused appended
            strings remain accepted. 105 library + 101 property_sets tests pass (1 ignored).
            Evidence: `build/tests/gameplay-waterzone-development/step3/3c/`; fixtures only.
      - [x] 3d Full mounted operation census/repeat, real layer staged save/restore; spec/proposal/notes
            update and close 2.2h as an offline profile.
            Done (2026-11-02): `gameplay_water_zone_check` reads 3092 exact mounted documents;
            all 37 layer owners accept exact no-ops and changed replacements of all five allowed
            fields, then restoring only those payloads recovers every original byte. Seven bad-value/
            frozen-field probes plus removal refuse per owner, as do 3 layer and 3 template adds
            (302 refusals total). Real layer staged save/readback/restore succeeds. Two final-version
            runs produce identical 1477-byte reports, SHA256
            123b5c90abc67ef8dc59083a25017c0415add0983b97ead1be54d9e4ac7e43f6.
            Native wire/consumer/domain reports equal their earlier baselines byte-for-byte;
            release example and targeted Clippy pass (same 29 library warnings, no example warnings).
            Evidence: `build/tests/gameplay-waterzone-development/step3/3d/`. 2.2h closes as an offline
            replacement profile; no installed-game change, water runtime or old-save result.
  - [x] 2.2i System owners: gCClock_PS, gCGameScript_PS, gCSectorPersistence_PS (5 sets each).
    - [x] 1 Native project/save wire, versions/registrations and strict read-only schemas;
          full mounted owner/typed no-op census and byte-identical document round trips.
          Done (2026-11-02): `check-gameplay-system-owners.py` pins 62 byte/import sites plus
          vtable slots, 15 native registrations/accessor offsets; Clock v74/u16 74 (Native save
          7 u32 + float), GameScript v1/u16 1 (empty Native save), Persistence v1 array/Object
          save. Exported Clock trigger accessors are not registered fields. Strict read-only
          `system_owner::check_system_owner_schema` accepts all 15 sets on the five World_MCP
          owners: 75 typed no-ops, 349 persistence entries, 3092 exact documents; native and
          `system_owner_survey` reports repeat byte-identically. Persistence reuses the existing
          registry decoder; generic donor refusal and all three disabled edit profiles remain.
          108 library tests + 11 persistence registry tests pass (1 ignored); Clippy retains 29
          previous library warnings, no new diagnostics. Evidence:
          `build/tests/gameplay-system-owners-development/step1/`; review note added.
    - [x] 2 Native consumers/lifecycle and world-owner dependencies; reconcile SectorPersistence
          with its existing registry policy, and repeatable owner/domain evidence.
          Done (2026-11-02): `check-gameplay-system-consumers.py` pins 64 native sites and bounded
          128/256-byte lookup scans (Clock 14 Game/41 Script; GameScript 5 Game; Persistence 6
          Game), with six reviewed false matches excluded explicitly. MCP construction/clock
          notifications/processor/weather/session/quest dependencies and seven registered lifecycle
          scripts reviewed. Five system layers bind uniquely to their worlds, three peer signatures.
          Fresh owners/native consumer/activation reports repeat exactly; registry audit is identical
          to the earlier baseline: 776 documents, no gaps, 349 exact no-op encodes, 6 accepted dry
          plans and 2 existing guard refusals. No plans applied; evidence in
          `build/tests/gameplay-system-owners-development/step2/` and the review note.
    - [x] 3 Choose the edit/presence policy with the user after steps 1-2, then implement approved
          operations, final-save guards, refusal fixtures and a full mounted operation census.
          Accepted by the user (2026-11-02): only initial Clock Hour (0..23), Minute/Second
          (0..59) on a reviewed world-bound World_MCP. Counters, Year/Day, Factor, class data,
          metadata/wrappers and peers stay exact; generic GameScript/Persistence edits and set
          presence/template/mixed edits refuse. Persistence uses existing registry operations.
          Full rules R1-R7: `notes/gameplay-system-owners-review.md`; no runtime or old-save claim.
      - [x] 3a Clock value rules and refusal tests; no edit profile enabled yet.
            Done (2026-11-02): `system_owner::check_clock_values` requires the exact Clock schema,
            final Hour 0..23 and Minute/Second 0..59, byte-exact property metadata and all frozen
            values. Unchanged counters/Year/Day/Factor are retained without restricting them to
            observed stock values. Two unit tests cover boundaries, frozen fields, signed-bit/
            non-stock Factor preservation, duplicate metadata indices and wrong classes. Mounted
            `clock_value_domain`: 3092 exact documents, all five Clock no-ops, 15 accepted time
            tuples and 55 expected refusals; repeat identical. 110 library tests pass (1 ignored),
            Clippy same 29, no new example diagnostics. Evidence: `step3/3a/` under the system-owner
            development directory. Planner/profile and world/final-save guards remain step 3b.
      - [x] 3b Clock replacement profile, registry/world-owner binding and final-save guards;
            layer fixtures with actual staged/installed save/readback/restore.
            Done (2026-11-02): enabled Clock-only existing layer replacement, including guarded
            no-ops, three reviewed peer signatures and R2/R3 values/metadata/wrappers. Full mounted
            reference scope required; cached ClockRegistry captures registry baselines/mounts and
            checks a unique selected SysDyn binding and World_MCP within that world (same names
            in other worlds allowed). Final save rechecks frames/strings/owner/ancestor plus the
            composed registry, including staged virtual sources. Persistence is retained through
            its strict reader only; its generic donor/edit refusal remains. Four integration tests
            cover all signatures/fields, values/wrappers/presence/template/mixed/context/owner
            refusals, installed/staged save/readback/restore, stale registry and composed detach
            refusal; comment-only registry composition saves/restores both files exactly.
            110 lib + 105 property_sets + 142 registry tests pass (1 ignored); Clippy same 29.
            Evidence: `build/tests/gameplay-system-owners-development/step3/3b/`.
      - [x] 3c Atomic late-owner/registry/strings/dependency refusal fixtures, including composed saves.
            Done (2026-11-02): four final-save tests cover 117 actual installed/staged refusals:
            72 late owner/frame/string/value changes, 30 composed registry/MCP changes, one
            duplicate staged virtual source and 14 fresh disk/mount changes. All refuse before
            backup/write with an exact filesystem snapshot. Six positive save/readback/restore
            cycles cover Clock alone, comments and an independent world. New SysDyn-sector probes
            found lost case in new registry document names: staging now retains native spelling
            separately from normalized reference keys, and Clock composes the final spelling map.
            114 lib + 105 property_sets + 142 registry tests pass (1 ignored), Clippy same 29.
            Evidence: `build/tests/gameplay-system-owners-development/step3/3c/`; fixtures only.
      - [x] 3d Full mounted Clock operation census/repeat; verify GameScript/Persistence remain
            refused, update specs/notes and close 2.2i as the accepted offline profile.
            Done (2026-11-02): `gameplay_clock_check` reads 3092 exact mounted documents. All five
            Clock owners accept exact no-ops, combined/per-field time changes and both boundaries;
            restoring only changed payloads recovers every original byte. Five real layers save,
            parse/read back and restore in staging per run; 108 expected refusals include frozen/
            invalid fields, presence/mixed/context and generic GameScript/Persistence routes.
            Nonempty retained billboard data found in the main world is now preserved opaquely,
            with property validation and exact peer-frame checks; generic donors remain refused.
            Another regression proves revealed PAK sector spelling controls the SysDyn role.
            Final reports repeat exactly (3532 bytes, SHA256
            98f93caace2fc8b5950d09d98b555f1aa47c767138f1758a4caa85107c824707).
            Native/consumer/owner reports match prior baselines; value domains remain identical
            (scope flag renamed after planner enablement). 363 tests pass (1 ignored), Clippy
            same 29; strict OpenSpec valid. Evidence: `step3/3d/` under the system-owner directory.
            2.2i closes as an authored-time offline profile; no installed-game/runtime/old-save claim.
  - [x] 2.2j Legacy gCFocus_PS (35 sets, no native ID): read-only schema, no edit profile.
        Done (2026-11-02): strict v44 read-only header/ordered 80-field/class-data schema;
        unknown enum u32 bits remain raw, no native ID or edit profile added. All 35 owners
        are in one Testlevel layer; 3092 documents round-trip exactly, 2800 typed no-ops,
        111 generic edit refusals (exact/changed replacement, removal and layer/template adds).
        Five native module hashes checked; class and three old enum identifiers absent in
        those images. Native and 34046-byte corpus reports repeat identically (verification
        hashes in `build/tests/gameplay-legacy-focus-development/verification.json`). 118 lib +
        105 property_sets tests pass (1 ignored); Clippy same 29. No installed-game/runtime claim.
- [x] 2.3 Physics classes (collider/rigid body sets; native scale limits from `notes/geometry-placement.md`).
      Done for the reviewed editor profiles. Defer the experimental construction and broader
      presence work in 2.3d to the long-term backlog by user decision on 2026-12-01.
  - [x] 2.3a eCCollisionShape_PS and nested eCCollisionShape.
        Done (2026-11-04): reviewed schemas/lifecycle and accepted flag-only layer profile,
        with atomic guards and full repeatable corpus/staged restore evidence; geometry/presence
        and template edits remain refused. Details: notes/physics-collider-review.md.
    - [x] 1 Native wire/registrations and strict read-only schemas; full mounted layout/typed
          no-op census and byte-identical document round trips, repeatable native/corpus evidence.
          Done (2026-11-02): type 14, PS v63/shape v74, 23 registrations and 76 native sites;
          Native save writes only version/Group/three flags, distinct from project shape data.
          Strict schemas accept three PS and two shape lists, preserving the old climb-target
          field without aliases; exported AdaptToAABB/AdaptScale are not registered properties.
          3092 exact documents, all 20228 PS / 21387 shapes, 482295 typed no-ops. Three raw
          negative-infinite box extents in one Testlevel shape retain exact bits and are diagnosed.
          Reports repeat byte-identically (survey 9001 bytes, SHA256
          2d5ac7a7aa5deba54d049bb99f531bb079bcf2b735abf1634778a61e5f5524cc).
          121 lib + 105 property_sets tests pass (1 ignored), Clippy same 29; no new example
          diagnostics. Evidence: `build/tests/physics-collider-development/step1/`;
          `notes/physics-collider-review.md`. Generic collider editing remains disabled.
    - [x] 2 Native consumers/lifecycle, owner/resource/bounds/scale/adaptation dependencies.
          Include the raw invalid-extent case and the unobserved older shape-reader branches;
          current-only schema acceptance is not proof of safe geometric/presence edits.
          Done (2026-11-02): stable gap128/256 scan has 68 type14 candidates (32 Engine / 11 Game /
          25 Script), 33 pinned native sites and seven lifecycle slots. Native creator-dependent
          IsClimbable, !IsUnique template sharing, cached Movement peer, notification side effects,
          bounds/override and scaled-triangle refusal reviewed with explicit CFG limits.
          Full 3092-document owner/resource census: 70 signatures, 5917 body peers; 18264 unique /
          614 absent / 58 missing layer creators; 4590 valid cooked kind/indices, one missing test
          resource, one scaled triangle and one nonuniform owner. Reports repeat identically;
          evidence `physics-collider-development/step2/`, details/proposed narrow policy in the
          review note. No edit profile enabled; phase 3 choice pending.
    - [x] 3 Choose edit/presence policy after review, then implement accepted operations with
          final-save guards, atomic refusal fixtures and mounted operation/save/restore census.
          Done (2026-11-04): accepted existing IsClimbable-only profile, steps 3a-3d complete;
          full repeatable mounted operation and staged restore evidence below. No presence edits.
          Accepted by the user (2026-11-02): only existing IsClimbable bool on a reviewed layer
          instance with a checked creator. Freeze shapes, every other flag/resource, owner/peers,
          poses/bounds and wrappers; template/presence/mixed edits and anomalous cases stay read-only.
          Rules: `notes/physics-collider-review.md` proposed narrow profile is now accepted.
      - [x] 3a Value/frozen-wire rules and refusal fixtures; mounted value-only census/repeat.
            Done (2026-11-02): check_collider_values permits only canonical existing IsClimbable,
            freezes all other values/metadata and the whole nested wire. Missing flag and nonfinite
            raw shapes refuse. Two extra unit tests; 123 library tests pass (1 ignored), Clippy 29.
            Value-only census: 3092 exact documents, 20192 no-ops/toggles, 35 missing-field and one
            nonfinite refusal; 141010 frozen-field, 20192 bad-bool and 20192 shape-change refusals.
            Reports repeat exactly (416 bytes; SHA256
            1b61ed50fcd5957de64c5b6c371d1ce2dcd59d308a84dad800ece1dc379a80b6).
            Evidence: physics-collider-development/step3/3a. Owner/resource eligibility is 3b.
      - [x] 3b Replacement profile, creator/geometry/resource eligibility and final-save guards;
            actual isolated installed/staged save/readback/restore fixtures.
            Done (2026-11-02): existing flag-only layer replacement; 70 reviewed peer signatures,
            unique direct collider creator, finite supported geometry/poses, cooked kind/index
            eligibility. Exact peers/wrappers/envelopes/creator frames and fresh resource/VFS guards.
            Five isolated integration tests include both flag-bearing lists, preserved save flags,
            installed/staged saves/readback/restore and stale resources; no installed-game edits.
      - [x] 3c Late owner/frame/string/creator/resource/composed-save refusals before backup/write.
            Done (2026-11-02): 102 atomic installed/staged refusals across 28 owner, 16 creator
            and seven disk/VFS changes; three resource edits refuse at the document boundary.
            Four composed positive save/readback/restore cycles preserve checked creator data
            (unused appended strings allowed) and permit an unrelated template. All 380 relevant
            tests pass (one ignored), Clippy retains 29 warnings, none in the new example.
            Evidence: physics-collider-development/step3/3b and 3c; review note covers limits.
      - [x] 3d Full mounted operation census/repeat and real layer staged save/restore; close 2.3a
            as the accepted offline profile with updated specs/notes.
            Done (2026-11-04): all 20228 owners assessed on 3092 exact inputs; 15545 layer no-ops
            and flag changes restore exact original bytes. All 101140 forbidden operations refuse;
            3391 layer / 1292 template owners remain read-only with reviewed reason totals.
            Two real-layer staged save/readback/restore cycles per run; both reports match exactly
            (11724 bytes, SHA256 807a00aaf2f33e2f0494f2a4b64c55138c065c4cec856c555e36352e9f7bbd97).
            A separate bounds audit explains all 2683 outer-AABB refusals; no policy widening.
            Immutable reference decode caches remove repeated parsing; all final-save checks remain.
            382 relevant tests pass (1 ignored), Clippy same 29. Evidence: physics-collider-development/
            step3/3d/verification.json; notes/physics-collider-review.md. No game writes/runtime claim.
  - [x] 2.3b eCRigidBody_PS: native wire/schema and mounted no-ops, consumers/owner dependencies,
        then reviewed edit/presence policy and guarded operation/save/restore evidence.
        Done (2026-11-04): steps 1–3 complete as the accepted offline ordinary Item mass profile;
        strict inspection, native/owner evidence, guarded saves, atomic refusals and repeated
        whole-corpus operations/restores. See notes/physics-rigidbody-review.md; next PhysicsScene.
    - [x] 1 Native wire, inherited registrations and strict read-only schema; mounted typed
          no-ops and exact document round trips, repeatable native/corpus evidence.
          Done (2026-11-04): type 13/v65, inherited save relevance 0, 13 own registrations plus
          PhysicsEnabled; 50 native sites. All 5917 sets (4919 layer / 998 template) validate;
          82838 typed no-ops, 3092 exact files; native/corpus reports repeat byte-identically.
          Two unit tests retain raw nonfinite/opaque state and reject 19 malformed frames.
          382 relevant tests pass (1 ignored), Clippy retains 29 warnings. Evidence:
          physics-rigidbody-development/step1; notes/physics-rigidbody-review.md. No edit profile.
    - [x] 2 Native consumers/lifecycle, body/collider/actor dependencies and owner survey.
          Done (2026-11-04): 76 bounded lookup candidates, 66 pinned byte/import sites and ten
          lifecycle/template slots. Actor caches, inventory/script flag changes and template
          clone/replacement path reviewed; interpolation caches remain byte-exact, not edit fields.
          All 5917 owners / 30 signatures on 3092 exact documents; 4866 direct creator masses
          match and 53 creators are missing. Native/owner reports repeat byte-identically;
          Clippy same 29, no example warnings. Evidence: physics-rigidbody-development/step2,
          notes/physics-rigidbody-review.md. No RigidBody edit profile or runtime result.
    - [x] 3 Choose edit/presence policy with the user after review, then implement approved
          operations with final-save guards, atomic refusal and mounted save/restore evidence.
          Done (2026-11-04): accepted R1–R7 TotalMass-only profile, steps 3a–3d complete;
          392 relevant tests (one ignored), 144 atomic refusals and repeatable full operation
          evidence with exact staged restores. No live-mass, template-patch or old-save claim.
          Accepted by the user (2026-11-04): TotalMass only on ordinary Item owners in LRENT/TPLE,
          finite old/new 0.2..300; all other values/raw state/frames/geometry retained, reviewed
          creator/resource and final-save guards. Reject actor/animation/projectile/mover,
          presence/mixed and anomalous cases. Complete accepted R1-R7 policy is in the review note.
      - [x] 3a Value/frozen-wire rules and refusal fixtures; mounted value-only census/repeat.
            Done (2026-11-04): existing mass 0.2..300 only, frozen 13 values/raw bytes/metadata,
            ordinary body flags and physics/AI-state gate. Four targeted tests pass. All 5917
            sets assessed on 3092 exact inputs: 5653 value no-ops, 22612 accepted values,
            113060 expected bad-mass/frozen/raw refusals and 264 special-state owners; repeats
            exact (327 bytes, SHA256 c2b2f6241ce93bc84a804fe0dda0e2600360a11611fc3f30a6d7d122e42d27f2).
            Evidence: physics-rigidbody-development/step3/3a. Owner/resource eligibility remains 3b.
      - [x] 3b Existing-set replacement profile for layer/template Item owners, creator/geometry/
            resource binding and final-save guards; isolated installed/staged save/restore fixtures.
            Done (2026-11-04): 13 source-pinned ordinary Item peer signatures; exact source/creator
            frames, schema/value rules, unit template pose and supported collider/resource guards.
            Template/layer mass saves with primitive/cooked fixtures cover eight installed/staged
            readback/restore cycles, source/state refusals and no implicit save-flag/timestamp edits.
            Three API fixtures pass; evidence physics-rigidbody-development/step3/3b and 3c.
      - [x] 3c Atomic late owner/frame/string/creator/resource and composed-save refusal fixtures.
            Done (2026-11-04): 144 atomic refusals (48 layer / 40 template / 28 creator / 28 disk),
            comparing the complete isolated filesystem including backup/output absence. Eight
            positive composed/appended-string save/restore cycles pass. All 392 relevant tests
            pass (1 ignored), Clippy retains 29 library warnings and no new example warnings.
            Evidence: physics-rigidbody-development/step3/3c/verification.json. A malformed
            indirect-template fixture was corrected to clear its own sets, without changing guards.
      - [x] 3d Full mounted operation census/repeat, real layer/template staged save/restore and
            unchanged inputs; update specs/proposal/notes and close the accepted offline profile.
            Done (2026-11-04): all 5917 bodies assessed on 3092 exact inputs; 2393 eligible layer
            and 503 template no-ops/mass changes, 35502 forbidden-operation refusals. Both reports
            match (4192 bytes, SHA256 9dc060a5c1e1a512906fd3ea39081e9019e7ca744fddedccbf268cc2291e0c00);
            real layer/template staged saves restored on both runs. Refusal audit explains 53
            Animation/Projectile2 Item exclusions, one nonfinite collider and six missing creators
            after geometry checks; zero ordinary-source/nonordinary-creator mismatches. Evidence:
            physics-rigidbody-development/step3/3d/verification.json; review/spec/proposal updated.
  - [x] 2.3c eCPhysicsScene_PS: native wire/schema and mounted no-ops, world-owner/lifecycle
        dependencies, then reviewed edit/presence policy and guarded operation/save/restore evidence.
        Done (2026-11-06): accepted R1–R7 gravity-only offline profile; steps 1–3 complete.
        Four real owners, exact repeated reports and staged restores. Broader presence stays 2.3d.
    - [x] 1 Native wire/registrations, strict read-only schema and refusal fixtures; full mounted
          typed no-ops and exact document round trips, repeatable native/corpus evidence.
          Done (2026-11-06): type63/v211, ten fields, u16-only class data, relevance0; 33 native
          sites. Four valid layer sets, 40 exact typed no-ops, 3092 exact documents; repeat exact.
          Two tests cover preservation and 24 malformed inputs. Evidence: physics-scene-development/
          step1; notes/physics-scene-review.md. Inspection grants no donor/edit domain.
    - [x] 2 Native consumers/lifecycle and world-owner dependencies, including existing
          world-creation environment copying; repeatable native and mounted owner evidence.
          Done (2026-11-06): one actual type63 lookup; Script candidate proven Party type64;
          26 Engine and seven cross-module sites, eight Engine/four Game lifecycle slots.
          Five uniquely registered SysDyn World_MCP owners, four scenes, no registry gaps;
          native/corpus reports repeat. Missing sets are constructed by CreateWorldMCP;
          OnPostRead applies singleton/INI configuration. 401 tests pass (one ignored),
          Clippy same 29. Existing world creation unchanged; step3 policy awaits user choice.
    - [x] 3 Choose edit/presence policy with the user after steps 1-2, then implement approved
          operations with final-save guards, atomic refusal and staged save/restore evidence.
          Done (2026-11-06): R1–R7 implemented and verified through steps 3a–3d below.
          Accepted by the user (2026-11-06): R1–R7 vertical-gravity-only profile in
          notes/physics-scene-review.md; only existing layer World_MCP GravityVector Y in
          -981..0 cm/s², frozen X/Z and nine default fields, peers/envelope/world bindings.
      - [x] 3a Value/frozen-wire rules, targeted refusal fixtures and mounted value census/repeat.
            Done (2026-11-06): canonical defaults and metadata frozen, X/Z bits retained, both
            finite Y values in -981..0. Four value/schema tests; all four stock owners accept
            no-ops/12 value probes, 76 forbidden probes refuse on 3092 exact documents; repeat exact.
            Evidence: physics-scene-development/step3/3a; no runtime claim.
      - [x] 3b Existing-scene replacement and final-save world/owner/frame guards; isolated
            installed/staged save/readback/restore fixtures.
            Done (2026-11-06): shared checked World_MCP/SysDyn registry, two reviewed source
            signatures and exact source/ancestor/peer/string frames. Four installed/staged
            save/readback/restore fixtures pass; template/presence/mixed/unbound owners refuse.
      - [x] 3c Atomic late owner/peer/string/world-registry/VFS and composed-save refusals.
            Done (2026-11-06): 95 atomic late refusals (68 owner/frame, 27 registry/VFS) in both
            save forms; six positive composed/appended-string/unrelated-document restores.
            408 relevant tests pass (one ignored), same 29 Clippy warnings, none in new examples.
            Evidence: physics-scene-development/step3/fixtures.txt and targeted-tests.txt.
      - [x] 3d Full mounted operation census/repeat, real staged saves/restores and unchanged
            inputs; update specs/notes and close only the accepted offline profile.
            Done (2026-11-06): four stock owners, four no-ops and 12 gravity probes with exact
            value restoration; 98 forbidden operations refused. Four real staged restores per
            run on 3092 unchanged inputs; repeated and final-source reports identical (407 bytes,
            SHA256 585d2ffbc4126758d562b8bd06d25a2d51cbb6ca22c1ae6c91b24506095ce5d1).
            410 relevant tests pass (one ignored), Clippy same 29; step3/verification.json.
  - **Deferred 2.3d (2026-12-01).** Continue experimental physical buildings, stock crate
        conversions and broader collider/body/scene presence work as long-term research.
        See `TODO.md` under Maybe later. Review native lifecycle, owner and resource evidence
        before enabling additional operations. Verify final saves, atomic refusals, corpus round
        trips and restore when this work resumes.
        PhysicsScene checkpoint (2026-12-01): confirm the ten defaults and the separate
        PostRead and UpdateAll paths. Two native reports repeat. Two mounted reports on
        3,092 exact documents confirm that only Testlevel_Physics lacks an authored set.
        The editor keeps scene add/remove refused. The stock runtime comparison confirms
        that the synthesized scene retains startup state. The authored scene differs on
        214 shape pairs, 140 notification flags and two sleep parameters. Both reports
        match. Continue with the remaining collider/body construction policy.
        Evidence: `build/tests/physics-scene-development/presence-20261201/`.
        Body presence checkpoint (2026-12-01): confirm the layer PostRead and template
        patch order. All five stock Testlevel door instances with differing creator dates
        acquire the body from their shared template on load. Verify the 10 kg mass and
        flag 128. Ten planner probes refuse. Two native and corpus reports match on
        3,092 exact documents. Check native actor construction for a structural candidate.
        Evidence: `build/tests/physics-rigidbody-development/presence-20261201/`.
        Actor rebuild checkpoint (2026-12-01): repeat ten live states on a temporary crate.
        Adding the body in processing range destroys the old actor. Static and Dynamic
        collider groups give different body-descriptor results. Removal outside processing
        range retains the existing actor until explicit destruction. Restore stock physics.
        Evidence: `build/tests/physics-rigidbody-development/actor-rebuild-20261201/`.
        Cold-load checkpoint (2026-12-01): repeat 20 state reads on five staged crates.
        Equal dates preserve the authored body and collider group. The Dynamic group
        needs a body to produce a dynamic actor. A stale date removes the added body
        and restores the creator's Static group. Both transactions restore the packed layer.
        Define the owner, creator and shape-filter scope before enabling editor writes.
        Evidence: `build/tests/physics-rigidbody-development/actor-cold-load-20261201/`.
        Ground-contact checkpoint (2026-12-01): repeat two cold loads and compare
        released crates with Static, Dynamic and paired box filters. The Static box
        falls through the plane. The Dynamic box lands. The pair lands and supports
        the hero. A stale creator date restores the stock body-less one-box collider.
        Evidence: `build/tests/physics-rigidbody-development/actor-shape-filters-20261201/`.
        Dedicated creator checkpoint (2026-12-01): a stale date adds a missing body
        and both collider shapes or replaces the layer's 35 kg with the creator's
        25 kg. A matching date retains the layer's presence and mass. Native ground
        reads confirm all three released pairs support the hero.
        Evidence: `build/tests/physics-rigidbody-development/actor-creator-refresh-20261201/`.
        Paired conversion checkpoint (2026-12-01): repeat forward, reverse and
        reverse-order backup restores on independent scratch installations.
        Preserve owner identity, peer frames, pose and unrelated data. Both runs
        refuse 22 changed-input and shared-creator cases before writes.
        Evidence: `build/tests/physics-rigidbody-development/actor-pair-conversion-20261201/`.
        Mounted conversion checkpoint (2026-12-01): expose the reviewed crate conversion and
        reversal as one document transaction each. Verify the active sector, mounted inputs,
        output paths, exclusive creator binding, and absence of a packed creator fallback.
        Confirm that reversal and backup restore recover the original layer and creator state.
        Four packed runs match on 3,089 documents. The run with local files checks 3,092
        documents and 776 registry entries. Each verifies eight refusals and two restores.
        Keep other collider, body, and scene construction profiles in the deferred scope.
        Evidence: `build/tests/physics-rigidbody-development/actor-mounted-conversion-20261201/`.
        Stock crate checkpoint (2026-12-01): repeat the survey on 3,092 documents and both
        navigation caches. Among 63 active placements, 31 enabled circles are cached and
        32 disabled circles are absent. Verify the inherited matrix callback, cached area
        queries and the template patch's flag filter at 23 native sites and five slots.
        Select Game_Start_Dyn records 792 and 832 from 27 rigid candidates for cold-load checks.
        Evidence: `build/tests/physics-rigidbody-development/stock-crate-scope-20261201/`.
- [x] 2.4 Navigation classes (navigation zones/paths and their refs).
      Done (2026-11-26): complete the reviewed inspection and write profiles.
      See the supported operation list in `notes/navigation-authoring-review.md`.
  - [x] 2.4a Strict read-only wire/schema review for the fourteen inventoried navigation,
        collision-circle and helper classes; native registration/version/save framing evidence,
        full mounted typed no-ops, malformed-input refusals and repeated exact round trips.
        Done (2026-11-06): 18 exact frames, 79 native registrations/accessors, 21 reader/save
        sites; 27509 accepted sets, 197802 typed no-ops and 3092 exact documents. Repeated native/
        schema reports match; two tests cover 316 malformed frames. 410 relevant tests pass
        (one ignored), Clippy same 29. Evidence: navigation-development/step1/verification.json;
        notes/navigation-review.md. Donor/geometry/cache and actor construction remain open.
  - [x] 2.4b Native consumer/lifecycle and project/owner/cache dependency review; reconcile
        existing missing-reference policies without authorizing new unresolved bindings.
        Done (2026-11-24): complete the stock cache and project dependency reviews.
        Record field roles and final transaction checks in notes/navigation-authoring-review.md.
    - [x] 2.4b1 Bounded type-lookup/import and lifecycle census for all fourteen classes;
          distinguish false constant candidates and retain explicit scan/CFG limits.
            Done (2026-11-06): 329 raw candidates, two pinned false hits, genuine split-pdata
            CanGoto lookup retained; four module hashes, 210 lifecycle slots and 308 imported
            API/wrapper sites. Most candidates are explicitly unreviewed; no exhaustive CFG claim.
            Native/candidate reports repeat exactly; navigation-development/step2/verification.json.
    - [x] 2.4b2 Mounted owner/creator/graph/reference census and native navigation-map/image
          registration, geometry-change and cache invalidation dependencies; repeat evidence.
          Done (2026-11-24): mounted census, complete stock XNAV inspection, graph input
          comparisons and session cache-selection evidence repeat on 3,092 exact documents.
          See notes/navigation-review.md for the dependency checkpoints.
      - [x] 2.4b2a Mounted owner/reference/cardinality census, native map registrations and
              compiled header checkpoint with repeated exact document/cache round trips.
              Done (2026-11-06): all 27509 sets/3092 unchanged documents, no decode gaps; 9882
              missing targets (9872 existing tolerated field observations, ten strict). Paired
              array cardinalities retained; two opaque XNAV archive round trips and native
              version6/date/six-count header verified. 75 native sites; World count differences
              retained as observations, not repaired. Three repeated reports, Clippy same29.
              Evidence step2/verification.json; notes/navigation-review.md.
      - [x] 2.4b2b Review remaining native image/graph construction, loading/filtering and
              invalidation dependencies; a PS timestamp alone does not prove cache refresh.
              Done (2026-11-24): both stock images round-trip through their final graph.
              The pipeline evidence covers compiler passes, writebacks, mounted inputs,
              notification dates, six count checks, the session bypass and the write gate.
        - [x] 2.4b2b1 Decode the XNAV v6 spatial grid and reconcile its zone/path proxies
                with the selected mounted worlds. Preserve the remaining graph bytes.
                Done (2026-11-23): eight native spans, 158 cell checks and 3,013 proxy
                occurrences resolved in their selected worlds. The one absent World path
                is the loose-only Nav_Path_Low. Both compiled files and 3,092 documents
                round-trip exactly in repeated surveys. 418 tests pass, one ignored.
                Evidence: navigation-development/step2/grid/verification.json.
        - [x] 2.4b2b2 Decode cached negative zones, collision circles and preferred paths.
                Pair metadata by position. Compare bindings with mounted and revealed layers.
                Check both caches with exact round trips and an independent archive scan.
                Done (2026-11-24): 8,160 records and 4,826 resolved area references.
                Two test layers add 46 World circles, and a loose layer hides one cached
                owner. Both caches and 3,092 documents round-trip in identical surveys.
                420 tests pass, one ignored. Evidence: navigation-development/step2/geometry/verification.json.
        - [x] 2.4b2b3 Decode zone topology and test-result writebacks. Compare ordered links
                with the cached geometry and mounted owners. Check both caches with exact
                round trips and an independent archive scan.
                Done (2026-11-24): 1,109 resolved zones, 4,771 reciprocal links. Native load
                restores cached success over two island zones' authored conflict status.
                Two exact surveys cover 3,092 documents and two caches. 422 tests pass,
                one ignored. Evidence: navigation-development/step2/zone-topology/verification.json.
        - [x] 2.4b2b4 Decode per-area circle adjacency. Check direct links against circle
                geometry and zone membership. Trace the compiler and cache writebacks.
                Verify both caches with exact round trips and an independent archive scan.
                Done (2026-11-24): 7,965 records, 3,152 groups, 6,606 reciprocal directed
                links. Every endpoint belongs to the matching area. Both cache reports repeat
                across 3,092 exact documents. 424 tests pass, one ignored. Evidence:
                navigation-development/step2/circle-clusters/verification.json.
        - [x] 2.4b2b5 Decode path network indices, test results and intersection vectors.
                Trace loader writebacks. Compare each cache path with its mounted owner and
                check both archives with exact round trips and an independent scan.
                Done (2026-11-24): all 1,204 owners resolve. Compare 7,224 vectors and find
                differences on 1,192 paths. Two authored dead-end results load as cached
                success. Both caches and 3,092 documents round-trip exactly in repeated
                surveys. 426 tests pass, one ignored. Evidence: navigation-development/step2/path-topology/verification.json.
        - [x] 2.4b2b6 Decode the ordered Interaction binding pairs and trace loader
                writebacks. Check repeated owners, empty proxies and mounted world
                correspondence with exact round trips and an independent archive scan.
                Done (2026-11-24): 6,375 rows for 2,708 distinct Interaction IDs.
                All nonempty proxies resolve and all areas occur in the selected grids.
                The loader applies pairs in order and clears six World area bindings.
                Two exact surveys cover 3,092 documents and two caches. 428 tests pass,
                one ignored. Evidence: navigation-development/step2/interaction-bindings/verification.json.
        - [x] 2.4b2b7 Decode the FreePoint and NavOffset test-result arrays. Trace
                the loader writes and compare cached results with the mounted sets.
                Check exact round trips and an independent scan of both caches.
                Done (2026-11-24): all 2,409 owners resolve. The loader restores 172
                differing results, including three raw FreePoint results of 15.
                Two exact surveys cover 3,092 documents and both caches. 430 tests
                pass, one ignored. Evidence: navigation-development/step2/helper-test-results/verification.json.
        - [x] 2.4b2b8 Decode the three terminal area graph arrays. Verify owner-node
                incidence, reciprocal weighted edges, and correspondence with the
                grid and mounted areas. Check exact round trips and an independent scan.
                Done (2026-11-24): 2,313 areas match the grids and mounted worlds.
                All 2,408 nodes have both owners and 8,072 directed edges have exact
                reverses. Both XNAV bodies are fully consumed. Repeated surveys cover
                3,092 exact documents. 432 tests pass, one ignored. Evidence:
                navigation-development/step2/area-graph/verification.json.
        - [x] 2.4b2b9 Compare graph positions and weights with the mounted layer inputs.
                Isolate cached intersection centers, current transforms, endpoint IDs,
                path points and area cost factors. Check arithmetic with SharedBase and
                repeat the exact corpus and cache comparisons.
                Done (2026-11-24): mounted matrices reproduce all 2,408 positions
                from cached centers. Mounted factors reproduce all 8,072 weights with
                cached positions. Mounted centers change 286 positions and 918 zone
                costs on fixed incidence; two endpoint IDs differ. Compare 4,816
                native projections and 12,864 distances on 3,092 exact documents.
                All 16 XNAV tests pass. Evidence: navigation-development/step2/area-graph-inputs/verification.json.
        - [x] 2.4b2b10 Trace graph input date notifications and the session's cache
                selection and write gates. Compare mounted date maxima and header
                counts in both worlds. Verify native date arithmetic and decision cases.
                Done (2026-11-24): New Game and Load Game bypass freshness. Reader failure
                selects an in-memory build. Both cached dates match the four-class mounted
                maximum. 22 native spans, 15 slots, ten rounding checks and 21 decision
                cases pass. Two surveys cover 3,092 exact documents and both archives.
                All 16 XNAV tests pass. Evidence: navigation-development/step2/cache-freshness/verification.json.
    - [x] 2.4b3 Reconcile authored versus runtime state and final-save requirements, then
          present concrete class-specific edit/presence policy choices where needed.
          Done (2026-11-24): check 80 fields across 14 classes and 18 frames against
          27,509 sets and eight native sites. Document merged-world, creator, reference,
          script, cache and rollback checks. Evidence: navigation-development/step3/verification.json.
  - [x] 2.4c Define reviewed navigation donor/presence policies from that evidence, implement
        approved operations with final-save guards, atomic refusals and staged save/restore.
    - [x] 2.4c1 Implement the approved Guild-only replacement on ordinary mounted AIZone/NavZone
          layer owners. Check the five stock Guild encodings, exact retained values, creator and
          selected-world binding. Verify staged and installed-copy save/restore and atomic refusal.
          Done (2026-11-24): one-byte stock Testlevel edit, staged and installed-copy restore,
          and late refusals in both merge orders. Evidence: navigation-development/step4-aizone.
    - [x] 2.4c2 Review further replacements and presence changes. Prove each owner/lifecycle
          profile and any required atomic XNAV transaction before implementing it.
          Done (2026-11-26): verify 53 tests for the reviewed write profiles.
          Check staged and isolated saves, final guards and rollback. Compare
          ten staged start-point outputs with the verified fixtures. The schema
          report matches the baseline on 3,092 exact documents and 27,509 sets.
          Record supported operations in the authoring review.
          Evidence: navigation-development/step4-write-profile-review-20261126-151652/verification.json.
          NavPath geometry and placement require both world-band and local-segment
          checks. On 2026-11-25 the survey verified 2,742 vertex projections, 6,148
          segment probes and all 2,408 graph transition heights. Twenty-four height
          and priority replacements refuse, alongside the 32 geometry probes.
          Two reports on 3,092 documents and both caches match. Twenty-four tests
          pass, two ignored. Evidence: navigation-development/step4-nav-path-height.
          Endpoint intersection check (2026-11-25): all 7,224 cached vectors match
          a clipped stretch output. All 2,408 centers project to their exact graph
          positions. The layers match 2,263 vectors and contain 2,328 outside the
          reviewed outputs. All 24 direct derived-vector replacements refuse.
          Two reports on 3,092 documents match. A geometry write needs recomputed
          boundary and negative-zone distances. Evidence: navigation-development/step4-nav-path-intersections.
          Crossing replay (2026-11-25): compute the outer and negative-zone
          distances for existing bindings. All 7,224 stored vectors match.
          World checks 1,482 exclusions and gets 47 contour distances with no
          shorter cutoff. Verify a shorter cutoff on a synthetic polygon.
          Evidence: navigation-development/step4-nav-path-zone-crossings.
          Geometry preview (2026-11-25): check 64 Testlevel endpoint moves against
          grid cells, zone samples and cached circles. A 25 cm move preserves both
          bindings and changes two nodes and six weights. The 83-byte cache change
          reparses and reverses exactly. Verify a paired layer/cache save before
          enabling persistence.
          Evidence: navigation-development/step4-nav-path-edit-preview.
          Testlevel live replay (2026-11-25): the retail tester returns 0 for
          the original, edited and restored point. Both full zone IDs match in
          both runs. Twelve stock and edited native crossing distances per run
          match exactly. The probe restores the point, bridge and INI.
          Evidence: navigation-development/step4-nav-path-edit-live.
          Paired save check (2026-11-25): the mounted Testlevel layer and cache
          stage, reparse and restore together. The layer refreshes the path
          bounds and changes 86 bytes. The 83 cache bytes match the preview hash.
          Isolated installed-copy writes restore after failure of either target.
          Late save and stale restore conflicts refuse atomically.
          Evidence: navigation-development/step4-nav-path-edit-save/verification.json.
          Paired game load (2026-11-26): two reads each of stock and edited
          Testlevel match both authored points, compiled mode, network index 2
          and the six expected XNAV vectors. Both files restore in one document
          transaction. The archived sources, game saves and bridge configuration
          match the pre-test state. The retail editor gate returns false, so the
          two tester branches skip ray collection and scene blocker collection.
          Evidence: navigation-development/step4-nav-path-edit-load.
          Typed paired write (2026-11-26): serialize intersection vectors and
          transition positions by decoded record index. Recompute reciprocal
          weights from the mounted path and zone factors. Match both staged
          outputs byte for byte with the live-tested pair. Check the original
          and moved grid footprints and cached circle clearance. Five of the
          16 Testlevel paths have cached Interaction rows. The fixture binds
          the blue magic door in `Testlevel_MainRoom_Interacts.lrent#83`.
          Evidence: navigation-development/step4-nav-path-edit-typed-save.
          Shared Door bindings (2026-11-26): scan 21 loaded Door sets in each
          variant. Both owners and the blue door's XNAV Interaction row retain
          the same full path ID. The path retains the temple gate as reciprocal
          owner. Its bounds-point projection reproduces segment 0 and both
          stored factors, from 27.5285% to 28.2154%. Two reads per owner and
          variant match. Both overrides restore in one transaction. Bind the
          reviewed geometry write to the stable owner set and the recomputed
          threshold. Evidence: navigation-development/step4-nav-path-edit-door-owners/verification.json.
          Reviewed geometry write (2026-11-26): expose the exact 25 cm Testlevel
          move in the editor library. Bind 72 project documents, 659 referenced
          templates and stock XNAV. Check the blue door's Interaction binding,
          registered cell and both gate projections. Match both live-tested
          outputs. Stage and restore together. The stock check verifies
          changed-cache refusal, conflicts and rollback in an isolated tree.
          Twenty-two XNAV tests and the opt-in stock test pass.
          Evidence: navigation-development/step4-nav-path-edit-profile.
          Crossing calculation in the writer (2026-11-26): derive both centers
          and four margins from mounted polygons, path points and radii.
          Check 96 original vectors on 16 Testlevel paths. Reproduce the
          live-tested pair and restore it in one transaction. The native
          verifier pins 14 code ranges. Twenty-three XNAV tests and the
          opt-in stock test pass.
          Evidence: navigation-development/step4-nav-path-edit-crossing-writer.
          Compiled exclusions (2026-11-26): verify reciprocal zone links and
          clip to the nearest eligible contour. Match all 7,224 stock vectors
          in both caches and repeat 1,482 cylinder checks, 50 candidates and
          47 contour results. Use the compiled zone IDs for the two differing
          authored World endpoints. The synthetic clip moves the point from
          9 to 2.5 cm. The verified Testlevel pair still stages and restores.
          Twenty-four XNAV tests and the opt-in stock test pass.
          Evidence: navigation-development/step4-nav-path-exclusion-writer.
          World preview (2026-11-26): check 4,752 moves with stable registered
          cells, zone and height guards, cached circles and observed Door
          bindings. Find 1,668 candidates on 451 paths, including 374 with
          linked exclusions. Read back and reverse the cache for two paths
          in Monastery_Nav.lrent. World reports repeat, the mounted XNAV
          matches, and the Testlevel control report stays byte-identical.
          Evidence: navigation-development/step4-nav-path-edit-world-preview.
          World live replay (2026-11-26): check both Monastery paths twice.
          The native tester returns success and the same two full zone IDs before,
          during and after each move. All 48 crossing queries match the preview.
          The compiled network index, original points and six loaded vectors match
          before and after each run. The 152 loaded Door sets include no owner of
          either path.
          Evidence: navigation-development/step4-nav-path-edit-world-live.
          World paired staging (2026-11-26): plan the two exact moves by full
          property ID against the reviewed project, layer and cache snapshots.
          The layer changes 83 or 85 bytes. The caches change 86 or 82 bytes
          and match the independent preview hashes. Both pairs reparse and
          restore from one backup per move. Twenty-four XNAV tests pass.
          Evidence: navigation-development/step4-nav-path-edit-world-save.
          World paired load (2026-11-26): load stock World and both single-move
          pairs through the developer Test start. Two reads of both paths per
          load match the point vectors, compiled flag, network 1 and all six
          intersections. Both pairs restore from their document backups.
          The archives, saves, audio settings, Test start and bridge match
          their pre-test baselines. The known shutdown fault repeats in all
          three launches. Evidence: navigation-development/step4-nav-path-edit-world-load.
          Combined World save (2026-11-26): apply both reviewed moves from the
          same stock snapshot in one plan. Both outputs match the disjoint
          changes of the individual pairs, 168 bytes per file. Both paths pass
          two loaded point and XNAV reads. One document backup restores both
          files. The mounted archives, saves and test settings match stock.
          Evidence: navigation-development/step4-nav-path-edit-world-combined-save
          and navigation-development/step4-nav-path-edit-world-combined-load.
          Label family preview (2026-11-26): follow six templates to all 212
          layer owners. Check 218 unchanged callback bounds and exact in-memory
          removal and reversal across 39 unique documents. Reconcile both
          FreePoint caches and nine NPC GuardPoint references. ZS_Statistics
          teleports to three families by name. SP_Monastery is the smallest
          fixture with a single World owner. Runtime name and FreePoint lookup
          remain required for a save profile. Both reports match on 3,092 files.
          Evidence: navigation-development/step4-label-removal-preview.
          SP_Monastery paired load (2026-11-26): stage and verify the 33-byte
          layer and 39-byte template removals, then load stock and edited World.
          Four reads confirm the same name lookup, full ID, pose, cached test
          result and native test result 0 in the same zone. The edited owner
          has no Label. Restore both documents together and verify the original
          archives, saves and test settings. Evidence: navigation-development/step4-label-monastery-load.
          SP_Monastery save profile (2026-11-26): expose the guarded paired
          removal through the editor library. Verify selected World, the unique
          name and creator edge, and the original XNAV FreePoint record. The
          staged pair matches the earlier retail installation byte for byte.
          An isolated install rejects a changed cache, new mounted template and
          second creator instance, then saves and restores both files.
          Evidence: navigation-development/step4-label-monastery-writer.
          SP_Monastery Label addition (2026-11-26): add the two original frames
          from verified packed donors to the reviewed edited pair. Stage and
          install byte-identical stock files on an isolated copy, then restore
          both edited inputs. Refuse missing or changed donors and a partial
          pair. Evidence: navigation-development/step4-label-monastery-addition.
          SP_Harbour paired removal (2026-11-26): stage and install three
          frame removals in two files. Eight retail reads match both names,
          full IDs, poses, FreePoint results and zones. Restore both overrides
          and test settings. The library reproduces the loaded bytes and
          checks both creator links at plan and save time. Isolated checks
          refuse a third instance before and after planning, then verify a
          successful pair and exact restore.
          Evidence: navigation-development/step4-label-harbour-load and
          navigation-development/step4-label-harbour-writer.
          SP_Harbour Label addition (2026-11-26): take the three original
          frames from the stock archives and reconstruct both stock files.
          Stage, install and restore the pair on an isolated copy. Refuse a
          partial layer, a missing donor and a donor changed after planning.
          Evidence: navigation-development/step4-label-harbour-addition.
          SP_Don paired Label edits (2026-11-26): remove eleven frames in
          two files and match the retail pair. Forty retail reads verify
          all ten names, poses, zones and FreePoint results. On an isolated
          copy, add the original frames back from archives and restore both
          saves. Refuse an eleventh creator link before and after planning.
          Evidence: navigation-development/step4-label-don-load and
          navigation-development/step4-label-don-writer.
          Combined start-point Label edits (2026-11-26): write one layer
          and all three templates together. The four outputs match the retail
          load and all 52 reads confirm thirteen names, poses and FreePoint
          bindings. Restore all four documents together. The isolated reverse
          operation reproduces stock bytes and rejects a changed fourth donor.
          Evidence: navigation-development/step4-label-group-load and
          navigation-development/step4-label-group-writer.
          Shared SP_Start fixture (2026-11-26): check ten creator links,
          both registered layers and caches, and eleven exact local bounds
          and removal reversals. Stage and install the two layers and
          template together. Four retail loads match 40 owner reads and
          24 ordered name-list reads. SP_Start resolves per world. The
          four same-name beach points keep their script order in World.
          Restore all three overrides and test settings.
          Evidence: navigation-development/step4-label-sp-start-lookup,
          navigation-development/step4-label-sp-start-stage and
          navigation-development/step4-label-sp-start-load.
          Shared SP_Start save (2026-11-26): match all three retail-tested
          outputs. Reconstruct the exact stock files from three packed
          donors. Save and restore together on an isolated copy. Refuse an
          extra owner name, a partial removal and changes to the Testlevel
          cache, mounted project set or donor before writing.
          Evidence: navigation-development/step4-label-sp-start-writer.
          Review Hlp_Guard Label removal across its creator and instances.
          Trace NPC GuardPoint resolution and the gameplay consumers. Check
          source and target identities, the selected worlds, FreePoint cache
          bindings and the retained bytes before admitting a save profile.
          GuardPoint audit (2026-11-26): nine NPCs target nine distinct
          World owners. Five share the name Hlp_Guard. Check the full IDs
          and pose bits, 15 native spans and three calls across two registered
          scripts. The removal preview checks 21 bounds and nine exact
          reversals. Both reports on 3,092 documents match byte for byte.
          Evidence: navigation-development/step4-label-guardpoints.
          Hlp_Guard retail check (2026-11-26): compare stock and edited
          World and Testlevel. All 80 FreePoint reads and 36 NPC reads
          match the reviewed IDs, poses and navigation results. Label
          follows the edit. Restore all nine documents together and verify
          the archives and saves.
          Evidence: navigation-development/step4-label-guard-stage and
          navigation-development/step4-label-guard-load-20261126-135231.
          Hlp_Guard editor save (2026-11-26): produce the nine retail-tested
          outputs and recover the exact packed originals. Verify staged
          and installed saves and restore all nine files together. Refuse
          a partial removal, missing or changed donor, changed GuardPoint
          and changed Testlevel cache before writing.
          Evidence: navigation-development/step4-label-guard-writer.
          Hlp_Story preview (2026-11-26): review the last stock Label family.
          Verify 169 instances, 170 exact MapInfo peers and 29 reversible
          documents. Match 26 quest actor references and 35 destinations.
          Record the five World owners that share one name and the 164
          owners with unique selected names. Pin 18 native spans and repeat
          on 3,092 exact documents. Check loaded name order and quest map
          resolution on both variants before enabling a save profile.
          Evidence: navigation-development/step4-label-story-markers.
          Hlp_Story retail check (2026-11-26): compare both variants in World
          and Testlevel. Match 676 FreePoint reads, 104 quest-marker reads
          across 18 quests and four ordered reads of the five same-name
          owners. Restore all 29 files from one backup. Verify the original
          Game_Start_Dyn override byte for byte and preserve both caches.
          Evidence: navigation-development/step4-label-story-stage and
          navigation-development/step4-label-story-load-20261126-145450.
          Hlp_Story editor save (2026-11-26): match all 29 retail outputs.
          Restore the three Game_Start_Dyn frames from the packed owner
          IDs and recover the pre-edit loose bytes. Verify staged and
          isolated installed saves and rollback in both directions. Refuse
          six changed inputs, including the quest archive, a new name match,
          an altered cache and a missing or changed Game_Start_Dyn donor.
          Evidence: navigation-development/step4-label-story-writer.
      - [x] 2.4c2a Preview stock path CostFactor alternatives on both mounted XNAV archives.
            Check path owners, creator chains, endpoint bindings and reciprocal weights.
            Done (2026-11-24): 961 of 1,204 paths match; 2,883 alternatives and 1,922
            cost fields verified. Both reports repeat exactly. All 16 XNAV tests pass.
            Evidence: navigation-development/step4-path-cost/verification.json.
      - [x] 2.4c2b Save one reviewed path CostFactor edit and its reciprocal XNAV costs
            in one guarded transaction. Check staged and installed-copy readback, rollback
            after failure of either file, and stale mounted inputs.
            Done (2026-11-24): one backup for both files, both write failures roll back,
            stale save and restore refuse, and stock Testlevel stages and restores.
            All 569 targeted tests pass, including the opt-in stock check.
            Evidence: navigation-development/step4-path-cost-save.
      - [x] 2.4c2c Preview stock zone CostFactor alternatives on the mounted XNAV archives.
            Check each zone's topology, transition positions and complete reciprocal edge
            set. Verify full archive readback and reversal of the affected zone weights.
            Done (2026-11-24): 510 of 1,109 zones pass, with 1,020 alternatives and
            3,178 reciprocal cost fields per alternative. The two runs match exactly.
            All 19 targeted tests pass. Evidence: navigation-development/step4-zone-cost/verification.json.
      - [x] 2.4c2d Save one reviewed zone CostFactor edit with all reciprocal zone weights.
            Verify transition sources, complete incidence, staged and installed-copy readback,
            exact restore, and refusal when a mounted input or either destination changes.
            Done (2026-11-24): Testlevel and World staged and restored exactly with 2 and
            12 directed weight fields. Locked destinations roll back, and stale sources,
            missing reciprocal edges and changed output baselines refuse. All 736 library
            tests and both stock zone cases pass. Evidence: navigation-development/step4-zone-cost-save/verification.json.
      - [x] 2.4c2e Review the NavPath OnlyPlayerAsTarget flag. Trace native route selection,
            legacy defaults and the compiled-cache boundary. Survey mounted owners and verify
            in-memory flag readback and reversal while preserving the historical frame.
            Done (2026-11-24): four live route reads, 18 absent v42 flags, and 1,191 exact
            v43 flag reversals. The 16 restricted World paths resolve to the two attack-path
            templates. Both reports repeat on 3,092 exact documents. All 22 XNAV tests pass,
            with two stock save tests skipped. Evidence: navigation-development/step4-path-target-flag/verification.json.
      - [x] 2.4c2f Compare native route queries on a stock restricted World path. Hold the
            destination fixed and compare the player target with the same position as an
            ordinary destination. Check the original flag, its temporary reversal and
            restoration. Record the query results separately from movement and saved games.
            Done (2026-11-24): 32 native queries on the low and high stock attack paths.
            Both point controls and player-target comparisons agree. The original flag and
            installed bridge verbs DLL were restored. Evidence: navigation-development/step4-path-target-live/verification.json.
      - [x] 2.4c2g Save OnlyPlayerAsTarget on the reviewed existing World attack paths.
            Change one existing v43 boolean. Preserve all other layer fields and XNAV bytes.
            Check creator, endpoint, world and cache bindings at final save. Verify stock
            and isolated staged writes, installed-copy restoration and late refusals.
            Done (2026-11-24): all 16 stock edits change one byte, both stock layers stage
            and restore, and isolated writes and late refusals pass. All 738 library tests
            and the separate stock check pass. Evidence: navigation-development/step4-path-target-save/verification.json.
      - [x] 2.4c2h Review Label presence on mounted FreePoint owners. Trace Label's
            lifecycle and the template patch path. Compare retained peers, incoming
            references, creator profiles and compiled helper records. Verify planner
            refusals and repeat the mounted inspection without writing game data.
            Done (2026-11-24): both patch branches verified. All 212 layer Labels
            match their creators and cached FreePoints. Five plans refuse. Both surveys
            match on 3,092 exact documents. All 22 targeted XNAV tests pass.
            Evidence: navigation-development/step4-label-presence/verification.json.
      - [x] 2.4c2i Review both NavHelper link fields on mounted doors. Trace the
            native compiler's link lookup and door/path binding. Compare full IDs,
            creator values, selected worlds and compiled Interaction rows. Check
            that unreviewed link replacements and presence changes refuse. Repeat
            the mounted inspection and preserve its sources byte for byte.
            Done (2026-11-25): 178 owners, 49 compiled Interaction rows, 35 native
            checks and five refusals. Both reports match on 3,092 exact documents.
            All 24 targeted tests pass. Evidence: navigation-development/step4-nav-helper-links.
      - [x] 2.4c2j Compare live Door and NavPath bindings on stock World doors.
            Check both cross-layer markers, local markers, and missing or empty
            controls. Compare full IDs with the mounted report and query navigation
            at the marker using the compiler arguments. Repeat the observations
            and restore the installed bridge build after the test.
            Done (2026-11-25): two matching passes over 139 doors, including both
            cross-layer pairs. Found 134 bound doors, 130 reciprocal results and
            three shared paths. Restored the original bridge by hash and timestamp.
            Evidence: navigation-development/step4-nav-door-live.
      - [x] 2.4c2k Check alternate stock NavHelper markers in World. Enumerate
            mounted markers with the stock name and class. Query native path
            selection for the full set. Compare with existing door and reciprocal
            bindings, shared paths and doors using fallback. Record any candidate
            that reaches the same unique path and restore the test bridge.
            Done (2026-11-25): 222 matching native queries over 111 markers. No two
            markers reach the same path. One empty-link secret door has a same-path
            creator marker. The original bridge was restored by hash and timestamp.
            Evidence: navigation-development/step4-nav-helper-alternates.
      - [x] 2.4c2l Compare the secret door's live path segment with its creator
            marker's projection. Check the full reciprocal IDs and every loaded
            Door owner of the path. Verify the segment and both float fields at
            their exact bits, with native read-only guards and control cases.
            Done (2026-11-25): two identical passes and 152 Door sets scanned.
            The sole owner keeps segment 0 and changes both floats from 0.498190
            to 0.813015. The three controls agree and the bridge is restored.
            Evidence: navigation-development/step4-nav-door-segment.
      - [x] 2.4c2m Review AIZone Group values and script consumers. Trace room
            attitude, distinct-room perception and debug display. Compare exact
            Group strings on mounted AIZone and NPC owners. Check that Group
            replacements refuse and verify byte-identical mounted sources.
            Done (2026-11-25): 1,211 AIZones, 42 nonempty labels on 54 rooms,
            39 exact World NPC matches and five planner refusals. Two reports
            match across 3,092 exact documents and both caches. All four AIZone
            tests pass, including stock staging and restore. Evidence:
            navigation-development/step4-aizone-group.
      - [x] 2.4c2n Review AIZone SecurityLevelFunc registration and dispatch.
            Trace the native lookup, missing-script fallback and stock consumer.
            Compare every mounted proxy with the registered Script table.
            Check that callback changes refuse. Repeat the byte-identical survey.
            Done (2026-11-25): 83 registered proxies and three unresolved `SL_None`
            records. Verify 28 instruction spans, 12 helper calls and five refusals.
            Repeat on 3,092 exact documents and both caches. The Group report matches
            its baseline and three targeted tests pass. Evidence: step4-aizone-security.
      - [x] 2.4c2o Review Arena Status initialization and saved state. Trace the
            class default, script consumers and the engine's relevance-2 path.
            Inspect the mounted arena owners and verify that status and presence
            edits refuse. Repeat the byte-identical survey.
            Done (2026-11-25): 38 instruction spans, eight virtual slots and three
            script reads. Both World owners and their template start at None. Nine
            probes refuse. Reports repeat on 3,092 exact documents and both caches.
            Two navigation tests pass. Evidence: navigation-development/step4-arena-status.
      - [x] 2.4c2p Review Anchor registration and Interaction membership.
            Trace child and property-set event producers and both listeners.
            Compare direct and nested interactions in mounted layers with cache
            area rows. Check presence refusals and repeat the exact survey.
            Done (2026-11-25): 238 Anchors, 448 direct children and 1,007 area rows.
            Check 27 native spans, four listener slots, two code ranges and 12
            planner refusals. Repeat on 3,092 exact documents and both caches.
            Verify 25 tests. Evidence: navigation-development/step4-anchor-membership.
      - [x] 2.4c2q Review Anchor MaxUsers and PatrolIndex value dependencies.
            Trace capacity checks and the next-point scan. Compare mounted
            slot counts and patrol groups. Check value refusals and repeat the
            diagnostics on byte-identical sources.
            Done (2026-11-25): 25 code spans, nine differences in capacity and
            four order-dependent fallbacks across 57 Patrol points. All four
            value probes refuse. Two reports match on 3,092 exact documents and
            both caches. Five tests pass. Evidence: navigation-development/step4-anchor-values.
      - [x] 2.4c2r Review AnchorType selection and authored daily routine dependencies.
            Trace Local, Roam, Patrol and Event destination branches. Resolve working,
            relaxing and sleeping points to Anchor owners or direct Interaction children.
            Compare exact-name groups by selected world. Check value refusals on a
            mounted owner for each stock type and repeat the byte-identical survey.
            Done (2026-11-25): 31 code spans, eight direct import sites and 38
            exact-name groups. All 516 routine references resolve to 247 direct
            Interaction children under 163 Anchors in a shared selected world.
            Four replacements refuse. Both reports match on 3,092 exact documents
            and both caches. Five tests pass. Evidence: navigation-development/step4-anchor-type.
      - [x] 2.4c2s Review Navigation routine selection and saved-state restoration.
            Trace exact-name selection, index bounds, empty-list initialization and
            relevance-1 save dispatch. Compare ordered routine names and all three
            point IDs on mounted owners and saved records. Check planner refusals
            for changing the index, routine name and list order.
            Done (2026-11-25): 26 code spans, four virtual slots and 52 script calls.
            All 10,977 matches from eight saves retain their ordered lists. The saved
            index selects another routine in 68 comparisons. Four records have no
            mounted match. All three probes refuse. Reports repeat on 3,092 exact
            documents and both caches. Twelve tests pass.
            Evidence: navigation-development/step4-navigation-routines.
      - [x] 2.4c2t Review Navigation destination and area proxies.
            Identify the four save fields and the path flag. Trace post-read reset
            and native area updates. Compare authored and saved IDs and target roles.
            Check refusals for changing each proxy and the path flag.
            Done (2026-11-25): 27 code spans and GameReset. Compare 10,977 of
            10,981 saved Navigation records with mounted owners. Count 574 present
            zero current-area IDs and 23 present zero previous-area IDs. All 26
            saved path flags match resolved paths. All five probes refuse.
            Repeat on 3,092 exact documents, two caches and eight saves.
            Thirteen tests pass. Evidence: navigation-development/step4-navigation-state-proxies.
      - [x] 2.4c2u Review Navigation water callback registration and dispatch.
            Trace entry, continued contact and exit. Resolve authored names against
            the stock Script table. Retain missing fields and distinguish empty
            proxies from named ones. Check mounted planner refusals for all three fields.
            Done (2026-11-25): 44 code spans and six Script registrations.
            All 12 named proxies belong to four PC_Hero owners. The 62 legacy
            sets omit the fields and 2,630 sets have absent proxies. All six
            probes refuse. Repeat on 3,092 exact documents and both caches.
            Twelve tests pass. Evidence: navigation-development/step4-navigation-water-callbacks.
      - [x] 2.4c2v Review Navigation trail and visited-network history.
            Trace update, retention and save restore. Compare saved visited-network
            indices with the selected world's compiled navigation cache. Preserve
            legacy Trail separately and check the three mounted replacement refusals.
            Done (2026-11-25): 32 code spans and GameReset. Check 2,756 saved
            BackTrail poses and 10,796 visited records. All 10,795 World indices
            occur in its cache. EditorPlay01 has one entry and no effective cache.
            All three probes refuse. Reports repeat on 3,092 exact documents, both
            caches and eight saves. Thirty-four tests pass and two are ignored.
            Evidence: navigation-development/step4-navigation-trail-state.
      - [x] 2.4c2w Review Navigation GuideWalkMode and guided movement.
            Trace guide startup and the movement command. Verify the save frame,
            mounted values and refusal of all alternative enum members.
            Done (2026-11-25): 25 code spans, eight registrations and three
            pinned save functions. All 2,696 authored sets store Run. All 10,981
            saved v40 records omit the field. All three probes refuse. Repeat on
            3,092 exact documents, both caches and eight saves. Fifteen tests pass.
            Evidence: navigation-development/step4-navigation-guide-walk.
      - [x] 2.4c2x Review Navigation StartPosition and its restore order.
            Trace registration, script use and reset. Compare authored and saved
            vector bits and mounted owner coordinates. Check planner refusals.
            Done (2026-11-25): 35 code spans, four registrations and four save
            slots verify the read-then-clear sequence. All 2,696 authored vectors
            are zero. Check 10,981 saved vectors, 3,228 nonzero. Both probes refuse.
            Reports repeat on 3,092 exact documents, both caches and eight saves.
            Twenty-one tests pass. Evidence: navigation-development/step4-navigation-start-position.
      - [x] 2.4c2y Review the last usable Navigation position and NPC recovery.
            Trace position updates, save restore, trail seeding and recovery gates.
            Compare mounted and saved positions with their area roles. Check donor refusals.
            Done (2026-11-25): 36 code spans, GameReset and the rigid body pose slot.
            Match 2,250 of 2,253 layer vectors to owner positions. Review 10,981
            saved vectors and 189 absent area proxies. Both replacement probes refuse.
            Repeat on 3,092 exact documents and both caches. Twenty-four tests pass.
            Evidence: navigation-development/step4-navigation-last-usable-position.
      - [x] 2.4c2z Review NavOffset motion and animation-direction pairing.
            Trace target selection, area testing and Interaction links. Compare mounted
            arrays and cached helper results. Check layer and template donor refusals.
            Done (2026-11-25): 26 code spans and two cache routines. All 1,359 sets
            have paired arrays. All 140 circles have one pair. Match 1,215 of 1,247
            cached helpers to Interaction rows by full ID. All eight probes refuse.
            Repeat on 3,092 exact documents and both caches. Thirty-three tests pass,
            two ignored. Evidence: navigation-development/step4-navoffset-pairs.
      - [x] 2.4c2aa Review CollisionCircle EnabledAsObstacle registration and cached geometry.
            Trace the listener, setter, freshness check and cached object reconstruction.
            Compare mounted flags and cache records by full owner ID. Check planner refusals.
            Done (2026-11-25): 13 focused native spans and the cache selection checks.
            World has 7,888 full-ID matches, 46 enabled owners outside the cache and
            one cached circle with a zone link and no mounted owner. All three probes
            refuse. Repeat on 3,092 exact documents and both caches. Twenty-five tests
            pass, two ignored. Evidence: navigation-development/step4-circle-obstacles.
      - [x] 2.4c2ab Review CollisionCircle count, offset and radius dependencies.
            Trace count notifications and native projection. Compare paired authored
            arrays and cached geometry by full owner ID. Check replacement refusals.
            Done (2026-11-25): 16 native spans and five isolated projection cases.
            All 15,337 sets have paired arrays. Two Testlevel anvils have cached
            pairs and one authored circle. Match all 11,733 compared radii exactly.
            All 28 probes refuse. Two surveys cover 3,092 exact documents and
            both caches. Thirty-four tests pass, two ignored.
            Evidence: navigation-development/step4-circle-shapes.
      - [x] 2.4c2ac Review CollisionCircle type codes and area associations.
            Trace enum registration, compile-time association, cache restore and
            cluster use. Compare full area IDs and verify replacement refusals.
            Done (2026-11-25): 19 focused native spans, seven calls and eight
            zone-topology spans. Check 4,576 reciprocal zone associations, 55 path
            associations and 6,606 cluster links by full ID. All ten probes refuse.
            Repeat on 3,092 exact documents and both caches. Thirty-four tests pass,
            two ignored. Evidence: navigation-development/step4-circle-area-types.
      - [x] 2.4c2ad Review DynamicCollisionCircle Radius and actor state.
            Trace the authored radius, current radius and zone obstacle radius.
            Compare actor and creator bindings, inspect saved-set tags and check
            layer and template replacement refusals.
            Done (2026-11-25): 24 native spans, five inherited slots and seven calls.
            All 2,140 resolved creators agree. The 45 values of 10 cm fail the
            radius gate. Eight saves contain 179,696 set records with no type 6.
            All six probes refuse. Repeat on 3,092 exact documents and both caches.
            Forty-four tests pass, two ignored. Evidence: navigation-development/step4-dynamic-circle-radius.
      - [x] 2.4c2ae Review FreePoint test results and Interaction area bindings.
            Trace registration, compilation and runtime area use. Compare authored
            and cached results by full owner ID. Check replacement and presence refusals.
            Done (2026-11-25): 12 native spans, 1,162 cached owners and 1,828
            same-owner Interaction rows. There are 43 result changes and 10 refusals.
            Two reports on 3,092 exact documents match. Twenty-four tests pass,
            two ignored. Evidence: navigation-development/step4-free-point-results.
      - [x] 2.4c2af Review NegZone geometry and derived area associations.
            Trace stake-derived fields, world projection and compiler associations.
            Compare mounted and cached geometry and check layer and template refusals.
            Done (2026-11-25): 13 native spans, 115 exact cached polygons and
            reciprocal zone links, and 12 planner refusals. All 103 present
            authored area proxies differ from the cache, and 12 are absent.
            Two reports on 3,092 exact documents match. Twenty-four tests pass,
            two ignored. Evidence: navigation-development/step4-negative-zones.
      - [x] 2.4c2ag Review PrefPath geometry and derived area associations.
            Trace compilation, registration and runtime candidate selection. Compare
            mounted point and radius pairs, projected geometry and reciprocal cache
            links. Check field and paired-array replacement refusals.
            Done (2026-11-25): 13 native spans, 364 exact point/radius pairs across
            80 cached paths and 80 reciprocal zone links. The 64 present layer
            proxies differ from the cache. All 16 probes refuse. Two reports cover
            3,092 exact documents and both caches. Twenty-four tests pass, two ignored.
            Evidence: navigation-development/step4-preferred-paths.
      - [x] 2.4c2ah Review NavPath point/radius geometry and derived endpoint bindings.
            Trace endpoint sampling and intersection compilation. Replay samples on
            mounted paths and compare compiled grid candidates and area graph links.
            Check field and resize refusals in each observed layer/template frame.
            Done (2026-11-25): 7,224 exact native sample positions, 2,408 reciprocal
            nodes and two authored endpoint differences. All 32 probes refuse.
            Two reports cover 3,092 exact documents and both caches. Twenty-four
            tests pass, two ignored. Evidence: navigation-development/step4-nav-path-geometry.
      - [x] 2.4c2ai Review NavZone geometry, containment and height tolerances.
            Trace vertex-derived height bands, priority flags and horizontal point tests.
            Compare mounted zone geometry and graph transitions. Check layer and template
            field replacement refusals.
            Done (2026-11-25): 8,491 native vertex projections, 5,575 height probes
            and 2,408 transitions. All transitions are within their height bands.
            One World transition uses the horizontal boundary branch. All 18 edits
            refuse. Repeat on 3,092 exact documents and both caches. Twenty-five
            tests pass, two ignored. Evidence: navigation-development/step4-nav-zone-geometry.

## 3. Bounds

- [x] 3.1 Rule for removing the last bounds source of an entity.
      Done (2026-12-01): apply the reviewed independent mesh leaf fallback and keep
      the other last-source refusals. Verify save, readback, rollback and final reference
      and destination guards. See 3.1b and `notes/property-set-bounds-review.md`.
  - [x] 3.1a Native boundary-source completeness and zero-point callbacks; correct omissions
        without authorizing an empty/zero-point-only structural result. Read-only aggregate audit.
        Done (2026-12-01): check the Rev.2045 catalogue and aggregate audit again.
        Exact, empty, zero-point-only and incomplete results follow separate planning
        rules. Two reports match the baseline on 3,092 exact documents.
        Started (2026-11-06): native empty fallback is local translation +/-1, not the diagnostic
        +/-50 cube. Boundary vtable census distinguishes invalid, zero-point and unreviewed
        handlers; gCEffect origin contribution was previously ignored. Current 412-layer audit
        has 50406 non-root entities, 171 strict aggregate supersets and two non-supersets.
        No repair or last-source operation policy follows from these observations.
        Recovery (2026-11-08): the interrupted session's constant-callback fix is verified;
        four origin contributions are included, unknown/incomplete handlers stay approximate,
        and zero-point-only structural results refuse. Native/catalogue/3092-document aggregate
        reports repeat exactly. New LRENT/TPLE regression saves/reads/restores both formats
        and refuses last-mesh removal. 268 targeted tests pass (one ignored), Clippy 27 warnings.
        Evidence: property-set-bounds-development/recovery-20261108/verification.json;
        notes/property-set-bounds-review.md. Source completeness/custom handlers remain open.
    - [x] 3.1a1 Native PS inheritance and IsVisual dispatch, constant/circle boundary omissions
          and explicit incomplete-source refusals; repeated mounted audit and targeted tests.
          Done (2026-11-08): RTTI excludes ten non-PS collectors; native visual predicates,
          Arena/WaterZone/helper constants and static-circle local bounds are checked.
          All 188762 sets/70 classes and 15337 circle geometries inspected on 3092 unchanged
          documents; 9894 old/new predicate differences, 35 with conditional bounds, 1819 LOD
          owners. Three reports repeat; 273 tests pass (one ignored), Clippy 27 existing warnings.
          Evidence: property-set-bounds-development/step1/completeness/verification.json.
          LOD/owner-context results stay approximate; zero-point-only and navigation edits refuse.
    - [x] 3.1a2 Complete mesh LOD resource-chain and remaining custom-handler/owner-context
          contribution review; keep unresolved dependencies approximate and verify the corpus.
          Done (2026-12-01): verify supported resource and owner paths and refusal on
          incomplete contributions. Keep runtime snapshot results diagnostic. Pass 466
          tests with eight ignored. Evidence: property-set-bounds-development/closure-20261201.
          See the bounds review for later runtime research.
      - [x] 3.1a2a Resolve native L01 chains with matched cache/inline boundaries and final-save
            resource/absence/VFS guards; atomic fixtures, mounted audit/repeat and staged restores.
            Done (2026-11-08): 25 native sites/nine native path cases; first-gap/cap-four chains,
            cache/file agreement and fresh composed-save guards. 1819 owners/389 chains on 3092
            unchanged documents; 149 chains/153 owners expand the primary. Three reports repeat.
            296 tests pass (one ignored), 30 fixture atomic late refusals, Clippy 27 existing warnings.
            One stock layer staged restore; stock templates retain collider-adaptation refusal,
            with both template output modes covered by fixtures. Evidence: step1/lod/verification.json
            under property-set-bounds-development. Owner-context/custom-handler review stays open.
      - [x] 3.1a2b Review the nonvisual collider's attached-owner scale callback and add
            read-only layer-context inspection; native byte/arithmetic probes, malformed/scale
            fixtures and repeated exact mounted document census. Keep template/context-free
            inspection approximate and structural edit eligibility unchanged.
            Done (2026-11-08): 32 native sites and 12 bit-identical arithmetic probes; 18936
            layer/1292 template owners on 3092 unchanged documents. All 189 nonvisual layer
            contributions have unit scale and exact stored boxes; nonunit cases are fixtures.
            Repeated reports match, 283 tests pass (one ignored), Clippy same27. Evidence:
            property-set-bounds-development/step1/owner-context/verification.json.
      - [x] 3.1a2c Review short authored callbacks for AreaBox, point/static lights,
            directional/hemisphere and sky/precipitation constants, plus attached RigidBody
            suppression/origin rules. Correct billboard f32 arithmetic and reject masked
            overflow. Check native sites/arithmetic, malformed fixtures and repeated exact
            mounted callback census; retain existing structural class/owner policies.
            Done (2026-11-08): 36 native sites/nine vtables/eight bit-identical billboard
            probes; 2762 short contributions, 4919 suppressed layer bodies, 7154 billboards
            and 215 fresh Strip payloads on 3092 exact documents. Reports repeat; 289 tests
            pass (one ignored), Clippy same27. Layer/template billboard plan/readback and
            overflow refusals are fixtures. Evidence: step1/short-callbacks/verification.json
            under property-set-bounds-development. Other custom handlers remain open.
      - [x] 3.1a2d Review weather shape arithmetic and occluder/portal serialized boxes,
            native readers and mesh/world-matrix rebuild dependencies. Add read-only weather
            contributions and explicitly approximate baked-box diagnostics; malformed/history
            refusals, native probes and repeated exact mounted document census.
            Done (2026-11-08): 44 native sites/three vtables/12 bit-identical weather probes;
            all 88 weather and 380 cached spatial owners on 3092 exact documents, repeat
            identical. Shape container201 writer/read path checked; native reader ignores
            that version word. Cached boxes retain mesh-rebuild incompleteness; 124 room
            differences unrepaired. 295 tests pass (one ignored), Clippy same27. Evidence:
            property-set-bounds-development/step1/spatial-callbacks/verification.json.
      - [x] 3.1a2e Model authored NavOffset/NavZone/NegZone/NavPath/PrefPath boundary
            callbacks against strict reviewed schemas. Pin native origin/array/radius dispatch,
            preserve raw dates/unused values, refuse malformed paired geometry and keep
            navigation edits disabled. Check native arithmetic, fixtures and repeated exact corpus.
            Done (2026-11-08): 27 native sites/five vtables/12 bit-identical arithmetic probes;
            3882 contributions on 3092 exact documents, repeated reports identical. 2537 layer
            boxes match, 1232 per-set/owner differences unrepaired. Six tests include historical
            Path42/43, zeros/malformed arrays and retained-peer structural refusals for all five.
            301 tests pass (one ignored), Clippy same27. Evidence: step1/navigation-callbacks/
            verification.json under property-set-bounds-development; XNAV/task2.4 remain open.
      - [x] 3.1a2f Review Anchor's seed and runtime Interaction-list boundary dependencies,
            writer/reader and visual predicates; add strict read-only seed diagnostics that
            remain incomplete. Check native sites/arithmetic, malformed/retained-peer fixtures
            and repeated unchanged mounted corpus; do not infer a complete runtime list.
            Done (2026-11-08): 23 native sites/eight complete functions and native seed bits;
            all 238 Anchors on 3092 exact documents, reports repeat. Partial +/-300 seed
            always stays approximate; 228 stored supersets unrepaired. Three new fixtures
            plus retained-peer refusal; 304 tests pass (one ignored), Clippy same27. Evidence:
            property-set-bounds-development/step1/anchor-callback/verification.json.
      - [x] 3.1a2g Review Particle runtime/master and SpeedTree resource/cache boundary
            dependencies, strict read-only framing and diagnostics; native pins, malformed
            fixtures and repeated exact mounted document/resource census. Retain incomplete
            runtime contributions and existing structural class policies.
            Done (2026-11-08): 37 native sites/12 full function ranges/three vtables;
            strict ST01 header diagnostics, all 41 files/cache entries match. Particle curve
            legacy bytes/count framing corrected without accepting the known short v2 tail.
            5713 tree/4144 particle sets, 424796 typed no-ops on 3092 exact documents; reports
            repeat, all diagnostics stay approximate, 1058 tree-box differences unrepaired.
            309 tests pass (one ignored), Clippy same27. Evidence: step1/runtime-callbacks/
            verification.json under property-set-bounds-development; no structural expansion.
      - [x] 3.1a2h Review Animation's pose/fallback/BodyPart branches and tree billboard-mesh
            framing/resource callback. Add strict partial authored resource diagnostics without
            conflating BodyPart's helper with its virtual callback. Check native dispatch and
            arithmetic, malformed/readback/refusal fixtures and repeated exact mounted corpus.
            Done (2026-11-08): 36 native sites/11 full function ranges/three vtables/eight
            exact arithmetic probes; strict authored/MA02/BB frames, BodyPart helper kept
            separate. All 3478 frames, 13537 typed no-ops and 3092 exact documents; reports
            repeat. 111 actor files/cache entries, 32 disagreements and seven missing-inline
            observations unrepaired. 324 tests (eight geometry; one ignored), Clippy same27.
            Evidence: property-set-bounds-development/step1/animation-callbacks/verification.json.
      - [x] 3.1a2i Review Mover application-mode and LightStreaks/Vegetation cached-box
            callbacks. Add complete-frame read-only cache diagnostics with explicit runtime/
            grid-version dependencies. Check native pins, malformed/readback/refusal fixtures
            and repeated exact mounted census; preserve existing structural policies.
            Done (2026-11-08): 30 native sites/10 full ranges/three vtables/six exact Widen
            probes. 446 sets/815 Mover animations, 7567 typed no-ops on 3092 exact documents;
            16 complete caches, all 15 Vegetation owner boxes exact, one streak rebuild
            difference preserved. Reports repeat; 330 tests (eight geometry; one ignored),
            Clippy same27. Generic host mode/rebuild/grid1 results remain incomplete.
            Evidence: property-set-bounds-development/step1/special-callbacks/verification.json.
      - [x] 3.1a2j Review non-corpus Editor/DummyVisual and VegetationBrush callbacks,
            inherited dispatch, output-retention branches and owner/mode dependencies.
            Pin native evidence, repeat the mounted absence census and verify incomplete
            layer/template diagnostics and unchanged structural refusals; do not infer schemas.
            Done (2026-11-08): 40 native sites/six full ranges/six vtables; editor fallback
            +/-100 and unchanged-output branches distinguished from diagnostic +/-50.
            All six classes absent on 53073 owners/188762 sets/3092 exact documents; native
            and mounted reports repeat. Three synthetic preservation/incomplete/refusal
            regressions pass; Clippy same27. No contribution schema or structural expansion.
            Evidence: property-set-bounds-development/step1/editor-callbacks/verification.json.
      - [x] 3.1a2k Review PortalRoom/Occluder mesh-refresh state gates and authored frames;
            add read-only resource-dependency diagnostics with separate stored/mesh boxes.
            Pin native evidence, malformed/readback/refusal fixtures and repeated mounted
            comparisons; retain incomplete topology/rebuild state and structural policies.
            Done (2026-11-08): 40 native sites/seven contiguous code spans/two vtables;
            isolated native IsValid accepts all 380 stored boxes. Three strict frames,
            739 typed no-ops/3092 exact documents; 48 matching stored/file/cache boxes and
            332 Room4 missing inline/cache dependencies retained. Reports repeat exactly.
            Four new fixtures, 337 relevant tests pass (one ignored), Clippy same27.
            Evidence: property-set-bounds-development/step1/spatial-mesh/verification.json.
            BSP/cells/shape rebuilds and owner lifecycle remain incomplete; no structural expansion.
      - [x] 3.1a2l Review direct template attachment versus instance creator context for
            collider/body callbacks. Add explicit read-only template callback diagnostics;
            pin attachment/lookup/creation dependencies, malformed/context fixtures and repeat
            the mounted creator/template census with exact document round trips. Keep generic
            planning, inherited-template resolution and runtime reconstruction unchanged.
            Done (2026-11-09): 38 native sites/seven vtable slots/four code spans; all 1292
            template collider and 998 body callbacks, 5436 GUID candidates/50406 layer owners
            on 3092 exact documents. Reports repeat; 91 missing creators and 979 date
            differences retained as observations. Three fixtures; 340 tests pass (one ignored),
            Clippy same27. Evidence: step1/template-context/verification.json under
            property-set-bounds-development. Generic planners/runtime construction unchanged.
      - [x] 3.1a2m Review native template patch transfer/overlay order, owner-copy and
            creator/boundary dispatch dependencies. Expose read-only serialized creator and
            template-reference chains through the existing reference snapshot, retaining raw
            edge metadata and explicit missing/ambiguous/cyclic outcomes. Check native pins,
            graph fixtures and repeated exact mounted census; do not simulate native patching
            or expand structural/save policies.
            Done (2026-11-09): 46 native sites/15 vtable slots/four code spans; 56254 snapshot
            owners and all 89 one-hop template references on 3092 exact inputs. Native/corpus
            reports repeat; four graph fixtures include 1024-node traversal and immutable
            snapshots. 344 tests pass (one ignored), Clippy same27. Evidence:
            step1/template-patch/verification.json under property-set-bounds-development.
            Class-specific cloning/cooking and constructed bounds remain open.
      - [x] 3.1a2n Review bounded collider/nested-shape copying and runtime AABB adaptation:
            cloned shape backpointers/cache resets, tree-boundary callback inputs, buffering
            gates and live primitive dimension arithmetic. Add explicit read-only primitive
            previews with isolated native arithmetic probes, refusal fixtures and repeated
            exact mounted adaptation census. Keep resource loading/cooking and structural
            policies incomplete; never invent serialized runtime fields or rewrite outer boxes.
            Done (2026-11-09): 50 native pins/five code spans/three slots; 38 bit-identical
            arithmetic cases including explicit capsule getter hypotheses and overflow refusals.
            All 21387 shapes/3092 exact inputs have mode0; 117 hypothetical stored-box refusals
            retained. Reports repeat; four regressions, 348 tests pass (one ignored), Clippy same27.
            Evidence: step1/collider-adaptation/verification.json under property-set-bounds-development.
            Generic clone/resource/cooking/runtime prerequisites and structural rules remain open.
      - [x] 3.1a2o Review bounded collider cache/resource loading and cooking paths; add
            strict read-only CM00 inline/cache header diagnostics with separate aggregate,
            indexed SubBoundaries and cooked mesh observations. Pin native load/prefetch/
            fallback dependencies; check malformed/header fixtures and repeated unchanged
            mounted document/resource census. Do not infer native loading/cooking success,
            reconstruct runtime shapes or expand structural/save policies from header equality.
            Done (2026-11-09): 44 native pins/five code spans; 641 unchanged inline/catalogue
            header matches, separate indexed/cooked observations for 1093 meshes, 4591 shape
            requests on 3092 exact documents. Reports repeat; three new regressions, 356 tests
            pass (one ignored), Clippy same27. Evidence: step1/collider-resources/verification.json
            under property-set-bounds-development. Missing resource/header differences retained;
            native factory/load/cooking and generation SaveAs are not executed; structural profiles unchanged.
      - [x] 3.1a2p Review generic accessor Clone/CopyFrom and native object copy dispatch,
            including property filtering, full versus patch-only callbacks and collider/body
            inherited slots. Pin bytes/imports/code spans; probe only isolated SharedBase
            wrappers with synthetic types/callbacks, preserving explicit factory/runtime and
            class-specific dependency limits. Repeat reports; no Engine execution or changes
            to format writers, structural permissions or game inputs.
            Done (2026-11-09): 37 native pins/18 slots/seven code spans; 22 isolated
            SharedBase protocol cases, including inherited/patchable fields, ignored false
            callback results, distinct full/patch-only dispatch and accessor ownership.
            Reports repeat exactly; no new Rust/corpus result claimed. Evidence:
            step1/property-copy/verification.json under property-set-bounds-development.
            Concrete descriptor side effects/factories and constructed bounds remain open.
      - [x] 3.1a2q Review concrete collider/shape/rigid-body descriptor copying and factory
            initialization: registered offsets/flags, copy/bind slot implementations, actual
            CreateObject -> BindPOType -> Create/PostInitializeProperties order and raw-state
            coverage. Pin complete relevant code spans and dispatch; verify repeated static
            reports and isolated SharedBase binding probes. Keep live class allocation,
            proprietary resources, construction completeness and structural/save policies open.
            Done (2026-11-09): 152 unique native sites/70 slots/83 spans, 37 registered
            fields/fourteen notifying setters/three factories and an 86-byte raw-body default
            projection. 22 isolated SharedBase cases and repeated reports pass; generic-copy
            and collider/body wire cross-checks pass. No Engine execution or new Rust/corpus
            claim. Evidence: step1/physical-copy/verification.json under property-set-bounds-development.
      - [x] 3.1a2r Trace native template header loading, scene registration, deferred content,
            recursive patch and child creation, and owner boundary dispatch. Pin both load
            modes, registry lookup/type handling and result propagation. Repeat the static
            checks and cross-check the existing attachment and template patch evidence.
            Preserve the offline snapshot and structural policies.
            Done (2026-11-21): 112 native sites, 21 slots, 20 code spans and four type
            descriptors. Repeated reports match, and fresh patch and attachment reports equal
            the prior evidence. The shared registry ignores the lookup type argument, while
            template reference and patch callers cast the result. Child creation attaches
            before recursion. Evidence: step1/template-loading/verification.json under
            property-set-bounds-development. Runtime resources and exact constructed boxes remain open.
      - [x] 3.1a2s Model the reviewed PortalRoom mesh input to BSP construction in read-only
            diagnostics. Preserve native index order, world transform and plane arithmetic.
            Check malformed input, isolated SharedBase results and an exact repeated mounted
            census. Keep BSP splitting, portal cells and structural save policy open.
            Done (2026-11-21): 232 world positions and 116 planes from all nine available
            rooms match isolated SharedBase bit for bit. Both reports repeat on 3092 exact
            documents, and the earlier spatial observations match. 206 Rust tests pass,
            including three new regressions. Clippy retains 27 existing library warnings.
            Evidence: step1/portal-room-inputs/verification.json under property-set-bounds-development.
      - [x] 3.1a2t Preview PortalRoom root splitter selection and clipping. Pin the native
            sidedness, scoring and child input order. Test both sidedness gates, split
            ranking and numeric refusals. Compare with mounted room data and native
            arithmetic. Keep recursive nodes, bounding spheres and portal cells open.
            Done (2026-11-21): eight leaf roots and one exact stored splitter. Both
            child polygon and point counts match. Four stored plane components and four
            vertex components differ and remain untouched. Five native code spans and
            isolated SharedBase arithmetic checked, repeated reports on 3092 exact
            documents, 361 tests pass (one ignored). Evidence: step1/portal-bsp-split/
            verification.json under property-set-bounds-development.
      - [x] 3.1a2u Preview recursive PortalRoom nodes and their spheres. Preserve the
            selected polygon, ordered child lists and native sphere merge order. Check
            deeper splits and numeric refusals with fixtures. Compare all available
            room trees with isolated SharedBase arithmetic and stored nodes.
            Done (2026-11-22): 11 nodes from nine rooms match the isolated arithmetic.
            One stored sphere matches and ten differ by at most 0.0009765625 cm.
            Reports repeat on 3092 exact documents. 364 tests pass (one ignored).
            Evidence: step1/portal-bsp-tree/verification.json under property-set-bounds-development.
      - [x] 3.1a2v Inspect stored room and occluder portal links. Review native framing,
            cached target lookup, append order and historical area and box arithmetic.
            Compare isolated arithmetic and all mounted links without editing them.
            Done (2026-11-22): 1019 records, 620 unique mounted targets with reverse links,
            and 399 empty proxies. All point arithmetic matches the isolated checks.
            Two exact reports on 3092 documents. 366 tests pass (one ignored).
            Evidence: step1/portal-links/verification.json under property-set-bounds-development.
      - [x] 3.1a2w Preview an opening from an explicit frustum and a room tree. Review the
            six-plane polygon clipping, child selection, face ranking and corner arithmetic.
            Check edge cases and compare mounted room queries with isolated SharedBase math.
            Done (2026-11-22): 90 queries on nine rooms, 337 clipped fragments and 73
            openings across all six faces match the isolated arithmetic. Both reports
            repeat on 3092 exact documents. 370 tests pass (one ignored).
            Evidence: step1/portal-frustum/verification.json under property-set-bounds-development.
      - [x] 3.1a2x Preview Occluder mesh inputs before edge and shape construction. Keep
            explicit submesh index ranges, reversed triangle order, local point deduplication,
            and world vertex and normal arithmetic. Compare mounted meshes and stored arrays.
            Done (2026-11-22): isolated arithmetic matches 164 positions and 172 triangles
            in 39 occluders. Stored positions and index triples match, with 38 reordered arrays.
            Reports repeat on 3092 exact documents. 381 tests pass (one ignored).
            Evidence: step1/occluder-inputs/verification.json under property-set-bounds-development.
      - [x] 3.1a2y Preview directed Occluder edges before shape grouping. Pair reversed
            endpoints in the same submesh and preserve first match order. Refuse open
            input. Compare the preview with the reviewed native scan and replay stored
            edge records from stored triangle order and shape IDs.
            Done (2026-11-22): all 258 edges and 516 triangle indices match the linear
            scan across 39 occluders. Stored-order replay matches the serialized data.
            Both reports repeat on 3092 exact documents. 667 tests pass (one ignored).
            Evidence: step1/occluder-edges/verification.json under property-set-bounds-development.
      - [x] 3.1a2z Preview connected Occluder shape groups and the native convexity
            gate. Preserve group IDs in first-triangle order and use the reviewed plane
            arithmetic and signed tolerance. Check disconnected groups, mixed sides
            and mounted group membership with isolated SharedBase arithmetic.
            Done (2026-11-22): 172 memberships across 39 shapes match; extrema from
            2028 distances match isolated arithmetic. Both reports repeat on 3092 exact
            documents. 670 tests pass (one ignored). Evidence: step1/occluder-groups/
            verification.json under property-set-bounds-development.
      - [x] 3.1a2aa Preview the final Occluder shape arrays. Reproduce native triangle
            sorting including equal-ID ties, ordered sphere merges, shape ranges and
            the repeated edge pass. Compare mounted arrays and numeric differences.
            Done (2026-11-22): 172 ordered triangles, 258 edges and all 39 shape
            ranges match. All 39 spheres match isolated math. Sixteen stored spheres
            match bit for bit, with a maximum component difference of 0.001953125 cm.
            Both reports repeat on 3092 exact documents. 671 tests pass (one ignored).
            Evidence: step1/occluder-geometry/verification.json under property-set-bounds-development.
      - [x] 3.1a2ab Trace portal frusta from the importer marker mesh through cell
            intersection and reciprocal link dispatch. Check mounted marker buffers and
            replay the arithmetic with explicit transforms. Record the provenance
            available for stored links and preserve their bytes.
            Done (2026-11-22): 13 marker meshes, 352 vertices, and nine code spans.
            Identity and rotated/translated fixtures pass. The marker layer has only
            its root, and the mounted ASE and placement name searches return zero.
            Reports repeat on 3092 exact documents. Evidence at step1/portal-importer/
            verification.json under property-set-bounds-development.
      - [x] 3.1a2ac Preview portal marker frusta from compiled position and normal
            streams and an explicit scene transform. Compare the selected normals,
            local boxes, world planes, corners and room openings with the reviewed
            native arithmetic. Keep original placement and runtime cell registration open.
            Done (2026-11-22): 39 mounted volumes, six fixture volumes and 351 room
            queries match SharedBase bit for bit. Two runs match on 3092 exact documents.
            674 library and command-line tests pass, with one ignored. Evidence:
            step1/portal-marker-preview/verification.json under property-set-bounds-development.
      - [x] 3.1a2ad Preview occluder cell selection and room-derived reciprocal openings.
            Check the owner gate, conservative triangle test, target room cast, reversed
            winding and area against native code and the mounted portal records.
            Done (2026-11-22): 390 cell queries and 73 reciprocal openings agree with
            isolated native arithmetic. Nine archived reciprocal geometries match with
            stored area differences preserved. Reports repeat on 3092 exact documents.
            677 tests pass, with one ignored. Evidence: step1/occluder-frustum/
            verification.json under property-set-bounds-development.
      - [x] 3.1a2ae Review portal cell registration, removal and importer dispatch order.
            Replay explicit registration and intersection inputs. Compare native lifecycle
            call sites, stable removal, duplicate registrations and ordered dispatch on
            archived cell pairs. Keep historical construction order unresolved.
            Done (2026-11-22): checked 26 code spans and 22 direct calls. All 780
            archive dispatch probes and 15 fixture steps agree with the reviewed order.
            Reports repeat on 3092 exact documents. 680 tests pass, with one ignored.
            Evidence: step1/portal-registration/verification.json under property-set-bounds-development.
      - [x] 3.1a2af Compose the explicit marker transform, registered room and occluder
            selection, and ordered opening requests in a read-only preview. Check
            selection without an opening, mixed reciprocal geometry, and no-request
            cases against the reviewed native paths and repeat the mounted census.
            Done (2026-11-22): 5,616 queries across 117 mounted cases and nine fixtures
            match the independent check. Both mixed reciprocal orders match bit for bit.
            Reports repeat on 3092 exact documents. 682 tests pass, with one ignored.
            Evidence: step1/portal-marker-dispatch/verification.json under property-set-bounds-development.
      - [x] 3.1a2ag Preview one dynamic-entity parent boundary update from explicit world
            node and child boxes. Review shared-face rebuild, containment and direct parent
            growth, and root context dispatch. Compare native arithmetic and an exact repeated
            mounted census. Preserve stored extents and structural save policies.
            Done (2026-11-22): 50,818 archived inputs produce 1,945 parent rebuilds,
            48,460 retains, one direct widening and 412 context updates. All 185 sampled
            cases match the independent check, including 173 archived tree differences.
            Reports repeat on 3092 exact documents. 685 tests pass, with one ignored.
            Evidence: step1/parent-boundary/verification.json under property-set-bounds-development.
      - [x] 3.1a2ah Preview the attached dynamic node's local-to-world box and sphere update.
            Review affine and projective arithmetic and the equality/validity gate. Compare
            isolated native arithmetic and a repeated mounted census. Keep root callback state
            and structural edits outside the preview.
            Done (2026-11-22): 47,788 of 50,406 archived world boxes match bit for bit.
            All 533 samples and fixtures match isolated native arithmetic. Both reports
            repeat on 3092 exact documents. 688 tests pass, with one ignored.
            Evidence: step1/world-node/verification.json under property-set-bounds-development.
      - [x] 3.1a2ai Preview dynamic matrix-driven dependency updates. Check the root's
            explicit empty seed, descendant order and the attached node's matrix and bounds
            gates. Review local/world notification dispatch and keep the parentless direct
            boundary callback separate. Compare isolated arithmetic and a repeated mounted census.
            Done (2026-11-22): all 412 archived root trees match. The 50,406 attached cases
            include 298 matrix-only changes with identical world box bits. All 942 isolated
            checks agree. Reports repeat on 3092 exact documents. 690 tests pass, one ignored.
            Evidence: step1/matrix-dependencies/verification.json under property-set-bounds-development.
      - [x] 3.1a2aj Preview prefetch registration and sphere updates from explicit node and
            admin state. Verify archived field bindings, native dispatch and arithmetic on
            repeated mounted snapshots. Trace the separate mesh resource request.
            Done (2026-11-22): 50,818 archived inputs, 18 checked code spans and 1,611
            independent action comparisons. Reports repeat on 3092 exact documents.
            690 tests pass, one ignored. Evidence: step1/prefetch-boundary/verification.json
            under property-set-bounds-development.
      - [x] 3.1a2ak Preview mesh level selection and local bounds from explicit resource slots.
            Check distance thresholds, cache submission, zero-state slots and ordered box merges
            against native calls and repeated mounted L01 snapshots.
            Done (2026-11-22): 3,595 box comparisons and 7,293 query comparisons agree.
            State zero on the last resource changes 149 of 1,772 multi-slot owner boxes.
            Reports repeat on 3092 exact documents. 690 tests pass, one ignored. Evidence:
            step1/mesh-resource-state/verification.json under property-set-bounds-development.
      - [x] 3.1a2al Trace the callers of the parentless direct boundary callback and
            distinguish it from the matrix dependency update. Check the loader's version
            gate and repeat the mounted root census with exact document round trips.
            Done (2026-11-23): two direct entries and the legacy load path reach the
            uninitialized seed. All 412 mounted roots skip the legacy load gate and match
            the separate matrix preview. 13 native spans, eight virtual slots and eight
            tests pass. Reports repeat on 3092 exact documents. Evidence:
            step1/root-boundary/verification.json under property-set-bounds-development.
      - [x] 3.1a2am Preview mesh cache transitions from explicit open and load outcomes.
            Check request replay, hard and soft limits, load failure and eviction
            against native code. Recheck the ordered boundary on mounted headers.
            Done (2026-11-23): 18,190 transitions on 1,819 mounted owners agree.
            Eviction retains the box. Failure changes 47 single-slot and 149 multi-slot boxes.
            Reports repeat on 3,092 exact documents. Ten tests pass. Evidence:
            step1/mesh-cache-transitions/verification.json under property-set-bounds-development.
      - [x] 3.1a2an Trace mesh assignment and the constructed owner's boundary refresh.
            Preview slot replacement from explicit lookup outcomes and the dynamic local
            box from ordered callback results. Pin caller and callback order in Rev.2045.
            Repeat the mounted header replay and exact document checks.
            Done (2026-11-23): all 5,457 assignment probes and ten owner box comparisons
            agree. Reports repeat on 3,092 exact documents. 392 tests pass, one ignored.
            Evidence: step1/mesh-assignment/verification.json under property-set-bounds-development.
      - [x] 3.1a2ao Trace property-set change notifications and empty-name mesh removal.
            Check the removal and cache callback order, the remaining-listener flag,
            and the separate template-patch refresh. Replay mounted class lists with
            explicit cache input and compare any fully known remaining local bounds.
            Done (2026-11-23): 94 signatures cover 27,576 mesh owners, with ten fixtures.
            All 12,528 explicit fallback boxes agree. Reports repeat on 3,092 exact documents.
            394 tests pass, one ignored. Evidence: step1/mesh-removal/verification.json
            under property-set-bounds-development.
      Retained physical refresh (2026-11-23): preserve the raw empty shape box and replay
      collider, ordinary body and illumination callbacks for direct template and dynamic
      attachment. All 3,767 comparisons agree. The same creator shapes yield different
      boxes in 1,211 complete attachment pairs. Three scaled empty boxes produced reversed
      bounds and needed a separate propagation check. Evidence: step1/physical-boundary-refresh/verification.json
      under property-set-bounds-development.
      Scaled empty collider propagation (2026-11-23): the reversed infinities leave the
      empty aggregate intact. All three cases take the normal local fallback and write
      finite world nodes. Two root trees widen and one retains its bounds. The node setter
      writes the owner tree before the parent comparison. Evidence at
      step1/scaled-empty-collider-boundary/verification.json under property-set-bounds-development.
      Inline mesh save checkpoint (2026-11-26): bind the single-file boundary
      source to the geometry save. Check its unique mounted path and bytes
      before writing. Verify 16 late refusals and four staged or installed
      save/restore fixtures for layers and templates. Pass 434 tests. Both
      reports on 3,092 byte-exact documents match the baseline.
      Evidence: property-set-bounds-development/step1/inline-mesh-save/verification.json.
      Ordinary mesh cache checkpoint (2026-11-26): verify the cache-first
      native lookup and compare 662 names on 25,757 owners. The 661 present
      pairs match bit for bit. One mesh is absent from both sources. Bind the
      relevant cache boundary and its presence to the save. Check planning
      disagreement, late cache changes and unrelated cache updates. Pass 436
      tests. Three surveys on 3,092 exact documents and the LOD control agree.
      Evidence: property-set-bounds-development/step1/inline-mesh-cache/verification.json.
      Static mesh header checkpoint (2026-11-26): share one MS02 property-list
      check across ordinary meshes, L01 and spatial diagnostics. Refuse
      malformed, duplicate and wrong-revision headers in layer and template
      plans even when the cache matches the first box. All 440 tests pass,
      with eight ignored. Repeated ordinary and L01 control reports match
      their baselines across 3,092 exact documents. Evidence:
      property-set-bounds-development/step1/strict-inline-mesh/verification.json.
      Mesh file ranges checkpoint (2026-11-26): verify native header
      registration separately from payload loading. Require bounded object
      and payload spans before using a static mesh box. All 1,670 mounted
      meshes retain identical box bits. Seven malformed frames refuse for
      ordinary and L01 meshes in both planners. Pass 450 tests. Both reports
      match on 3,092 exact documents. Evidence:
      property-set-bounds-development/step1/mesh-file-frame/verification.json.
      Mesh runtime checkpoint (2026-11-26): load the same Testlevel owner
      with absent, ready and failed resource slots. Match 28 native box
      snapshots and three stock pending-to-ready transitions. A failed slot
      retains its cached box and contributes nothing to the mesh callback.
      Owner local, world and tree boxes remain identical for the fixture.
      Restore both asset transactions. Continue with owner refresh and
      remaining callback contexts. Evidence:
      property-set-bounds-development/step1/mesh-runtime/verification.json.
      Attached owner refresh checkpoint (2026-11-26): run `UpdateBoundary`
      twice on the Testlevel church with absent, failed and loaded slots.
      Match all five boxes against the Rust previews. The loaded mesh widens
      the owner and root to +/-2,400 cm in X. The other two outcomes retain
      their local and world boxes while rebuilding one rounded tree endpoint.
      Ten hierarchy tests pass and both asset transactions restore their inputs.
      Evidence: property-set-bounds-development/step1/mesh-owner-refresh/verification.json.
      Dynamic ancestor chain checkpoint (2026-11-27): replay sibling-order rebuilds,
      direct parent widening and root context writes with stable callback inputs.
      Both mounted passes match 52,835 tree and sphere writes across 50,818 starting
      objects on 3,092 exact documents. The 77-slot notification census identifies
      collider adaptation as the active override. Pass 444 tests, with eight ignored.
      Evidence: property-set-bounds-development/step1/parent-boundary-chain/verification.json.
      Live collider checkpoint (2026-11-27): verify immediate box adaptation in two
      Testlevel_Plane runs. Match eight active half-extent reads and four mode-0 holds.
      Measure a maximum local center difference of 3.12e-7 m. Match the Rust source
      and setter previews to SharedBase and pass 445 tests, with eight ignored.
      Queued execution remains open. Evidence: step1/collider-live-adaptation/verification.json
      under property-set-bounds-development.
      Queued collider probe prepared (2026-11-27): build bridge 0.9.31 and verify
      the existing native report. Resume with the silent Testlevel_Plane run.
      Check the live shape before and after one request and both pair orders.
      Evidence: step1/collider-queued-adaptation/build.txt under property-set-bounds-development.
      Queued collider execution checkpoint (2026-11-29): bridge 0.9.33 verifies one
      single and three paired buffer replays in Testlevel_Plane. Seven queued boxes
      and four final half-extent reads match. The first request wins both pair orders
      because opcode 0x22 drains from last to first. Both mode-0 controls and the
      stored outer box stay exact. The fixed-step probe fetched successfully with the
      scene available to the calling thread. Callback submission under real contention
      and other attachment contexts remain open. Evidence: step1/collider-queued-adaptation/verification.json
      under property-set-bounds-development.
      Contention fixture prepared (2026-11-29). Test Start 0.2 holds the native
      SDK lock on one worker for a single game-thread callback interval. Bridge
      0.9.34 verifies release before fetch and reads the resulting queue. The
      three standalone worker cases pass. The first launch ended before startup.
      Evidence: step1/collider-queued-adaptation/worker-lock-check.txt.
      Native contention checkpoint (2026-11-29). Verify four callback groups
      while a separate worker holds the native SDK lock. Match seven queued
      boxes, four final half-extent reads and two mode-0 holds. The shape stays
      exact through fetch, and both arrays drain on explicit execution. Both
      reports match. Capsule readback and other attachment contexts remain open.
      Evidence: step1/collider-queued-adaptation/verification-contention.json.
      Capsule checkpoint (2026-11-29). Match 21 native requests and 12
      pairs of radius and cylinder-height reads across three attached
      capsule runs. An explicit taller box replay matches a 0.45 m
      cylinder height. Pin the disabled, missing-shape and no-actor gates.
      Continue with the remaining live attachment cases and sphere readback.
      Evidence: step1/collider-queued-adaptation/verification-capsule-complete.json.
      Sphere and attachment checkpoint (2026-11-29). Verify 14 sphere requests,
      eight bit-exact radii and four mode-0 holds. Verify five crate controls
      for disabled collision, missing live shape, absent physics flag, absent
      physics object and the native invalid box. Both combined reports match.
      Four Rust adaptation tests pass. Continue with resource-driven shapes and
      exact owner boundaries after class-specific template construction.
      Evidence: step1/collider-queued-adaptation/verification-sphere-attachments.json.
      Resource mesh checkpoint (2026-11-29). Match 14 queued requests and four
      immediate callbacks on stock triangle and convex shapes. Both retain
      the cooked mesh and authored outer box. Match 36 constructed-owner
      local and tree boxes to the mounted render headers and captured poses.
      Pass 22 Rust tests. Both reports on 3,092 exact documents match the
      previous corpus report. Other class-specific construction contexts
      remain open. Evidence: step1/collider-queued-adaptation/verification-resource-complete.json.
      Direct-template construction checkpoint (2026-11-29). In two quiet
      runs, compare 24 captures of six stock owners and 36 local, world node
      and world tree boxes. Recheck 3,092 exact mounted documents. Both
      reports match. The isolated Anchor matches its seed and retains its
      approximate policy. The scripted name lookup rejected the stock stone
      prefab. Compound construction and remaining class contexts stay open.
      Evidence is in step1/template-owner-construction/verification.json.
      Compound stone construction checkpoint (2026-11-29). Load the mounted
      file by virtual path and verify the root ID before temporary creation.
      Match five referenced creator IDs and authored positions, the empty root
      fallback, and 36 local, world node and world tree boxes across two runs.
      Both SpeedTree headers match and retain their approximate policy. Two
      reports match on 3,092 exact documents. Continue with nested prefabs and
      remaining class contexts. Evidence is in
      step1/template-owner-construction/verification-compound.json.
      Nested construction checkpoint (2026-11-29). Match local translations,
      creator IDs and sibling order on the stock urn and bone-pile prefabs.
      Compute the ancestor boxes from the leaves upward. Match 72 boxes in
      two runs on 12 owners, including both extended ancestor levels per
      fixture. Both reports match on 3,092 exact documents. The flat stone
      control passes at a second height. Other class-specific load and refresh
      states remain open. Evidence is in
      step1/template-owner-construction/verification-nested.json.
      Anchor refresh checkpoint (2026-11-29). Preview the callback from
      explicit Interaction world positions. Four Rust tests pass. Two
      offline fixtures check native SharedBase arithmetic on 3,092 exact
      documents. The nested report repeats byte for byte. Bridge 0.9.44
      verifies attach, explicit refresh and restoration with two poses in
      two launches. Match 80 boxes and repeat captures on 3,092 exact
      documents. The callback updates on membership changes. All three
      stored boxes wait for the explicit refresh. Continue with other
      class contexts. Evidence is in step1/template-owner-construction/
      verification-anchor-live.json.
      Noninstanced particle checkpoint (2026-11-29). Match six nonempty
      buffers and two empty buffers against native Engine code. Verify 48
      offline records and both coordinate modes. Two Rust tests pass.
      Bridge 0.9.45 matches 57 live records, 32 boxes and two explicit
      resets in one launch. Both reports check 3,092 exact documents.
      The independent repeat (2026-11-30) matches 56 more records, 32
      boxes and two resets on 3,092 exact documents. The same shutdown
      stack repeats. Evidence is in step1/runtime-callbacks with reports
      verification-particle-offline.json, verification-particle-live.json
      and verification-particle-live-repeat.json.
      Instanced particle checkpoint (2026-11-30). Resolve the creator-keyed
      lookup and the master owner's local box dispatch. Verify six cached
      lookup cases and two missing-creator fallbacks outside the game.
      Two reports locate six templates and one placed instance on 3,092
      exact documents. Evidence is in
      step1/runtime-callbacks/particle-master-lookup/master-lookup.json
      and step1/runtime-callbacks/survey-instanced-particle.json.
      Live shared particle checkpoint (2026-11-30). Two bridge 0.9.48
      runs reproduce registry counts 0, 1, 2, 1, 0 and match 56 stock and
      marker boxes on 3,092 exact documents per run. The flagged master
      stays attached after registry removal and is absent from the kill
      queue after six seconds. Preserve this open lifetime finding.
      Evidence is in step1/template-owner-construction/particle-master-20261130-103950
      and particle-master-20261130-104019.
      Vegetation grid checkpoint (2026-11-30). Reconstruct the legacy node
      union in native slot order after duplicate reads. Match the isolated
      Engine reader for empty and populated version 1 grids and a version 2
      stored-box control. Verify malformed inputs and byte-exact layer and
      template readback. All 204 property-set tests pass. The two mounted
      reports match the baseline on 3,092 documents. Evidence is in
      step1/vegetation-grid-v1/verification.json.
      Vegetation reinsertion checkpoint (2026-11-30). Match 16 boundary
      callbacks in four private Engine fixtures. Changing node dimensions
      retains the version 1 and 2 aggregates while rebuilding the cells.
      Explicit refresh publishes the new union or the empty-grid fallback.
      All 15 mounted version 2 sets have equal dimensions and match their
      owner boxes on both passes through 3,092 exact documents. Pass 442
      tests with eight ignored. Evidence is in
      step1/vegetation-grid-reinsertion/verification.json.
      LightStreaks checkpoint (2026-11-30). Match native cache readback and
      byte-exact writing of 30,718 bytes after nine notifications and
      lifecycle events. The union of 1,871 serialized vertices across 284
      polygons widens to the stored box bit for bit. The current mesh box
      gives a different result. Confirm two mesh widening probes and both
      surveys on 3,092 exact documents. Pass 444 tests with eight ignored.
      Evidence is in step1/light-streaks-refresh/verification.json.
      Live LightStreaks checkpoint (2026-11-30). Two bridge 0.9.50 launches
      on detached fixtures match ten cached boxes. Both resources start
      in state 1 and reach state 3 on first use. Changing MaxLenght alone
      preserves both cache and payload checksum. Four window and two crate
      rebuilds produce vertices outside the resource box. The window
      polygon vertex data vary across rebuilds. Four targeted tests pass and two reports
      match the 3,092-document baseline. Evidence is in
      step1/light-streaks-refresh/verification-live.json.
      LightStreaks closing vertex and owner refresh (2026-11-30).
      Confirm the stale first-vertex address after array growth. Observe
      five relocations in 128 private appends and two closing-vertex
      mismatches among 22 growth cases in two bridge 0.9.53 launches.
      Match eight attached snapshots on two rotated windows, with the
      setter publishing local and world boxes before an explicit refresh.
      Both initial caches use the 200 cm widened box with length set to
      1,800 cm. Four targeted tests pass,
      and two surveys match the 3,092-document baseline. Evidence is in
      step1/light-streaks-refresh/verification-owner.json.
      LightStreaks clone order (2026-11-30). Match eight descriptor
      notifications on each of two private factory and full-copy fixtures.
      The Mesh notification observes the initialized 200 cm length. The
      donor length arrives next and retains the rebuilt cache. The copy
      callback leaves the donor's serialized box behind. Both previously
      captured owners match the successful branch bit for bit. The copy
      report repeats, four targeted tests pass and both surveys match the
      3,092-document baseline. See step1/light-streaks-refresh/clone-order-native.json.
      SpeedTree cache checkpoint (2026-11-30). Preview explicit bound
      boxes and the billboard setter's replacement outcome. Confirm that
      the ordinary tree retains a bound resource after a path change and
      the billboard retains its mesh on a failed lookup. Match 124 native
      callback snapshots, including 41 mounted tree headers. Fourteen Rust
      tests pass and both surveys match the 3,092-document baseline. Live
      billboard replacement remains open. Evidence is in
      step1/runtime-callbacks/tree-cache-native.json.
      Tree billboard live test preparation (2026-11-30). Build bridge
      0.9.54 and pin the factory, stored-name getter and setter branches.
      The preflight repeats 124 private callbacks and verifies both
      mounted mesh headers. The capture checker accepts all six fixture
      stages and rejects a lost previous binding. The initial quiet test
      stops before deployment while Gothic 3 holds the shared Genome mutex.
      The run script is build/run-tree-billboard.ps1. Evidence is in
      step1/runtime-callbacks/tree-billboard-preflight.json.
      Tree billboard live replacement (2026-11-30). In Testlevel_Plane,
      an absent mesh returns a state-zero resource. Bridge 0.9.55 matches
      twelve snapshots across six states. The missing name leaves a fresh
      fixture empty and retains the previously bound crate on the other
      path. Stock restoration matches both mounted resource headers bit
      for bit across the successful setters. Restore settings and DLLs
      after both runs and preserve the repeated SharedBase shutdown dumps.
      Attached owner refresh remains open. See
      step1/runtime-callbacks/tree-billboard-verification.json.
      Attached billboard preparation (2026-11-30). Build bridge 0.9.56
      with one private parent and a child that owns the billboard set.
      Pin the setter's return and the explicit owner and parent dispatch.
      The preflight confirms 66 native sites and repeats the earlier 12
      detached and 124 isolated callback snapshots. The report verifier
      accepts 98 synthetic comparisons and rejects premature publication.
      Run build/run-tree-billboard-owner.ps1 when the shared mutex is free.
      Evidence is in step1/runtime-callbacks/tree-billboard-owner-preflight.json.
      Parent callback verification (2026-11-30). Call the native setters
      and parent update on private node records at both poses. The parent
      keeps its larger extent after the child switches to the crate. It
      rebuilds when the restored stock box shares its faces. The revised
      checker matches 98 boxes and rejects two premature-narrowing samples.
      Both reports match. The survey of 3,092 documents matches its
      baseline and 220 Rust tests pass. The full live sequence remains
      open. See step1/runtime-callbacks/tree-billboard-parent-native.json.
      Complete isolated owner refresh (2026-11-30). Run the native
      billboard setter, callback and UpdateBoundary with explicit bound
      resources and disabled, unregistered owners. Match 98 comparisons
      over 14 stages in two reports. Stored child boxes wait for refresh,
      the parent retains the larger extent on the shrink, and the native
      prefetch handle remains absent. Live scene construction and resource
      resolution in the attached fixture remain open. Evidence is in
      step1/runtime-callbacks/tree-billboard-owner-isolated.json.
      Live attached billboard refresh (2026-12-01). Two Testlevel_Plane
      launches with bridge 0.9.56 match all 98 boxes per run and reject
      two invalid requests per run. Child boxes update on explicit refresh.
      The parent retains its extent after shrink and rebuilds on restoration.
      Captures and verification reports match byte for byte. The fresh survey
      matches on 3,092 exact documents. Both exits repeat the known SharedBase
      stack and preserve a dump. Evidence is in step1/runtime-callbacks/
      tree-billboard-owner-20261201-104011 and tree-billboard-owner-20261201-104114.
      Continue the remaining class-specific construction and refresh review.
      Explicit Animation snapshot preview (2026-12-01). Replay fallback,
      expanded pose and ordered BodyPart merges. Two isolated Engine runs
      match 13 callback results bit for bit. The overflow case confirms
      the preview refusal. Verify the standalone BodyPart invalid result.
      All 211 property-set tests pass. Both surveys match the baseline of
      3,092 exact documents. Evidence is in step1/animation-pose-callback.
      Runtime resource refresh and live attachment inputs remain open.
  - [x] 3.1b Define and implement reviewed empty/last-source rules with owner/creator and
        composed final-save checks; atomic refusals and staged save/readback/restore evidence.
        Done (2026-11-23): an independent unnamed mesh leaf uses the native owner fallback,
        with staged and installed fixture save/restore and final composed reference checks.
        All 85 named archive cases still refuse. 403 tests pass, one ignored, and the reports
        match on 3,092 exact documents. Evidence: step2/last-source-write.
- [x] 3.2 Exact narrowing of authored aggregate extents with known contributions.
      Done (2026-12-01): verify narrowing for known owner, ancestor, root and context
      unions, independent root/context retention and sphere preservation. Preserve
      unexplained extents and report retention or coverage. The analysis of 173 unusual
      boxes supplies no independent source for further narrowing. Evidence: step3 and
      closure-20261201 under property-set-bounds-development.
      Started (2026-11-23): preserve unmatched layer-root and context extents separately and
      narrow the side that matched the old entity union. Two fixture variants save, read back
      and restore. All 412 mounted roots and contexts match the flat entity union. None of the
      173 unusual non-root boxes is explained by a descendant union or native world-node replay.
      Their original contributions cannot be identified from the stored boxes alone.
      A second replay finds 137 bit-exact local boxes and 121 complete direct-creator results.
      Neither explains a stored tree box. The planner reports conservative retention only
      where an old extent affects the final union. Exact shrinking of unexplained extents is open.
      Preserve stored world and tree spheres when their boxes compare equal after the edit.
      Three loose layers have exact packed counterparts. None contains any of the 173 unusual
      boxes. Two reports match on 3,092 exact documents. 415 tests pass, one ignored.
      Evidence: step3/aggregate-packed under property-set-bounds-development.
      Use native dynamic setter rounding for changed world and tree spheres. Check the
      stored fields and the asymmetric narrowing fixture against Engine and SharedBase.
      The stored box reproduces 136 of 173 exceptional spheres. The immediate union
      reproduces none. Two reports match on 3,092 exact documents. 416 tests pass, one
      ignored. Evidence: step3/aggregate-sphere under property-set-bounds-development.
      Report when new geometry covers a previously distinguishable stored extent. A
      staged growth and shrink fixture verifies byte-identical outputs from different
      histories, plus readback and restore of both saves. Narrowing after reopening still
      requires independent input. Evidence: step3/covered-aggregate.
