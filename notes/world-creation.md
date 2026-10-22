# Самостоятельный пустой проект мира — Rev.2045

`registry::Index::create_world(name, WorldDonors { world, sector, layer }, local_selection)`
возвращает общий `EditPlan`: changes/preview/then/merge → save → document::Plan → apply.
Это отдельный пустой мир с собственными регистрациями, а не копия содержания исходного мира.
Опциональный `create_world_with_persistence` добавляет проверенный SysDyn/World_MCP (см. ниже).
Герой, стартовая точка, поверхность, scripts и игровой сценарий не создаются; runtime загрузка
и playable new game этим шагом не подтверждены. CLI-команда остаётся этапом полного CLI.

## Комплект

Для `Fresh` создаются только новые пути под `data/common/projects/fresh/`:

| Файл | Содержимое |
|---|---|
| `fresh.wrl` | Проверенный WRL header + новый `#G3:/.../fresh.wrldatasc`, IsPersistable=true |
| `fresh.wrldatasc` | Свежая `[Sector.List]`, единственный Fresh_Main=true |
| `fresh_main.sec` | Новый enabled/startup/persistent SEC с единственным Fresh_Main layer |
| `fresh_main.lrent` | Пустой enabled context, один plain DRE с новым GUID и пустыми bounds |
| `fresh_local.wrldatasc` | Только при `Some(bool)`: собственная запись Fresh_Main с указанным bool |

`None` означает отсутствие local списка, штатный world selection=true. `Some(false)` явно
оставляет сектор невыбранным; `Some(true)` выбирает его. SEC enabled/startup и main saved bool
не подменяют local selection. Ни один исходный WRL/main/local/SEC/LRENT не изменяется.

Имя использует общий профиль создания: 1–64 ASCII буквы/цифры/underscore, первая не цифра;
Windows devices и SysDyn prefix запрещены. Пути нормализуются без учёта ASCII-регистра.
Basenames всех создаваемых видов должны быть свободны во всём registry snapshot, включая
не создаваемый optional `_local`. Уже существующие имена не выбираются по первой найденной копии.

## Проверенный профиль донора

Низкоуровневый `ProjectFile::world_like` сохраняет весь префикс string table и properties,
меняя только world-data pointer; legacy WRL <36, неверный путь и переполнение u16 table
отвергаются. Checked create дополнительно принимает только уникальный `IsPersistable:bool`.
SEC требует EnabledOnStartup/SaveGameRelevant/IsPersistable bool, optional пустые typed
EntityLayers/GeometryLayers. Непустые встроенные arrays, неизвестные/дублированные поля и
неправильные типы дают отказ: произвольные donor dependencies не копируются в новый мир.

LRENT использует `empty_like` с plain DRE, identity matrices, без creator/property sets;
набор world entities не переносится. Из метаданных layer header поддержаны EntityType=0,
пустой OriginImportName, IsPersistable:bool; context — invalid ID:bCGuid (также stock null
valid ID с 2026-10-21) и ContextBox:bCBox.
Отсутствующие optional поля не добавляются. Invalid ID payload/extra остаётся точным, его
namespace не угадывается. IsPersistable/enabled выставляются в true, ContextBox property
сбрасывается в EMPTY_BOX вместе с context/root bounds. GUID DRE создаётся заново; прежние
identity/GUID/name refs не remap-ятся. Выходной слой обязан не иметь references/name refs/gaps.

Общий старый `empty_like` не переписывался: согласование ContextBox property выполняет новый
checked create. Остальные callers этого helper требуют отдельного ревью перед расширением
их checked workflow. Парсеры по-прежнему сохраняют неизвестные данные; отказ относится к
операции создания, а не к чтению или lossless round trip исходного файла.

## Проверки перед записью

`EditPlan::after` теперь запрещает новым файлам менять разрешение регистраций в неизменённых
документах. В частности, disabled/orphan missing SEC/LRENT entry не может незаметно привязаться
к новому одноимённому файлу. Явное изменение source registration в составном плане отдельно
видно в changes. Итоговый GUID/name graph защищает прежние targets и unique DRE identity.

`GameVfs::loose_destinations` показывает активные физические кандидаты, включая отсутствующие
файлы, NoPhysical и раскрытые wildcard mounts. Registry save и guard перед apply требуют
единственный согласованный game-shaped destination: нет mount, remap, конфликт alias либо
не раскрывшийся новый wildcard directory дают отказ до backup/write. Старый `.find` для
отсутствующего файла сам по себе этого не доказывал. Mountlist bytes также остаются baseline.

