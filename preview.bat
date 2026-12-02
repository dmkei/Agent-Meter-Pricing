@echo off
chcp 65001 >nul
cd /d "%~dp0"
echo [AgentMeter] Browser preview (demo data) - saving a file in ui\ applies instantly. Ctrl+C to stop
cargo run -p agentmeter-devserver
pause
