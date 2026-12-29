[CmdletBinding()]
param(
    [switch]$Uninstall,
    [switch]$SkipSteamVr,
    [switch]$SkipNotifications,
    [switch]$NoPause
)

$ErrorActionPreference = "Stop"
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8

$PackageName = "FeatherOverlay.Desktop"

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

function Test-DeveloperModeEnabled {
    try {
        $regPath = "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock"
        $val = Get-ItemPropertyValue -LiteralPath $regPath -Name "AllowDevelopmentWithoutDevLicense" -ErrorAction Stop
        return ($val -eq 1)
    } catch {
        return $false
    }
}

function Pause-IfNeeded {
    if (-not $NoPause) {
        Write-Host ""
        Read-Host "Press Enter to close / Enter キーで閉じます" | Out-Null
    }
}

$AppRoot = Resolve-AppRoot
$ExePath = Join-Path $AppRoot "FeatherOverlay.exe"
$SparseManifest = Join-Path $AppRoot "assets\sparse\AppxManifest.xml"
$VrManifest = Join-Path $AppRoot "assets\manifest.vrmanifest"

Write-Host "========================================" -ForegroundColor Cyan
Write-Host " FeatherOverlay Setup" -ForegroundColor Cyan
Write-Host " Root: $AppRoot" -ForegroundColor DarkGray
Write-Host "========================================" -ForegroundColor Cyan

if ($Uninstall) {
    Write-Host "`n[1/1] Removing Windows notification package ($PackageName)..." -ForegroundColor Cyan
    $pkgs = @(Get-AppxPackage -Name $PackageName -ErrorAction SilentlyContinue)
    if ($pkgs.Count -eq 0) {
        Write-Host "  Not registered (nothing to remove)." -ForegroundColor Yellow
    } else {
        foreach ($pkg in $pkgs) {
            Remove-AppxPackage -Package $pkg.PackageFullName
            Write-Host "  Removed: $($pkg.PackageFullName)" -ForegroundColor Green
        }
    }
    Write-Host "`nNote: To disable SteamVR auto-launch, turn off FeatherOverlay in SteamVR Settings > Startup/Shutdown." -ForegroundColor Gray
    Write-Host "（SteamVR の自動起動は SteamVR 設定 > スタートアップ/シャットダウン からオフにしてください）" -ForegroundColor Gray
    Pause-IfNeeded
    exit 0
}

$exitCode = 0

if (-not $SkipNotifications) {
    Write-Host "`n[1/2] Registering Sparse Package for Windows notifications..." -ForegroundColor Cyan
    if (-not (Test-Path -LiteralPath $SparseManifest -PathType Leaf)) {
        Write-Host "  ERROR: Sparse manifest not found: $SparseManifest" -ForegroundColor Red
        $exitCode = 1
    } elseif (-not (Test-Path -LiteralPath $ExePath -PathType Leaf)) {
        Write-Host "  ERROR: FeatherOverlay.exe not found in: $AppRoot" -ForegroundColor Red
        Write-Host "  Please run this script from the built/extracted FeatherOverlay folder." -ForegroundColor Yellow
        $exitCode = 1
    } else {
        if (-not (Test-DeveloperModeEnabled)) {
            Write-Host "  WARNING: Windows Developer Mode appears to be OFF." -ForegroundColor Yellow
            Write-Host "  Unsigned sparse package registration requires Developer Mode:" -ForegroundColor Yellow
            Write-Host "    Settings > System > For developers > Developer Mode: ON" -ForegroundColor Yellow
            Write-Host "    （設定 > システム > 開発者向け > 開発者モード をオンにしてください）" -ForegroundColor Yellow
            if (-not $NoPause) {
                $ans = Read-Host "  Open Developer settings now? (y/N)"
                if ($ans -match '^[yY]') {
                    Start-Process "ms-settings:developers"
                }
            }
        }
        try {
            $existing = @(Get-AppxPackage -Name $PackageName -ErrorAction SilentlyContinue)
            foreach ($pkg in $existing) {
                Write-Host "  Replacing existing registration: $($pkg.PackageFullName)" -ForegroundColor DarkGray
                Remove-AppxPackage -Package $pkg.PackageFullName
            }
            Add-AppxPackage -Register $SparseManifest -ExternalLocation $AppRoot
            Write-Host "  OK: Sparse package registered ($PackageName)." -ForegroundColor Green
            Write-Host "  Tip: On first launch, allow notification access when Windows prompts you." -ForegroundColor Gray
        } catch {
            Write-Host "  FAILED: $($_.Exception.Message)" -ForegroundColor Red
            Write-Host "  Ensure Developer Mode is enabled, then run setup.bat again." -ForegroundColor Yellow
            $exitCode = 1
        }
    }
} else {
    Write-Host "`n[1/2] Skipped Windows notification package registration." -ForegroundColor DarkGray
}

if (-not $SkipSteamVr) {
    Write-Host "`n[2/2] Registering SteamVR manifest (auto-launch)..." -ForegroundColor Cyan
    if (-not (Test-Path -LiteralPath $ExePath -PathType Leaf)) {
        Write-Host "  SKIPPED: FeatherOverlay.exe not found in $AppRoot." -ForegroundColor Yellow
    } elseif (-not (Test-Path -LiteralPath $VrManifest -PathType Leaf)) {
        Write-Host "  SKIPPED: SteamVR manifest not found: $VrManifest" -ForegroundColor Yellow
    } else {
        try {
            & $ExePath --register-manifest --manifest $VrManifest
            if ($LASTEXITCODE -eq 0) {
                Write-Host "  OK: SteamVR manifest registered." -ForegroundColor Green
            } else {
                Write-Host "  SKIPPED/FAILED (exit=$LASTEXITCODE). If SteamVR is not running, start SteamVR and re-run setup.bat." -ForegroundColor Yellow
            }
        } catch {
            Write-Host "  SKIPPED: $($_.Exception.Message)" -ForegroundColor Yellow
        }
    }
} else {
    Write-Host "`n[2/2] Skipped SteamVR manifest registration." -ForegroundColor DarkGray
}

Write-Host ""
if ($exitCode -eq 0) {
    Write-Host "Setup finished." -ForegroundColor Green
} else {
    Write-Host "Setup finished with warnings/errors (exit=$exitCode)." -ForegroundColor Yellow
}
Pause-IfNeeded
exit $exitCode
