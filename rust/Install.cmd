@echo off
setlocal
cd /d "%~dp0"
powershell.exe -NoProfile -Command "$ErrorActionPreference='Stop'; $sid=[Security.Principal.WindowsIdentity]::GetCurrent().User.Value; $r=Start-Process -FilePath (Resolve-Path -LiteralPath '.\VpnUsRustService.exe').Path -ArgumentList @('--install',$sid) -Verb RunAs -WindowStyle Hidden -Wait -PassThru; if($r.ExitCode){exit 1}; $exe=Join-Path ([Environment]::GetFolderPath('ProgramFiles')) 'VpnUs Rust\VpnUsRust.exe'; $sc=(New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path ([Environment]::GetFolderPath('Programs')) 'VpnUs Rust.lnk')); $sc.TargetPath=$exe; $sc.WorkingDirectory=Split-Path -Parent $exe; $sc.Save()"
if errorlevel 1 (pause & exit /b 1)
start "" "%ProgramFiles%\VpnUs Rust\VpnUsRust.exe"
