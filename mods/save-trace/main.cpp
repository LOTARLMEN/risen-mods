// Save Trace (developer tool, not for release): what the native savegame load does per layer and record.
// Not copied by "build.bat deploy"; enable with [Trace] Enabled=1 in mods\save_trace.ini. Output: mods\save_trace.log.

#include <windows.h>
#include <cstring>

#include "common.h"
#include "save_trace.h"

static const char kDefaultIni[] =
    "[Trace]\r\n"
    "; 1 = log savegame loading per layer and entity record to mods\\save_trace.log (developer diagnostics)\r\n"
    "Enabled=0\r\n";

BOOL WINAPI DllMain(HINSTANCE instance, DWORD reason, LPVOID)
{
    if (reason == DLL_PROCESS_ATTACH) {
        DisableThreadLibraryCalls(instance);
        ModInit(instance, "save_trace");
        Log("Risen Save Trace 0.1 (dev)");
        IniPath(kDefaultIni);
        if (!IniInt("Trace", "Enabled", 0)) {
            Log("save trace: off");
            return TRUE;
        }
        char tracePath[MAX_PATH];
        GetModuleFileNameA(instance, tracePath, MAX_PATH);
        strcpy_s(strrchr(tracePath, '.'), 5, ".log");
        SaveTraceOpen(tracePath);
        if (HANDLE t = CreateThread(nullptr, 0, SaveTraceInstall, nullptr, 0, nullptr))
            CloseHandle(t);
    }
    return TRUE;
}
