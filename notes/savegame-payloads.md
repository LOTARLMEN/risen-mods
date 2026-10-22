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

Сопоставление этих сохранённых имён с before/after `EditPlan` ещё требуется. Текущий
`savegame_impact_with_identities` не вызывает этот новый opt-in reader и не меняет
`saved_entity_contents_checked=false`/runtime flags. Семантика других classes,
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
