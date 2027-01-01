; GitLoom Windows installer (Inno Setup 6, Unicode).
; Per-user install ({localappdata}\Programs\GitLoom by default) so no admin
; prompt is required; the user can pick any directory on the Directory page.
; Uninstalling never touches user settings in %USERPROFILE%\.gitloom.

#ifndef MyAppVersion
  #define MyAppVersion "0.3.3"
#endif
#ifndef MyAppOutDir
  #define MyAppOutDir SourcePath + "..\..\dist"
#endif
#ifndef MyAppOutputBaseFilename
  #define MyAppOutputBaseFilename "gitloom-windows-setup"
#endif
#ifndef MyAppExe
  #define MyAppExe SourcePath + "..\..\target\release\gitloom.exe"
#endif

[Setup]
AppId={{B7E4A12C-9F38-4D61-9E4C-2F6A1B8D3E01}
AppName=GitLoom
AppVersion={#MyAppVersion}
AppPublisher=GitLoom
AppPublisherURL=https://github.com/yiqiui/gitloom
AppSupportURL=https://github.com/yiqiui/gitloom/issues
AppUpdatesURL=https://github.com/yiqiui/gitloom/releases
DefaultDirName={localappdata}\Programs\GitLoom
DefaultGroupName=GitLoom
DisableDirPage=no
AlwaysShowDirOnReadyPage=yes
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ShowLanguageDialog=no
UninstallDisplayIcon={app}\gitloom.exe
OutputBaseFilename={#MyAppOutputBaseFilename}
OutputDir={#MyAppOutDir}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
SetupIconFile={#SourcePath}..\..\app\assets\icon.ico
LicenseFile={#SourcePath}..\..\LICENSE
ArchitecturesAllowed=x64
ArchitecturesInstallIn64BitMode=x64

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "chinesesimplified"; MessagesFile: "{#SourcePath}ChineseSimplified.isl"

[CustomMessages]
english.LaunchApp=Launch GitLoom
chinesesimplified.LaunchApp=启动 GitLoom
english.DesktopIconTask=Create a desktop shortcut
chinesesimplified.DesktopIconTask=创建桌面快捷方式

[Tasks]
Name: "desktopicon"; Description: "{cm:DesktopIconTask}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#MyAppExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourcePath}..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourcePath}..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourcePath}..\..\CHANGELOG.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\GitLoom"; Filename: "{app}\gitloom.exe"
Name: "{group}\Uninstall GitLoom"; Filename: "{uninstallexe}"
Name: "{autodesktop}\GitLoom"; Filename: "{app}\gitloom.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\gitloom.exe"; Description: "{cm:LaunchApp}"; Flags: postinstall nowait skipifsilent unchecked

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\gitloom.exe"; ValueType: string; ValueName: ""; ValueData: "{app}\gitloom.exe"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\gitloom.exe"; ValueType: string; ValueName: "Path"; ValueData: "{app}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\GitLoom"; ValueType: string; ValueName: "InstallDir"; ValueData: "{app}"; Flags: uninsdeletekey
