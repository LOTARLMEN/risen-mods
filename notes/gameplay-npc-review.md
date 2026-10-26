# gCNPC_PS — native review and read-only schema

OpenSpec `editor-core-property-coverage` 2.2, NPC steps 1–3 (2026-10-24).
Wire/schema, native consumer review and a constrained NPC edit profile. Character replacements
retain their bindings; presence changes are limited to metadata owners, not actor construction.

## Native wire contract (Rev.2045)

`tools/check-gameplay-npc.py` checks Game.dll/SharedBase.dll SHA256, the complete stream
reader/writer bodies and their exact imported stream overloads, seven vtable slots, all 32
exported field accessors and the inherited deprecated-property handler. It makes no patches.

| Native method | Game.dll RVA | Result |
|---|---:|---|
| OnRead | 0x94a5a0 | Reads one u16 into a local; no version branch or extra class data |
| OnWrite | 0x94a580 | Writes one u16, 80 |
| GetVersion | 0x94adc0 | 80 |
| GetPropertySetType | 0x94adb0 | 30 |
| GetSaveGameRelevance | 0x949da0 | 1 |
| OnPostRead | 0x949d70 | Calls GameReset (0x94ae20), then base OnPostRead |
| ReadSaveGame / WriteSaveGame | 0x94a010 / 0x949db0 | Separate state codec, not the authored two-byte class payload |

GameReset clears the runtime status-effect array and status field. ReadSaveGame/WriteSaveGame
also serialize status-effect records; this schema does not decode or edit saved payloads.
The existing savegame reader and its proofs remain separate.

The current accessors expose 32 fields. The corpus's largest property list has 31: it omits
LastCommentTimestamp (accessor 0x4a8140, native offset +0x90). No missing fields are invented.
All 31 current-list fields have matching current accessors. AnimationBearing is a string at
+0x140; the old Bearing enum is a different wire field, not an alias. GetDependencies
(0x94a440) uses that string with eCAnimation2Admin::FindAllMotions. Resource compatibility
is not implied by accepting the string's wire encoding.

## Mounted corpus

`examples/npc_survey GAME` reads effective VFS inputs, round-trips every document exactly,
then reads it again to detect changed inputs. Snapshot: 3092 files, 2699 NPC sets (2254 layer,
445 template), three class versions (78: 61, 79: 773, 80: 1865), eight property lists.
Every class payload is exactly the matching little-endian u16 version; object header
v1 / 1 / 1 / 1 / 0 / u5=201 and property-list v201, every field v30.

| Schema layout | Sets | Fields | Observed class versions |
|---|---:|---:|---|
| Current | 2577 | 31 | 79 (712), 80 (1865) |
| BeforeBravery | 14 | 29 | 79 |
| BeforeEffects | 2 | 27 | 79 |
| BeforeLastReason | 43 | 26 | 79 |
| DeprecatedSpellFields | 2 | 28 | 79 |
| LegacyFight | 1 | 30 | 78 |
| LegacyAttackReason | 25 | 29 | 78 |
| LegacyBearing | 35 | 29 | 78 |

These names identify observed lists, not a claim about chronological engine revisions.
The modern subsets successively omit BraveryOverride/PlayerWeaponTimestamp, EffectSpecies/
EffectMaterial and LastReason. Older spell lists have ManaUsed and LastSpell. The v78 lists
add PoliticalAlignment/Class/LastFightComment/AlternativeTargetEntity and old enum types;
some have AttackReason instead of Reason and Bearing instead of AnimationBearing, and no Group.

All transient target/attacker/SpellTarget fields are null, as is legacy AlternativeTargetEntity.
GuardPoint is nonnull on ten owners: nine resolve to AIHelper Label+FreePoint entities; one
is stock-missing. This schema decodes references but does not bless those targets for transfer.

All owners have Animation, Illuminated, Interaction and ScriptRoutine. Most also have
collision, RigidBody, CharacterMovement, CombatSystem, Damage, Inventory, Navigation, Party,
Skills and Effect. Inventory is absent on three stock exceptions, as previously documented.
37 old layer owners have no explicit SaveGameRelevant byte, 2217 have 1. Template flags are
the two existing NPC combinations (420/25). These observations are not yet an owner policy.

## Historical enum policy

The six old enum identifiers (seven fields, because AttackReason/LastPlayerAR share one type)
have no current native identifiers; see `notes/enum-catalog.md` and its independently checked
SharedBase type-mismatch skip path. The NPC vtable uses the base deprecated handler, returning
false. The old mismatching types remain raw and distinct; they do not acquire current domains.
There are 398 such NPC field occurrences: PoliticalAlignment/Class/LastFightAgainstPlayer 61
each, AttackReason/LastPlayerAR/LastPlayerCrime 60 each, Bearing 35.