Сохранение проверяет весь mounted registry/project/template набор и точные bytes, включая
доноров. Создание local/destination/dependency после планирования блокирует apply. Все 4/5
файлов устанавливаются одной Documents-транзакцией с backup; откат — `document-restore`.
Сначала откатывается более новая правка нового мира. PAK не меняется; это не операция
удаления loose override и не попытка скрыть архивный файл.

635 прежних reference gaps полного snapshot не обходятся: создание не удаляет/переименовывает
прежние identities и не переносит неизвестные зависимости в новый слой. Его собственный
reference profile обязан быть полным; известные прежние name targets не могут стать
неоднозначными из-за нового DRE. Для delete/rename прежние глобальные запреты сохраняются.

## Проверки

`build/tests/world-create-development/`: donor-audit, corpus-final, cargo-tests-final,
build/clippy logs и result.json. Example из `rust/`:

```powershell
cargo run --release -p risen-formats --example world_create_check -- ../.. ../build/tests/NEW_STAGE
```

Runner читает весь mounted corpus, готовит по три local варианта для каждого WRL-донора,
проверяет save plans на исходной VFS без apply и выполняет три install/readback/restore
только в новом изолированном game-shaped дереве. Донорный LRENT там сохраняется непустым;
WRL/SEC регистрации адаптируются к минимальной staged структуре. Исходные registry/reference
baselines проверяются заново в конце. Установленная игра не изменяется и не запускается.

Результат 2026-10-20: 274 workspace tests (один служебный ignored), 79 registry + 10 world +
10 VFS fixtures. Побайтно совпали 776 mounted документов: 5 WRL, 5 WRLDATASC, 354 SEC, 412
LRENT. По пяти настоящим WRL — 15 create plans; 5 save plans проверены на полном snapshot
без apply. В изолированном дереве из 5 документов настоящий Testlevel_Kurt_01 сохранён
непустым, новый мир прошёл 3 create/readback/restore (4/5/5 файлов), ContextBox очищен.
Два меньших донора с непустым OriginImportName дали явный отказ. Исходные 776 registry /
3092 reference baselines прежние; 635 старых gaps остаются диагностикой, а не удаляются.
Debug/release собраны, release CLI 14:34:52; Clippy lib/registry/world/VFS/example завершён
с 23 прежними library warnings, новых в изменённых модулях нет. SHA256 CLI — в result.json.

## Новый мир с SectorPersistence — 2026-10-21

`Index::create_world_with_persistence(name, donors, local_selection, persistence_donor)`
расширяет обычный `create_world`: последний аргумент — уникальный LRENT-донор с DRE и
прямым дочерним World_MCP. Создаётся 6/7 документов, включая новые
`SysDyn_{fresh GUID}.sec/.lrent`. Main и SysDyn регистрируются в новом main list;
optional local list выбирает SysDyn=true независимо от заданного выбора Main.
Прежний `create_world` по-прежнему создаёт минимальный комплект без persistence.

У World_MCP новые GUID и единственный `gCSectorPersistence_PS`, с явными начальными
Main=true и SysDyn=true. Прежние sector entries и прочие sets донора не копируются.
Это записи persistence, а не замена `EnabledOnStartup`: свежая активация использует
SEC startup properties; перенос записи с false не меняет startup сектора.
Native activation/savegame gate проверен отдельно в `notes/sector-activation.md`.

