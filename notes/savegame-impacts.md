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

Отдельный слой чтения payload готов 2026-10-22: set envelopes, concrete native encoding
profiles, inline objects и saved SectorPersistence — `notes/savegame-payloads.md`.

## Saved property sets / SectorPersistence versus EditPlan

`savegame_impact_with_payloads(&vfs, &refs, &save)` расширяет тот же guarded identity
report полем `payload_diagnostics`. У двух прежних API оно None. Каждый корректный
record сохраняет layer/record/range, все set frames в исходном порядке, properties
с именем/типом/версией/range и sector entries. Ошибка envelope/object/semantic profile,
пустой placeholder, неизвестный type ID и непрочитанные class data остаются явными
uncertainties/opaque ranges. Повреждённые headers перечислены отдельно; другие blocks
продолжают проверяться. Дубли saved sets, properties и sector names не схлопываются.

Set candidates — все project property sets с тем же ненулевым self GUID и точным
именем concrete native class из reviewed type-ID профиля, в world-scoped inputs
до/после. Индексы entity/set принадлежат соответствующему снимку; связь сохраняется
по GUID/class, поэтому rename/transfer не теряют набор из-за смены индекса или файла.
Saved-only/spawned owners без project self ID остаются unbound и uncertain; наличие
creator template не подменяет их фактическое runtime состояние.

`orphaned_by_plan` отмечает потерю прежнего project owner/set/property correspondence.
Уже отсутствовавший target не выдаётся за новую потерю. Это диагностика проектных
входов, а не утверждение об удалении runtime объекта. Все неоднозначные candidates
остаются в отчёте; missing/ambiguous world и filename scope тоже оставляют uncertainty.
Properties связываются по **имени и типу**, со всеми matching slots для каждого set
candidate. Полная семантика сохранённых значений ещё не проверена: uncertainty
обязательна даже при единственном project match. Дополнительно `reference_scan`
показывает schema-backed GUID/name wire references, включая nested native objects;
форматы и границы API — `notes/savegame-payloads.md`. Ошибка reference decoder остаётся
set uncertainty. Наличие декодированной ссылки не доказывает её runtime target.

`project_input_changed: Option<bool>` сравнивает два уникальных project set inputs,
включая outer class version/magic и object bytes. String sites нормализуются через
reviewed `StrWalk`/`Remap` в отдельную временную таблицу; source bytes не меняются.
Обычный transfer с remap поэтому не даёт ложного изменения. Непроверенные layouts,
неверные string refs и missing/duplicate sets дают None с comparison issues.
Это сравнение baseline/final authoring inputs, **не** сравнение сейва с историческим
проектом и не обещание, что saved state устарел или успешно применится в native reader.

Saved SectorPersistence имена сопоставляются без ASCII-регистра только с **main list
мира сейва**, включая unselected entries. Наличие одноимённого SEC вне списка не
создаёт target. Для каждого saved entry сохранены before/after candidates, startup и
selection отдельно от saved enabled flag; missing/ambiguous resolution и saved дубли
явно uncertain. `binding_changed` сравнивает эти candidates; `orphaned_by_plan`
показывает потерю имени или owner/set. Entries сохраняют исходный порядок применения.

`project_entries_before/after` отдельно показывают authored persistence того же owner,
в world-scoped layers, по тому же sector name. `project_entries_changed` сравнивает
имена/значения в порядке записей, без ложного изменения от переноса owner/слота.
Сохранённый flag не отождествляется ни с authored persistence, ни с EnabledOnStartup.
Rename сектора может оставить в сейве прежнее, теперь несвязанное имя, хотя authored
project entry уже переписан. Родительский report и set uncertainties продолжают
действовать на эти entries; runtime activation/load order не симулируются.

`saved_entity_contents_checked`, runtime/migration flags остаются false. Новый API
только читает, использует прежние mounted project/reference baseline guards и не
меняет CompatibilityPolicy или savegame файлы.

Воспроизведение existing runner (из `rust/`):

```powershell
./target/release/examples/compatibility_check.exe --savegame-payload-impacts <GAME> <SAVE_DIRECTORY>
```

Режим расширяет четыре прежних сценария: layer rename, subtree delete, sector rename,
final composed noop. Общий проверочный слой подбирается среди небольших shared blocks,
чтобы не строить полный graph для сотен пробных entity deletions большого первого
слоя. Полный mounted project/reference baseline и исходные save bytes проверяются
повторно в конце. JSON содержит counts, affected records/sets/properties и все saved
SectorPersistence entries, не копируя полный payload каждого неизменённого набора.

Проверено 2026-10-22: 346 workspace tests passed (один helper ignored), release audit
и native provenance прошли; Clippy — 25 прежних library warnings, без новых в изменённых
файлах. Два новых табличных tests покрывают rename/delete/unregister/transfer/rewrite/noop,
нормализацию string remap, duplicate owners/sets/properties, unknown/native/malformed
payloads, placeholders, world-only sector resolution, saved дубли, authored state changes,
missing world и stale baseline refusal. Проверки read-only; backup не создаётся.

На 7 сейвах выполнены 28 reports: 138912 records / 718716 sets / 1533972 properties /
8080 saved sector entries. Counts, ranges, affected set/property metadata и все saved
sector flags/имена сопоставлены с предыдущим независимо разобранным payload audit.
Subtree delete оставляет 7 orphaned records / 77 sets; sector rename теряет 7 saved
name bindings и меняет authored entry correspondence. Final noop не даёт ложных
изменений. Семь исходных SHA256 и mounted project/template baseline прежние.
Evidence: `build/tests/savegame-payload-impact-development/{impacts.json,result.json,
sha256-before.json,sha256-after.json,native.json,test-final.log,build-final.log}`.
Reproduction cross-check — локальный `build/verify-savegame-payload-impacts.py`.
Установленные игровые файлы не менялись, runtime/save migration не проверены.

