[Setup]
AppId=Box-Hibi.Nextbox.PlaybackTest
AppName=Nextbox Prueba
AppVersion=0.21.1-rc.3
AppPublisher=Box-Hibi
DefaultDirName={localappdata}\Programs\Nextbox Prueba
DisableDirPage=yes
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..
OutputBaseFilename=Nextbox-Setup
SetupIconFile=..\assets\nextbox.ico
UninstallDisplayIcon={app}\Nextbox.exe
WizardStyle=modern
Compression=lzma2/fast
SolidCompression=yes
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"

[Files]
Source: "..\dist\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autodesktop}\Nextbox Prueba"; Filename: "{app}\Nextbox.exe"; WorkingDir: "{app}"
Name: "{autoprograms}\Nextbox Prueba"; Filename: "{app}\Nextbox.exe"; WorkingDir: "{app}"

[Run]
Filename: "{app}\Nextbox.exe"; Description: "Abrir Nextbox"; Flags: nowait postinstall skipifsilent
