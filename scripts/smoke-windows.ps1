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
$run = @{
    FilePath = $python; ArgumentList = "-u", "$work\smoke.py", "$work\app"; WorkingDirectory = $work
    Credential = New-Object pscredential($name, $secret); LoadUserProfile = $true; UseNewEnvironment = $true
    RedirectStandardOutput = "$work\out.txt"; RedirectStandardError = "$work\err.txt"; PassThru = $true; Wait = $true
}
$process = Start-Process @run
Get-Content "$work\out.txt", "$work\err.txt"
exit $process.ExitCode
