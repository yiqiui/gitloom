; GitLoom Windows installer (NSIS 3 / MUI 2).
; The installer is per-user so it works without an elevation prompt. The
; directory page is always available for any user-writable install location,
; and uninstalling never touches user settings in %USERPROFILE%\.gitloom.
Unicode true
SetCompressor /SOLID lzma
RequestExecutionLevel user
ManifestDPIAware true

!define REPO_ROOT "${__FILEDIR__}\..\.."

!ifndef VERSION
  !define VERSION "0.0.0"
!endif
!ifndef VERSION4
  !define VERSION4 "0.0.0.0"
!endif
!ifndef OUTFILE
  !define OUTFILE "dist\gitloom-windows-setup.exe"
!endif
!ifndef EXEFILE
  !define EXEFILE "target\release\gitloom.exe"
!endif
!ifndef ICONFILE
  !define ICONFILE "app\assets\icon.ico"
!endif

; MUI2 uses MUI_ICON/MUI_UNICON while it is being included, so they must be
; defined before the include rather than overridden afterwards.
!define MUI_ICON "${ICONFILE}"
!define MUI_UNICON "${ICONFILE}"

!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "LogicLib.nsh"

!define APP_NAME "GitLoom"
!define APP_KEY "Software\GitLoom"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\GitLoom"
!define APP_PATH_KEY "Software\Microsoft\Windows\CurrentVersion\App Paths\gitloom.exe"

Name "${APP_NAME} ${VERSION}"
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\Programs\GitLoom"
InstallDirRegKey HKCU "${APP_KEY}" "InstallDir"
BrandingText "GitLoom — a native Git workbench"
ShowInstDetails show
ShowUninstDetails show

VIProductVersion "${VERSION4}"
VIAddVersionKey /LANG=0 "ProductName" "GitLoom"
VIAddVersionKey /LANG=0 "FileDescription" "GitLoom installer"
VIAddVersionKey /LANG=0 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=0 "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=0 "CompanyName" "GitLoom"
VIAddVersionKey /LANG=0 "LegalCopyright" "Apache-2.0"

!define MUI_WELCOMEPAGE_TITLE "$(WELCOME_TITLE)"
!define MUI_WELCOMEPAGE_TEXT "$(WELCOME_TEXT)"
!define MUI_DIRECTORYPAGE_TEXT_TOP "$(DIRECTORY_TEXT)"
!define MUI_FINISHPAGE_RUN "$INSTDIR\gitloom.exe"
!define MUI_FINISHPAGE_RUN_TEXT "$(RUN_TEXT)"
!define MUI_FINISHPAGE_LINK "github.com/yiqiui/gitloom"
!define MUI_FINISHPAGE_LINK_LOCATION "https://github.com/yiqiui/gitloom"

; Language IDs are used here so the strings can be declared before MUI_LANGUAGE.
LangString WELCOME_TITLE 1033 "Welcome to GitLoom ${VERSION}"
LangString WELCOME_TITLE 2052 "欢迎安装 GitLoom ${VERSION}"
LangString WELCOME_TEXT 1033 "GitLoom is a fast, native Git workbench for Windows.$\r$\n$\r$\nThis wizard installs GitLoom. You can choose the install directory on the next pages. GitLoom uses the Git command line already installed on this computer."
LangString WELCOME_TEXT 2052 "GitLoom 是一款快速、原生的 Windows Git 工作台。$\r$\n$\r$\n向导将安装 GitLoom，可在后续页面自由选择安装目录。GitLoom 使用本机已安装的 Git 命令行。"
LangString DIRECTORY_TEXT 1033 "GitLoom installs for the current user and does not need administrator rights. Choose any folder you can write to, or click Browse to pick one."
LangString DIRECTORY_TEXT 2052 "GitLoom 为当前用户安装，无需管理员权限。请选择任意有写入权限的文件夹，或点击“浏览”选择目录。"
LangString RUN_TEXT 1033 "Launch GitLoom"
LangString RUN_TEXT 2052 "启动 GitLoom"
LangString SEC_MAIN 1033 "GitLoom (required)"
LangString SEC_MAIN 2052 "GitLoom（必需）"
LangString SEC_DESKTOP 1033 "Desktop shortcut"
LangString SEC_DESKTOP 2052 "创建桌面快捷方式"
LangString DESC_MAIN 1033 "GitLoom, its documentation and the uninstaller."
LangString DESC_MAIN 2052 "GitLoom 主程序、文档与卸载程序。"
LangString DESC_DESKTOP 1033 "Create a GitLoom shortcut on the desktop."
LangString DESC_DESKTOP 2052 "在桌面创建 GitLoom 快捷方式。"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "${REPO_ROOT}\LICENSE"
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "SimpChinese"

!insertmacro GetSize

Section "$(SEC_MAIN)" SEC_MAIN
  SectionIn RO
  SetShellVarContext current
  SetRegView 64
  SetOutPath "$INSTDIR"
  File "${EXEFILE}"
  File "${REPO_ROOT}\LICENSE"
  File "${REPO_ROOT}\README.md"
  File "${REPO_ROOT}\CHANGELOG.md"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  ; Start Menu shortcuts are always installed; the desktop shortcut is optional.
  CreateDirectory "$SMPROGRAMS\GitLoom"
  CreateShortcut "$SMPROGRAMS\GitLoom\GitLoom.lnk" "$INSTDIR\gitloom.exe"
  CreateShortcut "$SMPROGRAMS\GitLoom\Uninstall GitLoom.lnk" "$INSTDIR\uninstall.exe"

  WriteRegStr HKCU "${APP_KEY}" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${APP_PATH_KEY}" "" "$INSTDIR\gitloom.exe"
  WriteRegStr HKCU "${APP_PATH_KEY}" "Path" "$INSTDIR"

  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "GitLoom"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\gitloom.exe,0"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "GitLoom"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "URLInfoAbout" "https://github.com/yiqiui/gitloom"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "EstimatedSize" $0
SectionEnd

Section /o "$(SEC_DESKTOP)" SEC_DESKTOP
  SetShellVarContext current
  CreateShortcut "$DESKTOP\GitLoom.lnk" "$INSTDIR\gitloom.exe"
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SEC_MAIN} "$(DESC_MAIN)"
  !insertmacro MUI_DESCRIPTION_TEXT ${SEC_DESKTOP} "$(DESC_DESKTOP)"
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  SetShellVarContext current
  SetRegView 64
  Delete "$DESKTOP\GitLoom.lnk"
  Delete "$SMPROGRAMS\GitLoom\GitLoom.lnk"
  Delete "$SMPROGRAMS\GitLoom\Uninstall GitLoom.lnk"
  RMDir "$SMPROGRAMS\GitLoom"

  Delete "$INSTDIR\gitloom.exe"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\CHANGELOG.md"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"

  DeleteRegKey HKCU "${UNINSTALL_KEY}"
  DeleteRegKey HKCU "${APP_PATH_KEY}"
  DeleteRegKey HKCU "${APP_KEY}"
SectionEnd
