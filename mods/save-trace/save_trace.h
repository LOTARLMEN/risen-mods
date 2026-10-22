#pragma once
#include <windows.h>

// Savegame load trace (developer mod), see save_trace.cpp.
void SaveTraceOpen(const char* tracePath); // DllMain: keeps the previous trace as <name>.prev.log
DWORD WINAPI SaveTraceInstall(void*);      // worker thread: checks the game images, installs the hooks
