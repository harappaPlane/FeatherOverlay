$ErrorActionPreference = "Stop"

# Warn if PATH resolves link.exe to GNU coreutils (Git/MSYS) or misses MSVC link.exe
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

Write-Host "`nAll quality gates passed!" -ForegroundColor Green
