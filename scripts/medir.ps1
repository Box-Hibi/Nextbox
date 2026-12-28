param([ValidateRange(5,3600)][int]$Segundos = 60)
$ErrorActionPreference = 'Stop'
$app = @(Get-Process -Name Nextbox -ErrorAction SilentlyContinue)
if ($app.Count -ne 1) {throw 'Abre una sola ventana de Nextbox antes de medir.'}
$player = $app[0]
$gpuCounter = $true
$samples = for ($i=0; $i -lt $Segundos; $i++) {
    Start-Sleep -Seconds 1
    $player.Refresh()
    if ($player.HasExited) {break}
    $ids = @([int]$player.Id)
    $motor = @(Get-CimInstance Win32_Process -Filter "Name = 'python.exe' OR Name = 'node.exe'" -Property ProcessId,ParentProcessId)
    do {
        $last = $ids.Count
        foreach ($child in $motor) {
            if ($ids -contains [int]$child.ParentProcessId -and $ids -notcontains [int]$child.ProcessId) { $ids += [int]$child.ProcessId }
        }
    } while ($ids.Count -gt $last)
    $group = @(Get-Process -Id $ids -ErrorAction SilentlyContinue)
    if (!$group.Count) {break}
    $gpu = $null
    if ($gpuCounter) {
        try {
            $engines = @(Get-CimInstance -ClassName Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine |
                Where-Object { $_.Name -match '^pid_(\d+)_' -and $ids -contains [int]$Matches[1] })
            if ($engines.Count) {
                $gpu = ($engines | Measure-Object UtilizationPercentage -Maximum).Maximum
            }
        } catch { $gpuCounter = $false }
    }
    [pscustomobject]@{
        Hora = Get-Date -Format 'HH:mm:ss'
        Procesos = $group.Count
        RAM_MiB = [math]::Round(($group | Measure-Object WorkingSet64 -Sum).Sum/1MB,2)
        Privada_MiB = [math]::Round(($group | Measure-Object PrivateMemorySize64 -Sum).Sum/1MB,2)
        GPU_porcentaje = $gpu
    }
}
if (!$samples) {throw 'Nextbox se cerro antes de la primera muestra.'}
$file = Join-Path $env:TEMP ("Nextbox-{0}.csv" -f (Get-Date -Format 'yyyyMMdd-HHmmss'))
$samples | Export-Csv -Path $file -NoTypeInformation -Encoding UTF8
foreach ($field in 'RAM_MiB','Privada_MiB','GPU_porcentaje') {
    $data = $samples | Where-Object { $null -ne $_.$field } | Measure-Object -Property $field -Average -Maximum
    if ($data.Count) { '{0} | media {1:N2} | maximo {2:N2}' -f $field,$data.Average,$data.Maximum }
    else { "$field | sin datos del controlador" }
}
"Resultados en $file"
