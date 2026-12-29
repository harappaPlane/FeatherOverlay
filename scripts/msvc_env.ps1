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
