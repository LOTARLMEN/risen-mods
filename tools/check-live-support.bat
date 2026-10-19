@echo off
setlocal
call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" >nul 2>nul || exit /b 1
cd /d "%~dp0.."
if not exist build\tests\live-support mkdir build\tests\live-support
python -I tools\check-live-support.py || exit /b 1
cl /nologo /O2 /MT /EHsc /std:c++17 /utf-8 /W3 /DWIN32_LEAN_AND_MEAN /Ishared tools\live-support-check.cpp /Fobuild\tests\live-support\check.obj /Fe:build\tests\live-support\check.exe /link build\lib\shared.lib user32.lib /OPT:REF || exit /b 1
build\tests\live-support\check.exe
exit /b %errorlevel%
