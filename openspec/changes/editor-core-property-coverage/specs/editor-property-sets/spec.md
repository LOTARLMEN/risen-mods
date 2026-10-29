# Spec Delta

## Purpose

Add, remove and replace property sets on layer and template entities with native class IDs,
reviewed layouts and dependency checks, leaving unrelated bytes unchanged.

## ADDED Requirements

### Requirement: Only reviewed set classes are editable
Set operations SHALL accept only classes whose layout and peers are reviewed; any other class SHALL be
refused and the document SHALL stay unchanged.

#### Scenario: Unreviewed physics peer
- **WHEN** a replace touches an entity whose sets include an unreviewed physics peer
- **THEN** the operation is refused and names that class

### Requirement: Unconfirmed enums have no default domain
An enum type without a confirmed definition SHALL preserve existing values byte-for-byte,
SHALL NOT offer named variants or accept a changed numeric value through a default domain,
and SHALL NOT inherit another enum's domain from a renamed or deprecated native field.

#### Scenario: Legacy NPC enum
- **WHEN** a test document declares `gEPlayerCrime` while the current NPC accessor declares `gECrime`
- **THEN** reading and unchanged writing preserve the old type and payload, and a numeric change
  without an explicitly supplied verified domain is refused

#### Scenario: Unknown eEPhysicRangeType number
- **WHEN** a caller sets an `eEPhysicRangeType` value that is not a confirmed variant
- **THEN** the value is refused

### Requirement: Bounds stay valid
A set operation SHALL keep the entity and ancestor bounds consistent and SHALL refuse to remove the
last bounds source unless a reviewed rule covers it.

#### Scenario: Removing the only mesh set
- **WHEN** a remove targets the only set that provides an entity's bounds
- **THEN** the operation is refused

### Requirement: NPC edits preserve reviewed character bindings
NPC donor operations SHALL accept only a reviewed complete field list with known enum values,
null transient/guard entity proxies and fresh authored combat state. Historical NPC lists SHALL
remain readable without becoming editable donors. A replacement SHALL preserve the recipient's
species, gender, voice, animation/effect bindings and damage calculation type, and SHALL leave
all retained peers, bounds and poses unchanged.

#### Scenario: Replacing bravery without changing the actor
- **WHEN** a compatible NPC donor changes bravery while the recipient retains its character peers
- **THEN** only the NPC set changes and all unrelated bytes are preserved

#### Scenario: Donor changes the voice binding
- **WHEN** a replacement would change the recipient's voice binding
- **THEN** the plan is refused and the document stays unchanged

### Requirement: NPC presence changes require a checked metadata owner
NPC additions/removals SHALL refuse retained character systems whose presence transition is
unreviewed. Additions SHALL require the reviewed save envelope and pre-existing Inventory and
Interaction.

#### Scenario: Removing NPC from an animated character
- **WHEN** NPC removal leaves a retained character system such as Animation or CharacterMovement
- **THEN** the operation is refused

### Requirement: NPC removal keeps unindexed script targets protected
NPC removals SHALL require an unnamed owner with no incoming GUID/name dependencies.

#### Scenario: Removing a named NPC metadata set
- **WHEN** a named owner would otherwise qualify for NPC removal
- **THEN** the plan is refused because native Info/quest lookups may address that name

### Requirement: Final NPC saves retain semantic conditions
Every changed NPC plan SHALL use a mounted project snapshot. The final composed save SHALL
retain required peers and absence/name/isolation conditions, refusing atomically before
backups or writes if a condition no longer holds.

#### Scenario: A merged document starts referring to a stripped NPC owner
- **WHEN** an otherwise valid NPC removal is composed with an incoming entity reference
- **THEN** saving is refused before any backup or document write

#### Scenario: A late final state names an unnamed removal owner
- **WHEN** the final transaction names the owner whose NPC was removed
- **THEN** its name condition refuses the save atomically

### Requirement: Dialog donors preserve reviewed authored state
Dialog operations SHALL accept complete current-list donors with reviewed trade coefficients,
known and distinct teaching skills and reviewed ranges. Runtime dialogue/trade/crime state SHALL
be refused. A replacement SHALL preserve party/mob/slavery bindings and all retained peers.
Historical lists SHALL remain readable without becoming donors or aliases of current fields.

#### Scenario: Historical TradeCategory donor
- **WHEN** a caller copies a historical Dialog list containing TradeCategory
- **THEN** the donor is refused without modifying the document

#### Scenario: Replace teaching settings on an existing NPC
- **WHEN** a valid Dialog donor changes teaching settings on a compatible NPC owner
- **THEN** only Dialog changes and every retained peer, pose and bound stays unchanged

### Requirement: Dialog presence changes require neutral metadata owners
Dialog additions/removals SHALL require unnamed owners with scriptless Interaction and no
unreviewed character systems. Additions SHALL require the reviewed save envelope without
changing geometry flags. Removals SHALL refuse incoming GUID/name dependencies.

