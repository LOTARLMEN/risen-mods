# Диагностика EditPlan и конкретного сейва

`EditPlan::savegame_impact(&vfs, &save)` сопоставляет original/final project graphs с
layer-block индексом `savegame::SaveGame`. Функция только читает; ничего не применяет
к игре или сейву. Native layout reader — `notes/savegames.md`.

Before означает текущий захваченный baseline плана, не историческую версию проекта
на момент создания сейва. Уже отсутствовавшая привязка остаётся видимой и не выдаётся
за новую потерю из-за текущего EditPlan.

## Содержимое отчёта

- `world_before/world_after`: resolution мира из metadata сейва, WorldView и issues.
  Missing/ambiguous world, неразрешённые регистрации и scoped coverage gaps явны.
- `blocks`: все сохранённые blocks в исходном порядке; filename, size/count header,
  exact/case-variant candidates до/после, `binding_changed`, `project_input_changed`.
- `registration_context_changed`: изменения выбора секторов, SEC/startup flags,
  регистраций и разрешения зависимостей. Не отождествляется с изменением layer bytes.
- `project_layers_without_exact_block`: зарегистрированные слои итогового мира без
  точного возможного ключа в этом сейве. Это не диагноз повреждения: слой мог не иметь
  сохранённых данных изначально или ещё не быть загружен.
- `changed_documents`: итоговые effective bytes отличаются от baseline, включая
  packed copy при revert. Промежуточные шаги составного плана не считаются отдельно.

| Правка | Привязка блока | Project input |
|---|---|---|
| Rename layer | Старый ключ теряет кандидата, новый слой без старого ключа | Изменён source mask/new destination |
| Unregister layer | Блок остаётся в сейве без зарегистрированного кандидата | LRENT может быть прежним |
| Register retained layer | Прежний блок приобретает зарегистрированного кандидата | LRENT может быть прежним |
| Rename/delete/transfer entities | Имя слоя может остаться прежним | Изменён payload одного/двух LRENT |
| Rename sector / local selection | Layer key может остаться прежним | Изменён registration context |
| План вернул исходные bytes/registrations | Прежние candidates | Нет итогового изменения |

## Case и неопределённость имени

Native `gCDynamicLayer::ReadSaveGame` ищет GetFileName в saved map через bCString equality.
SharedBase+0xaf100 сравнивает длину и вызывает raw byte comparison helper +0x3ced0:
byte compare +0x3cee2 и qword compare +0x3cf23 не сворачивают регистр.
`tools/check-savegame-compatibility.py` проверяет equality export/call/bytes и точный
SHA256 SharedBase.dll, дополнительно к Game.dll/Engine.dll.

Registry использует нормализованные пути, но saved key не превращается в lowercase.
Отчёт сохраняет mounted VFS basename и SEC spelling + `.lrent`. При их расхождении либо
ambiguous source ставится `filename_uncertain`; оба варианта видны. У нового файла
mounted basename ещё нет, поэтому используются planned path и SEC spelling.
Case-variant candidates — только диагностика, не подтверждённое совпадение.
Несколько файлов с одним именем не сводятся к одному кандидату.

## Граница результата

Включены все main-list регистрации слоёв, в том числе не выбранные local list. Это
потенциальные входы; фактическое наличие native context, saved sector state и runtime
processing здесь не вычисляются. Issues/uncertain candidates нельзя считать успехом.

`saved_entity_contents_checked`, `removed_id_targets_checked`,
`runtime_compatibility_checked`, `savegame_migration_performed` всегда false: property
sets и полная runtime map не проверены. Saved-only candidates теперь индексируются,
но наличие записи не доказывает её загрузку. В базовом API
Removed IDs и неиндексированные ranges отражены как count/ranges.
Совпадение filename не означает совместимость GUID/property sets/scripts/modules.
Отчёт не ослабляет `CompatibilityPolicy` и не прикрепляет новый save guard: обычные
`compatibility`, reference assessment и `save`/transaction guards выполняются отдельно.

Проверяется mounted baseline project документов. Чужая правка файла после планирования
даёт отказ. Сейв передаётся как уже прочитанный immutable snapshot; происхождение
и актуальность исходного `.save` контролирует вызывающий код.

## Явная диагностика saved IDs

`savegame_impact_with_identities(&vfs, &refs, &save)` возвращает тот же отчёт с
`identity_diagnostics=Some(...)`; у базового API это поле None.
Требуется полный mounted reference snapshot этого game root. Проверяются набор и
effective bytes всех LRENT/TPLE, затем строится final preview плана. Добавленный,
удалённый или изменённый template даёт отказ, включая ещё не привязанные к плану TPLE.
В diagnostics включены:

- `scope_before/scope_after`: все main-list layer candidates мира сейва. Unselected
  и ambiguous inputs сохранены; issues мира/filename uncertainty остаются в отчёте.
- `records`: каждый checked record с именем блока/порядковым номером, native flag,
  размером opaque payload и `entity/parent/creator` GUID-диагностикой.
- У каждого ID: GUID/extra, `is_null`, world-scoped project entities `before/after`,
  отдельные mounted `templates_before/templates_after` и optional `saved_identity`.
  Последнее поле — индекс в общей таблице `saved_identities`, не runtime resolution.
- `removed_ids`: та же диагностика для каждого элемента removed array с исходным extra.
- `saved_identities`: одна запись на каждый ненулевой self/removed GUID; все checked
  locations `{layer,record,native_savegame_entity}` и индексы `removed_entries`.
  Таблица общая, поэтому повторные GUID не создают квадратичную копию всех matches.
- `header_issues`: block и ошибка с offset; повреждённый block не даёт частичных records,
  другие blocks продолжают проверяться. Пустой список records не означает успешный decode.

