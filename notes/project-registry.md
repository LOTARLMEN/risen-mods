# Граф регистрации проектов и entity-name ссылки — Rev.2045

`risen-formats::registry` читает mounted WRL/WRLDATASC/SEC/LRENT и даёт общий offline граф:
world → основной и optional local world-data → sector → layer. Это аудит и подготовка
проверок структурных операций. Register/unregister существующих файлов реализованы через
`registry::EditPlan` и `document::Plan`. Добавлены составные registry планы, rename слоёв/
секторов и перенос их регистраций; entity reparent/cross-layer transfer и checked deletion поддерживают вложенные узлы.
Игровые файлы при проверках не изменялись.

## Реестр файлов

Создание самостоятельного пустого мира — `Index::create_world` / `WorldDonors`,
`notes/world-creation.md`: отдельные WRL/main/local/SEC/empty LRENT через тот же EditPlan.
Новые файлы не могут незаметно захватывать прежние missing registrations. Save guards
проверяют активные loose destinations также для ещё отсутствующих файлов.

`Builder::add(path, bytes)` проверяет формат по расширению, полный parse/readback и сохраняет
точный baseline в `Arc<[u8]>`. Ошибка не добавляет документ. `Index::from_vfs(&GameVfs)` читает
эффективные файлы из `data/common/projects`, учитывая существующие loose/PAK приоритеты.
Неизвестные свойства и байты сохраняются исходными parsers; новая сериализация не вводилась.

`FileNode` содержит путь, вид, известную версию и отдельные flags сектора.
`Registration` содержит источник/поле, исходное написание, вид цели, saved list value и
Unique/Missing/Ambiguous/Invalid. Выключенные записи остаются связями графа.
Отсутствующий optional `_local.wrldatasc` не считается ошибкой обязательной регистрации.

`resolve(FileKind, spec)` поддерживает полный `#G3:`/виртуальный путь, путь относительно projects
и уникальный basename. Пути игнорируют ASCII-регистр. Неоднозначное короткое имя сохраняет
все варианты; отсутствующий явный путь не заменяется совпадением basename в другой папке.
`GameVfs::find_candidates` возвращает кандидаты по тем же правилам, `find` по-прежнему отказывает
при нескольких совпадениях. Corpus runner дифференциально сравнивает оба resolver.

Имена sector/layer в списках — basenames без дописываемого расширения. Пробелы, скобки и Latin-1
имена читаются; неподдержанные path-формы дают Invalid и coverage gap, а не «нет ссылок».
Legacy world без world-data, sector до v200, malformed/duplicate startup metadata также
оставляют gap. Дублированный `EnabledOnStartup` не превращается в значение первой записи.

`incoming(path)` возвращает Unique и потенциально входящие Ambiguous связи.
`assess_removal(paths)` исключает исходящие связи удаляемых документов и сохраняет входящие
от остальных, coverage gaps и отсутствующие документы. `require_clear_registration_graph`
проверяет только эту семью файлов: он не разрешает удаление entity/resource/script зависимостей.
Сохранение/установка/откат по-прежнему требуют соответствующих транзакционных операций.

`verify_vfs` сравнивает весь эффективный набор и точные bytes; ему надо передать свежий GameVfs,
чтобы увидеть новые loose overrides. Это проверка снимка, а не блокировка внешнего редактора.

## World view: регистрация и flags

`world_view(world)` возвращает основной/local список и записи основного списка в исходном порядке.
Для каждой записи отдельно сохраняются:

- `listed_value`: bool основной WRLDATASC записи;
- `local_value`: optional bool local списка;
- `selected_by_world`: штатное начальное true, затем local value; отсутствующий local ключ = false;
- `sector_enabled` и `sector_startup_enabled`: flags SEC;
- resolver сектора и его layer-регистрации, включая отсутствующие цели.

Native Game `gCWorld::OnRead` `0x995440` получает все пары основного `[Sector.List]` через
Engine `GetSectionBlock` (`0x727ec0`), импортирует сектора и ставит world selection=true
(`0x995a3e`). Затем успешное чтение `_local` включает override: `Contains/GetBool`,
`0x995a42..0x995a76`, пропущенная запись даёт false. Основной saved bool не используется
этим участком как итоговый world selection. Модель не смешивает его со startup/processing.
Штатный SysDyn reorder и дальнейший runtime жизненный цикл не симулируются.

Config section/key lookup использует `CompareNoCase`: Engine `eCConfigFile::Contains`,
`0x72a630`. Поэтому local ключи сопоставляются без ASCII-регистра. Local-only записи не
добавляются в основной список зарегистрированных секторов, но их сохранённые file refs видны графу.

## Register/unregister через общий transaction API