#### Scenario: Remove Dialog from an actor or scripted furniture
- **WHEN** removal leaves an actor system or a nonempty Interaction script binding
- **THEN** the operation is refused

### Requirement: Final Dialog saves recheck authored conditions
Changed Dialog plans SHALL require a mounted snapshot. The final composed save SHALL retain
Dialog presence, reviewed values, capabilities, names, scripts, required peers and their values,
party bindings, addition save flags and removal isolation, refusing before backups or writes.

#### Scenario: Late script or save-flag edit
- **WHEN** a final transaction adds an Interaction script or disables the required save flag around a Dialog addition
- **THEN** saving is refused atomically

#### Scenario: Late incoming link to a stripped Dialog owner
- **WHEN** another merged document references the owner whose Dialog was removed
- **THEN** saving is refused before any document is written

#### Scenario: Standalone Dialog output
- **WHEN** a changed Dialog document is saved to a standalone output
- **THEN** the reference checks assess that output as the final virtual source and leave installed inputs unchanged

#### Scenario: Merged staged dependency
- **WHEN** another standalone output introduces an incoming link to an owner whose Dialog was removed
- **THEN** the combined save is refused before any output is written

#### Scenario: Conflicting staged sources
- **WHEN** two outputs in one transaction claim the same virtual source
- **THEN** the transaction refuses instead of choosing a final document by output order

### Requirement: Damage donors preserve combat bindings
Damage operations SHALL accept current v78 donors with known stock-authored DamageType values
0..6, null Agressor, zero DamageBonus, unit DamageMultiplier and DamageAmount within 0..200.
Historical v77 sets SHALL remain readable and replaceable without becoming donors. Replacement
SHALL retain DamageType and DamageScript identity and every retained peer; system-owner changes
SHALL be refused. These authored limits SHALL NOT enlarge the general enum edit domains.

#### Scenario: Change a weapon's authored amount
- **WHEN** a compatible current donor changes DamageAmount within the reviewed envelope
- **THEN** the plan changes only Damage and retains the recipient's type, script and peer bytes

#### Scenario: A donor changes the attack script or carries runtime damage
- **WHEN** a donor changes DamageScript identity or carries Agressor, Bonus or Multiplier runtime state
- **THEN** the operation is refused without modifying the recipient

### Requirement: Damage and Door presence changes protect active owners
Damage/Door additions and removals SHALL require unnamed isolated metadata owners with scriptless
Interaction and only reviewed visual peers. Retained actor, weapon, projectile, collision,
navigation, graph and system sets SHALL be refused. Damage presence changes SHALL require neutral
authored values; Door presence changes SHALL require Closed.

#### Scenario: Strip Damage from a combat owner or Door from a physical door
- **WHEN** removal would leave a weapon/actor/projectile system or a door's collision/navigation peers
- **THEN** the plan is refused even if native missing-set accessors check null

### Requirement: Metadata transitions protect hierarchy-based Door discovery
Neutral Damage/Door owners SHALL be direct children of empty roots without children of their
own or template indirection. Planning and final saving SHALL check this independently of GUID
reference isolation.

#### Scenario: A late hierarchy change nests a metadata Door
- **WHEN** the final transaction reparents a metadata Door under another entity or gives it children
- **THEN** saving is refused even if the GUID reference graph is unchanged

### Requirement: Damage and Door additions respect native save relevance
Door additions SHALL require the reviewed relevance2 save envelope without changing geometry
flags. Damage relevance0 SHALL NOT require or manufacture that envelope. Removals SHALL retain
existing geometry and save flags.

#### Scenario: Add Damage to an unsaved metadata owner
- **WHEN** an otherwise eligible metadata owner has SaveGameRelevant=0
- **THEN** neutral Damage addition succeeds without changing that flag, while Door addition refuses

### Requirement: Door status edits preserve physical bindings
Door donors SHALL accept only native Open/Closed values. A change to Status SHALL require the
same unnamed isolated scriptless metadata owner policy as presence changes. Existing physical
doors SHALL retain Status, graph, navigation, collision and pose through donor operations.

#### Scenario: Set Open on a physical door without coordinating its graph
- **WHEN** a donor changes Status while the owner retains collision, mover or navigation systems
- **THEN** the operation is refused

### Requirement: Final Damage and Door saves recheck semantic and wire conditions
Changed Damage/Door plans SHALL require a mounted snapshot. The final composed save, including
standalone outputs, SHALL retain presence, reviewed values, type/script or planned Status bindings,
unchanged peer frames and string meanings, consistent outer class/version headers, neutral-owner
conditions, isolation and required save flags, refusing before backups or writes.

#### Scenario: A late edit changes a wrapper or peer's opaque magic
- **WHEN** a composed save changes an outer class/version header or a retained peer's wrapper bytes
- **THEN** saving is refused atomically

