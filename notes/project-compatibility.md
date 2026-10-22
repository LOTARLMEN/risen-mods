# Политика offline-правок и существующих сохранений — 2026-10-21

`registry::EditPlan::compatibility(&refs)` даёт сериализуемый отчёт об итоговой транзакции.
`save_with_policy(&vfs, &refs, policy)` возвращает `ReviewedSave { policy, report, plan }`;
после просмотра отчёта `plan.apply()` выполняет обычную Documents-транзакцию с backup.
Проверки GUID/name/registrations/persistence/VFS действуют для обеих политик.

## Политики

- `OfflineAuthoring`: проверенная запись данных проекта. Произвольные executable scripts,
  runtime aliases и состояние существующих savegames не сертифицируются и не мигрируются.
- `PreserveExistingProject`: каждый существующий registry-документ и затронутый TPLE
  обязан остаться побайтно прежним **в смонтированной VFS**. Допустимы новые документы,
  если общие guards не находят захвата регистраций, новых неразрешённых зависимостей и
  неоднозначности имён. Это сохранение исходных данных проекта, а не обещание поведения
  любых скриптов или миграции сейвов. TAB/ресурсы вне этой области; их операции имеют
  собственную проверку и не получают сертификат совместимости от этой политики.

Старый `save` сохраняет прежний offline-контракт, явно описанный в rustdoc. Будущий CLI/GUI
должен показывать отчёт и выбирать политику через `save_with_policy`. Прямой низкоуровневый
`document::Plan::write` не заменяет project-aware assessment.

Строгий режим намеренно отвергает также изменение флагов, transforms, свойств, строковой
таблицы или комментариев существующего документа. Семантическая совместимость каждого
вида правок с сейвом пока не доказана. Новый мир с собственными регистрациями может пройти;
регистрация/перенос сектора в прежний мир меняет его список и требует offline-контекста.
Отдельного разрешающего режима «только новая игра» нет: новая игра сама по себе не чинит
строковые зависимости в compiled scripts.

## Содержание отчёта и итоговый guard

- `documents`: путь, существование до/после, изменение effective bytes и снятие override.
  `revert_override` сравнивается с открываемой PAK-копией: снятие побайтно тождественного
  override допустимо, открытие отличающегося payload отвергается строгой политикой.
- `identities`: GUID/namespace и полные списки (документ, имя) до/после. Array indices не
  входят в identity: перенос поддерева сохраняет GUID, сдвиг индексов после удаления не
  изображает переименование survivors. Дублированные GUID не выбираются по первой копии.
- `removed_registrations` / `added_registrations`: конкретные изменения saved связей,
  включая resolution и listed value. Отчёт не подменяет selection/processing этими значениями.
- `script_names` (2026-10-21): имена-литералы скриптов/библиотек, у которых меняется число
  носителей **в пределах мира** (`scope` = `.wrl`; шаблоны — `<templates>`): исчезло (`after=0`),
  стало неоднозначным (`after>1`) или захвачено новым носителем (`before=0`). Переходы между
  уже неоднозначными состояниями (>1 → >1) не сообщаются. `script_literal_sources` — просканированные файлы.
- `script_dependencies_checked=false`, `savegame_migration_performed=false` явно сохраняют
  границу покрытия: имена, собранные скриптом во время работы («%s_%d», конкатенация), не видны.

## Индекс литеральных имён (`script_refs::ScriptNames`)

Rev.2045 скрипты и compiled infos/quests ссылаются на сущности **по имени**: ни один GUID
проекта в этих файлах не встречается (проверено поиском всех 50818 GUID). Источники:
`bin/scripts/*.dll` — NUL-terminated ASCII строки неисполняемых PE-секций;
`data/compiled/library/compiled_*.bin` — их GENOMFLE string table. Сравнение без учёта
регистра (консервативно). Нечитаемый источник — ошибка до backup (fail closed).
Счёт носителей ведётся по мирам: слой относится к каждому `.wrl`, из которого он достижим
по регистрациям (неоднозначные включаются); незарегистрированные слои не загружаются и не
считаются. Пример: `Brogar` есть в World и дважды в Testlevel_Plane — удаление из World
даёт `World.wrl 1→0`, а глобальный счёт показал бы безобидное 3→2.
`save_with_policy` индексирует смонтированные источники сам; `compatibility(&refs)` их не
читает, `compatibility_with_scripts(&refs, &scripts)` — явный вариант.
PreserveExistingProject отвергает любое `script_names`; OfflineAuthoring только сообщает.
Не покрыто: raw `data/raw/infos|quests` (в mountlist есть, в Rev.2045 не смонтированы),
`.xnav` и навигационные отчёты `_World_Critical*.txt` (диагностика сборки, не runtime).

