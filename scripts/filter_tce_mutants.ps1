[CmdletBinding()]
param(
    [string]$MutantsOutDir = "",
    [string]$TargetDir = "",
    [string]$StageDir = "",
    [switch]$KeepStage
)

$ErrorActionPreference = "Stop"

function Ensure-MsvcLinkerEnv {
    $currentLink = Get-Command "link.exe" -ErrorAction SilentlyContinue
    if ($currentLink -and $currentLink.Source -notmatch '(?i)(\\Git\\usr\\bin\\link\.exe$|\\msys.*\\usr\\bin\\link\.exe$)') {
        return
    }
    $candidates = @(
        "C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat",
        "C:\Program Files\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat",
        "C:\Program Files\Microsoft Visual Studio\2022\Professional\VC\Auxiliary\Build\vcvars64.bat",
        "C:\Program Files\Microsoft Visual Studio\2022\Enterprise\VC\Auxiliary\Build\vcvars64.bat"
    )
    $vcvars = $candidates | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
    if (-not $vcvars) {
        Write-Warning "MSVC vcvars64.bat was not found; proceeding with current PATH."
        return
    }
    Write-Host "==> Loading MSVC x64 environment from $vcvars" -ForegroundColor Cyan
    $envLines = & cmd.exe /c "`"$vcvars`" >nul && set"
    foreach ($line in $envLines) {
        $idx = $line.IndexOf('=')
        if ($idx -gt 0) {
            $k = $line.Substring(0, $idx)
            $v = $line.Substring($idx + 1)
            if ($k -in @("PATH", "Path", "LIB", "INCLUDE", "LIBPATH", "WindowsSdkDir", "WindowsSDKVersion")) {
                [System.Environment]::SetEnvironmentVariable($k, $v, "Process")
            }
        }
    }
}

function Write-Utf8NoBomLines {
    param(
        [string]$Path,
        [string[]]$Lines
    )
    $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    if ($Lines.Count -eq 0) {
        [System.IO.File]::WriteAllText($Path, "", $utf8NoBom)
    } else {
        $text = ($Lines -join [Environment]::NewLine) + [Environment]::NewLine
        [System.IO.File]::WriteAllText($Path, $text, $utf8NoBom)
    }
}

function Get-NonEmptyLineCount {
    param([string]$Path)
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        return 0
    }
    $lines = Get-Content -LiteralPath $Path | Where-Object { $_.Trim().Length -gt 0 }
    return @($lines).Count
}

function Resolve-FullPath {
    param(
        [string]$InputPath,
        [string]$BaseDir,
        [string]$DefaultRelative
    )
    if (-not $InputPath -or $InputPath.Trim().Length -eq 0) {
        return [System.IO.Path]::GetFullPath((Join-Path $BaseDir $DefaultRelative))
    }
    if ([System.IO.Path]::IsPathRooted($InputPath)) {
        return [System.IO.Path]::GetFullPath($InputPath)
    }
    return [System.IO.Path]::GetFullPath((Join-Path $BaseDir $InputPath))
}

function Get-OffsetFromLineCol {
    param(
        [string]$Text,
        [int]$Line,
        [int]$Column
    )
    if ($Line -lt 1 -or $Column -lt 1) {
        return -1
    }
    $curLine = 1
    $idx = 0
    $len = $Text.Length
    while (($curLine -lt $Line) -and ($idx -lt $len)) {
        if ($Text[$idx] -eq "`n") {
            $curLine++
        }
        $idx++
    }
    if ($curLine -ne $Line) {
        return -1
    }
    $curCol = 1
    while (($curCol -lt $Column) -and ($idx -lt $len)) {
        if ($Text[$idx] -eq "`n" -or $Text[$idx] -eq "`r") {
            return -1
        }
        if ([char]::IsHighSurrogate($Text[$idx]) -and ($idx + 1 -lt $len) -and [char]::IsLowSurrogate($Text[$idx + 1])) {
            $idx += 2
        } else {
            $idx += 1
        }
        $curCol++
    }
    if ($curCol -ne $Column) {
        return -1
    }
    return $idx
}

