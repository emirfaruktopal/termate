$ErrorActionPreference = "Stop"

$Repo = if ($env:TERMATE_REPO) { $env:TERMATE_REPO } else { "emirfaruktopal/termate" }
$Version = if ($env:TERMATE_VERSION) { $env:TERMATE_VERSION } else { "latest" }
$InstallDir = Join-Path $env:LOCALAPPDATA "termate\bin"

$Archive = "termate-x86_64-pc-windows-msvc.zip"
$Url = if ($Version -eq "latest") {
    "https://github.com/$Repo/releases/latest/download/$Archive"
} else {
    "https://github.com/$Repo/releases/download/$Version/$Archive"
}

$TmpZip = Join-Path ([System.IO.Path]::GetTempPath()) "termate-$PID.zip"
Write-Host "Downloading $Url..."
Invoke-WebRequest -Uri $Url -OutFile $TmpZip

New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
Expand-Archive -Path $TmpZip -DestinationPath $InstallDir -Force
Remove-Item $TmpZip -Force

$UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
if (-not ($UserPath -split ";" | Where-Object { $_ -eq $InstallDir })) {
    [Environment]::SetEnvironmentVariable("Path", "$UserPath;$InstallDir", "User")
    $env:Path = "$env:Path;$InstallDir"
}

Write-Host "Installed termate to $InstallDir\termate.exe"
Write-Host "Run 'termate' in a new terminal to start."
