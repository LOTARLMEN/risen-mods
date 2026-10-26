# Dialog: native wire/schema and consumers

OpenSpec `editor-core-property-coverage` 2.2, Dialog steps 1–3 (2026-10-24).
Strict inspection and a constrained authored Dialog donor profile. This is offline authoring,
not saved-game migration or a claim that arbitrary dialogue participants can lose Dialog.

## Native wire contract (Rev.2045)

`tools/check-gameplay-dialog.py` checks the installed Game.dll and SharedBase.dll hashes,
complete Dialog stream functions and their imported u16 overloads, seven vtable slots,
all eleven exported field accessors and the inherited deprecated-property handler.
It makes no patches and changes no game data.
The step-3 extension also checks the PostInitializeProperties stores: modifiers initialize
to 1.0, timestamp to 0 and the authored boolean fields to false (0x8d45f1–0x8d461b).

| Method | Game.dll RVA | Result |
|---|---:|---|
| OnRead | 0x8d45a0 | Reads one u16, ignores its value; no extra class data |
| OnWrite | 0x8d4580 | Writes u16 1 |
| GetVersion | 0x8d45d0 | 1 |
| GetPropertySetType | 0x8d45c0 | 55 |
| GetSaveGameRelevance | 0x8d4570 | **2**, different from NPC/Inventory's 1 |
| ReadSaveGame / WriteSaveGame | slots +0x160 / +0x168 | Inherited eCEntityPropertySet implementations |
| HandleDeprecatedProperty | slot +0xa8 | Inherited bCObjectBase handler, returns false |

The authored two-byte payload is not a claim about saved-game bytes or compatibility.
The existing native selection proof in `notes/savegame-payloads.md` already establishes that
relevance 2 writes/reads the complete accessor property object, whereas relevance 1 dispatches
the separate SaveGame methods. `data/savegame-sets-rev2045.json` accordingly records Dialog as
an Object profile, type 55. This work reuses that proof; semantic old-save impacts and final-save
conditions for authored Dialog edits still need a policy.

The eleven accessors expose EndDialogTimestamp (+0x20), SaleModifier (+0x24),
PurchaseModifier (+0x28), TradeEnabled (+0x2c), TeachEnabled (+0x2d), TeachSkills (+0x30),
TalkedToPlayer (+0x40), PartyEnabled (+0x41), MobEnabled (+0x42), SlaveryEnabled (+0x43)
and PickedPocket (+0x44). Runtime TalkingTo (+0x48) and TalkedToBy (+0x58) are separate
native state, not authored proxy fields added to this schema.

TeachSkills is a `bTObjArray<class gCSkillRange>`. Each embedded object has object version
201, property-list version 201, three fields (MinValue/MaxValue `long`, Skill
`bTPropertyContainer<enum gESkill>`, each v30) and class data u16 201. Skill is inherited
from gCSkillValueBase at +0x08; MinValue/MaxValue are +0x18/+0x1c. Native accessor offsets,
registration stores and range OnRead/OnWrite vtable slots are checked. The latter inherit
SharedBase bCObjectBase's reader/writer (0x7b910 / 0x7b8e0), whose entire bodies are checked.

## Mounted corpus and read-only schema

`examples/dialog_survey GAME` reads the effective mounted inputs, verifies byte-identical
LRENT/TPLE round trips, inspects Dialog headers/layouts/values/peers, and rereads each input
to detect changes during inspection. It also decodes and unchanged-writes each Dialog
property, requiring identical payloads and string tables, including embedded ranges.

Snapshot: 3092 documents, 1501 Dialog sets (1135 layer / 366 template). All use object
v1 / 1 / 1 / 1 / 0 / class v1 / u5=201, property-list v201, field v30 and class data `[1, 0]`.
There are exactly two property lists:

| Layout | Sets | Fields |
|---|---:|---:|
| Current | 1438 | 11, includes SaleModifier/PurchaseModifier |
| LegacyTradeCategory | 63 | 10, TalkedToPlayer first; TradeCategory instead of the modifiers |

`gETradeCategory` is absent from the reviewed native Game/SharedBase binaries. No current
accessor exists and the class uses the base deprecated handler. The old wire type/number
remains raw, without an alias or new default domain; it is not a modifier conversion.

