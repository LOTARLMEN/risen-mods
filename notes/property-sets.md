# Структурные операции с property sets — Rev.2045

`risen-formats::property_sets` — офлайн-планы add/remove/replace для одного владельца LRENT
или обычного двухобъектного TPLE. Это первая группа проверенных операций, не полный редактор
всех игровых классов. CLI и GUI подключаются отдельными этапами.

Обзор классов и зависимостей для следующего профиля (2026-10-23):
`notes/property-set-inventory.md`, воспроизводимая выборка `examples/property_set_inventory`.
70 классов / 188762 набора в mounted snapshot; чтение донора не расширяет разрешённые операции.
Первый игровой профиль (2026-10-23): Book/Letter/Recipe/CastInfo и точечные правила сохранения
соседей — `notes/gameplay-property-sets.md`. Ручная проверка ещё не пройдена.

Ограниченные профили Damage/Door (2026-10-26): `notes/gameplay-damage-door-review.md`.
Damage сохраняет тип/скрипт и соседей при замене; обычная дверь — свой Status.
Изменение наличия этих наборов и отдельная смена статуса Door разрешены только для
изолированных безымянных metadata-владельцев по точной политике. Итоговое сохранение
перепроверяет значения, зависимости, внешние заголовки и полные байты соседних наборов.

Ограниченная замена CharacterMovement (2026-10-26): `notes/gameplay-character-movement-review.md`.
Только 22 полных текущих профиля; сохраняются 55 остальных полей, предел скорости вперёд,
обёртка набора и все системы получателя. Снимок проекта защищает итоговые байты, строки,
позу/иерархию/предков и цепочки шаблонов-создателей. В корпусе прошли 255 изменённых замен;
42 кандидата отклонены из-за отсутствующих создателей. Для двух точных старых раскладок без
новых полей разрешена только подстановка native-значений отсутствующих свойств: все прежние
поля, включая скорости, сохраняются побайтно, результат обязан входить в те же 22 профиля.
Третья старая раскладка с AniVelocityInertia обновляется так же; это поле движок не регистрирует
и при чтении пропускает (шаг 3e), поэтому обновление убирает только его, без переноса значения.
Добавление/удаление,
произвольное масштабирование и поведение в игре остаются непроверенными.

Ограниченная замена CombatSystem (2026-10-27): `notes/gameplay-combat-system-review.md`.
Только CombatSpecies и два FightAI с проверкой имён по библиотеке, только у NPC без Item.
Прочие поля/обёртки и соседние системы сохраняются; добавление/удаление запрещены.

Ограниченная замена Skills (2026-10-28): `notes/gameplay-skills-review.md`.
Меняются только изменённые из 34 значений по таблице правил (нативные мин/макс, HP/MP, XP),
только у NPC без Item; добавление/удаление и смешанные правки запрещены.
Перед итоговым сохранением повторно проверяются библиотека, байты наборов, строки и
оболочка владельца/предков с иерархией. Это офлайн-профиль, ручной тест не заявлен.

Ограниченная замена Party (2026-10-28): `notes/gameplay-party-review.md`.
Меняются только PartyMemberType (0..6), Waiting/AutoRejoin (0/1) и PartyArea (пусто или точное
имя зоны eCArea_StringProperty_PS проекта, с учётом регистра) у NPC, включая PC_Hero; имя группы,
IsLeader и прокси владельца — байт в байт. Legacy v1/v2, добавление/удаление и смешанные правки
запрещены. При итоговом сохранении зона повторно проверяется по проекту всей транзакции.
Офлайн-профиль, ручной тест не заявлен.

Ограниченная замена ScriptRoutine (2026-10-28): `notes/gameplay-routine-review.md`.
Меняется только непустое имя Routine в текущих раскладках у NPC без Item, включая PC_Hero;
новое имя — точно ContinueRoutine или одно из 30 зарегистрированных Rtn_*. Старое Rtn_Titan
можно заменить. Runtime-состояние AI, обёртки и соседние наборы побайтно сохраняются;
legacy, добавление/удаление и смешанные правки запрещены. Финальное сохранение повторяет
проверки проекта и оболочки владельца/предков. Офлайн-профиль, ручной тест не заявлен.

