# Skills property-set review

OpenSpec `editor-core-property-coverage` 2.2b, steps 1–2 (2026-10-27): native wire, strict
read-only inspection and bounded consumer/owner/save review. Donor policy and runtime tests
remain open; no edit profile is enabled.

## Reproduce

From the repository root, with release `skills_survey` and `gameplay_set_survey` examples:

```powershell
python -I tools/check-gameplay-skills.py --game .. --out build/tests/gameplay-skills-development/native.json
.\rust\target\release\examples\skills_survey.exe .. > build/tests/gameplay-skills-development/survey.json
.\rust\target\release\examples\gameplay_set_survey.exe .. gCSkills_PS > build/tests/gameplay-skills-development/generic-survey.json
python -I tools/check-gameplay-skills-consumers.py --game .. --out build/tests/gameplay-skills-development/consumers.json
.\rust\target\release\examples\skills_owner_survey.exe .. > build/tests/gameplay-skills-development/owner-survey.json
```

Repeat each command with a `-repeat.json` output. `result.json` beside the reports records
test totals, identical-report checks, unchanged generic census fields and executable hashes/times.
The scripts and examples read the installed binaries/resources without modifying game files.

## Native project wire

- Type **86 (0x56)**, current class version **4**, vtable Game+0xf50ff0. Ten concrete
  version/wire/lifecycle/save slots are checked against the pinned Game.dll SHA256.
- `StaticConstructor` (+0x9778d0) registers **no ordinary properties**. The 34 editor native
  converters (`GetNativePropertyCount` +0x9770e0, `GetNativePropertyAt` +0x976ee0) retain a
  gESkill index and use 128-byte metadata entries; they are not a serialized property list.
- `OnWrite` (+0x976c20) writes u16 **4**, then **136 raw bytes** from +0x20: 34 little-endian
  signed `long` base values, indexed by the existing gESkill IDs **0..33**. No inherited
  rendering byte or modifier array follows this payload. Total project class data: **138 bytes**.
- `OnRead` (+0x976c70) rejects version 0. Versions 2/3 read **140 bytes** (35 words) into a
  temporary and copy only the first 136 bytes to +0x20; the last word is discarded. Other
  positive versions read 136 bytes directly. The mounted corpus contains only 1 and 4;
  the strict schema accepts their observed matching outer/payload pairs, not the unobserved
  2/3 layout, arbitrary future versions or mismatched pairs.

## Base values, modifiers and saves

`GetSkillBaseValue` (+0x977b50) reads signed long at +0x20 + index*4;
`GetSkillModifyValue` (+0x977550) reads the separate +0xa8 array. These raw accessors do not
check the index. `GetSkillValue` (+0x978070) sums both and uses per-skill min/max logic;
HP/MP maxima and XP depend on other skills. This is not a general independent edit domain.

The constructor (+0x9778a0) calls `SetToDefaults` (+0x9770f0); all 34 metadata default loads,
base stores and zero modifier stores are checked. `Invalidate` delegates to the same routine;
`PostInitializeProperties` only delegates to the base. The project payload does not contain
modifier values. No native default/min/max table is inferred from the corpus here.

Save relevance is **1**, but the existing save profile is **Native**, not Object.
`WriteSaveGame` (+0x976b30) writes version 4 and **both** 136-byte arrays; `ReadSaveGame`
(+0x976bb0) reads both only for versions >2. This 274-byte native save payload is distinct
from the 138-byte project class data. Saved runtime interpretation and donor/save compatibility
need the remaining consumer/policy steps; the existing savegame reader was not changed.

## Read-only schema and corpus

`property_sets::skills::check_skills_schema` returns `SkillsData { version, base_values }`.
It requires the exact observed object/property headers, an empty ordinary list, raw 138-byte
class data and matching versions 1/1 or 4/4. Every signed bit pattern stays readable; refusing
a header/layout preserves the original object. Inspection does not enable a structural edit
profile, migrate versions or manufacture modifier values.

All **2715** mounted sets pass (2253 layer NPCs, 443 template NPCs, 19 template Items):

- **78** version 1/1, **2637** version 4/4; the generic survey's previous fields are unchanged.
- **92,310** base words decoded, **2715** payloads reconstructed byte-for-byte, **141** distinct
  base profiles; all **3092** input files reconstruct and re-read identically.
