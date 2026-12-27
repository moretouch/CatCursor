#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif

[Setup]
AppId={{9D8F7312-18C3-4D2A-A270-3E326BC9F984}
AppName=猫猫光标
AppVersion={#AppVersion}
AppPublisher=CatCursor
DefaultDirName={localappdata}\Programs\CatCursor
DefaultGroupName=猫猫光标
UninstallDisplayName=猫猫光标
UninstallDisplayIcon={app}\CatCursor.exe
LicenseFile=..\LICENSE
OutputDir=..\dist
OutputBaseFilename=CatCursor-{#AppVersion}-Windows-x64-Setup
SetupIconFile=..\assets\AppIcon.ico
WizardStyle=modern
PrivilegesRequired=lowest
ArchitecturesAllowed=x64
ArchitecturesInstallIn64BitMode=x64
Compression=lzma2
SolidCompression=yes

#if FileExists(AddBackslash(CompilerPath) + "Languages\ChineseSimplified.isl")
[Languages]
Name: "chinesesimplified"; MessagesFile: "compiler:Languages\ChineseSimplified.isl"
#endif

[Tasks]
Name: "desktopicon"; Description: "创建桌面快捷方式"; GroupDescription: "附加选项："; Flags: unchecked

[Files]
Source: "..\target\x86_64-pc-windows-msvc\release\CatCursor.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\猫猫光标"; Filename: "{app}\CatCursor.exe"
Name: "{autodesktop}\猫猫光标"; Filename: "{app}\CatCursor.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\CatCursor.exe"; Description: "启动猫猫光标"; Flags: postinstall nowait skipifsilent

[Code]
procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Command: String;
begin
  if (Step = usUninstall) and RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'CatCursor', Command) then
    if CompareText(Command, '"' + ExpandConstant('{app}\CatCursor.exe') + '"') = 0 then
      RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'CatCursor');
end;
