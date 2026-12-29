[CmdletBinding()]
param(
    [switch]$NoPause
)

$ErrorActionPreference = "Stop"
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8

function Resolve-AppRoot {
    $candidates = @(
        (Split-Path -Parent $PSScriptRoot),
        $PSScriptRoot
    )
    foreach ($dir in $candidates) {
        if ($dir -and (Test-Path -LiteralPath (Join-Path $dir "FeatherOverlay.exe") -PathType Leaf)) {
            return (Resolve-Path -LiteralPath $dir).Path
        }
    }
    return (Resolve-Path -LiteralPath (Split-Path -Parent $PSScriptRoot)).Path
}

function Pause-IfNeeded {
    if (-not $NoPause) {
        Write-Host ""
        Read-Host "Press Enter to close / Enter キーで閉じます" | Out-Null
    }
}

$AppRoot = Resolve-AppRoot
$ExePath = Join-Path $AppRoot "FeatherOverlay.exe"
$VrManifest = Join-Path $AppRoot "assets\manifest.vrmanifest"

Write-Host "========================================" -ForegroundColor Cyan
Write-Host " FeatherOverlay Setup" -ForegroundColor Cyan
Write-Host " Root: $AppRoot" -ForegroundColor DarkGray
Write-Host "========================================" -ForegroundColor Cyan

$exitCode = 0

Write-Host "`n[1/1] Registering SteamVR manifest (auto-launch)..." -ForegroundColor Cyan
if (-not (Test-Path -LiteralPath $ExePath -PathType Leaf)) {
    Write-Host "  ERROR: FeatherOverlay.exe not found in $AppRoot." -ForegroundColor Red
    Write-Host "  Please run this script from the built/extracted FeatherOverlay folder." -ForegroundColor Yellow
    $exitCode = 1
} elseif (-not (Test-Path -LiteralPath $VrManifest -PathType Leaf)) {
    Write-Host "  ERROR: SteamVR manifest not found: $VrManifest" -ForegroundColor Red
    $exitCode = 1
} else {
    try {
        & $ExePath --register-manifest --manifest $VrManifest
        if ($LASTEXITCODE -eq 0) {
            Write-Host "  OK: SteamVR manifest registered." -ForegroundColor Green
        } else {
            Write-Host "  SKIPPED/FAILED (exit=$LASTEXITCODE). If SteamVR is not running, start SteamVR and re-run setup.bat." -ForegroundColor Yellow
            $exitCode = 1
        }
    } catch {
        Write-Host "  FAILED: $($_.Exception.Message)" -ForegroundColor Red
        $exitCode = 1
    }
}

Write-Host "`nNote: Windows notifications work without package registration or Developer Mode." -ForegroundColor Gray
Write-Host "If notifications do not appear, check Windows Settings > Privacy & security > Notifications." -ForegroundColor Gray
Write-Host "（Windows 通知はパッケージ登録・開発者モード不要です。届かない場合は 設定 > プライバシーとセキュリティ > 通知 を確認してください）" -ForegroundColor Gray

Write-Host ""
if ($exitCode -eq 0) {
    Write-Host "Setup finished." -ForegroundColor Green
} else {
    Write-Host "Setup finished with warnings/errors (exit=$exitCode)." -ForegroundColor Yellow
}
Pause-IfNeeded
exit $exitCode
