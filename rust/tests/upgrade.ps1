# Run on a disposable GitHub-hosted Windows image only. Never use a user's VPN.
param([ValidateSet('x64','arm64')][string]$Arch)
$ErrorActionPreference='Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {throw 'Requires a disposable hosted runner'}
if ((Get-Service -Name VpnUs,VpnUsRust -ErrorAction SilentlyContinue) -or (Test-Path "$env:ProgramData\VpnUs")) {throw 'Expected a clean Windows image'}
$build = (Resolve-Path "$PSScriptRoot\..\dist").Path
$version=(Get-Content "$PSScriptRoot\..\Cargo.toml" | Where-Object {$_ -match '^version = "'}) -replace '^version = "(.*)"$','$1'
$installer=Join-Path $build "VpnUs-Setup-$version-$Arch.exe"
$legacy="VpnUs-Setup-1.1.4-$Arch.exe"
$old=Join-Path $env:RUNNER_TEMP $legacy
$sha=if($Arch -eq 'arm64'){'7090bf96c62363c8487101bb4dff5d230f4549af05fd4287f4ff0e6fbcb5a244'}else{'e1f6a0ab9ab919397ee4b42c2375fc69aa5a1634483f9ed820a2a70988ee9296'}
Invoke-WebRequest -Uri "https://github.com/Darber155/vpnus_desktop/releases/download/v1.1.4/$legacy" -OutFile $old
if ((Get-FileHash $old).Hash -ne $sha){throw 'Legacy installer hash mismatch'}
function Invoke-VpnUsFixture([string]$Path,[string]$Arguments) {
    $proc=Start-Process -FilePath $Path -ArgumentList $Arguments -WindowStyle Hidden -PassThru
    if(!$proc.WaitForExit(150000)) {throw "Timeout running $Path"}
    if($proc.ExitCode -ne 0){throw "$Path exit $($proc.ExitCode)"}
}
$flags='/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CLOSEAPPLICATIONS'
Invoke-VpnUsFixture $old $flags
Start-Sleep -Seconds 4
$client=Join-Path $env:ProgramFiles 'VpnUs\VpnUs.exe'
if(!(Test-Path $client) -or (Get-Service VpnUs).Status -ne 'Running'){throw 'Legacy service failed'}
Write-Output '1.1.4 installed'
# Simulate the updater releasing VpnUs.exe 1.5 s after spawning the installer.
$oldUi=Get-Process VpnUs -ErrorAction SilentlyContinue | Where-Object Path -eq $client
$before=Join-Path $env:ProgramData 'VpnUs\settings.json'
@{tunMtu=1400;mode='global';autoConnect=$false;localProxyPort=2079;subscriptionUrl=''} |ConvertTo-Json |Set-Content -LiteralPath $before -Encoding utf8
$log=Join-Path $env:RUNNER_TEMP 'vpnus-install.log'
try {
    $p=Start-Process -FilePath $installer -ArgumentList ($flags+' /LOG="'+$log+'"') -PassThru -WindowStyle Hidden
    Start-Sleep -Milliseconds 1500
    if ($oldUi) {$oldUi | Stop-Process -ErrorAction SilentlyContinue}
    if (!$p.WaitForExit(120000) -or $p.ExitCode -ne 0) {throw "Setup failed $($p.ExitCode)"}
    Start-Sleep -Seconds 4
    $svc=Get-Service VpnUsRust
    $oldSvc=Get-Service VpnUs
    if($svc.Status -ne 'Running' -or $oldSvc.Status -ne 'Stopped' -or $oldSvc.StartType -ne 'Manual'){throw 'Service handoff failed'}
    if ((Get-Item $client).VersionInfo.ProductVersion -ne $version){throw 'Client was not replaced'}
    if ((Get-FileHash $client).Hash -ne (Get-FileHash "$build\VpnUs-Rust-$version-win-$Arch\VpnUsRust.exe").Hash){throw 'Wrong executable'}
    $file=Join-Path $env:ProgramFiles 'VpnUs Rust\state\profile.json'
    if ((Get-Content $file -Raw|ConvertFrom-Json).settings.localProxyPort -ne 2079 -or !(Test-Path $before)){throw 'Migration failed'}
    Invoke-VpnUsFixture $client '--check-service'
    $newUi=Get-Process VpnUs -ErrorAction SilentlyContinue |Where-Object Path -eq $client
    if(!$newUi){throw 'UI did not restart'}
    Write-Output 'Client version, original profile, service handoff, IPC, migration and relaunch OK'
    $newUi |Stop-Process
    Invoke-VpnUsFixture $client '--self-test'
    Invoke-VpnUsFixture $installer ($flags+' /NOLAUNCH=1')
    if((Get-Service VpnUsRust).Status -ne 'Running'){throw 'Repair failed'}
    $uninstaller=Get-ChildItem (Split-Path -Parent $client) -Filter 'unins*.exe' | Select-Object -First 1
    Invoke-VpnUsFixture $uninstaller.FullName '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART'
    Start-Sleep -Seconds 2
    if((Get-Service VpnUsRust -ErrorAction SilentlyContinue) -or !(Test-Path $file) -or !(Test-Path $before)){throw 'Uninstall failed'}
    Write-Output 'Repair and uninstall preserved both settings files'
} catch {
    if(Test-Path $log){Get-Content $log -Tail 50}
    Get-Service VpnUs,VpnUsRust -ErrorAction SilentlyContinue | Format-Table Name,StartType,Status
    throw
}
