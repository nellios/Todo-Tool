param([switch]$SmokeOnly)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
$rustRoot = Split-Path $PSScriptRoot -Parent
Set-Location -LiteralPath $rustRoot
$runId = [Guid]::NewGuid().ToString('N')
$runRoot = Join-Path $rustRoot ("artifacts/checks/" + $runId)
New-Item -ItemType Directory -Path $runRoot | Out-Null
$results = [System.Collections.Generic.List[object]]::new()
function Invoke-Check([string]$Name, [string[]]$Arguments) {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $log = Join-Path $runRoot ($Name + '.log')
    & cargo @Arguments 2>&1 | Tee-Object -FilePath $log | Out-Host
    $code = $LASTEXITCODE
    $timer.Stop()
    $results.Add([ordered]@{name=$Name; command=('cargo ' + ($Arguments -join ' ')); exit_code=$code; seconds=$timer.Elapsed.TotalSeconds; log=$log})
    $results | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $runRoot 'commands.json') -Encoding utf8
    if ($code -ne 0) { throw "$Name failed: $code" }
}
if (!$SmokeOnly) {
    Invoke-Check 'fmt' @('fmt','--all','--','--check')
    Invoke-Check 'check' @('check','--locked')
    Invoke-Check 'clippy' @('clippy','--locked','--all-targets','--','-D','warnings')
    Invoke-Check 'test' @('test','--locked')
    Invoke-Check 'release' @('build','--release','--target','x86_64-pc-windows-msvc','--locked')
}
$releaseExe = Join-Path $rustRoot 'target/x86_64-pc-windows-msvc/release/TodoRust.exe'
$appRoot = Join-Path $runRoot 'app'
$workRoot = Join-Path $runRoot 'work'
New-Item -ItemType Directory -Path $appRoot,$workRoot | Out-Null
$copyExe = Join-Path $appRoot 'TodoRust.exe'
Copy-Item -LiteralPath $releaseExe -Destination $copyExe
if (@(Get-ChildItem -LiteralPath $appRoot -Force).Count -ne 1) { throw 'EXE-only directory contains extra files' }
if (@(Get-ChildItem -LiteralPath $workRoot -Force).Count -ne 0) { throw 'Working directory is not empty' }
$smokeToken = [Guid]::NewGuid().ToString('N')
$smokeRoot = Join-Path ([IO.Path]::GetTempPath()) ('TodoRust-Prototype-' + $smokeToken)
$processes = @()
$duplicateExit = $null
$externalModules = [System.Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
foreach ($phase in @('write','read')) {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $process = Start-Process -FilePath $copyExe -ArgumentList @('--smoke',$smokeToken,$phase) -WorkingDirectory $workRoot -RedirectStandardOutput (Join-Path $runRoot ($phase+'.stdout.log')) -RedirectStandardError (Join-Path $runRoot ($phase+'.stderr.log')) -PassThru -WindowStyle Hidden
    if ($phase -eq 'write') {
        Start-Sleep -Milliseconds 300
        $duplicate = Start-Process -FilePath $copyExe -ArgumentList @('--sandbox',$smokeToken.ToUpperInvariant()) -WorkingDirectory $workRoot -PassThru -WindowStyle Hidden
        if (!$duplicate.WaitForExit(10000)) { throw 'Duplicate prototype did not exit' }
        $duplicate.Refresh()
        $duplicateExit = $duplicate.ExitCode
        if ($duplicateExit -ne 2) { throw 'Independent Rust mutex did not reject duplicate process' }
    }
    if (!$process.WaitForExit(60000)) { throw "Prototype pid $($process.Id) did not exit normally within 60 seconds" }
    $process.Refresh()
    $timer.Stop()
    $processes += [ordered]@{phase=$phase; pid=$process.Id; exit_code=$process.ExitCode; seconds=$timer.Elapsed.TotalSeconds}
    if ($process.ExitCode -ne 0) { Get-Content -LiteralPath (Join-Path $runRoot ($phase+'.stderr.log')); throw "$phase failed: $($process.ExitCode)" }
    $evidence = Get-Content -Raw -LiteralPath (Join-Path $smokeRoot ($phase+'.json')) | ConvertFrom-Json
    $expectedDb = Join-Path $smokeRoot 'todo.db'
    if ([IO.Path]::GetFullPath($evidence.database) -ne [IO.Path]::GetFullPath($expectedDb)) { throw 'Unexpected database path' }
    if ($evidence.pid -ne $process.Id) { throw 'Wrong process evidence' }
    foreach ($module in $evidence.modules) {
        $modulePath = [IO.Path]::GetFullPath($module)
        if ($modulePath -eq [IO.Path]::GetFullPath($copyExe)) { continue }
        if (!$modulePath.StartsWith(([IO.Path]::GetFullPath($env:WINDIR) + '\'), [StringComparison]::OrdinalIgnoreCase)) { [void]$externalModules.Add($modulePath) }
        if ([IO.Path]::GetFileName($modulePath) -match '^(coreclr|clr|vcruntime[0-9]*|msvcp[0-9]*)\.dll$') { throw "Unexpected runtime module: $modulePath" }
    }
    if (!($evidence.modules | Where-Object { $_ -match '[\\/]System32[\\/]winsqlite3.dll$' })) { throw 'System32 winsqlite3 was not loaded' }
    Copy-Item -LiteralPath (Join-Path $smokeRoot ($phase+'.json')) -Destination $runRoot
}
$invalid = Start-Process -FilePath $copyExe -ArgumentList @('--smoke','invalid','write') -WorkingDirectory $workRoot -PassThru -WindowStyle Hidden
if (!$invalid.WaitForExit(10000)) { throw 'Invalid-argument process did not exit' }
$invalid.Refresh()
if ($invalid.ExitCode -ne 2) { throw 'Invalid arguments did not fail closed' }
$reuse = Start-Process -FilePath $copyExe -ArgumentList @('--smoke',$smokeToken,'write') -WorkingDirectory $workRoot -PassThru -WindowStyle Hidden
if (!$reuse.WaitForExit(10000)) { throw 'Reused-root process did not exit' }
$reuse.Refresh()
if ($reuse.ExitCode -ne 2) { throw 'Smoke write reused existing root' }
$dumpbin = 'C:/Program Files (x86)/Microsoft Visual Studio/18/BuildTools/VC/Tools/MSVC/14.51.36231/bin/Hostx64/x64/dumpbin.exe'
if (!(Test-Path -LiteralPath $dumpbin)) { throw 'Existing dumpbin not found; do not install a toolchain' }
$dependencies = & $dumpbin /dependents $copyExe 2>&1
$dumpExit = $LASTEXITCODE
$dependencies | Set-Content -LiteralPath (Join-Path $runRoot 'dependents.log') -Encoding utf8
if ($dumpExit -ne 0) { throw "dumpbin failed: $dumpExit" }
if (($dependencies -join "`n") -match '(?im)^\s*(VCRUNTIME\d*|MSVCP\d*|UCRTBASE|CORECLR|CLR)\.dll\s*$') { throw 'Unexpected runtime import' }
$imports = @($dependencies | ForEach-Object { if ($_ -match '^\s+([A-Za-z0-9_.-]+\.dll)\s*$') { $Matches[1] } })
if ($imports.Count -eq 0) { throw 'No imports found in dumpbin output' }
foreach ($import in $imports) {
    if ($import -notmatch '^api-ms-' -and !(Test-Path -LiteralPath (Join-Path ([Environment]::SystemDirectory) $import))) { throw "Non-system direct import: $import" }
}
$info = Get-Item -LiteralPath $copyExe
$summary = [ordered]@{run_id=$runId; exe=$copyExe; bytes=$info.Length; sha256=(Get-FileHash -LiteralPath $copyExe -Algorithm SHA256).Hash; smoke_root=$smokeRoot; processes=$processes; duplicate_exit=$duplicateExit; invalid_exit=$invalid.ExitCode; reuse_exit=$reuse.ExitCode; dumpbin_exit=$dumpExit; imports=$imports; system_modules_only=($externalModules.Count -eq 0); external_modules=@($externalModules); commands=@($results); windows=[Environment]::OSVersion.VersionString; powershell=$PSVersionTable.PSVersion.ToString()}
$summary | ConvertTo-Json -Depth 7 | Set-Content -LiteralPath (Join-Path $runRoot 'verification.json') -Encoding utf8
$summary | ConvertTo-Json -Depth 7
