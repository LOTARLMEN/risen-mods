# Read-only savegame profile — RISNSG01 / Rev.2045

`risen_formats::savegame::SaveGame` читает контейнер, metadata, список удалённых IDs и
индекс сохранённых слоёв и, явно по запросу, заголовки entity records и их payload envelope.
Границы property sets, native profiles и inline property objects читаются отдельно;
первый семантический class-data профиль — SectorPersistence. Остальные class data и
values сохраняются opaque, модули не разбираются. Writer, миграция и сертификат
runtime совместимости не реализованы.

## Контейнер

Проверено по `Game.dll` и `Engine.dll` с точными SHA256 из reviewed каталога.
Внешний header занимает 28 bytes, все числа little-endian:

| Offset | Тип | Значение |
|---|---|---|
| 0 | bytes[8] | `RISNSG01` |
| 8 | u32 | Flags: 0 raw, 2 compressed |
| 12 | u32 | Reserved=0 в проверенном профиле |
| 16 | u32 | Metadata offset=28 |
| 20 | u32 | World offset |
| 24 | u32 | Module data offset |

При flags=2 после header идёт **один zlib stream**; offsets относятся к логическому
несжатому файлу с тем же 28-byte header. Все семь настоящих сейвов имеют flags=2.
Raw flags=0 подтверждён веткой native reader и независимыми synthetic fixtures.
Другие flags, reserved, offsets/versions дают явный отказ.

Decoder требует StreamEnd, корректную checksum и полное потребление compressed bytes.
Усечение, trailing bytes/второй stream и превышение лимита отвергаются. Непроверенные
size/count hints не используются для предварительной большой аллокации. `Limits` задаёт
максимальный размер логического файла (default 256 MiB) и число layer entries (65536).

## Metadata и непрозрачные части

Version u32: 1 или 2. Version 2 содержит u16 **число байтов** UTF-16LE title, затем title;
нечётная длина/unpaired surrogate дают отказ. Version 1 title не хранит — native использует
имя исходного файла, API возвращает None. Следуют шесть u32 native полей, bCString
world name (u16 byte length + Latin-1), u32 image length и image bytes, u32 extension length
(проверенный профиль 12) и 12 bytes extension. Значения этих native полей и extension
пока названы нейтрально, без догадок об игровых смыслах.

Image bytes и остаток до World offset (module preload) доступны отдельно, без разбора.
Module data от своего offset до EOF также остаётся opaque. Reader не доказывает
валидность G3IMG, preload/module payloads или наличие всех данных для запуска игры.

## World и layer index

World header — четыре u32: version=1, layer-index offset, legacy offset, removed-ID offset.
Все три offsets относительны **первому байту после 16-byte world header** (`origin`).
В reviewed профиле removed offset=0, legacy непосредственно перед индексом и содержит
u32=0. Removed array: byte=1, u32 count, count × 20-byte `bCPropertyID` (GUID + extra).

Индекс: byte=1, u32 count, затем пары bCString filename + u32 offset. Native сериализует
hash-map, поэтому порядок entries не обязан совпадать с порядком blocks. Дубли точного
имени и пересекающиеся blocks отклоняются. Case variants остаются разными ключами.
Индекс должен завершаться ровно на Module data offset.

Каждый indexed block начинается с u32 payload size + u32 record count, затем payload.
`SavedLayer::range()` включает эти 8 bytes и использует логические координаты файла.
Reader проверяет размер/границы/непересечение, сохраняет original index order и возвращает
блок через `layer_bytes(exact_filename)`. Неиндексированные промежутки сохраняются и
явно видны в `unindexed_world_ranges`; это не разрешение их переносить или исправлять.
В семи проверенных сейвах таких промежутков нет.

`logical_bytes()` возвращает весь распакованный файл с исходным outer header. При flags=2
это диагностические bytes, **не готовый `.save`**. API записи или применения к сейву нет.

## Entity record headers

`entity_records(exact_filename)` отдельно проверяет весь выбранный block и возвращает
`Option<Vec<EntityRecord>>`: None при отсутствии точного ключа; ошибка при непроверенном
flag, неверных count/size, усечении или лишних bytes после records. Ошибка содержит
логический offset файла. Container/index reader по-прежнему может читать opaque block,
даже если заголовки его entities не поддержаны.

| Offset | Тип | Смысл |
|---|---|---|
| 0 | PropertyId[20] | ID объекта |
| 20 | PropertyId[20] | ID родителя |
| 40 | PropertyId[20] | Creator/template ID |
| 60 | u8 (0/1) | IsNativeSaveGameEntity |
| 61 | u32 | Размер следующего payload, без 65-byte header |
| 65 | bytes[size] | Непрозрачные entity/property-set данные |

Три PropertyId сохраняют все 20 bytes, включая extra. `EntityRecord::range()` включает
65-byte header; payload заимствован непосредственно из immutable logical bytes.
Default limit — 65,536 records на block; `entity_records_with_limit` задаёт иной предел.
Count также ограничен минимальным размером заголовков в фактических данных до аллокации.
Нулевой header/payload сохраняется: writer может оставить placeholder при пустой записи.
Пустой слой с count=0 допустим, произвольный trailing payload — нет.

