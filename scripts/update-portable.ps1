$ErrorActionPreference = 'Stop'
$work = $env:NB_DIR
$exe = $env:NB_EXE
$next = Join-Path $work 'Nextbox.exe'
$backup = Join-Path $work 'previous.exe'
$process = Get-Process -Id $env:NB_PID -ErrorAction SilentlyContinue
if ($process -and !$process.WaitForExit(30000)) { exit 1 }
try {
    if ((Get-FileHash -LiteralPath $next).Hash -ne $env:NB_HASH) { throw 'SHA256' }
    $v = [System.Diagnostics.FileVersionInfo]::GetVersionInfo($next)
    if ($v.ProductName -ne 'Nextbox' -or !$v.FileVersion) { throw 'Formato' }
    [System.IO.File]::Replace($next,$exe,$backup)
    $app = Start-Process -FilePath $exe -WorkingDirectory (Split-Path -LiteralPath $exe) -PassThru
    if ($app.WaitForExit(4000)) { throw 'Arranque' }
} catch {
    if (Test-Path -LiteralPath $backup) { [System.IO.File]::Replace($backup,$exe,$next) }
    Start-Process -FilePath $exe -WorkingDirectory (Split-Path -LiteralPath $exe)
    exit 1
}
Remove-Item -LiteralPath $work -Recurse -Force
