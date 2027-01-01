# Abre el juego con un guion y muestra sus respuestas y los errores:
#   .\guion.ps1 "mundo; estado; salir" -Cuenta test0 -Personaje test0Dk
param([string]$Guion, [string]$Cuenta, [string]$Personaje, [int]$Limite = 60, [string]$Nombre = 'guion', [string[]]$Resto = @())
Set-Location $PSScriptRoot
New-Item -ItemType Directory -Force capturas | Out-Null
$exe = if ($env:MU_EXE) { $env:MU_EXE } else { 'target\debug\mu-rust.exe' }
$a = @('--guion', "`"$Guion`"") + $Resto
if ($Cuenta) { $a += @('--cuenta', $Cuenta) }
if ($Personaje) { $a += @('--personaje', $Personaje) }
$p = Start-Process $exe -ArgumentList $a -PassThru -NoNewWindow -RedirectStandardOutput "capturas\$Nombre.log" -RedirectStandardError "capturas\$Nombre.err"
if (-not $p.WaitForExit($Limite * 1000)) { Stop-Process -Id $p.Id; 'detenido por tiempo' }
Get-Content "capturas\$Nombre.log" -Encoding utf8 | Where-Object { $_ -like 'GUION *' } | ForEach-Object { $_.Substring(6) }
(Get-Content "capturas\$Nombre.log", "capturas\$Nombre.err" -Encoding utf8) -replace '\x1b\[[0-9;]*m', '' | Where-Object { $_ -match 'WARN|ERROR|panicked' } | ForEach-Object { $_ -replace '^\S+\s+', '' } | Group-Object | Select-Object -First 20 | ForEach-Object { '{0}x {1}' -f $_.Count, $_.Name.Substring(0, [Math]::Min(260, $_.Name.Length)) }
