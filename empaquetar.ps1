# Prepara lo que se entrega a los jugadores en `paquete\`, y su .zip.
#   .\empaquetar.ps1 -Servidor juego.ejemplo.com
param([string]$Servidor, [string]$Datos = (Join-Path $PSScriptRoot '..\MuMain\src\bin\Data'), [switch]$SinZip)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
cargo build --release
if ($LASTEXITCODE) { exit 1 }
$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$p = Join-Path $PSScriptRoot 'paquete\MU'
New-Item -ItemType Directory -Force -Path "$p\juego" | Out-Null
Copy-Item target\release\mu-rust.exe "$p\juego\" -Force
# /MIR deja la carpeta igual que la de origen; siempre dentro de paquete\.
robocopy $Datos "$p\juego\Data" /MIR /NFL /NDL /NJH /NJS /NP /XF Thumbs.db *.log | Out-Null
if ($LASTEXITCODE -ge 8) { 'No se pudieron copiar los datos'; exit 1 }
Copy-Item instalador\Instalar.cmd, instalador\instalar.ps1 $p -Force
Copy-Item instalador\servidor.txt "$p\juego\" -Force
if ($Servidor) { @('# La direccion del servidor.', $Servidor) | Set-Content "$p\juego\servidor.txt" -Encoding ascii }
"$version $(git rev-parse --short HEAD)" | Set-Content "$p\version.txt" -Encoding ascii
if (-not (Test-Path "$Datos\Sound")) { 'Aviso: faltan las carpetas Sound y Music; el juego ira sin sonido.' }
if (-not $SinZip) {
    $zip = Join-Path $PSScriptRoot 'paquete\MU.zip'
    if (Test-Path $zip) { Remove-Item $zip -Force }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    [IO.Compression.ZipFile]::CreateFromDirectory($p, $zip, 'Optimal', $true)
    '{0}: {1:N0} MB' -f $zip, ((Get-Item $zip).Length / 1MB)
}
exit 0
