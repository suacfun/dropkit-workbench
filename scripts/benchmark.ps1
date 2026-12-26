$ErrorActionPreference='Stop'
Push-Location (Split-Path $PSScriptRoot)
try {
 Get-CimInstance Win32_Processor | Select-Object Name, NumberOfCores, NumberOfLogicalProcessors
 Get-CimInstance Win32_OperatingSystem | Select-Object Caption, Version, TotalVisibleMemorySize, FreePhysicalMemory
 cargo test -p dropkit-engine --locked --test scheduling -- --nocapture --test-threads 1
 if ($LASTEXITCODE) {throw 'Scheduler benchmark/test failed'}
} finally {Pop-Location}
