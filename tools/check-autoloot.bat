@echo off
setlocal
call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" >nul || exit /b 1
cd /d "%~dp0.."
if not exist build\tests\autoloot mkdir build\tests\autoloot
cl /nologo /O2 /MT /EHsc /std:c++17 /utf-8 /W3 /Gy /Ishared /DWIN32_LEAN_AND_MEAN tools\autoloot-check.cpp /Fobuild\tests\autoloot\check.obj /Fe:build\tests\autoloot\check.exe /link build\lib\shared.lib user32.lib /OPT:REF || exit /b 1
build\tests\autoloot\check.exe || exit /b 1
python -I tools\check-autoloot.py
exit /b %errorlevel%
