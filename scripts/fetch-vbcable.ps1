# Puts the unchanged VB-CABLE package where the Windows installer build takes it
# from. Run once before `npm run tauri build`. The package is VB-Audio's and is
# not committed: https://vb-audio.com/Services/licensing.htm
#
# The download is checked against the hash pinned here and against VB-Audio's
# code-signing name, so a changed file at that address stops the build. To move to
# a newer pack, change `$url`, `$sha256` and, if it changed, `$signer` together.
$ErrorActionPreference = 'Stop'

$url = 'https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack46.zip'
$sha256 = 'BC44E8974191A5A2427D6C979E2DAB08DBB09925F3F435DFA2F0BA3E45B6EB90'
# The name on VB-Audio's code-signing certificate.
$signer = 'BUREL VINCENT Entrepreneur individuel'

$target = Join-Path $PSScriptRoot '..\src-tauri\vbcable'
$work = Join-Path ([IO.Path]::GetTempPath()) ("hushy-vbcable-" + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work | Out-Null
try {
    $zip = Join-Path $work 'VBCABLE_Driver_Pack46.zip'
    Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $zip

    $actual = (Get-FileHash -Path $zip -Algorithm SHA256).Hash
    if ($actual -ne $sha256) {
        throw "VB-CABLE package does not match the pinned hash.`n  expected $sha256`n  got      $actual"
    }

    if (Test-Path $target) { Remove-Item $target -Recurse -Force }
    Expand-Archive -Path $zip -DestinationPath $target
}
finally {
    Remove-Item $work -Recurse -Force -ErrorAction SilentlyContinue
}

$setup = Join-Path $target 'VBCABLE_Setup_x64.exe'
$signature = Get-AuthenticodeSignature $setup
if ($signature.Status -ne 'Valid') { throw "$setup is not validly signed: $($signature.Status)" }
$subject = $signature.SignerCertificate.Subject
if ($subject -notlike "*$signer*") { throw "$setup is signed by '$subject', not by VB-Audio's '$signer'" }
Write-Host "VB-CABLE ready, signed by $subject"
