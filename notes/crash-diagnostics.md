# Load/unload crash diagnostics

Loader 1.2 diagnostics adds `[Diagnostics] WorldTrace=1` and `DumpFirstChance=1`
in `bin/mods/loader.ini`. The trace is off by default; the current investigation
enables both. `tools/deploy-world-trace.ps1` installs only the loader/config while
the game is closed, backs them up with hashes, and preserves the exact test layer
in that backup. Other DLLs, INIs and loose layers are checked for unchanged hashes.

The Rev. 2045 Engine/Game PE stamps, image sizes and five original vtable targets
are verified before hooking. No executable instructions or physics behavior are
patched. Hooks forward all arguments/results and preserve exception propagation.
Session read/write, dynamic-layer release and context destruction are logged.
Collision exit records live in a fixed ring of 192 copied events; crash reporting
prints them beyond the normal log size cap. Entity GUID/name/position are copied
with bounded ReadProcessMemory calls, after checking the inherited GetID slot.
Only synchronous active calls hold native pointers; history addresses are printed
as numbers and never dereferenced in later frames. No native getters are called
by crash reporting.

Reports distinguish FIRST-CHANCE (may be handled) from UNHANDLED. The game's own
reporter can replace the latter filter, so first-chance evidence remains essential.
Ordinary first-chance reports have a 16-report/3-dump budget; the known collision
range Engine+652cc0..652f00 has an independent 6-report/3-dump budget. Unhandled
reports bypass those quotas. A thread-local guard rejects recursive reporting.

A prestarted dedicated worker loads DbgHelp and writes minidumps to
`bin/mods/crashes/<time>-p<PID>-t<TID>-<kind>.dmp`. Each has a `.dmp.log` snapshot
that survives subsequent launch-log rotation. Besides thread/module data, the
dump callback requests the active collision PS, owner metadata, up to 32 touching
shapes/associated PS objects, and bounded memory at register values. Only readable
committed regions are added; unreadable memory is skipped. These are selective
dumps, not complete heap captures. If the worker is busy or exceeds five seconds,
the text records the omission; a timed-out job is never reused. Early exceptions
before worker initialization can only produce text. The report history may be
skipped if a writer's lock is interrupted, rather than deadlocking the handler.
Every completed report also copies the log directly to a unique `.exception.log`,
including when dump creation is skipped. RtlDllShutdownInProgress detects final
DLL destruction after ExitProcess terminated worker threads; those exceptions
preserve text without waiting for an unavailable worker. A heap dump at that late
stage still requires the external Windows crash reporter.

`tools/check-world-trace.bat` executes actual wrappers against fake native memory,
checks identity/layout, forwarding, exception unwind, invalid-pointer rejection,
version/slot refusal, ring wrap, and nonblocking history access. It generates real
minidumps, independently parsed by `check-world-trace-dumps.py`, to verify the
exception register's heap marker and saved logs, including reserved physics and
unhandled quotas. These tests do not establish in-game stability or fix the original
08:04:38 crash. The original cause remains open.

