# Abre el prototipo de Lorencia en Rust; la primera vez lo compila (varios minutos).
#   -Compilar   vuelve a compilar antes de abrir
param([switch]$Compilar)
$exe = Join-Path $PSScriptRoot 'target\release\mu-rust.exe'
if ($Compilar -or -not (Test-Path $exe)) {
    Push-Location $PSScriptRoot
    try { cargo build --release; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE } } finally { Pop-Location }
}
Start-Process $exe -WorkingDirectory $PSScriptRoot
