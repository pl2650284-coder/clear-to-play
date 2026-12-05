; ============================================================
; Clear — AutoHotkey v2 极速唤起脚本
; 默认热键：Alt + Q （可自行改为任意习惯快捷键，如 #q / ^!Space）
; ============================================================
#Requires AutoHotkey v2.0

; 自动定位打包后的可执行文件（也可改为你放置 exe 的任意固定路径）
ClearExe := A_ScriptDir "\..\src-tauri\target\release\focusgate.exe"

!q:: {
    global ClearExe
    if !FileExist(ClearExe) {
        MsgBox("未找到 Clear 可执行文件：`n" ClearExe "`n请确认已编译或修改脚本内的路径。", "Clear", "Icon!")
        return
    }
    Run('"' ClearExe '" --toggle', , "Hide")
}
