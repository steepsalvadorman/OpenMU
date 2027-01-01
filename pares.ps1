# Hojas con el cliente original a la izquierda y este a la derecha.
Add-Type -AssemblyName System.Drawing
Set-Location $PSScriptRoot\capturas; New-Item -ItemType Directory -Force pares | Out-Null
$f = Get-ChildItem original\mapa_*.jpg | Sort-Object Name; $n = 0
for ($i = 0; $i -lt $f.Count; $i += 6) {
    $h = New-Object Drawing.Bitmap 1600, 1200; $g = [Drawing.Graphics]::FromImage($h); $g.InterpolationMode = 'HighQualityBicubic'
    for ($k = 0; $k -lt 6 -and $i + $k -lt $f.Count; $k++) {
        $x = ($k % 2) * 802; $y = [Math]::Floor($k / 2) * 400; $b = $f[$i + $k].BaseName
        foreach ($p in @(@($f[$i + $k].FullName, 0), @("$PWD\comparado\$b.png", 400))) {
            if (Test-Path $p[0]) { $m = [Drawing.Image]::FromFile($p[0]); $g.DrawImage($m, [Drawing.Rectangle]::new($x + $p[1], $y, 398, 398), [Drawing.Rectangle]::new(128, 0, 768, 768), 'Pixel'); $m.Dispose() }
        }
        $g.DrawString($b, (New-Object Drawing.Font 'Arial', 13), [Drawing.Brushes]::Yellow, $x + 350, $y + 2)
    }
    $g.Dispose(); $h.Save("$PWD\pares\par_$n.png"); $h.Dispose(); $n++
}
"$n hojas"
