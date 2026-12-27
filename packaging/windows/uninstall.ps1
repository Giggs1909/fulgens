<#
.SYNOPSIS
    Uninstall Fulgens for the current user (removes shortcuts, HKCU uninstall entry, install dir).

.DESCRIPTION
    User data in %APPDATA%\Fulgens is kept unless -RemoveData is passed.
    The install directory is only deleted when it is under %LOCALAPPDATA%\Programs,
    is the folder containing this script, or -Force is passed.

.EXAMPLE
    .\uninstall.ps1
    .\uninstall.ps1 -RemoveData
#>
[CmdletBinding()]
param(
    [string]$InstallDir = $PSScriptRoot,
    [switch]$RemoveData,
    [switch]$Force
)

$ErrorActionPreference = 'Stop'
$AppName = 'Fulgens'

$resolved = [System.IO.Path]::GetFullPath($InstallDir).TrimEnd('\')
$scriptDir = [System.IO.Path]::GetFullPath($PSScriptRoot).TrimEnd('\')
$programsRoot = [System.IO.Path]::GetFullPath((Join-Path $env:LOCALAPPDATA 'Programs')).TrimEnd('\') + '\'

if ([string]::IsNullOrWhiteSpace($resolved) -or $resolved.Length -le 3) {
    throw "Refusing to remove unsafe install path '$InstallDir'."
}

$underPrograms = $resolved.StartsWith($programsRoot, [System.StringComparison]::OrdinalIgnoreCase)
$isScriptDir = $resolved.Equals($scriptDir, [System.StringComparison]::OrdinalIgnoreCase)
if (-not ($underPrograms -or $isScriptDir -or $Force)) {
    Write-Warning "Refusing to remove '$resolved': not under '$programsRoot' and not the folder containing this script. Pass -Force to override."
    exit 1
}

$startMenuLink = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Fulgens.lnk'
$desktopLink = Join-Path ([Environment]::GetFolderPath('Desktop')) 'Fulgens.lnk'
foreach ($link in @($startMenuLink, $desktopLink)) {
    if (Test-Path -LiteralPath $link -PathType Leaf) {
        Remove-Item -LiteralPath $link -Force
        Write-Host "Removed shortcut: $link"
    }
}

$uninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Fulgens'
if (Test-Path -LiteralPath $uninstallKey) {
    Remove-Item -LiteralPath $uninstallKey -Recurse -Force
    Write-Host 'Removed uninstall registry entry.'
}

if ($RemoveData) {
    $dataDir = Join-Path $env:APPDATA 'Fulgens'
    if (Test-Path -LiteralPath $dataDir) {
        Remove-Item -LiteralPath $dataDir -Recurse -Force
        Write-Host "Removed user data: $dataDir"
    }
}

if (Test-Path -LiteralPath $resolved) {
    Remove-Item -LiteralPath $resolved -Recurse -Force
    Write-Host "Removed install directory: $resolved"
}

Write-Host "$AppName uninstalled."