Interaction occurs beside all 1501 Dialog sets. NPC, Inventory, Skills, Party, Navigation,
ScriptRoutine, CombatSystem and Damage each occur 1209 times; CharacterMovement occurs 1208
times, NavOffset 292 times and Book 32 times. These are aggregate peer counts, not a proof
that all those peers coexist on the same 1209 owners. Character and furniture/book owners must not acquire
the same peer policy just because they share Dialog. One old test owner has no collision
or illumination peer. Save flags and full peer/value counts are in `survey.json`.
Layer SaveGameRelevant is 1 on 893 owners, 0 on 207 and absent on 35. The initial NPC/Item
addition envelope cannot simply be inferred from all existing Dialog owners.

All authored EndDialogTimestamp, TalkedToPlayer and PickedPocket values are zero/false;
MobEnabled and SlaveryEnabled are false. PartyEnabled is true twice, TeachEnabled twelve
times. 1318 sets have empty TeachSkills; populated ranges may remain present when teaching
is disabled. Current PurchaseModifier is always 1; SaleModifier is 0.2, 0.3 or 1.
These observations describe stock inputs, not permission to transfer gameplay state.

`dialog::check_dialog_schema` checks both exact lists, headers/version, typed encodings and
every embedded range's full header/list/class payload. It returns the layout and raw skill
numbers/min/max. Missing, duplicate, reordered, unknown or mistyped fields, invalid values,
nonfinite floats, bad range metadata and extra/truncated data refuse without modifying input.
Unknown historical TradeCategory numbers remain readable. Neither schema acceptance nor a
known gESkill number establishes a safe edit donor, valid gameplay range or compatible owner.

## Native consumers (step 2)

`tools/check-gameplay-dialog-consumers.py` hashes Game.dll, Engine.dll, Script.dll and
scripts/Script_Game.dll. It scans constant EDX type 55 followed by entity vtable +0x198
(MOV and reviewed zero-register LEA forms); a gap of 16 versus 64 bytes gives identical
sites. This is a bounded static pattern, not exhaustive dataflow: exported GetPropertySet
calls, computed IDs and cached/direct fields are outside it. `.pdata` ranges identify code
fragments; a nearest export is only a label where the containing function is not established.

### Game.dll

23 matches: 15 have a local RAX result test; five InfoCommand setters use the checked nullable
dynamic cast then test its result; one keeps the result in R14 and tests it after destroying
a temporary entity proxy. The cast helper's null-input branch is checked separately.

The two remaining paths have concrete unchecked receivers:

| Lookup return RVA | Use |
|---|---|
| 0x8b4ef3 | RuntimeInfo::OnDelivery immediately uses Dialog's vtable and clears Party/Slavery/Mob flags |
| 0x8b62dc | RuntimeInfo::OnEndInfo immediately uses Dialog's vtable and updates those flags |

Removing Dialog from an addressed dialogue participant therefore has a potential null-dereference
path; no crash was induced or complete reachability proof attempted. Info condition getters and EndInfoSystem's two scanned lookups check
the Dialog result. The five guarded setters are SetMobEnabled, SetPartyEnabled,
SetSlaveryEnabled, SetTeachEnabled and SetTradeEnabled.

CanTeachSkill (0x8a1630) checks the speaker Dialog (0x8a167b) and the learner Skills
(0x8a16cf), then compares the prospective skill value inclusively with a matching range's
min/max (0x8a172a). Skills belongs to the learner here; this is not evidence that every
Dialog owner requires a Skills peer. The condition indexes native skill arrays using its
authored Info skill, a separate operand from a range's Skill; accepting arbitrary enum
numbers as future edit donors would still need its own policy.

Five Dialog geometry/lifecycle callbacks are inherited from eCEntityPropertySet:
IsVisual, IsPhysicRelevant, OnEnterProcessingRange, GetBoundary and OnUpdatedWorldMatrix.
The tool checks their vtable thunks/import names, without granting edits of retained peers.

### Script.dll and Script_Game.dll

Script.dll has 34 matches in 27 exported wrapper groups (IsValid, six dialogue-state methods
and twenty property wrappers). Each group's first lookup tests the result immediately.
Seven repeated lookups inside a wrapper rely on that entry condition; this is not a proof
that every individual lookup is independently guarded or a complete dominance analysis.
Missing Dialog makes IsValid/state queries false, property writes no-op and numeric reads zero.

