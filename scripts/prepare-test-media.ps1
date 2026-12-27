# CI fixtures only. Never run from the application or package these executables.
param([string]$Archive = '')
$ErrorActionPreference = 'Stop'
$testDir = Join-Path ([IO.Path]::GetTempPath()) ("dropkit-ffmpeg-" + [guid]::NewGuid())
$null = New-Item -ItemType Directory -Path $testDir
if (-not $Archive) {
    $Archive = Join-Path $testDir 'media.zip'
    Invoke-WebRequest -Uri 'https://www.gyan.dev/ffmpeg/builds/packages/ffmpeg-9.1-essentials_build.zip' -OutFile $Archive
}
$Archive = (Resolve-Path -LiteralPath $Archive).Path
if ((Get-FileHash -LiteralPath $Archive -Algorithm SHA256).Hash -ne 'b9bbbb3acece000cbeec994f856649354e52c773807841e78908374b24d658fd') {
    throw 'Unrecognized FFmpeg archive. Review the source and checksums before updating.'
}
$approved = @{
    'ffmpeg.exe' = 'ed8f66cb877087a96f5bbb40a2944f0e764f2ad8870d5cb647360d912e62bc07'
    'ffprobe.exe' = 'df0199f606faa88e9ad192732a7c3987acfb647663534c297772e17730611a08'
}
Add-Type -AssemblyName System.IO.Compression.FileSystem
$zip = [IO.Compression.ZipFile]::OpenRead($Archive)
try {
    foreach ($name in $approved.Keys) {
        $entry = $zip.GetEntry("ffmpeg-9.1-essentials_build/bin/$name")
        if (-not $entry) { throw "Missing $name" }
        $file = Join-Path $testDir $name
        [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $file)
        if ((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ne $approved[$name]) {
            throw "Checksum mismatch for $name"
        }
    }
} finally { $zip.Dispose() }
if ($env:GITHUB_ENV) {
    "DROPKIT_TEST_MEDIA=$testDir" | Out-File -FilePath $env:GITHUB_ENV -Encoding utf8 -Append
}
Write-Output $testDir