**Освещённый мир (2026-10-22, OpenSpec 2.5).** Без остальных sets у World_MCP нет солнца/неба:
EditorPlay01 был с чёрной землёй, героем-силуэтом и пересвеченным небом. Стоковый Testlevel_Plane
держит sky/light на своём World_MCP (значения почти как у World: Intensity 4.28/4.33, Hour 12/10).
`create_world_with_environment` (те же аргументы) дополнительно копирует из донора ровно по одному
`ENVIRONMENT_SETS`: eCDirectionalLight, eCHemisphere, gCClock, eCSkydome, eCSpeedTreeWind,
eCPhysicsScene, eCPrecipitation — в порядке донора, persistence на своём месте. Скрипты
(gCGameScript/gCScriptRoutine), gCDamage и billboard-mesh мира World не копируются.
`world_install --environment`: пользователь подтвердил в игре освещённую землю, героя и нормальное небо
(`build/tests/created-world-look-development/`).
Это отдельный узкий профиль создания, а не разрешение общего transfer для всех
raw layouts. Входной persistence payload проверяется до замены; дубли, неизвестная
версия/свойства set, creator, иной owner name/pose/hierarchy дают отказ.
Поддержаны stock версии entity/geometry 214, entity flags layout 217, node 210,
identity matrices и два наблюдаемых варианта world bounds: ±1e18 и ±1e10 (Physics).
Нулевой valid Context.ID сохраняется как штатный placeholder собственного ID; ненулевой
valid ID не переносится. Схема namespace подтверждена в `notes/reference-coverage.md`.
Bounds/сферы owner сохраняются, root/context/ContextBox согласуются. Строки собираются
заново, поэтому заполненная исходная таблица из 65536 строк не мешает новым записям.

Native Game.dll Rev.2045: `CreateSystemSector` 0x999940 формирует имя `%s_%s` из
system marker и нового GUID; `GetSystemSector` 0x998c80 ищет сектор по marker в имени.
`CreateWorldMCP` 0x997fe0 ищет entity по `World_MCP`, при отсутствии создаёт в system
layer, затем добавляет отсутствующие clock/weather/script/persistence sets.
Новый профиль использует штатные имена, но сам не синтезирует эти остальные sets.
Disassembly и SHA256 модуля сохранены в `build/tests/persistence-create-development/`.
Startup, погода, игровой сценарий и загрузка существующих savegames этим не проверены.

Через `preview → transfer_sector → then` сектор с persisted enabled/disabled теперь
переносится в такой новый мир одной Documents-транзакцией. Значение переезжает в новый
set, из прежнего set удаляется только его запись; payload сектора и entity GUID не меняются.
Общие registration/GUID/name/persistence/mounted-baseline guards остаются обязательными.
Изменение донора или появление нового SysDyn-файла до apply блокирует запись до backup.

Проверки: `tests/registry/creation.rs`, example `persistence_donor_check GAME NEW_STAGE`:
полный mounted корпус читается без записи, проверяются доноры и dry-save plans, затем
установка/перенос/readback/точный restore выполняются только внутри NEW_STAGE.
Итоги текущего прогона — `build/tests/persistence-create-development/result.json`.

Результат 2026-10-21: 317 workspace tests (один служебный ignored), 109 registry fixtures;
776 mounted round trips побайтны. Все 5 SysDyn доноров дали 15 планов по local вариантам;
один create dry-save и один составной create+transfer dry-save проверены на полном снимке.
В отдельном дереве реальный Testlevel_Kurt_01 прошёл 3 install/readback/restore (8/9/9 файлов)
с сохранённым enabled=true; disabled=false дополнительно проверен fixture. Снимки 776 registry
и 3092 reference документов остались точными. Native check подтвердил 19 exports и два SHA256.
Release CLI 08:55:39; Clippy — 23 прежних library warnings. Runtime тест не запускался.

## Список миров `Projects.prj` — 2026-10-22

New Game находит мир только через `data/common/projects/Projects.prj` (gCProject в
GENOMFLE, как `.wrl`/`.sec`). Свойства: `Worlds` (bTRefPtrArray<gCWorld*>, записано пустым),
`ActiveWorld` (bCString, пустая строка), `IsPersistable=true`. Имена миров лежат в class data:
`u16 version=200, i32 count, count × string index`. Stock: World, Work_Import_Meshes,
Testlevel, Testlevel_Plane, Testlevel_Physics.

Native Game.dll Rev.2045 `gCProject::OnRead` 0x98fad0: пустое имя пропускается; к имени
добавляется статическая строка `.wrl` (инициализатор 0x48a090) и файл ищется по имени через
`eCArchiveManager::GetFile` (без каталога); не найден — молча пропуск, найден —
`ImportWorld` 0x98fec0, который по `GetFileBaseName` не добавляет уже известный (`GetWorld`,
без учёта регистра) мир. Поведение GetFile при двух файлах с одним именем не проверено; наш
`vfs.find` в этом случае отказывает.

