# gCParty_PS review (OpenSpec 2.2c)

Rev.2045 Game.dll, read-only evidence. Nothing here enables an edit profile.

## Step 1: native wire and strict schema (2026-10-28)

Pinned by `tools/check-gameplay-party.py --game .. --out build/tests/gameplay-party-development/native.json`
(27 byte/IAT sites, repeat byte-identical).

- Type 64, `GetVersion` 3, save relevance 2 (savegame catalogue encoding `Object`),
  `IsReferencedByTemplate` false. Vtable `0xf46508`: OnRead +0x48, OnWrite +0x50, SetEntity +0x190.
- StaticConstructor order: accessor properties `PartyName` (Get/SetPartyName) and `IsLeader`
  (Get/SetIsLeader), then `PartyMemberType` (7 gEPartyMemberType values, as in the enum catalogue),
  `Waiting`, `AutoRejoin`, `PartyArea`.
- OnWrite (`0x9503a0`): u16 3, party name bCString (the gCPartyAdmin party at +0x40, name at +8;
  empty without a party), bool `GetIsLeader`, then an eCEntityProxy built from vtable +0xF8 =
  `eCEntityPropertySet::GetEntity`: **the owner itself, not the leader**. The leader lives in the
  admin party (`GetPartyLeaderEntity` reads members[+0x20] of party+0x10).
- OnRead (`0x950460`): v1 = u8 + u32 count + count member proxies (read and discarded);
  versions with `3 > v` read nothing more (v0, v2); v>=3 read name, bool and the proxy. A nonempty
  name calls `gCPartyAdmin::QueryParty(name, proxy)`; IsLeader == 1 then calls
  `SetPartyLeaderEntity(proxy)`. SetEntity also re-queries the party when one is bound.

Consequence for later edit policy: a v3 payload copied to another entity still names the donor
as member unless the proxy is rebound to the new owner; a nonempty name creates/joins a party at load.

## Corpus (`examples/party_survey`, `gameplay_set_survey gCParty_PS`)

3092 mounted documents, 2696 sets, all NPC owners (2253 layer / 443 template); repeat byte-identical,
inputs unchanged.

| class version | sets | property list | class data |
| --- | --- | --- | --- |
| 3 | 2590 | PartyMemberType, Waiting, AutoRejoin, PartyArea | 28 bytes |
| 3 | 45 | PartyMemberType, Waiting, PartyArea | 28 bytes |
| 1 | 60 | PartyLeaderEntity (legacy), PartyMemberType, Waiting | `01 00 01 00000000` |
| 2 | 1 | PartyName, IsLeader (legacy accessors), PartyMemberType, Waiting | `02 00` |

- v3 payload: name `""`, IsLeader 0, proxy v1 present, GUID = owner, extra 0 in all 2635 sets.
  No stock set joins a party through project data.
- v1/v2 occur only in test content (Testlevel_Stefan.lrent, Testkram_Thorsten templates).
- Values: PartyMemberType 0, Waiting/AutoRejoin false everywhere; PartyArea `""` in 2597 sets,
  otherwise one of 7 names (DonWarriorMob 28, Sara 3, Cyrus/Dork 2, Patty/PirateCoast/Rupert 1).

## Library

- `property_sets::party::check_party_schema` accepts exactly the four layouts above (exact headers,
  property versions 30, typed values, legacy payloads byte-exact, v3 28 bytes with proxy header
  `01 00 01`, IsLeader 0/1, valid name index); `check_owner_proxy` requires the v3 proxy to equal the
  owning entity's id. Accepts 2696/2696 corpus sets, owner check passes for all 2635 v3 sets.
  `profile("gCParty_PS")` stays `None`.
- Fixed `strs.rs`: the string walker treated v1 data as bCString + proxy, so moving such a set
  between files could remap the u8/count bytes as a string index. Now v1 = u8 + empty count
  (nonempty refused), v0/v2 empty, v>=3 name + bool + proxy. Walker unknowns on Party: 0.

## Step 2a: gCPartyAdmin and consumers (2026-10-28)

Disassembly and scratch scans; the pin script is step 2b.

- gCPartyAdmin (singleton from a module lookup, `sub_707240`) has an empty StaticConstructor and
  no OnRead/OnWrite: **parties are not saved**. They are rebuilt at load from each member's v3
  party name (QueryParty in OnRead). Layout: parties = pointer array at +0x18 (data +0x20,
  count +0x28); party: name +8, member proxies +0x10 (16-byte entries, count +0x18), leader
  index +0x20. Invalidate/Destroy free only the pointer array.
- QueryParty (`0x94fef0`): case-sensitive name match; creates the party when absent and the
  proxy is valid; adds a missing member.
- ReleaseParty (`0x94fd90`): removes the member, adjusts the leader index, deletes an empty
  party. An invalid proxy deletes the party outright while other members keep the pointer
  (runtime effect not established).
- SetPartyName (`0x950b70`): same name = no-op; otherwise release, then QueryParty if nonempty.
- AddToParty (`0x950780`): a partyless owner first gets `GetNewPartyName` = `"<entity name>_<n>"`
  (first free n; `"PartyAdmin_<n>"` without an entity); then the target's own Party PS joins by
  name. Returns true even when the target has no Party PS.