function Apply-MutantSpan {
    param(
        [byte[]]$OriginalBytes,
        $Mutant
    )
    if (-not $Mutant.span -or $null -eq $Mutant.replacement) {
        return $null
    }
    $hasBom = ($OriginalBytes.Length -ge 3) -and ($OriginalBytes[0] -eq 0xEF) -and ($OriginalBytes[1] -eq 0xBB) -and ($OriginalBytes[2] -eq 0xBF)
    $startByte = 0
    if ($hasBom) {
        $startByte = 3
    }
    $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    $origText = $utf8NoBom.GetString($OriginalBytes, $startByte, $OriginalBytes.Length - $startByte)
    $startOff = Get-OffsetFromLineCol -Text $origText -Line ([int]$Mutant.span.start.line) -Column ([int]$Mutant.span.start.column)
    $endOff = Get-OffsetFromLineCol -Text $origText -Line ([int]$Mutant.span.end.line) -Column ([int]$Mutant.span.end.column)
    if (($startOff -lt 0) -or ($endOff -lt $startOff) -or ($endOff -gt $origText.Length)) {
        return $null
    }
    $mutatedText = $origText.Substring(0, $startOff) + [string]$Mutant.replacement + $origText.Substring($endOff)
    $mutatedBody = $utf8NoBom.GetBytes($mutatedText)
    if ($hasBom) {
        $out = New-Object byte[] (3 + $mutatedBody.Length)
        $out[0] = 0xEF; $out[1] = 0xBB; $out[2] = 0xBF
        [System.Buffer]::BlockCopy($mutatedBody, 0, $out, 3, $mutatedBody.Length)
        return ,$out
    }
    return ,$mutatedBody
}

function Invoke-EmitLlvmIr {
    param(
        [string]$Package,
        [string]$BuildTargetDir,
        [string]$OutputLlPath
    )
    if (Test-Path -LiteralPath $OutputLlPath -PathType Leaf) {
        Remove-Item -LiteralPath $OutputLlPath -Force
    }
    $prevEap = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    try {
        & cargo rustc -p $Package --lib --target-dir $BuildTargetDir -- -C opt-level=2 -C debuginfo=0 -C lto=off "--emit=llvm-ir=$OutputLlPath" 2>&1 | Out-Null
        $rc = $LASTEXITCODE
    }
    finally {
        $ErrorActionPreference = $prevEap
    }
    if ($rc -ne 0) {
        return $null
    }
    if (-not (Test-Path -LiteralPath $OutputLlPath -PathType Leaf)) {
        return $null
    }
    return (Get-FileHash -LiteralPath $OutputLlPath -Algorithm SHA256).Hash
}

function Format-MutantLabel {
    param($Mutant)
    if ($Mutant.name) {
        return [string]$Mutant.name
    }
    $file = [string]$Mutant.file
    $line = $Mutant.span.start.line
    $col = $Mutant.span.start.column
    $repl = [string]$Mutant.replacement
    $fnName = ""
    if ($Mutant.function -and $Mutant.function.function_name) {
        $fnName = " in $($Mutant.function.function_name)"
    }
    return "${file}:${line}:${col}: replace with ${repl}${fnName}"
}

function Show-PreviewLines {
    param(
        [string]$Title,
        [string[]]$Lines,
        [int]$MaxLines = 30
    )
    if ($Lines.Count -eq 0) {
        return
    }
    Write-Host "`n--- $Title ($($Lines.Count)) ---" -ForegroundColor Yellow
    $previewCount = [Math]::Min($Lines.Count, $MaxLines)
    for ($i = 0; $i -lt $previewCount; $i++) {
        Write-Host "  $($Lines[$i])"
    }
    if ($Lines.Count -gt $MaxLines) {
        Write-Host "  ... ($($Lines.Count - $MaxLines) more)"
    }
}

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$resolvedOutDir = Resolve-FullPath -InputPath $MutantsOutDir -BaseDir $repoRoot -DefaultRelative "mutants.out"
$resolvedTargetDir = Resolve-FullPath -InputPath $TargetDir -BaseDir $repoRoot -DefaultRelative "target\tce"
$resolvedStageDir = Resolve-FullPath -InputPath $StageDir -BaseDir $repoRoot -DefaultRelative "target\tce-src"
$outcomesPath = Join-Path $resolvedOutDir "outcomes.json"

