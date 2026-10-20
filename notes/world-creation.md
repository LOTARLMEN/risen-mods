# Самостоятельный пустой проект мира — Rev.2045

`registry::Index::create_world(name, WorldDonors { world, sector, layer }, local_selection)`
возвращает общий `EditPlan`: changes/preview/then/merge → save → document::Plan → apply.
Это отдельный пустой мир с собственными регистрациями, а не копия содержания исходного мира.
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
пустой OriginImportName, IsPersistable:bool; context — invalid ID:bCGuid и ContextBox:bCBox.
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
