!macro CONQUERING_EDITOR_INSTALL_FAILURE MESSAGE
  DetailPrint "${MESSAGE}"
  Call ConqueringEditorRestoreExecutable
  ${IfNot} ${Silent}
    MessageBox MB_ICONSTOP|MB_OK "${MESSAGE}"
  ${EndIf}
  SetErrorLevel 2
  Quit
!macroend

Var CEPreviousExecutable
Var CETargetExecutable
Var CEInstallerMutex
Var CEUninstallRegistryKey
Var CEPreviousDisplayVersion
Var CEPreviousInstallDirectory
Var CEInstallCompleted
Var CEAllowShortcutRename
Var CEOriginalDesktopShortcut

!define CE_DESKTOP_SHORTCUT "世2：可视化编辑器"

Function ConqueringEditorRenameDesktopShortcut
  ${If} $CEAllowShortcutRename != 1
    Return
  ${EndIf}
  !insertmacro IsShortcutTarget "$CEOriginalDesktopShortcut" "$CETargetExecutable"
  Pop $0
  ${If} $0 = 1
    ${If} ${FileExists} "$DESKTOP\${CE_DESKTOP_SHORTCUT}.lnk"
      !insertmacro IsShortcutTarget "$DESKTOP\${CE_DESKTOP_SHORTCUT}.lnk" "$CETargetExecutable"
      Pop $0
      ${If} $0 = 1
        Delete "$CEOriginalDesktopShortcut"
      ${EndIf}
    ${Else}
      Rename "$CEOriginalDesktopShortcut" "$DESKTOP\${CE_DESKTOP_SHORTCUT}.lnk"
    ${EndIf}
  ${EndIf}
FunctionEnd

!macro CONQUERING_EDITOR_REPAIR_SHORTCUT SHORTCUT
  ${If} $UpdateMode = 1
  ${AndIf} $NoShortcutMode != 1
  ${AndIf} $CEPreviousInstallDirectory != ""
  ${AndIf} ${FileExists} "${SHORTCUT}"
    !insertmacro IsShortcutTarget "${SHORTCUT}" "$CEPreviousInstallDirectory\${MAINBINARYNAME}.exe"
    Pop $0
    ${If} $0 = 1
      !insertmacro SetShortcutTarget "${SHORTCUT}" "$INSTDIR\${MAINBINARYNAME}.exe"
      DetailPrint "已更新程序快捷方式：${SHORTCUT}"
    ${EndIf}
  ${EndIf}
!macroend

!macro CONQUERING_EDITOR_RELEASE_EXECUTABLE
  StrCpy $CEPreviousExecutable ""
  StrCpy $CETargetExecutable "$INSTDIR\${MAINBINARYNAME}.exe"
  InitPluginsDir
  ClearErrors
  File "/oname=$PLUGINSDIR\conquering-editor-new.exe" "${MAINBINARYSRCPATH}"
  ${If} ${Errors}
    !insertmacro CONQUERING_EDITOR_INSTALL_FAILURE "无法完整解压新版主程序，旧程序未改动。请检查磁盘空间后重试。"
  ${EndIf}
  !insertmacro CheckIfAppIsRunning "${MAINBINARYNAME}.exe" "${PRODUCTNAME}"
  ${If} ${FileExists} "$CETargetExecutable"
    ClearErrors
    CreateDirectory "$INSTDIR\.conquering-editor-update-backup"
    ${If} ${Errors}
      !insertmacro CONQUERING_EDITOR_INSTALL_FAILURE "无法创建更新备份目录，旧主程序未改动：$INSTDIR"
    ${EndIf}
    ClearErrors
    GetTempFileName $R7 "$INSTDIR\.conquering-editor-update-backup"
    ${If} ${Errors}
      !insertmacro CONQUERING_EDITOR_INSTALL_FAILURE "无法预留旧主程序备份路径，更新已停止。"
    ${EndIf}
    ClearErrors
    Delete "$R7"
    ${If} ${Errors}
      !insertmacro CONQUERING_EDITOR_INSTALL_FAILURE "无法准备旧主程序备份文件，更新已停止。"
    ${EndIf}

    StrCpy $R6 0
    ${Do}
      ClearErrors
      Rename "$CETargetExecutable" "$R7"
      ${IfNot} ${Errors}
        StrCpy $CEPreviousExecutable "$R7"
        DetailPrint "已保留旧主程序：$CEPreviousExecutable"
        ${ExitDo}
      ${EndIf}
      IntOp $R6 $R6 + 1
      ${If} $R6 >= 30
        !insertmacro CONQUERING_EDITOR_INSTALL_FAILURE "无法保留式替换旧主程序：$CETargetExecutable。旧文件未改动，请检查文件权限或占用后重试。"
      ${EndIf}
      Sleep 100
    ${Loop}
  ${EndIf}
