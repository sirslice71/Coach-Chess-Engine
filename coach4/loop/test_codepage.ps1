param($Stockfish,$Result)
$ErrorActionPreference='Stop'
if ($PSVersionTable.PSVersion.Major -ne 5 -or $PSVersionTable.PSVersion.Minor -ne 1) { throw "Expected Windows PowerShell 5.1" }
$pack = Join-Path $PSScriptRoot '../pack'
function Test-Handshake($case) {
    $raw = @('uci','quit') | & python -B (Join-Path $PSScriptRoot 'test_codepage.py') bytes
    $identity = @('uci','quit') | & $Stockfish
    $exitCode = $LASTEXITCODE
    $name = @($identity | Where-Object {$_ -match '^id name Stockfish 19(?:$| )'})
    $new = & (Join-Path $pack 'uci_probe.ps1') -Engine $Stockfish -Mode teacher
    [pscustomobject]@{
        case=$case; input=[Console]::InputEncoding.CodePage; output=[Console]::OutputEncoding.CodePage
        pipe=$OutputEncoding.CodePage; bytes=$raw; old=($name.Count -gt 0); exit=$exitCode
        first=($identity | Select-Object -First 3) -join ' | '; new=$new
    }
}
$rows = @(Test-Handshake 'clean')
$fake = Join-Path (Split-Path -Parent $Result) 'fake'
New-Item -ItemType Directory -Force -Path $fake | Out-Null
'function Get-FinetuneSources { "test" }' | Set-Content (Join-Path $fake 'finetune_helpers.ps1')
& (Join-Path $PSScriptRoot 'pools.ps1') -Pack $fake -Root $fake | Out-Null
$rows += Test-Handshake 'after-pools'
# The old pools.ps1 changed only output. Reproduce that exact assignment
# in this disposable console without changing the input code page.
$saved = [Console]::OutputEncoding
try {
    [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
    $rows += Test-Handshake 'old-pools-output-only'
} finally {
    [Console]::OutputEncoding = $saved
}
# Positive control: a BOM-emitting native pipeline encoding.
$OutputEncoding = [Text.Encoding]::UTF8
$rows += Test-Handshake 'forced-preamble'
$rows | ConvertTo-Json -Depth 5 | Set-Content -Encoding UTF8 -LiteralPath $Result
