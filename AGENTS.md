# Дополнение к ../AGENTS.md

Инструкции для репозитория `risen-mods`. Пути ниже относительно его корня, если не сказано иначе.
Общие правила игры, сборки C++, резервных копий и релиза — в `../AGENTS.md`.

## План и дневник

- User instruction 2026-10-19: routine steps within an agreed task (project file edits, builds/checks,
  backup/deploy, launching Risen for tests and live bridge commands) are authorized without repeated
  permission questions. Announce tests and coordinate brief events; keep existing backup/release rules.
  This instruction governs agent behavior; it does not grant filesystem/process/pipe access through a sandbox.
- Веди краткий дневник разработки в `DEVELOPMENT_LOG.md`: дата, местное время
  (Europe/Kaliningrad, UTC+02:00), что сделано и результат проверки, если она была.
- Добавляй записи после завершённых действий; не выдумывай время прошлых сессий.
  Отдельно отмечай подготовленный тест и подтверждённый пользователем результат.
- План, находки и состояние задач веди в OpenSpec: `openspec/changes/<change>/tasks.md`, правила
  артефактов в `openspec/config.yaml` (английский язык), процедура в скиле `risen-devlog`.
  Ещё не перенесённые этапы (5.x, бэклог, Stage 7) пока остаются в `TODO.md` — см. чеклист миграции в его начале.
- Warn the user before starting an in-game test, describing what to watch so they can focus on the game
  (user instruction 2026-10-17). Coordinate brief events such as a falling object before triggering them.
- Keep automated test launches quiet (user instruction 2026-11-26).
  Back up the Risen audio settings.
  Mute Risen before the test launch.
  Use the developer Test start to skip the new-game intro.
  Check that the exact test process exits after its window closes.
  Capture a dump if the test process hangs.
  End only the hung test process that you started.
  Restore the audio settings after the test process exits.
- Перед правками проверяй `git status --short`; сохраняй чужие и незавершённые изменения.
  Не считай старую запись о сборке или установленной сцене доказательством текущего состояния:
  проверяй файлы, timestamps/SHA256 и свежие журналы, когда это нужно для задачи.

## Карта проекта и источники

- `loader/` — proxy `version.dll`, загрузка модов и диагностика исключений;
  `mods/<name>/` — отдельные DLL, дефис в имени каталога становится подчёркиванием в DLL.
- `shared/` — общие API, лог, INI, ввод, D3D9/ImGui, F10 hub и игровые ресурсы;
  `scripts/risenmods/` — `bin/scripts/Script_RisenMods.dll`; `installer/` — установщик.
- `rust/risen-formats/` — форматы архивов/мира/шаблонов, VFS, геометрия и коллизии;
  `rust/risen-cli/` — CLI `risen`. Логику форматов и геометрии держи в библиотеке, CLI — команды и вывод.
- `notes/reference-implementations.md` — **начинай отсюда**: каталог «как сделано X» (хуки, кнопки и страницы
  в меню игры, скрипты, INI/лог, правки мира) со ссылками на эталонный код. Повторяй найденный там приём, а не
  исследуй заново; новый подтверждённый приём — добавь строкой туда же.
- `notes/world-editing.md` — слои, секторы, установка/откат;
  `notes/vfs-rev2045.md` — реальные приоритеты VFS;
  `notes/geometry-placement.md` — ground/snap/contact и ограничения физики;
  `notes/asset-editing.md` — пробные собственные модели, cooking/cache и ещё не проверенные в игре возможности;
  `notes/world-debug.md` — управление объектами/камерой;
  `notes/crash-diagnostics.md` — текущая диагностика загрузки/выгрузки мира;
  `notes/live-bridge.md` — live bridge: команды запущенной игре через `risen live`, горячая перезагрузка команд.
- Старый редактор и его исходники находятся вне проекта: `D:\RisenModding\ed_new\Risen Editor`
  и `D:\RisenModding\ed_src\RisenEditor-master`. Его сериализация содержит известные ошибки:
  проверяй по native RE/корпусу, не копируй предположения без проверки. Свой GUI пока в плане.

