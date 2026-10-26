# CombatSystem property-set review

Task 2.2a of `editor-core-property-coverage`. Step 1 (2026-10-26): native wire/registration
review and a strict read-only schema. Step 2 (2026-10-26): bounded native consumer review and
name resolution against the mounted combat library. No edit profile, game installation or
runtime test.

## Reproduce

From the repository root, after a release build of the examples in `rust/`:

```powershell
python -I tools/check-gameplay-combat-system.py --game .. --out build/tests/gameplay-combat-system-development/native.json
.\rust\target\release\examples\gameplay_set_survey.exe .. gCCombatSystem_PS > build/tests/gameplay-combat-system-development/survey.json
.\rust\target\release\examples\combat_species_probe.exe .. > build/tests/gameplay-combat-system-development/species-probe.txt
python -I tools/check-gameplay-combat-system-consumers.py --game .. --out build/tests/gameplay-combat-system-development/consumers.json
.\rust\target\release\examples\combat_resolution_survey.exe .. > build/tests/gameplay-combat-system-development/resolution.json
```

The checker pins Game/Engine/SharedBase SHA256s. `gameplay_set_survey GAME CLASS` is a generic
read-only census (headers, class data, layouts, value counts, typed no-ops, peers, unchanged
inputs) for the remaining 2.2 classes; it also counts a class's strict schema once one exists.

## Wire and native registration

- Type **96 (0x60)**, class version **1**, `IsReferencedByTemplate` true. Save relevance and
  save read/write are inherited from Engine's base (relevance 0); no savegame profile exists.
- OnRead/OnWrite are **inherited** from `eCEntityPropertySet` (Engine+0x6b04e0/+0x6b0550):
  u16 2, then one byte whose bit 0 is RenderingEnabled (+0x18, `EnableRendering`). A wire
  version <= 1 sets the bit without reading a byte. There is no class-specific payload.
- StaticConstructor (+0x7f7bd0) registers six fields in this order, each through one inline
  metadata store: CombatSpecies 0x20, ActiveFightAI 0x28, PassiveFightAI 0x30 (bCString),
  FightAIMode 0x38 (enum container), ActiveAttacker 0x48 (eCEntityProxy), FightVoice 0x58
  (bCString). All six exported accessors are pure LEAs of these offsets (shared ICF code).
  NextAttackTimeStamp (+0xc4) and the cached species (+0x80) are runtime-only.
- PostInitializeProperties only calls the base: no authored defaults. The deprecated-property
  handler is the base (returns false). OnPostRead, OnUpdatedWorldMatrix and the
  On*ProcessingRange callbacks are inherited.
- Own lifecycle: Create/Destroy (Destroy releases the cached species and clears runtime
  move state), Enter/ExitProcessingRange (register/unregister with eCProcessor), OnProcess
  (tail-jumps to UpdateCurrentMove), OnListenEntityEvent, GetDependencies (forwards to the
  cached species), a global class-processing flag. 14 own and 10 inherited slots are pinned.

## Species resolution

Changing CombatSpecies releases and clears the cached species (+0x7f6710). `GetSpecies`
(+0x7f8cb0) lazily resolves the **lower-cased** name in gCCombatAdmin's map and returns null
when it is missing; `GetStyle` checks that null. gCCombatAdmin::LoadSpecieses reads
`data/compiled/library/compiled_combatspecies.bin` (raw source
`data/raw/library/combatspecies/*.xcs`). The mounted library has 21 `gCCombatSpecies` v1
documents titled `<Name>.xcs`. Every nonempty corpus value matches one of them
case-insensitively; one set has an empty species. How the map key is derived from the title,
and callers other than GetStyle, belong to the consumer step.

## Corpus

All 2715 sets (2253 layer / 462 template; 2696 NPC and 19 Item owners) have header
v1/1/1/1/0/1/201, class data `[02,00,01]` and the one six-field list. ActiveAttacker is always
null, FightAIMode 0 and FightVoice empty; CombatSpecies has 22 values (Human 1346 ... Titan 7,
one empty), Active/PassiveFightAI five each (2667 empty, Default_* 44, three named pairs).
16290 typed no-ops keep bytes; every input is re-read unchanged. These are observations, not
value domains.

## Schema

`property_sets::combat_system::check_combat_system_schema` accepts exactly this header, class
data and list (version 30, exact names/types/order), validates typed values and string/text
indices. A cleared RenderingEnabled bit, v1 byte-less data, other versions/lists and invalid
values refuse without rewriting. It does not resolve species, constrain names/enum values or
approve any edit. All 2715 corpus sets pass (repeat identical); two unit tests cover the stock
layout and 13 refusals. Workspace 443 tests pass (one existing ignored); Clippy keeps the 29
library + 3 CLI warnings, the new examples have none.