`Index::register_layer(sector, layer)` / `unregister_layer` меняют только список SEC.
`register_sector(world, sector, listed_value, local_value)` / `unregister_sector` меняют
main и имеющийся local WRLDATASC одной транзакцией. Цели должны уже существовать в snapshot;
при добавлении local selection задаётся явно (`Some(bool)` при local файле, иначе `None`).
Main saved bool не подменяет local selection или SEC flags. При unregister удаляется также
local запись; при register local-only запись обновляется с сохранением написания и комментария.
Shared world-data другого WRL отвергается, чтобы операция не меняла другой мир неявно.

Возвращаемый `EditPlan::changes()` доступен для предварительного просмотра без записи.
`edit.save(&vfs, &references)` даёт обычный `document::Plan`: `files()`, `apply()`, before/after,
backup в `risen-mods/backup/document-edits`, `project::restore_documents` /
`risen document-restore`. CLI-команды регистрации пока не добавлены (этап полного CLI впереди).
Для staging используется изолированное game-shaped дерево с собственным mountlist; remapped
physical destinations и NoPhysical=true отвергаются. Пример цикла — `registry_edits_check`.

До создания save plan и повторно до backup/write проверяется свежая mounted VFS: точный набор
и bytes WRL/WRLDATASC/SEC/LRENT, всех project LRENT и template TPLE. Reference snapshot обязан
охватывать весь `data/common/projects` того же game root. Guard переживает `document::Plan::merge`.
Составные registry edits собираются **до** `save`: `EditPlan::merge` объединяет независимые
правки одного точного baseline; конфликтующие bytes отказывают атомарно. Для последовательных
операций на одном файле — `plan.preview()?.operation(...)` и `plan.then(next)`. `then` проверяет,
что следующий baseline равен всему предыдущему preview; промежуточное состояние не записывается.
Одинаковые итоговые bytes объединяются, отменённые до baseline правки исключаются.
Оценка регистраций и GUID/name refs выполняется по общему результату. После `save` можно
добавить независимый TAB через `document::Plan::merge`; произвольные дополнительные WRL/SEC/
WRLDATASC/LRENT/TPLE edits по-прежнему отказывают, чтобы нельзя было обойти общий assessment.
Проверка read baseline не блокирует внешнего редактора между проверкой и записью.

Проверки регистрации используют Unique basename, даже когда caller передал полный путь:
списки не умеют хранить directory-qualified ссылки. Дубли SEC entries, legacy layouts,
invalid metadata, отсутствующая/неоднозначная цель и переполнение string table отвергаются.
Строковая таблица SEC не уплотняется; повторная регистрация использует прежний slot с тем же
ASCII-case-insensitive именем. Неизвестные свойства, reserved bytes и flags остаются прежними.
WRLDATASC сохраняет посторонние секции/строки/comments/EOL; новые имена допускают Latin-1,
пробелы и скобки, записываются одним byte на символ. Config syntax, control chars, paths,
Unicode вне Latin-1 и суффикс `.sec` не допускаются. Существующие unrelated missing stock
entries сохраняются; они не превращаются в новые валидные зависимости.

Итоговый граф различает зарегистрированные и выбранные для processing документы. Disabled
main/SEC entries продолжают считаться регистрациями, local-only сектор не добавляет мир.
Другой main world/sector путь к слою сохраняет его доступность. При потере последнего пути
(также при удалении последней прямой SEC ссылки в orphan sector) непустые слои проходят
`references::assess_removal`: входящие GUID/name refs, ambiguities и непокрытые retained payloads
дают отказ; ссылки от одновременно отсоединяемых entity owners исключаются. Пустой слой не
удаляет entity identities. Неполный registry graph блокирует отсоединение слоёв.
Добавляемые слои требуют unique identities, разрешённых typed GUID/name targets и отсутствия
собственных reference coverage gaps. Это offline snapshot policy, не доказательство native
порядка загрузки, runtime aliases или полноты arbitrary script/resource dependencies.

SEC/LRENT никогда не удаляются этими операциями, включая loose overrides: unregister правит
регистрации, а remove_override раскрывает архивную копию. Entity reparent/cross-layer transfer
описаны ниже; физическое удаление файлов и более широкие runtime/script/savegame зависимости
остаются отдельными задачами. Донорная name policy требует явного API, описанного ниже.

## Переименование и перенос регистраций

`Index::reparent_layer(layer, from_sector, to_sector)` объединяет detach/attach в одном плане.
`transfer_sector(sector, from_world, to_world, listed, local)` атомарно переносит main/local
регистрацию с явными флагами destination. Остальные родители и SEC processing/startup flags
сохраняются. Source/destination должны различаться; уже существующая destination registration,
shared world-data и неправильная local selection дают отказ. Это перенос регистрации файла,
а не entity-поддерева или файловой директории.

`rename_sector(sector, new_basename)` создаёт SEC под новым именем с теми же bytes и меняет
**все** входящие WRLDATASC keys, включая local-only и orphan списки. `WorldData::rename_sector`
заменяет только диапазон ключа: bool spelling, порядок, пробелы, comments, EOL и неизвестные
секции сохраняются. Старый SEC остаётся mounted и не зарегистрирован прежними списками.