#### Scenario: A merged reference targets a stripped Damage/Door owner
- **WHEN** a merged document introduces an incoming GUID/name dependency to that owner
- **THEN** the entire save is refused before writing any document

### Requirement: CharacterMovement inspection preserves observed version and list distinctions
CharacterMovement inspection SHALL recognize only the four reviewed v79 property lists with
exact headers, types, order and scalar encodings. Historical AniVelocityInertia SHALL remain
distinct from current fields; absent levitation/fall-damping properties SHALL remain absent.
Schema acceptance SHALL NOT by itself authorize donor edits or define numeric edit domains.

#### Scenario: Inspect a historical movement list
- **WHEN** a v79 CharacterMovement set contains the reviewed historical AniVelocityInertia list
- **THEN** inspection reports that layout and unchanged writing preserves its field and missing newer fields

### Requirement: Movement schema refusals preserve original data
Unreviewed movement headers, lists and scalar encodings SHALL produce a schema refusal without
rewriting the object. Signed finite floats SHALL remain readable; nonfinite values SHALL be
refused by typed validation while their original property bytes remain unchanged.

#### Scenario: Negative stock fall deceleration
- **WHEN** a reviewed movement list contains FallXZDecceleration=-2000
- **THEN** inspection accepts its finite encoding without treating its sign as an edit-policy violation

#### Scenario: Invalid scalar or header
- **WHEN** a movement field has a malformed encoding, nonfinite float or unreviewed header
- **THEN** schema inspection refuses and retains the input bytes

### Requirement: Movement donors use complete reviewed tuning profiles
Changed CharacterMovement replacements SHALL use complete current/fresh donors from the exact
reviewed 22-profile catalogue. Recipients SHALL use current profiles or the separately reviewed
missing-field upgrade below. Individual field observations SHALL NOT form independent numeric
ranges. Historical donors, arbitrary mixtures and experimental scaling SHALL remain refused
without changing their readable bytes.

#### Scenario: Scale a stock forward maximum by an experimental factor
- **WHEN** a donor changes only ForwardSpeedMax to 0.75 times its original value
- **THEN** the changed donor is refused unless its entire authored profile is explicitly reviewed

### Requirement: Movement replacements retain actor tuning and bindings
A changed current-list Movement operation SHALL replace that class alone, preserve all 55 non-speed fields,
the forward maximum's exact bits, and its complete wrapper/header. The selected complete tuple's
maxima SHALL be positive and not exceed the retained forward cap. Required actor peers SHALL remain
present, other owner classes SHALL be reviewed, and all retained peer frames, poses and bounds
SHALL remain unchanged. These offline authoring checks SHALL NOT imply runtime compatibility.

#### Scenario: Transfer a correlated side/back speed tuple
- **WHEN** two complete reviewed current profiles differ only in eligible side/back maxima
- **THEN** replacement may change those maxima while retaining the recipient's body, animations,
  voice, acceleration, jump/climb/water/slope settings and every unrelated byte

#### Scenario: Donor changes the Movement wrapper
- **WHEN** the donor changes an outer magic or header in addition to its eligible speed tuple
- **THEN** the replacement is refused atomically

### Requirement: Movement missing-field upgrades preserve initialized state
Upgrades from the exact WithoutFallDampingAndLevitation, WithoutLevitationModifier and
LegacyAnimationInertia lists SHALL retain every existing registered property and wrapper byte
and add only omitted fields with their native PostInitializeProperties bits. The complete result
SHALL belong to the reviewed 22-profile catalogue. The same actor peer and final composed-save
guards SHALL apply.

#### Scenario: Fill an omitted levitation modifier
- **WHEN** a reviewed recipient lacks only LevitationModifier and the unchanged common fields
  plus the exact native default match a complete approved donor
- **THEN** replacement adds only LevitationModifier=0.75 (raw little-endian 0000403f),
  retaining existing fields, peers, wrappers and envelopes

#### Scenario: Fill the omitted damping pair and levitation modifier
- **WHEN** the reviewed recipient also lacks FallXZDecceleration and FallXZDeccelerationWarmUpTime
- **THEN** upgrade adds only the three native defaults: LevitationModifier=0.75 (0000403f),
  FallXZDecceleration=-2000 (0000fac4) and warm-up=0.2 (cdcc4c3e), with all existing fields unchanged

### Requirement: Movement upgrades drop only the natively skipped inertia field
The only property an upgrade MAY drop is the unregistered AniVelocityInertia of the
LegacyAnimationInertia list: the native reader resolves no property for it and discards
exactly its payload. Its value SHALL NOT be transferred to or aliased as another field.

#### Scenario: Upgrade the historical animation inertia list
- **WHEN** a reviewed LegacyAnimationInertia recipient's registered fields plus the three native
  defaults match a complete approved donor
