@echo off
chcp 65001 >nul
cd /d "%~dp0"
cargo tauri --version >nul 2>&1
if errorlevel 1 (
  echo [AgentMeter] Installing tauri-cli - first time only, takes a few minutes
  cargo install tauri-cli --version "^2" --locked
)
echo [AgentMeter] Building the release...
cargo tauri build
if errorlevel 1 (
  pause
  exit /b 1
)
echo.
echo Done: target\release\agentmeter.exe  (installer: target\release\bundle)
explorer "target\release\bundle"
pause
