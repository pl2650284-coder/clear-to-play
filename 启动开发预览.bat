@echo off
chcp 65001 >nul
cd /d "%~dp0"
echo 正在启动 Clear 实时开发预览...
npm run tauri dev
pause
