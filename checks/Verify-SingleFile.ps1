param(
    [string]$Executable = 'artifacts/single-file/win-x64/Todo.exe'
)

$ErrorActionPreference = 'Stop'
$projectDirectory = Split-Path -Parent $PSScriptRoot
$sourceExecutable = if ([IO.Path]::IsPathRooted($Executable)) {
    [IO.Path]::GetFullPath($Executable)
} else {
    [IO.Path]::GetFullPath((Join-Path $projectDirectory $Executable))
}
if (-not (Test-Path -LiteralPath $sourceExecutable -PathType Leaf)) {
    throw "Published EXE was not found: $sourceExecutable"
}
$runId = [Guid]::NewGuid().ToString('N')
$verificationDirectory = Join-Path $projectDirectory "artifacts/single-file-checks/$runId"
$appDirectory = Join-Path $verificationDirectory 'app'
$workingDirectory = Join-Path $verificationDirectory 'work'
$emptyRuntime = Join-Path $verificationDirectory 'empty-runtime'
$extractionDirectory = Join-Path $verificationDirectory 'extract'
$dataDirectory = Join-Path ([IO.Path]::GetTempPath()) "Todo-BundleSmoke-$runId"
foreach ($directory in @($appDirectory, $workingDirectory, $emptyRuntime, $extractionDirectory)) {
    New-Item -ItemType Directory -Path $directory -ErrorAction Stop | Out-Null
}
$copiedExecutable = Join-Path $appDirectory 'Todo.exe'
Copy-Item -LiteralPath $sourceExecutable -Destination $copiedExecutable
$sourceHash = (Get-FileHash -LiteralPath $sourceExecutable -Algorithm SHA256).Hash
if ((Get-FileHash -LiteralPath $copiedExecutable -Algorithm SHA256).Hash -ne $sourceHash) {
    throw 'Copied EXE does not match the published artifact'
}
$results = @()
foreach ($phase in @('write', 'read')) {
    $hostTrace = Join-Path $verificationDirectory "host-$phase.log"
    $startInfo = [Diagnostics.ProcessStartInfo]::new()
    $startInfo.FileName = $copiedExecutable
    $startInfo.WorkingDirectory = $workingDirectory
    $startInfo.UseShellExecute = $false
    $startInfo.CreateNoWindow = $true
    $startInfo.ArgumentList.Add('--bundle-smoke')
    $startInfo.ArgumentList.Add($runId)
    $startInfo.ArgumentList.Add($phase)
    $startInfo.Environment['DOTNET_ROOT'] = $emptyRuntime
    $startInfo.Environment['DOTNET_ROOT_X64'] = $emptyRuntime
    $startInfo.Environment['DOTNET_MULTILEVEL_LOOKUP'] = '0'
    $startInfo.Environment['DOTNET_BUNDLE_EXTRACT_BASE_DIR'] = $extractionDirectory
    $startInfo.Environment['COREHOST_TRACE'] = '1'
    $startInfo.Environment['COREHOST_TRACE_VERBOSITY'] = '4'
    $startInfo.Environment['COREHOST_TRACEFILE'] = $hostTrace
    $startInfo.Environment.Remove('DOTNET_STARTUP_HOOKS') | Out-Null
    $startInfo.Environment.Remove('DOTNET_ADDITIONAL_DEPS') | Out-Null
    $smokeProcess = [Diagnostics.Process]::Start($startInfo)
    try {
        if (-not $smokeProcess.WaitForExit(60000)) {
            throw "Isolated smoke process timed out; PID=$($smokeProcess.Id), evidence=$verificationDirectory"
        }
        if ($smokeProcess.ExitCode -ne 0) {
            throw "Isolated $phase failed with exit $($smokeProcess.ExitCode); evidence=$verificationDirectory; data=$dataDirectory"
        }
    } finally {
        $smokeProcess.Dispose()
    }
    $report = Get-Content -LiteralPath (Join-Path $dataDirectory "$phase.json") -Raw | ConvertFrom-Json
    if (-not $report.ok -or $report.executable -ne $copiedExecutable -or
        $report.workingDirectory -ne $workingDirectory -or $report.database -ne (Join-Path $dataDirectory 'smoke.db') -or
        -not $report.isolatedMutex -or $report.notificationsEnabled -or $report.renderedTasks -ne 1 -or $report.commands -ne 1) {
        throw "Isolated $phase report did not prove EXE startup, WPF/WinForms and persistence"
    }
    $nativeModules = @($report.wpfNative)
    if ($report.coreClr) { $nativeModules += $report.coreClr }
    foreach ($module in $nativeModules) {
        if (-not $module.StartsWith($extractionDirectory + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase) -or
            -not (Test-Path -LiteralPath $module -PathType Leaf)) {
            throw "Native runtime module was not loaded from the extracted bundle: $module"
        }
    }
    if (-not [string]::Equals($report.sqlite, (Join-Path ([Environment]::SystemDirectory) 'winsqlite3.dll'),
        [StringComparison]::OrdinalIgnoreCase)) {
        throw "SQLite did not load from Windows System32: $($report.sqlite)"
    }
    $trace = Get-Content -LiteralPath $hostTrace -Raw
    if (-not $trace.Contains('Detected Single-File app bundle') -or
        -not $trace.Contains('Executing as a self-contained app') -or
        -not $trace.Contains($extractionDirectory)) {
        throw 'Host trace does not corroborate loading the bundled runtime'
    }
    if (-not $report.coreClr -and (-not $report.coreClrInHost -or $report.runtimeHost -ne $copiedExecutable -or
        -not $trace.Contains('Using internal fxr') -or -not $trace.Contains('Using internal hostpolicy') -or
        -not $trace.Contains("CoreCLR path = '', CoreCLR dir = ''"))) {
        throw 'Host trace and own-process modules do not corroborate the embedded CoreCLR host'
    }
    $results += $report
    Write-Output "PASS isolated EXE ${phase}: WPF/WinForms, native SQLite, bundled runtime, normal exit"
}
$startInfo.ArgumentList[1] = 'not-a-guid'
$startInfo.Environment['COREHOST_TRACEFILE'] = Join-Path $verificationDirectory 'host-invalid.log'
$invalidProcess = [Diagnostics.Process]::Start($startInfo)
try {
    if (-not $invalidProcess.WaitForExit(30000) -or $invalidProcess.ExitCode -ne 2) {
        throw 'Invalid smoke arguments did not exit with code 2'
    }
} finally {
    $invalidProcess.Dispose()
}
Write-Output 'PASS invalid smoke arguments exit without falling through to production startup'
$appFiles = @(Get-ChildItem -LiteralPath $appDirectory -File -Recurse)
if ($appFiles.Count -ne 1 -or $appFiles[0].Name -ne 'Todo.exe') {
    throw 'The isolated application directory must contain only Todo.exe'
}
$databaseProbe = [IO.File]::Open((Join-Path $dataDirectory 'smoke.db'), [IO.FileMode]::Open, [IO.FileAccess]::ReadWrite, [IO.FileShare]::None)
$databaseProbe.Dispose()
$summary = [ordered]@{
    executable = $sourceExecutable
    bytes = (Get-Item -LiteralPath $sourceExecutable).Length
    sha256 = $sourceHash
    isolatedExecutable = $copiedExecutable
    evidence = $verificationDirectory
    temporaryData = $dataDirectory
    phases = $results
}
$summary | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $verificationDirectory 'verification.json') -Encoding utf8
$summary | ConvertTo-Json -Depth 5