Сопоставление GUID[16] игнорирует extra по native equality; extra остаётся в отчёте.
Все дубли сохраняются. Индексы entity arrays не используются как identity, поэтому
сдвиг индексов после удаления не создаёт ложную смену target. Имя и путь показывают
rename/transfer; отсутствие исходной layer binding не мешает найти GUID в другом слое.
Это соответствует глобальному native existing-ID lookup, а не поиску только в saved layer.

Scope LRENT ограничен project candidates данного мира; templates взяты из всего
mounted reference snapshot и остаются отдельным пространством имён.
Пустые candidates не являются автоматическим отказом: объект мог быть создан во время
игры, сохранён только в сейве или относиться к непроверенному runtime input. Для flag=0
игра создаёт entity из creator template; отсутствие self ID в LRENT здесь нормально.
Для parent/creator видны все три семейства кандидатов. Нулевой GUID не получает
matches, даже при ненулевом extra. Saved-only цель и запись с тем же GUID в removed
array остаются видимыми одновременно; удалённая цель не вычитается из списков молча.
Само присутствие creator в LRENT не заменяет template; helper-parent template redirection
не вычисляется. Parent/creator потребляются spawn-веткой (native flag=false);
сохранённые поля native-записи показываются без требования успешного spawn lookup.

Saved records собираются из всех корректных indexed blocks, включая непривязанные
к проекту; malformed block не вносит частичные цели. Порядок records соответствует
индексу сейва, не порядку native загрузки. Наличие saved target, его дубли, self-cycle,
removed match или project/template match не доказывает доступность цели на нужном
шаге загрузки. Согласованность property-set payloads и runtime load остаётся открытой.

## Проверки

Три табличных tests в `tests/registry/compatibility.rs` проверяют потерю/захват привязки,
rename/transfer entities с прежними именами слоёв, final noop, local selection, case
variants/SEC-vs-VFS spelling, missing/ambiguous worlds/layers и stale baseline refusal.
Ничего не сохраняется, backup не создаётся.

В существующем runner (из `rust/`):

```powershell
cargo run --release -p risen-formats --example compatibility_check -- --savegame-impacts <GAME> <SAVE_DIRECTORY>
```

Runner выбирает общий слой с entity ID, присутствующим во всех сейвах, и поддерживаемыми
проверочными планами; выполняет четыре диагноза с identity diagnostics на каждом сейве.
JSON идёт в stdout. Проверка read-only. Исходные
bytes сейвов и полный mounted project baseline сверяются повторно в конце.
Evidence: `build/tests/savegame-impact-development/` (`corpus.json`, `native.json`,
`test.log`, `targeted-final.log`, `result.json`). Runtime проверка не выполнялась.

Результат 2026-10-21: 337 workspace tests passed, один helper ignored; финальные три
табличных теста прошли. На семи настоящих сейвах получены 28 диагнозов / 3460 block
comparisons четырёх составных сценариев для `Gyrger_Island_NPC_01.lrent`.
Последняя release сборка дополнительно проверена четырьмя диагнозами на staged копии
AutoSave. Проверены 23 native exports и три module SHA256; исходные семь save SHA256
и mounted project baseline прежние. Полная семантика saved entities/sets остаётся открытой.

Следующий этап 2026-10-21: два дополнительных табличных теста проверяют ID matching
при rename/delete/transfer/final noop, повторные saved records, spawned-only IDs,
removed IDs с extra, global lookup при отсутствующем saved layer binding, scoped
дубли, непроверенный block, missing world и stale reference snapshot. 341 workspace
tests passed, один helper ignored.

На семи сейвах: 28 диагнозов, 138,912 saved-record и 3060 removed-ID comparisons,
3460 block comparisons. Для `Gyrger_Island_NPC_01.lrent`: layer rename меняет 14 saved
ID locations суммарно; entity delete теряет семь candidates (по одному на сейв),
sector rename и final noop не меняют ID locations. Исходные SHA256 и полный mounted
project baseline прежние. Evidence `build/tests/savegame-entity-development/`
(`impacts.json`, `oracle-result.json`, `native.json`, `test.log`, `result.json`).

Этап 2026-10-22: parent/creator, templates и общий saved-ID индекс проверены одной
дополнительной табличной проверкой: delete/transfer родителя, разные пространства
имён, template duplicates, saved-only и removed-only цели, extra, null, matches между
blocks, stale mounted templates. Прежняя проверка malformed block также проверяет,
что он не вносит частичные saved targets. 342 workspace tests passed, один helper ignored.

На семи настоящих сейвах: 28 диагнозов / 277824 parent/creator comparisons;
независимый Python zlib/struct reader сверил число уникальных saved IDs, record/removed
links, null/non-null и parent/creator saved matches для каждого диагноза, а также все
spawn headers. У двух spawned records creator соответствует `It_1H_Sword_Rusty` и
`It_Skull_Berta`; self отсутствует в project LRENT, parent имеет project/saved candidates.
Это наблюдение о кандидатах, а не runtime загрузка этих объектов. Исходные SHA256 и
полный mounted project/template baseline прежние. Evidence
`build/tests/savegame-target-development/{impacts.json,test.log,build.log,result.json}`;
reproduction oracle — локальный `build/verify-savegame-targets.py`.

Отдельный следующий слой чтения payload готов 2026-10-22: set envelopes, concrete
native encoding profiles, inline objects и saved SectorPersistence —
`notes/savegame-payloads.md`. Эти данные пока не добавлены в EditPlan report;
`saved_entity_contents_checked=false` и runtime/migration flags сохраняют прежний смысл.
