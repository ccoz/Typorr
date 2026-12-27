#ifndef AppVersion
  #define AppVersion "1.2.0"
#endif
#ifndef SourceExe
  #define SourceExe "..\..\target\x86_64-pc-windows-msvc\release\typorr.exe"
#endif
#ifndef OutputDir
  #define OutputDir "..\..\dist"
#endif
#ifndef OutputName
  #define OutputName "Typorr-v1.2.0-windows-x86_64-setup"
#endif

[Setup]
AppId={{8E2C6D59-4B18-4D9A-9F72-3C8A1E5B7D42}
AppName=Typorr
AppVersion={#AppVersion}
AppVerName=Typorr {#AppVersion}
AppPublisher=ccoz
AppPublisherURL=https://github.com/ccoz/Typorr
AppSupportURL=https://github.com/ccoz/Typorr/issues
DefaultDirName={autopf}\Typorr
DefaultGroupName=Typorr
UsePreviousAppDir=yes
UsePreviousTasks=yes
DirExistsWarning=no
CloseApplications=force
CloseApplicationsFilter=Typorr.exe
RestartApplications=yes
AllowNoIcons=yes
DisableDirPage=no
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
LicenseFile=..\..\LICENSE
SetupIconFile=..\..\assets\Typorr.ico
UninstallDisplayIcon={app}\Typorr.exe
UninstallDisplayName=Typorr
OutputDir={#OutputDir}
OutputBaseFilename={#OutputName}
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
ChangesAssociations=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a &desktop shortcut"; GroupDescription: "Additional shortcuts:"; Flags: checkedonce
Name: "openwith"; Description: "Register Typorr in Windows 'Open With' list for Markdown (.md) files"; GroupDescription: "File associations:"
Name: "contextmenu"; Description: "Add 'Open with Typorr' to right-click menu for .md files"; GroupDescription: "File associations:"

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "Typorr.exe"; Flags: ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Typorr"; Filename: "{app}\Typorr.exe"
Name: "{autodesktop}\Typorr"; Filename: "{app}\Typorr.exe"; Tasks: desktopicon

[Registry]
; Register Typorr.exe application entry & SupportedTypes so Windows "Open With" shows Typorr for Markdown files
Root: HKA; Subkey: "Software\Classes\Applications\Typorr.exe"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "Typorr"; Flags: uninsdeletekey; Tasks: openwith
Root: HKA; Subkey: "Software\Classes\Applications\Typorr.exe\DefaultIcon"; ValueType: string; ValueData: """{app}\Typorr.exe"",0"; Tasks: openwith
Root: HKA; Subkey: "Software\Classes\Applications\Typorr.exe\shell\open\command"; ValueType: string; ValueData: """{app}\Typorr.exe"" ""%1"""; Tasks: openwith
Root: HKA; Subkey: "Software\Classes\Applications\Typorr.exe\SupportedTypes"; ValueType: string; ValueName: ".md"; ValueData: ""; Tasks: openwith
Root: HKA; Subkey: "Software\Classes\Applications\Typorr.exe\SupportedTypes"; ValueType: string; ValueName: ".markdown"; ValueData: ""; Tasks: openwith
Root: HKA; Subkey: "Software\Classes\Applications\Typorr.exe\SupportedTypes"; ValueType: string; ValueName: ".mdown"; ValueData: ""; Tasks: openwith
Root: HKA; Subkey: "Software\Classes\Applications\Typorr.exe\SupportedTypes"; ValueType: string; ValueName: ".mkd"; ValueData: ""; Tasks: openwith
Root: HKA; Subkey: "Software\Classes\Applications\Typorr.exe\SupportedTypes"; ValueType: string; ValueName: ".mdx"; ValueData: ""; Tasks: openwith

; Register Typorr.Markdown ProgID & OpenWithProgids so right-click -> Open With always lists Typorr cleanly
Root: HKA; Subkey: "Software\Classes\Typorr.Markdown"; ValueType: string; ValueData: "Markdown Document"; Flags: uninsdeletekey; Tasks: openwith
Root: HKA; Subkey: "Software\Classes\Typorr.Markdown\DefaultIcon"; ValueType: string; ValueData: """{app}\Typorr.exe"",0"; Tasks: openwith
Root: HKA; Subkey: "Software\Classes\Typorr.Markdown\shell\open\command"; ValueType: string; ValueData: """{app}\Typorr.exe"" ""%1"""; Tasks: openwith

Root: HKA; Subkey: "Software\Classes\.md\OpenWithProgids"; ValueType: string; ValueName: "Typorr.Markdown"; ValueData: ""; Flags: uninsdeletevalue; Tasks: openwith
Root: HKA; Subkey: "Software\Classes\.markdown\OpenWithProgids"; ValueType: string; ValueName: "Typorr.Markdown"; ValueData: ""; Flags: uninsdeletevalue; Tasks: openwith
Root: HKA; Subkey: "Software\Classes\.mdown\OpenWithProgids"; ValueType: string; ValueName: "Typorr.Markdown"; ValueData: ""; Flags: uninsdeletevalue; Tasks: openwith
Root: HKA; Subkey: "Software\Classes\.mkd\OpenWithProgids"; ValueType: string; ValueName: "Typorr.Markdown"; ValueData: ""; Flags: uninsdeletevalue; Tasks: openwith
Root: HKA; Subkey: "Software\Classes\.mdx\OpenWithProgids"; ValueType: string; ValueName: "Typorr.Markdown"; ValueData: ""; Flags: uninsdeletevalue; Tasks: openwith

; Direct right-click context menu entry "Open with Typorr" for .md and .markdown files
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.md\shell\OpenWithTyporr"; ValueType: string; ValueData: "Open with Typorr"; Flags: uninsdeletekey; Tasks: contextmenu
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.md\shell\OpenWithTyporr"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\Typorr.exe"",0"; Tasks: contextmenu
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.md\shell\OpenWithTyporr\command"; ValueType: string; ValueData: """{app}\Typorr.exe"" ""%1"""; Tasks: contextmenu

Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.markdown\shell\OpenWithTyporr"; ValueType: string; ValueData: "Open with Typorr"; Flags: uninsdeletekey; Tasks: contextmenu
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.markdown\shell\OpenWithTyporr"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\Typorr.exe"",0"; Tasks: contextmenu
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.markdown\shell\OpenWithTyporr\command"; ValueType: string; ValueData: """{app}\Typorr.exe"" ""%1"""; Tasks: contextmenu

[Run]
Filename: "{app}\Typorr.exe"; Description: "Launch Typorr"; Flags: nowait postinstall skipifsilent

[Code]
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  ResultCode: Integer;
begin
  // Terminate any running Typorr.exe instance cleanly so in-place overwrite upgrades
  // never fail with file-in-use errors while preserving user preferences in %APPDATA%\typorr.
  if Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM Typorr.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode) then
  begin
    if ResultCode = 0 then
      Sleep(250);
  end;
  Result := '';
end;
