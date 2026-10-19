@echo off
setlocal
call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" >nul 2>nul || exit /b 1
cd /d "%~dp0.."
if not exist build\tests\live-frame mkdir build\tests\live-frame
cl /nologo /O2 /MT /EHsc /std:c++17 /utf-8 /W3 /DWIN32_LEAN_AND_MEAN /Ishared tools\live-frame-check.cpp /Fobuild\tests\live-frame\check.obj /Fe:build\tests\live-frame\check.exe /link build\lib\shared.lib user32.lib /OPT:REF || exit /b 1
build\tests\live-frame\check.exe "%CD%\build\tests\live-frame\check.png"
if errorlevel 1 exit /b 1
cl /nologo /O2 /MT /EHsc /std:c++17 /utf-8 /W3 /DWIN32_LEAN_AND_MEAN /Ishared tools\d3d9-hook-check.cpp /Fobuild\tests\live-frame\hook.obj /Fe:build\tests\live-frame\hook.exe /link build\lib\shared.lib user32.lib /OPT:REF || exit /b 1
build\tests\live-frame\hook.exe
exit /b %errorlevel%
