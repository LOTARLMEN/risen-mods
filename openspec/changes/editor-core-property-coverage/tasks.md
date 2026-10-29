# Tasks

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
  - [ ] 2.2h gCWaterZone_PS (type 91, 37 layer sets, 42 refs).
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
    - [ ] 3 Choose the donor/presence/value policy with the user after steps 1-2, then implement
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
      - [ ] 3b Replacement profile, R7 owner guards and final-save hook; layer fixtures.
      - [ ] 3c Final-save late refusals (frames/owner/strings/templates), actual atomic writes and restores.
      - [ ] 3d Full mounted operation census/repeat, real layer staged save/restore; spec/proposal/notes
            update and close 2.2h as an offline profile.
  - [ ] 2.2i System owners: gCClock_PS, gCGameScript_PS, gCSectorPersistence_PS (5 sets each).
  - [ ] 2.2j Legacy gCFocus_PS (35 sets, no native ID): read-only schema, no edit profile.
- [ ] 2.3 Physics classes (collider/rigid body sets; native scale limits from `notes/geometry-placement.md`).
- [ ] 2.4 Navigation classes (navigation zones/paths and their refs).

## 3. Bounds

- [ ] 3.1 Rule for removing the last bounds source of an entity (now refused).
- [ ] 3.2 Exact narrowing of authored aggregate extents (now conservative, reported as a warning).
