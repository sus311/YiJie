; 升级或卸载前先让运行中的译界正常退出。
; 被强制终止的进程来不及删除托盘图标，会在任务栏留下残影；正常退出时 Windows 会同步删掉图标。
; 只在检测到进程运行时才发送 --quit，避免旧版本把它当成普通启动而再开一个实例。

!macro LIGHT_TRANSLATE_QUIT_RUNNING_APP
  nsExec::ExecToStack 'cmd /c tasklist /FI "IMAGENAME eq light-translate.exe" /NH | find /I "light-translate.exe"'
  Pop $0
  Pop $1
  ${If} $0 = 0
    ExecWait '"$INSTDIR\light-translate.exe" --quit'
    Sleep 1500
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro LIGHT_TRANSLATE_QUIT_RUNNING_APP
  ; 翻译引擎和模型在不同版本之间文件结构不同，升级只覆盖不删除，所以先整体清掉，随后重新安装。
  RMDir /r "$INSTDIR\translation-runtime"
  RMDir /r "$INSTDIR\models"
  Delete "$INSTDIR\CT2-NOTICES.txt"
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro LIGHT_TRANSLATE_QUIT_RUNNING_APP
!macroend

