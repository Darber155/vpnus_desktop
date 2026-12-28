param([string]$Shots)
$ErrorActionPreference='Stop'
$previous=$env:VPNUS_SHOTS
Push-Location -LiteralPath "$PSScriptRoot\.."
try {
    cargo build --locked --release --features ui-test --bin VpnUsRust
    if($LASTEXITCODE){throw 'UI build failed'}
    $target=(cargo metadata --no-deps --format-version 1 --locked | ConvertFrom-Json).target_directory
    if(!$Shots){$Shots=Join-Path $target 'ui-preview'}
    $env:VPNUS_SHOTS=(New-Item -ItemType Directory -Force -Path $Shots).FullName
    $exe=Join-Path $target 'release\VpnUsRust.exe'
    $start=[DateTime]::UtcNow
    $run=Start-Process -FilePath $exe -ArgumentList '--self-test' -WindowStyle Hidden -PassThru -RedirectStandardError "$env:VPNUS_SHOTS\test.log"
    if(!$run.WaitForExit(45000)){$run.Kill(); throw 'UI test timed out'}
    if($run.ExitCode -ne 0){Get-Content "$env:VPNUS_SHOTS\test.log";throw "UI test failed, code $($run.ExitCode)"}
    $frames='empty','home','ping','session','servers','apps','settings','network','core','logs','subscribe','small','resources','confirm','download','about','update','offline','loading','transition','connected'
    $hashes=foreach($frame in $frames){
        $shot=Get-Item -LiteralPath "$env:VPNUS_SHOTS\$frame.png"
        if($shot.Length -lt 10000 -or $shot.LastWriteTimeUtc -lt $start){throw "Missing or empty frame $frame"}
        (Get-FileHash -LiteralPath $shot.FullName).Hash
    }
    if(($hashes | Sort-Object -Unique).Count -ne $frames.Count){throw 'Repeated frame'}
    Write-Output "Verified $($frames.Count) frames in $env:VPNUS_SHOTS"
} finally {
    $env:VPNUS_SHOTS=$previous
    Pop-Location
}