`rename_layer(layer, new_basename)` создаёт LRENT с исходными bytes, GUIDs и entity names;
переписывает все входящие SEC slots без компактизации строк. По старому пути устанавливается
пустой override через `Lrent::empty_like`, чтобы PAK-копия не дублировала перенесённые GUID.
В этом профиле требуется plain DRE root с identity matrices, без sets/creator; уже пустой
context также поддерживается. Старый DRE в новом файле сохраняет GUID; пустой override
получает новый DRE GUID. Arbitrary root layouts отвергаются, исходный PAK не изменяется.

Save assessment строит итоговый GUID/name граф с заменёнными/новыми LRENT и связанными TPLE edits.
Идентичность, которая сохраняется в зарегистрированном destination, не считается удалённой;
реальная потеря последнего пути к сущностям всё ещё проверяет incoming GUID/name и coverage.
Изменяемые/добавляемые слои требуют unique GUIDs и покрытых resolved dependencies. Incoming
name ambiguity отказывает; прежняя unique name resolution обязана указывать на тот же GUID.
В частности, новый пустой DRE не может сделать прежнюю ссылку по имени неоднозначной.

Новое имя — Latin-1 basename без расширения, config/path injection, Windows device syntax,
trailing dot/space и совпадения с существующим basename где-либо в snapshot. Case-only rename
и переименование `SysDyn*` не поддерживаются. Неполное registration coverage блокирует rename.
Зарегистрированные file refs обновляются, но arbitrary script strings/runtime aliases и
savegame filename dependencies не доказаны; автоматической установки в игру эти проверки не означают.

Старые source paths резервируются оставшимися SEC/пустыми LRENT; для отмены используется
`document-restore`, а не rename обратно на уже занятый путь. Все новые пути — create-only;
повторный fresh VFS проверяет их отсутствие, bytes исходных документов, template set и
точные bytes mountlist. Изменение destination/config до apply даёт отказ до backup/write.
Составные операции используют один document manifest и прежнюю проверку закрытой игры.

## Смена родителя и перенос entities

`Index::reparent_entity(layer, entity_index, parent_index)` и
`transfer_entity(source_layer, entity_index, destination_layer, parent_index)` возвращают
тот же `EditPlan`: preview/then/merge → final GUID/name/registry assessment → `document::Plan`.
Индексы привязаны к точному snapshot; корень DRE имеет индекс 0 и не переносится.
Низкоуровневые `Lrent::reparent` / `transfer_subtree` меняют только память; перенос возвращает
индекс нового корня поддерева в destination и атомарно меняет оба документа.

GUID вместе с extra, имена, creator, property sets и их pose copies сохраняются. Мировые
матрицы, собственные world/local boxes и spheres остаются точными; меняется только local matrix
переносимого корня: `world * inverse(new_parent_world)`. Local matrices потомков и их aggregate
bounds сохраняются. Матрицы новой цепочки родителей и потомков проверяются на согласованность;
обратная композиция должна укладываться в `0.001 + abs(component)*0.000002`.
Сингулярный/неаффинный parent, nonfinite/overflow, цикл, несколько родителей и disconnected узлы
дают отказ без изменения документов. Reparent на себя/потомка/прежнего родителя также отвергается.

Transfer вырезает поддерево с любой глубины, перенумеровывает оставшуюся source hierarchy,
добавляет группу в destination и remap-ит только известные string sites. Префикс destination
string table и весь source table сохраняются. Неизвестный layout/неверный индекс/переполнение
таблицы и duplicate GUID дают атомарный отказ; GUID remap и поиск произвольных bytes не применяются.
Bounds пересчитываются только у старых/новых предков и DRE; необычные авторские aggregate bounds
предков сохраняются консервативно, поэтому после ухода ребёнка они могут не сузиться.
При переносе последнего поддерева source остаётся mounted: прежний DRE GUID, EMPTY_BOX и штатная
пустая sphere `[-FLT_MAX,0,0,0]`. Удаление loose-файла не используется и PAK-копия не открывается.

Save проверяет итоговые исходящие зависимости обоих слоёв, incoming name ambiguity, сохранность
прежних unique name resolutions и полный mounted baseline/config до записи. Перенесённая entity
должна сохранить **тот же непустой набор зарегистрировавших миров**; disabled entries учитываются,
local selection и SEC flags не меняются. Слои разных миров, shared-layer membership mismatch и
unregistered transfer отвергаются. Whole-layer rename имеет прежнюю отдельную политику регистрации.
Это проверка сохранённых графов: arbitrary script strings, runtime aliases, navigation gaps и
совместимость с существующими savegames остаются отдельными задачами. CLI-команды — следующий этап CLI.

