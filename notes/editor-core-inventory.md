# Инвентаризация ядра редактора и CLI — 2026-10-19

Порядок пользователя: ядро → полный CLI → GUI → завершение физики. Основание этой карты —
текущий исходный код, а не отметки старых тестов. «Есть структура и write» не означает, что есть
готовая операция редактора с проверкой связей, атомарным отказом и безопасной установкой.

## Готовые возможности и пробелы

| Область | Что уже есть в библиотеке | Доступ из CLI | Чего не хватает |
|---|---|---|---|
| Архивы / VFS | `pak.rs`, `vfs.rs`: чтение G3V0, mounted priorities, loose overrides, aliases, отказ неоднозначного имени | `pak-list`, `pak-extract`, `vfs` | Общего редакторского доступа к документам и их изменениям; запись PAK не нужна для существующего loose workflow |
| Слои | `lrent.rs`: read/write, `empty_like`, root/context bounds; неизвестные поля сохраняются | `layers`, `entities`, `find`, `layer-create` | Самостоятельные операции регистрации существующего слоя, переименования/удаления слоя и исправления ссылок сектора |
| Мир / секторы | `world.rs`: read/write SEC/WRL, `sector_like`; `wrldatasc.rs`: lossless add/toggle/remove записей | `projects`, `world-sectors`, `layer-create`, `sector-set` | Создание самостоятельного мира, rename/remove с проверкой связей; изменение списка слоёв сейчас возможно через структуры, готовой операции нет |
| Объекты | `DynamicContext::duplicate/remove`, `Lrent::import/spawn_template`, новые GUID, remap строк и внутренних ссылок | `copy` (в том числе `--into`), `spawn`, `delete` | Reparent; перенос с удалением источника одной операцией; import вложенного узла (сейчас только прямые дети DRE); общая диагностика входящих/внешних ссылок |
| Трансформации | `Lrent::translate/set_yaw/set_world_matrix`: потомки, local/world, bounds, embedded rigid/navigation poses, проверки отказа | `move` даёт перенос; yaw доступен у `spawn`; `ground` умеет наклон | Публичные операции вращения/масштаба с явной семантикой и native collider limits; ввод поворота/масштаба в `move` |
| Свойства | `props.rs` raw storage; `value.rs` typed read/write, default enum-каталог 62 схем, атомарные проверки и точные before/after; setters physics/climbable | `--props`, `physics`, `climbable`; общий CLI setter пока впереди | 15 enum-определений без схемы, сложные значения/массивы, add/remove property sets с проверенным class data и зависимостями |
| Шаблоны | `tple.rs`: read/write, `copy_named`, remap GUID/строк; spawn одиночного шаблона | `templates`, `template-copy`, `spawn --from-template` | Общая правка имени/свойств/наборов с валидацией; создание на основе донора и установка вместе с локализацией; copy/spawn multi-template пока отвергаются |
| Локализация | `tab.rs`: read/write, поиск, добавление/удаление строки, языковые колонки; общий document backup/readback | `tab`, `tab-set`, `tab-delete` | Проверяемая операция изменения ячеек/ключа вместо прямого изменения публичных rows; запись уже общая |
| Видимые ресурсы | `resource.rs`: inline properties/boundary; `geometry.rs`: позиции/индексы XMSH, часть actor geometry XMAC | `geometry`, OBJ export, bounds при spawn | Lossless модель и writer XMSH со всеми vertex streams, submeshes/materials; существующий `Mesh` хранит только позиции/треугольники и не годится для перезаписи оригинала |
| Коллизии / размещение | XCOM reader, примитивы, contact/ground/sweep и native scale checks | `contact`, `ground`, `snap` | Общий resource pipeline для записи/cooking; runtime-физика отложена по решению пользователя |
| Пользовательские ресурсы | Проверенный процедурный probe в `tools/probe-mesh-assets.py`; cache checks в examples, `asset_bundle.rs` и installer API в библиотеке | `asset-install`, `asset-restore` | Перенос поддерживаемого writer/cache/cooking workflow в ядро; общий importer. Probe не является редактором произвольной модели |
| Установка / откат | `risen-formats::project` + `document`: plan/apply, scopes, process/path guards, rollback, baseline и before/after; `asset_bundle`: parse validation | Обычные edits, `document-restore`, `layer-create`, `sector-set`, `world-restore`, `asset-install`, `asset-restore` | История/зависимости копий, семантические GUID/property summaries и общий CLI JSON |

## Архитектурные границы, которые нужно исправить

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
  Базовый codec выполнен 2026-10-19 (`value.rs`, `notes/typed-properties.md`); 62 enum-схемы
  доступны по умолчанию (`enums.rs`, `notes/enum-catalog.md`), явная схема имеет приоритет.
  15 неподтверждённых enum-определений, сложные типы/массивы и операции с sets остаются открытыми.
- [ ] D. Граф мира и объектов. Операции rename/register/unregister/remove для слоя/сектора,
  reparent, cross-layer transfer и входящие ссылки. Не оставлять dangling refs молча; копирование
  и перенос — разные операции. Создание мира — через проверенный donor + реестр с readback.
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
