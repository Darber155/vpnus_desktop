param([string]$Compiler, [ValidateSet('x64','arm64')][string]$Arch = 'x64')
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath $PSScriptRoot
try {
    $target = if($Arch -eq 'arm64') {'aarch64-pc-windows-msvc'} else {'x86_64-pc-windows-msvc'}
    if((rustc -vV) -notcontains "host: $target"){throw "Build on a native $Arch Rust host"}
    cargo build --locked --release
    if ($LASTEXITCODE -ne 0) { throw 'Cargo build failed' }
    $metadata = cargo metadata --format-version 1 --locked --offline --filter-platform $target | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'Cargo metadata failed' }
    $version = ($metadata.packages | Where-Object name -eq 'vpnus').version
    $name = "VpnUs-Rust-$version-win-$Arch"
    $folder = Join-Path $PSScriptRoot "dist\$name"
    New-Item -ItemType Directory -Force -Path $folder | Out-Null
    $files = @()
    foreach ($file in 'VpnUsRust.exe','VpnUsRustService.exe') {
        $binary = Join-Path $metadata.target_directory "release\$file"
        if ((Get-Item -LiteralPath $binary).VersionInfo.ProductVersion -ne $version) {
            throw "$file version must match Cargo.toml ($version). Check app.rc and rc.exe."
        }
        $files += $binary
    }
    foreach ($file in 'README.md','Install.cmd','Uninstall.cmd','Proxy.cmd') {
        $files += Join-Path $PSScriptRoot $file
    }
    Copy-Item -LiteralPath $files -Destination $folder -Force
    $notices = Join-Path $folder 'THIRD-PARTY-NOTICES.txt'
    $entries = foreach ($pkg in ($metadata.packages | Sort-Object name,version)) {
        if ($pkg.name -eq 'vpnus') { continue }
        "=== $($pkg.name) $($pkg.version) | $($pkg.license) ==="
        "https://crates.io/crates/$($pkg.name)/$($pkg.version)"
        $dir = Split-Path -Parent $pkg.manifest_path
        foreach ($notice in (Get-ChildItem -LiteralPath $dir -File | Where-Object Name -Match '^(LICEN[CS]E|COPYING|NOTICE)([._-].*)?$')) {
            [IO.File]::ReadAllText($notice.FullName)
        }
    }
    [IO.File]::WriteAllLines($notices,[string[]]$entries,[Text.UTF8Encoding]::new($false))
    if ($Compiler) {
        & $Compiler '/Qp' "/DAppVersion=$version" "/DArch=$Arch" "/DSourceDir=$folder" "$PSScriptRoot\setup.iss"
        if ($LASTEXITCODE) {throw 'ISCC failed'}
        Get-FileHash "$PSScriptRoot\dist\VpnUs-Setup-$version-$Arch.exe"
    }
    Copy-Item -LiteralPath "$folder\VpnUsRust.exe" -Destination "$folder\VpnUs.exe" -Force
    New-Item -ItemType File -Force -Path "$folder\portable.flag" | Out-Null
    [IO.File]::WriteAllText("$folder\Proxy.cmd",'@echo off'+[Environment]::NewLine+'start "" "%~dp0VpnUs.exe" --proxy'+[Environment]::NewLine,[Text.Encoding]::ASCII)
    $packageFiles = @("$folder\VpnUs.exe","$folder\portable.flag","$folder\Proxy.cmd","$folder\README.md",$notices)
    $archive = Join-Path $PSScriptRoot "dist\$name.zip"
    Compress-Archive -LiteralPath $packageFiles -DestinationPath $archive -Force
    Get-FileHash -LiteralPath $archive -Algorithm SHA256
} finally {
    Pop-Location
}
