# Puts the unchanged VB-CABLE package where the Windows installer build takes it
# from. Run once before `npm run tauri build`. The package is VB-Audio's and is
# not committed: https://vb-audio.com/Services/licensing.htm
$ErrorActionPreference = 'Stop'

$url = 'https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack46.zip'
$target = Join-Path $PSScriptRoot '..\src-tauri\vbcable'
$zip = Join-Path $env:TEMP 'VBCABLE_Driver_Pack46.zip'

Invoke-WebRequest -Uri $url -OutFile $zip
if (Test-Path $target) { Remove-Item $target -Recurse -Force }
Expand-Archive -Path $zip -DestinationPath $target
Remove-Item $zip

$setup = Join-Path $target 'VBCABLE_Setup_x64.exe'
$signature = Get-AuthenticodeSignature $setup
if ($signature.Status -ne 'Valid') { throw "$setup is not validly signed: $($signature.Status)" }
Write-Host "VB-CABLE ready, signed by $($signature.SignerCertificate.Subject)"
