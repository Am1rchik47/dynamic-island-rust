$ErrorActionPreference = 'SilentlyContinue'
$OutputEncoding = [Console]::OutputEncoding = [Text.Encoding]::UTF8
$base = 'C:\Users\wenst\Documents\Проект по умолчанию'
$logFile = Join-Path $base 'admin-cleanup2.log'
$log = New-Object System.Collections.Generic.List[string]
function Step($m) { $script:log.Add($m); Write-Host "  $m"; try { $script:log | Set-Content -Path $script:logFile -Encoding UTF8 } catch {} }

Write-Host "=== 4. Очистка хранилища компонентов WinSxS ===" -ForegroundColor Cyan
$dismOut = Join-Path $base 'dism-sxs.txt'
$p = Start-Process -FilePath 'dism.exe' -ArgumentList '/Online','/Cleanup-Image','/StartComponentCleanup','/NoRestart' -NoNewWindow -PassThru -Wait -RedirectStandardOutput $dismOut
Step ("DISM StartComponentCleanup завершён, код {0}" -f $p.ExitCode)
Get-Content $dismOut -Tail 8 | ForEach-Object { Write-Host "    $_"; $script:log.Add("DISM: $_") }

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
    Remove-Item $l -Recurse -Force
    if (-not (Test-Path $l)) { Step ("удалён хвост: {0} ({1} МБ)" -f $l, [math]::Round($sz/1MB,1)) }
  }
}
if (Test-Path 'C:\inetpub') {
  if ((Get-ChildItem 'C:\inetpub' -Recurse -Force -File).Count -eq 0) {
    Remove-Item 'C:\inetpub' -Recurse -Force
    Step "удалён пустой C:\inetpub (хвост IIS)"
  }
}

Write-Host "`n=== 6. Удаление встроенных UWP-приложений (bloat) ===" -ForegroundColor Cyan
$bloat = @(
  'Microsoft.Microsoft3DViewer','Microsoft.BingWeather','Microsoft.GetHelp','Microsoft.Getstarted',
  'Microsoft.MicrosoftOfficeHub','Microsoft.MicrosoftSolitaireCollection','Microsoft.People',
  'Microsoft.WindowsFeedbackHub','Microsoft.WindowsMaps','Microsoft.ZuneMusic','Microsoft.ZuneVideo',
  'Microsoft.WindowsSoundRecorder','Microsoft.MicrosoftStickyNotes','Microsoft.Clipchamp.Clipchamp',
  'MicrosoftTeams','MicrosoftCorporationII.MicrosoftFamily','Microsoft.MixedReality.Portal',
  'Microsoft.YourPhone','Microsoft.549981C3F5F10','Microsoft.Xbox*'
)
$removed = 0
foreach ($b in $bloat) {
  Get-AppxPackage -Name $b -AllUsers | ForEach-Object {
    $n = $_.Name
    Remove-AppxPackage -Package $_.PackageFullName -AllUsers
    if (-not (Get-AppxPackage -Package $_.PackageFullName)) { Step ("удалено UWP: {0}" -f $n); $script:removed++ }
  }
}
Step ("всего удалено UWP-приложений: {0}" -f $removed)

Write-Host "`n=== 7. Оптимизация SSD и служб ===" -ForegroundColor Cyan
try { Optimize-Volume -DriveLetter C -ReTrim -ErrorAction Stop; Step "TRIM для SSD выполнен (диск C:)" } catch { Step "TRIM: $($_.Exception.Message)" }
try { Set-Service -Name 'AmazingService' -StartupType Manual -ErrorAction Stop; Step "AmazingService: автозапуск -> Вручную" } catch { Step "AmazingService: $($_.Exception.Message)" }
cmd /c "fsutil behavior set disablelastaccess 1 > nul 2>&1"
Step "NTFS: обновление времени доступа отключено (снижает износ SSD)"

Write-Host "`n=== 8. Корзина и очереди ===" -ForegroundColor Cyan
Clear-RecycleBin -Force
Step "корзина очищена"

Write-Host "`n=== 9. Полное сканирование Defender (фон) ===" -ForegroundColor Cyan
$plat = (Get-ChildItem 'C:\ProgramData\Microsoft\Windows Defender\Platform' -Directory | Sort-Object Name -Desc | Select-Object -First 1).FullName
$mp = Join-Path $plat 'MpCmdRun.exe'
if (Test-Path $mp) {
  Start-Process -FilePath $mp -ArgumentList '-Scan','-ScanType','2' -WindowStyle Hidden
  Step "полное сканирование запущено в фоне"
} else { Step "MpCmdRun не найден" }

Write-Host "`n=== 10. Итоговое состояние ===" -ForegroundColor Cyan
$free = (Get-PSDrive C).Free
Step ("свободно на C: {0} ГБ" -f [math]::Round($free/1GB,1))
$mpst = Get-MpComputerStatus
Step ("Defender: антивирус={0}, сигнатуры={1}" -f $mpst.AntivirusEnabled, $mpst.AntivirusSignatureLastUpdated)
Step ("угроз в истории: {0}" -f (Get-MpThreatDetection | Measure-Object).Count)
$log | Set-Content -Path $logFile -Encoding UTF8
Write-Host "`nГОТОВО" -ForegroundColor Green
