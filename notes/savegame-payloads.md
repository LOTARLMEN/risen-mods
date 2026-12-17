# Saved entity и property-set payloads — Rev.2045

`EntityRecord::decode_payload()` отдельно читает entity envelope. Это opt-in API:
ошибка разбора не лишает вызывающий код исходного `EntityRecord.payload`. Все байты
geometry, set payloads, property values и неизвестного class data заимствованы из
immutable logical file. Записи/миграции сейвов нет.

## Entity envelope

Engine `eCDynamicEntity::WriteSaveGame` +0x6a0550 и `ReadSaveGame` +0x6a0ae0:

| Поле | Layout |
|---|---|
| Version | u16, проверенный профиль 214; native reader требует равенства |
| Geometry flag | u8 0/1, runtime entity flags +0x1e0 bit 1 |
| Geometry, если flag=1 | 2 matrices ×64 + 3 boxes ×24 + 2 spheres ×16 = 232 bytes |
| Set count | u8 |
| Set records | count × (u16 class version, u8 native type ID, u32 payload size, payload) |

Geometry сохраняется без float conversion, нормализации и предположений об именах
полей. Порядок подтверждён native вызовами и сериализаторами SharedBase. Set size
исключает 7-byte заголовок; entity envelope должен потребить весь record payload.
Zero-length entity payload возвращает None — native writer может оставить placeholder.
Нулевой размер отдельного set допустим, например `gCGameScript_PS`.

ID/версии/дубли наборов сохраняются в исходном порядке. Неизвестный type ID не мешает
разбору envelope; профиль неизвестного набора отсутствует, payload остаётся opaque.
Все ranges — логические offsets сейва. Header/count/size/flag/version проверяются
перед использованием; неизвестный payload не сканируется в поисках похожих структур.

## Native encoding profiles

Writer отбирает processing-enabled наборы с ненулевым `GetSaveGameRelevance` (+0x170).
Relevance=1 вызывает virtual `WriteSaveGame` (+0x168); relevance=2 пишет полный
`bCAccessorPropertyObject`. Reader ищет набор по type ID, затем выбирает чтение по
**relevance текущего класса**, а не по версии из saved set header. Отсутствующий в
entity набор пропускается по длине; после чтения вызываются native post-read hooks.
Это не разрешает безопасно менять runtime наборы или игнорировать отсутствующие sets.

`data/savegame-sets-rev2045.json` содержит 19 конкретных профилей из настоящих сейвов:
12 Native и 7 Object. Для каждого проверены exported vtable, type getter (+0xe8),
relevance getter (+0x170) и их точные return bytes, полные Engine/Game SHA256.
Base/dummy classes с совпадающими IDs исключены: ID сам по себе не доказывает выбор
такого же класса у runtime entity. Object profile дополнительно требует точного
совпадения сериализованного имени класса. Профиль Native не декодирует class data.

## Inline property objects

`SavedSet::object()` возвращает None для Native/неизвестного профиля. Для Object
проверяет accessor version 1, presence 0/1, затем при presence=1 читает descriptor:
u16 version 1, u8 flag 1, inline class name; далее u16/u8 header fields, class version,
u16 header field, u32 body size. В body — properties version 201, u32 count,
properties и остаток class data.

Property: inline name + inline type + u16 version + u32 size + raw value.
Inline strings — u16 byte count + Latin-1, без преобразования в archive string refs.
Дубли имён и все неизвестные header fields сохраняются. Header class version и set
header version независимы: их равенство не подменяет native dispatch.

`bCAccessorPropertyObject::{Write,Read}` SharedBase+0x39b70/+0xa3f20 и
`bCPropertyObjectTypeBase::{WriteObject,ReadObject}` +0xa77b0/+0xa7510 подтверждают
layout. Descriptor уже является заголовком type object; дополнительного accessor
между descriptor и class name нет. Первоначальный synthetic fixture с лишним
заголовком был отклонён настоящим корпусом и исправлен до завершения этапа.

