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

## Что обещает ядро — решение 2026-10-22 (OpenSpec 2.3)

Решение пользователя: **миграции сейвов нет**. Ядро только сообщает, что правка делает с
существующими сохранениями, и не переписывает их; решение о применении принимает пользователь.

| Область | `OfflineAuthoring` | `PreserveExistingProject` |
|---|---|---|
| Данные проекта (wrl/wrldatasc/sec/lrent, затронутые tple) | валидный граф: GUID/имена/регистрации/persistence/VFS guards | то же + каждый существующий документ побайтно прежний; новые — можно |
| Имена для скриптов (`script_names`) | сообщаются | изменение числа носителей → отказ |
| Имена, собранные скриптом во время работы вне `RULES` | не покрыты (`script_dependencies_checked=false`) | не покрыты |
| Существующие сейвы | отчёт (`savegame_impact*`): stale/orphaned/uncertain; сейв не меняется | существующие данные не меняются → их сейвы не задеваются этой правкой |
| Миграция сейвов | нет | нет |
| Поведение в рантайме (AI, квесты, физика) | не сертифицируется | не сертифицируется |

Подтверждено в игре (не только моделью):
- модель загрузки сейва (1.4): 4370 + 5068 records совпали с трассой игры;
- новый мир (2.1, 2.4): пустой стартует; с перенесённым героем/камерой/навигацией/землёй играбелен,
  сохранение через меню и загрузка этого сейва работают (SysDyn-файлы в штатном регистре — 2.4.2a);
- имена, которые ищет игра (2.2.3): обе трассы полностью объяснены индексом и `RULES`.

Практическое правило для CLI/GUI: новый мир или новые файлы — `PreserveExistingProject` проходит,
старые сейвы не задеты. Любая правка существующего мира — `OfflineAuthoring`, перед применением
показать отчёт по совместимости и, если указан сейв, `savegame_impact` по нему; старые сейвы этого мира
могут сломаться, и это нужно сказать прямо.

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
Raw `data/raw/infos|quests` в runtime не читаются (2026-10-22, Game.dll Rev.2045), индексировать нечего:
- `gCInfoSystem::Load` 0x8aede0 (вызов из 0x98e4c2) → `LoadInfos(false)` 0x8aea50: флаг `dl` выбирает
  `eCDocArchive::ImportRaw` (`#G3:/data/raw/infos/*.xinf`) или `Load` (`compiled/library/compiled_infos.bin`);
  в игре всегда `false`. `LoadInfos(true)` зовёт только экспорт `ReloadRawInfos` 0x8aeda0.
- `gCQuestManager::ReadQuests` 0x961650 (вызовы 0x87b186, 0x961c59) безусловно `eCDocArchive::Load` для
  `compiled_quests.bin`; ветки raw нет. `LoadRawQuest` 0x95fe00, `gCQuest::LoadRaw` 0x95cf10 и
  `ImportOldQuestsFromInis` 0x95fd00 (`-importquests`) — тоже только экспорты.
- У `ReloadRawInfos`/`LoadRawQuest`/`gCQuest::LoadRaw`/`ImportOldQuestsFromInis` нет вызовов, rip-relative
  ссылок и указателей в Game.dll; имена не импортирует ни одна DLL в `bin/`, `bin/scripts/`, `bin/mods/`
  (т. е. путь только для редакторских инструментов). Смонтированная VFS к тому же не содержит
  ни одного файла под `data/raw/` (каталога и raw-PAK нет).
Не покрыто: `.xnav` и навигационные отчёты `_World_Critical*.txt` (диагностика сборки, не runtime).

Имена, собранные в runtime (2026-10-22, статический разбор Script_Game.dll Rev.2045; evidence
`build/tests/script-name-sites-development/`: `sites.py` по dumpbin-дизассемблеру и импортам, `sites.json`,
SHA256 бинарников). Вызовы поиска по имени и откуда берётся аргумент:
- Литерал (уже в индексе): `Entity::GetEntity(bCString)` 608 мест, `Teleport(bCString)` 45,
  `World::SetSectorStatus` 20, `GetEntitiesByName` 2 (`SP_EnterHarbour`, `SP_EnterBeach`),
  `PSMap::*Entity` (`PC_Hero`, маркер карты). Не сущности: `SetCurrentCameraByName` 178 (`cam_*`, камеры
  библиотеки), `IsInAreaWithProperty` 14 (`Antimagic`/`Permitted`/`Rtn_DestroySummoned` и `PSParty::PartyArea`
  — свойства зон, не имена сущностей).
