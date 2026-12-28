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
$cpu=if ($Arch -eq 'arm64') {'arm64'} else {'amd64'}
$coreHash=if ($Arch -eq 'arm64') {'2BB467039310452380958B821983D5BB4F78FB70A2583914E4BEA8B011582B64'}else{'C2D8BFFF918755808781DFDEEB8581B6C91EB3A243D9A7B55483CFC0C0684D32'}
$archive=Join-Path $env:RUNNER_TEMP 'core-1142.zip'
Invoke-WebRequest -Uri "https://github.com/SagerNet/sing-box/releases/download/v1.14.2/sing-box-1.14.2-windows-$cpu.zip" -OutFile $archive
if ((Get-FileHash $archive).Hash -ne $coreHash){throw 'Core fixture hash mismatch'}
Expand-Archive -LiteralPath $archive -DestinationPath "$env:RUNNER_TEMP\core-test"
$coreDir=Join-Path $env:ProgramData 'VpnUs\core'
New-Item -ItemType Directory -Force -Path $coreDir | Out-Null
Get-ChildItem "$env:RUNNER_TEMP\core-test" -Recurse -File | Where-Object Name -in 'sing-box.exe','libcronet.dll' | Copy-Item -Destination $coreDir -Force
$listener=[Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback,0)
$listener.Start()
$incoming=$listener.AcceptTcpClientAsync()
$url="http://127.0.0.1:$($listener.LocalEndpoint.Port)/test"
@{tunMtu=1400;mode='global';autoConnect=$false;localProxyPort=2079;subscriptionUrl=$url} |ConvertTo-Json |Set-Content -LiteralPath $before -Encoding utf8
$log=Join-Path $env:RUNNER_TEMP 'vpnus-install.log'
try {
    $p=Start-Process -FilePath $installer -ArgumentList ($flags+' /LOG="'+$log+'"') -PassThru -WindowStyle Hidden
    Start-Sleep -Milliseconds 1500
    if ($oldUi) {$oldUi | Stop-Process -ErrorAction SilentlyContinue}
    if (!$p.WaitForExit(120000) -or $p.ExitCode -ne 0) {throw "Setup failed $($p.ExitCode)"}
    if (!$incoming.Wait(30000)){throw 'No subscription request after upgrade'}
    $connection=$incoming.Result
    $stream=$connection.GetStream()
    $stream.ReadTimeout=10000
    $buf=New-Object byte[] 8192
    $len=$stream.Read($buf,0,$buf.Length)
    if(![Text.Encoding]::ASCII.GetString($buf,0,$len).Contains('GET /test ')){throw 'Subscription URL changed'}
    $body='trojan://demo@127.0.0.1:1#Upgrade'
    $crlf=[Environment]::NewLine
    $response=[Text.Encoding]::ASCII.GetBytes("HTTP/1.1 200 OK"+$crlf+"Content-Length: "+$body.Length+$crlf+"Connection: close"+$crlf+$crlf+$body)
    $stream.Write($response,0,$response.Length)
    $connection.Dispose()
    $listener.Stop()
    Start-Sleep -Seconds 4
    $svc=Get-Service VpnUsRust
    $oldSvc=Get-Service VpnUs
    if($svc.Status -ne 'Running' -or $oldSvc.Status -ne 'Stopped' -or $oldSvc.StartType -ne 'Manual'){throw 'Service handoff failed'}
    if ((Get-Item $client).VersionInfo.ProductVersion -ne $version){throw 'Client was not replaced'}
    if ((Get-FileHash $client).Hash -ne (Get-FileHash "$build\VpnUs-Rust-$version-win-$Arch\VpnUsRust.exe").Hash){throw 'Wrong executable'}
    $file=Join-Path $env:ProgramFiles 'VpnUs Rust\state\profile.json'
    $profile=Get-Content $file -Raw|ConvertFrom-Json
    if($profile.nodes[0].name -ne 'Upgrade' -or $profile.settings.subscriptionUrl -ne $url){throw 'Subscription migration failed'}
    $migrated=Join-Path (Split-Path -Parent $file) 'core-1.14.2\sing-box.exe'
    if((Get-FileHash $migrated).Hash -ne (Get-FileHash "$coreDir\sing-box.exe").Hash){throw 'Core migration failed'}
    Write-Output 'Legacy subscription and verified core migration OK'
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

    # Reinstall the previous public Rust build against the retained test profile.
    # The 2.0 updater exits immediately after starting Setup with these same flags.
    $previousName="VpnUs-Setup-2.0.0-$Arch.exe"
    $previous=Join-Path $env:RUNNER_TEMP $previousName
    $previousHash=if ($Arch -eq 'arm64') {
        'b5ed03255a2a2b5d591f55e3df58330bb9c611ba51d0542d39128ba2bc9fd867'
    } else {
        '3485ba8cdd3fb015d32952f93be641b0d44512e84fdff8d4788563b17cdbcbfd'
    }
    Invoke-WebRequest -Uri "https://github.com/Darber155/vpnus_desktop/releases/download/v2.0.0/$previousName" -OutFile $previous
    if ((Get-FileHash $previous).Hash -ne $previousHash){throw '2.0.0 setup hash mismatch'}
    Invoke-VpnUsFixture $previous ($flags+' /NOLAUNCH=1')
    if ((Get-Item $client).VersionInfo.ProductVersion -ne '2.0.0'){throw 'Previous Rust version not installed'}
    Invoke-VpnUsFixture $client '--check-service'
    $savedProfile=(Get-FileHash $file).Hash
    $savedCore=(Get-FileHash $migrated).Hash
    $log=Join-Path $env:RUNNER_TEMP 'vpnus-rust-update.log'
    Invoke-VpnUsFixture $installer ($flags+' /LOG="'+$log+'"')
    Start-Sleep -Seconds 4
    if ((Get-Item $client).VersionInfo.ProductVersion -ne $version){throw 'Rust update version mismatch'}
    if ((Get-FileHash $client).Hash -ne (Get-FileHash "$build\VpnUs-Rust-$version-win-$Arch\VpnUsRust.exe").Hash){throw 'Wrong Rust upgrade executable'}
    if ((Get-Service VpnUsRust).Status -ne 'Running'){throw 'Service did not restart'}
    Invoke-VpnUsFixture $client '--check-service'
    if ((Get-FileHash $file).Hash -ne $savedProfile -or (Get-FileHash $migrated).Hash -ne $savedCore){throw 'Profile or core changed during update'}
    $updatedUi=Get-Process VpnUs -ErrorAction SilentlyContinue | Where-Object Path -eq $client
    if (!$updatedUi){throw 'Rust upgrade did not restart the client'}
    Write-Output "2.0.0 to $version on $Arch verified. Client, profile, core, IPC, service and relaunch OK."
    $updatedUi | Stop-Process
    Invoke-VpnUsFixture $uninstaller.FullName '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART'
} catch {
    if(Test-Path $log){Get-Content $log -Tail 50}
    Get-Service VpnUs,VpnUsRust -ErrorAction SilentlyContinue | Format-Table Name,StartType,Status
    throw
}
