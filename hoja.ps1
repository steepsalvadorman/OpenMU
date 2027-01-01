# Une las capturas de capturas\mapas en hojas de 3x3 para revisarlas de un vistazo.
Add-Type -AssemblyName System.Drawing
Set-Location $PSScriptRoot\capturas\mapas
$f = Get-ChildItem mapa_*.png | Sort-Object Name; $n = 0
for ($i = 0; $i -lt $f.Count; $i += 9) {
    $h = New-Object Drawing.Bitmap 1560, 1170; $g = [Drawing.Graphics]::FromImage($h); $g.InterpolationMode = 'HighQualityBicubic'
    for ($k = 0; $k -lt 9 -and $i + $k -lt $f.Count; $k++) {
        $b = [Drawing.Image]::FromFile($f[$i + $k].FullName); $x = ($k % 3) * 520; $y = [Math]::Floor($k / 3) * 390
        $g.DrawImage($b, $x, $y, 516, 387); $b.Dispose()
        $g.DrawString($f[$i + $k].BaseName, (New-Object Drawing.Font 'Arial', 14), [Drawing.Brushes]::Yellow, $x + 190, $y + 4)
    }
    $g.Dispose(); $h.Save("$PWD\hoja_$n.png"); $h.Dispose(); $n++
}
"$n hojas"
