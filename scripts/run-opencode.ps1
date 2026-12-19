<#
.SYNOPSIS
    Non-interactive OpenCode runner with git worktree isolation, ownership guard,
    line-limit guard, and process-tree timeout control for vr-overlay swarm workflow.

.DESCRIPTION
    Exit codes:
      0  : Success (all guards passed; changes applied when using worktree mode)
      1  : Environment / argument / OpenCode execution error
      10 : Ownership violation (disallowed file modified or created)
      11 : File line-count hard limit violation (> 250 lines)
      12 : Execution timeout (process tree terminated via taskkill /T /F)
#>
[CmdletBinding()]
param(
    [ValidateSet("run", "parallel", "cleanup-worktrees")]
    [string]$Action = "run",

    [ValidateSet("implementer", "tester")]
    [string]$Role = "implementer",

    [string]$TaskFile = "",
    [string]$ImplTaskFile = "",
    [string]$TestTaskFile = "",

    [string]$Model = $(if ($env:OPENCODE_MODEL) { $env:OPENCODE_MODEL } else { "opencode-go/deepseek-v4.1-flash-fast" }),
    [int]$TimeoutSec = 600,
    [string]$LogDir = ".tasks/logs",

    [switch]$UseWorktree,
    [switch]$ApplyToMain,
    [switch]$SkipWorktreeReset
)

$ErrorActionPreference = "Stop"
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8

$RepoRoot = (git rev-parse --show-toplevel).Trim()
if (-not $RepoRoot) {
    Write-Error "Not inside a git repository."
    exit 1
}
$RepoRoot = [System.IO.Path]::GetFullPath($RepoRoot)
$ParentDir = Split-Path -Parent $RepoRoot
$RepoName = Split-Path -Leaf $RepoRoot

