# Ejecuta el prototipo, guarda una captura y muestra avisos y medidas.
param([string]$Nombre, [Parameter(ValueFromRemainingArguments)][string[]]$Resto)
Set-Location $PSScriptRoot
New-Item -ItemType Directory -Force capturas | Out-Null
$exe = if (Test-Path target\release\mu-rust.exe) { 'target\release\mu-rust.exe' } else { 'target\debug\mu-rust.exe' }
if ($env:MU_EXE) { $exe = $env:MU_EXE }
$p = Start-Process $exe -ArgumentList (@('--captura', "capturas\$Nombre.png") + $Resto) -PassThru -NoNewWindow -RedirectStandardOutput "capturas\$Nombre.log" -RedirectStandardError "capturas\$Nombre.err"
$pico = 0
while (-not $p.HasExited -and ((Get-Date) - $p.StartTime).TotalSeconds -lt 60) { $p.Refresh(); if (-not $p.HasExited) { $pico = [Math]::Max($pico, $p.WorkingSet64); $privada = $p.PrivateMemorySize64 }; Start-Sleep -Milliseconds 250 }
if (-not $p.HasExited) { Stop-Process -Id $p.Id; 'detenido por tiempo' }
'memoria: {0:N0} MB en uso (pico), {1:N0} MB privada' -f ($pico / 1MB), ($privada / 1MB)
(Get-Content "capturas\$Nombre.log", "capturas\$Nombre.err") -replace '\x1b\[[0-9;]*m', '' | Where-Object { $_ -match 'WARN|ERROR|MEDIDA|panicked' } | ForEach-Object { $_ -replace '^\S+\s+', '' } | Group-Object | Select-Object -First 15 | ForEach-Object { '{0}x {1}' -f $_.Count, $_.Name.Substring(0, [Math]::Min(240, $_.Name.Length)) }