## Temporary files

- Resolve output paths from the repository root.
  Put temporary files in `build/scratch/<run-id>/`.
  Keep test evidence in `build/tests/<task>/`.
- Use `cargo check --examples` for compile checks that do not require executable files.
  Build only the examples that the test must run.
  Keep all required test runs.
- For a large one-time Cargo build, use `--target-dir` with an absolute path in the run folder.
  Keep the standard target directory for tools that require a fixed path.
- After verification, remove only temporary files that you created for this run.
  Keep crash dumps, failure logs, and files that a report or a restore procedure needs.
  Do not clear shared build directories or backups as part of this step.

## Rust: сборка и проверки

- Toolchain — GNU x64 на D:, отдельно от MSVC для C++. Если текущая оболочка не унаследовала окружение:
  `$env:RUSTUP_HOME='D:\Rust\rustup'`, `$env:CARGO_HOME='D:\Rust\cargo'`;
  запускай `D:\Rust\cargo\bin\cargo.exe` из `rust/`.
- Команды: `cargo build --workspace`, `cargo test --workspace`, `cargo build --release`.
  CLI для PowerShell из корня репозитория: `.\rust\target\release\risen.exe --help`;
  игровой корень определяется по родительским каталогам или через `--game <folder>`.
- User instruction 2026-10-28: тяжёлые запуски (полные `cargo build/test --workspace`, release-сборка,
  переписи корпуса, `build.bat`) грузят процессор, и игра пользователя лагает. Перед таким запуском
  коротко предупреди пользователя. Если запущен `..\bin\Risen.exe` (проверяй полный путь) и игру
  запускал не агент для теста, запускай облегчённо: низкий приоритет, наследуемый дочерними
  процессами, и меньше потоков, например
  `cmd /c "start /low /b /wait D:\Rust\cargo\bin\cargo.exe test -j 2 --workspace"`.
  Узкие прогоны (`-p risen-formats --test property_sets <filter>`) предпочтительнее полных.
- `rust/.cargo/config.toml` задаёт `D:/Rust/tools/llvm-dlltool.exe`: GNU dlltool требует отсутствующий as.exe.
  При проблемах после обновления toolchain смотри объяснение в этом файле и TODO 5.21.
- Для изменений форматов требуются byte-identical round trips на соответствующем игровом корпусе
  (`lrent-check`, `tple-check`, `projects-check`, `world-data-check` и др.) и проверки сохранности неизвестных данных.
- Для геометрии используй релевантный `tools/test-*.ps1`: contact, ground-contact, height-correction,
  curved-ground, transforms, xcom и др. Скрипты обычно используют release CLI — сначала пересобери его.
  Смотри параметры/код скрипта перед запуском: некоторые устанавливают сцены, другие только пишут в build/tests.
  `test-xcom.ps1 -PhysXDirectory <path>` дополнительно сверяет декодирование с native PhysX 2.x (x86 helper).
- C++ проверки: `tools/check-world-debug.py` сверяет экспорты с игровыми DLL;
  `tools/check-world-debug-controls.bat` проверяет команды/камеру;
  `tools/check-world-trace.bat` — диагностические wrappers и дампы. Последний использует собранную shared.lib.
  Выбирай проверки по изменённому компоненту. Для правок только документации сборка не нужна.

## Правки мира и установка

- Игра читает смонтированную VFS, а не просто все PAK на диске. Используй `risen-formats::vfs` и `risen vfs`;
  короткое неоднозначное имя должно давать отказ. Не подменяй правила VFS догадками по timestamp.
- Изменения мира — loose overrides под `../data/`, исходные PAK сохраняй. Для загрузки loose-файлов
  нужен `[Root] NoPhysical=false` в `../bin/mountlist_packed.ini`; CLI сам настройку не меняет.
  Перед её изменением сохрани текущий файл, как и текущие loose overrides: backup/bin-original их не покрывает.
- Сначала подготовь `--dry-run` и результат в `build/tests/` через `--out`/`--out-dir`, где команда поддерживает.
  Отсутствие `--out` у изменяющей команды может означать запись прямо в игру.