Evidence 2026-10-20: `build/tests/entity-hierarchy-development/`. На mounted LRENT 412 byte-identical
round trips, 364 in-memory transfers (38 nested) и 315 reparents с сохранением identity/world pose/payload.
34 transfer-пробы отклонены из-за непроверенных string layouts (portal/vegetation/occluder/persistence/
particle); это ограничения покрытия, не потеря неизвестных данных. С 2026-10-22 portal room/occluder/
vegetation переносятся (`StrWalk::for_transfer`, `notes/reference-coverage.md`): по корпусу transfer-walker
отказывает 6 из 50406 entities (persistence 5, обрезанная particle 1) вместо 401; 395 новых переносов в памяти
сохранили разрешённые bytes (`build/tests/transfer-profiles-development/survey.txt`). Реальный трёхобъектный донор
`Harbour_Town_Dyn_Deco2` прошёл reparent, nested transfer и transfer-back через save/apply в изолированном
дереве из 2685 документов; три reverse restores вернули все bytes. Исходные 776 registry и 3092 reference
baseline сверены заново; игровая установка не изменялась.

Итоговые проверки: 233 workspace tests (один служебный ignored), 42 registry fixtures,
debug/release; CLI release 13:05:06. Clippy workspace завершён с прежними предупреждениями
в других участках; в новых hierarchy/entity edit модулях предупреждений нет. Повторный corpus
на финальном коде — `corpus-final.json`; сводка, timestamps/SHA256 CLI и ограничения — `result.json`.

## Удаление entities и поддеревьев

`Index::delete_entity(layer, entity_index)` готовит `EditPlan` для удаления non-root узла
с любой глубины вместе со всеми потомками. Индекс относится к точному snapshot; DRE (0)
удалять нельзя. `Lrent::remove_subtree` — отдельная атомарная операция в памяти. Старые
`DynamicContext::remove` и CLI `delete` остаются низкоуровневыми операциями прямых детей DRE;
CLI ещё предстоит подключить к checked API на этапе полного CLI.

Hierarchy проверяется целиком до обхода; malformed pairs, disconnected/cyclic узлы,
nonfinite geometry и overflow bounds дают отказ без изменения документа. Иерархия оставшихся
entities перенумеровывается, сохраняются GUID/extra, имена, creator, все poses, собственные
bounds, sets и неизвестные payloads. Строковая таблица не уплотняется и не remap-ится.
Меняются только aggregate bounds старых предков и context/root bounds; authored extra
extents сохраняются консервативно. Удаление последней ветви оставляет исходный DRE.

При `save` потерянные identities определяются по итоговому GUID-графу всего составного
плана. Сравнивается число кандидатов: удаление одной из duplicate GUID entities тоже
отвергается. `references::Index::assess_deleted(targets, final_graph)` проверяет unique
baseline identity, отсутствие её в результате, все retained incoming GUID/name refs и
coverage gaps. Имена удалённых targets берутся из baseline: отсутствие имени в final index
не скрывает входящую name-ссылку и не разрешает выбрать другого одноимённого кандидата.
Отдельная name-stability policy также проверяется только для оставшихся владельцев.

Внутренние ссылки/gaps удаляемых owners исчезают вместе с ними; индексы после удаления
не используются для сопоставления owners. Составные delete/delete, reparent→delete,
transfer→delete и delete→unregister используют один итоговый assessment и один document
manifest. Непроверенные retained payloads в любом документе snapshot блокируют deletion:
это намеренно более строго, чем проверки локальной правки сохранённых identities.
Unregister владельца само по себе не удаляет его payload из reference snapshot.

Слой остаётся mounted. Для PAK-источника создаётся изменённый LRENT override, исходный PAK
не трогается; удаление override раскрыло бы исходные entities и не является этой операцией.
Backup/read guards/restore — общий `document::Plan`, включая свежие registry/project/template
наборы и bytes до записи. Runtime aliases, произвольные scripts и существующие savegames
остаются за границей доказанного offline покрытия; это не политика редактирования savegame.

Evidence: `build/tests/entity-deletion-development/corpus.json`, пример `entity_deletion_check`.
412 mounted LRENT побайтно, 398 удалений в памяти (38 nested), включая сохранность всех
неизменяемых serialized bytes; 3 isolated save/restore на настоящем Harbour_Town_Dyn_Deco2.
Staging содержит donor и только замыкание его template-зависимостей (7 документов), а не
скрытое предположение о полном покрытии ванильного корпуса. Отдельная попытка plan/save
на полном snapshot дала отказ из-за 635 retained gaps; установка в исходную игру не выполнялась.
Итог: 244 workspace tests (один служебный ignored), 53 registry fixtures, debug/release;
CLI release 13:52:37. Clippy lib/registry/example завершён с 23 прежними library warnings,
без предупреждений в изменённых модулях. Сводка и SHA256 CLI — `result.json` рядом с corpus.

## Entity-name ссылки (политика редактирования)