- Собранные строки: единственное семейство — `bCString::Format("Obj_FinalBattle_Ring_%02i%02i")`
  (`TitanShowPlates` 0x19e060, 4 места) и `"Obj_FinalBattle_Ring_0{1,2,3}%02i"` (`ZS_Titan_FinishingAttack_01`
  0x1a9190, 3 места) → `GetEntity`. В данных 36 таких пластин `Obj_FinalBattle_Ring_0101..0312`
  (+ литерал `..._In`). Шаблон: `Obj_FinalBattle_Ring_` + 4 цифры.
- Имена из данных (не литералы скриптов): `PSCastInfo::CastInfo` шаблона предмета → `GetEntity`
  (`InventoryUse_Player_Teleport` 0x127800): у рун `It_Ru_Teleport*` это имя цели `Hlp_Story_Teleporter_*`.
  Это обычное `bCString`-свойство `.tple`; индекс ссылок видит только `eCEntityStringProxy`, `script_names`
  шаблоны не читает → пробел. `InfComSetSectorStatus::GetSectorName` → `SetSectorStatus` (имя из
  compiled_infos, уже в индексе).
- Группа по равенству имён: `SelectRoutineDestination` 0x196c40 зовёт `GetRoamingPointsByName(anchor.GetName())`;
  Script.dll 0x20d870 перебирает `gCNavigationAdmin::GetAnchorPSList` и берёт якоря с тем же именем
  (`bCString::operator==`). Переименование одного якоря выводит его из группы roaming-точек.
- Пользовательский ввод (вне политики): консоль `CON_give/teach/defeat/kill/spawn/goto/PS_modify/edit/
  ShowSkeleton/sector/MapEdit/EndBoss` (0x149210..0x14f250).
Регистр: GetEntity/GetEntitiesByName сопоставление регистра не проверялось, индекс остаётся без учёта регистра.

Правила `script_names` (2026-10-22, `script_refs::RULES`, OpenSpec 2.2.4). Каждое правило активно, только пока
его маркер (`evidence` + NUL) есть в неисполняемой секции `Script_Game.dll` (литерал или имя импорта); на другой
версии игры правило молча не включается, `active_rules()` и `compatibility_check` это показывают.
- `Pattern Obj_FinalBattle_Ring_` + ровно 4 цифры — маркер формат-строки `Obj_FinalBattle_Ring_%02i%02i`.
- `TemplateProperty gCCastInfo_PS.CastInfo` — маркер импорта `PSCastInfo::PropertyCastInfo`; `mounted` читает все
  `.tple` и заводит источник (kind `Template`) только для шаблона с непустым значением (14 рун `It_Ru_Teleport*`).
  Значение берётся из смонтированных шаблонов, а не из финального состояния EditPlan: правка самого CastInfo
  видна только как изменение документа.
- `SameNameGroup gCAnchor_PS` — маркер импорта `GetRoamingPointsByName`. У носителей в `references::Node.classes`
  есть классы property sets; если среди носителей имени (до или после) есть `gCAnchor_PS`, отчёт показывает любое
  изменение числа носителей (6→5 тоже), а не только исчезновение/неоднозначность. Литерал имени не нужен.
- Нативные модули `bin/Engine.dll`, `Game.dll`, `Script.dll` (kind `NativeModule`, читаются с диска рядом с
  mountlist; отсутствующий пропускается, нечитаемый — ошибка). Литералы короче 6 символов не индексируются:
  в Game/Script.dll это байты таблиц (`Po`, `DRE` давали ложное `DRE (0→1)` при strict create-world).
  Короткое имя, которое нативный код ищет по-настоящему, этим порогом было бы пропущено (такое не найдено).
`ScriptNameImpact.rules` перечисляет применённые правила, `sources` — модули/шаблоны. Не покрыто: прочие собранные
в runtime имена вне этих правил (`script_dependencies_checked` остаётся false).
Проверка 2026-10-22 (`build/tests/script-patterns-development/`): 34 источника (2 script DLL, 3 native, 15 libraries,
14 шаблонов), 877 имён сущностей (36 по паттерну, 14 по CastInfo, только native — `PC_Camera`, `World_MCP`,
`Monastery_Entrance`, `MiniLocation_Temple_Dungeon_08_02_L01`). Удаление в World: `Anchor_Roam_Selim 6→5`
(SameNameGroup, раньше пропускалось), `Obj_FinalBattle_Ring_0101 1→0` (Literal+Pattern),
`Hlp_Story_Teleporter_TempleDon 1→0` (Literal+TemplateProperty, источник It_Ru_TeleportDon.tple). Strict create-world
dry-save без script_names. `name_trace_check` по обеим трассам 2.2.3: 64 имени = 54 literal + 2 native_literal +
8 same_name_group, необъяснённых 0.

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
