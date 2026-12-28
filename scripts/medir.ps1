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
    $gpu = $null
    if ($gpuCounter) {
        try {
            $engines = @(Get-CimInstance -ClassName Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine -Filter "Name LIKE 'pid_$($player.Id)_%'" |
                Where-Object { $_.Name.StartsWith("pid_$($player.Id)_") })
            if ($engines.Count) {
                $gpu = ($engines | Measure-Object UtilizationPercentage -Maximum).Maximum
            }
        } catch { $gpuCounter = $false }
    }
    [pscustomobject]@{
        Hora = Get-Date -Format 'HH:mm:ss'
        RAM_MiB = [math]::Round($player.WorkingSet64/1MB,2)
        Privada_MiB = [math]::Round($player.PrivateMemorySize64/1MB,2)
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
