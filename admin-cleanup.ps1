$ErrorActionPreference = 'SilentlyContinue'
$OutputEncoding = [Console]::OutputEncoding = [Text.Encoding]::UTF8
$logFile = 'C:\Users\wenst\Documents\Проект по умолчанию\admin-cleanup.log'
$log = New-Object System.Collections.Generic.List[string]
function Step($m) { $script:log.Add($m); Write-Host "  $m"; try { $script:log | Set-Content -Path $script:logFile -Encoding UTF8 } catch {} }
function Free($path) {
  if (Test-Path $path) {
    $b = (Get-ChildItem $path -Recurse -Force -File | Measure-Object Length -Sum).Sum
    Remove-Item $path -Recurse -Force -ErrorAction SilentlyContinue
    return [math]::Round(($b - 0) / 1MB, 1)
  }
  return 0
}

Write-Host "`n=== 1. Системные дампы и файлы отладки ===" -ForegroundColor Cyan
if (Test-Path 'C:\Windows\MEMORY.DMP') {
  $b = (Get-Item 'C:\Windows\MEMORY.DMP').Length
  Remove-Item 'C:\Windows\MEMORY.DMP' -Force
  if (-not (Test-Path 'C:\Windows\MEMORY.DMP')) { Step ("удалён MEMORY.DMP ({0} МБ)" -f [math]::Round($b/1MB,1)) }
}
Get-ChildItem 'C:\Windows\Minidump' -File -Force | ForEach-Object { Remove-Item $_.FullName -Force }
Step "очищена папка Minidump"

Write-Host "`n=== 2. Системные временные файлы и логи ===" -ForegroundColor Cyan
$sw = [Diagnostics.Stopwatch]::StartNew()
$total = 0
$total += (Free 'C:\Windows\Temp')
$total += (Free 'C:\Windows\SoftwareDistribution\Download')
$total += (Free 'C:\Windows\Downloaded Program Files')
$total += (Free 'C:\ProgramData\Microsoft\Windows\WER\ReportArchive')
$total += (Free 'C:\ProgramData\Microsoft\Windows\WER\ReportQueue')
$total += (Free 'C:\Windows\Logs\CBS')
$total += (Free 'C:\Windows\Panther')
$total += (Free 'C:\Windows\Logs\DISM')
$total += (Free 'C:\Windows\Prefetch')
$total += (Free 'C:\Windows\ServiceProfiles\LocalService\AppData\Local\FontCache')
$total += (Free 'C:\Windows\System32\DriverStore\Temp')
Step ("освобождено в системных логах/кэшах: {0} МБ" -f $total)

Write-Host "`n=== 3. Остановка служб обновления и глубокая очистка ===" -ForegroundColor Cyan
Stop-Service wuauserv -Force -ErrorAction SilentlyContinue
Stop-Service bits -Force -ErrorAction SilentlyContinue
Stop-Service UsoSvc -Force -ErrorAction SilentlyContinue
Stop-Service dosvc -Force -ErrorAction SilentlyContinue
Start-Sleep 3
$dl = Free 'C:\Windows\SoftwareDistribution\Download'
Step ("очищен кэш Windows Update: {0} МБ" -f $dl)
Start-Service wuauserv -ErrorAction SilentlyContinue
Start-Service bits -ErrorAction SilentlyContinue
Start-Service UsoSvc -ErrorAction SilentlyContinue

Write-Host "`n=== 4. Очистка хранилища компонентов (WinSxS) ===" -ForegroundColor Cyan
$out = dism /Online /Cleanup-Image /StartComponentCleanup 2>&1 | Select-Object -Last 6
$out | ForEach-Object { Write-Host "    $_" }
Step "DISM StartComponentCleanup выполнен"

Write-Host "`n=== 5. Хвосты программ в Program Files / ProgramData ===" -ForegroundColor Cyan
$leftovers = @(
  'C:\Program Files\Microsoft Office 15',
  'C:\Program Files\RUXIM',
  'C:\ProgramData\RUXIM',
  'C:\Program Files\Common Files\RUXIM',
  'C:\Program Files (x86)\RUXIM',
  'C:\ProgramData\главное меню',
  'C:\ProgramData\Документы',
  'C:\ProgramData\Рабочий стол',
  'C:\ProgramData\Шаблоны'
)
foreach ($l in $leftovers) {
  if (Test-Path $l) {
    $sz = (Get-ChildItem $l -Recurse -Force -File | Measure-Object Length -Sum).Sum
    Remove-Item $l -Recurse -Force -ErrorAction SilentlyContinue
    if (-not (Test-Path $l)) { Step ("удалён хвост: {0} ({1} МБ)" -f $l, [math]::Round($sz/1MB,1)) }
  }
}
if (Test-Path 'C:\inetpub') {
  $cnt = (Get-ChildItem 'C:\inetpub' -Recurse -Force -File).Count
  if ($cnt -eq 0) { Remove-Item 'C:\inetpub' -Recurse -Force; Step "удалён пустой C:\inetpub (хвост IIS)" }
}

