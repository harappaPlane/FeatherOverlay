[CmdletBinding()]
param(
    [string[]]$Package = @(),
    [switch]$Workspace,
    [string]$DiffBase = "",
    [switch]$WorkingTree,
    [string[]]$File = @(),
    [string[]]$Exclude = @(),
    [string]$Filter = "",
    [switch]$List,
    [switch]$Iterate,
    [int]$Jobs = 0,
    [string]$Shard = "",
    [int]$Timeout = 0,
    [string]$OutDir = "",
    [switch]$TestWorkspace,
    [switch]$FilterTce
)

$ErrorActionPreference = "Stop"

if ($DiffBase -and $WorkingTree) {
    Write-Error "Cannot specify both -DiffBase and -WorkingTree."
    exit 1
}

if (-not (Get-Command "cargo-mutants" -ErrorAction SilentlyContinue)) {
    Write-Error "cargo-mutants is not installed. Install it with: cargo install --locked cargo-mutants"
    exit 1
}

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
        Write-Warning "MSVC link.exe was not found on PATH and vcvars64.bat could not be located."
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

function Get-NonEmptyLineCount {
    param([string]$Path)
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        return 0
    }
    $lines = Get-Content -LiteralPath $Path | Where-Object { $_.Trim().Length -gt 0 }
    return @($lines).Count
}

function Show-PreviewLines {
    param(
        [string]$Title,
        [string]$Path,
        [int]$MaxLines = 30
    )
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        return
    }
    $lines = @(Get-Content -LiteralPath $Path | Where-Object { $_.Trim().Length -gt 0 })
    if ($lines.Count -eq 0) {
        return
    }
    Write-Host "`n--- $Title ($($lines.Count)) ---" -ForegroundColor Yellow
    $previewCount = [Math]::Min($lines.Count, $MaxLines)
    for ($i = 0; $i -lt $previewCount; $i++) {
        Write-Host "  $($lines[$i])"
    }
    if ($lines.Count -gt $MaxLines) {
        Write-Host "  ... ($($lines.Count - $MaxLines) more in $Path)"
    }
}

if (-not $List) {
    Ensure-MsvcLinkerEnv
}

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$tempDiff = $null
$exitCode = 0

