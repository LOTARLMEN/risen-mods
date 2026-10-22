# Инвентаризация ядра редактора и CLI — 2026-10-19

Порядок пользователя: ядро → полный CLI → GUI → завершение физики. Основание этой карты —
текущий исходный код, а не отметки старых тестов. «Есть структура и write» не означает, что есть
готовая операция редактора с проверкой связей, атомарным отказом и безопасной установкой.

## Готовые возможности и пробелы

| Область | Что уже есть в библиотеке | Доступ из CLI | Чего не хватает |
|---|---|---|---|
| Архивы / VFS | `pak.rs`, `vfs.rs`: чтение G3V0, mounted priorities, loose overrides, aliases, отказ неоднозначного имени | `pak-list`, `pak-extract`, `vfs` | Общего редакторского доступа к документам и их изменениям; запись PAK не нужна для существующего loose workflow |
| Слои | `lrent.rs`: read/write, `empty_like`, bounds; `registry`: register/unregister/rename/reparent существующего слоя, составной document::Plan с проверкой итоговых ссылок | `layers`, `entities`, `find`, `layer-create`; `delete_file`/`revert_override` удаляют loose override; registry CLI впереди | Runtime/script/savegame name dependencies, расширение допустимых root profiles |
| Мир / секторы | `world.rs`: read/write SEC/WRL, `world_like/sector_like`; `registry`: register/unregister/rename/transfer, checked create_world; create_world_with_persistence добавляет собственные SysDyn/World_MCP и поддерживает перенос persisted state | `projects`, `world-sectors`, `layer-create`, `sector-set`; registry/create-world CLI впереди | Runtime startup/playable new world, расширение donor profiles; runtime/script/savegame зависимости имён файлов |
| Объекты | `DynamicContext::duplicate/remove`, `Lrent::import/spawn_template`; `reparent/transfer_subtree/remove_subtree/set_entity_name` и project-aware registry plans, checked rename с rewrite известных LRENT/TPLE name sites | `copy` (в том числе `--into`), `spawn`, старый `delete`; checked delete/rename/reparent/transfer CLI впереди | Runtime/script/savegame dependencies; import копии вложенного узла пока только через прямых детей DRE; расширение transfer layouts |
| Трансформации | `Lrent::translate/set_yaw/set_world_matrix`: потомки, local/world, bounds, embedded rigid/navigation poses, проверки отказа | `move` даёт перенос; yaw доступен у `spawn`; `ground` умеет наклон | Публичные операции вращения/масштаба с явной семантикой и native collider limits; ввод поворота/масштаба в `move` |
| Свойства | `value.rs`: typed values/arrays, navigation/water/interpolator/accessors, 66 enum-схем; `property_sets.rs`: donor add/remove/replace пяти visual-классов, native IDs, bounds/resources, project GUID/name guards и общий save plan | `--props`, `physics`, `climbable`; общие setters/sets CLI впереди | 15 enum-определений, непроверенные class data/GUID/script зависимости и политики gameplay/physics/navigation наборов |
| Шаблоны | `tple.rs`: read/write, `copy_named`, remap GUID/строк; spawn одиночного шаблона | `templates`, `template-copy`, `spawn --from-template` | Общая правка имени/свойств/наборов с валидацией; создание на основе донора и установка вместе с локализацией; copy/spawn multi-template пока отвергаются |
| Локализация | `tab.rs`: read/write, поиск, добавление/удаление строки, языковые колонки; общий document backup/readback | `tab`, `tab-set`, `tab-delete` | Проверяемая операция изменения ячеек/ключа вместо прямого изменения публичных rows; запись уже общая |
| Видимые ресурсы | `resource.rs`: inline properties/boundary; `geometry.rs`: позиции/индексы XMSH, часть actor geometry XMAC | `geometry`, OBJ export, bounds при spawn | Lossless модель и writer XMSH со всеми vertex streams, submeshes/materials; существующий `Mesh` хранит только позиции/треугольники и не годится для перезаписи оригинала |
| Коллизии / размещение | XCOM reader, примитивы, contact/ground/sweep и native scale checks | `contact`, `ground`, `snap` | Общий resource pipeline для записи/cooking; runtime-физика отложена по решению пользователя |
| Пользовательские ресурсы | Проверенный процедурный probe в `tools/probe-mesh-assets.py`; cache checks в examples, `asset_bundle.rs` и installer API в библиотеке | `asset-install`, `asset-restore` | Перенос поддерживаемого writer/cache/cooking workflow в ядро; общий importer. Probe не является редактором произвольной модели |
| Установка / откат | `risen-formats::project` + `document`: plan/apply, scopes, process/path guards, rollback, baseline и before/after; `asset_bundle`: parse validation | Обычные edits, `document-restore`, `layer-create`, `sector-set`, `world-restore`, `asset-install`, `asset-restore` | История/зависимости копий, семантические GUID/property summaries и общий CLI JSON |
| Совместимость проекта | `EditPlan::compatibility/save_with_policy`: финальные document/GUID/name/registration последствия; OfflineAuthoring / PreserveExistingProject, общий guard при apply | Пока API ядра | Индексация ссылок из scripts, семантическая совместимость правок и миграция savegames; сохранение прежних project bytes само по себе не сертификат любого runtime поведения |

