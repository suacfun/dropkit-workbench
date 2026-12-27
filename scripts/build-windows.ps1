# Build an unsigned local candidate from the locked manifests. No upload or installation.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Push-Location $root
$savedFlags = $env:CARGO_ENCODED_RUSTFLAGS
try {
    if (-not [Environment]::Is64BitProcess -or (rustc -vV | Select-String '^host: ').Line -ne 'host: x86_64-pc-windows-msvc') {
        throw 'Use x64 PowerShell with the x86_64-pc-windows-msvc Rust toolchain.'
    }
    if ($env:RUSTFLAGS -and -not $savedFlags) {
        throw 'Use CARGO_ENCODED_RUSTFLAGS to preserve custom flags when remapping build paths.'
    }
    $cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }
    $flags = @("--remap-path-prefix=$HOME=/user", "--remap-path-prefix=$root=/dropkit", "--remap-path-prefix=$cargoHome=/cargo")
    if ($savedFlags) { $flags = @($savedFlags) + $flags }
    $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
    npm run tauri -- build --ci --bundles nsis -- --locked
    if ($LASTEXITCODE) { throw "Desktop build failed with exit code $LASTEXITCODE" }
    $spec = Get-Content -Raw -Encoding UTF8 apps/desktop/src-tauri/tauri.conf.json | ConvertFrom-Json
    $version = $spec.version
    if ($version -ne (Get-Content -Raw package.json | ConvertFrom-Json).version) { throw 'Version mismatch' }
    $installer = "DropKit_$($version)_x64-setup.exe"
    $nsis = Get-Content -Raw target/release/nsis/x64/installer.nsi
    foreach ($expected in @('SetCompressor /SOLID "zlib"', 'THIRD_PARTY_NOTICES.txt', 'NOTICE', 'LICENSE')) {
        if (-not $nsis.Contains($expected)) { throw "NSIS input missing $expected" }
    }
    if ($nsis -match '(?i)ffmpeg\.exe|ffprobe\.exe') { throw 'Unapproved bundled media engine' }
    $dir = Join-Path $root "artifacts/DropKit-$version-windows-x64"
    if (Test-Path -LiteralPath $dir) { $dir = "$dir-$([guid]::NewGuid().ToString('N').Substring(0,8))" }
    $standalone = Join-Path $dir 'standalone'
    $null = New-Item -ItemType Directory -Path $standalone
    Copy-Item -LiteralPath "target/release/bundle/nsis/$installer" -Destination $dir
    Copy-Item -LiteralPath 'target/release/dropkit.exe' -Destination (Join-Path $standalone 'DropKit.exe')
    foreach ($file in @('LICENSE','NOTICE','THIRD_PARTY_NOTICES.txt','RELEASE_NOTES.md')) {
        Copy-Item -LiteralPath $file -Destination $dir
        Copy-Item -LiteralPath $file -Destination $standalone
    }
    Copy-Item -LiteralPath 'docs/user-guide/workflows' -Recurse -Destination (Join-Path $standalone 'workflows')
    Compress-Archive -LiteralPath $standalone -DestinationPath (Join-Path $dir "DropKit_$($version)_x64-standalone.zip")
    $checksums = foreach ($file in (Get-ChildItem -LiteralPath $dir -File -Recurse | Sort-Object FullName)) {
        $rel = $file.FullName.Substring($dir.Length+1).Replace('\','/')
        $digest = (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
        "$digest  $rel"
    }
    $checksums | Set-Content -LiteralPath (Join-Path $dir 'SHA256SUMS.txt') -Encoding ascii
    Write-Output "Built $dir"
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $savedFlags
    Pop-Location
}
