# gCEffect_PS review (OpenSpec 2.2e)

Steam Risen x64 Rev.2045. Steps 1–2 inspect the data/native consumers; step 3 implements the
narrow offline replacement policy accepted by the user on 2026-10-28.

## Step 1: native wire and strict schema (2026-10-28)

`tools/check-gameplay-effect.py --game .. --out build/tests/gameplay-effect-development/native.json`
pins Game.dll identity, concrete vtable slots, project/native-save wire, registration order,
the four enum catalogues and all 15 getter offsets. The report repeats byte-for-byte.

- Type 76, class version 1, save relevance 1 (`Native` save profile), IsReferencedByTemplate false.
- Project OnWrite `0x82b700` writes only u16 1. OnRead `0x82b720` reads and discards one u16,
  without a version branch or additional state. Every corpus payload is exactly `01 00`.
- Native WriteSaveGame `0x82b5c0`/ReadSaveGame `0x82b5f0` store/restore only bool Enabled (+0x45),
  distinct from the ordinary project property list. Existing saves can therefore override it.
- StaticConstructor `0x82bf10`: Effect, EffectMedium, EffectHigh, Offset, Static, Enabled,
  TargetMode, TargetScript, LoopMode, DecayMode, StopMode, SecondsBetweenRepeats,
  RepeatProbability, UseMaxRepeats, MaxNumRepeats. Enum members: Target 3, Loop 3, Decay 2, Stop 3.

### Mounted corpus

`examples/gameplay_set_survey GAME gCEffect_PS` reads 3092 mounted files, checks exact document
round trips and rereads each source unchanged. 6898 sets (6378 layer / 520 template), all with
the same v1/201 envelope; 103001 typed no-ops preserve every byte and the string pool.

| Layout | Count | Difference from native/current |
| --- | ---: | --- |
| Current | 6754 | 15 properties, native order |
| WithoutQuality | 83 | no EffectMedium/EffectHigh |
| WithoutQualityAndDecay | 1 | also no DecayMode |
| Legacy | 60 | also no TargetMode/TargetScript |

Owner categories: 2696 NPC, 39 Item, 4163 other, with 30 distinct peer classes. Names may be empty:
Effect empty in 5885; EffectMedium empty in 3295/6754, EffectHigh in 6469/6754; TargetScript is
absent in all 6838 lists containing the field. Enabled true 6734 / false 164, Static true 942.
Authored Range1 pairs include (40,15) and (0.7,0.2); inspection preserves them without sorting.

### Library and tests

`property_sets::effect::check_effect_schema` accepts exactly these four lists, v1 header/data
and typed values. It exposes layout and effect/script names, preserving absent historical fields
separately from current empty strings. Names and raw enum values remain inspectable without
resource/script resolution or an edit domain. Schema acceptance itself does not authorize edits;
step 3 enables the separate constrained profile (`Some(false)`).

Three new tests cover every list, unresolved names/raw enums, unordered ranges and unchanged
refusals for unreviewed headers/versions/data/list shapes and malformed scalar/proxy payloads.
All 84 library unit tests pass (one existing ignored); Clippy lib/survey has the same 29 library
warnings and no new warnings. Corpus schema accepts 6898/6898; both survey reports match exactly,
and all observations except the added schema verdict equal the pre-schema survey.

Evidence: `build/tests/gameplay-effect-development/{native,native-repeat,survey-a,survey-b}.json`.
No game installation or runtime success is claimed.

## Step 2: consumers, lifecycle and owner names (2026-10-28)

`tools/check-gameplay-effect-consumers.py` pins five module identities and 51 lifecycle/library/range
sites. Bounded type76 lookup scans (gap128/256 agree) find 2 Game, 20 Script, no Engine/Script_Game
sites. Both Game lookups in CharacterMovement::SetEffectsByMode test the result. Script has 12
first-lookup groups with immediate result tests; eight later lookups in the same wrappers reuse
the earlier guard. This is bounded static evidence, not a complete CFG or a promise that removing
Effect is harmless. Script imports 8 native Effect methods (16 IAT calls/tail jumps); Script_Game
has 57 calls to 5 PSEffect imports under 21 export labels (torch, Titan, state effects, chapters).

