$ErrorActionPreference = "Stop"

# Auto-load MSVC x64 linker environment when PATH misses MSVC link.exe or resolves to GNU coreutils
. "$PSScriptRoot\msvc_env.ps1"
Ensure-MsvcLinkerEnv

# Warn if PATH still resolves link.exe to GNU coreutils (Git/MSYS) or misses MSVC link.exe
$gnuLinkWarning = $null
$linkCmd = Get-Command "link.exe" -ErrorAction SilentlyContinue
if (-not $linkCmd) {
    Write-Warning "MSVC link.exe was not found on PATH (rustc will attempt VS auto-detection; if linking fails, load vcvars64.bat)."
} elseif ($linkCmd.Source -match '(?i)(\\Git\\usr\\bin\\link\.exe$|\\msys.*\\usr\\bin\\link\.exe$)') {
    $gnuLinkWarning = "PATH resolves link.exe to '$($linkCmd.Source)' (GNU coreutils). If linking fails, load Visual Studio vcvars64.bat so MSVC link.exe precedes Git/MSYS in PATH."
    Write-Warning $gnuLinkWarning
}

function Invoke-Step {
    param([string]$Name, [scriptblock]$Action)
    Write-Host "`n==> $Name" -ForegroundColor Cyan
    & $Action
    if ($LASTEXITCODE -ne 0) {
        if ($gnuLinkWarning) {
            Write-Warning $gnuLinkWarning
        }
        Write-Error "Failed at step: $Name (exit code: $LASTEXITCODE)"
        exit $LASTEXITCODE
    }
}

Invoke-Step "cargo fmt --check" {
    cargo fmt --all -- --check
}

Invoke-Step "cargo clippy" {
    cargo clippy --workspace --all-targets -- -D warnings
}

Invoke-Step "cargo test" {
    cargo test --workspace
}

if (Test-Path "crates/domain/tests/zero_alloc.rs") {
    Invoke-Step "domain zero_alloc test" {
        cargo test -p domain --test zero_alloc -- --test-threads=1
    }
}

Write-Host "`n==> File line-count check (soft: 200, hard: 250)" -ForegroundColor Cyan
$exemptPattern = '(keyboard_layout[\\/](jis|us)(_(min|compact|full))?\.rs$|openvr_capi\.rs$)'
$hardViolations = @()

Get-ChildItem -Path "crates" -Filter "*.rs" -Recurse | ForEach-Object {
    $relPath = Resolve-Path -Relative $_.FullName
    if ($relPath -match $exemptPattern) {
        return
    }
    $lines = @(Get-Content $_.FullName).Count
    if ($lines -gt 250) {
        $hardViolations += "${relPath}: $lines lines (> 250 hard limit)"
    } elseif ($lines -gt 200) {
        Write-Warning "${relPath}: $lines lines (> 200 soft limit)"
    }
}

if ($hardViolations.Count -gt 0) {
    $hardViolations | ForEach-Object { Write-Host "ERROR: $_" -ForegroundColor Red }
    exit 1
}

Write-Host "`n==> AppState field-count check (soft: 22, hard: 24)" -ForegroundColor Cyan
$appStateSrc = Get-Content "crates/domain/src/state/mod.rs" -Raw
$appStateMatch = [regex]::Match($appStateSrc, 'pub struct AppState \{(.*?)\r?\n\}', [System.Text.RegularExpressions.RegexOptions]::Singleline)
if (-not $appStateMatch.Success) {
    Write-Error "Failed to parse AppState definition in crates/domain/src/state/mod.rs"
    exit 1
}
$appStateFields = [regex]::Matches($appStateMatch.Groups[1].Value, '(?m)^\s*(?:pub(?:\([^)]*\))?\s+)?\w+\s*:').Count
if ($appStateFields -eq 0) {
    Write-Error "Failed to count fields in AppState (parsed 0)"
    exit 1
}
Write-Host "AppState fields: $appStateFields / 24 (soft: 22)"
if ($appStateFields -gt 24) {
    Write-Error "AppState has too many fields ($appStateFields > 24). Split related fields into cohesive sub-structs (e.g. HandInputState)."
    exit 1
} elseif ($appStateFields -gt 22) {
    Write-Warning "AppState field count exceeds soft limit ($appStateFields > 22). Consider extracting a cohesive sub-struct."
}

Write-Host "`n==> Domain purity & forbidden dependencies check" -ForegroundColor Cyan
$purityErrors = @()
$domainCargo = Get-Content "crates/domain/Cargo.toml" -Raw
$domainDepsMatch = [regex]::Match($domainCargo, '(?ms)^\[dependencies\]\s*(.*?)(?=^\[|\z)')
if ($domainDepsMatch.Success) {
    $domainDeps = $domainDepsMatch.Groups[1].Value
    $forbiddenDomainDeps = @('windows', 'libloading', 'notify', 'tokio', 'ovr_overlay', 'vr-openvr', 'platform-win', 'ui-renderer', 'app')
    foreach ($dep in $forbiddenDomainDeps) {
        if ([regex]::IsMatch($domainDeps, "(?m)^\s*$([regex]::Escape($dep))\s*=")) {
            $purityErrors += "crates/domain/Cargo.toml contains forbidden dependency '$dep'"
        }
    }
} else {
    $purityErrors += "Failed to locate [dependencies] section in crates/domain/Cargo.toml"
}