`object_with_limit` ограничивает число properties (default 65536); одновременно
count ограничен реальными bytes до аллокации. Size/ranges вложенных тел проверяются
отдельно, ошибки возвращают абсолютные logical offsets. Короткое class data само
по себе не ошибка generic object reader: его семантика ещё может быть неизвестна.

## Первый семантический профиль: SectorPersistence

`SavedSet::sector_persistence()` поддерживает type 88 / `gCSectorPersistence_PS`:
object class version 1, пустые properties, class data = u16 1 + byte 1 + u32 count,
затем u16 1 + inline sector name + bool для каждой записи. Остаток запрещён.
`sector_persistence_with_limit` ограничивает count (default 65536).
Профиль подтверждён Game `OnRead` +0x99a7d0 и прежней проверкой `UpdateSectors`.

Имена, case, дубли и исходный порядок остаются видимыми, включая пустое имя. Native
ищет имя без учёта регистра в main-list текущего мира и применяет entries последовательно;
не найденное имя только логируется. Reader не выбирает победителя среди дублей,
не переименовывает записи и не запускает `UpdateSectors`.

Сопоставление наборов и сохранённых имён с before/after `EditPlan` доступно отдельно
через `savegame_impact_with_payloads` (`notes/savegame-impacts.md`). Прежний
`savegame_impact_with_identities` не вызывает opt-in payload reader. Оба API сохраняют
`saved_entity_contents_checked=false`/runtime flags: семантика других classes,
вложенные saved GUID/name refs, module state и native load order остаются открытыми.

## Воспроизведение

Из `rust/`, после release сборки existing example:

```powershell
./target/release/examples/compatibility_check.exe --savegame-payloads <SAVE_DIRECTORY> <NEW_OUTPUT_DIRECTORY>
```

Режим расширяет existing audit runner; source savegames только читаются, output
directory обязан быть новым. Вывод — compact JSON с ranges всех envelopes, наборов,
properties, opaque class data и прочитанными sector entries. Logical-byte копии —
диагностические данные, не готовые `.save` для загрузки игрой.

Native provenance: `python -I tools/check-savegame-compatibility.py --game .. --out <json>`.
Evidence текущего этапа — `build/tests/savegame-payload-development/`; независимый
zlib/struct reader и побайтное восстановление по exported metadata — локальный
`build/verify-savegame-payloads.py`. Тесты проверяют borrowed bytes, unknown IDs,
duplicate sets/properties/sectors, limits, Latin-1, offsets, все truncated prefixes
и отказы по malformed headers/lengths без потери исходного opaque payload.

Результат 2026-10-22: 344 workspace tests passed, один helper ignored. В 7 сейвах /
865 blocks: 34728 entity envelopes, 2006 geometry blocks, 179679 sets (138843 Native /
40836 Object), 383493 properties. Все envelopes и inline objects побайтно восстановлены
независимым Python по JSON metadata и opaque ranges. Семь saved SectorPersistence
содержат 2020 entries; каждое имя/flag/range также независимо сверено. Logical-byte
копии совпали с отдельной zlib распаковкой, исходные семь SHA256 прежние.

`native-final.json` проверяет 19 concrete profiles, 20 payload byte sites, existing
record/container/activation evidence и три module SHA256. `build-complete.log` —
финальный release audit; `payloads-final.json`, `test-final.log`, `result.json` —
финальные корпус/тесты/сводка. Исходные PAK/loose/DLL не менялись, игра не запускалась.

## Saved reference profiles (OpenSpec 1.2, 2026-10-22)

`SavedSet::references()` / `references_with_limits(SavedReferenceLimits)` returns
ordered `SavedReferenceScan { references, opaque_ranges }`; individual inline
`SavedProperty::references()` uses the same value profiles. No raw-byte search,
archive string-table conversion, object pointer or save writer is involved.