function Ensure-MsvcLinkerEnv {
    $currentLink = Get-Command "link.exe" -ErrorAction SilentlyContinue
    if ($currentLink -and $currentLink.Source -notmatch 'Git\\usr\\bin\\link\.exe$') {
        return
    }
    $candidates = @(
        "C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat",
        "C:\Program Files\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat",
        "C:\Program Files\Microsoft Visual Studio\2022\Professional\VC\Auxiliary\Build\vcvars64.bat",
        "C:\Program Files\Microsoft Visual Studio\2022\Enterprise\VC\Auxiliary\Build\vcvars64.bat"
    )
    $vcvars = $candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
    if (-not $vcvars) {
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

function Resolve-OpencodeExecutable {
    $cmdExe = Get-Command "opencode.cmd" -ErrorAction SilentlyContinue
    if ($cmdExe) {
        return @{ Kind = "exe"; Path = $cmdExe.Source }
    }
    $binExe = Get-Command "opencode.exe" -ErrorAction SilentlyContinue
    if ($binExe) {
        return @{ Kind = "exe"; Path = $binExe.Source }
    }
    $ps1 = Get-Command "opencode.ps1" -ErrorAction SilentlyContinue
    if ($ps1) {
        return @{ Kind = "ps1"; Path = $ps1.Source }
    }
    $generic = Get-Command "opencode" -ErrorAction SilentlyContinue
    if ($generic) {
        return @{ Kind = "exe"; Path = $generic.Source }
    }
    Write-Error "opencode CLI not found in PATH. Install OpenCode and run outside sandbox."
    exit 1
}

function Get-WorktreePath {
    param([string]$WorkerRole)
    $suffix = if ($WorkerRole -eq "implementer") { "impl" } else { "test" }
    return (Join-Path $ParentDir "${RepoName}-wt-${suffix}")
}

function Ensure-Worktree {
    param(
        [string]$WorkerRole,
        [string]$TargetCommit,
        [switch]$NoReset
    )
    $wtPath = Get-WorktreePath -WorkerRole $WorkerRole
    if (-not (Test-Path $wtPath)) {
        Write-Host "==> Creating worktree for $WorkerRole at $wtPath" -ForegroundColor Cyan
        & git -C $RepoRoot worktree add --detach $wtPath $TargetCommit | Out-Host
        if ($LASTEXITCODE -ne 0) {
            Write-Error "Failed to create git worktree at $wtPath"
            exit 1
        }
    } elseif (-not $NoReset) {
        Write-Host "==> Resetting worktree for $WorkerRole ($wtPath) to $TargetCommit" -ForegroundColor Cyan
        & git -C $wtPath reset --hard $TargetCommit | Out-Host
        if ($LASTEXITCODE -ne 0) {
            Write-Error "Failed to reset worktree $wtPath"
            exit 1
        }
        & git -C $wtPath clean -fd -e target | Out-Host
        if ($LASTEXITCODE -ne 0) {
            Write-Error "Failed to clean worktree $wtPath"
            exit 1
        }
    }
    return $wtPath
}

function Quote-Arg {
    param([string]$Value)
    if ($Value -match '[\s"]') {
        return '"' + ($Value -replace '"', '\"') + '"'
    }
    return $Value
}

function Start-OpenCodeJob {
    param(
        [hashtable]$OpenCodeBin,
        [string]$WorkerRole,
        [string]$WorkDir,
        [string]$ResolvedTaskFile,
        [string]$ModelName,
        [string]$ResolvedLogDir,
        [string]$EmptyStdinPath
    )
    $skillRel = if ($WorkerRole -eq "implementer") {
        ".agents/skills/swarm-implementer/SKILL.md"
    } else {
        ".agents/skills/swarm-tester/SKILL.md"
    }
    $skillAbs = Join-Path $WorkDir $skillRel
    if (-not (Test-Path $skillAbs)) {
        Write-Error "Role skill file not found: $skillAbs"
        exit 1
    }

    $stamp = Get-Date -Format "yyyyMMdd-HHmmss"
    $stdoutLog = Join-Path $ResolvedLogDir "${stamp}-${WorkerRole}.stdout.log"
    $stderrLog = Join-Path $ResolvedLogDir "${stamp}-${WorkerRole}.stderr.log"

    $prompt = if ($WorkerRole -eq "implementer") {
        "You are the implementer role. Read AGENTS.md, the attached role skill file, and the attached task file. Implement all requirements strictly within implementer file ownership (NO tests/** edits). Run cargo fmt --all, cargo check --workspace --all-targets, and cargo clippy --workspace --all-targets -- -D warnings before finishing."
    } else {
        "You are the tester role. Read AGENTS.md, the attached role skill file, and the attached task file. Write spec-driven black-box tests strictly within tester file ownership (crates/*/tests/** ONLY; NO src/**, Cargo.toml, or assets/** edits). Keep each test file within 200 lines soft / 250 lines hard limit. Run cargo fmt --all before finishing."
    }

    $ocArgs = @(
        "run",
        "--auto",
        "--archived",
        "--standalone",
        "--format", "json",
        "-m", $ModelName,
        "--title", "swarm-${WorkerRole}-${stamp}",
        "-f", $skillAbs,
        "-f", $ResolvedTaskFile,
        $prompt
    )

    if ($OpenCodeBin.Kind -eq "ps1") {
        $filePath = "powershell.exe"
        $allArgs = @("-NoProfile", "-ExecutionPolicy", "Bypass", "-File", $OpenCodeBin.Path) + $ocArgs
    } else {
        $filePath = $OpenCodeBin.Path
        $allArgs = $ocArgs
    }

    $argString = ($allArgs | ForEach-Object { Quote-Arg $_ }) -join " "
    Write-Host "==> Starting OpenCode [$WorkerRole] (model: $ModelName, dir: $WorkDir)" -ForegroundColor Cyan

    $proc = Start-Process -FilePath $filePath `
        -ArgumentList $argString `
        -WorkingDirectory $WorkDir `
        -RedirectStandardInput $EmptyStdinPath `
        -RedirectStandardOutput $stdoutLog `
        -RedirectStandardError $stderrLog `
        -NoNewWindow `
        -PassThru
    # Cache the OS process handle so .ExitCode is reliably populated in PowerShell 5.1
    $null = $proc.Handle

    return @{
        Role      = $WorkerRole
        WorkDir   = $WorkDir
        Process   = $proc
        StdoutLog = $stdoutLog
        StderrLog = $stderrLog
        StartTime = Get-Date
        TimedOut  = $false
    }
}

function Wait-OpenCodeJobs {
    param(
        [array]$Jobs,
        [int]$TimeoutSeconds
    )
    $deadline = (Get-Date).AddSeconds($TimeoutSeconds)
    while ($true) {
        $running = @($Jobs | Where-Object { -not $_.Process.HasExited })
        if ($running.Count -eq 0) {
            break
        }
        if ((Get-Date) -ge $deadline) {
            foreach ($job in $running) {
                $job.TimedOut = $true
                Write-Warning "OpenCode [$($job.Role)] timed out after ${TimeoutSeconds}s. Terminating process tree (PID $($job.Process.Id))..."
                & taskkill /PID $job.Process.Id /T /F 2>$null | Out-Null
            }
            break
        }
        Start-Sleep -Milliseconds 500
    }
    foreach ($job in $Jobs) {
        try { $job.Process.WaitForExit(3000) | Out-Null } catch {}
    }
}

function Get-ChangedFiles {
    param([string]$WorkDir)
    $files = New-Object System.Collections.Generic.HashSet[string]
    $cmds = @(
        @("diff", "--name-only"),
        @("diff", "--cached", "--name-only"),
        @("ls-files", "--others", "--exclude-standard")
    )
    foreach ($c in $cmds) {
        $out = & git -C $WorkDir @c
        if ($LASTEXITCODE -ne 0) {
            Write-Error "git $($c -join ' ') failed in $WorkDir"
            exit 1
        }
        foreach ($line in $out) {
            $norm = ($line.Trim() -replace '\\', '/')
            if ($norm -and -not $norm.StartsWith(".tasks/")) {
                [void]$files.Add($norm)
            }
        }
    }
    return @($files | Sort-Object)
}

function Get-WorkDirSnapshot {
    param([string]$WorkDir)
    $snap = @{}
    $files = @(Get-ChangedFiles -WorkDir $WorkDir)
    foreach ($f in $files) {
        $fullPath = Join-Path $WorkDir $f
        if (Test-Path $fullPath) {
            $snap[$f] = (Get-FileHash -Path $fullPath -Algorithm SHA256).Hash
        } else {
            $snap[$f] = "<DELETED>"
        }
    }
    return $snap
}

function Get-DeltaChangedFiles {
    param(
        [string]$WorkDir,
        [hashtable]$BeforeSnapshot
    )
    $afterSnap = Get-WorkDirSnapshot -WorkDir $WorkDir
    $delta = New-Object System.Collections.Generic.HashSet[string]
    foreach ($k in $afterSnap.Keys) {
        if (-not $BeforeSnapshot.ContainsKey($k) -or $BeforeSnapshot[$k] -ne $afterSnap[$k]) {
            [void]$delta.Add($k)
        }
    }
    foreach ($k in $BeforeSnapshot.Keys) {
        if (-not $afterSnap.ContainsKey($k)) {
            [void]$delta.Add($k)
        }
    }
    return @($delta | Sort-Object)
}

function Test-Ownership {
    param(
        [string]$WorkerRole,
        [string[]]$ChangedFiles
    )
    $violations = @()
    foreach ($f in $ChangedFiles) {
        if ($WorkerRole -eq "implementer") {
            $denied = ($f -match '^crates/[^/]+/tests/' -or $f -match '^tests/')
            $allowed = (
                $f -match '^crates/[^/]+/src/' -or
                $f -match '^crates/[^/]+/Cargo\.toml$' -or
                $f -eq 'Cargo.toml' -or
                $f -eq 'Cargo.lock' -or
                $f -match '^assets/'
            )
            if ($denied -or -not $allowed) {
                $violations += $f
            }
        } elseif ($WorkerRole -eq "tester") {
            $allowed = ($f -match '^crates/[^/]+/tests/')
            if (-not $allowed) {
                $violations += $f
            }
        }
    }
    return $violations
}

function Test-LineLimits {
    param(
        [string]$WorkDir,
        [string[]]$ChangedFiles
    )
    $exemptPattern = '(keyboard_layout[\\/](jis|us)\.rs$|openvr_capi\.rs$)'
    $hardViolations = @()
    foreach ($f in $ChangedFiles) {
        if (-not $f.EndsWith(".rs")) { continue }
        if ($f -match $exemptPattern) { continue }
        $fullPath = Join-Path $WorkDir $f
        if (-not (Test-Path $fullPath)) { continue }
        $lines = @(Get-Content $fullPath).Count
        if ($lines -gt 250) {
            $hardViolations += "${f}: $lines lines (> 250 hard limit)"
        } elseif ($lines -gt 200) {
            Write-Warning "${f}: $lines lines (> 200 soft limit)"
        }
    }
    return $hardViolations
}

function Apply-WorktreeChangesToMain {
    param(
        [string]$WorkDir,
        [string[]]$ChangedFiles
    )
    foreach ($f in $ChangedFiles) {
        $src = Join-Path $WorkDir $f
        $dst = Join-Path $RepoRoot $f
        if (Test-Path $src) {
            $dstDir = Split-Path -Parent $dst
            if (-not (Test-Path $dstDir)) {
                New-Item -ItemType Directory -Path $dstDir -Force | Out-Null
            }
            Copy-Item -Path $src -Destination $dst -Force
        } elseif (Test-Path $dst) {
            Remove-Item -Path $dst -Force
        }
    }
}

function Verify-JobResult {
    param(
        [hashtable]$Job,
        [hashtable]$BeforeSnapshot = $null
    )
    if ($Job.TimedOut) {
        Write-Host "ERROR [$($Job.Role)]: Timed out. Logs: $($Job.StdoutLog)" -ForegroundColor Red
        return 12
    }
    if ($Job.Process.ExitCode -ne 0) {
        Write-Host "ERROR [$($Job.Role)]: OpenCode exited with code $($Job.Process.ExitCode). Stderr: $($Job.StderrLog)" -ForegroundColor Red
        return 1
    }

    $changed = if ($null -ne $BeforeSnapshot) {
        @(Get-DeltaChangedFiles -WorkDir $Job.WorkDir -BeforeSnapshot $BeforeSnapshot)
    } else {
        @(Get-ChangedFiles -WorkDir $Job.WorkDir)
    }
    $Job.ChangedFiles = $changed
    Write-Host "==> [$($Job.Role)] Changed files ($($changed.Count)):" -ForegroundColor Green
    foreach ($f in $changed) {
        Write-Host "    $f"
    }

    $ownershipViolations = @(Test-Ownership -WorkerRole $Job.Role -ChangedFiles $changed)
    if ($ownershipViolations.Count -gt 0) {
        Write-Host "ERROR [$($Job.Role)]: Ownership violation detected!" -ForegroundColor Red
        foreach ($v in $ownershipViolations) {
            Write-Host "    DISALLOWED: $v" -ForegroundColor Red
        }
        return 10
    }

    $lineViolations = @(Test-LineLimits -WorkDir $Job.WorkDir -ChangedFiles $changed)
    if ($lineViolations.Count -gt 0) {
        Write-Host "ERROR [$($Job.Role)]: Line limit (> 250) violation detected!" -ForegroundColor Red
        foreach ($v in $lineViolations) {
            Write-Host "    $v" -ForegroundColor Red
        }
        return 11
    }

    return 0
}

# --- Action: cleanup-worktrees ---
if ($Action -eq "cleanup-worktrees") {
    foreach ($r in @("implementer", "tester")) {
        $wt = Get-WorktreePath -WorkerRole $r
        if (Test-Path $wt) {
            Write-Host "==> Removing worktree $wt" -ForegroundColor Cyan
            & git -C $RepoRoot worktree remove --force $wt
        }
    }
    & git -C $RepoRoot worktree prune
    exit 0
}

# --- Prepare logging & empty stdin ---
$ResolvedLogDir = if ([System.IO.Path]::IsPathRooted($LogDir)) { $LogDir } else { Join-Path $RepoRoot $LogDir }
if (-not (Test-Path $ResolvedLogDir)) {
    New-Item -ItemType Directory -Path $ResolvedLogDir -Force | Out-Null
}
$EmptyStdinPath = Join-Path $ResolvedLogDir ".empty-stdin"
if (-not (Test-Path $EmptyStdinPath)) {
    [System.IO.File]::WriteAllBytes($EmptyStdinPath, @())
}

$OpenCodeBin = Resolve-OpencodeExecutable
Ensure-MsvcLinkerEnv
$HeadCommit = (& git -C $RepoRoot rev-parse HEAD).Trim()

# --- Action: run (single role) ---
if ($Action -eq "run") {
    if (-not $TaskFile) {
        Write-Error "-TaskFile is required for -Action run."
        exit 1
    }
    $ResolvedTask = [System.IO.Path]::GetFullPath((Join-Path $RepoRoot $TaskFile))
    if (Test-Path $TaskFile) {
        $ResolvedTask = [System.IO.Path]::GetFullPath($TaskFile)
    }
    if (-not (Test-Path $ResolvedTask)) {
        Write-Error "TaskFile not found: $TaskFile"
        exit 1
    }

    $targetDir = if ($UseWorktree) {
        Ensure-Worktree -WorkerRole $Role -TargetCommit $HeadCommit -NoReset:$SkipWorktreeReset
    } else {
        $RepoRoot
    }

    $beforeSnap = if ($UseWorktree -and -not $SkipWorktreeReset) { $null } else { Get-WorkDirSnapshot -WorkDir $targetDir }

    $job = Start-OpenCodeJob -OpenCodeBin $OpenCodeBin -WorkerRole $Role -WorkDir $targetDir `
        -ResolvedTaskFile $ResolvedTask -ModelName $Model -ResolvedLogDir $ResolvedLogDir -EmptyStdinPath $EmptyStdinPath
    Wait-OpenCodeJobs -Jobs @($job) -TimeoutSeconds $TimeoutSec
    $code = Verify-JobResult -Job $job -BeforeSnapshot $beforeSnap
    if ($code -ne 0) {
        exit $code
    }

    if ($UseWorktree -and $ApplyToMain) {
        Write-Host "==> Applying [$Role] changes from worktree to main workspace" -ForegroundColor Cyan
        Apply-WorktreeChangesToMain -WorkDir $targetDir -ChangedFiles $job.ChangedFiles
    }
    Write-Host "==> OpenCode [$Role] completed successfully. Log: $($job.StdoutLog)" -ForegroundColor Green
    exit 0
}

# --- Action: parallel (implementer || tester in isolated persistent worktrees) ---
if ($Action -eq "parallel") {
    if (-not $ImplTaskFile -or -not $TestTaskFile) {
        Write-Error "-ImplTaskFile and -TestTaskFile are required for -Action parallel."
        exit 1
    }
    $resolvedImpl = if (Test-Path $ImplTaskFile) { [System.IO.Path]::GetFullPath($ImplTaskFile) } else { [System.IO.Path]::GetFullPath((Join-Path $RepoRoot $ImplTaskFile)) }
    $resolvedTest = if (Test-Path $TestTaskFile) { [System.IO.Path]::GetFullPath($TestTaskFile) } else { [System.IO.Path]::GetFullPath((Join-Path $RepoRoot $TestTaskFile)) }
    if (-not (Test-Path $resolvedImpl)) { Write-Error "ImplTaskFile not found: $ImplTaskFile"; exit 1 }
    if (-not (Test-Path $resolvedTest)) { Write-Error "TestTaskFile not found: $TestTaskFile"; exit 1 }

    $dirtyMain = @(Get-ChangedFiles -WorkDir $RepoRoot)
    if ($dirtyMain.Count -gt 0) {
        Write-Error "Main workspace has uncommitted changes. Commit or stash before running parallel worktrees."
        exit 1
    }

    $implDir = Ensure-Worktree -WorkerRole "implementer" -TargetCommit $HeadCommit -NoReset:$SkipWorktreeReset
    $testDir = Ensure-Worktree -WorkerRole "tester" -TargetCommit $HeadCommit -NoReset:$SkipWorktreeReset

    $implJob = Start-OpenCodeJob -OpenCodeBin $OpenCodeBin -WorkerRole "implementer" -WorkDir $implDir `
        -ResolvedTaskFile $resolvedImpl -ModelName $Model -ResolvedLogDir $ResolvedLogDir -EmptyStdinPath $EmptyStdinPath
    $testJob = Start-OpenCodeJob -OpenCodeBin $OpenCodeBin -WorkerRole "tester" -WorkDir $testDir `
        -ResolvedTaskFile $resolvedTest -ModelName $Model -ResolvedLogDir $ResolvedLogDir -EmptyStdinPath $EmptyStdinPath

    Wait-OpenCodeJobs -Jobs @($implJob, $testJob) -TimeoutSeconds $TimeoutSec

    $implCode = Verify-JobResult -Job $implJob
    $testCode = Verify-JobResult -Job $testJob

    if ($implCode -eq 0) {
        Write-Host "==> Applying implementer changes to main workspace..." -ForegroundColor Cyan
        Apply-WorktreeChangesToMain -WorkDir $implDir -ChangedFiles $implJob.ChangedFiles
    }
    if ($testCode -eq 0) {
        Write-Host "==> Applying tester changes to main workspace..." -ForegroundColor Cyan
        Apply-WorktreeChangesToMain -WorkDir $testDir -ChangedFiles $testJob.ChangedFiles
    }

    if ($implCode -ne 0 -or $testCode -ne 0) {
        $finalCode = if ($implCode -ne 0) { $implCode } else { $testCode }
        Write-Host "Parallel run partially or fully failed (implementer=$implCode, tester=$testCode)." -ForegroundColor Red
        if ($implCode -eq 0 -and $testCode -ne 0) {
            Write-Host "HINT: implementer changes were already applied. Retry tester only with: -Action run -Role tester -TaskFile <file>" -ForegroundColor Yellow
        } elseif ($testCode -eq 0 -and $implCode -ne 0) {
            Write-Host "HINT: tester changes were already applied. Retry implementer only with: -Action run -Role implementer -TaskFile <file>" -ForegroundColor Yellow
        }
        exit $finalCode
    }

    Write-Host "==> Parallel OpenCode run completed and applied successfully!" -ForegroundColor Green
    exit 0
}
