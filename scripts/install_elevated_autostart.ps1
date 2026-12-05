<#
.SYNOPSIS
    注册/卸载「Clear」的 Windows 高权限开机自启计划任务。
.DESCRIPTION
    国服英雄联盟 (WeGame 启动) 有时会以管理员权限运行客户端进程。
    通过 Windows 任务计划程序以 Highest 权限开机静默启动（--silent），
    既可彻底避免每次开机弹 UAC 确认框，又能确保后台精准拦截提权后的 LOL 进程。
.EXAMPLE
    右键以管理员身份运行 PowerShell，然后执行：
    .\scripts\install_elevated_autostart.ps1
    卸载：
    .\scripts\install_elevated_autostart.ps1 -Uninstall
#>
param(
    [switch]$Uninstall,
    [string]$ExePath = (Join-Path $PSScriptRoot "..\src-tauri\target\release\focusgate.exe")
)

$ErrorActionPreference = "Stop"
$TaskName = "FocusGateAutoStart"

# 检查管理员权限
$isAdmin = ([Security.Principal.WindowsPrincipal] [Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator
)
if (-not $isAdmin) {
    Write-Host "请右键「以管理员身份运行」PowerShell 后再执行本脚本。" -ForegroundColor Yellow
    exit 1
}

if ($Uninstall) {
    if (Get-ScheduledTask -TaskName $TaskName -ErrorAction SilentlyContinue) {
        Unregister-ScheduledTask -TaskName $TaskName -Confirm:$false
        Write-Host "已卸载律门 (FocusGate) 开机自启计划任务。" -ForegroundColor Green
    } else {
        Write-Host "未找到已注册的计划任务。" -ForegroundColor Cyan
    }
    exit 0
}

$ResolvedExe = (Resolve-Path $ExePath -ErrorAction SilentlyContinue)
if (-not $ResolvedExe) {
    Write-Host "未找到可执行文件：$ExePath" -ForegroundColor Red
    Write-Host "请先运行 npm run tauri build 完成编译，或通过 -ExePath 指定 focusgate.exe 路径。" -ForegroundColor Yellow
    exit 1
}

$Action = New-ScheduledTaskAction -Execute $ResolvedExe.Path -Argument "--silent" -WorkingDirectory (Split-Path $ResolvedExe.Path)
$Trigger = New-ScheduledTaskTrigger -AtLogOn
$Principal = New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType Interactive -RunLevel Highest
$Settings = New-ScheduledTaskSettingsSet `
    -AllowStartIfOnBatteries `
    -DontStopIfGoingOnBatteries `
    -ExecutionTimeLimit ([TimeSpan]::Zero) `
    -RestartCount 3 `
    -RestartInterval (New-TimeSpan -Minutes 1)

Register-ScheduledTask `
    -TaskName $TaskName `
    -Action $Action `
    -Trigger $Trigger `
    -Principal $Principal `
    -Settings $Settings `
    -Force | Out-Null

Write-Host "注册成功！律门 (FocusGate) 将在下次登录时以高权限静默启动至系统托盘。" -ForegroundColor Green
Write-Host "可执行路径：$($ResolvedExe.Path)" -ForegroundColor Cyan