Each reference retains field path, absolute logical range, kind, optional value,
proxy version and PropertyID extra. The range includes the whole wire value, so
it can be independently re-encoded. An absent proxy has value=None; a present null
GUID or present empty string retains its original spelling/presence and metadata.
Duplicate records, properties, stack/slot entries and names stay ordered.

| Saved profile | Reviewed reference-bearing wire fields | Native writer |
|---|---|---|
| Navigation / type 5 | v40; v1 routine array with inline name and three entity proxies; four more proxies; visited/trail numeric state stays opaque | Game+0x92c170 |
| NPC / 30 | v201 enum wrappers, three entity proxies, inline text, counted entries with text/three script proxies/entity proxy | Game+0x949db0 |
| ScriptRoutine / 36 | script proxy, inline texts, v201 enum wrappers, entity proxy | Game+0x965a00 |
| Interaction / 40 | exact FUC2 magic, two enum wrappers, count/size-framed native slot objects with typed properties | Game+0x8b9370 |
| Inventory / 31 | object class data v212; stack array v2 and slot array v3, each native object with typed properties | Game+0x8c14d0 |
| Item / 39 | typed properties, especially eCTemplateEntityProxy and script proxy; non-reference class data stays opaque | Game+0x8c5800 |
| Party / 64 | class data v3, party name, bool, entity proxy; party name is a separate namespace | Game+0x9503a0 |
| StateGraph / 80 | state name, separate from entity names | Game+0x981ae0 |
| SectorPersistence / 88 | ordered sector names from the existing semantic decoder | Game+0x99a710 |

