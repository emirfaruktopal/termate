$ErrorActionPreference = "Stop"

$InstallDir = if ($env:TERMATE_INSTALL_DIR) { $env:TERMATE_INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA "termate\bin" }
$TargetExe = Join-Path $InstallDir "termate.exe"

if (Test-Path $TargetExe) {
    Remove-Item $TargetExe -Force
    Write-Host "Removed binary: $TargetExe"
} else {
    Write-Host "No termate binary found at $TargetExe"
}

$UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
if ($UserPath) {
    $Filtered = ($UserPath -split ";" | Where-Object { $_ -and ($_ -ne $InstallDir) }) -join ";"
    if ($Filtered -ne $UserPath) {
        [Environment]::SetEnvironmentVariable("Path", $Filtered, "User")
        Write-Host "Removed $InstallDir from user PATH."
    }
}

if ((Test-Path $InstallDir) -and -not (Get-ChildItem -Path $InstallDir -Force)) {
    Remove-Item $InstallDir -Force
}

if ($env:TERMATE_PURGE -eq "1") {
    foreach ($d in @((Join-Path $env:APPDATA "termate"), (Join-Path $env:LOCALAPPDATA "termate"))) {
        if (Test-Path $d) {
            Remove-Item $d -Recurse -Force
            Write-Host "Removed data directory: $d"
        }
    }
}

Write-Host "termate uninstalled."
