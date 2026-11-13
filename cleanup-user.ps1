$ErrorActionPreference = 'SilentlyContinue'
$OutputEncoding = [Console]::OutputEncoding = [Text.Encoding]::UTF8
$log = @()
function Step($msg) { Write-Host "  $msg"; $script:log += $msg }

Write-Host "`n=== 1. Кэши браузеров ===" -ForegroundColor Cyan
$browserCaches = @(
  "$env:LOCALAPPDATA\Google\Chrome\User Data\Default\Cache",
  "$env:LOCALAPPDATA\Google\Chrome\User Data\Default\Code Cache",
  "$env:LOCALAPPDATA\Google\Chrome\User Data\Default\GPUCache",
  "$env:LOCALAPPDATA\Google\Chrome\User Data\Default\Service Worker\CacheStorage",
  "$env:LOCALAPPDATA\Microsoft\Edge\User Data\Default\Cache",
  "$env:LOCALAPPDATA\Microsoft\Edge\User Data\Default\Code Cache",
  "$env:LOCALAPPDATA\Microsoft\Edge\User Data\Default\GPUCache",
  "$env:LOCALAPPDATA\Microsoft\Edge\User Data\Default\Service Worker\CacheStorage"
)
$freed = 0
foreach ($c in $browserCaches) {
  if (Test-Path $c) {
    $before = (Get-ChildItem $c -Recurse -Force -File | Measure-Object Length -Sum).Sum
    Get-ChildItem $c -Recurse -Force -File | Remove-Item -Force
    $after = (Get-ChildItem $c -Recurse -Force -File | Measure-Object Length -Sum).Sum
    $d = [math]::Round(($before - $after) / 1MB, 1)
    $freed += ($before - $after)
    if ($d -gt 0) { Step ("{0,-95} -{1} МБ" -f (Split-Path $c -Leaf), $d) }
  }
}
Step ("Освобождено браузерами: {0} МБ" -f [math]::Round($freed / 1MB, 1))

Write-Host "`n=== 2. Пользовательские временные файлы ===" -ForegroundColor Cyan
$tempTargets = @(
  "$env:TEMP",
  "$env:LOCALAPPDATA\Temp",
  "$env:LOCALAPPDATA\D3DSCache",
  "$env:LOCALAPPDATA\Microsoft\Windows\Explorer",
  "$env:LOCALAPPDATA\CrashDumps",
  "$env:LOCALAPPDATA\SquirrelTemp",
  "$env:LOCALAPPDATA\NVIDIA\DXCache",
  "$env:LOCALAPPDATA\NVIDIA\GLCache"
)
$freed = 0
foreach ($t in $tempTargets) {
  if (Test-Path $t) {
    $before = (Get-ChildItem $t -Recurse -Force -File | Measure-Object Length -Sum).Sum
    Get-ChildItem $t -Recurse -Force -File | Where-Object { $_.LastWriteTime -lt (Get-Date).AddDays(-1) } | Remove-Item -Force
    Get-ChildItem $t -Recurse -Force -Directory | Where-Object { $_.LastWriteTime -lt (Get-Date).AddDays(-7) } | Remove-Item -Recurse -Force
    $after = (Get-ChildItem $t -Recurse -Force -File | Measure-Object Length -Sum).Sum
    $d = [math]::Round(($before - $after) / 1MB, 1)
    $freed += ($before - $after)
    if ($d -gt 0) { Step ("{0,-95} -{1} МБ" -f $t, $d) }
  }
}
Step ("Освобождено в Temp: {0} МБ" -f [math]::Round($freed / 1MB, 1))

Write-Host "`n=== 3. Пустые хвосты удалённых программ (AppData) ===" -ForegroundColor Cyan
$orphans = @(
  "$env:APPDATA\Opera Software", "$env:APPDATA\Yandex", "$env:APPDATA\Adobe",
  "$env:LOCALAPPDATA\Mozilla", "$env:APPDATA\Mozilla", "$env:LOCALAPPDATA\CEF",
  "$env:APPDATA\WizTree3", "$env:APPDATA\SmartSteamEmu"
)
foreach ($o in $orphans) {
  if (Test-Path $o) {
    $sz = (Get-ChildItem $o -Recurse -Force -File | Measure-Object Length -Sum).Sum
    $cnt = (Get-ChildItem $o -Recurse -Force -File).Count
    Remove-Item $o -Recurse -Force
    if (-not (Test-Path $o)) { Step ("удалено: {0} ({1} файлов, {2} МБ)" -f $o, $cnt, [math]::Round($sz/1MB,2)) }
  }
}

