# Gameplay property-set operations — Rev.2045

OpenSpec `editor-core-property-coverage` 2.2.

## Supported operations

The mounted inventory has 27 gameplay classes after excluding the 14 navigation
classes. The editor has a write profile for 24 classes. Each profile checks
the donor, target owner and affected references according to its own policy.

| Operations | Sets | Conditions |
|---|---|---|
| Add, remove and replace | Book, Letter, Recipe, CastInfo, Item, Interaction | Use the reviewed owner profile. Keep dependent sets and resolve template or name links where the edited fields require them. |
| Add, remove and replace | Lock, Inventory, StateGraph | Preserve the script and owner dependencies. Stock Lock and Inventory removal trials refuse. The positive add/remove cycles use eligible test owners. |
| Replace and restricted add/remove | NPC, Dialog, Damage, Door | Replace values on reviewed owners. Add or remove only on reviewed metadata owners. The positive metadata cycles use fixtures. |
| Replace and upgrade reviewed older layouts | CharacterMovement | Preserve the actor bindings. Upgrade only the documented historical variants. Add/remove refuses. |
| Replace reviewed authored values | CombatSystem, Skills, Party, ScriptRoutine, Effect, MapInfo, Map, Projectile2, WaterZone, Clock | Keep the existing set on a supported owner. Follow each class's field rules and final-save checks. |
| Inspect | GameScript, SectorPersistence, legacy Focus | Use the world registry operations for SectorPersistence entry edits. The generic donor editor refuses all three. |

The wider work in 2.2 concerns constructing or removing actors by editing
interdependent sets. A construction profile must account for animation, movement,
combat, inventory, navigation and scripts together. Spawning from an existing
template remains a separate world operation. Metadata presence cycles verify the
owners covered by their own profile.

Class-specific evidence is in [Item/Interaction](gameplay-base-review.md),
[Lock](gameplay-lock-review.md), [Inventory](gameplay-inventory-review.md),
[StateGraph](gameplay-stategraph-review.md), [NPC](gameplay-npc-review.md),
[Dialog](gameplay-dialog-review.md), [Damage/Door](gameplay-damage-door-review.md),
[CharacterMovement](gameplay-character-movement-review.md), and the remaining
class reviews linked from the OpenSpec tasks.

## Book, Letter, Recipe and CastInfo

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

The 2026-12-01 corpus repeat verified all 3,092 source documents, 471 no-ops,
471 removals, 471 replacements and 32 add/remove cycles. The report matches
the previous operation report after line-ending normalization. All 211
current property-set tests passed. See `build/tests/gameplay-coverage-20261201`.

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

The 2026-12-01 repeat saved each case into a fresh staging directory, matched
all four earlier outputs byte for byte, and restored the original absence of
each output. The recipe resolved four template targets. The rune resolved one
name target. Evidence is in `build/tests/gameplay-coverage-20261201/staged`.

They are staged only, not installed. Before testing, announce the cases, ensure the game is
closed, install fresh guarded plans with backups, then start a fresh test/load as appropriate.
The first three can be spawned in a test world; the teleport case needs World where the harbour
entity exists. Coordinate the teleport immediately before triggering it. The user checks reading,
recipe behaviour and save/load; the agent never saves for the user. After the test, close the
game, restore installed test overrides newest-first, and verify the original baselines.
Do not mark this section passed until the user explicitly reports the outcomes.

The implemented Item/Interaction profiles have their own corpus and reference
checks. See [Item and Interaction review](gameplay-base-review.md).
