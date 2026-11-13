$ErrorActionPreference = 'SilentlyContinue'
$OutputEncoding = [Console]::OutputEncoding = [Text.Encoding]::UTF8
$base = 'C:\Users\wenst\Documents\Проект по умолчанию'
$log = Join-Path $base 'win11-probe2.log'
function W($m) { $line = "[{0}] {1}" -f (Get-Date -Format 'HH:mm:ss'), $m; Write-Host $line; Add-Content -Path $log -Value $line -Encoding UTF8 }

function Get-Win11Update($session) {
  $s = $session.CreateUpdateSearcher()
  $r = $s.Search("IsInstalled=0 and Type='Software'")
  for ($i = 0; $i -lt $r.Updates.Count; $i++) {
    $u = $r.Updates.Item($i)
    if ($u.Title -match 'Windows 11') { return $u }
  }
  return $null
}
function SWD { $s = (Get-ChildItem 'C:\Windows\SoftwareDistribution\Download' -Recurse -Force -File | Measure-Object Length -Sum); [math]::Round($s.Sum/1MB,1) }

W "=== Стратегия 1: $dl.Updates = @($u) (массив из одного) ==="
try {
  $session = New-Object -ComObject Microsoft.Update.Session
  $session.ClientApplicationID = 'Win11DL1'
  $u = Get-Win11Update $session
  W ("  найдено: {0} (EulaAccepted={1})" -f $u.Title, $u.EulaAccepted)
  $dl = $session.CreateUpdateDownloader()
  $dl.Updates = @($u)
  W ("  Updates.Count = {0}" -f $dl.Updates.Count)
  $res = $dl.Download()
  W ("  Download() -> ResultCode={0}" -f $res.ResultCode)
  W ("  SWD = {0} МБ" -f (SWD))
  if ($res.ResultCode -ne 2) { W "  НЕ УДАЛОСЬ (2 = успех)" }
} catch { W ("  ОШИБКА: {0}" -f $_.Exception.Message) }

if ((SWD) -lt 10) {
  W "=== Стратегия 2: InvokeMember SetProperty на Updates ==="
  try {
    $session2 = New-Object -ComObject Microsoft.Update.Session
    $session2.ClientApplicationID = 'Win11DL2'
    $u2 = Get-Win11Update $session2
    $dl2 = $session2.CreateUpdateDownloader()
    [void]$dl2.GetType().InvokeMember('Updates','SetProperty',$null,$dl2,@(@($u2)))
    W "  SetProperty OK"
    $res2 = $dl2.GetType().InvokeMember('Download','InvokeMethod',$null,$dl2,$null)
    W ("  Download -> ResultCode={0}" -f $res2.ResultCode)
    W ("  SWD = {0} МБ" -f (SWD))
  } catch { W ("  ОШИБКА: {0}" -f $_.Exception.Message) }
}

if ((SWD) -lt 10) {
  W "=== Стратегия 3: IUpdateCollection.Add через GetProperty ==="
  try {
    $session3 = New-Object -ComObject Microsoft.Update.Session
    $session3.ClientApplicationID = 'Win11DL3'
    $u3 = Get-Win11Update $session3
    $dl3 = $session3.CreateUpdateDownloader()
    $coll = $dl3.GetType().InvokeMember('Updates','GetProperty',$null,$dl3,$null)
    W ("  коллекция: {0}" -f ($coll -eq $null))
    if ($coll) {
      [void]$coll.GetType().InvokeMember('Add','InvokeMethod',$null,$coll,@($u3))
      W "  Add OK"
      $res3 = $dl3.GetType().InvokeMember('Download','InvokeMethod',$null,$dl3,$null)
      W ("  Download -> ResultCode={0}" -f $res3.ResultCode)
    }
    W ("  SWD = {0} МБ" -f (SWD))
  } catch { W ("  ОШИБКА: {0}" -f $_.Exception.Message) }
}

if ((SWD) -lt 10) {
  W "=== Стратегия 4: UsoClient StartInteractiveScan + StartDownload ==="
  Start-Process 'UsoClient.exe' -ArgumentList 'StartInteractiveScan' -WindowStyle Hidden
  Start-Sleep 20
  Start-Process 'UsoClient.exe' -ArgumentList 'StartDownload' -WindowStyle Hidden
  Start-Sleep 40
  W ("  SWD = {0} МБ" -f (SWD))
  $do = @(Get-DeliveryOptimizationStatus | Where-Object { $_.FileSize -gt 0 })
  W ("  DO файлов: {0}" -f $do.Count)
  $do | ForEach-Object { W ("     {0} {1}/{2} МБ" -f $_.Status, [math]::Round(($_.BytesFromHttp+$_.BytesFromPeers)/1MB,1), [math]::Round($_.FileSize/1MB,1)) }
}

W "=== ИТОГ ==="
W ("SWD = {0} МБ" -f (SWD))
$do = @(Get-DeliveryOptimizationStatus | Where-Object { $_.FileSize -gt 0 })
W ("DO файлов: {0}" -f $do.Count)
$do | ForEach-Object { W ("   {0} | {1} / {2} МБ | {3}" -f $_.Status, [math]::Round(($_.BytesFromHttp+$_.BytesFromPeers)/1MB,1), [math]::Round($_.FileSize/1MB,1), $_.FileId) }
