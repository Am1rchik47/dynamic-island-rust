$ErrorActionPreference = 'SilentlyContinue'
$base = 'C:\Users\wenst\Documents\Проект по умолчанию'
$csv = Join-Path $base 'win11-monitor.csv'
$txt = Join-Path $base 'win11-monitor.log'
$seen = New-Object System.Collections.Generic.HashSet[string]

function Sz($p) {
  if (Test-Path $p) {
    $s = (Get-ChildItem $p -Recurse -Force -File | Measure-Object Length -Sum).Sum
    return [math]::Round($s / 1MB, 1)
  }
  return 0
}

$lastBytes = 0
$lastTime = Get-Date
for ($i = 0; $i -lt 240; $i++) {
  $now = Get-Date
  $swd = Sz 'C:\Windows\SoftwareDistribution\Download'
  $bt = Sz "$env:ProgramData\Microsoft\Windows Defender\Scans\History\Service"

  $ad = Get-NetAdapterStatistics -ErrorAction SilentlyContinue | Where-Object { $_.ReceivedBytes -gt 0 } | Select-Object -First 1
  $rx = if ($ad) { $ad.ReceivedBytes } else { 0 }
  $secs = [math]::Max(($now - $lastTime).TotalSeconds, 1)
  $speed = [math]::Round((($rx - $lastBytes) / 1MB) / $secs, 2)
  $lastBytes = $rx; $lastTime = $now

  $free = [math]::Round((Get-PSDrive C).Free / 1GB, 1)
  $setup = @(Get-Process -Name 'setup','setuphost','SetupPrep','Windows11InstallationAssistant','MediaCreationTool','MoUsoCoreWorker','TiWorker' -ErrorAction SilentlyContinue | ForEach-Object { $_.Name }) -join ','

  $obj = [PSCustomObject]@{
    Time = $now.ToString('HH:mm:ss')
    DownloadMB = $swd
    SpeedMBs = $speed
    FreeGB = $free
    Setup = $setup
  }
  $obj | Export-Csv -Path $csv -Append -NoTypeInformation -Encoding UTF8

  # Новые события WU / установщика
  foreach ($log in @('Microsoft-Windows-WindowsUpdateClient/Operational','Microsoft-Windows-Servicing/Operational','Microsoft-Windows-Setup/Operational')) {
    Get-WinEvent -FilterHashtable @{LogName = $log; StartTime = (Get-Date).AddMinutes(-2) } -MaxEvents 8 -ErrorAction SilentlyContinue | ForEach-Object {
      $key = "$($_.TimeCreated.Ticks)|$($_.Id)|$($_.Message)"
      if ($seen.Add($key)) {
        $line = "[{0}] [{1}] ID={2} {3}" -f $_.TimeCreated.ToString('HH:mm:ss'), $log, $_.Id, (($_.Message -split "`r?`n") | Where-Object {$_} | Select-Object -First 2) -join ' | '
        Add-Content -Path $txt -Value $line -Encoding UTF8
      }
    }
  }
  Start-Sleep -Seconds 60
}