Сравнение выполняется с исходными baselines всего EditPlan после `merge`/`then`, включая
bound templates. Правка новых файлов на промежуточном preview не делает их «существующими»
относительно первоначального проекта; отменённые правки с точными исходными bytes исчезают
из отчёта. Ref snapshot должен содержать те же входные слои/шаблоны.

`save_with_policy` повторно строит отчёт и выполняет общий save assessment. Полученный
document plan сохраняет registry/reference guards: после дополнительного document merge
другие project/TPLE записи отказывают в любом порядке объединения **до backup/write**.
Их нужно объединить раньше, на уровне EditPlan, и заново выбрать политику.

## Native evidence Rev.2045

`gCDynamicLayer::ReadSaveGame`, Game 0x8cfb10, берёт `GetFileName` (IAT call 0x8cfb5d),
ищет его hash (0x8cfb6c) и точную строку `bCString::operator==` (0x8cfb97) в map сохранения.
Без записи функция пропускает чтение context и возвращает true. Поэтому один и тот же
GUID в переименованном LRENT не доказывает загрузку прежнего saved блока.

`gCSector::ReadSaveGame` 0x990c10 обходит слои. `gCWorld::ReadSaveGame` 0x995b80 после
чтения вызывает `gCSectorPersistence_PS::UpdateSectors` (call 0x995feb → 0x99aa20);
`GetSaveGameRelevance` 0x99a8c0 возвращает 2. Известный SectorPersistence rename guard
исправляет mounted список, но не переименовывает записи внутри пользовательского сейва.

`tools/check-savegame-compatibility.py --game .. --out <json>` сверяет полный Game.dll
SHA256 с reviewed каталогом, native exports/IAT/direct call sites и relevance=2.
Расширение 2026-10-21 проверяет startup offset и условное применение persistence только
в режиме чтения сохранения: `notes/sector-activation.md`,
`build/tests/sector-activation-development/native.json`. Прежнее evidence — `compatibility-development/`.
Это статическая проверка бинарника; runtime загрузка/миграция savegames здесь не тестировалась.

Read-only `.save` profile добавлен 2026-10-21: `savegame::SaveGame` читает RISNSG01/zlib,
metadata, removed IDs и exact-filename индекс layer blocks. `EditPlan::savegame_impact`
теперь показывает before/after привязки конкретного сейва, изменения layer inputs и
registration context (`notes/savegame-impacts.md`). Checked entity headers/IDs и явный
`savegame_impact_with_identities` добавляют self/parent/creator/removed GUID candidates
before/after для мира, отдельные templates и общий saved-ID индекс с record/removed matches.
Отдельный opt-in `EntityRecord::decode_payload` читает set envelope, inline objects и
SectorPersistence (`notes/savegame-payloads.md`); с EditPlan это ещё не связано.
Остальные saved class data/values, runtime target resolution/load order и modules,
семантические исключения strict policy и миграция остаются открытыми. `notes/savegames.md`.

## Проверки

Fixtures: `tests/registry/compatibility.rs`; read-only example `compatibility_check GAME`.
Пример проверяет mounted round trips, отчёты настоящего layer/entity rename и один
full-snapshot strict save plan создания мира, без apply в установленную игру.
Результат текущего этапа: `build/tests/compatibility-development/result.json`.

Индекс имён (2026-10-21, `build/tests/script-names-development/result.json`): 17 источников
(2 script DLL, 15 compiled libraries); 873 различных имени сущностей проекта встречаются как
литералы: Script_Game.dll 555, infos 312, quests 336, achievements/music/windows по одному.
Удаление World-Brogar даёт `World.wrl 1→0` с тремя источниками; rename не упомянутой
сущности — без влияния; strict create-world dry-save прошёл без script_names. 328 tests.

Итог предыдущего этапа: 325 workspace tests (один служебный ignored), 117 registry fixtures, из них восемь
compatibility сценариев. Побайтно совпали 3456 файлов: 412 LRENT, 2680 TPLE, 354 SEC,
пять WRL и пять WRLDATASC. Настоящие layer/entity rename отвергнуты строгой политикой;
новый мир прошёл один full-snapshot strict dry-save (4 новых документа). Исходные 776
registry и 3092 reference baselines остались точными. Native checker прошёл; release CLI
09:26:19, Clippy — 23 прежних library warnings. Установка в игру не выполнялась.