Ограниченная замена Effect (2026-10-28): `notes/gameplay-effect-review.md`.
Только текущая раскладка, три имени Effect/EffectMedium/EffectHigh, Offset и Enabled; непустое
новое имя проверяется по библиотеке, пустое сохраняет штатный fallback/отключение. Item/Projectile,
Parent/Script и режимы завершения Disable/Kill запрещены; Static, режимы/диапазоны, метаданные,
обёртки и соседние наборы неизменны. Перед сохранением заново читается библиотека и проверяются
байты плана, строки и оболочка владельца/предков. Офлайн-профиль, в игре не проверялся.

## Native ID и сериализованная версия

`EntityPropertySet.unknown` и `TemplateSet.id` — исторические имена полей **повторённой версии
класса**, не `eEPropertySetType`. У всех 188554 наборов в 410 LRENT и 2679 TPLE значение совпало
с `ObjectBody.class_version`; например, у mesh оно 3, тогда как native type ID равен 2.
Поля API пока не переименованы, чтобы сохранить совместимость. Внешняя ссылка на имя класса
TPLE, включая отдельный индекс дубликата строки, и `magic` сохраняются.

`data/property-set-types-rev2045.json` содержит 86 экспортированных constant getters и два
подтверждённых наследуемых getter: `eCCollisionShape_PS` и `eCRigidBody_PS`. Конкретные vtable
Engine RVA `0x9c2fc8` и `0x9c3f40`, slot 29 (`0xe8`), указывают на getters соответствующих Base_PS.
Это конкретные проверенные aliases, не общее правило сокращения имён. Для `gCFocus_PS`
подтверждённого getter нет; класс не допускается политикой структурных изменений.

Engine `AddPropertySet` (`0x6a4ee0`) вызывает virtual getter `+0xe8`, проверяет занятость PSMap
по полученному ID, добавляет набор и сортирует runtime-массив; `RemovePropertySet` (`0x6a26d0`)
также получает ID через getter. Редактор проверяет повтор класса и native ID; порядок в файле
не сортируется заново: replace сохраняет позицию, add дописывает набор в конец.

Каталог хранит SHA256 обеих DLL, RVA и точные байты возврата, а у aliases — vtable/slot.
Воспроизводимая read-only проверка:

```powershell
python -I tools/generate-property-set-types.py --game .. --exports notes/exports --out rust/risen-formats/data/property-set-types-rev2045.json --check
python -I tools/test-property-set-generator.py
```

## API и границы поддержки

`Donor::from_layer/from_template` снимает проверенный набор вместе с исходной строковой
таблицей и GUID владельца. Создание произвольного raw-набора не предусмотрено. Изменённый
донор можно подготовить через существующий typed API и снова прочитать через `Donor`.

`plan_layer(layer, index, edits, resources)` и `plan_template(template, edits, resources)`
возвращают `Plan`, не меняя исходный документ. `Edit::{Add,Remove,Replace}` нельзя повторять
для одного класса в одной пачке; ошибочный поздний шаг отменяет всю подготовку. Проверяются
наличие/отсутствие набора, версии, class refs, дубликаты классов/ID/свойств, строки, class data
и поддержка typed значений. Строковая таблица append-only; remap касается только донора.

| Изменяемый класс | Зависимости операции |
|---|---|
| `eCMesh_PS` | MeshFileName, разрешение ресурса, точные ресурсные bounds |
| `eCIlluminated_PS` | Полный сохранённый class data; геометрия не пересчитывается |
| `eCBillboard_PS` | ImageOrMaterial, finite nonnegative Size, Offset |
| `eCDecal_PS` | ImageOrMaterial, finite nonnegative Size, Offset |
| `eCStrip_PS` | Material, OffsetLeft/OffsetRight; начальные bounds без runtime trail |

Соседние наборы владельца ограничены этими пятью классами и сохраняемыми
`eCCollisionShape_PS`, `gCCollisionCircle_PS`, `eCAudioEmitter_PS`, `gCEffect_PS`.
Наличие любого другого класса блокирует реальное изменение: NPC, инвентарь, rigid bodies,
mover, navigation, вода, particle и прочие зависимости пока не разобраны. No-op сохраняет
файл побайтно и не требует разрешать политики неизменённых соседей; структура донора проверяется.
Неизменённые ресурсные поля Replace не требуют повторного разрешения и отдельно перечислены
в `Report::retained_resources`. Это позволяет сохранить ванильные ссылки на отсутствующие ресурсы;
Add и новые имена ресурсов всегда проверяются. Неизменённый mesh при реальном пересчёте bounds
по-прежнему требует доступного ресурса с точными bounds.

