# CombatSystem property-set review

Task 2.2a of `editor-core-property-coverage`. Step 1 (2026-10-26): native wire/registration
review and a strict read-only schema. No edit profile, game installation or runtime test.

## Reproduce

From the repository root, after a release build of the examples in `rust/`:

```powershell
python -I tools/check-gameplay-combat-system.py --game .. --out build/tests/gameplay-combat-system-development/native.json
.\rust\target\release\examples\gameplay_set_survey.exe .. gCCombatSystem_PS > build/tests/gameplay-combat-system-development/survey.json
.\rust\target\release\examples\combat_species_probe.exe .. > build/tests/gameplay-combat-system-development/species-probe.txt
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

## Next

Consumer review: Game/Script/Script_Game type96 lookups and null handling, FightAI name
resolution against gCCombatStyle, the species map key, the 19 Item owners. Then the edit
policy (likely constrained replacements with species resolving in the mounted library;
presence refused as for CharacterMovement unless native evidence says otherwise).
