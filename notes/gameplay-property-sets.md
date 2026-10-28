# Gameplay property-set operations — Rev.2045

OpenSpec `editor-core-property-coverage` 2.2, first group implemented 2026-10-23.
The parent task is still open. Later groups have class-specific policies in their
`notes/gameplay-*-review.md` files, including the constrained CombatSystem replacement profile
(2026-10-27), the narrow Skills, Party, ScriptRoutine and Effect replacement profiles (2026-10-28).
Remaining gameplay classes require their own policies. Runtime verification is pending.

## Current group

The existing donor APIs now support add/remove/replace of gCBook_PS (67), gCLetter_PS (66),
gCRecipe_PS (90) and gCCastInfo_PS (85), on ordinary templates and layer entities. Each requires
the reviewed class version 1, exact `u16(1)` class data and complete declared property schema.
Unknown fields/layouts refuse rather than guessing. Properties are copied from a real donor,
strings stay append-only, unrelated wrapper fields and raw peer payloads are preserved.

Native proof: `tools/check-gameplay-sets.py` checks module SHA256, four OnRead functions,
25 concrete vtable slots (the four classes plus unchanged gCDamage_PS) and two Script.dll
recipe template lookups. All four inherit nonvisual/nonphysical flags, an invalid/empty boundary,
and no-op processing-range/world-matrix callbacks from eCEntityPropertySet. Their OnRead
functions consume only a u16; native initialization does not establish an owner-relative graph.
Operations therefore keep entity/ancestor bounds, transforms and geometry flags unchanged.

## Owner and peer rules

Every resulting metadata set requires gCInteraction_PS. Bookstand books (Interaction.UseType=12)
need no Item set; other owners require gCItem_PS and Interaction.UseType 0 or 1, matching all
471 mounted carriers. This is an explicit initial owner profile, not an inferred general native
rule for every possible new object.

Besides the original visual peers, metadata-only changes may retain unchanged Item, Interaction,
RigidBody, Dialog, NavOffset and Damage sets. Every retained peer must have a readable layout and
identical serialized wrapper/payload after the edit. This exception applies only when all actual
changes are the four metadata classes; geometry edits or editing those retained peers are not
enabled by it. Unknown classes, including NPC, remain refused in this profile.

## References

The existing typed/nested GUID guards still apply to donor references. Recipe ResultItem and
CraftIngredients require unique project templates, including a valid donor-self template target.
Native Script.dll PSRecipe::GetResultItem `0x231d30` reads the proxy at `set+0x50` and calls
eCTemplateEntityProxy::GetEntity; GetIngredientItem `0x231ff0` resolves ingredient proxies the same
way. These are absolute IDs: when the target equals the source template's own GUID, a copied
recipe keeps pointing at that original template. It never switches to the destination owner.
The save guard checks the template's continued uniqueness in the final merged transaction.
Other classes keep the existing refusal of unreviewed donor-self template targets.

CastInfo's plain bCString `CastInfo` field is additionally treated as a name dependency when
nonempty (native teleport script; see `notes/project-compatibility.md`). A project/name resolver
is required; missing/ambiguous names refuse, and the resolved GUID/namespace is held by the
final-transaction guard. FocusMode/StartTask are not misclassified as entity names. No raw byte
scan or heuristic GUID substitution is introduced.

## Evidence

`examples/gameplay_sets_check GAME` reads every mounted LRENT/TPLE, verifies exact round trips,
then checks every carrier of these four sets: 471 no-ops, 471 removals, 471 actual replacements.
Each class must cover every observed owner, not just a sample. In addition, 32 cross-document
add/remove cycles cover each class in both LRENT and TPLE; comparison removes only the deliberately
appended unused string tail and proves all unrelated bytes unchanged. Every original input is
read again and compared. Three attempted additions to a Bookstand correctly refuse for missing Item.

Fixtures cover unchanged peers/poses/geometry flags and unrelated entities, changed replacement,
late atomic failure, missing/unknown peers, unreviewed versions, mixed geometry edits, a CastInfo
target renamed in the same save, and absolute recipe self-template refs whose target is replaced
in the same save. These fixtures are offline; they are not a hands-on game result.
All 371 workspace tests passed; Clippy has 25 existing library warnings and no warnings in the
new fixtures/examples. Native verification and snapshot regeneration passed.

Reproduce from `rust/`:

```powershell
cargo run --release -p risen-formats --example gameplay_sets_check -- ../.. > ../build/tests/gameplay-sets-development/corpus.json
```

Native proof from the repo:

```powershell
python -I tools/check-gameplay-sets.py --game .. --out build/tests/gameplay-sets-development/native.json
```

## Manual checks prepared separately

`examples/gameplay_set_stage` reviews by default, writes a verified standalone document with
`--out FILE`, and writes an installed override only with explicit `--install`. Source baselines
and reference targets remain guarded. Installed writes use document backup/restore and require
a closed game. Never copy a staged file into data by hand to bypass those guards.

Four staged templates and their plan JSON files are under `build/tests/gameplay-sets-development/`:

| Target | Operation | Manual check to request |
|---|---|---|
| It_Letter_GregHint1 | Letter from GregHint2 | Item model/name retained; opened text is GregHint2 |
| It_Letter_GregHint3 | Remove Letter; add Book from MagicCrystals | Written item opens the donor's book text/pages |
| It_Recipe_Health_01 | Recipe and Letter from Mana_01 | Mana recipe text/result/ingredients; item model/name retained |
| It_Ru_TeleportDon | CastInfo from TeleportHarbour | In World, using the rune leads to the harbour target |

They are staged only, not installed. Before testing, announce the cases, ensure the game is
closed, install fresh guarded plans with backups, then start a fresh test/load as appropriate.
The first three can be spawned in a test world; the teleport case needs World where the harbour
entity exists. Coordinate the teleport immediately before triggering it. The user checks reading,
recipe behaviour and save/load; the agent never saves for the user. After the test, close the
game, restore installed test overrides newest-first, and verify the original baselines.
Do not mark this section passed until the user explicitly reports the outcomes.

Item/Interaction follow-up is saved separately in [gameplay-base-review.md](gameplay-base-review.md).
It remains unfinished; the user requested a break before enabling those edit profiles.