!macroend

Function ConqueringEditorRestoreExecutable
  ${If} $CEPreviousExecutable != ""
  ${AndIf} ${FileExists} "$CEPreviousExecutable"
    ClearErrors
    Delete "$CETargetExecutable"
    ClearErrors
    Rename "$CEPreviousExecutable" "$CETargetExecutable"
    ${If} ${Errors}
      DetailPrint "安装未完成，旧主程序仍保留在：$CEPreviousExecutable"
      ${IfNot} ${Silent}
        MessageBox MB_ICONSTOP|MB_OK "安装未完成，旧主程序仍保留在：$CEPreviousExecutable。请勿删除此文件。"
      ${EndIf}
    ${Else}
      StrCpy $CEPreviousExecutable ""
      ${If} $CEPreviousDisplayVersion != ""
        WriteRegStr SHCTX "$CEUninstallRegistryKey" "DisplayVersion" "$CEPreviousDisplayVersion"
      ${EndIf}
      DetailPrint "安装未完成，已恢复旧主程序。"
    ${EndIf}
  ${EndIf}
FunctionEnd

Function .onInstFailed
  Call ConqueringEditorRestoreExecutable
FunctionEnd

Function .onGUIEnd
  Call ConqueringEditorRestoreExecutable
  ${If} $CEInstallCompleted = 1

    Call ConqueringEditorRenameDesktopShortcut
  ${EndIf}
  ${If} $CEInstallerMutex != ""
    System::Call 'kernel32::ReleaseMutex(p $CEInstallerMutex)'
    System::Call 'kernel32::CloseHandle(p $CEInstallerMutex)'
  ${EndIf}
FunctionEnd

