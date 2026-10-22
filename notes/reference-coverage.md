# Reference coverage Rev.2045 — снятие общей блокировки 2026-10-20

Mounted scope: все `data/common/projects/*.lrent` и `data/common/templates/*.tple`.
До этого этапа 635 retained gaps блокировали любой checked rename/delete. Теперь этот
снимок имеет 0 gaps и 73698 GUID refs: добавлены 620 настоящих portal-cell ссылок.
Проверенные missing targets остаются диагностикой, а не объявляются найденными.

| Прежняя группа | Количество | Подтверждённая схема |
|---|---:|---|
| `eCEntityDynamicContext.ID : bCGuid` | 232 | Собственный ID контекста, не target entity. Все stock значения — нулевые, valid=true |
| `eCPortalRoom_PS` | 341 | Boundary/BSP/legacy geometry и portal-cell список с `eCEntityProxy` |
| `eCOccluder_PS` | 39 | Геометрические массивы и тот же portal-cell список |
| `eCVegetation_PS` | 15 | Таблица имён/mesh accessors/grid nodes; рекурсивный обход свойств mesh accessor |
| `gCSectorPersistence_PS` | 5 | Имена SEC + enabled, не entity-name proxies |
| `eCSpeedTreeBBMesh_PS` | 1 | Два числовых массива и entity-property-set version header |
| `eCLightStreaks_PS` | 1 | Пары векторов, массивы векторов и box |
| legacy `eCParticle_PS` | 1 | Scale curves и точно распознанный native-discarded хвост, описанный ниже |

`strs::class_reference_layout` добавлен отдельно от `class_layout`/`StrWalk`.
Понимание ссылок само по себе не разрешает копирование baked portal/occluder/vegetation geometry.
С 2026-10-22 (OpenSpec 3.3) **перенос** с сохранением GUID и мировой позы (`transfer_subtree`,
`Index::transfer_entity`) проходит через `StrWalk::for_transfer`: portal room, occluder и vegetation
обходятся по этим layouts. Native: room/occluder регистрируются в глобальном `eCPortalAdmin` в ctor/dtor
PS (`0x67a5b0`/`0x678440`, AddPortalRoom `0x671d20`, AddOccluder `0x671b60`), не по слою, и на
OnUpdatedWorldMatrix (`0x679930`/`0x677e20`) пересобирают геометрию из mesh; portal cell хранит только
eCEntityProxy GUID. Vegetation Create `0x707480` строит только собственную grid. Копии с новыми GUID
(`import`/`check_movable`, spawn) по-прежнему отказывают: дубль комнаты/occluder был бы второй portal cell.
SectorPersistence (своя политика), SpeedTree BB (единственный носитель — системный World_MCP мира World)
и обрезанная particle остаются в отказе. Схема потребляет payload целиком, проверяет
версии/flags/counts/tails и ограничивает вложенность BSP/accessors. Неизвестные версии,
новые классы, GUID без поля-схемы и malformed validity по-прежнему дают gaps.
`lrent/names.rs` использует reference layouts для известных raw name sites.

## Native proof

`tools/check-reference-layouts.py --game .. --out build/tests/reference-coverage-development/native-proof.json`
проверяет 19 export/RVA, два полных SHA256 DLL против ранее проверенного native каталога,
строку `ID` и вызов базового конструктора dynamic context. Дизассемблирования сохранены
как `native-*.txt`; исходники старого редактора использовались как ориентир, не как доказательство.

- `eCContextBase::GetID/SetID`, Engine `0x7f9c0/0x7f9d0`: собственный `bCGuid` по `this+0x10`;
  reflection `0x69afb0` регистрирует `ID`, constructor `0x69cba0` вызывает eCContextBase.
  Исключение в scanner ограничено точным class + field + type + DynamicContext body;
  остальные `bCGuid`, включая поле ID другого класса, не меняют прежний отказ.
- Room `0x6796b0`, BSP `0x674530`, cell `0x679170`, portal `0x671600`.
  BSP polygons — plane + 9 points + signed count, 128 bytes, без GUID.
  Room v3 содержит discarded legacy block до cell. У portal v1 нет сохранённого box,
  v2 не сохраняет area, v3 сохраняет оба; старая схема C# эти версии смешивала.