- SetPartyLeaderEntity (`0x9508f0`): a valid leader that is not a member makes the leader's PS
  lead its own party and this PS join it by name; a member only sets the leader index; an invalid
  proxy leaves the party.
- SetEntity re-queries the bound name with the new owner; OnListenEntityEvent type 4 for this PS
  leaves the party.

Consumers:

| module | evidence |
| --- | --- |
| Game.dll | 12 type-64 lookups: 7 gCInfo::AreConditionsFulfilled (leader/player proxies), 1 gCRuntimeInfo::PrepareExecute (PartyArea via eCAreaAdmin), 2 navigation, 2 inside AddToParty/SetPartyLeaderEntity |
| Script.dll | 10 gCParty_PS imports + gCDialog_PS::SetPartyEnabled, 33 type-64 lookups in PSParty wrappers and Entity::CanGoto |
| Script_Game.dll | no gCParty_PS imports; 14 PSParty/PSDialog wrapper imports, 99 calls: Join/DismissPlayerParty/Mob, JoinPlayerSlavery, Kill, summons, routines, follow/wait states, PartyEnabled in 9 dismiss/story calls |

Consequence for edit policy: party membership is runtime/save state driven by scripts; project
data contributes only the name/IsLeader (all empty/0 in stock) and the four plain properties.
A nonempty project name would make NPCs form a party at every world load.

## Step 2b: pin and owners (2026-10-28)

`tools/check-gameplay-party-consumers.py --game .. --out build/tests/gameplay-party-development/consumers.json`
pins the step 2a sites (30) and the consumer counts above; the lookup scan accepts only the
GetPropertySet import or a vtable+0x198 call/tail jump (gap16 = gap128). Repeat byte-identical.

`examples/party_owner_survey` (offline, inputs unchanged, repeat identical):

- 2696 owners, all NPC; 7 peer signatures. NPC without Party: Tideworm (template + test layer), Inferno.
- 1487 owners have no gCDialog_PS; Dialog `PartyEnabled` is true only on Wombat (2 sets).
- 38 sets with a named PartyArea all have PartyEnabled false; 61 legacy sets have no PartyArea.
- PC_Hero (template and 3 intern layers) carries a default Party set.

## Step 3a: value domain (2026-10-28)

`tools/check-gameplay-party-domain.py --game .. --out build/tests/gameplay-party-development/native-domain.json`
(12 sites, repeat identical) and `examples/party_domain_survey` (repeat identical).

- Setters store without range checks: PartyMemberType u32 +0x28, Waiting +0x30, AutoRejoin
  +0x31, PartyArea bCString +0x38 (copied as is).
- **PartyArea gates dialog infos**: gCRuntimeInfo::PrepareExecute refuses an info
  (`IS_2_Running_NotAllowedPartyArea`) when the NPC's nonempty PartyArea does not contain it.
  eCAreaAdmin::IsInAreaWithProperty = area box test + case-sensitive `bCString::operator==` over
  eCArea_StringProperty_PS `PropertyNameList`. A misspelled area silences the NPC.
- Corpus: 143 area sets, 57 names; all 38 named PartyArea values match exactly.
- Raw values: PartyMemberType `c9 00` + u32 (all 0), Waiting/AutoRejoin `00`.

Edit rules R1–R7 are in tasks.md (2.2c step 3a).

## Edit profile and census (steps 3b-3d, 2026-10-28)

`party::check_party_values` (R2–R5) and `party::SavePolicy` (R1, R6, R7): replacements of the four
plain properties of an existing v3 set on an NPC owner (PC_Hero included); party name, IsLeader
and owner proxy stay byte-exact (a donor's self proxy is rebound to the recipient first);
PartyArea is checked against `references::Index::area_property_names` at plan time and again
in the final merged save. Presence, legacy v1/v2, mixed edits and plans without a project
snapshot refuse. Tests: `tests/property_sets/party.rs` and the unit fixture
`party_final_policy_rechecks_frames_rules_and_merged_project_areas` (13 late owner changes and
two merged area edits refuse atomically, no backup).

```powershell
.
ust	arget
.\rust\target\release\examples\gameplay_party_check.exe .. [fresh-stage-dir] > build/tests/gameplay-party-development/step3/check.json
```

Census: 3092 exact inputs; 2696 owners (2253 layer / 443 template), all no-ops exact;
2635 self-derived Waiting flips (2218 / 417) change only Waiting and reparse exactly; 666 layer
PartyArea replacements to a real area name already in the document; refusals: 61 legacy sets
(35 / 26), 2635 member type 7, 2635 unknown area (class-name string), 2696 removals, 3 additions
to NPCs without Party. One real layer and one template saved to a stage and restored; the
report repeats byte-for-byte. 467 workspace tests (one existing ignored), same 29 Clippy
diagnostics.

Not established: runtime party behaviour, gameplay of a non-None member type without a party or
of a named PartyArea, savegame compatibility of edited sets. Editing the v3 party name is a
possible later task.