`npc::check_npc_schema` reports `NpcData` (layout, version, legacy enum field names) and checks
the full observed header, field order/name/type/version, readable value encodings and two-byte
payload. Unknown, duplicate, missing or reordered fields, unsupported version/list combinations,
bad strings/proxies, nonfinite floats and extra/truncated payloads refuse. Numbers in old enums
are readable without a new domain, consistent with the accepted policy; this does not authorize
copying those sets. The checker changes no bytes and does not enable a new edit profile.

## Native consumers (step 2)

`tools/check-gameplay-npc-consumers.py` checks four module hashes and the reviewed code sites.
It finds constant EDX type 30 followed by the entity vtable call at +0x198 (MOV or LEA forms).
Allowing 64 rather than 16 intervening bytes yields the same sites in all four modules. This
is a bounded static scan: register-computed type IDs, virtual dispatch and cached/direct field
accesses are not exhaustively covered. Stored `.pdata` ranges identify code fragments; a
nearest export is only an address label, not the containing method's proven name. In particular,
the three unexported animation fragments must not be called gCDialog_PS::CreateObject merely
because that is their nearest preceding export.

### Game.dll

45 lookups: 28 immediately test RAX (possibly after one register move), seven use a nullable
dynamic cast, one stores the result in CharacterMovement, one discards it, and eight use a
field without a local null check:

| Return RVA of GetPropertySet | Use |
|---|---|
| 0x823f11 | gCEffectCommandPlayVoice::OnStart copies NPC Voice at +0x20 |
| 0x8a707c | gCInfo::AreConditionsFulfilled reads LastPlayerCrime at +0x78 |
| 0x8b645f | gCRuntimeInfo::OnEndInfo writes fight/comment state through the NPC |
| 0x8b64ec / 0x8b6570 | OnEndInfo writes GuardStatus, then uses GuardPoint |
| 0x8d5f6c / 0x8d89c7 / 0x8d8fea | Internal animation paths write CurrentMovementAni at +0x1c8 |

PlayVoice checks whether the source entity exists, but still dereferences the NPC when the
entity has no NPC set (or the source entity is null). OnEndInfo similarly proceeds to the
NPC's vtable/fields without a result check. These are concrete potential crash paths if a
required NPC is removed; no crash was induced in the game.

The three animation uses have no local check, but this is not a full control-flow proof that
each can be reached on null. Motion selection at 0x8d7310 checks NPC (0x8d7352 and retry
0x8d753e) and returns no motion when missing; two paths require a successful motion selection.
Keep these paths visible as dependencies; do not report eight independently proven crashes.
The other lookup in AreConditionsFulfilled (return 0x8a6f4e) is unused before an unrelated call,
so its lack of a result check is not a dereference bug.

The seven cast sites belong to InfoCommandSetGuardStatus, InfoConditionNPCStatus, Info::GetNPC
(GUID/name), Quest::GetNPC (GUID/name), and CharacterMovement::ProcessFreeNavigationJump.
The cast helper at 0x9a4fc8 returns null for null input; consumers check the cast or return its
nullable result. The helper's null branch is byte-checked separately.

### Script.dll and Script_Game.dll

Script.dll has 114 scanned lookups in 86 exported functions: 78 PSNpc methods/property
wrappers, and eight other wrappers (Achievement::OnHandleNPCKilled, Entity::{HasSVMBlock,
StartSaySVM, GetSampleTitle, StartPlayAni, GetAniEx}, GUI2::OpenLoot, PSInventory::CanSynthesize).
Every function's first NPC lookup has an immediate null test; repeated lookups inside a method
rely on that entry guard. This is not a claim that all 114 sites are independently guarded or a
full dominance proof. Missing NPC makes IsValid false and property setters no-op; getters use
their fallback values. For example, Species at 0x22c4d0 returns 0 when NPC is missing, so this
can change gameplay decisions without a native crash.

Script_Game has 584 IAT calls to 55 imported PSNpc APIs across 257 exports (callers/methods and
addresses in `consumers.json`). They read/write crime, guild, gender, species, group, voice,
combat decisions and status effects. Thirteen are interaction/telekinesis-category exports;
this is not an owner-requirement list. They may use the actor, self or other rather than the
entity that owns the Interaction script. For example, CanInteract_Male (0xf3700) obtains the
Gender of its self argument/context at 0xf3786, not an unconditional furniture-target NPC.
No rule requiring NPC on all furniture using one of these scripts is justified by the census.

Engine.dll and Script_Game.dll have no matches for the reviewed direct GetPropertySet(30)
pattern. That does not prove they have no other indirect/cached NPC consumers.