Script_Game has 43 IAT calls to five imported PSDialog APIs grouped under 37 nearest exports:
set PickedPocket/PartyEnabled/MobEnabled and get/set EndDialogTimestamp. They occur in AI,
routines, interaction helpers, transformations and quest callbacks. Addresses/imports are in
`consumers.json`. A caller can operate on its actor, self, other or a named quest NPC; this
list is not an unconditional Dialog requirement for every owner of a matching Interaction
script. Engine.dll/Script_Game have no matches for the reviewed direct type-55 pattern,
which does not establish absence of other consumers.

## Reproduce and continuation

From the repository:

```powershell
python -I tools/check-gameplay-dialog.py --game .. --out build/tests/gameplay-dialog-development/native.json
python -I tools/check-gameplay-dialog-consumers.py --game .. --out build/tests/gameplay-dialog-development/consumers.json
```

From `rust/` (use two build workers and BelowNormal process priority):

```powershell
cargo test --workspace --jobs 2
cargo run --release --jobs 2 -p risen-formats --example dialog_survey -- ../.. > ../build/tests/gameplay-dialog-development/survey.json
cargo run --release --jobs 2 -p risen-formats --example gameplay_dialog_check -- ../.. > ../build/tests/gameplay-dialog-development/dialog-check.json
```

Fixtures cover both lists, typed unchanged writes (including populated nested ranges),
raw legacy enum preservation and numeric-edit refusal without a domain, malformed root/nested
headers, field lists and values. Mounted verification is separate from fixture coverage.

Steps 1-2 validation: all 1501 sets and 443 embedded skill ranges pass the schema; 16448 typed unchanged
property writes preserve bytes and string tables, and all 3092 documents round-trip and reread
exactly. All 412 workspace tests pass (five new Dialog tests; one existing ignored test).
Clippy on the library/new example completes with the same 29 existing library warnings and
none in new code. Both native reports reproduce byte-identically. Evidence is under
`build/tests/gameplay-dialog-development/` (`survey.json`, `native.json`, `consumers.json`,
workspace and Clippy logs). The initial sandboxed workspace run was refused while creating
an existing example's `.d` file; the authorized rerun outside the sandbox exited 0.
Builds used two workers/BelowNormal priority. No operation census or manual test is claimed.

## Constrained edit profile (step 3)

### Donors and replacements

`dialog::validate_dialog_donor` accepts only the complete current field list. SaleModifier is
one of the observed 0.2/0.3/1.0 values; PurchaseModifier is 1.0. EndDialogTimestamp is zero;
TalkedToPlayer, PickedPocket, TradeEnabled, MobEnabled and SlaveryEnabled must be false.
This same fresh-state rule applies to the replaced/removed set: replacing runtime state is
not a migration policy. PartyEnabled is an observed authored binding and stays unchanged
on replacements, as do MobEnabled/SlaveryEnabled.

TeachSkills contains distinct, known gESkill numbers and exactly the 44 observed skill/min/max
triples in `TEACH_RANGES`. The operation census requires set equality between that table and
all mounted observations. This initial allowlist is not a universal numerical cap or permission
to use every known skill as a teaching range. TeachEnabled and the range list may change on
an existing NPC owner. A Dialog with teaching/ranges/party capabilities needs a pre-existing
NPC; the existing NPC Inventory dependency remains required. CanTeachSkill's learner-side
Skills lookup is not turned into an unsupported teacher-side Skills requirement.

Historical lists remain readable, but cannot be copied as donors. A fresh historical target
can be explicitly replaced by a complete current donor; TradeCategory is dropped with the old
set, never aliased or numerically converted into a coefficient. The census treats its absent
modifiers as the checked native default 1.0 when distinguishing real metadata changes from
layout-only conversions.

All reviewed character/furniture peers stay byte-identical for a Dialog-only replacement.
The owner survey now records actual peer combinations: the 1209 NPC owners share Inventory,
Skills, Party, Navigation, ScriptRoutine, CombatSystem and Damage; one lacks CharacterMovement.
The 292 non-NPC owners are furniture/book-style combinations, six with Animation and six
with audio/Effect. All 1501 owners have Interaction. The earlier aggregate counts alone were
not used as evidence of these combinations. No mounted owner has duplicate teaching skills.

### Presence changes

Add/remove requires an unnamed owner with an existing strictly readable, scriptless Interaction
and no `CHARACTER_PEERS` (including NPC, Animation, movement, combat, navigation, routines,
party, skills, Effect and legacy Focus). This is neutral metadata authoring, not actor creation.
All root/nested names from `interaction_script_names` are checked; this conservative survey
also includes the root FocusNameBone string, which must be empty for a presence transition.
Unknown/nonempty bindings refuse rather than
being inferred safe from a caller using another actor. Every stock Dialog owner has scripted
Interaction bindings; do not infer successful real-owner removals from fixture cycles.

