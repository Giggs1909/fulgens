; Inno Setup 6 script for Fulgens (per-user install, no admin required).
; Build (not done in this repo's CI because ISCC is not installed there):
;   1. cargo build --release
;   2. python packaging\windows\package.py --version 0.3.0-alpha.7
;      (stages the 6 release files into <repo>\dist\fulgens-<version>-windows-x64\)
;   3. iscc packaging\windows\fulgens.iss
; Output: dist\fulgens-<version>-windows-x64-setup.exe
;
; WebView2 note: Fulgens renders with the system Microsoft Edge WebView2 Runtime
; (via wry/webview2-com). Windows 11 and recent Windows 10 ship it; on older
; machines install the Evergreen Runtime, or add a [Files] entry for
; MicrosoftEdgeWebview2Setup.exe and run it from [Run] with a check before launch.

#define MyAppName "Fulgens"
#define MyAppVersion "0.3.0-alpha.7"
#define MyAppPublisher "Giggs1909"
#define MyAppURL "https://github.com/Giggs1909/fulgens"
#define MyAppExeName "fulgens.exe"
; Staging folder created by packaging/windows/package.py (holds only the release files).
#define StageDir "..\..\dist\fulgens-" + MyAppVersion + "-windows-x64"
#define OutDir "..\..\dist"

[Setup]
; Keep this AppId stable across releases so Inno upgrades in place.
AppId={{7E3B5B0C-9C1E-4D1A-8A5E-2F6C4B7D9A10}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}/issues
AppUpdatesURL={#MyAppURL}/releases
DefaultDirName={localappdata}\Programs\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
DisableDirPage=auto
PrivilegesRequired=lowest
ArchitecturesAllowed=x64
ArchitecturesInstallIn64BitMode=x64
OutputDir={#OutDir}
OutputBaseFilename=fulgens-{#MyAppVersion}-windows-x64-setup
SetupIconFile=..\..\assets\fulgens.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
UninstallDisplayName={#MyAppName}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
LicenseFile=..\..\LICENSE

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#StageDir}\*"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
