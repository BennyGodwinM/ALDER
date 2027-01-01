# What alder.exe does with no arguments on Windows:
#   1. In a console of its own, as a double-click gives it: starts the UI and serves the page.
#   2. In a console that a shell already holds: prints the usage and exits 0.
# Usage: pwsh launch.ps1 <alder.exe>. Exit 1 on failure. Stops only the processes it starts.
param(
  [Parameter(Mandatory)][string]$Exe,
  # Set only when the script runs itself as the shell of check 2.
  [string]$Result
)
$ErrorActionPreference = 'Stop'
$Exe = (Resolve-Path -LiteralPath $Exe).Path

if ($Result) {
  $r = @{ redirected = [Console]::IsInputRedirected -or [Console]::IsOutputRedirected -or [Console]::IsErrorRedirected }
  try {
    $raw = $Host.UI.RawUI
    $width = $raw.BufferSize.Width
    # So that the usage does not scroll out of reach.
    try { $raw.BufferSize = [System.Management.Automation.Host.Size]::new($width, 3000) } catch { Write-Host "$_" }
    Clear-Host
    # -NoNewWindow shares this console and redirects nothing.
    $app = Start-Process -FilePath $Exe -NoNewWindow -PassThru
    $null = $app.Handle # without this, ExitCode can be empty
    if ($app.WaitForExit(30000)) { $r.exit = $app.ExitCode } else { $app.Kill(); $r.error = 'still running after 30 s' }
    $last = $raw.CursorPosition.Y
    $cells = $raw.GetBufferContents([System.Management.Automation.Host.Rectangle]::new(0, 0, $width - 1, $last))
    $r.screen = (0..$last | ForEach-Object {
      $y = $_
      (-join (0..($width - 1) | ForEach-Object { $cells[$y, $_].Character })).TrimEnd()
    }) -join "`n"
  } catch { $r.error = "$_" }
  $r | ConvertTo-Json | Set-Content -LiteralPath $Result
  exit 0
}

$dir = Join-Path ([IO.Path]::GetTempPath()) "alder-launch-$PID"
New-Item -ItemType Directory -Force $dir | Out-Null
$failures = @()

# 1. Start-Process with no redirection gives the program a new console.
$app = Start-Process -FilePath $Exe -WorkingDirectory $dir -PassThru
$null = $app.Handle # without this, ExitCode can be empty
try {
  $port = $null
  for ($i = 0; $i -lt 60 -and -not $port -and -not $app.HasExited; $i++) {
    Start-Sleep -Milliseconds 500
    $port = (Get-NetTCPConnection -State Listen -OwningProcess $app.Id -ErrorAction SilentlyContinue | Select-Object -First 1).LocalPort
  }
  if ($app.HasExited) { $failures += "own console: alder exited with code $($app.ExitCode) instead of serving the app" }
  elseif (-not $port) { $failures += 'own console: alder is not listening after 30 s' }
  else {
    $page = Invoke-WebRequest "http://127.0.0.1:$port/" -TimeoutSec 20
    if ($page.StatusCode -ne 200 -or $page.Content -notmatch '<title>ALDER</title>') {
      $failures += "own console: port $port did not serve the ALDER page (status $($page.StatusCode))"
    } else { Write-Host "own console: serving the page on port $port" }
  }
} catch { $failures += "own console: $_" }
finally { if (-not $app.HasExited) { $app.Kill() } }

# 2. A second PowerShell in a console of its own is the shell; it runs alder there and reads the screen.
$file = Join-Path $dir 'result.json'
$shell = Start-Process -FilePath (Get-Process -Id $PID).Path -PassThru -ArgumentList `
  '-NoProfile', '-File', "`"$PSCommandPath`"", '-Exe', "`"$Exe`"", '-Result', "`"$file`""
if (-not $shell.WaitForExit(120000)) { $shell.Kill($true) } # the shell and the alder it started
if (-not (Test-Path -LiteralPath $file)) { $failures += 'shared console: the check did not finish' }
else {
  $r = Get-Content -LiteralPath $file -Raw | ConvertFrom-Json
  if ($r.error) { $failures += "shared console: $($r.error)" }
  if ($r.redirected) { $failures += 'shared console: the streams are redirected, so this checks nothing' }
  if ($r.exit -ne 0) { $failures += "shared console: exit code '$($r.exit)', not 0" }
  if ($r.screen -notmatch 'alder v\d' -or $r.screen -notmatch 'Usage:') {
    $failures += "shared console: no usage on the screen: $($r.screen)"
  } else { Write-Host 'shared console: printed the usage' }
}

$failures | ForEach-Object { Write-Host "FAIL: $_" }
if ($failures) { exit 1 }
Write-Host 'all checks passed'
