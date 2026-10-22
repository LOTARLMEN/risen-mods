@echo off
setlocal
call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" >nul 2>nul || exit /b 1
cd /d "%~dp0.."
if not exist build\tests\save-trace mkdir build\tests\save-trace
if exist build\tests\save-trace\scratch rmdir /s /q build\tests\save-trace\scratch
cl /nologo /O2 /MT /EHsc /std:c++17 /utf-8 /W3 /DWIN32_LEAN_AND_MEAN /Ishared tools\save-trace-check.cpp /Fobuild\tests\save-trace\check.obj /Fe:build\tests\save-trace\check.exe /link build\lib\shared.lib user32.lib /OPT:REF || exit /b 1
build\tests\save-trace\check.exe "%CD%\build\tests\save-trace\scratch" || exit /b 1
python -I tools\check-save-trace.py
exit /b %errorlevel%