- **THEN** upgrade drops only AniVelocityInertia and adds the three defaults, retaining every
  other existing field, peer, wrapper and envelope; the loaded native state is unchanged

#### Scenario: Simultaneous tuning change or dropped registered field
- **WHEN** an upgrade would also change or drop an existing registered property
- **THEN** the operation refuses atomically and preserves the historical document

### Requirement: Movement presence and other legacy transitions need separate review
The profile SHALL refuse Movement additions/removals, mixed set edits and every historical
transition outside the three checked missing-field upgrades.
Replacement/upgrade evidence SHALL NOT be counted as successful actor construction, removal
or presence cycles. Co-occurrence of the thirteen actor peers SHALL NOT alone authorize addition.

#### Scenario: Remove Movement from an actor
- **WHEN** removal is requested for an existing movement owner
- **THEN** the current profile refuses instead of leaving unchecked native actor consumers behind

### Requirement: Final Movement saves retain exact authored conditions
Changed Movement plans SHALL require a mounted snapshot. Before backups or writes, the final
composed save SHALL retain planned set frames and string meanings, the owner and ancestor
envelopes, hierarchy/context metadata, and uniquely resolved acyclic creator/template binding
chains with their exact frames, envelopes and string meanings. Standalone outputs SHALL be
assessed as their opened virtual source.

#### Scenario: A merged edit changes the creator template
- **WHEN** another document in the transaction changes a retained creator's tuning, peers,
  wrappers, pose, name, strings or hierarchy
- **THEN** the complete save is refused before any backup or document write

#### Scenario: Missing creator behind a scalar candidate
- **WHEN** the recipient's numbers match an eligible replacement but its creator cannot resolve
- **THEN** the changed operation refuses instead of dropping the creator guard

#### Scenario: Late owner or ancestor edit
- **WHEN** the final composed state changes planned tuning, wrappers, flags, pose, names,
  ancestry, template indirection or retained string meanings
- **THEN** the Movement guard refuses the final save atomically

### Requirement: CombatSystem replacements resolve reviewed combat names
Only CombatSpecies, ActiveFightAI and PassiveFightAI MAY change. CombatSpecies SHALL be nonempty
and resolve in the mounted combat species library; each FightAI SHALL be empty (style default)
or resolve case-insensitively in the selected species.

#### Scenario: Change an NPC's combat settings
- **WHEN** a compatible donor changes one of the three combat names to a resolving value
- **THEN** only CombatSystem changes, retaining every peer, bound, pose and wrapper byte

#### Scenario: Unknown species or FightAI
- **WHEN** the selected species is empty/missing or a nonempty FightAI is absent from its list
- **THEN** the replacement refuses without changing the recipient

### Requirement: CombatSystem replacements retain authored state and wrappers
Donors SHALL use the exact reviewed schema/rendering data, FightAIMode zero, null ActiveAttacker
and empty FightVoice. All fields outside the three combat names and complete wrappers SHALL
match the recipient. Retained peers SHALL remain unchanged without gaining edit authorization.

#### Scenario: Donor changes a frozen field or outer magic
- **WHEN** the donor changes FightVoice, FightAIMode, ActiveAttacker or the outer wrapper
- **THEN** replacement refuses without modifying the recipient

### Requirement: CombatSystem presence and Item edits remain refused
Changed CombatSystem operations SHALL replace that class alone on an NPC owner without Item.
The profile SHALL refuse CombatSystem additions/removals, changes on Item owners and mixed
set edits. Inspection and exact no-ops SHALL preserve stock unresolved test names without
repair; they SHALL NOT authorize changed replacements or actor construction.

#### Scenario: Remove CombatSystem or edit an Item body part
- **WHEN** a presence change or changed Item-owner replacement is requested
- **THEN** the operation refuses even when the missing-set accessor itself checks null

### Requirement: Final CombatSystem saves recheck mounted resolution
Changed CombatSystem plans SHALL require a mounted snapshot. Before backups or writes, the final
composed save SHALL recheck the three names against the effective mounted combat library.
Library writes SHALL remain outside the document transaction scope.

#### Scenario: Late library edit invalidates a planned combat name
- **WHEN** the library changes on disk and a planned name stops resolving
- **THEN** the complete save refuses before any backup or write

### Requirement: Final CombatSystem saves retain exact authored conditions
Planned set/peer frames, string meanings and owner/ancestor envelopes and hierarchy SHALL
remain exact. Standalone outputs SHALL be assessed as their opened virtual source. These
offline checks SHALL NOT imply runtime animation, combat balance or existing-save compatibility.

#### Scenario: Late retained peer or owner change
- **WHEN** the final state changes a peer frame, string binding, owner envelope or hierarchy
- **THEN** the CombatSystem guard refuses the save atomically