Engine+0x69c530 пишет три IDs, native flag и размер. Vtable eCDynamicEntity+0x148
указывает на GetID (+0x69f090), +0x278 — SetID (+0x69f210). Второй ID берётся у
родителя рекурсивной записи, третий — из creator proxy +0x1d8 (GetCreatorID +0x6a0a80).
Flag +0x1e0 & 1 подтверждён IsNativeSaveGameEntity +0x69f080.

ReadSaveGame +0x69bde0 при flag=1 ищет self ID в общей entity map и применяет payload.
При flag=0 ищет parent и creator IDs, создаёт объект из template, читает payload,
задаёт saved self ID и прикрепляет к родителю. ID lookup не ограничен исходным layer.
SharedBase bCPropertyID::operator== +0x210f0 сравнивает только GUID[16], extra не сравнивает.
Само наличие заголовка не доказывает разрешимость creator/parent или совместимость sets.

## Native порядок загрузки

Проверено 2026-10-22 по Game/Engine Rev.2045 (`tools/check-savegame-compatibility.py`,
раздел `load_order`). gCWorld::ReadSaveGame +0x995b80 выполняет шаги строго так:

1. Removed array: для каждого ID `eCSceneAdmin::GetEntity`, dynamic cast и `eCEntity::Kill`
   (0x995e70..0x995eae), затем `KillEntities` (0x995ec4) — **до** чтения любого слоя.
2. Обход секторов мира `+0x58/+0x60` по индексу; сектор пропускается, если
   `SaveGameRelevant` (+0x31, getter 0x4a5e90) = false (0x995f3d). Для каждого слоя сектора
   (`+0x20/+0x28`) вызывается vtable +0x190 = gCDynamicLayer::ReadSaveGame.
3. Порядок секторов задаёт gCWorld::OnRead: пары основного `[Sector.List]` в порядке
   секции; если первая не содержит `SysDyn`, первая содержащая (`bCString::Contains`,
   case-sensitive Find) переносится в начало (0x995755..0x9959ac). ImportSector вызывает
   InsertSector — добавление в конец; уже существующий sector повторно не вставляется.
   Слои сектора — в порядке SEC (OnRead 0x991450 → ImportDynamicLayer 0x991a10).
4. Layer ReadSaveGame (0x8cfb10): пропуск, если basename содержит `SysDynTemp`
   (IsSysTempLayer) или у слоя нет context (+0x30). Затем точный поиск `GetFileName` в
   индексе сейва; нет ключа — слой молча пропускается, иначе seek и context ReadSaveGame.
   Блоки, которые не прочитал ни один слой, игра не загружает вовсе.
5. Context ReadSaveGame (Engine 0x69bde0) читает records по порядку блока, после каждого
   seek на конец payload. flag=1: self в глобальной ID map → payload, иначе пропуск.
   flag=0: parent и creator ищутся в той же map; нет parent — r15=0 (0x69c05e), entity
   создаётся, но не прикрепляется (0x69c2a3); нет creator или CreateFromTemplate не удался —
   новая entity убивается (0x69c0d1), payload пропускается. Успех: payload, SetID, сброс
   native bit, AttachChild.

Не доказано статически: наличие context у каждого посещённого слоя, какие entities
находятся в ID map на момент чтения (в т.ч. невыбранных секторов), регистрирует ли SetID
новый GUID для следующих records, и какое написание имени (VFS или SEC) возвращает
`eCArchiveFile::GetFileBaseName`. Модель `savegame_impact_with_load_order` перечисляет
эти условия и помечает зависящие от них слои как Uncertain.

Проверять их в игре должен dev-мод `mods/save-trace` (`save_trace.dll`, `[Trace] Enabled=1`,
лог `bin/mods/save_trace.log`). Хуки: слот layer +0x190, слот context +0x120 и Engine IAT
`g_GetHashValue<bCPropertyID>`. Последний фильтруется по адресу возврата: +0x69bf79 — self
при flag=1, +0x69c01c — parent при flag=0; аргумент указывает на 65-byte header в стеке
native-функции. До native lookup мод сам вызывает `eCSceneAdmin::GetEntity`, для
self/parent добавляет запрос vtable +0xF8, как native. Видимость spawned self проверяется
на следующей record или в конце блока. Для каждой загрузки мод выводит ключи saved map
(buckets +0x08, count +0x10; узел: key +0x00, offset +0x08, next +0x10). Сайты сверяет
`tools/check-save-trace.bat`.

Контексты слоёв Game создаёт со своей копией vtable `eCEntityDynamicContext` (Game+0xf2fcb8,
RTTI тот же). Её слот +0x120 — thunk +0x782465 `jmp [IAT]` на Engine 0x69bde0. Хук только на
Engine vtable в игре не срабатывал, поэтому мод хукает оба слота.