## Архитектурные границы, которые нужно исправить

2026-10-21 добавлен read-only `savegame::SaveGame`: RISNSG01/zlib, metadata,
removed IDs, exact-filename layer index и checked opaque blocks (`notes/savegames.md`).
`EditPlan::savegame_impact` сопоставляет before/after layer bindings, effective inputs и
регистрации с конкретным сейвом (`notes/savegame-impacts.md`). `entity_records` читает
checked headers/IDs; `savegame_impact_with_identities` сравнивает self/parent/creator/removed
GUIDs с project candidates мира, отдельными templates и общим saved-ID индексом.
Отдельный `decode_payload` читает set envelope, 19 native encoding profiles и inline objects;
SectorPersistence class data разобрано (`notes/savegame-payloads.md`). Связь saved sets с EditPlan,
остальные class data/values, runtime target resolution/load order, modules, writer и миграция открыты.
Режимы `compatibility_check --savegames/--savegame-impacts` существуют в example runner;
публичной CLI-команды пока нет.

1. В начале инвентаризации в `risen-cli/src/project.rs` находились не только аргументы и вывод: планирование регистрации,
   Win32 process guard, scopes, manifest, атомарная замена, проверенные before/after и rollback.
   Эта логика и существующие тесты теперь перенесены в `risen-formats/src/project.rs`.
   Проверка staged asset bundle — в `risen-formats/src/asset_bundle.rs`. Печать сообщений осталась в CLI.
2. Исходно `EditLayer::save` и `EditTab::save` делали прямой `fs::write`, `template-copy` —
   `create_new`. У placement уже была собственная маршрутизация установок через `project::apply`.
   Теперь все эти пути используют общий `document::Target/Plan` с захваченным baseline.
3. Старые world/asset scopes сохранены. Добавлены отдельные Documents/File scopes с validators
   для LRENT/SEC/WRL/WRLDATASC/TPLE/TAB, новым `document-restore` и before/after snapshots.
   Поддержана явная операция удаления loose override, не скрывающая PAK-оригинал.
4. `StrWalk` знает расположение строк для переноса, но это не редактор значений.
   Неизвестный raw payload можно сохранить в том же документе; перенос с remap надо отклонять,
   если индексы внутри него не распознаны. Portal/vegetation/occluder и другие level-only классы
   намеренно не полностью поддержаны для переноса. Не следует обещать полный перенос всех типов.
5. У `set_world_matrix` есть общая математика и синхронизация, но это не доказательство допустимости
   любого масштаба для native физики. Новый scale API должен использовать известные ограничения
   из `notes/geometry-placement.md`, включая запрет non-unit triangle collider scale.