### Requirement: Skills inspection distinguishes project base values from runtime modifiers
Skills inspection SHALL accept only the observed exact headers, empty ordinary property list
and matching outer/payload versions 1/1 or 4/4 with 34 little-endian signed base longs.
Inspection SHALL NOT manufacture the separate runtime modifier array or by itself approve donor operations.

#### Scenario: Read an observed Skills payload
- **WHEN** a reviewed v1 or v4 project Skills set contains 138 class-data bytes
- **THEN** inspection returns its original version and all 34 signed base values without rewriting

### Requirement: Skills schema refusals preserve authored data
Unreviewed Skills headers, nonempty lists, mismatched versions, historical 2/3 layouts,
arbitrary versions and incorrect payload lengths SHALL refuse without rewriting the object.
Signed values SHALL remain readable without creating numeric edit domains.

#### Scenario: A stock negative protection value
- **WHEN** an otherwise reviewed Skills payload contains protection -1
- **THEN** inspection preserves that signed value and its exact bytes without repairing it

#### Scenario: A historical 35-word layout or extra payload tail
- **WHEN** the payload uses the unobserved 2/3 layout or has extra/truncated bytes
- **THEN** the strict schema refuses and leaves the original object unchanged

### Requirement: Skills replacements follow the native value-domain rule table
Skills replacements SHALL change only the 34 base words of an existing set, keep its version,
headers, empty list and wrapper bytes, and judge only changed words: each SHALL be non-negative,
at least the native min, at most the positive native max (otherwise 1,000,000; level 2929).
Unchanged authored outliers SHALL be kept.

#### Scenario: Raise an NPC's strength within the native maximum
- **WHEN** a self-derived donor changes only strength from 50 to 150
- **THEN** only the Skills set changes and every other word, peer and wrapper byte is retained

#### Scenario: Donor carries a new negative protection or a level-up XP value
- **WHEN** a changed word becomes -1, exceeds its native max, or XP reaches the next-level threshold
- **THEN** planning refuses with the violated rule and the input is unchanged

#### Scenario: Recipient keeps an authored outlier
- **WHEN** a recipient with authored level 0 or max HP 0 has only its strength changed
- **THEN** the replacement is accepted and the outlier words stay unchanged

### Requirement: Skills replacements keep HP, MP and level couplings
When current or max HP changes, max HP SHALL be at least 1 and current HP SHALL NOT exceed it.
When current or max MP changes, current MP SHALL NOT exceed max MP. When level or XP changes,
level SHALL be at least 1 and XP SHALL stay below 250*(level+1)*(level+2).

#### Scenario: Current HP above the new maximum
- **WHEN** a donor lowers max HP below the unchanged current HP
- **THEN** planning refuses with the HP rule

### Requirement: Skills presence, Item owners and mixed edits remain refused
Changed Skills operations SHALL replace that class alone on an NPC owner without Item and with
reviewed peers. Additions, removals and mixed edits SHALL refuse; plans SHALL require a project
reference snapshot.

#### Scenario: Remove Skills or edit an Item body part
- **WHEN** a Skills removal/addition or a changed replacement on an Item owner is requested
- **THEN** the operation refuses before any write

### Requirement: Final Skills saves retain exact authored conditions
Before backups or writes, the final composed save SHALL recheck planned set/peer frames, string
meanings, owner/ancestor envelopes, hierarchy and the rule table. These offline checks SHALL NOT
imply runtime balance, level-up behaviour or existing-save compatibility.

#### Scenario: Late document change after planning
- **WHEN** the final state differs from the planned frames, strings or owner envelope
- **THEN** the Skills guard refuses the save atomically and the target stays unchanged

### Requirement: Party inspection accepts only observed payloads
Party inspection SHALL accept the observed v3 layouts (with or without AutoRejoin) whose class
data is an empty-or-named party string, an IsLeader byte 0/1 and a present owner proxy, and the
exact legacy v1/v2 test payloads. Other versions, lengths and lists SHALL refuse unchanged.

#### Scenario: Read a stock v3 Party set
- **WHEN** a project NPC carries the 28-byte v3 payload with an empty name and its own proxy
- **THEN** inspection reports the layout and member data without changing any byte

### Requirement: Party replacements change only the four plain properties
Party replacements SHALL change only PartyMemberType (0..6, container header kept), Waiting and
AutoRejoin (byte 0/1, AutoRejoin only where present) and PartyArea (empty or an exact,
case-sensitive eCArea_StringProperty_PS name of the mounted project) of an existing v3 set on an
NPC owner (PC_Hero included). Party name, IsLeader and the owner proxy SHALL stay byte-exact;
legacy v1/v2 sets SHALL NOT be editable.

#### Scenario: Make an NPC wait or restrict it to a real area
- **WHEN** a self-derived donor changes only Waiting, or PartyArea to an existing area name
- **THEN** only that property changes and class data, peers and wrappers are retained