- Twelve negative values are **-1**, twice in each of the six protections. First sample:
  `World/Outdoor/Dungeons/Blue_Dungeon_Don/BD_Don_Monster.lrent#11`. They are preserved,
  not treated as permissions to set arbitrary values or converted to unsigned maxima.
- Native, specialized and generic reports each repeat byte-for-byte.

Three new tests cover signed extrema/all words, every truncated payload length and extra tails,
unreviewed/mismatched versions, missing bodies, wrong classes/indices, headers and nonempty lists,
with original bytes retained. All **453** workspace tests pass (one existing ignored).
Release examples are from **09:55:45**; Clippy has exactly the same **29** library diagnostics
as the previous report and no new diagnostics. No game deployment or runtime success is claimed.

## Native consumers (step 2)

`tools/check-gameplay-skills-consumers.py` pins Game/Engine/Script/Script_Game SHA256s,
constant type86 lookups, IAT uses and the key downstream instructions. Gaps128/256 agree;
gap16 misses the register-save gap in GetStyle. Three zero-based LEAs have their zero
register definitions pinned. The scan covers **30 Game**, **35 Script**, zero Engine and
zero Script_Game constant-ID calls. The nullable PSSkills tail accessor is pinned separately.

Twenty-four Game results have a local RAX test. Six do not:

| Result RVA | Path | Evidence and limit |
|---|---|---|
| 0x7f77a9 | CombatSystem::GetStyle | Null-safe RTTI produces a nullable pointer; R15 passes it to GetValidWeaponConfig, which reads base/modifier arrays without testing Skills when a matching configuration has a valid skill requirement. Cast safety is not caller safety. |
| 0x887598 | Info BoostAttribs | Saved R12 passes to ModifySkillValue on valid boost branches, without a local null test. |
| 0x89e3bb | Info Teach | Saved RSI passes to ModifySkillValue without a local null test. |
| 0x8b5c35 | RuntimeInfo::PrepareExecute | A fresh player lookup is followed by a direct LP base read at +0x30 and a setter. Earlier tests belong to branch-dependent checks, not a proven guard of this use. |
| 0x971b2a | Session::StopControlNPC | R14 is retained for SetSkillBaseValue without a local null test. |
| 0x971b54 | Session::StopControlNPC | Saved RBX+0x20 is read immediately; the path also divides by effective max HP. Both participants' Skills are assumed on this path. |

These are reachable instruction paths under their caller conditions, not observed runtime
crashes or a complete caller CFG. They make an unrestricted removal policy unsuitable.

Script.dll has **17 export-labelled groups** whose first lookup is tested immediately;
other untested lookups are repetitions in those groups. All **34 named getter/setter pairs**
are checked to delegate with fixed indices 0..33 to GetTotal/SetBase. GetTotal and GetBase
return **-1** when the set is absent; setters return without changing anything. Generic
callers' arbitrary indices are not validated by these thin wrappers, and the native raw
array accessors have no index guard. Repeated-lookups/export labels are bounded evidence,
not a whole-method or reentrancy proof.

IAT census: Script.dll **7 imports / 15 labels / 21 sites**, including six tail jumps;
Script_Game **18 imports / 102 labels / 221 sites**, no tail jumps. This includes the static
FindNextSkill helper and metadata calls, not just actor reads. Consumers include combat,
equipment requirements, damage/healing/death, trade/crafting checks, chapter tuning and XP.

## Runtime and save consequences (step 2)

- `PSSkills::GetProtection` delegates to GetTotal. In Script_Game `DoDamage`, protection is
  subtracted, then a negative returned protection selects zero computed damage (+0xd81aa).
  A missing set's -1 fallback can therefore change combat behaviour despite null-safe
  wrappers. This establishes the negative-result branch, not universal behaviour of every
  authored negative number after native min/max processing.
- Native GetSkillValue sums base/modifier arrays and clamps only on the max-positive path.
  GetSkillMaxValue uses Stat_HP (5) for current HP (0), Stat_MP (6) for current MP (1), and
  level (2) for XP (3). Percentage getters divide current by maximum without a local zero
  check. These fields are not independent integer sliders.
- SetSkillBaseValue may clamp against metadata/max, invokes the named
  `OnPlayer_Change_SkillBase` script for `PC_Hero`, writes the base, invokes an optional native
  changed callback and can adjust current HP/MP after maximum changes. The named script
  forwards the [skill, old, new] payload to Achievement. SetSkillModifyValue writes the
  separate array and has callback/max-current coupling too. The optional native callback's
  registration target is not established here.