## Порядок реализации и критерии готовности

- [x] A. Общее ядро установки (2026-10-19). Перенести `project` и проверку `asset_bundle` в `risen-formats`;
  CLI вызывает те же функции. Старые world/asset manifests совместимы, все существующие tests
  (в том числе injected failures, stale baseline и exact game path) проходят. Библиотека не печатает.
- [x] B. Общий путь сохранения документов (2026-10-19). Явно расширить scopes/validators для TPLE/TAB/WRL;
  подключить writers слоёв, шаблонов и локализации к plan/backup/apply/restore. Сохранить staging,
  различать создание/замену/удаление loose override и скрытие объекта из PAK. Возвращать данные
  результата из ядра (files, before/after bytes, backup). Семантические GUID/property summaries и JSON
  остаются в C/G; данные исходника/результата не теряются и доступны вызывающему коду.
- [ ] C. Типизированные свойства. Начать с существующих scalar/string/vector/enum/GUID форматов;
  проверять тип и размер исходника, диапазон и конечность нового значения, предел string table.
  Ошибка не меняет документ; неизвестные значения и несвязанные bytes сохраняются. Сложные массивы
  и class data добавлять по проверенным layouts. Сначала обычные props, затем безопасные sets.
  Базовый codec выполнен 2026-10-19 (`value.rs`, `notes/typed-properties.md`); 66 enum-схем
  доступны по умолчанию (`enums.rs`, `notes/enum-catalog.md`), явная схема имеет приоритет.
  Диапазоны/цвета/Euler, массивы известных значений и вложенные object-base поля/массивы готовы
  (`value/object.rs`): заголовки/class data/opaque и donor table prefix сохраняются.
  Последняя проверка: 160 Rust + 6 generator tests, 3446 файлов побайтно,
  2499706 посещённых значений без opaque/refused; 346 value / 21 array / 19 nested probes,
  1 reference-array / 4 interpolator structural probes; `build/tests/structured-values-development/`.
  Navigation/water/interpolator, reference arrays и bool-container добавлены в value submodules;
  класс-данные и связи остаются границей codec; 15 enum по-прежнему открыты.
  Первая группа sets реализована в `property_sets.rs` (`notes/property-sets.md`): mesh/illumination/
  billboard/decal/strip, атомарные donor add/remove/replace, native IDs и общий document save plan.
  Непроверенные gameplay/physics/navigation peers и внешние ссылки дают отказ; дальнейшее расширение
  зависит от общего project resolver и проверки входящих ссылок из D.
  Ревью 2026-10-20: 179 Rust tests, 3089 LRENT/TPLE побайтно, 54 add/remove цикла на реальных
  владельцах; ванильный Titan no-op проходит. Неизменённые ресурсы и консервативные aggregate bounds
  отмечаются в отчёте; bCGuid/template proxy без схемы запрещены. Последний источник bounds удалять
  пока нельзя. Evidence: `build/tests/property-sets-development/result.json`.