#### Scenario: Unknown member type or misspelled area
- **WHEN** a donor sets PartyMemberType 7 or a PartyArea that no area set names exactly
- **THEN** planning refuses before any write, because such an area silences the NPC's infos

### Requirement: Party presence and mixed edits remain refused
Party additions, removals, mixed edits with other classes and replacements without a project
reference snapshot SHALL refuse.

#### Scenario: Remove Party from an NPC
- **WHEN** a Party removal or addition is requested
- **THEN** the operation refuses before any write

### Requirement: Final Party saves recheck rules and project areas
Before backups or writes, the final composed save SHALL recheck planned set/peer frames, string
meanings, owner/ancestor envelopes and the rule table, and SHALL recheck a changed PartyArea
against the areas of the final merged project. These offline checks SHALL NOT imply runtime
party behaviour or existing-save compatibility.

#### Scenario: A merged edit removes the planned area
- **WHEN** the same transaction drops the area name or deletes the document that defines it
- **THEN** the Party guard refuses the save atomically and every target stays unchanged

### Requirement: ScriptRoutine inspection preserves current and legacy layouts
Inspection SHALL accept only the seven reviewed property lists, exact headers, class version 1
and u16-only class data. Runtime AI state and legacy Action/LockDamageInterrupt fields SHALL
remain readable without gaining edit authorization. Exact document no-ops SHALL preserve
stock invalid or absent Routine names without repair.

#### Scenario: Inspect a legacy routine or a stock unregistered name
- **WHEN** an observed legacy list or a Routine named Rtn_Titan is read and written unchanged
- **THEN** all original bytes are retained, without aliasing Rtn_Titan to a registered routine

### Requirement: ScriptRoutine replacements change only a reviewed start script
Changed replacements SHALL use one of the four current lists and change only Routine on an
NPC owner, including PC_Hero, without Item and with reviewed retained peers.
Every runtime property, wrapper and class-data byte SHALL remain unchanged. Self-derived
donors that append strings SHALL retain all existing string indices, including duplicates.

#### Scenario: Append a new routine name to a table containing duplicates
- **WHEN** a self-derived donor appends Rtn_Player to the exact recipient string pool
- **THEN** only Routine changes and duplicate name/value indices in retained fields stay exact

### Requirement: Routine names follow the reviewed native domain
The old and new names SHALL be present and nonempty; the new name SHALL exactly equal
ContinueRoutine or one of the 30 reviewed Script_Game Rtn_* registrations. An unregistered
old name MAY be replaced. Case and whitespace variants SHALL NOT become aliases.

#### Scenario: Replace a stock unregistered start script
- **WHEN** a compatible NPC donor replaces Rtn_Titan with Rtn_Titan_01
- **THEN** the replacement is accepted and only the Routine proxy value changes

#### Scenario: Choose a different registered script or edit runtime state
- **WHEN** a donor uses GetXPNext, a case/whitespace variant of Rtn_Player, an empty/absent name,
  fills an absent Routine, changes TaskTime/LockAIResult, or changes the current property list
- **THEN** the changed replacement refuses without writing the document

### Requirement: ScriptRoutine presence and mixed edits remain refused
ScriptRoutine additions, removals, changed legacy/non-NPC replacements and mixed edits with
other classes SHALL refuse. Changed plans SHALL require a mounted project snapshot. Retained
actor peers SHALL NOT gain edit authorization through this replacement profile.

#### Scenario: Remove the routine set or replace it on a system owner
- **WHEN** a presence change or changed non-NPC replacement is requested
- **THEN** the operation refuses before any write

### Requirement: Final ScriptRoutine saves recheck exact authored conditions
Before backups or writes, the final composed save SHALL recheck planned set/peer frames,
string meanings, owner/ancestor envelopes, hierarchy and the Routine rules. Standalone
outputs SHALL be assessed as their opened virtual source. These offline checks SHALL NOT
imply runtime AI behaviour or existing-save compatibility.

#### Scenario: Late routine, owner or peer edit
- **WHEN** the final state changes the planned Routine, runtime values, peer presence/frames,
  string bindings, owner envelope or ancestry
- **THEN** the ScriptRoutine guard refuses atomically with every target unchanged and no backup

### Requirement: Effect inspection preserves observed project layouts
Effect inspection SHALL accept only the four reviewed v1 property lists, exact envelope and
u16-only class data. Absent historical fields, empty effect names, raw enum values and unordered
Range1 pairs SHALL remain distinct and unchanged. Inspection SHALL NOT enable donor edits,
resolve names or manufacture the separate Enabled-only native save payload.

#### Scenario: Inspect a historical Effect list with descending range endpoints
- **WHEN** a reviewed list lacks quality or target fields and contains SecondsBetweenRepeats (40,15)
- **THEN** inspection preserves the absent fields and range bytes without insertion or sorting

#### Scenario: Malformed Effect envelope or value
- **WHEN** a set has an unreviewed class version/list, extra class-data bytes or malformed typed value
- **THEN** the strict schema refuses and leaves the object unchanged

