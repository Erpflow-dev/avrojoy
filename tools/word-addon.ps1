# Installs or removes the Avrojoy tab in Word, for the current user only.
#   powershell -ExecutionPolicy Bypass -File tools\word-addon.ps1            install or update
#   powershell -ExecutionPolicy Bypass -File tools\word-addon.ps1 -Remove    remove
param([switch]$Remove, [string]$From = "$PSScriptRoot\..\target\word\avrojoy_word.dll")
$ErrorActionPreference = 'Stop'
$folder = "$env:LOCALAPPDATA\Programs\Avrojoy"
$dll = "$folder\avrojoy_word.dll"
if (Get-Process WINWORD -ErrorAction SilentlyContinue) { Write-Host 'Close Word first, then run this again.'; exit 1 }
function Register([string[]]$how) { (Start-Process regsvr32.exe -ArgumentList ($how + "`"$dll`"") -Wait -PassThru).ExitCode }
if ($Remove) {
    if (Test-Path $dll) { $code = Register '/s', '/u'; Remove-Item $dll }
    Write-Host 'The Avrojoy tab is removed from Word.'
    exit 0
}
# A 32-bit Word cannot load a 64-bit add-on, and says nothing about it.
function Bits([string]$file) {
    $b = [IO.File]::ReadAllBytes($file)
    if ([BitConverter]::ToUInt16($b, [BitConverter]::ToInt32($b, 60) + 4) -eq 0x14C) { 32 } else { 64 }
}
$word = (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\Winword.exe' -ErrorAction SilentlyContinue).'(default)'
if (!$word) { Write-Host 'Word was not found on this PC.'; exit 1 }
$word = $word.Trim('"')
if ((Bits $word) -ne (Bits $From)) {
    Write-Host "Word here is $(Bits $word)-bit, but this add-on is $(Bits $From)-bit. See 'The Word buttons' in README.md."
    exit 1
}
New-Item -ItemType Directory -Force $folder | Out-Null
Copy-Item $From $dll
$code = Register '/s'
if ($code) { Write-Host "Windows could not register the add-on (code $code)."; exit 1 }
Write-Host "Installed: $dll. Start Word and look for the Avrojoy tab."
