[CmdletBinding()]
param(
    [ValidateSet("release", "debug")]
    [string]$Profile = "release",
    [string]$OutDir = "",
    [string]$OpenVrDll = "",
    [switch]$SkipBuild,
    [switch]$SkipDownload
)

$ErrorActionPreference = "Stop"

$OpenVrTag = "v2.18.4"
$OpenVrUrl = "https://raw.githubusercontent.com/ValveSoftware/openvr/$OpenVrTag/bin/win64/openvr_api.dll"
$OpenVrSha256 = "5D2AB20DB40A68D5042AE52B1CAAEABE55E9DF09FFE9445AE07E1A3969EF7135"

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$TargetDir = Join-Path $RepoRoot (Join-Path "target" $Profile)

function Resolve-NormalizedPath {
    param([string]$Path)
    if ([System.IO.Path]::IsPathRooted($Path)) {
        return [System.IO.Path]::GetFullPath($Path)
    }
    return [System.IO.Path]::GetFullPath((Join-Path (Get-Location).Path $Path))
}

function Copy-RequiredFile {
    param([string]$Source, [string]$Destination)
    if (-not (Test-Path -LiteralPath $Source -PathType Leaf)) {
        throw "Required file not found: $Source"
    }
    $parent = Split-Path -Parent $Destination
    if ($parent -and -not (Test-Path -LiteralPath $parent)) {
        New-Item -ItemType Directory -Force -Path $parent | Out-Null
    }
    Copy-Item -LiteralPath $Source -Destination $Destination -Force
}

function Install-OpenVrDll {
    param([string]$DestDll)

    if ($OpenVrDll) {
        $src = Resolve-NormalizedPath $OpenVrDll
        if (-not (Test-Path -LiteralPath $src -PathType Leaf)) {
            throw "Specified -OpenVrDll not found: $src"
        }
        if ($src -ine $DestDll) {
            Copy-Item -LiteralPath $src -Destination $DestDll -Force
        }
        return "copied from -OpenVrDll ($src)"
    }

    if ($env:OPENVR_API_DLL) {
        $src = Resolve-NormalizedPath $env:OPENVR_API_DLL
        if (-not (Test-Path -LiteralPath $src -PathType Leaf)) {
            throw "OPENVR_API_DLL environment variable points to missing file: $src"
        }
        if ($src -ine $DestDll) {
            Copy-Item -LiteralPath $src -Destination $DestDll -Force
        }
        return "copied from OPENVR_API_DLL ($src)"
    }

    if (Test-Path -LiteralPath $DestDll -PathType Leaf) {
        return "reused existing ($DestDll)"
    }

    $localCandidates = @(
        (Join-Path $RepoRoot "openvr_api.dll"),
        (Join-Path $RepoRoot "target\release\openvr_api.dll"),
        (Join-Path $RepoRoot "target\debug\openvr_api.dll")
    )
    foreach ($candidate in $localCandidates) {
        if (Test-Path -LiteralPath $candidate -PathType Leaf) {
            Copy-Item -LiteralPath $candidate -Destination $DestDll -Force
            return "copied from local cache ($candidate)"
        }
    }

    if ($SkipDownload) {
        throw "openvr_api.dll not found locally and -SkipDownload was specified. Provide -OpenVrDll <path> or place openvr_api.dll in the repository root."
    }

    Write-Host "==> Downloading openvr_api.dll (OpenVR SDK $OpenVrTag, win64)" -ForegroundColor Cyan
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    $tmpPath = "$DestDll.tmp"
    try {
        Invoke-WebRequest -Uri $OpenVrUrl -OutFile $tmpPath -UseBasicParsing
        $actualHash = (Get-FileHash -LiteralPath $tmpPath -Algorithm SHA256).Hash
        if ($actualHash -ine $OpenVrSha256) {
            throw "SHA256 mismatch for downloaded openvr_api.dll. Expected: $OpenVrSha256, Actual: $actualHash"
        }
        Move-Item -LiteralPath $tmpPath -Destination $DestDll -Force
        return "downloaded OpenVR SDK $OpenVrTag (SHA256 verified)"
    } catch {
        if (Test-Path -LiteralPath $tmpPath) {
            Remove-Item -LiteralPath $tmpPath -Force -ErrorAction SilentlyContinue
        }
        throw
    }
}

$ResolvedOutDir = if ($OutDir) { Resolve-NormalizedPath $OutDir } else { $TargetDir }

if (-not $SkipBuild) {
    Write-Host "==> Building FeatherOverlay ($Profile)" -ForegroundColor Cyan
    Push-Location $RepoRoot
    try {
        if ($Profile -eq "release") {
            cargo build --release
        } else {
            cargo build
        }
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build failed with exit code $LASTEXITCODE"
        }
    } finally {
        Pop-Location
    }
}

if (-not (Test-Path -LiteralPath $ResolvedOutDir)) {
    New-Item -ItemType Directory -Force -Path $ResolvedOutDir | Out-Null
}

$BuiltExe = Join-Path $TargetDir "FeatherOverlay.exe"
$OutExe = Join-Path $ResolvedOutDir "FeatherOverlay.exe"
if ($ResolvedOutDir -ine $TargetDir) {
    Write-Host "==> Copying FeatherOverlay.exe" -ForegroundColor Cyan
    Copy-RequiredFile -Source $BuiltExe -Destination $OutExe
} elseif (-not (Test-Path -LiteralPath $BuiltExe -PathType Leaf)) {
    Write-Warning "FeatherOverlay.exe not found at $BuiltExe (continuing because -SkipBuild was set)."
}

Write-Host "==> Syncing runtime assets and notices" -ForegroundColor Cyan
$AssetFiles = @(
    "assets\manifest.vrmanifest",
    "assets\actions.json",
    "assets\bindings_knuckles.json",
    "assets\bindings_oculus_touch.json",
    "assets\bindings_vive_controller.json",
    "assets\fonts\OFL-Sora.txt",
    "assets\fonts\OFL-IBMPlexSansJP.txt",
    "assets\sparse\AppxManifest.xml",
    "assets\sparse\Assets\StoreLogo.png",
    "assets\sparse\Assets\Square44x44Logo.png",
    "assets\sparse\Assets\Square150x150Logo.png",
    "scripts\setup.ps1",
    "setup.bat",
    "uninstall.bat",
    "LICENSE",
    "THIRD_PARTY_NOTICES.md"
)
foreach ($rel in $AssetFiles) {
    Copy-RequiredFile `
        -Source (Join-Path $RepoRoot $rel) `
        -Destination (Join-Path $ResolvedOutDir $rel)
}

Write-Host "==> Resolving openvr_api.dll" -ForegroundColor Cyan
$OutDll = Join-Path $ResolvedOutDir "openvr_api.dll"
$dllSource = Install-OpenVrDll -DestDll $OutDll

Write-Host "`nDone!" -ForegroundColor Green
Write-Host "  Output dir     : $ResolvedOutDir"
Write-Host "  Synced assets  : $($AssetFiles.Count) files"
Write-Host "  openvr_api.dll : $dllSource"
