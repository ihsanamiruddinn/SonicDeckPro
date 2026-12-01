<#
.SYNOPSIS
Installs or uninstalls the SonicDeck Virtual Audio WDM Driver on Windows 10/11 (x64).
.EXAMPLE
.\install_driver.ps1
.\install_driver.ps1 -Uninstall
#>param(
[switch]$Uninstall
)$ErrorActionPreference = "Stop"Verify Administrator Privileges$currentPrincipal = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
if (-not $currentPrincipal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
Write-Host "[ERROR] Please run this script in an Elevated (Administrator) PowerShell prompt." -ForegroundColor Red
exit 1
}$ScriptDir = Split-Path -Parent$MyInvocation.MyCommand.Path
$InfPath = Join-Path$ScriptDir "SonicDeckVirtualAudio.inf"
$SysPath = Join-Path$ScriptDir "SonicDeckVirtualAudio.sys"
$HardwareId = "Root\SonicDeckVirtualAudio"if ($Uninstall) {
Write-Host "[SonicDeck Driver] Removing SonicDeck Virtual Audio Device..." -ForegroundColor Cyan
$drivers = pnputil /enum-drivers | Select-String -Pattern "SonicDeckVirtualAudio.inf" -Context 2,0
foreach ($match in$drivers) {
if ($match.Context.PreContext -match "(oem\d+.inf)") {
$oemInf =$Matches[1]
Write-Host " -> Uninstalling $oemInf..." -ForegroundColor Yellow
pnputil /delete-driver $oemInf /uninstall /force
}
}
Write-Host "[SUCCESS] SonicDeck Virtual Audio Driver uninstalled." -ForegroundColor Green
exit 0
}if (-not (Test-Path $InfPath)) {
Write-Host "[ERROR] Missing SonicDeckVirtualAudio.inf at $InfPath" -ForegroundColor Red
exit 1
}if (-not (Test-Path $SysPath)) {
Write-Host "[WARNING] SonicDeckVirtualAudio.sys binary not found yet." -ForegroundColor Yellow
Write-Host "          Compile the SysVAD C++ project using Visual Studio 2022 + WDK first (see README_DRIVER.md)." -ForegroundColor Yellow
Write-Host "          Note: SonicDeck Pro will automatically operate in WASAPI Fallback Mode until installed." -ForegroundColor Cyan
exit 1
}Check TestSigning status for self-signed development builds$bcd = bcdedit /enum "{current}" | Out-String
if ($bcd -notmatch "testsigning\s+Yes") {
Write-Host "[INFO] Enabling Windows Test Signing mode for development driver..." -ForegroundColor Yellow
bcdedit /set testsigning on | Out-Null
Write-Host "[NOTICE] A Windows reboot is required once for Test Signing to take effect." -ForegroundColor Magenta
}Write-Host "[SonicDeck Driver] Installing $InfPath via pnputil..." -ForegroundColor Cyan
pnputil /add-driver "$InfPath" /installWrite-Host "[SUCCESS] 'Microphone (SonicDeck Virtual Audio)' is now registered!" -ForegroundColor Green
Write-Host "          Select it as your Input Device in Discord, OBS Studio, or Windows Sound Settings." -ForegroundColor Gray