if (-not (Test-Path -LiteralPath $outcomesPath -PathType Leaf)) {
    Write-Error "outcomes.json not found: $outcomesPath"
    exit 1
}

Ensure-MsvcLinkerEnv

$sw = [System.Diagnostics.Stopwatch]::StartNew()
$outcomesData = Get-Content -LiteralPath $outcomesPath -Raw -Encoding UTF8 | ConvertFrom-Json
$missedEntries = @()
if ($outcomesData.outcomes) {
    $missedEntries = @($outcomesData.outcomes | Where-Object { $_.summary -eq "MissedMutant" })
}

$tceEqPath = Join-Path $resolvedOutDir "tce_equivalent.txt"
$remainingPath = Join-Path $resolvedOutDir "missed_after_tce.txt"
$summaryJsonPath = Join-Path $resolvedOutDir "tce_summary.json"

if ($missedEntries.Count -eq 0) {
    $sw.Stop()
    Write-Host "`n==> TCE Post-Filter: 0 missed mutants to check." -ForegroundColor Green
    Write-Utf8NoBomLines -Path $tceEqPath -Lines @()
    Write-Utf8NoBomLines -Path $remainingPath -Lines @()
    $emptySummary = [ordered]@{
        total_missed           = 0
        tce_equivalent_count   = 0
        remaining_missed_count = 0
        elapsed_seconds        = [Math]::Round($sw.Elapsed.TotalSeconds, 2)
        items                  = @()
    }
    $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllText($summaryJsonPath, ($emptySummary | ConvertTo-Json -Depth 6), $utf8NoBom)
    exit 0
}

Write-Host "`n==> TCE Post-Filter: syncing source tree to $resolvedStageDir" -ForegroundColor Cyan
if (-not (Test-Path -LiteralPath $resolvedStageDir -PathType Container)) {
    New-Item -ItemType Directory -Force -Path $resolvedStageDir | Out-Null
}
if (-not (Test-Path -LiteralPath $resolvedTargetDir -PathType Container)) {
    New-Item -ItemType Directory -Force -Path $resolvedTargetDir | Out-Null
}

& robocopy $repoRoot $resolvedStageDir /MIR /XD .git target mutants.out mutants.out.old dist /NFL /NDL /NJH /NJS /NP | Out-Null
$robocopyRc = $LASTEXITCODE
if ($robocopyRc -ge 8) {
    Write-Error "robocopy failed with exit code $robocopyRc"
    exit 1
}

$byPackage = @{}
foreach ($entry in $missedEntries) {
    $mutant = $entry.scenario.Mutant
    $pkgVal = $mutant.package
    if ($pkgVal -is [string]) {
        $pkgName = $pkgVal
    } elseif ($pkgVal -and $pkgVal.name) {
        $pkgName = [string]$pkgVal.name
    } else {
        $pkgName = ""
    }
    if (-not $byPackage.ContainsKey($pkgName)) {
        $byPackage[$pkgName] = New-Object System.Collections.Generic.List[object]
    }
    $byPackage[$pkgName].Add($entry)
}

$runId = [guid]::NewGuid().ToString("N").Substring(0, 8)
$tceEquivalent = New-Object System.Collections.Generic.List[string]
$remainingMissed = New-Object System.Collections.Generic.List[string]
$items = New-Object System.Collections.Generic.List[object]

