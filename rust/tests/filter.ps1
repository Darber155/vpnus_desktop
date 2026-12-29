# Only the disposable upgrade fixture has permission to install the test driver.
param([ValidateSet('x64','arm64')][string]$Arch)
$ErrorActionPreference='Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or $env:VPNUS_TEST_FILTER -ne '1') { throw 'Requires disposable hosted runner' }
if (Get-Service ProxiFyreService -ErrorAction SilentlyContinue) { throw 'Unexpected ProxiFyre service' }
$file="ProxiFyre-2.13.1-win-$Arch-setup.exe"
$installer=Join-Path $env:RUNNER_TEMP $file
$hash=if ($Arch -eq 'arm64') {
    '643503b9356bef7139151e144df90b55360b4ae206363bc74039fae74e0969df'
} else {
    '95e27f766e74686f3787760a3e668534f399dba19e3db8e1375aaa8a3ba99c7b'
}
Invoke-WebRequest -Uri "https://github.com/wiresock/proxifyre/releases/download/v2.13.1/$file" -OutFile $installer
if ((Get-FileHash $installer).Hash -ne $hash) { throw 'ProxiFyre hash mismatch' }
$log=Join-Path $env:RUNNER_TEMP 'vpnus-driver-install.log'
$proc=Start-Process -FilePath $installer -ArgumentList ('/install /quiet /norestart /log "'+$log+'"') -PassThru -WindowStyle Hidden
if (!$proc.WaitForExit(240000) -or $proc.ExitCode -ne 0) {
    if (Test-Path $log) { Get-Content $log | Select-String 'Error 0x|Exit code:' | Select-Object -Last 8 }
    throw "Filter installer failed ($($proc.ExitCode))"
}
cargo test --release --locked --test no_tun installed_filter -- --ignored --nocapture
if ($LASTEXITCODE) {throw 'App filter service regression'}
if ((Get-Service ProxiFyreService).Status -ne 'Stopped' -or (Test-Path "$env:ProgramFiles\ProxiFyre\app-config.json")) {throw 'Filter still active'}
if (Get-NetRoute -InterfaceAlias 'VpnUsRust' -ErrorAction SilentlyContinue) {throw 'Unexpected TUN route'}
Write-Output 'ProxiFyre start, allowlist replacement, cleanup and no TUN verified'
