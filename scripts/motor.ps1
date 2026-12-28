# Build the same extractor as NyxBox in a private runtime next to the executable.
param([string]$Destination = 'dist/motor')
$ErrorActionPreference = 'Stop'
$java = Join-Path $env:JAVA_HOME 'bin'
$libs = Join-Path $Destination 'lib'
$classes = Join-Path $Destination 'classes'
$runtime = Join-Path $Destination 'runtime'
New-Item -ItemType Directory -Force -Path $libs,$classes | Out-Null
$manifest = Get-Content bridge/libraries.json -Raw | ConvertFrom-Json
foreach ($entry in $manifest) {
    $path = Join-Path $libs $entry.name
    if (!(Test-Path $path)) {
        curl.exe --fail --silent --show-error --location --retry 3 --max-time 90 --output $path $entry.url
        if ($LASTEXITCODE) {throw "Error de descarga de $($entry.name)"}
    }
    if ((Get-FileHash -Algorithm SHA256 $path).Hash -ne $entry.sha256) {throw "Archivo no verificado: $path"}
}
& "$java/javac.exe" -encoding UTF-8 -cp "$libs/*" -d $classes bridge/Catalog.java
if ($LASTEXITCODE) {throw 'No se pudo compilar el adaptador'}
& "$java/jlink.exe" --add-modules 'java.base,java.desktop,java.logging,java.net.http,java.scripting,java.xml,jdk.crypto.ec,jdk.dynalink,jdk.unsupported,jdk.charsets,jdk.zipfs,jdk.crypto.mscapi' --strip-debug --no-header-files --no-man-pages --compress=2 --output $runtime
if ($LASTEXITCODE) {throw 'No se pudo preparar el entorno del motor'}
Copy-Item bridge/Catalog.java,bridge/COPYING.txt,bridge/libraries.json,bridge/NOTICE.txt $Destination
# Verify exactly the launcher and classpath that ship to the user.
Push-Location $Destination
try {
    $result = & ./runtime/bin/java.exe '-XX:+UseSerialGC' '-Xms6m' '-Xmx72m' '-XX:ActiveProcessorCount=2' '-Djava.awt.headless=true' -cp 'classes;lib/*' Catalog --check
    if ($LASTEXITCODE -or $result -notcontains 'OK') {throw 'Error de inicio del adaptador'}
    'Motor Android | NewPipeExtractor v0.27.1 | OK'
} finally { Pop-Location }
