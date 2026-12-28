@echo off
setlocal
cd /d "%~dp0"
powershell.exe -NoProfile -Command "$ErrorActionPreference='Stop'; $r=Start-Process -FilePath (Resolve-Path -LiteralPath '.\VpnUsRustService.exe').Path -ArgumentList '--uninstall' -Verb RunAs -WindowStyle Hidden -Wait -PassThru; if($r.ExitCode){exit 1}; $p=Join-Path ([Environment]::GetFolderPath('Programs')) 'VpnUs Rust.lnk'; if(Test-Path -LiteralPath $p){Remove-Item -LiteralPath $p}; Remove-ItemProperty -LiteralPath 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name 'VpnUsRust' -ErrorAction SilentlyContinue"
if errorlevel 1 (pause & exit /b 1)
