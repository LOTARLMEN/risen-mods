# Снимок GUID-ссылок LRENT/TPLE — Rev.2045

`risen-formats::references` даёт общий offline resolver и индекс входящих ссылок.
Граф WRL/SEC/WRLDATASC и entity-name аудит добавлены отдельным шагом — `notes/project-registry.md`.
Script/runtime/savegame ссылки остаются отдельными задачами; checked перенос/удаление/rename
описаны в `notes/project-registry.md`.
Индекс не объявляет отсутствующую цель доказанно сломанной:
ссылка может вести за пределы выбранного project scope или относиться к сохранению/runtime.

## Источники и идентичность

`Builder::add_layer/add_template` строит снимок переданных документов, `finish` делает неизменяемый
`Index`. Имена документов — полные относительные виртуальные пути; слеши и ASCII-регистр
нормализуются, повтор пути/parent traversal отклоняется. Повтор GUID сохраняет все кандидаты,
а не молча заменяет предыдущего. `PropertyId.extra` хранится в диагностике, identity — 16 байт GUID.

`Index::from_vfs(vfs, layer_scope)` читает эффективные LRENT выбранной ветки
`data/common/projects` и все эффективные `data/common/templates/*.tple`. Loose/PAK precedence
и неоднозначность путей определяет существующая VFS. Каждый документ проверяется побайтным
round trip. Baseline хранится как `Arc<[u8]>`, чтобы save guards разделяли исходные байты.

Индексируются все serialized entity records, включая корни слоёв и корни/инстансы TPLE.
Запись TPLE — не обещание, что native proxy вернёт именно указатель на эту запись: native
helper parent может перенаправить запрос к single-template child, а multi-template имеет ограничения.

`Namespace::Template` требует template record. `Namespace::Entity` означает общий тип
`eCEntityProxy`: он допускает и world entity, и template entity. `Node.key.namespace` указывает
вид самой записи: Entity для LRENT, Template для TPLE. Для общего proxy совпадение GUID между
двумя видами даёт `Ambiguous`, автоматического предпочтения world entity нет.

Это уточнение подтверждено локальным native RE:

- Engine `eCEntityProxy::GetTemplateEntity`, RVA `0x6b1370`: ResolveEntity и cast к template type.
- Engine `eCTemplateEntityProxy::SetEntity(PropertyId)`, `0x6b41a0`: RegisterEntityProxy по ID.
- Engine `eCTemplateEntityProxy::GetEntity`, `0x6b46b0`: проверка типа, helper parent/child и multi.

Дизассемблирование и SHA256 DLL сохранены в `build/tests/references-development/native-*`.
Гипотеза о тысячах отсутствующих ссылок на корни TPLE корпусом не подтвердилась: причина была
в том, что общий entity proxy первоначально искал только LRENT. Итоговый resolver учитывает TPLE.

## Обход ссылок и границы покрытия

Каждая ссылка имеет `Location { document, entity, field }`, target GUID и `extra`.
Top-level typed values обходятся вместе с массивами, object-base полями, reference arrays и
тремя entity proxy в routine. Creator и multi-template `ref_template` извлекаются отдельно.
Для raw inventory/party/state-graph/mover/collision и вложенных accessor objects повторно
используется бинарный layout walker `strs::class_layout`.

Внутренние `LayoutSite` различают string/entity/template/unclassified GUID. `StrWalk` меняет
только string sites, поэтому GUID не могут попасть в строковый remap. Offset raw-ссылки
относится к началу class data владельца и присутствует в пути диагностики. Нераспознанный
payload не сканируется поиском GUID-looking последовательностей; неудачный layout даёт gap.

`bCGuid` с valid=true требует схемы поля и становится `CoverageGap` с possible_guid.
`eCEntityStringProxy` теперь сохраняется как NameReference с точным регистром и всеми кандидатами
(`resolve_name/incoming_names`); это отдельный вид зависимости. Неизвестные/непрочитанные
классы и значения не означают отсутствие ссылок. Известные floats и invalid/empty proxy
ссылками не считаются. Неизвестные данные документов при аудите не меняются.