Push-Location $resolvedStageDir
try {
    foreach ($pkgName in $byPackage.Keys) {
        $pkgEntries = $byPackage[$pkgName]
        if (-not $pkgName) {
            foreach ($entry in $pkgEntries) {
                $label = Format-MutantLabel $entry.scenario.Mutant
                $remainingMissed.Add($label)
                $items.Add([ordered]@{
                    label  = $label
                    status = "SURVIVED"
                    reason = "missing_package_name"
                })
            }
            continue
        }

        Write-Host "==> Compiling baseline LLVM IR for package '$pkgName' ($($pkgEntries.Count) missed)" -ForegroundColor Cyan
        $baselineLl = Join-Path $resolvedTargetDir ("tce-baseline-" + $pkgName + "-" + $runId + ".ll")
        $baselineHash = Invoke-EmitLlvmIr -Package $pkgName -BuildTargetDir $resolvedTargetDir -OutputLlPath $baselineLl

        if (-not $baselineHash) {
            Write-Warning "Baseline LLVM IR build failed for '$pkgName' (e.g. bin-only crate without --lib). Conservatively keeping all $($pkgEntries.Count) missed mutants."
            foreach ($entry in $pkgEntries) {
                $label = Format-MutantLabel $entry.scenario.Mutant
                $remainingMissed.Add($label)
                $items.Add([ordered]@{
                    label  = $label
                    status = "SURVIVED"
                    reason = "baseline_ir_failed"
                })
            }
            continue
        }

        $lastStampByFile = @{}
        $mutantIdx = 0
        try {
            foreach ($entry in $pkgEntries) {
                $mutantIdx++
                $mutantLl = Join-Path $resolvedTargetDir ("tce-mutant-" + $pkgName + "-" + $runId + "-" + $mutantIdx + ".ll")
                $mutant = $entry.scenario.Mutant
                $label = Format-MutantLabel $mutant
                $relFile = ([string]$mutant.file) -replace '/', '\'
                $targetSrc = Join-Path $resolvedStageDir $relFile

                if (-not (Test-Path -LiteralPath $targetSrc -PathType Leaf)) {
                    Write-Warning "Missing source for '$label'; keeping as SURVIVED."
                    $remainingMissed.Add($label)
                    $items.Add([ordered]@{
                        label  = $label
                        status = "SURVIVED"
                        reason = "missing_source"
                    })
                    continue
                }

                $origBytes = [System.IO.File]::ReadAllBytes($targetSrc)
                $origTime = [DateTime](Get-Item -LiteralPath $targetSrc).LastWriteTimeUtc
                if (-not $lastStampByFile.ContainsKey($targetSrc)) {
                    $lastStampByFile[$targetSrc] = $origTime
                }

                try {
                    $mutatedBytes = Apply-MutantSpan -OriginalBytes $origBytes -Mutant $mutant
                    if ($null -eq $mutatedBytes) {
                        Write-Warning "Span replacement failed for '$label'; keeping as SURVIVED."
                        $remainingMissed.Add($label)
                        $items.Add([ordered]@{
                            label  = $label
                            status = "SURVIVED"
                            reason = "span_apply_failed"
                        })
                        continue
                    }
                    [System.IO.File]::WriteAllBytes($targetSrc, $mutatedBytes)

                    # Ensure cargo always sees a strictly newer timestamp than the previous build
                    [DateTime]$prevStamp = $lastStampByFile[$targetSrc]
                    [DateTime]$nextStamp = [DateTime]::UtcNow.AddMilliseconds(50)
                    if ($nextStamp -le $prevStamp) {
                        $nextStamp = $prevStamp.AddMilliseconds(50)
                    }
                    [System.IO.File]::SetLastWriteTimeUtc($targetSrc, $nextStamp)
                    $lastStampByFile[$targetSrc] = $nextStamp

                    $mutantHash = Invoke-EmitLlvmIr -Package $pkgName -BuildTargetDir $resolvedTargetDir -OutputLlPath $mutantLl
                    if (-not $mutantHash) {
                        Write-Warning "Mutant LLVM IR build failed for '$label'; keeping as SURVIVED."
                        $remainingMissed.Add($label)
                        $items.Add([ordered]@{
                            label  = $label
                            status = "SURVIVED"
                            reason = "mutant_ir_failed"
                        })
                        continue
                    }

                    if ($mutantHash -eq $baselineHash) {
                        Write-Host "  [TCE EQUIVALENT] $label" -ForegroundColor DarkGreen
                        $tceEquivalent.Add($label)
                        $items.Add([ordered]@{
                            label  = $label
                            status = "TCE_EQUIVALENT"
                            reason = "llvm_ir_sha256_match"
                        })
                    } else {
                        Write-Host "  [SURVIVED]       $label" -ForegroundColor Yellow
                        $remainingMissed.Add($label)
                        $items.Add([ordered]@{
                            label  = $label
                            status = "SURVIVED"
                            reason = "llvm_ir_diff"
                        })
                    }
                }
                finally {
                    [System.IO.File]::WriteAllBytes($targetSrc, $origBytes)
                    [DateTime]$prevRestore = $lastStampByFile[$targetSrc]
                    $restoreStamp = $prevRestore.AddMilliseconds(50)
                    [System.IO.File]::SetLastWriteTimeUtc($targetSrc, $restoreStamp)
                    $lastStampByFile[$targetSrc] = $restoreStamp
                    if (Test-Path -LiteralPath $mutantLl -PathType Leaf) {
                        Remove-Item -LiteralPath $mutantLl -Force -ErrorAction SilentlyContinue
                    }
                }
            }
        }
        finally {
            if (Test-Path -LiteralPath $baselineLl -PathType Leaf) {
                Remove-Item -LiteralPath $baselineLl -Force -ErrorAction SilentlyContinue
            }
        }
    }
}
finally {
    Pop-Location
}