### Main effect versus named runtime effects

- CreateEffect (`0x82adf0`) needs an empty main handle (+0xd8), permitted processing flags and
  Enabled. The current system quality selects EffectHigh -> EffectMedium -> Effect for quality2,
  EffectMedium -> Effect for quality1, Effect for quality0; each empty string falls back. Invalid
  quality returns empty. OnPrefetch repeats the same fallback.
- TargetMode: Self (0) targets owner; Parent (1) uses a non-root parent, otherwise owner; Script (2)
  calls a valid TargetScript with null self/other and zero parameter, uses its result as the target,
  falling back to owner on invalid/null result. This path does not establish arbitrary script return
  type safety. Offset becomes a translation matrix; it does not update the entity bounds.
- Static sets create on processing-range entry and release the main effect on exit. Non-static
  sets use OnProcess while Enabled: Once/Loop/Repeat have different restart/termination paths.
  Cache-out releases the main handle. GetBoundary only clears the box.
- When stopping after Once or a repeat limit, StopMode0 calls owner Decay, 1 clears Enabled,
  2 calls owner Kill (except the reviewed editor-running suppression/reset path). IsAutoKillEnabled
  returns true. These are owner lifecycle actions, not merely hiding a particle.
- Start/Stop enable/disable the main effect; the Native saved Enabled value remains separate from
  project properties. Named runtime effects use another map (+0xe0), caller-supplied names/offsets
  and the owner; StartRuntimeEffect does not read the main Enabled or TargetMode. CharacterMovement
  and Script state effects use this independent path. An authored empty Effect is therefore normal.
- Range1::GetRandom computes `a + u*(b-a)` without sorting; SetMinMax stores its inputs directly.
  Descending endpoints are supported by that arithmetic. No numeric edit policy follows from this.

### Library namespace and opaque dependencies

ReadEffects loads `data/compiled/library/compiled_effects.bin`, `.xeff` document sequences; keys
come from the extensionless file title (`eCDocArchive::ReadBinary` -> PathGetFileTitle -> SetFileTitleA
and eCDocObject::GetFileKey -> MakeLower). Lookup lowercases the requested name too, without
trimming. StartEffect returns null for an empty/missing name; CreateEffect logs a failed start.
The native GetDependencies passes only Effect (+0x20), omitting the medium/high quality names.
Consequently that native dependency call alone cannot validate every quality variant.

`examples/effect_owner_survey` reads only the existing archive/document envelopes, verifies exact
reconstruction of the library and mounted project, and compares ASCII names to 818 unique
gCEffectCommandSequence2 titles. Commands/class data stay opaque: name resolution is not proof
of command, transitive resource, template or script safety and is not an approved donor domain.

### Owner/name census

- 6898 owners, 28 peer signatures (30 distinct peer classes); all layouts match step 1.
- Three NPC owners have no Effect: Tideworm in Monstertest, Inferno/Tideworm templates (also the
  three special NPCs without Inventory). Their construction/presence policy is not inferred here.
- Only two nonempty names fail the library-key lookup: `eff_evn_fire`, `eff_projectile_missile`
  (one Effect value each); all nonempty medium/high names resolve. They stay readable, unrepaired.
- Effective empty names: quality0 5885, quality1 2711, quality2 2711. This includes NPCs whose
  independently started runtime effects do not require an authored main name.
- TargetMode Parent: 14 magic/cast templates; Script: none. All declared TargetScript proxies absent.
  StopMode Kill: 10 boss/magic templates; DecayMode Kill: 3 MagicAmmo templates. The exact GUID/name
  lists are retained in the report, without treating those special owners as ordinary scenery.

