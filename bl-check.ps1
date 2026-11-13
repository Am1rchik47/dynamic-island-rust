$ErrorActionPreference='SilentlyContinue'
$out = 'C:\Users\wenst\Documents\Проект по умолчанию\bl.txt'
$lines = @()
try { Get-BitLockerVolume | ForEach-Object { $lines += ("BitLocker {0}: Status={1} Protection={2} Enc%={3}" -f $_.MountPoint,$_.VolumeStatus,$_.ProtectionStatus,$_.EncryptionPercentage) } } catch { $lines += ("BitLocker err: " + $_.Exception.Message) }
$lines += "--- Secure Boot / LabConfig ---"
$lines += ("SecureBoot=" + (Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\SecureBoot\State' -EA SilentlyContinue).UEFISecureBootEnabled)
$lines += ("LabConfig exists: " + (Test-Path 'HKLM:\SYSTEM\Setup\MoSetup\LabConfig'))
$lines | Set-Content $out -Encoding UTF8