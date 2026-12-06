param([Parameter(Mandatory = $true)][string]$WhisperBin)

$ErrorActionPreference = 'Stop'
$whisper = (Resolve-Path -LiteralPath $WhisperBin).Path
$null = Get-Command ffmpeg.exe
foreach ($tool in @('whisper-cli.exe', 'whisper-vad-speech-segments.exe')) {
    if (!(Test-Path -LiteralPath (Join-Path $whisper $tool) -PathType Leaf)) {
        throw "Missing $tool in $whisper"
    }
}

Push-Location (Join-Path $PSScriptRoot '..')
try {
    New-Item -ItemType Directory -Force .local-demo/tools | Out-Null
    Get-ChildItem -LiteralPath $whisper -File |
        Where-Object { $_.Name -in @('whisper-cli.exe', 'whisper-vad-speech-segments.exe') -or $_.Extension -eq '.dll' } |
        Copy-Item -Destination .local-demo/tools
    py -3.12 -m venv .local-demo/venv
    if ($LASTEXITCODE -ne 0) { throw 'Could not create the Python 3.12 environment.' }
    $python = '.local-demo/venv/Scripts/python.exe'
    & $python -m pip install 'ctranslate2==4.8.3' 'sentencepiece==0.2.3'
    if ($LASTEXITCODE -ne 0) { throw 'Could not install the caption runtime.' }
    & $python scripts/fetch-windows-models.py
    if ($LASTEXITCODE -ne 0) { throw 'Could not set up the model files.' }
} finally {
    Pop-Location
}