### Requirement: Effect replacements change only the five approved fields
Changed Effect operations SHALL replace only a current 15-field set. Only Effect, EffectMedium,
EffectHigh, Offset and Enabled MAY differ. Offset SHALL be a finite f32 vector and Enabled a
canonical bool. All other values, property metadata indices, wrappers and class data SHALL stay
byte-exact. Self-derived donors with appended names SHALL retain duplicate string indices.

#### Scenario: Change names and offset without touching loop configuration
- **WHEN** a compatible donor changes the three names, Offset and Enabled
- **THEN** only those five value payloads change; modes, Static, ranges and all peers stay exact

### Requirement: Effect owners and target modes remain constrained
Changed replacements SHALL require reviewed unchanged peers, no Item/Projectile, TargetMode Self,
an absent TargetScript proxy, DecayMode/StopMode Decay and a known LoopMode (0..2) kept unchanged.
Presence, mixed edits and changed historical lists SHALL refuse. Exact no-ops SHALL preserve
historical/special sets without repairing them or authorizing their modification.

#### Scenario: Change an effect on a kill-mode caster or projectile
- **WHEN** a changed donor targets StopMode Kill, a script/parent target or an Item/Projectile owner
- **THEN** planning refuses before any write

### Requirement: Changed effect names use the mounted native catalogue
A changed nonempty name SHALL resolve by ASCII lowercase extensionless key in the effective
mounted compiled_effects.bin. Lookup SHALL NOT trim whitespace or strip an extension from a
requested name. Empty names MAY retain native fallback/no-main semantics. Unchanged unresolved
names MAY remain. Sequence bodies and transitive dependencies SHALL remain outside this profile.

#### Scenario: Set a quality-specific effect or keep an old unresolved name
- **WHEN** a donor uses a resolving mixed-case name, clears a quality name, or leaves an unresolved name unchanged while changing Enabled
- **THEN** the name rule accepts it without normalizing any retained value

#### Scenario: Unknown name or unreviewed catalogue framing
- **WHEN** a changed name does not resolve or the library has duplicate keys, non-ASCII/path titles, invalid indices/counts or trailing bytes
- **THEN** the replacement refuses without writing

### Requirement: Final Effect saves recheck planned state and fresh library names
Changed Effect plans SHALL require a mounted project snapshot. Before backups/writes, the final
composed save SHALL retain planned set/peer frames, string meanings and owner/ancestor envelopes
and hierarchy, and recheck value rules against a freshly read effective library. Standalone
outputs SHALL use their opened virtual source. Library writes SHALL remain outside document scope.

#### Scenario: A library edit invalidates a cached effect name
- **WHEN** the planned owner is unchanged but its new name disappears from the mounted library
- **THEN** installed and standalone saves refuse with no backup or output, even if the plan-time cache still resolves it

#### Scenario: Late retained frame or envelope edit
- **WHEN** the final document changes planned values, peer presence, wrappers, metadata indices, string meanings, owner or ancestor state
- **THEN** the Effect guard refuses atomically; offline acceptance implies no runtime or old-save compatibility result

### Requirement: MapInfo and Map inspection preserves observed project layouts
Inspection SHALL accept only the reviewed gCMapInfo_PS v1 (3 fields, u16 1) and gCMap_PS v2
(8 fields, u16 2) lists with exact envelopes and gCMapEntry elements (u16 201, Entity name proxy,
Overlay). Marker entity names, bitmap names and localisation keys SHALL NOT be resolved by schema
acceptance.

#### Scenario: Inspect a stock map item and a quest marker
- **WHEN** a mounted map item with a {PC_Hero} marker or a FreePoint with MapInfo is inspected
- **THEN** its typed values decode and an exact no-op writes the original bytes

### Requirement: MapInfo and Map replacements change only reviewed values
Only an existing set MAY be replaced; adding, removing or mixing with other set edits SHALL refuse.
A changed MapImage SHALL be a stock marker bitmap, ToolTip empty or a mounted localisation key,
Title a nonempty mounted key, Priority 0..=2147483647, CanUse absent or a registered CanUse script
(exact case), and the bounds finite with width > 0 and height < 0. Unchanged stock values SHALL be
retained without review.

#### Scenario: Change every reviewed map value on a stock item
- **WHEN** a donor changes Title, both bounds, CanUse and Priority of a mounted map item
- **THEN** only those five value payloads change and the peers stay exact

#### Scenario: Unknown key, script or bitmap
- **WHEN** a changed value is an unresolved key, an unregistered or differently cased script, a non-stock MapImage, inverted bounds or a negative Priority
- **THEN** planning refuses without writing

### Requirement: Map markers and images stay frozen
Marker, Image, DefaultMarkerImage, property metadata, class data and wrappers SHALL stay byte-exact.
Frozen Marker names SHALL NOT be treated as donor name dependencies, because stock {PC_Hero} is
runtime-bound and ambiguous in the mounted corpus.