- Script_Game's `OnSkillChangedCallback` has an XP branch that can change level, LP and
  current/max HP. `SetSkillsToLevel` explicitly sets level and current/max HP (HP = level*30).
  `OnEnterProcessingRange` has a conditional non-player HP refill. These pinned uses show
  runtime mutation; they do not prove the complete script callback registration/load order.
- The current Native save payload, when applied, restores **both** base and modifier arrays,
  replacing project-loaded values; ReadSaveGame versions <=2 read neither array. Raw project
  OnRead does not run the setters or reproduce their script/callback effects. No savegame
  migration or existing-save compatibility is implied by an authored file replacement.
- Skills uses inherited property-notify, enter/exit/process/post-read/world-matrix callbacks
  (six thunk slots pinned). Adding the raw set does not establish an actor's missing systems.

## Owner census (step 2)

`skills_owner_survey` inspects all **3092** byte-identical inputs and re-reads them unchanged:

- **2715** Skills owners: 2253 layer NPCs, 443 template NPCs and 19 template Items/body parts.
  The Item owners have nonzero base profiles; they are not neutral metadata fixtures.
- Three NPCs lack Skills: the Testlevel_Monstertest Tideworm instance, and Inferno/Tideworm
  templates. They also lack CombatSystem, ordinary Navigation/Movement and Party. NPC alone
  is not a justified requirement for Skills. All inspected CombatSystem, Movement, Navigation
  and Party owners have Skills; co-occurrence does not authorize construction or removal.
- Twelve ScriptRoutine owners lack Skills: the three special NPCs plus system World_MCP,
  TitanPlate and It_Cast_Light owners. Routine presence alone is not an owner requirement.
- **49** NPC owners have authored Stat_HP <=0, including placed Skeleton_BoneHeap/LieDead/
  SitDead examples. Their preserved state must not be automatically repaired or used as a
  universal safe numeric domain.

Consumer and owner reports repeat byte-for-byte; step 1's native wire and specialized survey
reports remain byte-identical. The owner example builds and Clippy has the same **29** prior
library diagnostics with none added. Rust library code is unchanged and Cargo tests were not
rerun in this evidence-only step. Step 2 summary: `consumers-result.json` beside the reports.

## Value domain (step 3a)

Reproduce (outputs in `build/tests/gameplay-skills-development/step3/`, each repeated byte-for-byte):

```powershell
python -I tools/check-gameplay-skills-domain.py --game .. --out build/tests/gameplay-skills-development/step3/native-domain.json
.\rust\target\release\examples\skills_domain_survey.exe .. > build/tests/gameplay-skills-development/step3/domain.json
```

**Native table.** The Game.dll static initializer (+0x478900) fills `ms_arrSkillInfos` (+0x127f910,
34 entries of 0x80) through +0x7355a0: +0 min, +4 max, +8 default. The check evaluates the
constant argument registers of all 34 calls and requires equality with `skills::NATIVE_RANGES`:

| Index | Skills | min | max | default |
|---|---|---|---|---|
| 0, 1 | Atrib_HP / Atrib_MP (current) | 0 | -1 | 2000 / 1000 |
| 2 | Stat_LV | 1 | -1 | 1 |
| 3, 4 | Stat_XP, Stat_LP | 0 | -1 | 0 |
| 5, 6 | Stat_HP / Stat_MP (maximum) | 0 | -1 | 2000 / 1000 |
| 7–9 | STR, DEX, INT | 0 | 200 | 100, 100, 0 |
| 10–15 | six protections | -1 | -1 | 0 |
| 16–20 | combat Sword..CrossBow | 0 | 10 | 1 (Sword), else 0 |
| 21 / 22–24 | Magic_Circle / Fireball, Frost, Missile | 0 | 4 / 10 | 0 |
| 25, 27, 28, 31 | Smith, Lockpick, Pickpocket, Alchemy | 0 | 3 | 0 |
| 26, 29, 30, 32, 33 | Mining, Sneak, Acrobat, Scribe, Trophy | 0 | 1 | 0 |