API references: [MiniDumpWriteDump](https://learn.microsoft.com/en-us/windows/win32/api/minidumpapiset/nf-minidumpapiset-minidumpwritedump),
[callback types](https://learn.microsoft.com/en-us/windows/win32/api/minidumpapiset/ne-minidumpapiset-minidump_callback_type).

<a id="loot-scan"></a>

## AutoLoot 0.8.1 radius scan during play (reviewed 2026-12-17)

The user reported a crash while fighting Karlans after a reload on 2026-10-22.
The session is recorded in the development log at 14:57. The preserved first-chance
report alone does not establish process termination. See
`build/tests/name-trace-ingame-1/RisenMods.log` and
`20261022-145028-p30512-t27012-e1.exception.log` in the same folder.

The log records a successful Gnome_Severin_01 transfer at 14:49:50.639,
a session read at 14:50:02.504, AutoLoot off
at 14:50:06.739 and on at 14:50:24.920. Four plants were collected at 14:50:25.
The access violation occurred at 14:50:28.302. The log does not identify the candidate.

The installed AutoLoot binary matches all three return sites. The dispatch table
at +0x78c0 maps WM_LOOT_AUTO_TICK (0xd403) to +0x7700 and QuickLoot (0xd401) to
+0x76aa. The exception context has R14 = 0xd403. The call at +0x7700 enters the
function at +0x59e0 with the automatic plunder log strings and returns to +0x7705.
Its call at +0x5b05 returns to +0x5b0a and enters CollectNearby at +0x63a0.
The distance call at +0x641e returns to +0x6420. The loop checks for null and the player
before this call. QuickLoot uses worldFocus. The debug dump also uses CollectNearby.

Script.dll GetDistanceTo passes the candidate as the third argument to GetDirectionTo.
The second type check returns to +0x20cfd6. The helper loads the candidate's table,
then loads RSI from [RAX-8]. At +0x2371c9 it reads [RSI+4] with RSI = 0.
The helper clears EBX at +0x23719f. RBX = 0 therefore gives no evidence about position.
The candidate matrix read follows this check. Neither the candidate class nor the reason
for invalid type metadata is known. Disabling only body collection still runs the scan.

UpdateEntityLists compares the master frame counter at Script.dll+0x20e8d8 and can
reuse the list within one frame. Check object removal and repeated queued ticks.
The three maps in 0.8.1 retain addresses as keys across ticks. Reuse can mix state.
The maps do not dereference these keys. Their involvement in this crash is unproven.
Both loot paths also read a container after script calls. Review these separately.

Installed file SHA-256 values at review time

- autoloot.dll `877DA7B8AC804AEB9186567B4B6548858391754F60778E60F6485E054F7C8A89`
- Script.dll `40B5A9334D136B2E87231AFEFCE211838C5DFE7D063F0EDC55834BB6EF5A4549`

### AutoLoot 0.8.2 mitigation and evidence (2026-12-17)

The scan checks the exact exported dynamic entity table and copies the registered GUID
with checked reads in the current process. The two ID getters establish the registration
at +0x1c8 and the property ID pointer at +0x10. The engine stamp, image size, exports
and getter instructions are checked before use. The scene must map that GUID back to
the same address before GetDistanceTo. This excludes the observed invalid table even if
the interaction list still contains the address. Unsupported object types are skipped.
The guard cannot explain why the original entry became invalid.

The sorted scan checks candidates again before processing. Both modes copy effect positions
before the loot script and check the target again before subsequent transfers. Only copied
GUIDs key the per-tick history. Loading or an inactive session observed by the timer clears
history, as does a queued tick older than 500 ms. This is not a session-read hook.

Run `tools/check-autoloot.bat` after building shared.lib. The simulated engine exercises
removal, address reuse, a stale list, a duplicate entry, both body modes, plunder, combat,
loading and delayed messages. The Python check verifies the installed engine layout.

The muted Testlevel_Plane run in `build/tests/autoloot-082-20261217-183501/` picked up
It_Plant_Mana_01 and It_Plant_Mana_02 with an empty scan in between. No exception was
logged before close. Game+0x970c6e and SharedBase+0x7caa9 appeared after WM_CLOSE.
The original post-load combat and real body transfers remain unverified. Backup
`backup/deploy-20261217-183501-autoloot-082/` holds 0.8.1 and the original settings.

## Exit-time crash SharedBase+0x7caa9 (original game)

Checked 2026-10-22 against the Windows WER archive (`ReportArchive\AppCrash_Risen.exe_*\Report.wer`,
fault module/offset and LoadedModule list): this is not only a first-chance exception, the
process really terminates with APPCRASH (event 1000) on a normal exit. 122 such reports
from 2026-10-11 12:36 to 2026-10-22; the first 3 (2026-10-11 12:36/12:53) have no
`bin\version.dll` in the process, i.e. before our loader existed (ReShade `d3d9.dll` was
already loaded). Stack (nearest exports, approximate): ExitProcess -> Game.dll CRT static
destructors -> bCAccessorCreator dtor -> gCTutorialAdmin dtor -> eCDocArchive dtor ->
gCTutorialHintCollection dtor -> eCGuiBitmapProxy2 dtor -> Engine -> SharedBase virtual call
through a destroyed object (vtable read = code bytes, then read of 0xffffffffffffffff).
Static destruction order bug of the original game; it happens after the game has left
the main loop. Not caused by our mods; vanilla without ReShade not tested.
