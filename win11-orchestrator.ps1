$ErrorActionPreference = 'SilentlyContinue'
$base = 'C:\Users\wenst\Documents\Проект по умолчанию'
$log = Join-Path $base 'win11-download.log'
function W($m) {
  $line = "[{0}] {1}" -f (Get-Date -Format 'HH:mm:ss'), $m
  Add-Content -Path $log -Value $line -Encoding UTF8
}

W "=== Запуск загрузки через Update Orchestrator (UsoClient) ==="
W ("Админ: {0}" -f (New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator))

# Синхронизация состояния с сервером обновлений
W "UsoClient RefreshSettings..."
Start-Process 'UsoClient.exe' -ArgumentList 'RefreshSettings' -WindowStyle Hidden
Start-Sleep 10

W "UsoClient StartDownload..."
Start-Process 'UsoClient.exe' -ArgumentList 'StartDownload' -WindowStyle Hidden

# Проверяем, что загрузка реально пошла
$prev = 0
for ($i = 0; $i -lt 10; $i++) {
  Start-Sleep 30
  $swd = (Get-ChildItem 'C:\Windows\SoftwareDistribution\Download' -Recurse -Force -File | Measure-Object Length -Sum).Sum
  $mb = [math]::Round($swd / 1MB, 1)
  $delta = [math]::Round(($swd - $prev) / 1MB, 1)
  $prev = $swd
  $do = @(Get-DeliveryOptimizationStatus | Where-Object { $_.FileSize -gt 0 })
  $doInfo = ($do | ForEach-Object { "{0} {1}/{2}MB" -f $_.Status, [math]::Round(($_.BytesFromHttp + $_.BytesFromPeers)/1MB,1), [math]::Round($_.FileSize/1MB,1) }) -join '; '
  W ("каталог загрузок: {0} МБ (+{1} МБ за 30с) | DO: {2}" -f $mb, $delta, $doInfo)
  if ($mb -gt 50) { W "Загрузка идёт."; break }
}
W "=== Оркестратор отработал, мониторинг продолжается отдельно ==="