`resolve/require` возвращают Unique, Missing или Ambiguous. `incoming` для template record
учитывает как typed template proxy, так и generic entity proxy; при коллизии GUID generic ссылка
консервативно остаётся потенциально входящей. `unresolved`, `duplicates`, `gaps` доступны клиенту.
`assess_removal` исключает исходящие ссылки удаляемых владельцев и сохраняет входящие от остальных.
`require_clear_guid_graph` отказывает при входящих GUID/name ссылках, gaps или отсутствующих/неоднозначных
целях. Это проверка GUID-графа указанного снимка, а не разрешение на runtime/world deletion.

## Property sets и сохранение

Существующий `property_sets::plan_layer` сохраняет локальную политику. Новый
`plan_layer_in_project(..., resources, &index, document)` проверяет точный baseline целевого
слоя и уникальность его GUID в проекте. Допускаются внешние **world** entity refs, разрешённые
однозначно; gameplay/physics/navigation peers и набор из пяти visual-классов не расширены.
Template proxy в этом профиле и bCGuid без схемы по-прежнему отклоняются. Resolver умеет читать
их в проектном аудите, но политика donor remap — отдельная проверка.

`Report::validated_entity_references` содержит все проверенные GUID после self-remap.
План из project resolver несёт save guard. При `save_plan` guard переходит в общий
`document::Plan`, при `merge` guards сохраняются. До создания каталогов/backup/изменения файлов:

1. Заново открывается VFS и сравнивается весь эффективный набор файлов и точные baselines.
2. Все объединённые выходные LRENT/TPLE учитываются в итоговом наборе GUID.
3. Удаление или дублирование любого требуемого GUID отклоняет сохранение.

Это также ловит новый loose override, изменение внешнего слоя и новую template/world GUID
коллизию в той же транзакции. Удаление override в guarded transaction пока отклоняется: None
может открыть PAK-копию, и его нельзя трактовать как исчезновение документа. Сохранение в другую
установку запрещено; staging output допускается с проверкой исходного project snapshot.

`apply_layer` меняет только объект в памяти; он сам не проверяет диск. `verify_layer` сравнивает
baseline конкретного слоя. `verify_vfs` требует свежий GameVfs, чтобы увидеть новые overrides.
Снимок Builder подходит для аудита/fixtures, а guarded сохранение требует mounted snapshot.
Чтение зависимостей — precondition перед записью, без блокировки сторонних редакторов/процессов.

## Проверка

Fixtures в `tests/property_sets.rs` проверяют namespaces/generic proxy, raw inventory/party,
вложенные поля/reference arrays, неизвестные GUID/payload, входящие/взаимные ссылки, дубликаты,
устаревшие снимки, guarded save/restore и отказы merged deletion/duplicate до записи файлов.

Read-only аудит из `rust/`:

```powershell
cargo run --release -p risen-formats --example references_check -- ../.. data/common/projects
```

Артефакты текущей проверки: `build/tests/references-development/`, `mounted-corpus.json`,
`cargo-tests.log`, `strings-check.log` и итоговый `result.json`.

Результат этапа GUID 2026-10-20 08:04: 188 Rust tests (один служебный ignored), 3092 mounted документа побайтно,
50818 LRENT entity records / 5436 TPLE records, 73078 ссылок. Дубликатов GUID и ambiguous targets
нет. 647 gaps: 232 bCGuid без схемы, 12 entity-name refs, 403 неизвестных/непрочитанных class data.
10058 целей отсутствуют в снимке: основные группы — navigation Routines 7119 и
LastUseableNavigationZoneProxy 2584; отдельно 91 missing creator, ранее уже известный CLI.
Эти исходные ссылки не исправлялись и не объявлены ошибкой ванильного мира. Таблица групп/примеры
сохранены в JSON; resolver не заменяет их нулями и не делает их допустимыми для новых donor refs.

Общий строковый walker: 3089 reversed-table remaps, 0 ошибок, 6550962 string sites без invalid index.
Debug/release собраны; Clippy workspace завершён с существующими предупреждениями, строгая чистота
всего дерева не заявлена. Проверки save/restore проходили только в изолированных временных деревьях.

После entity-name расширения осталось 635 gaps (232 bCGuid + 403 raw layouts); прежние 12 name gaps
стали явными ссылками с Ambiguous разрешением PC_Hero. Новый evidence — `build/tests/registry-development/`.

