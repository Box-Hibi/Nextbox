#requires -Version 5.1
[CmdletBinding(SupportsShouldProcess)]
param([switch]$PermitirRedPrivada,[string]$IP)
$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path (Join-Path $PSScriptRoot 'Nextbox.exe')).Path
Write-Host 'Nextbox Connect 2 - interfaces y perfiles'
Get-NetAdapter | Where-Object Status -eq 'Up' | Format-Table Name,InterfaceDescription,ifIndex,LinkSpeed
Get-NetConnectionProfile | Format-Table InterfaceAlias,InterfaceIndex,NetworkCategory,IPv4Connectivity
Get-NetIPAddress -AddressFamily IPv4 | Where-Object AddressState -eq 'Preferred' | Format-Table IPAddress,PrefixLength,InterfaceAlias
Write-Host 'Escucha TCP y descubrimiento local'
Get-NetTCPConnection -LocalPort 9473 -State Listen -ErrorAction SilentlyContinue | Format-Table LocalAddress,LocalPort,OwningProcess
Get-NetUDPEndpoint -LocalPort 5353 -ErrorAction SilentlyContinue | Format-Table LocalAddress,LocalPort,OwningProcess
Get-NetFirewallProfile | Format-Table Name,Enabled,DefaultInboundAction
Get-NetFirewallRule -DisplayName '*Nextbox*' -ErrorAction SilentlyContinue | Format-Table DisplayName,Profile,Enabled,Direction,Action
if (!$PermitirRedPrivada) {
  Write-Host 'Solo lectura. No se modificaron perfiles ni reglas.'
  return
}
if (!$IP) { throw 'Indica -IP con la IPv4 que aparece en Nextbox.' }
$addr = Get-NetIPAddress -AddressFamily IPv4 -IPAddress $IP
if (@($addr).Count -ne 1 -or $addr.IPAddress -ne $IP) { throw 'Selecciona una sola IP local.' }
$profile = Get-NetConnectionProfile -InterfaceIndex $addr.InterfaceIndex
if ($profile.NetworkCategory -ne 'Private') { throw 'Se requiere una red de confianza ya configurada como privada.' }
foreach ($pair in @(@('TCP',9473),@('UDP',5353))) {
  $proto,$port = $pair
  $name = "NextboxV2-$($addr.InterfaceIndex)-$proto-$port"
  if (Get-NetFirewallRule -Name $name -ErrorAction SilentlyContinue) { Write-Host "Ya existe $name"; continue }
  if ($PSCmdlet.ShouldProcess($exe,"Permitir $proto $port en $($addr.InterfaceAlias) solo red privada y subred local")) {
    New-NetFirewallRule -Name $name -DisplayName $name -Direction Inbound -Action Allow -Profile Private -InterfaceAlias $addr.InterfaceAlias -Program $exe -Protocol $proto -LocalPort $port -RemoteAddress LocalSubnet -EdgeTraversalPolicy Block
  }
}