Additions need explicit layer SaveGameRelevant=1 or the already reviewed template flags
[1]/[3]/[4]=1. Existing false/absent layer flags are preserved by replacements. Dialog has no
geometry/bounds of its own: additions do not set unknown_b3, and removals preserve all entity
flags, poses and bounds. Removal additionally refuses incoming GUID/name references, including
self/creator links. The unnamed restriction reuses the four checked native empty-name
registration gates in `tools/check-gameplay-npc-consumers.py`; this does not claim exhaustive
compiled-script/Info GUID coverage or compatibility with existing saved runtime participants.

### Final composed save

Every changed Dialog plan requires a mounted reference snapshot. Its SavePolicy is attached
to the ordinary document transaction and checks the final authored owner, not only its class
names. It retains the intended Dialog presence, current donor values, character/script/name
restrictions, required Interaction/NPC/Inventory conditions, party bindings and addition save
envelope. Retained peer property objects and their full string-table prefix stay unchanged;
late edits of a peer's values or string meanings refuse. This intentionally keeps the initial
profile limited when composing it with other edits of that owner's peers.

Late names, actor systems, scripts, invalid modifiers/teaching capabilities, missing Interaction,
duplicate classes, changed peer values and bad save flags refuse before backup/write. Removal's
isolation guard additionally sees new incoming references from a merged document. No Dialog
save decoder or saved-value rewrite is introduced: relevance 2 can restore saved Dialog values,
and the ordinary offline-authoring/save-compatibility boundaries still apply.

Standalone `--out` saves carry the opened virtual source on the document change. Reference
guards assess those staged bytes as the source's hypothetical final state, while installed
inputs remain unchanged. The mapping is retained when standalone outputs are merged, so a
second staged document introducing an incoming link still blocks removal. Multiple outputs
for one virtual source refuse before writing. This fixes the initial Dialog staging failure,
where the presence check incorrectly inspected the unchanged installed source.

The whole task 2.2 remains open for other gameplay classes. No game files were installed and
no manual result is claimed.

### Step-3 validation and resume

The mounted operation census attempts every one of the 1501 owners. All 1438 current-list
donors pass policy and exact no-op replacement (1100 layers / 338 templates); the 63 historical
lists refuse as donors. There are 1499 replacements with real metadata differences (1134 layer /
365 template), with exact retained peers/geometry/unrelated bytes after excluding only appended
unused strings. Their decoded metadata equals the selected donor, and the 44-range allowlist
equals the complete corpus observations. Layout-only conversions are not counted.

The two remaining owners have no differently configured stock donor with the same Party binding;
that is a bounded stock-donor coverage limit, not a failed byte check. All 1501 removals refuse
by character/script rules; no eligible stock addition owners exist. 6004 attempts to use sampled
historical donors all refuse. All 3092 inputs round-trip exactly and are reread unchanged.

Successful additions/removals come from independent LRENT/TPLE fixture save cycles. These restore
baseline bytes after discarding only appended unused strings; the geometry flag stays 0 in the
layer fixture. Tests also save a changed Dialog on an existing actor and check atomic refusals
for late incoming references, scripts, names, actor peers, bad flags, missing Interaction,
unreviewed modifiers/capabilities, duplicate classes, changed peer fields/string meanings and
Party binding changes on an existing actor. Refusals leave files and backup counts unchanged.

The final workspace run passes 419 tests (one existing ignored test), including all 12 Dialog
tests and standalone LRENT/TPLE saves. The composed-output tests check late incoming links
and duplicate virtual sources before any staged directory is created. Clippy on the library/two examples
retains 29 existing warnings and no new warnings. Native wire/consumer reports reproduce exactly;
the native default stores and the four empty-name registration gates are rechecked. Prior
NPC/Inventory/StateGraph operation censuses were not rerun in this step.

Evidence: `dialog-check.json`, `owner-survey.json`, `policy-{workspace,final,clippy}*`,
`policy-native.json`, `policy-consumers.json`, `empty-name-proof.json` and
`staged-{before,after}-tests.txt` in
`build/tests/gameplay-dialog-development/`. All builds/censuses used two workers/BelowNormal
priority. Continue task 2.2 with Damage/Door and the remaining character/system classes.
