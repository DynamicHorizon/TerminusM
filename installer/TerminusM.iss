#ifndef AppVersion
  #define AppVersion "1.1.0-beta.7"
#endif

[Setup]
AppId={{B4E7F2A1-8C3D-4E91-9A52-7D3F1C08E6B4}}
AppName=TerminusM
AppVersion={#AppVersion}
AppPublisher=DynamicHorizon
AppPublisherURL=https://github.com/DynamicHorizon/TerminusM
AppSupportURL=https://github.com/DynamicHorizon/TerminusM/issues
AppUpdatesURL=https://github.com/DynamicHorizon/TerminusM/releases
DefaultDirName={localappdata}\Programs\TerminusM
PrivilegesRequired=lowest
DisableWelcomePage=no
DisableDirPage=no
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\terminus-m.exe
UninstallDisplayName=TerminusM
LicenseFile=..\LICENSE
WizardStyle=modern
Compression=lzma2/ultra64
SolidCompression=yes
CloseApplications=yes
RestartApplications=no
OutputDir=..\dist
OutputBaseFilename=TerminusM-Setup-x64

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: checkedonce
Name: "startmenuicon"; Description: "Create a Start Menu shortcut"; GroupDescription: "{cm:AdditionalIcons}"; Flags: checkedonce

[Files]
Source: "..\target\release\terminus-m.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\TerminusM"; Filename: "{app}\terminus-m.exe"; Tasks: startmenuicon
Name: "{autodesktop}\TerminusM"; Filename: "{app}\terminus-m.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\terminus-m.exe"; Description: "{cm:LaunchProgram,TerminusM}"; Flags: nowait postinstall skipifsilent