#### Scenario: Replace a map whose marker names an ambiguous hero
- **WHEN** a mounted map item with a {PC_Hero} marker is replaced by an exact or value-changed donor
- **THEN** planning accepts it and the marker bytes stay unchanged; a changed Marker or Image refuses

### Requirement: MapInfo and Map owners remain constrained
MapInfo replacements SHALL require an owner with gCNPC_PS or gCAIHelper_FreePoint_PS and only the
reviewed unchanged peers; Map replacements SHALL require gCItem_PS and the reviewed map-item peers.

#### Scenario: Map set on an NPC or MapInfo on an item
- **WHEN** the owner lacks the required peer or carries an unreviewed one
- **THEN** planning refuses before any write

### Requirement: Final MapInfo and Map saves recheck planned state and fresh localisation
Changed plans SHALL require a mounted project snapshot. Before backups/writes, the final composed
save SHALL retain planned set/peer frames, string meanings, owner/ancestor envelope and hierarchy,
and recheck the value rules against a freshly loaded localisation catalogue. A transaction that
also writes compiled string tables SHALL refuse.

#### Scenario: A localisation edit removes a planned key
- **WHEN** the planned owner is unchanged but its new key, loc.ini or its table is missing at save time
- **THEN** installed and standalone saves refuse with no backup or output; offline acceptance implies no runtime marker or old-save compatibility result

### Requirement: Projectile2 inspection preserves observed project layouts
Inspection SHALL accept only the reviewed gCProjectile2_PS v1 header with empty class data, one of
the four observed property lists (Current, WithoutSpining, WithoutDistanceToImpact,
WithoutSweepTest) and exact embedded gCFlightPathBallistic/gCFlightPathSeeking objects (version
201, empty class data, exact fields). Script, effect and target names SHALL NOT be resolved by
schema acceptance.

#### Scenario: Inspect a stock arrow and the legacy event projectile
- **WHEN** a mounted arrow item or the legacy Seeking event template is inspected
- **THEN** its typed values decode and an exact no-op writes the original bytes

### Requirement: Projectile2 replacements change only reviewed values
Only an existing set MAY be replaced with the same property list; adding, removing, adding
properties and mixing with other set edits SHALL refuse. StartVelocity and SweepTestRadius SHALL be
finite and > 0; PivotOffset, PivotStuckOffset, SpiningSpeed and the three Ballistic floats finite;
bools canonical. Unchanged stock values SHALL be retained without review.

#### Scenario: Change the reviewed flight values of a stock arrow
- **WHEN** a donor changes velocity, pivots, sweep flag, Ballistic gravity, ShootEffect and OnHitScript
- **THEN** only those value payloads change and the peers stay exact

### Requirement: Projectile2 effect and script names resolve against mounted data
A changed ShootEffect SHALL be empty or a key of the mounted effect library (lowercase match, no
trimming); a changed script SHALL be absent or a registered stock name of the same role, generated
from the Script_Game census.

#### Scenario: Use a crossbow release effect and a missile hit script
- **WHEN** a donor sets a mounted effect key and a registered OnHit stock script
- **THEN** planning accepts it; a differently cased or unregistered script refuses

#### Scenario: Unknown effect, unregistered script or frozen flight path
- **WHEN** a changed value is an unresolved effect, an unregistered or wrong-role script, a changed FlightPathType or DistanceToImpact
- **THEN** planning refuses without writing

### Requirement: Projectile2 flight path selection and runtime state stay frozen
FlightPathType, FlightPathSeeking, DistanceToImpact, property metadata, embedded headers, class
data and wrappers SHALL stay byte-exact; the legacy WithoutSweepTest layout SHALL refuse every edit.

#### Scenario: Switch an arrow to the seeking flight path
- **WHEN** a donor changes FlightPathType, the Seeking target or DistanceToImpact
- **THEN** planning refuses without writing

### Requirement: Projectile2 owners remain constrained
Replacements SHALL require that the other sets of the owner form one of the seven reviewed stock
peer signatures and stay unchanged.

#### Scenario: Projectile on an NPC
- **WHEN** the owner carries an unreviewed peer or a combination not seen in stock
- **THEN** planning refuses before any write

### Requirement: Final Projectile2 saves recheck planned state and a fresh effect library
Changed plans SHALL require a mounted project snapshot. Before backups/writes, the final composed
save SHALL retain planned set/peer frames, string meanings, owner/ancestor envelope and hierarchy,
and recheck the value rules against a freshly loaded effect library.

#### Scenario: The effect library loses a planned effect
- **WHEN** the planned owner is unchanged but its new ShootEffect or the library is missing at save time
- **THEN** installed and standalone saves refuse with no backup or output; offline acceptance implies no runtime flight or old-save compatibility result