## Native load order versus EditPlan

`savegame_impact_with_load_order(&vfs, &refs, &save)` расширяет identity report полем
`load_diagnostics`; у прежних API оно None. Для original и final graph отдельно
воспроизводится native порядок из `notes/savegames.md` («Native порядок загрузки»):
removed IDs убивают project entities до слоёв (`removed_kills`), затем слои мира в
порядке SysDyn-reorder/main list/SEC с visit `Read`, `NoSavedBlock`,
`SectorNotSaveGameRelevant`, `SysTempLayer` или `Uncertain`. `unread_blocks` — блоки
сейва, которые не прочитает ни один слой: игра их игнорирует.

Для каждого record (порядок индекса сейва) `before`/`after` содержат все visits:
шаг, outcome (`Applied`, `MissingSelf`, `Spawned{attached}`, `MissingCreator`,
`UncertainCreator`) и источник parent/creator на этот момент (`Project`, `Template`,
`SavedEarlier`, `Removed`, `Missing`, `Null`). Spawned record видит только **предыдущие**
spawns: parent из следующей записи даёт unattached entity. Creator-entity не
классифицируется (`UncertainCreator`). Пустой visits = блок не читается; несколько —
слой зарегистрирован в нескольких секторах. `changed_records` считает records с
другой последовательностью outcome/parent/creator.

Неизвестный `SaveGameRelevant`, невыбранный сектор, неоднозначная регистрация или
несовпадение VFS/SEC написания имени без доказанного ключа дают `Uncertain` и
`uncertain=true` у records — модель не угадывает. `LOAD_MODEL_ASSUMPTIONS` в отчёте
перечисляет native основания, условия, подтверждённые в игре (ниже), и два
оставшихся непроверенных. Это диагностика, не загрузка: runtime/migration flags
остаются false, сейвы не меняются.

### Сверка с игрой (2026-10-22)

Dev-мод `save_trace` (OpenSpec 1.4.1) записал загрузку Risen_Save_0004 и Risen_Save_0000;
`compatibility_check --savegame-load-dump <GAME> <SAVE> <NEW_JSON>` выдаёт прогноз модели
(noop plan) по слоям и записям, `tools/check-save-trace-ingame.py <save_trace.log> <load> <json>`
сверяет их по каждой записи. Итог: 0 расхождений, 4370 + 5068 записей.

- Все 126 посещённых слоёв имеют entity context. 126 = 125 слоёв модели + `SysDynTemp_*`:
  этого слоя нет в данных (SEC сектора SysDyn его не перечисляет), игра создаёт его в
  рантайме и пропускает по имени — блока у него нет, результат модели тот же.
- `GetFileName` = SEC-написание + `.lrent` для всех 125 слоёв и равно ключу сейва для
  всех 123 прочитанных блоков. В World нет слоя, у которого VFS- и SEC-написание
  различаются, поэтому этот случай остаётся непроверенным (`filename_uncertain`).
- Каждый ненулевой parent (`Project`) и creator (`Template`) найден до lookup, как
  предсказано; единственный `MissingSelf` (`Game_Start_NPC_01` #7) не найден и в игре.
  В World нет SaveGameRelevant-секторов, не выбранных миром, — их ID map не проверена.
- Оба spawn (0004) видны по сохранённому GUID после своей записи (SetID работает), parent
  найден = `attached:true`.

Evidence: `build/tests/save-trace-compare/{model-*.json,compare-*.json,sha256-*.json}`,
трейс `build/tests/save-trace-ingame-2/`. SHA256 сейвов не изменились; `save_trace` убран из
`bin/mods` (копия в `removed-from-bin/`).

Воспроизведение (из `rust/`):

```powershell
./target/release/examples/compatibility_check.exe --savegame-load-impacts <GAME> <SAVE_DIRECTORY>
```

Проверено 2026-10-22: табличный test `load_order_replays_native_branches_over_original_and_final_graphs`
(SysDyn reorder, SysDynTemp, non-relevant сектор, unread/stray blocks, removed kill,
forward/backward spawned parent, missing/entity creator, delete/unregister/rename layer,
неизвестный SaveGameRelevant); 350 workspace tests passed. Native check — 15 load-order
сайтов в `tools/check-savegame-compatibility.py`.

На 7 сейвах, 28 reports по 34728 records: каждый saved block читается ровно одним слоем,
unread blocks и uncertain records — 0. 192 слоя каждый раз пропускаются как
SaveGameRelevant=false, и ни у одного из них нет блока; ещё 1–2 relevant слоя на сейв
не имеют блока (`NoSavedBlock`). Это согласуется с симметричным native writer. Обе spawned записи (Risen_Save_0004) — `Spawned{attached:true}`
с template creator и project parent. В четырёх сейвах native record
`Game_Start_NPC_01.lrent` #7 `{C8E7624E-7A7E-499F-BEB2-146DDA870AEC}` даёт `MissingSelf`:
GUID нет ни в mounted project, ни в templates, игра пропустила бы его payload
(связано с OpenSpec 3.2: это NPC `Beach_Seaman_Dead`, удалённый нашим тестовым loose-override
2026-10-14; в PAK-копии он есть, после `revert_override` запись снова найдётся). Для `BD_Waterfall_NPC.lrent`: layer rename — 2 records
перестают читаться, delete — 1 `MissingSelf`, sector rename и noop — 0 изменений.
SHA256 сейвов и mounted baseline прежние. Evidence
`build/tests/savegame-load-order-development/{impacts.json,result.json,native.json,test.log,
clippy.log,sha256-before.json,sha256-after.json}`. Runtime проверка не выполнялась.
