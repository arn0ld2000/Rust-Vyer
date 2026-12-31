# Bygger Rust-Vyer på Windows. Kör:  powershell -ExecutionPolicy Bypass -File bygg.ps1 [-Test]
# Kräver bara rustup (GNU-varianten). Inga Microsoft-byggverktyg behövs.
param([switch]$Test, [switch]$Check)
$ErrorActionPreference = 'Stop'
$rot = $PSScriptRoot
$cargo = Join-Path $env:USERPROFILE '.cargo\bin'
$env:PATH = "$cargo;$env:PATH"
# Ditt anvandarnamn ska inte folja med i exe-filen via sokvagar i felmeddelanden.
$env:RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE=~"
$sysroot = (& "$cargo\rustc.exe" --print sysroot).Trim()
$bin = Join-Path $sysroot 'lib\rustlib\x86_64-pc-windows-gnu\bin'

# Rusts medföljande dlltool behöver en assembler som inte följer med.
# llvm-ar fungerar som dlltool när filen heter så, därför en hård länk (tar ingen extra plats).
$ar = Join-Path $bin 'llvm-ar.exe'
if (-not (Test-Path $ar)) { Push-Location $env:USERPROFILE; & "$cargo\rustup.exe" component add llvm-tools; Pop-Location }
$verktyg = Join-Path $rot 'target\verktyg'
New-Item -ItemType Directory -Force $verktyg | Out-Null
$dll = Join-Path $verktyg 'dlltool.exe'
if (-not (Test-Path $dll)) { New-Item -ItemType HardLink -Path $dll -Target $ar | Out-Null }
$env:PATH = "$verktyg;$env:PATH"

Push-Location $rot
try {
    $ErrorActionPreference = 'Continue'
    if ($Check) { & "$cargo\cargo.exe" check --release }
    elseif ($Test) { & "$cargo\cargo.exe" test --release }
    else { & "$cargo\cargo.exe" build --release }
    $kod = $LASTEXITCODE
} finally { Pop-Location }
if ($kod -eq 0 -and -not $Test -and -not $Check) {
    $ErrorActionPreference = 'Stop'
    $dist = Join-Path $rot 'dist'
    New-Item -ItemType Directory -Force $dist | Out-Null
    $klar = Join-Path $dist 'rust-vyer.exe'
    Copy-Item (Join-Path $rot 'target\release\rust-vyer.exe') $klar -Force
    & (Join-Path $rot 'ikon.ps1') -Exe $klar -Ico (Join-Path $rot 'assets\rust-vyer.ico')
    $exe = Get-Item $klar
    "KLART: $($exe.FullName) ({0:N1} MB)" -f ($exe.Length / 1MB)
}
exit $kod