!macro NSIS_HOOK_PREINSTALL
  System::Call 'kernel32::CreateMutexW(p 0, i 0, w "Local\ConqueringEditor-Installer") p .r0'
  ${If} $0 = 0
    !insertmacro CONQUERING_EDITOR_INSTALL_FAILURE "无法创建安装互斥，请稍后重试。"
  ${EndIf}
  System::Call 'kernel32::WaitForSingleObject(p r0, i 5000) i .r1'
  ${If} $1 != 0
  ${AndIf} $1 != 128
    System::Call 'kernel32::CloseHandle(p r0)'
    !insertmacro CONQUERING_EDITOR_INSTALL_FAILURE "已有安装或清理任务正在运行，请等待完成后重试。"
  ${EndIf}
  StrCpy $CEInstallerMutex $0
  StrCpy $CEUninstallRegistryKey "${UNINSTKEY}"
  ReadRegStr $CEPreviousDisplayVersion SHCTX "${UNINSTKEY}" "DisplayVersion"
  ReadRegStr $CEPreviousInstallDirectory SHCTX "${MANUPRODUCTKEY}" ""
  ClearErrors
  CreateDirectory "$INSTDIR"
  ${If} ${Errors}
    !insertmacro CONQUERING_EDITOR_INSTALL_FAILURE "无法创建安装目录：$INSTDIR"
  ${EndIf}

  ClearErrors
  GetTempFileName $R7 "$INSTDIR"
  ${If} ${Errors}
    !insertmacro CONQUERING_EDITOR_INSTALL_FAILURE "安装目录不可写：$INSTDIR"
  ${EndIf}
  ${If} $R7 == ""
    !insertmacro CONQUERING_EDITOR_INSTALL_FAILURE "无法在安装目录中创建写入探针：$INSTDIR"
  ${EndIf}
  ClearErrors
  Delete "$R7"
  ${If} ${Errors}
    !insertmacro CONQUERING_EDITOR_INSTALL_FAILURE "安装目录中的临时文件无法清理：$INSTDIR"
  ${EndIf}

  ReadRegStr $R8 SHCTX "${MANUPRODUCTKEY}" "DataRoot"
  ${If} $R8 == ""
    ReadRegStr $R8 SHCTX "${MANUPRODUCTKEY}" ""
    ${If} $R8 != ""
      StrCpy $R8 "$R8\user-data"
    ${EndIf}
  ${EndIf}

  ${If} $R8 != ""
  ${AndIf} $R8 != "$INSTDIR\user-data"
    CreateDirectory "$INSTDIR"
    ClearErrors
    FileOpen $R9 "$INSTDIR\.conquering-editor-previous-data-root" w
    ${If} ${Errors}
      !insertmacro CONQUERING_EDITOR_INSTALL_FAILURE "无法在新安装目录中记录旧数据位置：$INSTDIR"
    ${EndIf}
    FileWriteUTF16LE /BOM $R9 "$R8"
    ${If} ${Errors}
      FileClose $R9
      Delete "$INSTDIR\.conquering-editor-previous-data-root"
      !insertmacro CONQUERING_EDITOR_INSTALL_FAILURE "无法写入旧数据迁移标记：$INSTDIR"
    ${EndIf}
    FileClose $R9
  ${EndIf}
  !insertmacro CONQUERING_EDITOR_RELEASE_EXECUTABLE
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ${IfNot} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
    !insertmacro CONQUERING_EDITOR_INSTALL_FAILURE "安装未生成主程序：$INSTDIR\${MAINBINARYNAME}.exe"
  ${EndIf}
  ${IfNot} ${FileExists} "$INSTDIR\uninstall.exe"
    !insertmacro CONQUERING_EDITOR_INSTALL_FAILURE "安装未生成卸载程序：$INSTDIR\uninstall.exe"
  ${EndIf}

  nsExec::ExecToStack '"$SYSDIR\fc.exe" /B "$PLUGINSDIR\conquering-editor-new.exe" "$CETargetExecutable"'
  Pop $0
  Pop $1
  ${If} $0 != 0
    !insertmacro CONQUERING_EDITOR_INSTALL_FAILURE "新版主程序完整性校验失败，安装未完成。将尝试恢复旧主程序。"
  ${EndIf}
  ClearErrors
  WriteRegStr SHCTX "${MANUPRODUCTKEY}" "DataRoot" "$INSTDIR\user-data"
  ${If} ${Errors}
    !insertmacro CONQUERING_EDITOR_INSTALL_FAILURE "无法保存安装后的用户数据位置，安装未完成。"
  ${EndIf}
  StrCpy $CEPreviousExecutable ""
  !insertmacro CONQUERING_EDITOR_REPAIR_SHORTCUT "$DESKTOP\${PRODUCTNAME}.lnk"
  !insertmacro CONQUERING_EDITOR_REPAIR_SHORTCUT "$DESKTOP\${CE_DESKTOP_SHORTCUT}.lnk"
  !insertmacro CONQUERING_EDITOR_REPAIR_SHORTCUT "$SMPROGRAMS\${PRODUCTNAME}.lnk"
  !if "${STARTMENUFOLDER}" != ""
    !insertmacro CONQUERING_EDITOR_REPAIR_SHORTCUT "$SMPROGRAMS\$AppStartMenuFolder\${PRODUCTNAME}.lnk"
  !endif

  StrCpy $CEInstallCompleted 1
  StrCpy $CEOriginalDesktopShortcut "$DESKTOP\${PRODUCTNAME}.lnk"
  ${If} $NoShortcutMode != 1
    StrCpy $CEAllowShortcutRename 1
  ${EndIf}
  Call ConqueringEditorRenameDesktopShortcut
  nsExec::ExecToStack '"$INSTDIR\${MAINBINARYNAME}.exe" --repair-user-data'
  Pop $0
  Pop $1
  ${If} $0 != 0
    DetailPrint "后台兼容修复已保留原数据及日志，将在启动后继续处理。"
  ${Else}
    DetailPrint "已完成旧版数据兼容检查和素材库迁移。"
  ${EndIf}

  ClearErrors
  Delete "$INSTDIR\.conquering-editor-update-backup\*.tmp"
  ${If} ${Errors}
    DetailPrint "仍被占用的旧主程序副本已保留，将在后续成功安装时清理。"
  ${EndIf}
  RMDir "$INSTDIR\.conquering-editor-update-backup"
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    !insertmacro IsShortcutTarget "$DESKTOP\${CE_DESKTOP_SHORTCUT}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
    Pop $0
    ${If} $0 = 1
      !insertmacro UnpinShortcut "$DESKTOP\${CE_DESKTOP_SHORTCUT}.lnk"
      Delete "$DESKTOP\${CE_DESKTOP_SHORTCUT}.lnk"
    ${EndIf}
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    RMDir /r "$INSTDIR\user-data"
    Delete "$INSTDIR\.conquering-editor-previous-data-root"
    RMDir "$INSTDIR"
  ${EndIf}
!macroend