$cargoTomls = @("Cargo.toml") + (Get-ChildItem -Path "crates" -Filter "Cargo.toml" -Depth 1 | ForEach-Object { Resolve-Path -Relative $_.FullName })
foreach ($toml in $cargoTomls) {
    $tomlRaw = Get-Content $toml -Raw
    foreach ($m in [regex]::Matches($tomlRaw, '(?m)^\s*(ovr_overlay|notify)\s*=')) {
        $purityErrors += "${toml} contains forbidden dependency '$($m.Groups[1].Value)'"
    }
}

$forbiddenDomainIoRegex = [regex]::new('std::(?:fs|net|process|time::(?:SystemTime|Instant))|\b(?:SystemTime|Instant)\b', [System.Text.RegularExpressions.RegexOptions]::None)
Get-ChildItem -Path "crates/domain/src" -Filter "*.rs" -Recurse | ForEach-Object {
    $relPath = Resolve-Path -Relative $_.FullName
    $raw = Get-Content $_.FullName -Raw
    $noComments = [regex]::Replace($raw, '(?m)//.*$', '')
    foreach ($m in $forbiddenDomainIoRegex.Matches($noComments)) {
        $purityErrors += "${relPath}: forbidden I/O or wall-clock token '$($m.Value)'"
    }
}

if ($purityErrors.Count -gt 0) {
    $purityErrors | ForEach-Object { Write-Host "ERROR: $_" -ForegroundColor Red }
    exit 1
}

Write-Host "`n==> Test file naming check" -ForegroundColor Cyan
$badTestNames = @()
Get-ChildItem -Path "crates" -Filter "*.rs" -Recurse | Where-Object { $_.FullName -match '\\tests\\' } | ForEach-Object {
    if ($_.Name -match '^(pack\d*_|pack_[a-z]_|pr_[a-z0-9]+_|task_)') {
        $badTestNames += (Resolve-Path -Relative $_.FullName)
    }
}
if ($badTestNames.Count -gt 0) {
    $badTestNames | ForEach-Object { Write-Host "ERROR: Task/PR-prefixed test filename not allowed: $_" -ForegroundColor Red }
    exit 1
}

Write-Host "`n==> Production code ratchets (clippy allows & unwrap/expect)" -ForegroundColor Cyan
$maxClippyAllows = 33
$maxProdUnwrapExpect = 16
$clippyAllowCount = 0
$prodUnwrapCount = 0
$prodExpectCount = 0

Get-ChildItem -Path "crates" -Filter "*.rs" -Recurse | Where-Object {
    $_.FullName -match '\\src\\' -and $_.Name -notmatch '(_tests|tests)\.rs$'
} | ForEach-Object {
    $raw = Get-Content $_.FullName -Raw
    $prod = ($raw -split '(?m)^\s*#\[cfg\(test\)\]')[0]
    $prod = [regex]::Replace($prod, '(?m)//.*$', '')
    $clippyAllowCount += [regex]::Matches($prod, '#\[allow\(clippy::').Count
    $prodUnwrapCount += [regex]::Matches($prod, '\.unwrap\(').Count
    $prodExpectCount += [regex]::Matches($prod, '\.expect\(').Count
}

$prodTotalUnwrapExpect = $prodUnwrapCount + $prodExpectCount
Write-Host "#[allow(clippy::...)]: $clippyAllowCount / $maxClippyAllows"
Write-Host "Production unwrap/expect: $prodTotalUnwrapExpect / $maxProdUnwrapExpect (unwrap: $prodUnwrapCount, expect: $prodExpectCount)"

$ratchetErrors = @()
if ($clippyAllowCount -gt $maxClippyAllows) {
    $ratchetErrors += "#[allow(clippy::...)] count increased ($clippyAllowCount > $maxClippyAllows). Fix the lint instead of suppressing it."
} elseif ($clippyAllowCount -lt $maxClippyAllows) {
    Write-Host "NOTE: #[allow(clippy::...)] dropped to $clippyAllowCount (< $maxClippyAllows). Consider lowering `$maxClippyAllows." -ForegroundColor Yellow
}
if ($prodUnwrapCount -gt 0) {
    $ratchetErrors += "Production src/ contains .unwrap() calls ($prodUnwrapCount > 0). Handle errors explicitly instead."
}
if ($prodTotalUnwrapExpect -gt $maxProdUnwrapExpect) {
    $ratchetErrors += "Production .unwrap()/.expect() count increased ($prodTotalUnwrapExpect > $maxProdUnwrapExpect). Handle errors explicitly instead."
} elseif ($prodTotalUnwrapExpect -lt $maxProdUnwrapExpect) {
    Write-Host "NOTE: Production unwrap/expect dropped to $prodTotalUnwrapExpect (< $maxProdUnwrapExpect). Consider lowering `$maxProdUnwrapExpect." -ForegroundColor Yellow
}

if ($ratchetErrors.Count -gt 0) {
    $ratchetErrors | ForEach-Object { Write-Host "ERROR: $_" -ForegroundColor Red }
    exit 1
}

Write-Host "`nAll quality gates passed!" -ForegroundColor Green
