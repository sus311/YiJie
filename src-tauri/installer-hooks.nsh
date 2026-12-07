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
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro LIGHT_TRANSLATE_QUIT_RUNNING_APP
!macroend

; 1.3.12 起不再提供日译英模型。升级只覆盖文件，不删除新包里已不存在的旧文件，所以在这里清理。
!macro NSIS_HOOK_POSTINSTALL
  RMDir /r "$INSTDIR\models\ja-en"
!macroend