`risen_formats::project_list::ProjectList`: read/write без потерь (неизвестная версия
читается и пишется, но `with_world` её отвергает), `world_names`, `lists` (no-case),
`with_world(name)` — дописывает имя в конец, повторно использует существующую строку,
отвергает дубль в любом регистре, пустое/не-Latin-1/управляющие символы.

`EditPlan::list_world(&vfs, name)` (2.1.2) добавляет мир в смонтированный `Projects.prj`
в том же плане: файл привязывается к текущим mounted bytes (отдельный baseline, как у
шаблонов) и пишется loose override `data/common/projects/Projects.prj` в общей
Documents-транзакции с backup; откат — тот же `document-restore`. `create_world*` сам список
не меняет: вызывай `list_world` после создания (и после `then`/`merge`). Отказы:
нет смонтированного списка, имя уже в списке (любой регистр), `<name>.wrl` не единственный
world-документ итогового registry, другой baseline у `merge`, `then`-план, построенный не на
выходе предыдущего списка. `apply` повторно сверяет mounted bytes списка и отказывает до
backup. Документный слой разрешает ровно этот путь `.prj` (round trip перед записью).

Проверено: `tests/project_list.rs` (4 fixtures), 354 workspace tests. Настоящий mounted
`Projects.prj` (272 байта) побайтно совпал после чтения/записи, все 5 имён однозначно
находят `<name>.wrl`: `compatibility_check --project-list <GAME>` →
`build/tests/project-list-development/project-list.json`.

2.1.2: 3 новых registry tests (create и create_with_persistence + list → apply → restore
побайтно, отказы, перепроверка перед apply, then/merge), 357 workspace tests.
`persistence_donor_check` теперь кладёт настоящий `Projects.prj` в изолированное дерево:
3 install/readback/restore (9/10/10 файлов), список = 5 stock + `Fresh`, восстановлен
побайтно; dry save с `list_world` на полном mounted snapshot прошёл. Игровые файлы не
менялись (`persistence-isolated.json`). Runtime пока не проверен (2.1.3).

## Первый запуск «играбельного» мира — 2026-10-22

`world_install EditorPlay01 --transfer Testlevel_Plane_Intern_01 --transfer Testlevel_Plane_Nav`: герой и камера
есть, небо есть, герой стоит на y=400 из данных; после прыжка висит в позе падения навсегда (земли с
коллизией нет: `Meshes_01` содержит только корень, свойства «плоскости» в SysDyn нет). Quicksave в этом
состоянии не срабатывает, сохранение через меню работает.
Загрузка этого сейва роняет игру: `gCWorld::GetSystemSector` 0x998c80 ищет системный сектор через
`bCString::Contains(ms_strDynamicEntitySector, 0)` → `Find(..., ignoreCase=false)` по `GetFileBaseName`,
то есть **с учётом регистра**, а `create_world*` записал файлы `sysdyn_{guid}.*` строчными. Нет совпадения →
null → AV в `GetSystemLayer`+0x19 при выгрузке мира перед загрузкой сейва. Новые файлы должны сохранять
штатное написание (`SysDyn_{GUID}`). Evidence `build/tests/crash-20261022-191749`, план — OpenSpec 2.4.2a/b.

Исправление и повтор (тот же день): реестр сохраняет исходное написание путей (2.4.2a), dry-run пишет
`EditorPlay01/EditorPlay01.wrl`, `SysDyn_{GUID}.sec`. Земля нашлась: сектор `Testlevel_Plane_Meshes_01` регистрирует
**два** слоя — пустой `Testlevel_Plane_Meshes_01.lrent` и `Testlevelmesh_Plane_01.lrent` с сущностью
`Testlevelplane_01` (eCMesh_PS + eCCollisionShape_PS в начале координат); разведка 2.4.1 смотрела только одноимённый
слой. Стоковый Testlevel_Plane: герой стоит на y≈-1. `world_install EditorPlay01 --transfer Testlevel_Plane_Intern_01
--transfer Testlevel_Plane_Nav --transfer Testlevel_Plane_Meshes_01`: герой ходит, прыгает и приземляется (y=-1),
сохранение через меню и загрузка этого сейва работают. `--savegame-load-dump`: 5 секторов, 6 слоёв (SysDyn первым),
10 records, 0 unread/issues. Вид: пересвеченное небо, чёрная земля, герой силуэтом — не разбиралось.
Evidence `build/tests/playable-world-ingame/`.
