param([string]$Destination = 'dist/motor')
$ErrorActionPreference = 'Stop'
$pipe = Join-Path $Destination 'pipe'
$jre = Join-Path $Destination 'jre'
New-Item -ItemType Directory -Force -Path $pipe | Out-Null
foreach ($lib in (Get-Content -Raw bridge/libraries.json | ConvertFrom-Json)) {
    $jar = Join-Path $pipe $lib.name
    if (!(Test-Path $jar)) {
        curl.exe --fail --silent --show-error --location --retry 3 --max-time 90 --output $jar $lib.url
        if ($LASTEXITCODE) { throw "No se pudo descargar $($lib.name)" }
    }
    if ((Get-FileHash $jar).Hash -ne $lib.sha256) { throw "SHA256 incorrecto en $($lib.name)" }
}
Copy-Item bridge/libraries.json,bridge/Catalog.java $pipe
javac --release 21 -encoding UTF-8 -cp "$pipe/*" -d $pipe bridge/Catalog.java
if ($LASTEXITCODE) { throw 'Falló el adaptador de NewPipe' }
if (!(Test-Path $jre)) {
    jlink --add-modules 'java.base,java.desktop,java.logging,java.net.http,jdk.dynalink,jdk.unsupported,jdk.crypto.ec,java.scripting' --no-header-files --no-man-pages --strip-debug --output $jre
    if ($LASTEXITCODE) { throw 'Falló la construcción del entorno de Java' }
}
$java = Join-Path $jre 'bin/java.exe'
$check = & $java -cp "$pipe;$pipe/*" Catalog --check
if ($LASTEXITCODE -or $check -ne 'OK') { throw 'Falló el arranque local de NewPipe' }
$replies = @('invalid', 'invalid') | & $java -cp "$pipe;$pipe/*" Catalog --worker
if ($LASTEXITCODE -or $replies.Count -ne 2) { throw 'Falló el protocolo de NewPipe' }
foreach ($line in $replies) {
    if (($line | ConvertFrom-Json).reason -ne 'unavailable') { throw 'Debe rechazar identificadores inválidos' }
}