- Устанавливай/откатывай файлы только при закрытом `../bin/Risen.exe`; проверяй полный путь процесса,
  чтобы не принять наш CLI `risen.exe` за игру. Перед записью — проверенная копия текущего состояния,
  включая отсутствие новых файлов; после — parse/readback и SHA256 посторонних файлов.
- `layer-create` и установщики сцен используют `backup/world-edits/<id>` с manifest и снимками;
  откат: `.\rust\target\release\risen.exe world-restore 'backup\world-edits\<id>'`.
  Более поздние изменения по умолчанию блокируют откат: выясни зависимость копий, не добавляй `--force` автоматически.
  Не предполагай, что все команды CLI уже имеют такой же транзакционный backup.
- Обычные правки слоёв/шаблонов/TAB и placement используют `risen-formats::document` с baseline,
  проверкой формата и `document-restore '<printed backup>'`. Установленные копии — `backup/document-edits/`,
  у самостоятельного `--out` копия под каталогом результата. Старые world/asset scopes и их команды прежние.
- Для моделей/коллизий и их каталогов есть отдельные `asset-install <bundle.json> [--dry-run]` и
  `asset-restore <backup>`: копии в `backup/asset-edits/`, проверка staged baseline и последующих правок.
  World/asset manifest scopes различаются; не откатывай asset-копию через world-restore.
  Оба каталога (`compiled_meshes.bin` и `compiled_collision_meshes.bin`) должны соответствовать ресурсам.
  `tools/install-mesh-assets.ps1 -Stage <build/tests/...> [-Install]` сначала проверяет установку/откат
  в изолированном дереве; формат bundle и текущее ручное тестирование описаны в notes/asset-editing.md.
- Для точечного deploy есть `tools/deploy-world-debug.ps1` и `tools/deploy-world-trace.ps1`:
  проверяют закрытую игру, создают manifest, сохраняют пользовательские INI и сверяют посторонние файлы.
  Перед запуском учитывай их эффект: первый включает World Debug при первой установке,
  второй включает WorldTrace/DumpFirstChance и сохраняет текущую тестовую сцену.
- Latest user instruction 2026-10-19: close Risen after a completed test/test session without asking again;
  this replaces the 2026-10-17 rule to leave it running after tests. It may stay open between steps of the
  same ongoing test, including live changes/hot reload. Do not close while the user is still playing;
  follow an explicit request to keep it open, and never save for the user.
  `bin/mods/live/live_verbs.dll` supports backup/replacement and `risen live reload` during a continuing test;
  host/hooks/other loaded mods require a closed game. Match the exact bin/Risen.exe path, prefer
  CloseMainWindow, and verify the process exited (including before replacing files).
- Позиции/зазоры CLI — сантиметры, Y вверх; mesh и физический collider могут различаться.
  Соблюдай ограничения native scale/adaptation из notes/geometry-placement.md. ground с выборкой,
  contact и ограниченный вертикальный sweep не доказывают полную эквивалентность runtime PhysX.
- Объекты между кадрами/командами находи заново по GUID. Храни только скопированные данные,
  не указатели на entities/PS/effects. Проверяй исходные байты, PE identity и vtable/IAT sites перед hooks.
- Автоматическая проверка и подготовка сцены не означают ручного успеха. Отдельно записывай подтверждённые
  пользователем визуальные проверки, движение/коллизии, новую игру и save/load; не обобщай сверх его отчёта.
  Диагностический лог или успешный повторный запуск не означают устранения причины вылета.

## Скилы

- В `.agents/skills/<name>/SKILL.md` — пошаговые процедуры; открывай нужный перед задачей:
  `risen-deploy-test` (сборка → bin → запуск и лог), `risen-crash-triage` (вылеты, улики, дампы),
  `risen-world-edit` (правки мира/ассетов через CLI, установка/откат), `risen-re-patch` (RE и безопасные хуки),
  `risen-release` (релиз), `risen-devlog` (задачи OpenSpec/TODO и дневник),
  `risen-live-bridge` (состояние и правки запущенной игры через `risen live`, обновление команд без перезапуска).
