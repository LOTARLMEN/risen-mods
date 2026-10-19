#pragma once
#include "request.h"

// Host lifetime: the hook cannot live in the unloadable verbs DLL. Game thread only.
void LiveSupportInstall();
void LiveSupportCommand(const LiveRequest& request,char* reply,size_t size);