### Cross-set and lifecycle findings

- **Entity::IsNPC is not a gCNPC_PS check.** Script.dll 0x20e030 asks for Navigation (type 5)
  at 0x20e044 and excludes the session player. An entity can still return true after losing
  its NPC set. Do not use this predicate as the structural-edit guard.
- CharacterMovement::CreateDependantPSets caches the NPC at +0x1f0 (store 0x8e9d4c).
  IsFloorFixed (0x8e3e00) retries population and checks the pointer again (0x8e3e24).
  This path by itself does not prove CharacterMovement crashes without NPC. Other consumers,
  especially animation/voice/Info, still require conservative removal policies.
- NPC::IsDown / IsDead check ScriptRoutine (type 0x24) and return false if missing;
  GetWeapon checks Inventory (type 0x1f) and returns null if missing. These methods do not
  establish new hard peer requirements by themselves. The earlier Inventory visual/GUI
  consumer evidence and NPC owner policy remain in `gameplay-inventory-review.md`.
  Correction (2026-10-26): the previous CharacterMovement label was wrong; its native type
  is 0x15. Both getters and the two lookup arguments are pinned by
  `tools/check-gameplay-character-movement.py`; NPC edit guards are unchanged.
- Five geometry lifecycle slots are inherited from eCEntityPropertySet: IsVisual and
  IsPhysicRelevant return false, GetBoundary invalidates the box, and OnEnterProcessingRange /
  OnUpdatedWorldMatrix are no-op base callbacks. Public EnterProcessingRange/ExitProcessingRange
  still register/unregister the NPC processor, as reviewed in step 1; do not confuse those
  methods with the inherited no-op OnEnter callback. IsReferencedByTemplate returns false.
- NPC OnProcess reads the world's Clock only after null checks; status-effect processing calls
  scripts with the owner and effect source. Those callbacks are not an exhaustive script
  compatibility review. Existing savegame wire profiles remain separate.

Policy consequence for step 3: keep geometry/character peers unchanged during NPC-only edits,
refuse removal where voice/animation/Info or retained character behaviour can depend on NPC,
and define a donor policy for animation/species/voice, transient combat state, GuardPoint and
the save envelope. The implemented initial policy follows below.

## Edit profile (step 3)

### Donors and replacements

`npc::validate_npc_donor` accepts only the complete current 31-field list, either observed v79
or v80 (native OnRead consumes but does not branch on this u16). Every enum value must be a
known selectable catalogue member. Historical field lists/types remain byte-preserved by the
reader but are refused as edit donors; no aliases or default domains are added.

All target/attacker/SpellTarget proxies and GuardPoint must be null. Crime/comment/reason/fight/
GuardStatus enums, fight/weapon timestamps and target/guard distances must be zero; DefeatedByPlayer,
Ransacked and Discovered must be false. No combat state or authored guard assignment is silently
copied or cleared. The replaced set must also meet this donor policy; legacy targets with
unreviewed defaults and owners with a GuardPoint remain refused by this initial profile.

Replacement keeps Gender, Species, Voice, AnimationBearing, EffectSpecies, EffectMaterial and
DamageCalculationType exactly. Thus this does not pair another species/voice/motion setup with
an unchanged body. Guild, Group, AttitudeLock, BraveryOverride and RoleDescription may differ.
Those changes intentionally affect authored gameplay metadata; they are not a save migration
or a promise that story/faction outcomes remain the same.

Existing character peers are allowed only byte-identical for an NPC-only operation, through
the ordinary checked retained-peer mechanism. Bounds, poses, geometry resources and sibling
entities remain unchanged. Editing the retained character/physics/navigation sets themselves,
or mixing arbitrary character edits into a transaction, is not enabled by this profile.

### Add/remove and saving

NPC additions require pre-existing Inventory and Interaction, an explicitly save-relevant layer
owner or the existing reviewed template flags. Layer additions set `unknown_b3=1`, consistent
with the existing offline spawn policy; removal keeps this flag and save relevance. NPC has
no boundary of its own, so this changes no authored box/sphere.

Presence changes refuse any Animation, CharacterMovement, CombatSystem, Navigation, ScriptRoutine,
Party, Skills, DynamicCollisionCircle, Effect, Dialog, legacy Focus or MapInfo peer. An existing
actor cannot lose NPC, and adding NPC metadata is not a way to assemble a new complete actor.
New actors can still be cloned/spawned by the separate existing whole-entity/template APIs.

