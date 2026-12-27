<#
.SYNOPSIS
    Per-user installer for Fulgens on Windows (PowerShell 5.1+). No admin rights needed.

.DESCRIPTION
    Copies fulgens.exe, WebView2Loader.dll, docs and uninstall.ps1 into
    %LOCALAPPDATA%\Programs\Fulgens (or -InstallDir), creates Start Menu and
    (unless -NoDesktopShortcut) Desktop shortcuts, and registers an uninstall
    entry under HKCU. Safe to re-run to upgrade/overwrite.

.EXAMPLE
    .\install.ps1
    .\install.ps1 -NoDesktopShortcut
    .\install.ps1 -SourceDir C:\path\to\extracted\fulgens -InstallDir D:\Apps\Fulgens
#>
[CmdletBinding()]
param(
    [string]$InstallDir = (Join-Path $env:LOCALAPPDATA 'Programs\Fulgens'),
    [string]$SourceDir = $PSScriptRoot,
    [string]$Version = '0.3.0-alpha.3',
    [switch]$NoDesktopShortcut
)

$ErrorActionPreference = 'Stop'
$AppName = 'Fulgens'
$Publisher = 'Giggs1909'
$ExeName = 'fulgens.exe'
$DllName = 'WebView2Loader.dll'

$SourceDir = [System.IO.Path]::GetFullPath($SourceDir)
$InstallDir = [System.IO.Path]::GetFullPath($InstallDir)

foreach ($required in @($ExeName, $DllName, 'uninstall.ps1')) {
    $candidate = Join-Path $SourceDir $required
    if (-not (Test-Path -LiteralPath $candidate -PathType Leaf)) {
        throw "Required file '$required' not found in '$SourceDir'. Extract the release folder and keep install.ps1 next to fulgens.exe, or pass -SourceDir."
    }
}

New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null

$files = @($ExeName, $DllName, 'README.md', 'LICENSE', 'THIRD_PARTY_NOTICES.md', 'CHANGELOG.md', 'uninstall.ps1')
$sameDir = $SourceDir.TrimEnd('\').Equals($InstallDir.TrimEnd('\'), [System.StringComparison]::OrdinalIgnoreCase)
foreach ($file in $files) {
    $src = Join-Path $SourceDir $file
    if (-not (Test-Path -LiteralPath $src -PathType Leaf)) { continue }
    $dst = Join-Path $InstallDir $file
    if ($sameDir -or [System.IO.Path]::GetFullPath($src).Equals([System.IO.Path]::GetFullPath($dst), [System.StringComparison]::OrdinalIgnoreCase)) { continue }
    Copy-Item -LiteralPath $src -Destination $dst -Force
}

$exePath = Join-Path $InstallDir $ExeName

function New-FulgensShortcut {
    param([string]$ShortcutPath, [string]$TargetPath, [string]$Description)
    $parent = Split-Path -Parent $ShortcutPath
    if (-not (Test-Path -LiteralPath $parent)) { New-Item -ItemType Directory -Path $parent -Force | Out-Null }
    $shell = New-Object -ComObject WScript.Shell
    $shortcut = $shell.CreateShortcut($ShortcutPath)
    $shortcut.TargetPath = $TargetPath
    $shortcut.WorkingDirectory = Split-Path -Parent $TargetPath
    $shortcut.IconLocation = "$TargetPath,0"
    $shortcut.Description = $Description
    $shortcut.Save()
}

$startMenuLink = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Fulgens.lnk'
New-FulgensShortcut -ShortcutPath $startMenuLink -TargetPath $exePath -Description 'Fulgens browser'

$desktopLink = $null
if (-not $NoDesktopShortcut) {
    $desktopLink = Join-Path ([Environment]::GetFolderPath('Desktop')) 'Fulgens.lnk'
    New-FulgensShortcut -ShortcutPath $desktopLink -TargetPath $exePath -Description 'Fulgens browser'
}

$uninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Fulgens'
if (-not (Test-Path -LiteralPath $uninstallKey)) { New-Item -Path $uninstallKey -Force | Out-Null }

$uninstallCmd = 'powershell.exe -NoProfile -ExecutionPolicy Bypass -File "' + (Join-Path $InstallDir 'uninstall.ps1') + '"'
$estimatedKb = 0
Get-ChildItem -LiteralPath $InstallDir -File | ForEach-Object { $estimatedKb += [int][Math]::Ceiling($_.Length / 1024) }

$properties = [ordered]@{
    DisplayName         = $AppName
    DisplayVersion      = $Version
    Publisher           = $Publisher
    InstallLocation     = $InstallDir
    DisplayIcon         = "$exePath,0"
    UninstallString     = $uninstallCmd
    QuietUninstallString = $uninstallCmd
    InstallDate         = (Get-Date -Format 'yyyyMMdd')
    EstimatedSize       = $estimatedKb
    NoModify            = 1
    NoRepair            = 1
}
foreach ($name in $properties.Keys) {
    $value = $properties[$name]
    if ($value -is [int]) {
        New-ItemProperty -Path $uninstallKey -Name $name -Value $value -PropertyType DWord -Force | Out-Null
    } else {
        New-ItemProperty -Path $uninstallKey -Name $name -Value $value -PropertyType String -Force | Out-Null
    }
}

Write-Host ''
Write-Host "$AppName $Version installed."
Write-Host "  Install dir: $InstallDir"
Write-Host "  Start Menu:  $startMenuLink"
if ($desktopLink) { Write-Host "  Desktop:     $desktopLink" }
Write-Host 'Uninstall via Settings > Apps, or run uninstall.ps1 from the install folder.'