При изменении геометрии:

- Collision circle требует обновления project navigation и пока даёт отказ.
- У сохраняемых shapes обязательны явные `AdaptToAABB=false`, `ShapeAABBAdaptMode=0`,
  корректный OuterAABB и явный OverrideEntityAABB; другие варианты дают отказ.
- Каждому геометрическому вкладу нужны все обязательные поля. Другой mesh не маскирует
  отсутствующий Size/Offset; missing resource, dynamic/legacy approximation и default cube запрещены.
- Пересчитываются local/world box и sphere владельца, aggregate bounds с детьми, предки,
  корень и context. Позиции, матрицы, GUID, save flags, дочерние и посторонние записи сохраняются.
  Авторские extents вне обычного union сохраняются консервативно; переполнение sphere даёт отказ.
  `Report::conservative_aggregate_bounds=true` явно сообщает о таком владельце или предке:
  его geo_box может не сузиться после уменьшения/удаления mesh, поскольку содержит старый extent.
  Local/world box пересчитываются точно, обычные aggregate bounds сужаются. Разложение авторского
  объёма на вклад удалённого набора и независимый extent не доказано; эта возможность остаётся открытой.
- Геометрический `unknown_b3` принимает только 0/1 и использует существующее правило spawn:
  единый `spawn::geometry_flag` для mesh/animation/collision/speedtree/NPC/item → 1, иначе 0.
  Это текущая офлайн-политика, не новое доказательство runtime-смысла флага; разрешённые peers не расширены.

Структурные изменения не переписывают неизвестные байты как GUID. Только `eCEntityProxy`
и проверенные entity-поля routine, в том числе во вложенных значениях, получают замену self-reference
донора на GUID нового владельца;
дополнительные байты PropertyId сохраняются. Остальные валидные entity refs должны указывать
на GUID в целевом документе. Внешние ссылки без общего project resolver дают явный отказ.
Для LRENT есть `plan_layer_in_project(..., resources, &references::Index, document)`:
он разрешает внешние world refs по mounted snapshot, проверяет baseline слоя и переносит
проверки зависимостей в `document::Plan::apply`, в том числе после merge.
Политика peers и запрет GUID без схемы не расширены; подробности в `notes/project-references.md`.
Для явного сохранения donor name dependencies добавлены
`plan_layer_with_name_dependencies(..., resources, &index, document)` и
`plan_template_with_name_dependencies(...)`. Они сохраняют точный текст имени и его target
GUID/namespace, в том числе во вложенных object/arrays и известных raw layouts.
Missing/ambiguous names и duplicate target GUID дают отказ. `Report::validated_name_references`
содержит проверенные пары; document save guard повторно проверяет их на **итоговой** объединённой
транзакции. Переименование/удаление/подмена/дублирование цели блокирует запись до backup.
Donor-self имя тоже сохраняет прежнюю цель, а не меняется на нового владельца; это отличается
от существующего typed GUID self-remap. Обычные API по-прежнему отклоняют непустые name refs.
Raw GUID dependencies во вложенных objects отклоняются: immutable class data нельзя безопасно
перепривязать через typed writer. Явная name policy не разрешает такой обход GUID-проверок.
Валидные `bCGuid` отклоняются с `reference schema not reviewed`: один typed codec не доказывает,
что это entity reference. В смонтированных данных таких значений нет (0 coverage gaps, 2026-10-22).
`eCTemplateEntityProxy` (2026-10-22, OpenSpec 3.1a) имеет схему: native `GetEntity` ищет только
template records, поэтому с project resolver цель обязана быть уникальным шаблоном проекта, попадает в
`Report.validated_template_references` и перепроверяется save guard. Self-remap нет; ссылка донора на себя
и отсутствие resolver (`plan_layer`/`plan_template` без project) дают отказ. Вложенные поля/массивы
сохраняют тип при проверке. Пока эти поля есть только в gameplay-классах без edit profile.
Входящие ссылки из других документов и скриптов, material switch/submesh semantics,
обновление физики/navigation и зависимости gameplay-наборов этим API ещё не проверяются.
Это остаётся открытой работой перед полным редакторским доступом.

## Ресурсы и сохранение

