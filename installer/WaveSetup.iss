; Wave Media Converter — Windows 10 & 11 Installer Script (Inno Setup 6)

#define MyAppName "Wave"
#define MyAppVersion "0.1.0"
#define MyAppPublisher "Wave"
#define MyAppExeName "wave.exe"

[Setup]
AppId={{8D6B4F9A-3C2A-4D1B-9F7E-2A4E6C1F9012}}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} Media Converter {#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
AllowNoIcons=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
SetupIconFile=..\crates\wave-ui\assets\wave_logo.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
WizardStyle=modern
Compression=lzma2/fast
SolidCompression=yes
OutputDir=..\dist
OutputBaseFilename=WaveSetup-{#MyAppVersion}
DisableWelcomePage=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\target\release\wave.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\crates\wave-ui\assets\wave_logo.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "staging\ffmpeg.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "staging\ffprobe.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\wave_logo.ico"; Comment: "Universal Media Converter & Audio Unpacker"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\wave_logo.ico"; Tasks: desktopicon; Comment: "Universal Media Converter & Audio Unpacker"
Name: "{autoprograms}\Uninstall {#MyAppName}"; Filename: "{uninstallexe}"

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
