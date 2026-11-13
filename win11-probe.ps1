$ErrorActionPreference = 'SilentlyContinue'
$OutputEncoding = [Console]::OutputEncoding = [Text.Encoding]::UTF8
$base = 'C:\Users\wenst\Documents\Проект по умолчанию'
$log = Join-Path $base 'win11-probe.log'
function W($m) { $line = "[{0}] {1}" -f (Get-Date -Format 'HH:mm:ss'), $m; Write-Host $line; Add-Content -Path $log -Value $line -Encoding UTF8 }

W "=== 1. Политики Windows Update ==="
foreach ($k in @('HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate','HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU','HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\UX','HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\TargetReleaseVersion','HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\TargetReleaseVersionInfo')) {
  if (Test-Path $k) { W ("ПОЛИТИКА {0}:" -f $k); Get-ItemProperty $k | Get-Member -MemberType NoteProperty | Where-Object {$_.Name -notlike 'PS*'} | ForEach-Object { W ("   {0} = {1}" -f $_.Name, (Get-ItemProperty $k).($_.Name)) } }
}
W "=== 2. Пауза / настройки UX ==="
$ux = 'HKLM:\SOFTWARE\Microsoft\WindowsUpdate\UX\Settings'
if (Test-Path $ux) { Get-ItemProperty $ux | Get-Member -MemberType NoteProperty | Where-Object {$_.Name -notlike 'PS*'} | ForEach-Object { W ("   {0} = {1}" -f $_.Name, (Get-ItemProperty $ux).($_.Name)) } }
W "=== 3. Состояние Update Orchestrator (UsoClient) ==="
Get-Service wuauserv,bits,usosvc,DoSvc | ForEach-Object { W ("   {0}: {1} / {2}" -f $_.Name,$_.Status,$_.StartType) }
W "=== 4. Детали обновления Windows 11 ==="
$session = New-Object -ComObject Microsoft.Update.Session
$session.ClientApplicationID = 'Probe'
$searcher = $session.CreateUpdateSearcher()
$res = $searcher.Search("IsInstalled=0 and Type='Software'")
for ($i = 0; $i -lt $res.Updates.Count; $i++) {
  $u = $res.Updates.Item($i)
  W ("--- [{0}] {1}" -f $i, $u.Title)
  foreach ($p in @('IsDownloaded','IsInstalled','IsMandatory','IsHidden','IsApplicable','EulaAccepted','EulaText','DownloadPriority','RebootRequired','Type','MaxSize','MinDownloadSize','LastDownloadSuccessDate','BrowseOnly','AutoSelectOnSiteSites')) {
    try { $v = $u.$p; if ($v -is [bool] -or $v -is [int] -or $v -is [long]) { W ("      {0} = {1}" -f $p, $v) } elseif ($null -ne $v -and "$v".Length -lt 200) { W ("      {0} = {1}" -f $p, "$v") } } catch { W ("      {0} = <err>" -f $p) }
  }
  try { W ("      EULA (первые 200): {0}" -f ("$($u.EulaText)".Substring(0,[Math]::Min(200,"$($u.EulaText)".Length)))) } catch {}
  try { W ("      Тип: Software={0} Driver={1}" -f $u.IsTypeSelected(1), $u.IsTypeSelected(2)) } catch {}
}
W "=== 5. Попытка принять EULA и поставить в очередь загрузки ==="
$session2 = New-Object -ComObject Microsoft.Update.Session
$session2.ClientApplicationID = 'ProbeAccept'
$s2 = $session2.CreateUpdateSearcher()
$r2 = $s2.Search("IsInstalled=0 and Type='Software'")
for ($i = 0; $i -lt $r2.Updates.Count; $i++) {
  $u = $r2.Updates.Item($i)
  if ($u.Title -match 'Windows 11') {
    try { $u.AcceptEula(); W ("   EULA принята для {0}" -f $u.Title) } catch { W ("   AcceptEula: {0}" -f $_.Exception.Message) }
    try {
      $dl = $session2.CreateUpdateDownloader()
      $dl.ClientApplicationID = 'ProbeAccept'
      # добавляем по одному, чтобы обойти проблему маршалинга массива
      $dl.Updates.Clear()
      $added = $dl.Updates.Add($u)
      W ("   Добавлено в загрузчик: {0} (Updates.Count={1})" -f $added, $dl.Updates.Count)
      $res = $dl.Download()
      W ("   Download() результат: {0}" -f $res.ResultCode)
    } catch { W ("   Download ошибка: {0}" -f $_.Exception.Message) }
  }
}
W "=== 6. Состояние после попытки ==="
$swd = (Get-ChildItem 'C:\Windows\SoftwareDistribution\Download' -Recurse -Force -File | Measure-Object Length -Sum)
W ("   SoftwareDistribution\Download: {0} МБ" -f [math]::Round($swd.Sum/1MB,1))
$do = @(Get-DeliveryOptimizationStatus | Where-Object { $_.FileSize -gt 0 })
W ("   DO файлов: {0}" -f $do.Count)
$do | ForEach-Object { W ("      {0} {1}/{2} МБ" -f $_.Status, [math]::Round(($_.BytesFromHttp+$_.BytesFromPeers)/1MB,1), [math]::Round($_.FileSize/1MB,1)) }
W "=== Конец проба ==="
