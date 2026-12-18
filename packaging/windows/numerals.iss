; Inno Setup script for the Numerals Windows installer: the app into Program Files and the CLAP
; plugin into Common Files\CLAP, each a component the user can untick.
;
; Build (from the repository root) with:
;   iscc /DAppVersion=0.1.0 /DStage=dist\stage /DOutDir=dist packaging\windows\numerals.iss
; Stage must hold numerals.exe and Numerals.clap (and LICENSE, if there is one).

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif

; VersionInfoVersion takes numbers only, so drop a pre-release suffix such as -beta.1.
#if Pos("-", AppVersion) > 0
  #define NumericVersion Copy(AppVersion, 1, Pos("-", AppVersion) - 1)
#else
  #define NumericVersion AppVersion
#endif
#ifndef Stage
  #define Stage "..\..\dist\stage"
#endif
#ifndef OutDir
  #define OutDir "..\..\dist"
#endif

[Setup]
; Never change AppId: Windows uses it to find the installed copy to upgrade or remove.
AppId={{CE99E97A-0907-4EA8-8F65-EB6CB60EDE6D}
AppName=Numerals
AppVersion={#AppVersion}
AppVerName=Numerals {#AppVersion}
AppPublisher=Numerals contributors
AppPublisherURL=https://github.com/nikkomiu/numerals
AppSupportURL=https://github.com/nikkomiu/numerals/issues
AppUpdatesURL=https://github.com/nikkomiu/numerals/releases
AppCopyright=Copyright (C) the Numerals contributors. GPL-3.0-or-later.
VersionInfoVersion={#NumericVersion}
DefaultDirName={autopf}\Numerals
DefaultGroupName=Numerals
DisableProgramGroupPage=yes
; The plugin goes to Common Files, which needs administrator rights.
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
SetupIconFile=..\icons\numerals.ico
UninstallDisplayIcon={app}\numerals.exe
UninstallDisplayName=Numerals
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
OutputDir={#OutDir}
OutputBaseFilename=Numerals-{#AppVersion}-windows-x86_64-setup
#if FileExists(AddBackslash(Stage) + "LICENSE")
LicenseFile={#Stage}\LICENSE
#endif

[Types]
Name: "full"; Description: "App and plugin"
Name: "app"; Description: "App only"
Name: "plugin"; Description: "Plugin only"
Name: "custom"; Description: "Custom"; Flags: iscustom

[Components]
Name: "app"; Description: "Numerals app"; Types: full app custom
Name: "clap"; Description: "CLAP plugin (Common Files\CLAP)"; Types: full plugin custom

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Components: app; Flags: unchecked

[Files]
Source: "{#Stage}\numerals.exe"; DestDir: "{app}"; Components: app; Flags: ignoreversion
Source: "{#Stage}\Numerals.clap"; DestDir: "{commoncf64}\CLAP"; Components: clap; Flags: ignoreversion
#if FileExists(AddBackslash(Stage) + "LICENSE")
Source: "{#Stage}\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
#endif

[Icons]
Name: "{group}\Numerals"; Filename: "{app}\numerals.exe"; Components: app
Name: "{autodesktop}\Numerals"; Filename: "{app}\numerals.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\numerals.exe"; Description: "{cm:LaunchProgram,Numerals}"; Components: app; Flags: nowait postinstall skipifsilent
