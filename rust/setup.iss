; Use the Inno application ID and VpnUs.exe from the original installer.
[Setup]
AppId={{9F2A1C64-4E7B-4C58-9E2D-7D5C31B6A901}
AppName=VpnUs
AppVersion={#AppVersion}
AppVerName=VpnUs {#AppVersion}
VersionInfoVersion={#AppVersion}.0
AppPublisher=Darber155
AppPublisherURL=https://github.com/Darber155/vpnus_desktop
AppUpdatesURL=https://github.com/Darber155/vpnus_desktop/releases
DefaultDirName={autopf}\VpnUs
DefaultGroupName=VpnUs
DisableDirPage=auto
DisableProgramGroupPage=yes
PrivilegesRequired=admin
UsedUserAreasWarning=no
OutputDir=dist
OutputBaseFilename=VpnUs-Setup-{#AppVersion}-{#Arch}
SetupIconFile=icon.ico
UninstallDisplayIcon={app}\VpnUs.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
RestartApplications=no
#if Arch == "arm64"
ArchitecturesAllowed=arm64
ArchitecturesInstallIn64BitMode=arm64
#else
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
#endif

[Languages]
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "{#SourceDir}\VpnUsRust.exe"; DestDir: "{app}"; DestName: "VpnUs.exe"; Flags: ignoreversion
Source: "{#SourceDir}\THIRD-PARTY-NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\VpnUsRustService.exe"; DestDir: "{app}"; Flags: ignoreversion; AfterInstall: RegisterService

[Icons]
Name: "{group}\VpnUs"; Filename: "{app}\VpnUs.exe"
Name: "{group}\{cm:UninstallProgram,VpnUs}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\VpnUs"; Filename: "{app}\VpnUs.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "VpnUs"; Flags: uninsdeletevalue

[Run]
Filename: "{app}\VpnUs.exe"; Description: "{cm:LaunchProgram,VpnUs}"; Flags: nowait postinstall skipifsilent runasoriginaluser
Filename: "{app}\VpnUs.exe"; Flags: nowait runasoriginaluser; Check: ShouldRelaunch

[UninstallRun]
Filename: "{app}\VpnUsRustService.exe"; Parameters: "--uninstall"; Flags: runhidden waituntilterminated; RunOnceId: "VpnUsStopRustService"

[Code]
function ShouldRelaunch: Boolean;
begin
  Result := WizardSilent and (ExpandConstant('{param:NOLAUNCH|0}') <> '1');
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  { The 1.x updater exits 1500 ms after launching Setup. }
  if WizardSilent then Sleep(2500);
end;

procedure RegisterService;
var
  Code: Integer;
begin
  if not Exec(ExpandConstant('{app}\VpnUsRustService.exe'), '--upgrade', ExpandConstant('{app}'), SW_HIDE, ewWaitUntilTerminated, Code) or (Code <> 0) then
    RaiseException('VpnUs could not register the Windows service (' + IntToStr(Code) + '). Close VpnUs Rust and retry as administrator.');
end;
