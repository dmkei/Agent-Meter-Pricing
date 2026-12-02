@echo off
chcp 65001 >nul
cd /d "%~dp0"
cargo tauri --version >nul 2>&1
if errorlevel 1 (
  echo [AgentMeter] Installing tauri-cli - first time only, takes a few minutes
  cargo install tauri-cli --version "^2" --locked
)
echo [AgentMeter] Dev mode - runs the app with your real usage. Save in ui\ = window reload, save Rust = automatic rebuild
cargo tauri dev
pause
