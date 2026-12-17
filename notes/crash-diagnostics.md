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

The 2026-11-24 NavPath probe reproduced this shutdown fault after the last route query.
Windows event 1000 reports the same RVA. The first 20 frames match the pre-test shutdown log.
The Windows dump and text report are in `build/tests/navigation-development/step4-path-target-live/`.

The 2026-11-25 Door/NavPath probe reproduced the same fault after the window close
request. Windows event 1000 reports the same module and RVA. All 31 recorded stack
frames match the 2026-11-24 shutdown. The dump, event and text report are in
`build/tests/navigation-development/step4-nav-door-live/`.

The separate stock-marker session ended with the same 31-frame shutdown stack.
See `build/tests/navigation-development/step4-nav-helper-alternates/` for its
Windows event, dump and exception report.

The door-segment comparison session reproduced the same 31-frame stack on
exit. See `build/tests/navigation-development/step4-nav-door-segment/`.

The Testlevel endpoint preview completed both native comparisons before
the window close request. The process then terminated at the same
SharedBase address with the same 31 frames. Windows event 1000, the log and
the dump are in `build/tests/navigation-development/step4-nav-path-edit-live/`.

The 2026-11-26 paired Testlevel load verified the edited path and cache before
window close. The edited session exit reproduced all 31 frames of the prior
shutdown fault. Windows events 1000 and 1001 and the dump are in
`build/tests/navigation-development/step4-nav-path-edit-load/edited/`.

The Testlevel Door owner comparison reproduced the same 31 frames on all four
stock and edited exits. Each application event and dump follows a successful
load, probe and window close request. See `step4-nav-path-edit-door` and
`step4-nav-path-edit-door-owners` under `build/tests/navigation-development/`.

## Testlevel line-of-sight fault during mesh cache test (2026-11-26)

The header-only mesh test returned three matching snapshots of the intended
failed resource. A later control read was followed by a Windows-confirmed
access violation at `Engine.dll+0x6a6add`. `eCGeometryEntity::IsFreeLOS`
dereferenced the receiver saved in `rdi`, which was zero in the report.
`Script_Game.dll+0xb7026` returns from `Entity::IsFreeLOS` in the script
stack. The fault happened before the window close request. Its trigger in
the script remains open. The test runner restored the cache and settings.
See `build/tests/property-set-bounds-development/step1/mesh-runtime/header-only-20261126-183637`.

The repeat with the original cache reproduced the same null receiver and all
37 stack frames. Both Windows dumps are preserved. See `stock-20261126-184234`
and `line-of-sight.json` in the same evidence directory.

The 2026-11-27 collider control reproduced the same fault address and
`Script_Game.dll+0xb7026` caller with stock Testlevel data. It last completed
a mode-0 request. The active request timed out during the fault. See
`build/tests/property-set-bounds-development/step1/collider-live-adaptation/testlevel-20261127-193021`.
Testlevel_Plane completed all active collider requests in two later launches.

## Menu font assertion on window close (2026-11-26)

After the two World NavPath checks, a window-close request left the test
process in the Visual C++ assertion dialog. The assertion is at
`imgui_draw.cpp:5453` in the installed Menu 1.1.2. The live dump stack
contains `menu.dll+0x37d69` at the font assertion and `menu.dll+0x8e5e`
at the status row's `CalcTextSizeA` call. The status row derives the text
size from `ImGuiIO::DisplaySize.y`. The Win32 backend supplies an empty size
when the client rectangle is empty or the window query fails. A short but
nonzero client height can also round the status text size down to zero.
The menu fix skips empty frames and keeps the text size at one pixel or more.

The assertion dump, screenshot, and subsequent exception reports are in
`build/tests/navigation-development/step4-nav-path-edit-world-live/`.
The live bridge was restored from `backup/deploy-20261126-100256-nav-path-world/`.

Menu 1.1.3 passes the draw check with an empty width, an empty height,
a one-pixel height and a normal client area. The World repeat registers
the overlay, enables the Speed status icon and reproduces the navigation
report byte for byte. After the close request, the window disappears and
the process is still running at the 28-second timeout. The user reports
the loud intro and ends the process. The repeat has no assertion dialog or
application crash event. The attempt to capture a live shutdown dump came
after the user terminated the process.
See `build/tests/navigation-development/step4-nav-path-edit-world-menu-fix/cleanup.json`.

### Route Windows close to the game's exit

The default `eCMessageHandler::OnClose` calls `DefWindowProcA` with
`WM_CLOSE`. The window can disappear while the game loop is still live.
The confirmed in-game exit goes through `World::ExitGame` in Script.dll.
It gets the active application and calls `eCMessageHandler::Terminate(true)`.
That sets the flag consumed by the application loop.

Window 1.2.2 uses the same exported termination call for the verified
application window. It checks the Engine.dll build and the code of all three
exports. It forwards subsequent close messages once the termination flag is
set so the engine can destroy the window during teardown.
`tools/check-window-exit.py` checks the native calls and the flag use.

The quiet World regression sets the Risen audio flag and five volume values
to silence before launch. It arms the developer Test start. The new handler
logs one native exit request. The process exits in 6.93 seconds without a
forced stop. The user audio profile, Test start INI and installed live bridge
match their backups after restoration. Window 1.2.2 stays installed. See
`build/tests/quiet-window-exit-20261126-102601/result.json` and
`build/tests/quiet-window-exit-20261126-102601/cleanup.json`.

Windows records application events 1000 and 1001 for the existing
`SharedBase.dll+0x7caa9` fault after teardown begins. All 31 stack frames
match the previous Testlevel exit. This shutdown fault remains open.
The dump is `build/tests/quiet-window-exit-20261126-102601/Risen.exe.27468.dmp`.

The stock World and both Monastery paired loads on 2026-11-26 reproduced
the same shutdown fault after the native exit request. All 31 frames match
the quiet Window 1.2.2 regression. Each process exited with `0xc0000005`.
See `build/tests/navigation-development/step4-nav-path-edit-world-load/shutdown-comparison.json`
for the dump names and the three comparisons.

## Testlevel_Plane startup observation on 2026-11-29

One run reached the menu, then crashed during Testlevel_Plane loading before
the collider fixture was created. Windows event 1000 confirms access
violation `0xc0000005` at `FileSystem2.dll+0x1f98e`. The next stack frame
is `eCModuleAdmin::DoPostRender+0x80`. The dump and logs are in
`build/tests/property-set-bounds-development/step1/collider-queued-adaptation/testlevel-20261129-094604`.
The next launch reached the scene. Two later launches ended before the menu
with a normal-close marker and no Windows crash event. The following
traced launch reached the scene. Successful sphere and box runs still
repeat the same 31-frame SharedBase shutdown stack.