`references::Index` теперь дополнительно содержит `NameReference`, `resolve_name`,
`unresolved_names` и `incoming_names`. Обход включает typed values, вложенные object-base,
reference arrays и raw class data через общий layout walker. `SiteKind::EntityName`
остаётся строковым remap site, но отдельно распознаётся как зависимость по имени.
Пустое/отсутствующее имя не считается зависимостью; неверный индекс оставляет coverage gap.

Имена entity — **точные Latin-1 строки с учётом регистра**. Engine
`eCEntityStringProxy::ResolveEntity` (`0x6b1f70`) и `eCSceneAdmin::GetEntityByName` (`0x69a690`)
используют одну name map; helper `0x21a780` вызывает `bCString::operator==`.
SharedBase `0xaf100` сравнивает длину и bytes без преобразования регистра.
Снимок сохраняет все совпадения, вместо выбора первого загруженного native instance.

`assess_removal` GUID-графа учитывает также входящие name refs; ambiguities консервативно
считаются входящими к каждому совпадающему кандидату. Удалённые владельцы исключаются.
Arbitrary script strings и runtime aliases этим не покрываются.

### Checked rename entity

`Index::rename_entity(layer, entity_index, name, NameReferencePolicy)` возвращает тот же
составной `EditPlan`. `RejectIncoming` отказывает при известных входящих ссылках в LRENT;
`RewriteLayers` меняет точные `SiteKind::EntityName` во всех mounted project LRENT. Typed,
nested object/array/reference-array и raw class-data sites используют существующие layouts
`strs`, без поиска строк в произвольных bytes. Обычные bCString/script/resource strings
с тем же текстом и имена других entities не меняются. TPLE читаются и участвуют в assessment,
но не переписываются этой операцией: retained incoming TPLE reference блокирует save.

Низкоуровневый `Lrent::set_entity_name` меняет только имя non-root entity в памяти. Новое имя —
непустая printable Latin-1 строка до 65535 bytes, без control chars; регистр значим. DRE (0),
неверный индекс и переполнение string table отвергаются атомарно. Существующий exact slot
используется повторно; иначе строка дописывается. Исходные slots не меняются/не уплотняются,
GUID/extra, poses, bounds, metadata, неизвестные payloads сохраняются побайтно.

Save требует unique GUID и unique итоговое имя переименованной entity, полный registry graph
и отсутствие retained reference coverage gaps. Неуникальное прежнее имя разрешено только
если итоговая операция не меняет retained ambiguous dependencies: произвольного выбора
кандидата нет. Existing reference sites сопоставляются по GUID/namespace владельца и пути
поля, а не по entity index/имени слоя. После rewrite каждый прежний unique target обязан
остаться тем же GUID/namespace; deleted owner исключается. Missing proxy не может незаметно
привязаться к newly named entity. При ambiguous target изменение затронутых кандидатов либо
набора кандидатов даёт отказ. Цепочки rename, swap через временное имя, rename+transfer/delete
проверяются на общем результате; промежуточные имена не устанавливаются.

Mounted registry/project/template baseline и итоговые bytes защищает прежний document save
guard; добавление template с конфликтующим именем до apply тоже блокирует запись. Внешние
scripts/runtime aliases и existing savegames этой offline политикой не покрываются.
CLI для rename пока не добавлен. Общая политика donor property-set dependencies ниже остаётся
отдельной; безопасный rename не разрешает перенос произвольных наборов с name refs.

Evidence: `build/tests/entity-names-development/corpus-final.json`, example `entity_names_check`.
412 LRENT побайтно, 398 in-memory renames (38 nested) с полной проверкой неизменяемых bytes;
3 isolated save/restore на Harbour_Town_Dyn_Deco2 (7 staged документов). Одна настоящая
LRENT name-ссылка `PC_Hero` обновлена только в памяти; TPLE-ссылки не переписывались,
полный snapshot отказал из-за 635 retained gaps. Источники 776 registry / 3092 reference
документов проверены заново; установленная игра не менялась.
Итог: 258 workspace tests (один служебный ignored), 67 registry fixtures, debug/release,
CLI release 14:08:02. Clippy lib/registry/example — 23 прежних предупреждения, новых в
name/reference/registry модулях нет. Сводка и SHA256 CLI — `result.json` рядом с corpus.

### TPLE incoming-name rewrite и donor name guards (2026-10-20)

`Index::rename_entity_with_templates(layer, entity, name, &references)` расширяет rename на
schema-backed TPLE sites. Имена самих template entities и обычные строки не переписываются.
План связывается с точным полным template baseline; создаёт overrides через общий document API
и проверяет конечные зависимости/coverage так же, как LRENT rename. Старый RewriteLayers
сохраняет прежнюю семантику и отказывает при retained incoming TPLE refs.