## Consumers (step 2)

`tools/check-gameplay-combat-system-consumers.py` (Game/Engine/Script/Script_Game SHA256 pinned).
Scope: constant type96 lookups (vtable+0x198 or imported GetPropertySet; gap 16 vs 128/256),
IAT calls of PSCombatSystem/gCCombatSystem_PS and direct E8 callers of GetSpecies and
GetCurrentFightAI. Cached/inlined accesses and full caller CFG are outside the scan.

- **Lookups.** Game 25 (gap16 misses two IsHitTarget sites, both tested), Engine 0, Script 104,
  Script_Game 0. 22 Game results are tested locally; the other three are tested later (saved
  RBX in HitTargets, null-safe `__RTDynamicCast` in CanCounterCurrentTarget, SPU cache +0xc8).
  Script.dll: 53 export groups, each first lookup tested at once; the rest are repeated
  lookups in the same group. A missing set reads as false/zero/empty through the wrappers.
- **IAT.** Script.dll 78 sites / 38 Game imports / 48 labels; Script_Game 256 sites / 39
  PSCombatSystem imports / 147 labels, no tail jumps (2 GetEffectMaterialName calls).
- **Species.** `GetSpecies` lower-cases CombatSpecies and looks it up in gCCombatAdmin's
  map, whose key is the species document's `eCDocObject::GetFileKey` = lower-cased file title
  (AddSpecies/admin GetSpecies lower-case as well). 35 direct callers: 17 test the result,
  8 discard it, **10 dereference it or pass it as `this` without a local test** (species+0x18
  HitSufferRadius, +0x1c MeleeDistanceRadius, +0xc0 move count, GetMove/GetMoveIndex/
  GetStyleIndex) in active-move code: ComboSwitch/Finishing/Melee/Shoot updates, IsHitTarget,
  StartHitEffect, including the *other* combatant's species (0x7e087d). Earlier move-start
  guards may make these unreachable, but that is not proven: an unresolved species is
  treated as a possible null-dereference crash.
- **FightAI.** `GetCurrentFightAI`: null species -> null; name = FightAIMode value 0 ?
  ActiveFightAI : PassiveFightAI; empty -> the current style's default (+0x58/+0x60); then
  CompareNoCase over the species FightAI list (+0xc8/+0xd0, the third object list of
  `gCCombatSpecies::OnRead`); no match -> null. All 9 direct callers are null-safe (5 tests,
  4 `__RTDynamicCast`): an unresolved FightAI disables that AI without a crash.
- **Peers.** `GetEffectMaterial` looks up the owner's gCNPC_PS (type 30) without a null test
  and returns NPC+0x188, so effect-material consumers require an NPC peer. 19 stock Item
  owners (with eCBodyPart_PS) carry CombatSystem without NPC.

## Name resolution census

`combat_resolution_survey` parses all 21 species (styles, moves, FightAIs; every class data
byte consumed) and resolves each set like the game. 2714 nonempty species resolve only via
the lower-cased key (2695 NPC + 19 Item); one test NPC (`Testlevel_Monstertest.lrent#5`) has
an empty species. FightAI: 2667 empty pairs (style default), 46 Active / 48 Passive resolve;
`Loser_Active` and `Master_Active` (test templates `Testkram_Philipp/Erni`, `Bert`) are not in
Human's 26 FightAIs. Five species (chicken, cow, nautilus, pig, titan) have no styles or
FightAIs. Repeat is byte-identical; every input is re-read unchanged.

## Library and name check (step 3a)

`property_sets::combat_system::CombatLibrary` loads `data/compiled/library/compiled_combatspecies.bin`
from the mounted VFS: V001 header, every species' class data consumed exactly (version 1, styles,
moves, FightAIs), every object named, keys = ASCII-lower-cased title without `.xcs`; non-ASCII
names, duplicate keys, other classes and trailing bytes refuse. `check_combat_names` accepts a
set only when its species resolves and each FightAI is empty or in that species' list
(case-insensitive). `combat_resolution_survey` now uses both and asserts that the check accepts
exactly the resolved sets: 2712 accepted, 3 refused (the empty test species and Erni/Bert).
Two unit tests cover synthetic libraries and eight refusals. Nothing is enabled for editing yet.

## Next

Step 3 edit policy: likely constrained replacements of CombatSpecies (must resolve in the
mounted library, nonempty) and Active/PassiveFightAI (empty or resolving in the target
species); FightAIMode, ActiveAttacker (null), FightVoice (empty) and RenderingEnabled kept as
observed; changes only on NPC owners (Item owners retained); presence refused as for
CharacterMovement unless native evidence says otherwise; final-save recheck of resolution.