The Navigation reference paths `field_70`, `field_80`, `field_90` and
`field_b0` correspond to the destination, current area, previous area and
last usable area. The path flag follows `field_b0`. See
[Navigation destination and area proxies](navigation-authoring-review.md#navigation-destination-and-area-proxies).

The Navigation visited ranges contain a network index and position. The trail
ranges contain a pose and movement-mode tag, with a marker immediately after
each range. See
[Navigation trail and visited-network history](navigation-authoring-review.md#navigation-trail-and-visited-network-history).

The Navigation v40 payload omits the authored `GuideWalkMode` enum. The save
post-read reset keeps the current value. See
[Navigation GuideWalkMode and guided movement](navigation-authoring-review.md#navigation-guidewalkmode-and-guided-movement).

The first v40 Navigation vector is `StartPosition`, followed by the signed
`CurrentRoutine` index. `ReadSaveGame` assigns both. The save post-read hook
clears the position through `GameReset` and retains the routine index. See
[Navigation StartPosition and restore order](navigation-authoring-review.md#navigation-startposition-and-restore-order).

`navigation/vector_a0` is `LastUseableNavigationPosition`. The save post-read
reset keeps this vector with its area and flag and clears the transient wanted
network index. See [NPC recovery](navigation-authoring-review.md#last-usable-navigation-position-and-npc-recovery).

Native `eCEntityProxy::Write` Engine+0x6b1240 writes v1 + bool + optional PropertyID;
`eCTemplateEntityProxy::Write` +0x6b4070 writes v2 with the same ID envelope.
`eCScriptProxy::Write` +0x6b5340 and `eCEntityStringProxy::Write` +0x6b1c70 write
`v1 + bool + optional inline string`. Ordinary bCString has only its u16 byte length
and Latin-1 bytes. Ref-pointer arrays use a u32 count without a presence byte.

Top inline objects use the previous accessor/type descriptor reader. Nested
Inventory/Interaction objects use **another** native format: `bCObjectBase::Write`
(SharedBase+0x7ccb0) writes v201 + u32 body size; `WriteData` +0x7b940 writes
properties v201/count/frames and the OnWrite tail. There is no accessor presence,
class name or type descriptor in these nested objects. Vtable writer+0x30 and
OnWrite+0x50 are checked for gCInventoryStack, gCInventorySlot, gCInteractionSlot.
Their tails are version-only (1 for inventory, 201 for interaction), checked to
the exact body end. Enum wrapper dispatch uses vtable+0x10 → Game+0x49d820,
which writes v201 plus four non-reference bytes; 13 concrete slots are checked.

Entity, Template and EntityName preserve the declared proxy category; Entity is
the generic native proxy, not proof of a project-only target. ScriptName, PartyName,
StateName and SectorName do not become entity references. Ordinary strings are
Text with no inferred target namespace. Direct bCGuid / bCPropertyID values are
UnreviewedGuid, preserving extra when present; namespace selection and rewriting
remain refused/unreviewed under OpenSpec 3.1.

Scalar properties, non-reference state and all unreviewed values/classes remain
opaque with their field/range/reason. Other Native types (collision, clock, lock,
effect, animation, skills, game script) are not interpreted by this API. This is
reference extraction for the reviewed profiles, not a completeness claim about
arbitrary extensions or full saved entity semantics. Unknown types are never
reinterpreted as an accessor or searched for GUID-shaped data.

`items` bounds the shared variable-element budget across top/nested properties,
arrays and SectorPersistence entries; `depth` bounds nested objects/ref arrays.
Counts are also checked against actual remaining bytes before traversal. Wrong
versions, flags, magic, size/count boundaries, truncation or unexplained tails in
a reviewed native profile fail with absolute logical offsets. Failure leaves the
original immutable SavedSet payload available; a caller must expose it as uncertain.

Native verification: `python -I tools/check-savegame-references.py --game .. --out <json>`
checks 23 exports, enum/nested dispatch and version byte sites against full hashes
of Engine/Game/SharedBase. The previous container/profile verifier is retained.
Preliminary disassembly remains in `build/tests/savegame-payload-impact-development/`;
writer/reader/constructor inspections for this step are in
`build/tests/savegame-reference-development/`.

Corpus mode in the existing release example (SAVE/OUTPUT paths may be absolute):

```powershell
./rust/target/release/examples/compatibility_check.exe --savegame-references <SAVE_DIRECTORY> <NEW_OUTPUT_DIRECTORY>
```

Output directory must be new. JSON includes all set reference/opaque ranges and
logical-byte copies remain diagnostic artifacts, not loadable rewritten saves.
`savegame_impact_with_payloads` exposes the same per-set `reference_scan`; failures
are explicit set uncertainties. Runtime target lookup/load order, module state,
full saved-value semantics and migration flags remain unverified (task 1.3 onward).

Verification 2026-10-22: 349 workspace tests passed, one helper ignored; 141 final
savegame/registry checks include the new reference scan in EditPlan. Three new
table-driven tests cover all reviewed layouts, absent/null/empty values, duplicate
stacks/slots, Latin-1 names, PropertyID extra, unknown GUID namespace, exact offsets,
every truncated prefix, versions/flags/array bounds, shared item/depth limits and
refusal to scan opaque native/accessor-shaped bytes. SectorPersistence uses the
same shared item budget. Clippy has no new warnings in the decoder/integration;
25 existing library warnings and one existing savegame-test warning remain.

All 7 source saves / 865 blocks / 34728 records / 179679 sets were scanned. An
independent Python struct/zlib reader matched 363139 GUID/name fields (including
108386 absent proxies): 138445 Entity, 65726 Template, 50306 ScriptName, 92190 Text,
10980 PartyName, 3472 StateName and 2020 SectorName. Every extracted value was
independently re-encoded into its exact wire range; the full logical files remain
byte-identical. 856606 opaque ranges remain visible. All seven source SHA256 match
before/after; no save writer, migration or runtime claim was added.

Evidence: `build/tests/savegame-reference-development/{references-final.json,
oracle-result.json,result.json,native-final.json,native-base-final.json,
sha256-before.json,sha256-after.json,test-final.log,targeted-final.log,build-final.log}`.
The independent verifier is local `build/verify-savegame-references.py`; final logical
copies are under `final-logical/`. Installed game files were not changed or launched.