Для последовательного rename нужны **оба** preview: `preview()` для registry и
`preview_references(&original_refs)` для LRENT/TPLE. `then` требует соответствия обоих baseline;
`merge` допускает независимые registry-only edits, проверяет template snapshots и output conflicts
атомарно. Исходный mounted reference snapshot передаётся в `save`; preview не заменяет read guard.
Stale/added/removed template files, mount changes и неоценённые merged edits блокируются до backup.
Known typed/array/nested/raw sites используют тот же walker, что LRENT; unknown bytes остаются exact.

Property sets имеют отдельные явные `plan_layer_with_name_dependencies` и
`plan_template_with_name_dependencies`. Они сохраняют имя вместе с target GUID/namespace,
включая donor-self name; автоматической name-перепривязки к новому владельцу нет.
Final transaction guard не допускает retarget/rename/missing/duplicate цели, даже если GUID остался.
Обычные donor API по-прежнему отклоняют непустые name dependencies; profiles и raw GUID limits
сохранены. Детали — `notes/property-sets.md`.

Evidence: `build/tests/template-names-development/corpus.json`, example `template_names_check`.
412 LRENT + 2680 TPLE побайтно; все 12 PC_Hero references (1 LRENT, 11 TPLE) обновлены в памяти,
template identity/name slots и прежние строки сохранены. Full save по-прежнему блокируется 635
retained gaps. В 6 staged документах с настоящими Harbour_Town_Dyn_Deco2/TPLE donors и явно
подготовленной name dependency прошли rename, rename-chain и donor-name save/restore.
Все source registry/reference baseline проверены повторно; game files не записывались.
Итог: 285 workspace tests (один служебный ignored), 84 registry / 37 property-set tests;
debug/release, CLI 15:02:22. Clippy lib/tests/example — 23 прежних library warnings, новых нет.
Повторный donor probe на 3089 архивных документах: 513 no-op и 54 cross-document цикла,
как до изменений. Сводка, SHA256 CLI и полные логи — `result.json` и соседние файлы evidence.

### Полный mounted snapshot: устранение общей блокировки

Следующий этап снял 635 gaps без снятия unknown-data guards: Context.ID — собственные IDs,
семь raw reference-only profiles подтверждены native, добавлены 620 portal GUID references.
Подробная provenance и точный legacy particle profile — `notes/reference-coverage.md`.
Теперь 0 gaps / 73698 refs; 10058 missing targets и 12 ambiguous PC_Hero refs сохраняются
как диагностика, без замены GUID нулями или выбора первого кандидата.

Только name edits и checked delete допускают retained missing GUID dependency: missing до/после,
неизменные owner GUID, field, namespace/GUID/extra. В регистрациях/transfers и смешанных планах
сохраняется строгая проверка. Retained name sites уже проверены verify_name_edits; при ambiguity
сравнивается весь ordered candidate list по GUID/namespace/document/name. Изменение candidate set,
порядка или места, capture missing name и потеря resolved target по-прежнему блокируются.
Сдвиг индексов несвязанных owners/candidates не выбирает нового target.

Для absent loose outputs используется spelling активного VFS entry. После resolve_path только
на Windows допускается ASCII case-equivalence; remapped/conflicting mounts не приравниваются.
12 dry-save rename/delete на шести mounted слоях проходят, включая три NPC/navigation слоя.
Они не применялись к игре; три отдельных save/restore выполняются на isolated real-donor fixture.
297 workspace tests, 19 native exports / два SHA256 проверены; evidence `reference-coverage-development`.

## Sector persistence (`gCSectorPersistence_PS`, 2026-10-20)

Каждый stock мир хранит в своём `SysDyn_{GUID}.lrent` entity `World_MCP` с этим set:
список basenames SEC + сохранённый enabled. Всего 5 sets (World 288 записей, Testlevel 35,
Testlevel_Plane 16, Work_Import_Meshes 8, Testlevel_Physics 2), TPLE не используют.
Native Game: `gCWorld::DoAfterWorldActivate` и `ReadSaveGame` вызывают `UpdateSectors`
`0x99aa20`; каждая запись ищется `gCWorld::GetSectorIndex` `0x998990` (`CompareNoCase`
по секторам main list текущего мира) и передаётся в `gCSector::OnEnable`. Несовпадение
только логируется. `gCSector::Enable` переключает сектор (`UpdateSector` `0x99abd0`), OnWrite
пересобирает список (`CollectSectors` `0x99a5d0`); SaveGameRelevance=2. Это file-name
зависимости: rename сектора без правки списка терял бы состояние при восстановлении (`_Off`=0).
Уточнение 2026-10-21: fresh Activate использует `EnabledOnStartup`; UpdateSectors gated
флагом чтения savegame, отсутствие entry оставляет предыдущее состояние.
Порядок и проверка native bytes — `notes/sector-activation.md`.

`registry::Index::sector_persistence()` даёт записи отдельно от `registrations`: они не
делают сектор частью мира и не участвуют в обходе регистраций. Strict layout (version 1,
array header 1, count, entries v1 + bCString + bool, весь payload); неизвестная версия,
неверный index, flag >1, дубль имени без учёта регистра или несколько sets у entity дают
coverage gap. Missing SEC (stock `Testlevel_Plane_Sascha_01`) — диагностика, не gap.