- Occluder `0x674db0`: arrays 32/12/44/20 bytes в v3, затем cell.
- Vegetation `0x705e50`, mesh `0x70db00`, grid `0x702a60`, node `0x704b30`:
  поля имени/свойств accessor обходятся; 44-byte instance records — числовые данные.
- SpeedTree BB `0x6ea1a0`, LightStreaks `0x5c1ce0`, SectorPersistence Game `0x99a7d0`.
- Particle `0x5d9e10`, scale readers `0x5d2460/0x5d2b80/0x5d1c80`:
  v1 curve хранит byte-size, count и numeric keys; legacy curve blob пропускается.

Единственный stock `Testlevel_Philipp_02` particle v2 объявляет 45 bytes discarded buffer,
но внутри class data оставляет 38. Эти bytes содержат u32(1), u16(135), восемь floats
500/500/1000/1000/1/1/1/1. Native reader не извлекает из этого buffer GUID/строки.
Reference-only профиль распознаёт **только точный этот хвост** при legacy=2 / declared=45;
остальные обрезанные варианты отказывают. Bytes и объявленная длина не исправляются,
`StrWalk` всё ещё отказывает. Это покрытие ссылок конкретной retained записи,
не новый общий writer для повреждённых particle данных и не утверждение runtime исправности.

## Retained dependencies и физические пути

После устранения gaps обнаружились дополнительные ложные отказы `save`:

1. Registry keys lowercased, архивный путь mixed-case, loose file ещё не существует.
   Windows указывает на тот же файл, но Rust сравнивал отсутствующие paths с учётом регистра.
   Save теперь сохраняет spelling активного VFS entry и допускает ASCII case-equivalent
   resolved destinations только на Windows. Иные/remapped/conflicting mounts продолжают отказывать.
2. Неизменённые missing GUID references в NPC/navigation/creator fields отклоняли любой
   rename/delete слоя. Только эти два вида планов допускают retained missing target:
   missing до и после, точные namespace/GUID/extra, поле и уникальный owner GUID прежние.
   Перенумерация owners учитывается по GUID. Новые missing зависимости не разрешены;
   registrations/transfers и смешанные с ними планы сохраняют строгую политику.
3. Existing ambiguous name refs проверяются по полному **упорядоченному** списку candidate
   GUID/namespace/document/name, не по факту правки целого файла. Сдвиг entity index при
   удалении unrelated subtree сам по себе не меняет candidate identity. Capture missing names,
   смена candidate set/order/location, target deletion или выбор одного кандидата отказывают.

Все эти условия оцениваются на final graph; затем exact mounted baselines и ожидаемые
outputs защищаются общим document save guard. Политика неизвестных данных не ослаблена.

## Проверки и границы

Evidence: `build/tests/reference-coverage-development/result.json`, raw samples/census,
before/after audit, `reference_coverage_check`, `template_names_check`, полные test/build logs.
12 dry-save планов (rename/delete на шести слоях, включая три navigation/NPC) подготовлены
на полном mounted snapshot. Plan не применялся к установленной игре. Три isolated real-donor
save/restore на Harbour_Town_Dyn_Deco2 прошли, source baseline всех 3092 документов прежние.
297 workspace tests (один служебный ignored), 89 registry / 44 property-set fixtures,
debug/release и Clippy с 23 прежними library warnings прошли; CLI release 15:30:46,
SHA256 и полные результаты в `result.json`. Runtime/script/savegame dependencies этим не доказаны.
Первый staging donor после расширения coverage имел gameplay peers: visual PS test отказал
до записи, два предшествующих цикла уже были восстановлены. Выбор fixture уточнён реальной
capability-проверкой property-set API; успешный stage сохранён отдельно, ограничения не менялись.

Новые portal refs должны блокировать действительное удаление их targets. Ambiguous PC_Hero
по нескольким мирам/TPLE остаётся настоящим конфликтом, без выбора первого совпадения.
SectorPersistence strings — file-name dependencies вне entity graph; с 2026-10-20 они входят
в registry rename/unregister/transfer и save guard (`notes/project-registry.md`, Sector persistence). Перенос baked geometry и расширение donor profiles
не включены в этот этап.
