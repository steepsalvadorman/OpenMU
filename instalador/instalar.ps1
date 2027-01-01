# Instala el juego para este usuario, sin permisos de administrador, y crea los accesos directos.
#   Instalar.cmd            instala o actualiza
#   Instalar.cmd -Quitar    lo desinstala
param([switch]$Quitar, [string]$Destino = (Join-Path $env:LOCALAPPDATA 'Programs\MU'), [switch]$SinAccesos)
$ErrorActionPreference = 'Stop'
$nombre = 'MU'
$accesos = @((Join-Path ([Environment]::GetFolderPath('Desktop')) "$nombre.lnk"), (Join-Path ([Environment]::GetFolderPath('Programs')) "$nombre.lnk"))
$marca = Join-Path $Destino 'instalado.txt'

if (Get-Process mu-rust -ErrorAction SilentlyContinue | Where-Object { $_.Path -and $_.Path.StartsWith($Destino, [StringComparison]::OrdinalIgnoreCase) }) { Write-Host 'Cierra el juego antes de seguir.'; exit 1 }

if ($Quitar) {
    # Solo se borra una carpeta que creo este instalador.
    if (-not (Test-Path -LiteralPath $marca)) { Write-Host "No hay ninguna instalacion en $Destino"; exit 1 }
    foreach ($a in $accesos) { if (Test-Path -LiteralPath $a) { Remove-Item -LiteralPath $a -Force } }
    Remove-Item -LiteralPath $Destino -Recurse -Force
    Write-Host 'Desinstalado. Tus ajustes siguen en la carpeta de datos del usuario.'
    exit 0
}

if ((Test-Path -LiteralPath $Destino) -and -not (Test-Path -LiteralPath $marca) -and (Get-ChildItem -LiteralPath $Destino -Force | Select-Object -First 1)) {
    Write-Host "La carpeta $Destino ya existe y tiene otras cosas. Elige otra con -Destino."; exit 1
}
New-Item -ItemType Directory -Force -Path $Destino | Out-Null
Write-Host "Copiando el juego a $Destino ..."
# Una direccion de servidor ya elegida no se pisa al actualizar.
$extra = if (Test-Path -LiteralPath (Join-Path $Destino 'servidor.txt')) { @('/XF', 'servidor.txt') } else { @() }
robocopy "$PSScriptRoot\juego" $Destino /E /NFL /NDL /NJH /NJS /NP @extra | Out-Null
if ($LASTEXITCODE -ge 8) { Write-Host 'No se pudieron copiar todos los archivos.'; exit 1 }
Get-Content -LiteralPath (Join-Path $PSScriptRoot 'version.txt') | Set-Content -LiteralPath $marca -Encoding ascii

if (-not $SinAccesos) {
    $shell = New-Object -ComObject WScript.Shell
    foreach ($a in $accesos) {
        $l = $shell.CreateShortcut($a)
        $l.TargetPath = Join-Path $Destino 'mu-rust.exe'
        $l.WorkingDirectory = $Destino
        $l.Save()
    }
}
Write-Host 'Listo. Abre MU desde el escritorio.'
exit 0
