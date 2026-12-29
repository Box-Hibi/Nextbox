# Adapted from HikibiBox / desktop/scripts/prepare-extractor.ps1
param([string]$Destination = 'dist/motor')
$ErrorActionPreference = 'Stop'
$Destination = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Destination)
$runtime = Join-Path $Destination 'python'
New-Item -ItemType Directory -Force -Path $runtime | Out-Null
$work = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid().ToString())
New-Item -ItemType Directory -Path $work | Out-Null
function Install-EngineArchive([string]$Url,[string]$Hash,[string]$Target) {
    $zip = Join-Path $work 'package.zip'
    curl.exe --fail --silent --show-error --location --retry 3 --max-time 150 --output $zip $Url
    if ($LASTEXITCODE -or (Get-FileHash $zip -Algorithm SHA256).Hash -ne $Hash) { throw "Paquete no verificado $Url" }
    [IO.Compression.ZipFile]::ExtractToDirectory($zip,$Target,$true)
}
try {
    Install-EngineArchive 'https://www.python.org/ftp/python/3.14.10/python-3.14.10-embed-amd64.zip' '90905e64a840557d8c1bc4f5b74db3d7ee85e3ffb217611cac1c7813acea4159' $runtime
    Install-EngineArchive 'https://files.pythonhosted.org/packages/30/1e/f4bf64ca733135e609696c6df77a6c22c6d4909b6e293e4563ae51ea335c/yt_dlp-2026.11.23-py3-none-any.whl' 'e9188e0c559905f7ee05acc1ba0b6fb3f310e7565bf6dea5f62b5300e0775e35' $runtime
    Install-EngineArchive 'https://files.pythonhosted.org/packages/e3/bd/520769863744b669440a924271a6159ddd82ad5ae26b4ac4d4b69e9f8d44/yt_dlp_ejs-0.8.0-py3-none-any.whl' '79300e5fca7f937a1eeede11f0456862c1b41107ce1d726871e0207424f4bdb4' $runtime
    Install-EngineArchive 'https://nodejs.org/dist/v24.22.1/node-v24.22.1-win-x64.zip' 'd2046d28c2c3dcd211ac5145c0bf30e2047ef9dfb306693c8c6e2eccd8b95fa5' $work
    Copy-Item "$work/node-v24.22.1-win-x64/node.exe" $Destination
    Copy-Item "$work/node-v24.22.1-win-x64/LICENSE" "$Destination/LICENSE-node.txt"
    Copy-Item bridge/extractor_worker.py,bridge/NOTICE.txt,bridge/ruopus-LICENSE.txt,bridge/COPYING.txt $Destination
    & "$Destination/node.exe" --version
    if ($LASTEXITCODE) {throw 'Node no disponible'}
    $reply = '{"op":"ping"}' | & "$runtime/python.exe" -B -u "$Destination/extractor_worker.py"
    if ($LASTEXITCODE -or !($reply | ConvertFrom-Json).ok) {throw 'No se pudo iniciar el motor de HikibiBox'}
    Write-Output $reply
} finally {
    Remove-Item -LiteralPath $work -Recurse -Force
}
