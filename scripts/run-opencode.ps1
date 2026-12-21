<#
.SYNOPSIS
    Non-interactive OpenCode runner with git worktree isolation, ownership guard,
    multi-shard parallel execution, line-limit guard, and process-tree timeout control
    for vr-overlay swarm workflow.

.DESCRIPTION
    Exit codes:
      0  : Success (all guards passed; changes applied when using worktree mode)
      1  : Environment / argument / manifest validation / OpenCode execution error
      10 : Ownership violation or cross-shard file conflict
      11 : File line-count hard limit violation (> 250 lines)
      12 : Execution timeout (process tree terminated via taskkill /T /F)
#>
[CmdletBinding()]
param(
    [ValidateSet("run", "parallel", "shards", "cleanup-worktrees")]
    [string]$Action = "run",

    [ValidateSet("implementer", "tester")]
    [string]$Role = "implementer",

    [string]$TaskFile = "",
    [string]$ImplTaskFile = "",
    [string]$TestTaskFile = "",

    [string]$ShardsFile = "",
    [string]$ShardName = "",
    [string[]]$AllowedPaths = @(),
    [string]$VerifyCmd = "",
    [switch]$DryRun,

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
$ShardNameRegex = '^[a-z0-9][a-z0-9_-]{0,31}$'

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

function Resolve-RepoFilePath {
    param([string]$InputPath)
    if (-not $InputPath) {
        return ""
    }
    if ([System.IO.Path]::IsPathRooted($InputPath)) {
        return [System.IO.Path]::GetFullPath($InputPath)
    }
    $repoCandidate = [System.IO.Path]::GetFullPath((Join-Path $RepoRoot $InputPath))
    if (Test-Path -LiteralPath $repoCandidate) {
        return $repoCandidate
    }
    if (Test-Path -LiteralPath $InputPath) {
        return [System.IO.Path]::GetFullPath($InputPath)
    }
    return $repoCandidate
}

function Get-WorktreePath {
    param(
        [string]$WorkerRole,
        [string]$Name = ""
    )
    $suffix = if ($Name) {
        $Name
    } elseif ($WorkerRole -eq "implementer") {
        "impl"
    } else {
        "test"
    }
    return (Join-Path $ParentDir "${RepoName}-wt-${suffix}")
}

function Ensure-Worktree {
    param(
        [string]$WorkerRole,
        [string]$TargetCommit,
        [string]$Name = "",
        [switch]$NoReset
    )
    $label = if ($Name) { $Name } else { $WorkerRole }
    $wtPath = Get-WorktreePath -WorkerRole $WorkerRole -Name $Name
    if (-not (Test-Path $wtPath)) {
        Write-Host "==> Creating worktree for $label at $wtPath" -ForegroundColor Cyan
        & git -C $RepoRoot worktree add --detach $wtPath $TargetCommit | Out-Host
        if ($LASTEXITCODE -ne 0) {
            Write-Error "Failed to create git worktree at $wtPath"
            exit 1
        }
    } elseif (-not $NoReset) {
        Write-Host "==> Resetting worktree for $label ($wtPath) to $TargetCommit" -ForegroundColor Cyan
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

function Test-AllowedPathForRole {
    param(
        [string]$WorkerRole,
        [string]$NormalizedPath
    )
    if ($WorkerRole -eq "implementer") {
        $denied = ($NormalizedPath -match '^crates/[^/]+/tests(/|$)' -or $NormalizedPath -match '^tests(/|$)')
        $allowed = (
            $NormalizedPath -match '^crates/[^/]+/src/' -or
            $NormalizedPath -match '^crates/[^/]+/Cargo\.toml$' -or
            $NormalizedPath -eq 'Cargo.toml' -or
            $NormalizedPath -eq 'Cargo.lock' -or
            $NormalizedPath -match '^assets/'
        )
        return (-not $denied -and $allowed)
    } elseif ($WorkerRole -eq "tester") {
        return ($NormalizedPath -match '^crates/[^/]+/tests/')
    }
    return $false
}

function Normalize-AndValidateAllowedPaths {
    param(
        [string]$WorkerRole,
        [string[]]$Paths,
        [string]$ContextLabel = "shard"
    )
    $errors = @()
    $normalized = @()
    if (-not $Paths -or $Paths.Count -eq 0) {
        $errors += "[$ContextLabel] allowed_paths must contain at least one path."
        return @{ Normalized = @(); Errors = $errors }
    }

    $repoPrefix = $RepoRoot.TrimEnd('\', '/') + [System.IO.Path]::DirectorySeparatorChar
    foreach ($raw in $Paths) {
        if ($null -eq $raw -or [string]::IsNullOrWhiteSpace($raw)) {
            $errors += "[$ContextLabel] allowed_paths contains an empty entry."
            continue
        }
        $trimmed = $raw.Trim()
        if ($trimmed -ne $raw) {
            $errors += "[$ContextLabel] allowed_path '$raw' has leading/trailing whitespace."
            continue
        }
        if ($raw.StartsWith("/") -or $raw.StartsWith("\")) {
            $errors += "[$ContextLabel] allowed_path '$raw' must be repository-relative (leading slash disallowed)."
            continue
        }
        if ($raw -match '^[A-Za-z]:' -or $raw.Contains(":")) {
            $errors += "[$ContextLabel] allowed_path '$raw' must not contain drive letters or colons."
            continue
        }

        $norm = ($raw -replace '\\', '/')
        if ($norm -match '(^|/)\.\.(/|$)' -or $norm.Contains("..")) {
            $errors += "[$ContextLabel] allowed_path '$raw' contains forbidden path traversal ('..')."
            continue
        }
        if ($norm -match '(^|/)\.(/|$)') {
            $errors += "[$ContextLabel] allowed_path '$raw' contains forbidden '.' segment."
            continue
        }
        $norm = $norm -replace '/{2,}', '/'

        $resolvedCheck = [System.IO.Path]::GetFullPath((Join-Path $RepoRoot $norm))
        if (-not $resolvedCheck.StartsWith($repoPrefix, [System.StringComparison]::OrdinalIgnoreCase)) {
            $errors += "[$ContextLabel] allowed_path '$raw' resolves outside repository root."
            continue
        }

        if (-not (Test-AllowedPathForRole -WorkerRole $WorkerRole -NormalizedPath $norm)) {
            $errors += "[$ContextLabel] allowed_path '$norm' violates '$WorkerRole' ownership rules (directories must end with '/')."
            continue
        }

        $normalized += $norm
    }

    return @{
        Normalized = $normalized
        Errors     = $errors
    }
}

function Test-AllowedPathsOverlap {
    param(
        [string]$PathA,
        [string]$PathB
    )
    $a = $PathA.ToLowerInvariant()
    $b = $PathB.ToLowerInvariant()
    if ($a -eq $b) { return $true }
    if ($a.EndsWith("/") -and $b.StartsWith($a)) { return $true }
    if ($b.EndsWith("/") -and $a.StartsWith($b)) { return $true }
    if ((-not $a.EndsWith("/")) -and $b.StartsWith($a + "/")) { return $true }
    if ((-not $b.EndsWith("/")) -and $a.StartsWith($b + "/")) { return $true }
    return $false
}

function Load-AndValidateShardsManifest {
    param([string]$ManifestPath)

    $resolvedManifest = Resolve-RepoFilePath -InputPath $ManifestPath
    if (-not $resolvedManifest -or -not (Test-Path -LiteralPath $resolvedManifest -PathType Leaf)) {
        Write-Host "ERROR: ShardsFile not found: $ManifestPath" -ForegroundColor Red
        exit 1
    }

    $rawJson = Get-Content -LiteralPath $resolvedManifest -Raw -Encoding UTF8
    if ([string]::IsNullOrWhiteSpace($rawJson)) {
        Write-Host "ERROR: ShardsFile is empty: $resolvedManifest" -ForegroundColor Red
        exit 1
    }

    try {
        $parsed = $rawJson | ConvertFrom-Json
    } catch {
        Write-Host "ERROR: Failed to parse JSON manifest '$resolvedManifest': $($_.Exception.Message)" -ForegroundColor Red
        exit 1
    }

    $trimmedJson = $rawJson.TrimStart()
    $shardsRaw = @()
    if ($trimmedJson.StartsWith("[")) {
        if ($null -ne $parsed) {
            $shardsRaw = @($parsed)
        }
    } elseif ($trimmedJson.StartsWith("{")) {
        if ($null -eq $parsed -or $null -eq $parsed.PSObject.Properties["shards"]) {
            Write-Host "ERROR: Manifest object must contain a 'shards' array property." -ForegroundColor Red
            exit 1
        }
        if ($null -ne $parsed.shards) {
            $shardsRaw = @($parsed.shards)
        }
    } else {
        Write-Host "ERROR: Manifest root must be a JSON object with 'shards' or a JSON array." -ForegroundColor Red
        exit 1
    }

    if ($shardsRaw.Count -eq 0) {
        Write-Host "ERROR: Manifest must define at least 1 shard." -ForegroundColor Red
        exit 1
    }

    $errors = @()
    $validatedShards = @()
    $seenNames = New-Object 'System.Collections.Generic.HashSet[string]' ([System.StringComparer]::OrdinalIgnoreCase)

    for ($i = 0; $i -lt $shardsRaw.Count; $i++) {
        $entry = $shardsRaw[$i]
        $idxLabel = "shards[$i]"
        if ($null -eq $entry -or -not ($entry -is [PSCustomObject])) {
            $errors += "[$idxLabel] Shard entry must be a JSON object."
            continue
        }

        $nameProp = $entry.PSObject.Properties["name"]
        $nameVal = if ($nameProp -and $null -ne $nameProp.Value) { [string]$nameProp.Value } else { "" }
        if (-not ($nameVal -cmatch $ShardNameRegex)) {
            $errors += "[$idxLabel] Invalid shard name '$nameVal' (must match $ShardNameRegex)."
            $label = $idxLabel
        } else {
            $label = $nameVal
            if (-not $seenNames.Add($nameVal)) {
                $errors += "[$label] Duplicate shard name '$nameVal'."
            }
        }

        $roleProp = $entry.PSObject.Properties["role"]
        $roleVal = if ($roleProp -and $null -ne $roleProp.Value) { [string]$roleProp.Value } else { "" }
        if (-not ($roleVal -ceq "implementer" -or $roleVal -ceq "tester")) {
            $errors += "[$label] Invalid role '$roleVal' (must be 'implementer' or 'tester')."
        }

        $taskProp = $entry.PSObject.Properties["task_file"]
        $taskVal = if ($taskProp -and $null -ne $taskProp.Value) { [string]$taskProp.Value } else { "" }
        $resolvedTask = ""
        if ([string]::IsNullOrWhiteSpace($taskVal)) {
            $errors += "[$label] 'task_file' is required."
        } else {
            $resolvedTask = Resolve-RepoFilePath -InputPath $taskVal
            if (-not (Test-Path -LiteralPath $resolvedTask -PathType Leaf)) {
                $errors += "[$label] task_file not found: '$taskVal' (resolved: '$resolvedTask')."
            }
        }

        $apProp = $entry.PSObject.Properties["allowed_paths"]
        $rawAllowed = @()
        if ($null -eq $apProp -or $null -eq $apProp.Value) {
            $errors += "[$label] 'allowed_paths' is required and must be a non-empty array."
        } elseif (-not ($apProp.Value -is [System.Array])) {
            $errors += "[$label] 'allowed_paths' must be a JSON array of strings."
        } else {
            $rawAllowed = @($apProp.Value | ForEach-Object { if ($null -eq $_) { "" } else { [string]$_ } })
            if ($roleVal -ceq "implementer" -or $roleVal -ceq "tester") {
                $apRes = Normalize-AndValidateAllowedPaths -WorkerRole $roleVal -Paths $rawAllowed -ContextLabel $label
                if ($apRes.Errors.Count -gt 0) {
                    $errors += $apRes.Errors
                }
                $rawAllowed = @($apRes.Normalized)
            }
        }

        $vcProp = $entry.PSObject.Properties["verify_cmd"]
        $verifyVal = if ($vcProp -and $null -ne $vcProp.Value) { ([string]$vcProp.Value).Trim() } else { "" }

        $validatedShards += @{
            Name             = $nameVal
            Role             = $roleVal
            TaskFile         = $taskVal
            ResolvedTaskFile = $resolvedTask
            AllowedPaths     = $rawAllowed
            VerifyCmd        = $verifyVal
            WorktreePath     = (Get-WorktreePath -WorkerRole $roleVal -Name $nameVal)
        }
    }

    # Cross-shard allowed_paths overlap check (including prefix overlaps)
    for ($a = 0; $a -lt $validatedShards.Count; $a++) {
        for ($b = $a + 1; $b -lt $validatedShards.Count; $b++) {
            $sa = $validatedShards[$a]
            $sb = $validatedShards[$b]
            foreach ($pa in $sa.AllowedPaths) {
                foreach ($pb in $sb.AllowedPaths) {
                    if (Test-AllowedPathsOverlap -PathA $pa -PathB $pb) {
                        $errors += "Allowed path conflict between shard '$($sa.Name)' ('$pa') and shard '$($sb.Name)' ('$pb')."
                    }
                }
            }
        }
    }

    if ($errors.Count -gt 0) {
        Write-Host "ERROR: Shards manifest validation failed ($($errors.Count) issue(s)):" -ForegroundColor Red
        foreach ($err in $errors) {
            Write-Host "    - $err" -ForegroundColor Red
        }
        exit 1
    }

    return @{
        ManifestPath = $resolvedManifest
        Shards       = $validatedShards
    }
}

function Start-OpenCodeJob {
    param(
        [hashtable]$OpenCodeBin,
        [string]$WorkerRole,
        [string]$WorkDir,
        [string]$ResolvedTaskFile,
        [string]$ModelName,
        [string]$ResolvedLogDir,
        [string]$EmptyStdinPath,
        [string]$Name = "",
        [string]$OrigTaskFile = "",
        [string[]]$AllowedPathList = @(),
        [string]$VerifyCommand = ""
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

    $label = if ($Name) { $Name } else { $WorkerRole }
    $stamp = Get-Date -Format "yyyyMMdd-HHmmss"
    $stdoutLog = Join-Path $ResolvedLogDir "${stamp}-${label}.stdout.log"
    $stderrLog = Join-Path $ResolvedLogDir "${stamp}-${label}.stderr.log"

    $ownershipClause = if ($AllowedPathList -and $AllowedPathList.Count -gt 0) {
        $joinedPaths = ($AllowedPathList -join ", ")
        "Strictly restrict all file edits/creations to these allowed paths ONLY: [$joinedPaths]. Do NOT modify or create any file outside these paths."
    } elseif ($WorkerRole -eq "implementer") {
        "Implement all requirements strictly within implementer file ownership (NO tests/** edits)."
    } else {
        "Write spec-driven black-box tests strictly within tester file ownership (crates/*/tests/** ONLY; NO src/**, Cargo.toml, or assets/** edits)."
    }

    $verifyClause = if ($VerifyCommand) {
        "Run ONLY 'cargo fmt --all' and the specified verify command: '$VerifyCommand' (do NOT run fixed workspace --all-targets checks)."
    } elseif ($WorkerRole -eq "implementer") {
        "Run 'cargo fmt --all', 'cargo check --workspace --all-targets', and 'cargo clippy --workspace --all-targets -- -D warnings' before finishing."
    } else {
        "Run 'cargo fmt --all' before finishing."
    }

    $commonDiscipline = "Design new or modified .rs files from the start targeting 150-180 lines (200 soft / 250 hard limit) by splitting modules early. Once completion criteria and the specified verification pass, exit immediately without exploring other worktrees or performing unnecessary re-checks."

    $prompt = "You are the $WorkerRole role (shard: $label). Read AGENTS.md, the attached role skill file, and the attached task file. $ownershipClause $commonDiscipline $verifyClause"

    $ocArgs = @(
        "run",
        "--auto",
        "--archived",
        "--standalone",
        "--format", "json",
        "-m", $ModelName,
        "--title", "swarm-${label}-${stamp}",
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
    Write-Host "==> Starting OpenCode [$label / $WorkerRole] (model: $ModelName, dir: $WorkDir)" -ForegroundColor Cyan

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
        Label        = $label
        ShardName    = $Name
        Role         = $WorkerRole
        WorkDir      = $WorkDir
        TaskFile     = $(if ($OrigTaskFile) { $OrigTaskFile } else { $ResolvedTaskFile })
        AllowedPaths = @($AllowedPathList)
        VerifyCmd    = $VerifyCommand
        Process      = $proc
        StdoutLog    = $stdoutLog
        StderrLog    = $stderrLog
        StartTime    = Get-Date
        TimedOut     = $false
        ChangedFiles = @()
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
                $lbl = if ($job.Label) { $job.Label } else { $job.Role }
                Write-Warning "OpenCode [$lbl] timed out after ${TimeoutSeconds}s. Terminating process tree (PID $($job.Process.Id))..."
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
            if ([string]::IsNullOrWhiteSpace($line)) { continue }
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

function Test-ShardAllowedPaths {
    param(
        [string[]]$AllowedPathList,
        [string[]]$ChangedFiles
    )
    $violations = @()
    foreach ($f in $ChangedFiles) {
        $matched = $false
        foreach ($ap in $AllowedPathList) {
            if ($ap.EndsWith("/")) {
                if ($f.StartsWith($ap, [System.StringComparison]::OrdinalIgnoreCase)) {
                    $matched = $true
                    break
                }
            } else {
                if ($f.Equals($ap, [System.StringComparison]::OrdinalIgnoreCase)) {
                    $matched = $true
                    break
                }
            }
        }
        if (-not $matched) {
            $violations += $f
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
    $lbl = if ($Job.Label) { $Job.Label } else { $Job.Role }
    if ($Job.TimedOut) {
        Write-Host "ERROR [$lbl]: Timed out. Logs: $($Job.StdoutLog)" -ForegroundColor Red
        return 12
    }
    if ($Job.Process.ExitCode -ne 0) {
        Write-Host "ERROR [$lbl]: OpenCode exited with code $($Job.Process.ExitCode). Stderr: $($Job.StderrLog)" -ForegroundColor Red
        return 1
    }

    $changed = if ($null -ne $BeforeSnapshot) {
        @(Get-DeltaChangedFiles -WorkDir $Job.WorkDir -BeforeSnapshot $BeforeSnapshot)
    } else {
        @(Get-ChangedFiles -WorkDir $Job.WorkDir)
    }
    $Job.ChangedFiles = $changed
    Write-Host "==> [$lbl] Changed files ($($changed.Count)):" -ForegroundColor Green
    foreach ($f in $changed) {
        Write-Host "    $f"
    }

    $ownershipViolations = @(Test-Ownership -WorkerRole $Job.Role -ChangedFiles $changed)
    if ($ownershipViolations.Count -gt 0) {
        Write-Host "ERROR [$lbl]: Role ownership violation detected!" -ForegroundColor Red
        foreach ($v in $ownershipViolations) {
            Write-Host "    DISALLOWED: $v" -ForegroundColor Red
        }
        return 10
    }

    if ($Job.AllowedPaths -and $Job.AllowedPaths.Count -gt 0) {
        $scopeViolations = @(Test-ShardAllowedPaths -AllowedPathList $Job.AllowedPaths -ChangedFiles $changed)
        if ($scopeViolations.Count -gt 0) {
            Write-Host "ERROR [$lbl]: Shard allowed_paths violation detected!" -ForegroundColor Red
            foreach ($v in $scopeViolations) {
                Write-Host "    OUT OF SCOPE: $v" -ForegroundColor Red
            }
            return 10
        }
    }

    $lineViolations = @(Test-LineLimits -WorkDir $Job.WorkDir -ChangedFiles $changed)
    if ($lineViolations.Count -gt 0) {
        Write-Host "ERROR [$lbl]: Line limit (> 250) violation detected!" -ForegroundColor Red
        foreach ($v in $lineViolations) {
            Write-Host "    $v" -ForegroundColor Red
        }
        return 11
    }

    return 0
}

function Format-ShardRetryHint {
    param([hashtable]$Job)
    $parts = @(
        "powershell -ExecutionPolicy Bypass -File scripts/run-opencode.ps1",
        "-Action run",
        "-Role $($Job.Role)"
    )
    if ($Job.ShardName) {
        $parts += "-ShardName $($Job.ShardName)"
    }
    $parts += "-TaskFile $(Quote-Arg $Job.TaskFile)"
    $parts += "-UseWorktree -ApplyToMain"
    if ($Job.AllowedPaths -and $Job.AllowedPaths.Count -gt 0) {
        $quotedPaths = ($Job.AllowedPaths | ForEach-Object { '"' + $_ + '"' }) -join ","
        $parts += "-AllowedPaths $quotedPaths"
    }
    if ($Job.VerifyCmd) {
        $parts += "-VerifyCmd $(Quote-Arg $Job.VerifyCmd)"
    }
    return ($parts -join " ")
}

# --- Action: cleanup-worktrees ---
if ($Action -eq "cleanup-worktrees") {
    $targetPrefix = "${RepoName}-wt-"
    $registeredWts = New-Object 'System.Collections.Generic.HashSet[string]' ([System.StringComparer]::OrdinalIgnoreCase)

    $wtLines = & git -C $RepoRoot worktree list --porcelain
    if ($LASTEXITCODE -eq 0) {
        foreach ($line in $wtLines) {
            if ($line -match '^worktree\s+(.+)$') {
                $full = [System.IO.Path]::GetFullPath($Matches[1].Trim())
                if ($full.Equals($RepoRoot, [System.StringComparison]::OrdinalIgnoreCase)) {
                    continue
                }
                $wtParent = Split-Path -Parent $full
                $wtLeaf = Split-Path -Leaf $full
                if ($wtParent.Equals($ParentDir, [System.StringComparison]::OrdinalIgnoreCase) -and
                    $wtLeaf.StartsWith($targetPrefix, [System.StringComparison]::OrdinalIgnoreCase)) {
                    [void]$registeredWts.Add($full)
                }
            }
        }
    }

    # Also include legacy impl/test and any leftover sibling worktree directories with a .git worktree file
    $allTargets = New-Object 'System.Collections.Generic.HashSet[string]' ([System.StringComparer]::OrdinalIgnoreCase)
    foreach ($wt in $registeredWts) {
        [void]$allTargets.Add($wt)
    }
    foreach ($r in @("implementer", "tester")) {
        $legacyWt = Get-WorktreePath -WorkerRole $r
        if (Test-Path -LiteralPath $legacyWt) {
            [void]$allTargets.Add([System.IO.Path]::GetFullPath($legacyWt))
        }
    }
    $siblingDirs = Get-ChildItem -LiteralPath $ParentDir -Directory -Filter "${RepoName}-wt-*" -ErrorAction SilentlyContinue
    foreach ($dir in $siblingDirs) {
        $gitMarker = Join-Path $dir.FullName ".git"
        if (Test-Path -LiteralPath $gitMarker -PathType Leaf) {
            [void]$allTargets.Add([System.IO.Path]::GetFullPath($dir.FullName))
        }
    }

    if ($allTargets.Count -eq 0) {
        Write-Host "==> No shard/worker worktrees found matching '${targetPrefix}*'." -ForegroundColor Cyan
    } else {
        foreach ($wt in ($allTargets | Sort-Object)) {
            if ($registeredWts.Contains($wt)) {
                Write-Host "==> Removing worktree $wt" -ForegroundColor Cyan
                & git -C $RepoRoot worktree remove --force $wt
            } elseif (Test-Path -LiteralPath $wt) {
                Write-Host "==> Removing unregistered leftover worktree directory $wt" -ForegroundColor Yellow
                Remove-Item -LiteralPath $wt -Recurse -Force
            }
        }
    }
    & git -C $RepoRoot worktree prune
    exit 0
}

# --- Action: shards (multi-shard parallel execution) ---
if ($Action -eq "shards") {
    if (-not $ShardsFile) {
        Write-Host "ERROR: -ShardsFile is required for -Action shards." -ForegroundColor Red
        exit 1
    }

    $manifest = Load-AndValidateShardsManifest -ManifestPath $ShardsFile
    $shards = $manifest.Shards
    $dirtyMain = @(Get-ChangedFiles -WorkDir $RepoRoot)

    if ($DryRun) {
        Write-Host "==> DryRun: OpenCode multi-shard plan" -ForegroundColor Cyan
        Write-Host "    Manifest : $($manifest.ManifestPath)"
        Write-Host "    Shards   : $($shards.Count)"
        Write-Host "    Model    : $Model"
        Write-Host "    Timeout  : ${TimeoutSec}s"
        if ($dirtyMain.Count -gt 0) {
            Write-Warning "Main workspace has $($dirtyMain.Count) uncommitted change(s). Commit or stash before running without -DryRun."
        } else {
            Write-Host "    Workspace: clean" -ForegroundColor Green
        }
        foreach ($s in $shards) {
            Write-Host "  - [$($s.Name)] role=$($s.Role)" -ForegroundColor Green
            Write-Host "      task_file     : $($s.ResolvedTaskFile)"
            Write-Host "      worktree      : $($s.WorktreePath)"
            Write-Host "      allowed_paths : $($s.AllowedPaths -join ', ')"
            if ($s.VerifyCmd) {
                Write-Host "      verify_cmd    : $($s.VerifyCmd)"
            }
        }
        Write-Host "==> DryRun validation passed ($($shards.Count) shards, 0 conflicts)." -ForegroundColor Green
        exit 0
    }

    if ($dirtyMain.Count -gt 0) {
        Write-Error "Main workspace has uncommitted changes ($($dirtyMain.Count) files). Commit or stash before running -Action shards."
        exit 1
    }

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

    $jobs = @()
    foreach ($s in $shards) {
        $wtDir = Ensure-Worktree -WorkerRole $s.Role -Name $s.Name -TargetCommit $HeadCommit -NoReset:$SkipWorktreeReset
        $job = Start-OpenCodeJob -OpenCodeBin $OpenCodeBin -WorkerRole $s.Role -Name $s.Name `
            -WorkDir $wtDir -ResolvedTaskFile $s.ResolvedTaskFile -OrigTaskFile $s.TaskFile `
            -AllowedPathList $s.AllowedPaths -VerifyCommand $s.VerifyCmd `
            -ModelName $Model -ResolvedLogDir $ResolvedLogDir -EmptyStdinPath $EmptyStdinPath
        $jobs += $job
    }

    Wait-OpenCodeJobs -Jobs $jobs -TimeoutSeconds $TimeoutSec

    $results = @()
    foreach ($job in $jobs) {
        $code = Verify-JobResult -Job $job
        $results += @{ Job = $job; Code = $code }
    }

    $succeeded = @($results | Where-Object { $_.Code -eq 0 })
    $failed = @($results | Where-Object { $_.Code -ne 0 })

    # Re-check for any overlapping modified files across succeeded shards before applying
    $fileOwners = @{}
    $fileConflicts = @()
    foreach ($r in $succeeded) {
        foreach ($f in $r.Job.ChangedFiles) {
            $key = $f.ToLowerInvariant()
            if ($fileOwners.ContainsKey($key)) {
                $fileConflicts += "$f (modified by both '$($fileOwners[$key])' and '$($r.Job.Label)')"
            } else {
                $fileOwners[$key] = $r.Job.Label
            }
        }
    }
    if ($fileConflicts.Count -gt 0) {
        Write-Host "ERROR: Cross-shard file conflict detected among succeeded shards! Aborting apply." -ForegroundColor Red
        foreach ($c in $fileConflicts) {
            Write-Host "    CONFLICT: $c" -ForegroundColor Red
        }
        exit 10
    }

    foreach ($r in $succeeded) {
        Write-Host "==> Applying shard [$($r.Job.Label)] changes ($($r.Job.ChangedFiles.Count) files) to main workspace..." -ForegroundColor Cyan
        Apply-WorktreeChangesToMain -WorkDir $r.Job.WorkDir -ChangedFiles $r.Job.ChangedFiles
    }

    if ($failed.Count -gt 0) {
        $finalCode = $failed[0].Code
        Write-Host "Shards run completed with failures (succeeded=$($succeeded.Count), failed=$($failed.Count))." -ForegroundColor Red
        if ($succeeded.Count -gt 0) {
            $appliedNames = ($succeeded | ForEach-Object { $_.Job.Label }) -join ", "
            Write-Host "HINT: Applied succeeded shard(s): [$appliedNames]" -ForegroundColor Yellow
        }
        foreach ($fItem in $failed) {
            $hintCmd = Format-ShardRetryHint -Job $fItem.Job
            Write-Host "HINT: Shard '$($fItem.Job.Label)' failed (exit=$($fItem.Code)). Retry individually with:" -ForegroundColor Yellow
            Write-Host "    $hintCmd" -ForegroundColor Yellow
        }
        exit $finalCode
    }

    Write-Host "==> All $($succeeded.Count) OpenCode shards completed and applied successfully!" -ForegroundColor Green
    exit 0
}

# --- Action: run (single role / single shard) ---
if ($Action -eq "run") {
    if (-not $TaskFile) {
        Write-Error "-TaskFile is required for -Action run."
        exit 1
    }
    if ($ShardName -and -not ($ShardName -cmatch $ShardNameRegex)) {
        Write-Host "ERROR: Invalid -ShardName '$ShardName' (must match $ShardNameRegex)." -ForegroundColor Red
        exit 1
    }

    $ResolvedTask = Resolve-RepoFilePath -InputPath $TaskFile
    if (-not (Test-Path -LiteralPath $ResolvedTask -PathType Leaf)) {
        Write-Error "TaskFile not found: $TaskFile"
        exit 1
    }

    $normalizedAllowed = @()
    if ($AllowedPaths -and $AllowedPaths.Count -gt 0) {
        $ctxLabel = if ($ShardName) { $ShardName } else { $Role }
        $apRes = Normalize-AndValidateAllowedPaths -WorkerRole $Role -Paths $AllowedPaths -ContextLabel $ctxLabel
        if ($apRes.Errors.Count -gt 0) {
            Write-Host "ERROR: Invalid -AllowedPaths:" -ForegroundColor Red
            foreach ($err in $apRes.Errors) {
                Write-Host "    - $err" -ForegroundColor Red
            }
            exit 1
        }
        $normalizedAllowed = @($apRes.Normalized)
    }

    if ($DryRun) {
        $label = if ($ShardName) { $ShardName } else { $Role }
        $planDir = if ($UseWorktree) { Get-WorktreePath -WorkerRole $Role -Name $ShardName } else { $RepoRoot }
        Write-Host "==> DryRun: OpenCode single-run plan" -ForegroundColor Cyan
        Write-Host "    Shard         : $label (role=$Role)"
        Write-Host "    TaskFile      : $ResolvedTask"
        Write-Host "    WorkDir       : $planDir"
        Write-Host "    Model         : $Model"
        Write-Host "    Timeout       : ${TimeoutSec}s"
        if ($normalizedAllowed.Count -gt 0) {
            Write-Host "    AllowedPaths  : $($normalizedAllowed -join ', ')"
        }
        if ($VerifyCmd) {
            Write-Host "    VerifyCmd     : $VerifyCmd"
        }
        Write-Host "==> DryRun validation passed." -ForegroundColor Green
        exit 0
    }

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

    $targetDir = if ($UseWorktree) {
        Ensure-Worktree -WorkerRole $Role -Name $ShardName -TargetCommit $HeadCommit -NoReset:$SkipWorktreeReset
    } else {
        $RepoRoot
    }

    $beforeSnap = if ($UseWorktree -and -not $SkipWorktreeReset) { $null } else { Get-WorkDirSnapshot -WorkDir $targetDir }

    $job = Start-OpenCodeJob -OpenCodeBin $OpenCodeBin -WorkerRole $Role -Name $ShardName -WorkDir $targetDir `
        -ResolvedTaskFile $ResolvedTask -OrigTaskFile $TaskFile `
        -AllowedPathList $normalizedAllowed -VerifyCommand $VerifyCmd `
        -ModelName $Model -ResolvedLogDir $ResolvedLogDir -EmptyStdinPath $EmptyStdinPath
    Wait-OpenCodeJobs -Jobs @($job) -TimeoutSeconds $TimeoutSec
    $code = Verify-JobResult -Job $job -BeforeSnapshot $beforeSnap
    if ($code -ne 0) {
        exit $code
    }

    if ($UseWorktree -and $ApplyToMain) {
        Write-Host "==> Applying [$($job.Label)] changes from worktree to main workspace" -ForegroundColor Cyan
        Apply-WorktreeChangesToMain -WorkDir $targetDir -ChangedFiles $job.ChangedFiles
    }
    Write-Host "==> OpenCode [$($job.Label)] completed successfully. Log: $($job.StdoutLog)" -ForegroundColor Green
    exit 0
}

# --- Action: parallel (implementer || tester in isolated persistent worktrees) ---
if ($Action -eq "parallel") {
    if (-not $ImplTaskFile -or -not $TestTaskFile) {
        Write-Error "-ImplTaskFile and -TestTaskFile are required for -Action parallel."
        exit 1
    }
    $resolvedImpl = Resolve-RepoFilePath -InputPath $ImplTaskFile
    $resolvedTest = Resolve-RepoFilePath -InputPath $TestTaskFile
    if (-not (Test-Path -LiteralPath $resolvedImpl -PathType Leaf)) { Write-Error "ImplTaskFile not found: $ImplTaskFile"; exit 1 }
    if (-not (Test-Path -LiteralPath $resolvedTest -PathType Leaf)) { Write-Error "TestTaskFile not found: $TestTaskFile"; exit 1 }

    $dirtyMain = @(Get-ChangedFiles -WorkDir $RepoRoot)
    if ($DryRun) {
        Write-Host "==> DryRun: OpenCode parallel plan" -ForegroundColor Cyan
        Write-Host "    Implementer Task : $resolvedImpl"
        Write-Host "    Tester Task      : $resolvedTest"
        if ($dirtyMain.Count -gt 0) {
            Write-Warning "Main workspace has $($dirtyMain.Count) uncommitted change(s)."
        }
        Write-Host "==> DryRun validation passed." -ForegroundColor Green
        exit 0
    }

    if ($dirtyMain.Count -gt 0) {
        Write-Error "Main workspace has uncommitted changes. Commit or stash before running parallel worktrees."
        exit 1
    }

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

    $implDir = Ensure-Worktree -WorkerRole "implementer" -TargetCommit $HeadCommit -NoReset:$SkipWorktreeReset
    $testDir = Ensure-Worktree -WorkerRole "tester" -TargetCommit $HeadCommit -NoReset:$SkipWorktreeReset

    $implJob = Start-OpenCodeJob -OpenCodeBin $OpenCodeBin -WorkerRole "implementer" -WorkDir $implDir `
        -ResolvedTaskFile $resolvedImpl -OrigTaskFile $ImplTaskFile `
        -ModelName $Model -ResolvedLogDir $ResolvedLogDir -EmptyStdinPath $EmptyStdinPath
    $testJob = Start-OpenCodeJob -OpenCodeBin $OpenCodeBin -WorkerRole "tester" -WorkDir $testDir `
        -ResolvedTaskFile $resolvedTest -OrigTaskFile $TestTaskFile `
        -ModelName $Model -ResolvedLogDir $ResolvedLogDir -EmptyStdinPath $EmptyStdinPath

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
