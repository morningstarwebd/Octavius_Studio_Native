@echo off
setlocal
set "BUNEXE=%USERPROFILE%\.bun\bin\bun.exe"
if not exist "%BUNEXE%" set "BUNEXE=bun"
"%BUNEXE%" "%~dp0packages\compiler\index.ts" %*
endlocal
