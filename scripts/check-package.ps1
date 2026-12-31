$ErrorActionPreference = 'Stop'
$zip = Join-Path $PWD 'Nextbox-Windows-x64.zip'
[IO.Compression.ZipFile]::CreateFromDirectory((Resolve-Path dist).Path, $zip)
$folder = Join-Path $env:RUNNER_TEMP 'Nextbox Test 020'
$env:NB_DIR = Join-Path $folder '.nextbox-test'
New-Item -ItemType Directory -Force $env:NB_DIR | Out-Null
$env:NB_EXE = Join-Path $folder 'Nextbox.exe'
$env:NB_PID = '2147483647'
$env:NB_HASH = (Get-FileHash $zip).Hash
Copy-Item $zip (Join-Path $env:NB_DIR Nextbox.zip)
Copy-Item 'dist/Nextbox.exe' $folder
New-Item -ItemType Directory (Join-Path $folder 'motor') | Out-Null
Set-Content (Join-Path $folder 'motor/previous.txt') 'old'
Set-Content (Join-Path $folder 'keep.txt') 'test'
function Test-Update([string]$script,[string]$expected) {
    $pwsh = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
    & $pwsh -NoProfile -NonInteractive -File $script
    if ($LASTEXITCODE) { throw "Fallo al aplicar $script" }
    if ((Get-FileHash $env:NB_EXE).Hash -ne (Get-FileHash $expected).Hash) { throw 'Aplicación incorrecta' }
    $p = Get-Process | Where-Object { $_.Path -eq $env:NB_EXE } | Select-Object -First 1
    if (!$p -or $p.HasExited -or !$p.MainWindowHandle -or !$p.Responding) { throw 'Ventana inactiva' }
    if ((Get-Content (Join-Path (Split-Path $env:NB_EXE) 'keep.txt')) -ne 'test') { throw 'Se modificaron archivos ajenos' }
    $null = $p.CloseMainWindow()
    if (!$p.WaitForExit(4000)) { $p.Kill(); $p.WaitForExit() }
}
Test-Update 'scripts/install.ps1' 'dist/Nextbox.exe'
if (Test-Path (Join-Path $folder 'motor/previous.txt')) {throw 'Motor anterior'}
Write-Output 'PASS: actualización desde el formato 0.20 y arranque de la app instalada'
$folder = Join-Path $env:RUNNER_TEMP 'Solo portable'
New-Item -ItemType Directory -Force $folder | Out-Null
$env:NB_EXE = Join-Path $folder 'Nextbox portable (1).exe'
$env:NB_DIR = Join-Path $folder '.nextbox-test'
Copy-Item 'Nextbox-Portable.exe' $env:NB_EXE
$p = Start-Process -FilePath $env:NB_EXE -WorkingDirectory $folder -PassThru
try {
    for ($i=0; $i -lt 30; $i++) {
        Start-Sleep -Seconds 1
        $p.Refresh()
        if ($p.HasExited) { throw 'Portable no inició' }
        $runtime = Get-ChildItem "$env:LOCALAPPDATA\Box-Hibi\Nextbox\data\Portable\motor-*","$env:LOCALAPPDATA\Box-Hibi\Nextbox\Portable\motor-*" -Directory -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($runtime -and $p.MainWindowHandle -and $p.Responding) {break}
    }
    if (!$runtime -or !$p.MainWindowHandle -or !$p.Responding) {throw 'No se encontró el motor portable o la ventana'}
    $python = Join-Path $runtime.FullName 'python/python.exe'
    $worker = Join-Path $runtime.FullName 'extractor_worker.py'
    $reply = '{"op":"ping"}' | & $python -B -u $worker
    if ($LASTEXITCODE -or !($reply | ConvertFrom-Json).ok) { throw 'Motor interno sin respuesta' }
    if (@(Get-ChildItem -Force $folder).Count -ne 1) {throw 'El portable dejó archivos junto al ejecutable'}
    Write-Output 'PASS: EXE independiente, ventana y motor sin carpeta adyacente'
} finally {
    if (!$p.HasExited) {
        $null = $p.CloseMainWindow()
        if (!$p.WaitForExit(4000)) { $p.Kill(); $p.WaitForExit() }
    }
}
Set-Content (Join-Path $folder 'keep.txt') 'test'
New-Item -ItemType Directory -Force $env:NB_DIR | Out-Null
Copy-Item 'Nextbox-Portable.exe' (Join-Path $env:NB_DIR 'Nextbox.exe')
$env:NB_HASH = (Get-FileHash 'Nextbox-Portable.exe').Hash
Test-Update 'scripts/update-portable.ps1' 'Nextbox-Portable.exe'
Write-Output 'PASS: reemplazo y reinicio portable con nombre personalizado'