Операции (общий EditPlan/save/backup/restore):
- `rename_sector` переписывает все записи со старым именем во всех слоях, значение и
  остальные bytes сохраняются; строковая таблица LRENT только дополняется.
- `unregister_sector` удаляет запись этого мира (как CollectSectors при сохранении).
- `transfer_sector` удаляет запись источника и добавляет то же значение в set мира-получателя;
  мир без set (например, созданный `create_world`) даёт отказ.
- `set_sector_persistence(world, sector, Some(bool)|None)` — явная установка/удаление;
  установка требует main-list регистрации, удаление также убирает неактивные записи.
  Нужен ровно один set в слоях мира, принадлежащих только этому миру; иначе отказ.
- `register_sector_with_persistence(world, sector, listed, local, Some(bool)|None)` —
  регистрация и явное добавление/удаление entry одним планом; `None` допускает мир без set.
  Обычный `register_sector` не меняет persistence. SEC/startup bytes прежние в обоих случаях.

Save guard `persistence::verify` сравнивает итоговое состояние per (world, имя сектора):
у сектора, зарегистрированного до и после, persisted state не меняется неявно (например,
удаление `World_MCP`); новая регистрация не подхватывает прежнюю неактивную запись;
снятый с регистрации сектор не оставляет свою запись. Явные `set_sector_persistence`
разрешены и переживают `merge`/`then`. Существующие GUID/name guards не ослаблены:
unregister/transfer stock слоёв с входящими refs по-прежнему отказывают.

Evidence: `build/tests/sector-persistence-development/` (`corpus.json`, `test.log`),
fixtures `tests/registry/persistence.rs`, пример `sector_persistence_check`.

## Физическое удаление файлов проекта (2026-10-20)

PAK не изменяются, поэтому удалить можно только loose override. Если под ним есть packed
копия, удаление её открывает. Это две разные операции (`registry/files.rs`):
- `delete_file(vfs, "<name>.<ext>")` — loose-only документ без packed копии исчезает из мира.
  Расширение обязательно (тип файла). При packed копии отказ с подсказкой `revert_override`.
- `revert_override(vfs, ...)` — loose override снимается, игра читает копию из PAK. Открытая
  копия проверяется как правка содержимого: registry edges, GUID/name assessment, persistence.
  Уже отсутствующая ссылка на том же owner/field допускается (как при checked delete/rename),
  новая неразрешённая — отказ.

`EditPlan.removals` хранит путь → открываемая копия (None = файла нет). Итоговый registry
строится без удалённых документов. После удаления файла ни одна registration нетронутых
документов не должна изменить resolution: исчезающая цель и бывшая неоднозначность,
ставшая уникальной, дают отказ. Поэтому зарегистрированный файл сначала снимают с регистрации
(`then`), и только потом удаляют. Слой с содержимым проходит общую deletion-проверку
входящих GUID/name. `merge`/`then` отказывают при записи и удалении одного документа.
`then` превращает запись поверх открытой копии в обычную замену override.

Save: `document::Plan::remove_override` (backup восстанавливает файл). Registry guard
перед apply снова проверяет loose-источник, mount и байты открываемой packed копии.
Reference guard считает итоговые nodes по открытой копии или без документа.
Runtime/script/savegame зависимости по именам файлов не проверяются.

Полный mounted snapshot (dry-save, без записи): 776 документов, 21 loose override. Revert
проходит у 16: 12 SEC Testlevel_Plane, `Testlevel_Plane.wrldatasc`, `World.wrldatasc`,
`Game_Start_Dyn`, `Game_Start_Item`. `Game_Start_NPC_01` отказывает: в PAK-копии есть
ссылка на отсутствующий `{1FC6626D-9DE6-4D0F-A4B7-D1F8C9290A7B}` (6 вхождений против 5 в override),
то есть на месте, где override её не имел. Stock-missing `{FD366F9F-…}` есть в обеих копиях
и проходит. Отличить stock-дефект от цели, удалённой другим override, можно только по
графу из одних PAK; пока это отказ. Четыре RisenMods SEC/LRENT зарегистрированы,
`delete_file` отказывает.