Push-Location $repoRoot
try {
    $mutantArgs = New-Object System.Collections.Generic.List[string]

    if ($DiffBase -or $WorkingTree) {
        $tempDiff = Join-Path ([System.IO.Path]::GetTempPath()) ("vr-overlay-mutants-" + [guid]::NewGuid().ToString("N") + ".diff")
        if ($DiffBase) {
            Write-Host "==> Generating diff against $DiffBase...HEAD" -ForegroundColor Cyan
            git diff "--output=$tempDiff" "$DiffBase...HEAD"
        } else {
            Write-Host "==> Generating diff for working tree against HEAD" -ForegroundColor Cyan
            git diff "--output=$tempDiff" HEAD
        }
        if ($LASTEXITCODE -ne 0) {
            $gitExit = $LASTEXITCODE
            Write-Error "git diff failed (exit code: $gitExit)"
            exit $gitExit
        }
        if (-not (Test-Path -LiteralPath $tempDiff -PathType Leaf) -or (Get-Item -LiteralPath $tempDiff).Length -eq 0) {
            Write-Host "No diff found; nothing to mutate." -ForegroundColor Yellow
            exit 0
        }
        $mutantArgs.Add("--in-diff")
        $mutantArgs.Add($tempDiff)
    }

    $hasExplicitScope = $Workspace -or ($DiffBase.Length -gt 0) -or $WorkingTree -or ($File.Count -gt 0)
    $effectivePackages = $Package
    if (($effectivePackages.Count -eq 0) -and (-not $hasExplicitScope)) {
        $effectivePackages = @("domain")
    }

    if ($Workspace) {
        $mutantArgs.Add("--workspace")
    } else {
        foreach ($pkg in $effectivePackages) {
            if ($pkg -and $pkg.Trim().Length -gt 0) {
                $mutantArgs.Add("-p")
                $mutantArgs.Add($pkg.Trim())
            }
        }
    }

    foreach ($glob in $File) {
        if ($glob -and $glob.Trim().Length -gt 0) {
            $mutantArgs.Add("-f")
            $mutantArgs.Add($glob.Trim())
        }
    }

    foreach ($glob in $Exclude) {
        if ($glob -and $glob.Trim().Length -gt 0) {
            $mutantArgs.Add("-e")
            $mutantArgs.Add($glob.Trim())
        }
    }

    if ($Filter -and $Filter.Trim().Length -gt 0) {
        $mutantArgs.Add("-F")
        $mutantArgs.Add($Filter.Trim())
    }

    if ($List) {
        $mutantArgs.Add("--list")
    }

    if ($Iterate) {
        $mutantArgs.Add("--iterate")
    }

    if ($Jobs -gt 0) {
        $mutantArgs.Add("-j")
        $mutantArgs.Add([string]$Jobs)
    }

    if ($Shard -and $Shard.Trim().Length -gt 0) {
        $mutantArgs.Add("--shard")
        $mutantArgs.Add($Shard.Trim())
    }

    if ($Timeout -gt 0) {
        $mutantArgs.Add("--timeout")
        $mutantArgs.Add([string]$Timeout)
    }

    if ($OutDir -and $OutDir.Trim().Length -gt 0) {
        $mutantArgs.Add("-o")
        $mutantArgs.Add($OutDir.Trim())
    }

    if ($TestWorkspace) {
        $mutantArgs.Add("--test-workspace=true")
    }

    $argDisplay = $mutantArgs -join " "
    Write-Host "`n==> cargo mutants $argDisplay" -ForegroundColor Cyan
    & cargo mutants @mutantArgs
    $exitCode = $LASTEXITCODE

    if (-not $List) {
        if ($OutDir -and $OutDir.Trim().Length -gt 0) {
            $resolvedOutBase = $OutDir.Trim()
            if (-not [System.IO.Path]::IsPathRooted($resolvedOutBase)) {
                $resolvedOutBase = Join-Path $repoRoot $resolvedOutBase
            }
            $mutantsOutDir = Join-Path $resolvedOutBase "mutants.out"
        } else {
            $mutantsOutDir = Join-Path $repoRoot "mutants.out"
        }

        if (Test-Path -LiteralPath $mutantsOutDir -PathType Container) {
            $caughtPath = Join-Path $mutantsOutDir "caught.txt"
            $missedPath = Join-Path $mutantsOutDir "missed.txt"
            $timeoutPath = Join-Path $mutantsOutDir "timeout.txt"
            $unviablePath = Join-Path $mutantsOutDir "unviable.txt"
            $diffDir = Join-Path $mutantsOutDir "diff"

            $caught = Get-NonEmptyLineCount $caughtPath
            $missed = Get-NonEmptyLineCount $missedPath
            $timeoutCount = Get-NonEmptyLineCount $timeoutPath
            $unviable = Get-NonEmptyLineCount $unviablePath
            $total = $caught + $missed + $timeoutCount + $unviable
            $denominator = $caught + $missed + $timeoutCount

            if ($denominator -gt 0) {
                $scorePct = ($caught / $denominator) * 100.0
                $scoreText = "{0:F1}%" -f $scorePct
            } else {
                $scoreText = "N/A"
            }

            Write-Host "`n==> Mutation Testing Summary" -ForegroundColor Cyan
            Write-Host "  Caught:         $caught"
            Write-Host "  Missed:         $missed"
            Write-Host "  Timeout:        $timeoutCount"
            Write-Host "  Unviable:       $unviable"
            Write-Host "  Total:          $total"
            Write-Host "  Mutation Score: $scoreText (caught / (caught + missed + timeout))"

            Show-PreviewLines -Title "Missed mutants" -Path $missedPath -MaxLines 30
            Show-PreviewLines -Title "Timed out mutants" -Path $timeoutPath -MaxLines 30

            Write-Host "`n  Details: $missedPath"
            Write-Host "  Diffs:   $diffDir"

            if ($FilterTce -and ($missed -gt 0)) {
                $tceScript = Join-Path $PSScriptRoot "filter_tce_mutants.ps1"
                & $tceScript -MutantsOutDir $mutantsOutDir
                $tceExit = $LASTEXITCODE
                if (($tceExit -eq 0) -and ($timeoutCount -eq 0) -and ($exitCode -eq 2)) {
                    $exitCode = 0
                }
            }
        }
    }
}
finally {
    if ($tempDiff -and (Test-Path -LiteralPath $tempDiff -PathType Leaf)) {
        Remove-Item -LiteralPath $tempDiff -Force -ErrorAction SilentlyContinue
    }
    Pop-Location
}

exit $exitCode