Reports `consumers-{a,b}.json` and `owners-{a,b}.json` under the same evidence directory reproduce
byte-for-byte; library/project inputs remain unchanged. Clippy for the owner survey has no new
warnings (the same 29 in the library). This phase changed no game data or runtime state.

## Step 3: accepted narrow replacement profile (2026-10-28)

The user accepted the recommended profile: only Effect/EffectMedium/EffectHigh, Offset and Enabled.
Exact rule table R1–R7 lives in tasks.md. Current list only; no Item/Projectile or unreviewed peers;
TargetMode Self, absent TargetScript, DecayMode/StopMode Decay, fixed known LoopMode 0..2. Static,
all ranges/UseMaxRepeats and every other field/header/class-data byte remain exact. No presence
or mixed edits. Old special/historical sets stay readable and retain exact planner no-ops.

`EffectLibrary` is a production read-only name catalogue over the native archive/document envelopes:
bounded title count, valid indices, ASCII extensionless .xeff keys, no paths/duplicates or tail bytes;
opaque sequence bodies. It matches the independent 818-document re-encoder and the prior owner
report exactly. New nonempty names must resolve case-insensitively without trimming; empty names
keep fallback/no-main behaviour. An unchanged unresolved name may remain during a scalar edit.
`check_effect_values` checks all five allowed fields and exact property metadata, not just values.

The common layer/template planners enforce the policy and retain every peer frame. Effect-only
shared-prefix remapping preserves existing duplicate name/value indices when new strings append.
Final SaveGuard conditions include all planned frames/strings, owner/ancestor envelope/hierarchy
and a fresh effective-library read. The plan-time catalogue is cached but cannot authorize a stale
name at write time. Library bytes cannot be written through document transactions.

Four integration tests cover the allowed fields, name rules, retained stock outliers, frozen modes/
ranges, target/owner/wrapper/presence/mixed/snapshot refusals, duplicate metadata/value indices and
real layer/template fixture staged/installed save/readback/restore. Six unit tests cover schema,
catalogue, values and 25 late document refusals, directly and through actual guarded writes. A
removed target name or missing library refuses installed/staged output despite the old cache;
all failed writes leave inputs unchanged and create no backup/output.

### Mounted operation census

`examples/gameplay_effect_check GAME [STAGE]` attempts each of the 6898 owners. Source bytes are
shared per document; every changed plan reparses exactly, then restoring only the five permitted
value payloads and truncating the appended string tail recovers the complete original document.
This proves wrappers/metadata/peers/bounds/poses/other entities and old string indices unchanged.

- 3092 exact sources, reread unchanged; 6898 exact no-ops (6378 layer / 520 template).
- 6705 replacements changing all five fields (6323 layer / 382 template); 193 changed-owner
  refusals. First refusal reasons: historical list 143, Projectile peer 30, special target/termination
  modes 18, other Item owners 2. Conditions overlap: one of the 144 historical sets stops earlier
  at its Projectile peer check. Do not reinterpret these diagnostics as disjoint owner categories.
- 6898 unknown-name probes and 6898 removals refused, plus three additions to set-free owners.
- A real layer and template save/read back/reparse/restore in staging through final mounted guards;
  no installed source changes or leftover staged output.

Reports: `build/tests/gameplay-effect-development/step3/check-{a,b}.json`, staging backups under
`run-{a,b}/staged/`. Both complete reports are byte-identical (2592 bytes, SHA256
`82f0d68058bc8c1ae9cca57871c3b4bf3a4399998cbb003fab804cc6c630fa35`).
486 workspace tests pass (one existing ignored); Clippy lib/census/owner survey completes with
the same 29 library warnings and no new example warnings. Native wire and consumer reports are
unchanged byte-for-byte. No runtime visual/AI/termination or existing-save compatibility success
is implied by this offline profile. Task 2.2e is complete under the accepted policy.