Решение OpenSpec 3.2 (2026-10-22): граф «только из PAK» не строится. Причина отказа оказалась
конкретной: override — остаток наших тестов 2026-10-14 (TODO 5.21d/f): из слоя удалён NPC
`Beach_Seaman_Dead` `{C8E7624E-…}` и добавлен `Nav_Path_Low`; `{1FC6626D-…0A7B}` — заглушка
`Routines/working_point`, `{FD366F9F-…}` — заглушка LastUseable (см. project-references.md, 3.1b).
Правило: если документ плана — открываемая packed копия, её ссылка в одном из 7 runtime-полей
(`references::Index::runtime_tolerates_missing`) может указывать в никуда, когда цель отсутствовала
и до плана, и после (план её не удалял). Прочие поля и новые пропажи — отказ. Dry-save полного
снимка: revert проходит у 17 из 21, включая `Game_Start_NPC_01`; 4 RisenMods — прежний отказ.
Evidence `build/tests/pak-only-refs-development/file-removal.json`, пример `override_diff`,
тест `reverting_checks_the_revealed_copy_and_the_save_guard`.
Составное снятие тестового сектора проходит для обоих (unregister_sector → delete SEC →
delete LRENT, 3 файла). Evidence: `build/tests/file-removal-development/`,
пример `file_removal_check`, fixtures `tests/registry/files.rs`.

## Проверки и артефакты

Явная область совместимости с 2026-10-21: `EditPlan::compatibility/save_with_policy`,
OfflineAuthoring / PreserveExistingProject. Финальные effective bytes, GUID/name и registrations,
общий guard перед backup; произвольные scripts и миграция savegames остаются открытыми.
Контракт и native filename lookup при загрузке сейва — `notes/project-compatibility.md`.

Создание нового мира с собственными SysDyn/World_MCP/persistence и составной перенос
сектора: `create_world_with_persistence`, профиль и ограничения —
`notes/world-creation.md`, evidence `build/tests/persistence-create-development/`.
Это не миграция существующих savegames; runtime/script/savegame policy остаётся открытой.

Fixtures: `tests/registry.rs`, graph/name cases в `tests/property_sets.rs`.
Примеры из `rust/` не пишут в установленную игру:

```powershell
cargo run --release -p risen-formats --example registry_check -- ../..
cargo run --release -p risen-formats --example references_check -- ../.. data/common/projects
```

Evidence: `build/tests/registry-development/`: `registry-corpus.json`, `references-corpus.json`,
полный тестовый log, CLI format/string checks, native disassembly и hashes трёх DLL, `result.json`.
На mounted корпусе: 776 registry документов, 772 связи, 1552 VFS differential lookups.
Единственная отсутствующая обязательная цель — disabled `Testlevel_Plane_Sascha_01.sec`;
её saved запись не менялась. 12 name refs указывают на `PC_Hero`; общий снимок нескольких миров
и TPLE делает их Ambiguous. Это диагностика выбранного scope, не доказательство ошибки карт.

Итог: 198 workspace tests (один служебный ignored), после уточнения duplicate metadata ещё раз
прошли 7 registry fixtures. На LRENT/TPLE — 3092 mounted документа побайтно; строковый walker:
3089 reversed-table remaps / 0 ошибок, 6550962 sites без неверных индексов. Archive checks:
352 SEC, 5 WRL и 5 WRLDATASC побайтны. Debug/release собраны, Clippy workspace завершается
с прежними предупреждениями других модулей; новых в registry/name/VFS нет.

Register/unregister evidence: `build/tests/registry-transactions-development/result.json`.
211 workspace tests (один ignored), затем 22 итоговых registry fixtures; 362 архивных SEC/WRL/
WRLDATASC round trips побайтны, debug/release собраны. Clippy workspace завершён с прежними
предупреждениями вне изменённых модулей. Fixtures проверяют main/local, incoming GUID/name,
групповое отсоединение, дубли/неполное покрытие, stale snapshot/template set, merge в обоих
порядках, заполненную string table, Latin-1 и PAK override/restore без удаления слоя.
`registry_edits_check` использовал настоящий Testlevel WRL/SEC и LRENT, опустошённый через
`empty_like` только в изолированном дереве: четыре операции и четыре reverse restore прошли.
Точные исходные 776 registry и 3092 reference baseline сверены после цикла; игра не изменялась.

Составные планы/rename/transfer: `build/tests/registry-structural-development/result.json`.
224 workspace tests (один ignored), затем 33 registry + 7 WRLDATASC final tests; 362 архивных
round trips побайтны, debug/release собраны. Clippy завершён с прежними предупреждениями других
модулей; в registry/reference/world-data новых предупреждений нет.
Fixtures дополнительно покрывают конфликтующие/последовательные планы, net-graph removal,
входящие GUID/name при переносе, main/local/orphan lossless rename, PAK masking/restore,
появление destination и изменение mountlist до apply. Отдельно проверен запрет новой name
ambiguity из-за пустого DRE, а также старой ambiguous incoming name dependency.
`registry_structural_check` выбрал настоящий непустой `Testlevel_Kurt_01.lrent` (2 GUID):
reparent, layer/sector rename, sector transfer и составной перенос обратно прошли на 2689
staged документах с сохранением исходных bytes/identities. Пять reverse restores вернули
все baseline; новые пути исчезли. Исходные 776 registry и 3092 reference документа сверены
заново; game files не записывались. Stage world lists подготовлены отдельно, исходный LRENT
в staging скопирован без empty_like; этот helper применялся только к retired source при rename.