`Resources` — обязательный resolver ресурсов и bounds; реализация `GameVfs` читает mounted VFS,
не перебирает произвольные PAK по timestamp. Материалы `.xshmat/._xmat` и изображения
`.dds/._ximg` разрешаются по явно указанному виду. Имя без расширения, подходящее обоим
видам, неоднозначно и отклоняется. Пока проверяются наличие материалов/изображений и
заголовочные bounds mesh; содержимое шейдеров/изображений и их полные графы зависимостей не редактируются.

`Plan::report` содержит классы и native IDs, точные wrapper bytes до/после, добавленные строки,
разрешённые ресурсы, число перепривязанных ссылок и новые bounds. `before_bytes/after_bytes`
позволяют показать весь результат. `apply_layer/apply_template` проверяет вид и полный baseline
документа, затем заменяет его результатом с parse/readback. Устаревший план отклоняется.

`save_plan(&document::Target, out)` связывает результат с исходным **открытым** документом,
включая источник только из PAK, у которого loose baseline отсутствует. Дальше используется
обычный `document::Plan`: staged output, сохранение/backup, stale-file guard и
`project::restore_documents` / CLI `document-restore`. При отказе подготовки файлы не создаются.
Применение в игре и изменение оригинальных архивов в этих проверках не выполнялись.

## Проверки

Fixtures `tests/property_sets.rs` покрывают переносы между таблицами, raw lighting bytes,
typed self/external refs, дубликаты/версии, late failure, переполнение таблиц и sphere,
вложенные bounds/авторские extents, ресурсные ошибки, protected peers, template outer refs,
stale/wrong-kind планы и save/restore в изолированном дереве, включая packed input.

`examples/property_sets_check` читает корпус и проверяет побайтную неизменность всех файлов.
С `--probe GAME` дополнительно делает sampled операции в памяти для сочетаний классов:
no-op, remove/add, реальные замены и переносы между документами. Отказы и примеры причин
входят в JSON; файл с новой структурой не обязан совпадать с оригиналом по порядку sets
или заново рассчитанным cached bounds. Исходные документы во всех случаях неизменны.

Артефакты: `build/tests/property-sets-development/`; `corpus.json` сохранён как исходная
выборка 2026-10-19, `corpus-review.json` — повтор после ревью 2026-10-20. Итог в `result.json`,
native proof в `native-{add,remove}.txt`. Новые `cross_document_cycles` выполняют add/remove на
настоящем владельце с другим источником bounds, проверяют неизменность peer sets/позы/посторонних
сущностей и parse/readback. Удаление единственного источника bounds по-прежнему отклоняется:
это явная граница текущего профиля, default cube не подставляется.

Отдельная проверка ванильного `Obj_EVT_Special_Titan_FarAway_01.tple` требует побайтный no-op.
Реальный Replace с изменённым Offset ожидаемо отклоняется из-за неизученного `eCMover_PS`,
соседствующего с billboard. На fixtures без mover изменение Offset с сохранённой отсутствующей
ссылкой проходит для LRENT/TPLE, новое имя даёт отказ. `_xmat → _ximg` fallback не утверждается:
resolver сохраняет строгие правила для новых ссылок, а старое имя сохраняется буквально.

Итог 2026-10-20: 179 workspace tests (один служебный ignored), 19 целевых тестов, 3 PS + 6 enum
generator tests; native catalogue совпал с DLL. Все 3089 LRENT/TPLE побайтны, 513 no-op успешны,
54 cross-document цикла (mesh 4, decal 14, strip 12, billboard 14, illuminated 10).
Debug/release собраны. `cargo clippy --workspace` завершается с существующими предупреждениями;
`--all-targets` блокируется прежним denied `approx_constant` в `tests/curved_ground.rs:44`,
а `-D warnings` превращает 23 library lint diagnostics в ошибки. Эти проверки не записаны как чистые;
логи сохранены рядом с `result.json`, изменения чужих geometry-тестов в этот этап не включены.

Name-policy этап 2026-10-20: 285 workspace tests, 37 property-set fixtures; типизированные,
array/object/nested raw именные ссылки, default refusal, exact target guards после merge в обоих
порядках, template namespace, stale baseline и запрет raw GUID bypass проверены.
Повторный corpus probe: 3089 архивных round trips, прежние 513 no-op / 54 cross-document цикла.
На mounted корпусе 3092 round trips, 3 isolated real-donor save/restore; игра не менялась.
Evidence: `build/tests/template-names-development/result.json`.