- [ ] D. Граф мира и объектов. Операции rename/register/unregister/remove для слоя/сектора,
  reparent, cross-layer transfer и входящие ссылки. Не оставлять dangling refs молча; копирование
  и перенос — разные операции. Создание мира — через проверенный donor + реестр с readback.
  GUID/name/registry части реализованы 2026-10-20 (`references.rs`, `registry.rs`,
  `notes/project-registry.md`): snapshots, typed/raw входящие ссылки, явные missing/ambiguous/gaps
  и guarded внешние GUID refs в property sets. 198 tests; 3092 LRENT/TPLE побайтно / 73078 GUID refs;
  776 registry документов / 772 связи и 1552 VFS lookups; string remap 3089/0 ошибок.
  Main/local выбор и SEC flags различаются. 12 PC_Hero name refs Ambiguous; 635 GUID/raw gaps
  и 10058 missing GUID targets остаются диагностикой. Register/unregister существующих файлов
  реализованы через EditPlan → document::Plan: полные mounted guards, GUID/name assessment,
  атомарный main/local, 211 workspace tests + 22 итоговых registry fixtures и 4 isolated restore.
  Составные registry планы, rename_layer/rename_sector/reparent_layer/transfer_sector готовы:
  merge/preview/then и final reference overlay, create-only destinations, source empty override при
  layer rename, сохранность SEC flags/list formatting. 224 workspace tests, 33 registry + 7 WRLDATASC
  итоговых tests; 5 операций/restore на непустом Testlevel_Kurt_01 с сохранением GUID/bytes.
  Evidence: `build/tests/registry-structural-development/`. Entity reparent/transfer реализованы:
  nested subtree, GUID/name/world pose без remap GUID, source/destination одной document-транзакцией,
  проверка одинакового непустого world membership и итоговых зависимостей. 412 mounted LRENT побайтно,
  364 transfers (38 nested), 315 reparents и 3 isolated save/restore на реальном доноре;
  `build/tests/entity-hierarchy-development/`, детали/ограничения в `notes/project-registry.md`.
  Checked entity deletion реализован через тот же EditPlan: final incoming GUID/name/gaps,
  subtree любой глубины, сохранность retained payloads/strings и PAK masking/restore.
  398 real in-memory deletion probes (38 nested), 412 LRENT побайтно и 3 isolated save/restore;
  `build/tests/entity-deletion-development/`. Полный stock snapshot с retained gaps даёт отказ.
  Checked entity rename: RejectIncoming/RewriteLayers, schema-backed LRENT sites,
  final reference-site pairing по owner GUID и прежнему target, document baseline guards.
  398 in-memory renames (38 nested), 3 isolated save/restore; `entity-names-development`.
  TPLE incoming-name rewrite добавлен через rename_entity_with_templates и оба preview;
  донорные LRENT/TPLE name APIs сохраняют exact name→GUID/namespace и проверяют final transaction.
  3092 документа побайтно, 12 реальных name rewrites (11 TPLE), 3 real-donor isolated save/restore;
  `build/tests/template-names-development/`. На следующем этапе 635→0 gaps: 232 Context.ID
  распознаны как own metadata, семь raw profiles подтверждены native, 620 portal refs добавлены.
  12 full-snapshot dry saves rename/delete проходят, включая NPC/navigation. Retained missing refs
  требуют точного owner/field/namespace/GUID/extra pairing; ambiguous names сохраняют candidate
  identities/order/locations. Новые unresolved зависимости и изменения targets отказывают.
  SectorPersistence file-name refs готовы (rename/unregister/transfer, `set_sector_persistence`,
  save guard; `notes/project-registry.md`). Физическое удаление: `delete_file` (loose-only)
  и `revert_override` (открывает PAK-копию) через `EditPlan.removals` и общий guard
  (`file-removal-development`). Runtime/script/savegame политика остаётся открытой. `notes/reference-coverage.md`, `build/tests/reference-coverage-development/`.
  Native startup/persistence порядок проверен: fresh Activate использует EnabledOnStartup,
  savegame-read gate включает UpdateSectors; missing entry сохраняет прежнее состояние.
  `register_sector_with_persistence` задаёт entry/absence одним планом, SEC bytes прежние;
  обычная регистрация не добавляет записи. `notes/sector-activation.md`.
  Самостоятельный пустой мир: `Index::create_world`, новый DRE GUID, согласованные ContextBox
  и root bounds, явный optional local selection, create-only destinations и document restore.
  Новые файлы не захватывают прежние missing registrations; физические назначения проверяются
  по активным mounts также до apply. `notes/world-creation.md`, evidence `world-create-development`.
- [ ] E. Трансформации и шаблоны. Общие операции rotate/scale поверх готовых matrices и bounds,
  затем изменение/копирование шаблонов и составная установка с текстами. Multi-template либо
  получает проверенную поддержку, либо остаётся явным незакрытым ограничением.