Removal additionally needs an unnamed owner and no incoming GUID/name references (including
self references). Native Info/quest names are not comprehensively indexed, so named owners
fail closed. Additional native proof checks all four direct Engine RegisterNameInfo callers:
DynamicEntity::SetName (0x69f29d), TemplateEntity::SetName (0x6ae04a), Load (0x6ac035) and
OnCopyFrom (0x6ae840) test IsEmpty and skip registration for empty names. GetEntity/GetUniqueEntity
use that name table. This supports the unnamed restriction; it does not make arbitrary named
NPC removal safe.

Every changed NPC operation requires a mounted project snapshot. The final save guard retains
Inventory/Interaction when NPC remains, preserves the forbidden-character-peer absences for
presence changes and keeps removed NPC owners unnamed and isolated. Final merged incoming
references, late names, missing required peers and forbidden character peers refuse before
backup/write. Directly editable enum/value APIs and other authoring operations keep their
separate scope and compatibility rules.

## Reproduce and continuation

From the repository:

```powershell
python -I tools/check-gameplay-npc.py --game .. --out build/tests/gameplay-npc-development/native.json
python -I tools/check-gameplay-npc-consumers.py --game .. --out build/tests/gameplay-npc-development/consumers.json
```

From `rust/`:

```powershell
cargo test -p risen-formats property_sets::npc
cargo run --release -p risen-formats --example npc_survey -- ../.. > ../build/tests/gameplay-npc-development/survey.json
cargo run --release -p risen-formats --example gameplay_npc_check -- ../.. > ../build/tests/gameplay-npc-development/npc-check.json
```

Fixtures cover all eight lists and allowed versions, exact typed no-op writes (including old
enums), malformed/header/layout refusals, and refusal to relabel a historical type or change
its number without a verified domain. The mounted census is the independent source of real
field lists; fixtures alone do not establish corpus coverage.

Step 1 validation: all 2699/2699 NPC sets pass the schema (398 legacy enum field occurrences reported),
all 3092 documents round-trip exactly and retain their input bytes. All 402 workspace tests
pass, including five NPC tests. Clippy completes with 29 warnings in existing code and none
in the new NPC module/example. Evidence: `build/tests/gameplay-npc-development/` (survey,
native report, workspace test log, Clippy log). The suite was resumed with `--jobs 2` and
BelowNormal priority after the user noticed background compiler load; this was not a game fault.

Step 2 validation: wire and consumer checks both pass; a repeated consumer run produces an
identical report. Four module hashes, all 159 matched native lookup sites, first-lookup guards,
five inherited lifecycle slots, nullable-cast/peer guards, unsafe local accesses and Script_Game
IAT calls are checked. No Rust implementation changed in this step, so the earlier 402-test
result is retained rather than presented as a new run; no full Cargo rebuild was needed.

Step 3 validation: 407 workspace tests pass, with one existing ignored test. This includes
seven NPC schema/donor/save-guard tests and three operation integration tests. LRENT and TPLE
metadata add/save/reindex/remove/save cycles restore baseline bytes after discarding only
appended unused strings. Fixtures also refuse a changed voice, an actor presence transition,
bad save flags, a named removal owner, a merged incoming entity link, and final late names,
character peers or missing dependencies. Failures leave input files unchanged and create no
backup. Clippy retains 29 existing library warnings, none in the new code/examples.

The final mounted census covers all 2699 owners: 2567 no-ops exact (2207 layer / 360 template)
and 1000 replacements with actual metadata differences (752 layer / 248 template). Pure
version/wrapper changes are not counted: 1598 such candidate attempts were skipped while
trying compatible donors. All 2699 stock removals refuse due to retained character systems.
The donor policy accepts 2567 sets and refuses 122 historical lists plus 10 GuardPoint owners;
10796 attempts using sampled outside-policy donors all refuse. For 1567 supported owners
the bounded compatible stock pool supplies no different gameplay metadata; that is a donor
coverage limit, not a byte-preservation failure. All 3092 inputs round-trip and reread exactly.
No eligible stock metadata-add owners exist under the current peer policy; successful add/
remove coverage comes from isolated fixtures, not stock actor cycles. Evidence: `npc-check.json`,
`policy-workspace-tests.txt`, `policy-clippy.txt` under the same evidence directory. Runs used
two workers/BelowNormal priority; no game files were installed.

The operation census checks no-op/remove/changed-replacement attempts on every mounted NPC
owner, deduplicates compatible stock donors by appearance and metadata, verifies peers and
unrelated bytes, and rereads every input. It reports actual metadata-add candidates rather
than assuming the stock game contains a suitable incomplete owner. Isolated LRENT/TPLE
fixtures exercise successful metadata add/remove save cycles and atomic save refusals separately.

Movement/combat/skills/party/routines and other gameplay classes remain within task 2.2.
No game files were installed and no manual test is claimed.