Write-Host "`n=== 4. Карантин спорных хвостов в корне C:\ ===" -ForegroundColor Cyan
$quarantine = 'C:\Users\wenst\Documents\cleanup-quarantine'
New-Item -ItemType Directory -Path $quarantine -Force | Out-Null
# Спорные/возможно нужные хвосты -> карантин (можно удалить папку целиком)
$rootJunk = @('C:\export', 'C:\data', 'C:\websymbols', 'C:\$SysReset')
foreach ($r in $rootJunk) {
  if (Test-Path $r) {
    $sz = (Get-ChildItem $r -Recurse -Force -File | Measure-Object Length -Sum).Sum
    try {
      Move-Item $r -Destination $quarantine -Force
      Step ("в карантин: {0} ({1} МБ)" -f $r, [math]::Round($sz/1MB,1))
    } catch { Step ("НЕ удалось переместить $r : $($_.Exception.Message)") }
  }
}
# Дублирующий архив установщика игры (сама игра уже установлена в C:\Games) -> удаление
if (Test-Path 'C:\uTorria') {
  $sz = (Get-ChildItem 'C:\uTorria' -Recurse -Force -File | Measure-Object Length -Sum).Sum
  Remove-Item 'C:\uTorria' -Recurse -Force -ErrorAction SilentlyContinue
  if (-not (Test-Path 'C:\uTorria')) { Step ("удалён дублирующий архив установщика: C:\uTorria ({0} МБ)" -f [math]::Round($sz/1MB,1)) }
}

Write-Host "`n=== 5. Оптимизация настроек (HKCU) ===" -ForegroundColor Cyan
# Game DVR off (игровой ноутбук, экономит место и снижает фоновую нагрузку)
New-Item -Path 'HKCU:\System\GameConfigStore' -Force | Out-Null
Set-ItemProperty 'HKCU:\System\GameConfigStore' -Name 'GameDVR_Enabled' -Value 0 -Type DWord
Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\GameDVR' -Name 'AppCaptureEnabled' -Value 0 -Type DWord
Step "GameDVR / Game Bar запись отключена"

# Storage Sense вкл
New-Item -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\StorageSense\Parameters\StoragePolicy' -Force | Out-Null
Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\StorageSense\Parameters\StoragePolicy' -Name '01' -Value 1 -Type DWord
Step "Storage Sense включён (автоочистка временных файлов)"

# Отключение анимаций (экономит CPU/GPU на 4 ГБ RAM + встроенной графике)
Set-ItemProperty 'HKCU:\Control Panel\Desktop\WindowMetrics' -Name 'MinAnimate' -Value '0' -Type String
Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects' -Name 'VisualFXSetting' -Value 2 -Type DWord
Step "Анимации окон отключены"

# Отключение советов/рекомендаций и телеметрии-подсказок
New-Item -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager' -Force | Out-Null
foreach ($n in 'SilentInstalledAppsEnabled','SystemPaneSuggestionsEnabled','SoftLandingEnabled','SubscribedContent-338388Enabled','SubscribedContent-310093Enabled','SubscribedContent-338389Enabled','RotatingLockScreenEnabled','PreInstalledAppsEnabled','ContentDeliveryAllowed') {
  Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager' -Name $n -Value 0 -Type DWord
}
Step "Советы Windows и предустановленные приложения в меню «Пуск» отключены"

# Отключение фоновой доставки обновлений вне регламента (экономит трафик и батарею)
New-Item -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\DeliveryOptimization' -Force | Out-Null
Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\DeliveryOptimization' -Name 'DownloadMode' -Value 0 -Type DWord
Step "Delivery Optimization: отключена раздача обновлений соседям (P2P)"

# Отключение прозрачности ( небольшой прирост производительности на встроенной графике)
Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' -Name 'EnableTransparency' -Value 0 -Type DWord
Step "Эффект прозрачности отключён"

Write-Host "`n=== 6. Управление автозагрузкой ===" -ForegroundColor Cyan
# StartupApproved: 02 = отключено (обратимо, программы остаются установлены)
$sa = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'
New-Item -Path $sa -Force | Out-Null
$disable = @('Steam', 'MicrosoftEdgeAutoLaunch_727E58CE96804157E158FE078E1ABE34', 'uTorria')
foreach ($n in $disable) {
  $bytes = [byte[]](2,0,0,0,0,0,0,0,0,0,0,0)
  Set-ItemProperty $sa -Name $n -Value $bytes -Type Binary
  Step ("автозагрузка отключена: {0}" -f $n)
}

# Снять сам Run для uTorria (он же тянет в фоне и качает торренты)
Remove-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name 'uTorria' -ErrorAction SilentlyContinue
Step "Run-ключ uTorria удалён"

Write-Host "`n=== 7. Очистка корзины и DNS ===" -ForegroundColor Cyan
Clear-RecycleBin -Force -ErrorAction SilentlyContinue
Step "Корзина очищена"
ipconfig /flushdns | Out-Null
Step "DNS-кэш сброшен"

Write-Host "`n=== ИТОГ (без прав админа) ===" -ForegroundColor Green
Write-Host $log -join "`n"