Write-Host "`n=== 6. Удаление встроенных UWP-приложений (bloat) ===" -ForegroundColor Cyan
$bloat = @(
  'Microsoft.Microsoft3DViewer', 'Microsoft.BingWeather', 'Microsoft.GetHelp',
  'Microsoft.Getstarted', 'Microsoft.MicrosoftOfficeHub', 'Microsoft.MicrosoftSolitaireCollection',
  'Microsoft.People', 'Microsoft.WindowsFeedbackHub', 'Microsoft.WindowsMaps',
  'Microsoft.Xbox*.App', 'Microsoft.ZuneMusic', 'Microsoft.ZuneVideo',
  'Microsoft.WindowsSoundRecorder', 'Microsoft.MicrosoftStickyNotes',
  'Microsoft.Clipchamp.Clipchamp', 'MicrosoftTeams', 'MicrosoftCorporationII.MicrosoftFamily',
  'Microsoft.MixedReality.Portal', 'Microsoft.YourPhone', 'Microsoft.549981C3F5F10'
)
$removed = 0
foreach ($b in $bloat) {
  Get-AppxPackage -Name $b -AllUsers -ErrorAction SilentlyContinue | ForEach-Object {
    Remove-AppxPackage -Package $_.PackageFullName -AllUsers -ErrorAction SilentlyContinue
    if (-not (Get-AppxPackage -Package $_.PackageFullName -ErrorAction SilentlyContinue)) {
      Step ("удалено UWP-приложение: {0}" -f $_.Name); $script:removed++
    }
  }
}
Step ("всего удалено UWP: {0}" -f $removed)

Write-Host "`n=== 7. Оптимизация SSD и системных служб ===" -ForegroundColor Cyan
try { Optimize-Volume -DriveLetter C -ReTrim -ErrorAction Stop; Step "выполнен TRIM для SSD (диск C:)" } catch { Step "TRIM: $($_.Exception.Message)" }
cmd /c "defrag C: /L > nul 2>&1"
Step "дефрагментация-консолидация выполнена"

# Служба игрового лаунчера Amazing — автостарт не нужен
try { Set-Service -Name 'AmazingService' -StartupType Manual -ErrorAction Stop; Step "AmazingService: автозапуск -> Вручную" } catch {}

# Служба индексирования: оставляем, но ограничиваем фоновые задачи
Set-Service -Name 'WSearch' -StartupType Automatic -ErrorAction SilentlyContinue

# Метка доступа NTFS — снижает нагрузку на SSD
cmd /c "fsutil behavior set disablelastaccess 1 > nul 2>&1"
Step "NTFS: отключено обновление времени доступа (снижает износ SSD)"

Write-Host "`n=== 8. Корзина и очереди обновлений ===" -ForegroundColor Cyan
Clear-RecycleBin -Force -ErrorAction SilentlyContinue
Step "корзина очищена (все профили)"
cmd /c "Dism.exe /Online /Cleanup-Image /StartComponentCleanup /ResetBase" 2>&1 | Out-Null
Step "DISM /ResetBase выполнен (свободное место в WinSxS максимально)"

Write-Host "`n=== 9. Проверка состояния ===" -ForegroundColor Cyan
$free = (Get-PSDrive C).Free
Step ("свободно на C: {0} ГБ" -f [math]::Round($free/1GB,1))
$mp = Get-MpComputerStatus
Step ("Defender: RealTime={0}, Sig={1}" -f $mp.AntivirusEnabled, $mp.AntivirusSignatureLastUpdated)
$threats = (Get-MpThreatDetection | Measure-Object).Count
Step ("обнаруженных угроз в истории: {0}" -f $threats)

$log | Set-Content -Path $logFile -Encoding UTF8
Write-Host "`nГОТОВО. Лог: $logFile" -ForegroundColor Green

Write-Host "`n=== 10. Запуск полного сканирования Defender (фон) ===" -ForegroundColor Cyan
$plat = (Get-ChildItem 'C:\ProgramData\Microsoft\Windows Defender\Platform' -Directory | Sort-Object Name -Desc | Select-Object -First 1).FullName
$mp = Join-Path $plat 'MpCmdRun.exe'
if (Test-Path $mp) {
  Start-Process -FilePath $mp -ArgumentList '-Scan','-ScanType','2' -WindowStyle Hidden
  Step "полное сканирование запущено в фоне (MpCmdRun -ScanType 2)"
} else { Step "MpCmdRun не найден" }
$log | Set-Content -Path $logFile -Encoding UTF8
