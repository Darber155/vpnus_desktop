$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath $PSScriptRoot
try {
    cargo build --locked --release
    if ($LASTEXITCODE -ne 0) { throw 'Cargo build failed' }
    $metadata = cargo metadata --format-version 1 --locked --offline --filter-platform x86_64-pc-windows-msvc | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'Cargo metadata failed' }
    $version = ($metadata.packages | Where-Object name -eq 'vpnus').version
    $name = "VpnUs-Rust-$version-win-x64"
    $folder = Join-Path $PSScriptRoot "dist\$name"
    New-Item -ItemType Directory -Force -Path $folder | Out-Null
    $files = @()
    foreach ($file in 'VpnUsRust.exe','VpnUsRustService.exe') {
        $files += Join-Path $metadata.target_directory "release\$file"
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
    $packageFiles = @($files | ForEach-Object {Join-Path $folder (Split-Path -Leaf $_)}) + @($notices)
    $archive = Join-Path $PSScriptRoot "dist\$name.zip"
    Compress-Archive -LiteralPath $packageFiles -DestinationPath $archive -Force
    Get-FileHash -LiteralPath $archive -Algorithm SHA256
} finally {
    Pop-Location
}