- [ ] F. Ресурсы. Первым закончить поддерживаемый static XMSH/XCOM/cache pipeline: lossless
  сохранение атрибутов оригинала, writer, отдельный cooker, staged import и transactional install.
  Материалы/текстуры, skinning/анимация, ландшафт со швами/LOD/navigation остаются отдельными
  открытыми работами; успешная процедурная wedge-сцена их не закрывает.
- [ ] G. Полный CLI поверх готовых операций A–F: общий JSON, typed set, rotation/scale,
  управление структурой, шаблонами/ресурсами, backups/history с диагностикой порядка restore.
  Существующие read-only команды не переписывать; live bridge не заменяет offline операции.

GUI начинается после согласованного функционала ядра и CLI. Полноту проверять по операциям,
а не по числу модулей; незавершённые resource formats сохранять видимыми в плане.

## Проверка исходной точки

2026-10-19: `cargo test --workspace` — 108 passed, один служебный process helper ignored;
`cargo build -p risen-cli` — успешно. Это свежие проверки текущего дерева до переноса.
Исторические in-game результаты остаются в TODO/тематических notes; здесь они не перепроверялись.

## Выполненный перенос A

Публичные `risen_formats::project::{plan, plan_sectors, apply, apply_assets, restore, restore_assets}`
и `risen_formats::asset_bundle::plan` доступны будущему редактору без зависимости от CLI.
Типы Change/Scope, guards и формат manifests сохранены. Для asset bundle вызывающий код получает
changes + expected baseline и передаёт их в `project::apply_assets`; UI/CLI сами отображают план.
Поддерживаемые расширения и логика сериализации игровых форматов при переносе не менялись.

После переноса: `cargo test --workspace` — 108 passed, один служебный helper ignored;
`cargo build --release` — успешно, CLI от 2026-10-19 09:36:40.
25 CLI-вызовов в изолированных деревьях проверили world/asset create+restore в обе стороны между
прежней и новой сборками, idempotent world restore, отказ чужого scope и последующих правок.
Совпали help (с нормализацией имени exe) и три dry-run; SHA256 80 установленных loose data/DLL/INI
совпали до/после. Игра не запускалась. Результат: `build/tests/editor-core-20261019/parity-093851/result.json`;
журнал команд рядом, cargo logs — каталогом выше. Проверка не означает завершения B–G.

## Выполненный шаг B

`document::Target` хранит исходный loose baseline, `Plan` проверяет данные и пути без записи,
`Plan::merge/apply` объединяет документы и возвращает `SaveReport` с backup и before/after bytes.
`remove_override` сохраняет различие между удалением loose файла и удалением сущности в слое.
Обычные CLI writers, включая прежний отдельный save_placement, используют этот путь. Старые
world/asset manifests и scopes не расширялись; новые Documents/File копии восстанавливает
`document-restore`. Установщики placement обновлены для новой команды отката.

Проверки 2026-10-19: 116 workspace tests (один служебный helper ignored), debug/release;
8 world tests дополнительно проверили SEC/WRL class validation. 3485 архивных записей побайтно
совпали после read/write: 410 LRENT, 2679 TPLE, 352 SEC, 5 WRL, 5 WRLDATASC и 34 TAB.
32 CLI-вызова проверили реальные доноры в изолированной установке, слои/шаблоны/TAB,
spawn/geometry --out, обратный порядок копий, отказ чужого scope и NoPhysical. Ещё 8 вызовов
проверили world/asset create+restore старой и новой сборками в обе стороны. Процессные проверки
использовали fake bin/Risen.exe, junction-проверки — временные каталоги; игра не запускалась.
SHA256 80 установленных loose data/DLL/INI прежние. CLI release от 09:55:47.

Результаты: `build/tests/document-save-20261019-095629/result.json`,
`build/tests/document-save-development/legacy-095629/result.json`; cargo/corpus logs в
`build/tests/document-save-development/`. Следующий шаг — C, типизированные свойства.
