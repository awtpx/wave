$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
Set-Location $repoRoot

Write-Host "1. Building Wave release binary..."
cargo build --release -p wave-ui
if ($LASTEXITCODE -ne 0) { throw "Cargo release build failed" }

Write-Host "2. Staging FFmpeg & FFprobe alongside Wave..."
$stagingDir = Join-Path $PSScriptRoot "staging"
New-Item -ItemType Directory -Force -Path $stagingDir | Out-Null

$ffmpeg = (Get-ChildItem "$env:LOCALAPPDATA\Microsoft\WinGet\Packages\Gyan.FFmpeg*" -Filter "ffmpeg.exe" -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1)
$ffprobe = (Get-ChildItem "$env:LOCALAPPDATA\Microsoft\WinGet\Packages\Gyan.FFmpeg*" -Filter "ffprobe.exe" -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1)

if (-not $ffmpeg) { $ffmpeg = Get-Command ffmpeg.exe -ErrorAction SilentlyContinue | ForEach-Object { Get-Item $_.Source } }
if (-not $ffprobe) { $ffprobe = Get-Command ffprobe.exe -ErrorAction SilentlyContinue | ForEach-Object { Get-Item $_.Source } }

if (-not $ffmpeg -or -not $ffprobe) {
    throw "Could not find ffmpeg.exe and ffprobe.exe to bundle in installer."
}

Copy-Item $ffmpeg.FullName (Join-Path $stagingDir "ffmpeg.exe") -Force
Copy-Item $ffprobe.FullName (Join-Path $stagingDir "ffprobe.exe") -Force

Write-Host "3. Compiling Windows 10/11 installer via Inno Setup..."
$iscc = Get-Command iscc.exe -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source
if (-not $iscc) {
    $iscc = Get-ChildItem "$env:LOCALAPPDATA\Programs\Inno Setup*","${env:ProgramFiles(x86)}\Inno Setup*","${env:ProgramFiles}\Inno Setup*" -Filter "ISCC.exe" -Recurse -ErrorAction SilentlyContinue |
        Select-Object -First 1 -ExpandProperty FullName
}
if (-not $iscc) {
    throw "Inno Setup compiler (ISCC.exe) not found."
}

& $iscc (Join-Path $PSScriptRoot "WaveSetup.iss")
if ($LASTEXITCODE -ne 0) { throw "Inno Setup compilation failed" }

$outFile = Join-Path $repoRoot "dist\WaveSetup-0.1.0.exe"
$sizeMb = [math]::Round((Get-Item $outFile).Length / 1MB, 2)
Write-Host "Done! Created $outFile ($sizeMb MB)"
