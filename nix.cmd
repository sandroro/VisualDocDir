@echo off
rem `nix build` in the repository root on Windows (PLT-010): runs Nix in Docker,
rem see tools/nix/nix.sh. cmd: nix build   PowerShell: .\nix build
rem Git Bash: tools/nix/nix.sh build
setlocal
set "VDD_GIT="
rem Git's own bash: a plain "bash" may be the one of WSL.
for /f "delims=" %%i in ('git --exec-path') do set "VDD_GIT=%%i"
if not defined VDD_GIT (
  echo Git for Windows not found. 1>&2
  exit /b 1
)
set "VDD_GIT=%VDD_GIT:/=\%"
cd /d "%~dp0"
"%VDD_GIT%\..\..\..\bin\bash.exe" tools/nix/nix.sh %*
exit /b %ERRORLEVEL%