$sw.Stop()
[string[]]$tceArr = $tceEquivalent.ToArray()
[string[]]$remArr = $remainingMissed.ToArray()
Write-Utf8NoBomLines -Path $tceEqPath -Lines $tceArr
Write-Utf8NoBomLines -Path $remainingPath -Lines $remArr

$summaryObj = [ordered]@{
    total_missed           = $missedEntries.Count
    tce_equivalent_count   = $tceArr.Count
    remaining_missed_count = $remArr.Count
    elapsed_seconds        = [Math]::Round($sw.Elapsed.TotalSeconds, 2)
    items                  = $items.ToArray()
}
$utf8NoBom = New-Object System.Text.UTF8Encoding($false)
[System.IO.File]::WriteAllText($summaryJsonPath, ($summaryObj | ConvertTo-Json -Depth 6), $utf8NoBom)

$caughtCount = Get-NonEmptyLineCount (Join-Path $resolvedOutDir "caught.txt")
$timeoutCount = Get-NonEmptyLineCount (Join-Path $resolvedOutDir "timeout.txt")
$adjDenom = $caughtCount + $remArr.Count + $timeoutCount
if ($adjDenom -gt 0) {
    $adjScore = "{0:F1}%" -f (($caughtCount / $adjDenom) * 100.0)
} else {
    $adjScore = "N/A"
}

Write-Host "`n==> TCE Post-Filter Summary ($([Math]::Round($sw.Elapsed.TotalSeconds, 1))s)" -ForegroundColor Cyan
Write-Host "  Original Missed:         $($missedEntries.Count)"
Write-Host "  TCE Equivalent (proven): $($tceArr.Count)"
Write-Host "  Remaining Missed:        $($remArr.Count)"
Write-Host "  Adjusted Mutation Score: $adjScore (caught / (caught + remaining_missed + timeout))"

Show-PreviewLines -Title "TCE equivalent mutants" -Lines $tceArr -MaxLines 30
Show-PreviewLines -Title "Remaining missed mutants" -Lines $remArr -MaxLines 30

Write-Host "`n  TCE Equivalent:   $tceEqPath"
Write-Host "  Remaining Missed: $remainingPath"
Write-Host "  TCE Summary JSON: $summaryJsonPath"

if ($remArr.Count -eq 0) {
    exit 0
}
exit 2
