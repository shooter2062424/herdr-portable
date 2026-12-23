# Runs smoke.py on Windows as a fresh standard user: herdr-core doesn't resume
# programs for an administrator, which CI's own account is.
$ErrorActionPreference = "Stop"
$name = "smoke"
$secret = ConvertTo-SecureString ([guid]::NewGuid().ToString() + "aA1!") -AsPlainText -Force
New-LocalUser -Name $name -Password $secret | Out-Null
Add-LocalGroupMember -SID S-1-5-32-545 -Member $name # Users
$work = Join-Path $env:SystemDrive "\smoke"
New-Item -ItemType Directory -Force $work | Out-Null
Copy-Item -Recurse (Get-ChildItem try)[0].FullName "$work\app"
Copy-Item scripts\smoke.py $work
icacls $work /grant "${name}:(OI)(CI)M" /Q | Out-Null
$python = (Get-Command python).Source
# A process started for another user gets a bare environment: say who and where it is.
$home_ = Join-Path $env:SystemDrive "\Users\$name"
@"
@echo off
set "USERNAME=$name"
set "USERPROFILE=$home_"
set "HOMEDRIVE=$env:SystemDrive"
set "HOMEPATH=\Users\$name"
set "APPDATA=$home_\AppData\Roaming"
set "LOCALAPPDATA=$home_\AppData\Local"
set "TEMP=$home_\AppData\Local\Temp"
set "TMP=$home_\AppData\Local\Temp"
set "PATH=$env:PATH"
"$python" -u "$work\smoke.py" "$work\app"
"@ | Set-Content -Encoding ascii "$work\run.cmd"
$run = @{
    FilePath = "$env:SystemRoot\System32\cmd.exe"; ArgumentList = "/c", "$work\run.cmd"; WorkingDirectory = $work
    Credential = New-Object pscredential($name, $secret); LoadUserProfile = $true
    RedirectStandardOutput = "$work\out.txt"; RedirectStandardError = "$work\err.txt"; PassThru = $true; Wait = $true
}
$process = Start-Process @run
Get-Content "$work\out.txt", "$work\err.txt"
exit $process.ExitCode