TPLE name rewrite и донорные name guards добавлены 2026-10-20. `verify_template` связывает
обычный TPLE donor plan с точным baseline; explicit name policy сохраняет name→Key и проверяет
уникальную прежнюю цель в финальном overlay всех объединённых LRENT/TPLE writes.
Полный mounted read guard сохраняется. Evidence: `build/tests/template-names-development/`;
все 3092 документа побайтны, прежние 635 gaps не скрыты и не ослаблены.

Следующий этап 2026-10-20 снял эти 635 gaps подтверждёнными reference-only схемами:
232 Context.ID — собственные IDs, 403 raw payloads — семь классов с native proof.
Теперь 73698 refs, включая 620 дополнительных portal proxies; неизвестные версии/классы
остаются gaps. Exact-profile legacy particle anomaly сохраняется без исправления.
Checked rename/delete могут сохранять уже missing target только при неизменности owner/field/
namespace/GUID/extra и missing разрешения до/после; новые dependencies и registrations строги.
Подробности, native RVA и границы — `notes/reference-coverage.md`.

## Навигационные ссылки в никуда (OpenSpec 3.1b, 2026-10-22)

Обзор `examples/nav_ref_survey.rs` (`build/tests/navigation-refs-development/survey.txt`): из 10058 отсутствующих
целей 9893 — в семи навигационных полях, и почти все это одна GUID-заглушка на поле, общая для тысяч NPC/шаблонов:
LastUseableNavigationZoneProxy `9f6f36fd…` ×2580, Routines sleeping/relaxing/working `aef515f1…`/`ef0ebc55…`/`6d62c61f…`
×~2360 каждая, gCNegZone_PS.ZoneEntityProxy `4acd7a2b…` ×104, gCPrefPath_PS `8332eebb…` ×65; остальное — ~50 одиночных
устаревших целей и 21 разный gCWaterZone_PS.Emitter. Разрешённые routine points указывают на FreePoint/свет/книги и т.п.,
gCNavPath_PS ZoneA/B почти все разрешаются (gCNavZone_PS).

Native Game.dll:
- `gCNavigation_PS` +0xB0 = LastUseableNavigationZoneProxy, +0xC0 IsPath. Все чтения (ActivateNextFreeGoal 0x92cf50,
  ExtendFreeGotoTrail 0x92e3d0, 0x92ee60, 0x933c20) проверяют GetEntity на null; 0x92fd50 берёт только ID для IsValid.
  Пишут его в рантайме `SetLastUseableNavPosition` 0x934f80 из UpdateZoneIDs 0x935850 (gCNavigationMap::GetZone),
  RunAdvancedNavigation, ProceedWithStandardTraveling, sStandardGotoFwd. Экспорт GetLastUseableNavZoneID нигде не импортируется.
- OnPostRead 0x92c120: GameReset + при пустом Routines добавляет routine «Start»; OnRead читает старые версии (<0x26).
- `gCWaterZone_PS::CreateEmitter` 0x945550: если Emitter не разрешается, спаунит новый из EmitterTemplate и
  перезаписывает прокси — Emitter в данных лишь кэш от редактора.
- `gCNegZone_PS`/`gCPrefPath_PS::CreatePSObject` копируют ID зоны в объект движка (+0x4C) для сравнения.
  У вызовов Set-методов для этих полей обнаружен импорт PrefPath в `Importer.dll`.
  `gCSession::Start` вызывает `CompileNavigationScene` и при новой игре, и при загрузке сохранения.
- Routine points статически не прослежены; ~2000 NPC ванильной игры несут заглушку, игра с ними работает.

Решение: `references::Index::runtime_tolerates_missing` (7 полей, только namespace Entity). Уже отсутствующая цель
в этих полях (тот же владелец по GUID, то же поле, тот же GUID/extra — `retains_missing_reference`) переносится как
есть и в transfer/новые регистрации. Ставшая отсутствующей ранее разрешённая цель, новый GUID, другие поля
(включая gCNavPath_PS) — по-прежнему отказ. Тест `transfers_carry_already_missing_runtime_navigation_targets_but_not_other_fields`.
