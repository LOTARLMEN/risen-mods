#pragma once
#include <windows.h>

// Host-only hook. Never retains an entity or a D3D surface across frames.
bool LiveFrameInstall(HINSTANCE instance);
// Called only by the pipe worker: request one frame, then resize/encode it off the game thread.
bool LiveFrameCapture(unsigned width,char* path,size_t pathSize,char* error,size_t errorSize);
