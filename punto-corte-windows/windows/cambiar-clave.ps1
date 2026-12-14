# Cambia la contraseña de un usuario del POS (o crea un administrador si el correo no existe).
# Solo funciona en la computadora servidor (donde vive la base de datos). La contraseña nueva se
# guarda cifrada la primera vez que se entra con ella.
. (Join-Path $PSScriptRoot 'base-datos.ps1')
# Desde el acceso del menú Inicio la ventana se cerraría sola: se espera un Enter antes.
trap { Write-Host "✗ $_" -ForegroundColor Red; Read-Host "Enter para cerrar" | Out-Null; exit 1 }
Write-Host "Punto de corte · cambiar contraseña" -ForegroundColor Cyan
if (-not (Test-Path (Join-Path $BD_DATOS 'PG_VERSION'))) {
    Falla "Esta computadora no tiene la base de datos del POS (¿es un cliente?). Cámbiala en la computadora servidor."
}
$encendi = $false
if (-not (Bd-Corriendo)) { Encender-Bd; $encendi = $true }
try {
    Write-Host ""
    Write-Host "Usuarios del POS:"
    $filas = @(Psql -qAtF '|' -c "SELECT email, COALESCE(nombre, ''), rol::text, COALESCE(activo, TRUE) FROM usuarios ORDER BY id")
    $i = 0
    foreach ($f in $filas) {
        $c = "$f".Split('|')
        if ($c.Count -lt 4) { continue }
        $i++
        Write-Host ("  {0}. {1}  ({2}, {3}){4}" -f $i, $c[0], $c[1], $(if ($c[2] -eq 'admin') { 'administrador' } else { $c[2] }), $(if ($c[3] -eq 'f') { ' — desactivado' } else { '' }))
    }
    Write-Host ""
    $r = (Read-Host "Número o correo del usuario").Trim()
    if (-not $r) { if ($encendi) { Apagar-Bd }; exit 0 }
    $correo = $r
    if ($r -match '^\d+$' -and [int]$r -ge 1 -and [int]$r -le $filas.Count) { $correo = "$($filas[[int]$r - 1])".Split('|')[0] }
    while ($true) {
        $a = [Runtime.InteropServices.Marshal]::PtrToStringAuto([Runtime.InteropServices.Marshal]::SecureStringToBSTR((Read-Host "Contraseña nueva para $correo (mínimo 8)" -AsSecureString)))
        $b = [Runtime.InteropServices.Marshal]::PtrToStringAuto([Runtime.InteropServices.Marshal]::SecureStringToBSTR((Read-Host "Repite la contraseña" -AsSecureString)))
        if ($a -eq $b -and $a.Length -ge 8) { break }
        Aviso "No coinciden o es muy corta."
    }
    $ce = $correo.Replace("'", "''")
    $cl = $a.Replace("'", "''")
    $tmp = Join-Path $env:TEMP "pc-clave-$PID.sql"
    Escribir-Utf8 $tmp "UPDATE usuarios SET password_hash = '$cl', activo = TRUE WHERE lower(email) = lower('$ce') RETURNING id;"
    $n = @(Psql -qAt -f $tmp | Where-Object { "$_".Trim() }).Count
    if ($n -gt 0) {
        Bien "Contraseña de $correo cambiada. Entra al POS con ella."
    } elseif (Pregunta-SiNo "No existe $correo. ¿Crearlo como administrador con esa contraseña?") {
        Escribir-Utf8 $tmp "INSERT INTO usuarios (nombre, email, password_hash, rol) VALUES ('Administrador', '$ce', '$cl', 'admin');"
        Psql -q -f $tmp | Out-Null
        if ($LASTEXITCODE -eq 0) { Bien "Administrador $correo creado." } else { Aviso "No se pudo crear." }
    }
    Remove-Item $tmp -Force -ErrorAction SilentlyContinue
} finally {
    # Si la base estaba apagada, se deja como estaba (la enciende la vigilancia del POS).
    if ($encendi) { Apagar-Bd }
}
Read-Host "Enter para cerrar" | Out-Null
