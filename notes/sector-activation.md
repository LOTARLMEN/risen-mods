# Sector activation and absent persistence entries (Rev.2045)

Проверено по установленному `Game.dll` 2026-10-21. `SEC.enabled`,
`EnabledOnStartup`, world selection и запись SectorPersistence — разные входы.
Их нельзя свести к одному флагу или автоматически дополнять список при регистрации.

## Native порядок

| Этап | Game.dll RVA | Поведение |
|---|---|---|
| Свежий world | constructor 0x999c80 → Invalidate 0x999390 | World +0x90 сброшен |
| Чтение SEC | OnRead 0x991450, site 0x991482 | Сериализованный enabled читается в sector +0x33 |
| Startup property | GetEnabledOnStartup 0x49a0c0 | Отдельное поле sector +0x30 |
| Активация | Activate 0x994760, sites 0x994d0d/0x994d14 | Для найденных секторов вызывает Enable со значением +0x30 |
| Persistence после активации | 0x994dc8/0x994dd4 | UpdateSectors вызывается только при world +0x90 == 1 |
| Повторный callback | DoAfterWorldActivate 0x994090 | Тот же gate перед UpdateSectors |
| Чтение сохранения | ReadSaveGame 0x995b80 | Ставит +0x90=1 (0x995b94), применяет UpdateSectors (0x995feb), затем сбрасывает флаг (0x996040) |
| Применение записи | UpdateSectors 0x99aa20 | Обходит только существующие entries, ищет сектор по basename, вызывает OnEnable с записанным bool |
| Переключение сектора | OnEnable 0x991d50 | Записывает +0x33; при разрешённой layer activation включает/выключает contexts |
| Runtime переключение | Enable 0x991dd0 → UpdateSector 0x99abd0 | Меняет состояние сектора через OnEnable; **не переписывает persistence array** |
| Сериализация set | OnWrite 0x99a710 → CollectSectors 0x99a5d0 | Пересобирает array из текущих sector +0x33, затем записывает его |

Следствия в пределах этих native путей:

- У свежего world список из LRENT не подменяет `EnabledOnStartup`. Значение SEC +0x33,
  прочитанное из файла, также не заменяет startup property в вызове Activate.
- Если при восстановлении в set нет записи сектора, UpdateSectors его не трогает.
  Сохраняется предыдущее состояние; после обычной активации это startup, но сам по себе
  отсутствующий entry не задаёт `true`, `false` или восстановление SEC.enabled.
- Сохранённый set может прийти из savegame. Изменение mounted LRENT не мигрирует такой
  блок; сравнивать лишь установленный список недостаточно для обещания совместимости.
- Main/local selection управляет загрузкой секторов отдельно от Enable. Проверенный
  порядок флагов не означает runtime processing каждого слоя или готовность нового мира.

Прежняя фраза «Enable обновляет запись» была неверна: UpdateSector на этой версии
только вызывает OnEnable и пишет диагностическое сообщение. Array обновляет CollectSectors.

## Явная регистрация в ядре

`Index::register_sector_with_persistence(world, sector, listed, local, enabled)` возвращает
один `EditPlan`. `enabled: Option<bool>` задаёт именно содержимое persistence set:

- `Some(false)` / `Some(true)` добавляет или меняет entry; явное принятие retained entry
  с тем же значением разрешено без ненужной перезаписи LRENT.
- `None` удаляет retained entry либо оставляет его отсутствие. Мир без set допустим
  только для `None`; это не запрос нового начального enabled.

SEC bytes и startup property сохраняются. Метод считает sets на итоговом preview,
поэтому зарегистрированный system sector может принести свой persistence owner.
Несколько sets, shared owner и непроверенные payloads дают отказ. Main/local selection,
GUID/name/dependency и mounted baseline guards, backup/restore остаются общими.
Обычный `register_sector` по-прежнему ничего не добавляет в persistence автоматически;
неявный захват retained entry блокируется. Перенос persisted state также не обещает
перенос нового игрового startup-поведения между мирами.

## Воспроизведение

На этапе activation `tools/check-savegame-compatibility.py --game .. --out <json>` проверил
полный SHA256 reviewed `Game.dll`, 14 exports, 13 call sites и 10 последовательностей байтов. Включены
constructor/reset, startup offset, activation/restore gate и OnWrite → CollectSectors.
Дизассемблирование перечисленных функций воспроизводится через `tools/pe_disasm.py`.
Дальнейшее расширение checker для RISNSG01 reader — `notes/savegames.md`.

`tests/registry/persistence.rs`: три новых теста, включая таблицу из 18 install/restore
сочетаний entry presence/value и local selection. Они проверяют точный откат, сохранность
SEC/startup, отсутствие лишних LRENT writes и отказы неподдержанных owners.
Существующий example `sector_persistence_check GAME` дополнен startup-входами и тремя
составными unregister/register dry-save планами на настоящем story sector.
Evidence: `build/tests/sector-activation-development/`. Установленная игра не меняется.

Результат 2026-10-21: 331 workspace test passed, один helper ignored; финальные 16
persistence tests прошли. На полном снимке 776 registry документов / 349 записей все
349 no-op re-encodes побайтны; три составных dry-save плана (None/false/true) прошли,
registry/reference baseline проверены повторно. В изолированных fixtures прошли 18
install/restore сочетаний; данные игры не устанавливались, runtime тест не запускался.

У 13 записей persisted != SEC.enabled, но у **14** persisted != EnabledOnStartup
(12 Testlevel_Plane, 2 World). В World это `OutMain_Demo` и
`OutMain_Story_Chapter2_MonsterForFollowPatty_Off`: persisted=true при startup=false.
Штатный `Testlevel_Plane_AndreB_02` не имеет entry и имеет startup=false; два наших
сектора без entry имеют startup=false (`RisenMods_NewLayer_Test`) и true
(`RisenMods_Assets_Test`). Эти inputs не исправлялись. Первый запуск audit остановился
на чувствительном к регистру сравнении имени в новом коде примера; сравнение исправлено,
повторный полный прогон успешен, первоначальный лог сохранён рядом с итоговым.
