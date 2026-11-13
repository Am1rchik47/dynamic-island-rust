$ErrorActionPreference = 'Continue'
$OutputEncoding = [Console]::OutputEncoding = [Text.Encoding]::UTF8
$base = 'C:\Users\wenst\Documents\Проект по умолчанию'
$log = Join-Path $base 'win11-download.log'
function W($m) {
  $line = "[{0}] {1}" -f (Get-Date -Format 'HH:mm:ss'), $m
  Write-Host $line
  Add-Content -Path $log -Value $line -Encoding UTF8
}

W "=== Загрузка Windows 11 через Windows Update Agent ==="
W ("Админ: {0}" -f (New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator))

try {
  $session = New-Object -ComObject Microsoft.Update.Session
  $session.ClientApplicationID = 'Win11DownloadAgent'
  $searcher = $session.CreateUpdateSearcher()
  W "Ищу обновления..."
  $result = $searcher.Search("IsInstalled=0 and Type='Software'")
  W ("Найдено обновлений: {0}" -f $result.Updates.Count)

  $targets = @()
  for ($i = 0; $i -lt $result.Updates.Count; $i++) {
    $u = $result.Updates.Item($i)
    W ("  [{0}] {1} | скачан={2} | обязательное={3}" -f $i, $u.Title, $u.IsDownloaded, $u.IsMandatory)
    if ($u.Title -match 'Windows 11') { $targets += $u }
  }

  if ($targets.Count -eq 0) {
    W "Windows 11 в списке обновлений НЕ найден — загрузка не запущена"
  } else {
    $downloader = $session.CreateUpdateDownloader()
    $downloader.Updates = $targets
    $names = @($targets | ForEach-Object { $_.Title }) -join ', '
    W ("Запускаю загрузку: {0}" -f $names)
    W "Объём ~5-6 ГБ, скорость зависит от интернета. Идёт в фоне."
    $downloader.Download()
    W ("Загрузка завершена, код результата: {0}" -f $downloader.ResultCode)
    foreach ($u in $downloader.Updates) { W ("  {0} -> IsDownloaded={1} ResultCode={2}" -f $u.Title, $u.IsDownloaded, $u.ResultCode) }
  }
} catch {
  W ("ОШИБКА: {0}" -f $_.Exception.Message)
  W ($_.ScriptStackTrace)
}
W "=== Процесс завершён ==="
