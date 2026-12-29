$ErrorActionPreference = 'Stop'
$work = $env:NB_DIR
$exe = $env:NB_EXE
$root = Split-Path -LiteralPath $exe
$archive = Join-Path $work 'Nextbox.zip'
$stage = Join-Path $work 'new'
$old = Join-Path $work 'backup'
$installed = @()
$process = Get-Process -Id $env:NB_PID -ErrorAction SilentlyContinue
if ($process -and !$process.WaitForExit(30000)) { exit 1 }
try {
    if ((Get-FileHash -LiteralPath $archive).Hash -ne $env:NB_HASH) { throw 'SHA256' }
    Expand-Archive -LiteralPath $archive -DestinationPath $stage
    foreach ($item in 'Nextbox.exe','motor/python/python.exe','motor/node.exe','motor/extractor_worker.py') {
        if (!(Test-Path -LiteralPath (Join-Path $stage $item) -PathType Leaf)) { throw 'Paquete incompleto' }
    }
    New-Item -ItemType Directory $old | Out-Null
    foreach ($item in 'motor','medir.ps1','README.md','OFL.txt','Nextbox.exe') {
        $dest = Join-Path $root $item
        if (Test-Path -LiteralPath $dest) { Move-Item -LiteralPath $dest -Destination $old }
        Move-Item -LiteralPath (Join-Path $stage $item) -Destination $dest
        $installed += $dest
    }
    $next = Start-Process -FilePath (Join-Path $root 'Nextbox.exe') -WorkingDirectory $root -PassThru
    if ($next.WaitForExit(4000)) { throw 'Arranque' }
} catch {
    foreach ($dest in $installed) { Remove-Item -LiteralPath $dest -Recurse -Force }
    if (Test-Path -LiteralPath $old) { Get-ChildItem -LiteralPath $old | Move-Item -Destination $root }
    Start-Process -FilePath $exe -WorkingDirectory $root
    exit 1
}
Remove-Item -LiteralPath $work -Recurse -Force