В игре 2026-10-22 загружены Risen_Save_0004 и Risen_Save_0000, логи лежат в
`build/tests/save-trace-ingame{,-2}/`. Результат по каждой загрузке: у всех 126 посещённых слоёв
есть context, включая SysDynTemp и тестовые. Все 123 ключа сейва совпадают с `GetFileName`
посимвольно. Две spawned записи 0004 находятся через GetEntity сразу после своей записи. Одна
flag=1 запись (self {C8E7624E-...}) не находит self ни в одном сейве. Сверка с моделью по
записям — задача 1.4.3.

## Native provenance

| Функция | Module+RVA | Что подтверждает |
|---|---|---|
| gCSaveGameManager::ReadSaveGameHeader | Game+0x99b320 | 28-byte TOC, magic, compression bit, seek к metadata |
| gCSaveGameManager::WriteSaveGame | Game+0x99b4c0 | Metadata=28, затем preload, world, modules; заполнение offsets |
| gCSaveGame::Read / Write | Game+0x99ac50 / 0x99ae20 | Versions/title, шесть полей, world name, image и extension |
| gCWorld::ReadSaveGame / WriteSaveGame | Game+0x995b80 / 0x9960b0 | 16-byte header, origin-relative map, removed IDs, legacy=0 |
| gCDynamicLayer::ReadSaveGame / WriteSaveGame | Game+0x8cfb10 / 0x8cfc20 | GetFileName lookup и запись origin-relative offset |
| eCEntityDynamicContext::ReadSaveGame / WriteSaveGame | Engine+0x69bde0 / 0x69c330 | 8-byte block header, размер payload и число records |
| eCEntityDynamicContext::WriteSaveGame overload | Engine+0x69c530 | 65-byte entity header, IDs, flag и payload size |

`tools/check-savegame-compatibility.py --game .. --out <json>` теперь проверяет 20 Game
exports, 17 call sites, 10 activation sites, 7 Engine exports, 17 reader byte sequences,
5 record calls, GetID/SetID vtable slots и equality двух SharedBase типов: точный saved
key и GUID-only PropertyID. Проверены три полных module SHA256.
Дизассемблирование — штатный `tools/pe_disasm.py`.

## Проверки и воспроизведение

Пять табличных tests в `tests/savegame.rs`: raw/compressed и versions 1/2, Unicode,
exact filename keys, opaque ranges; неверные headers/counts/offsets/overlaps, усечение
каждого prefix проверяемой части, checksum/trailing data и границы лимита распаковки.
Два теста заголовков проверяют native/spawned/empty records, все IDs/extra, заимствование
opaque bytes, offsets, лимиты, неверные flags/counts/sizes и усечения. Структурные
fixtures не объявляются полноценными игровыми сейвами.

В существующий `compatibility_check` добавлен отдельный режим (из `rust/`):

```powershell
cargo run --release -p risen-formats --example compatibility_check -- --savegames <SAVE_DIRECTORY> <NEW_OUTPUT_DIRECTORY>
```

Режим не загружает проект и не меняет сейвы; stdout — JSON, logical-byte копии пишутся
только в новый выходной каталог. JSON включает все entity headers и logical ranges.
Уже существующий каталог отклоняется до записи.
Обычный `compatibility_check GAME` сохранён.

Семь настоящих сейвов: 865 layer blocks, 765 removed IDs, 42026835 logical bytes.
Независимый Python zlib/struct reader побайтно сверил все logical files, metadata,
filename/offset/size/count каждого block и каждый removed GUID/extra. SHA256 всех семи
источников совпал с начальным снимком. Evidence: `build/tests/savegame-reader-development/`
(`native.json`, `corpus.json`, `oracle-result.json`, `result.json`). Установка в игру и
runtime загрузка сейва не выполнялись. Сопоставление EditPlan с layer index готово
отдельным этапом (`notes/savegame-impacts.md`).

Entity header audit 2026-10-21: 34,728 records во всех 865 blocks разобраны до точной
границы; 34,726 native и две spawned записи. Независимый Python struct/zlib/UUID reader
сверил каждый ID/extra, flag, payload range/size и SHA256 непрозрачного payload, logical
копии побайтно и исходные семь save SHA256 прежние. Evidence:
`build/tests/savegame-entity-development/{records.json,oracle-result.json,native.json}`.
Кандидаты parent/creator, saved-only и removed IDs теперь сопоставляются отдельно
через EditPlan (`notes/savegame-impacts.md`). Полная семантика property sets, modules,
порядок загрузки и фактическое runtime разрешение этих целей остаются открытыми.

Payload audit 2026-10-22: `EntityRecord::decode_payload` читает envelope, отдельные
set frames и 19 concrete native encoding profiles. `SavedSet::object` читает inline
objects, `sector_persistence` — первый semantic class-data профиль; подробности и
reproduction — `notes/savegame-payloads.md`. Это отдельный opt-in слой над прежним
container/header API, его ошибки не скрывают исходные payload bytes.