**Clamps.** `GetSkillValue` sums base+modifier; only if `GetSkillMaxValue` > 0 it clamps to that
maximum and then raises to the info min. With a maximum <= 0 neither clamp applies (protections,
LV, LP, and HP/MP when their Stat maximum total is <= 0). `GetSkillMaxValue` maps current HP→Stat_HP,
current MP→Stat_MP, XP→`trunc(250*(LV+1)*(LV+2))` (single floats, result in a 32-bit register), and
other indices to the info max. The No Limits mod raises some maxima at runtime; the table above is
the unmodified game. The Script.dll percentage getter uses float `divss`: a zero maximum yields an
undefined integer result, not a hardware fault, but it is still a broken state.

**XP and level.** Script_Game `GetXPNext` (+0xb23d0, proxy name pinned) uses the same formula.
`OnSkillChangedCallback` compares the XP total with it only when XP changes through the setter;
at XP >= GetXPNext it raises LV by 1, LP by 10, Stat_HP and current HP by 12 and prints
`GO_LevelUp`. Raw project OnRead does not run this. `SetSkillsToLevel` is a quest script
convention (HP = LV*30, combat tiers by level), not an invariant: 627 sets differ.
`xp_next` exceeds `i32::MAX` from LV 2930 (native max conversion would overflow).

**Corpus** (2715 sets, 3092 inputs unchanged): no value exceeds a positive native max; no
current HP/MP exceeds a positive maximum; XP and LP are 0 everywhere; 53 NPC sets have LV 0
(below native min 1, includes system/test owners); 49 NPCs have Stat_HP <= 0 and current MP > 0
with Stat_MP 0 (the same owners, sample Harbour_Town_Events#182); 2004 sets have Stat_MP 0
(ordinary non-casters); 4 have current HP below maximum; the 12 authored -1 protections are the
two Blue_Dungeon_Don monster sets.

### Rule table for edits (3b/3c)

A word is *changed* when its value differs from the recipient's authored value. Unchanged words
are never judged (authored LV 0, -1 protections, the 49 Stat_HP <= 0 owners stay as they are).

1. Owner: NPC only; Item/other owners, add and remove refused; version, headers, empty list exact.
2. Every changed word: `native min <= value`, and `value <= native max` when that max > 0.
   Additionally `value >= 0` (protections: a new -1 is refused; it cancels damage in DoDamage).
3. Indices without a positive native max (0–6, 10–15): changed value <= 1,000,000, so that
   base+modifier sums and HP/MP arithmetic stay far from 32-bit overflow. Changed Stat_LV <= 2929.
4. HP pair, when word 0 or 5 changes: Stat_HP >= 1 and Atrib_HP <= Stat_HP.
5. MP pair, when word 1 or 6 changes: Atrib_MP <= Stat_MP (Stat_MP 0 allowed only with Atrib_MP 0).
6. Level, when word 2 or 3 changes: Stat_LV >= 1 and Stat_XP < xp_next(Stat_LV). LP (4) only rule 2.
7. A whole-set copy from another NPC is a replacement of all 34 words under the same rules,
   so a donor carrying LV 0 or Stat_HP 0 into a recipient with other values is refused.

## Scope and next step

This review does not exhaust computed IDs, cached/inlined/direct pointer users, runtime
reachability, all generic-index callers, script registration, whole CFGs or native world/save
load order. It does not prove live mutation, actor construction or save compatibility.

## Edit profile and census (steps 3b-3d)

`skills::check_skills_values` applies the rule table; `skills::SavePolicy` requires an existing
set on an NPC owner without Item and with reviewed peers, the same version, and byte-identical
wrappers outside the 34 words. Planners refuse presence and mixed edits and need a project
snapshot. The final composed save rechecks frames, string prefix, owner/ancestor envelope and
the rules (`tests/property_sets/skills.rs`, `skills_final_policy_*` unit fixture: 11 late changes
refuse from the Skills policy, the file stays unchanged, no backup).

```powershell
.\rust\target\release\examples\gameplay_skills_check.exe .. [fresh-stage-dir] > build/tests/gameplay-skills-development/step3/check.json
```

Census: 3092 exact inputs; 2715 no-ops; 2696 self-derived STR +-1 replacements (2253 layer /
443 template) change only word 7 and reparse exactly; refusals: 19 Item owners (body-part peer
review), 2715 STR 201, 2715 removals, 3 additions to NPCs without Skills. One real layer and one
template saved to a stage and restored; the full report repeats byte-for-byte. 459 workspace
tests (one existing ignored); Clippy has the same 29 library diagnostics.

2.2b is complete as an offline profile. No game installation, runtime balance, level-up
behaviour or savegame compatibility test was performed.
