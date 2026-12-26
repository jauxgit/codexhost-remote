[Setup]
AppId={{1289BC4F-FE37-47A1-93F3-68F47BDD6F60}
AppName=CodexHost Remote
AppVersion={#ProductVersion}
AppPublisher=codexhost
DefaultDirName={localappdata}\Programs\CodexHost Remote
DefaultGroupName=CodexHost Remote
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir={#OutputDir}
OutputBaseFilename={#OutputBaseFilename}
Compression=lzma
SolidCompression=yes
WizardStyle=modern
WizardImageFile=wizard-banner.bmp
WizardSmallImageFile=wizard-small.bmp
WizardImageStretch=yes
UninstallDisplayName=CodexHost Remote
SetupIconFile=..\..\..\crates\launcher\assets\codexhost.ico
UninstallDisplayIcon={app}\codexhost-remote.exe

#if Architecture == "x64"
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
#else
ArchitecturesAllowed=arm64
ArchitecturesInstallIn64BitMode=arm64
#endif

[Files]
Source: "{#BinaryPath}"; DestDir: "{app}"; DestName: "codexhost-remote.exe"; Flags: ignoreversion

[Icons]
Name: "{userdesktop}\CodexHost Remote"; Filename: "{app}\codexhost-remote.exe"; WorkingDir: "{app}"
Name: "{userprograms}\CodexHost Remote"; Filename: "{app}\codexhost-remote.exe"; WorkingDir: "{app}"; AppUserModelID: "com.codexhost.remote"

[Dirs]
Name: "{app}"

[UninstallDelete]
Type: filesandordirs; Name: "{app}"
