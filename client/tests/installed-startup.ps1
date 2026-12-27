# No global keystrokes. Only the hosted runner may attempt a saved login.
param(
  [ValidateSet('Offline', 'Trust', 'Login', 'Rejected', 'TimedOut', 'Changed', 'Agent')][string]$Stage = 'Offline',
  [int]$Port,
  [string]$Fingerprint,
  [string]$Previous,
  [long]$After = 0
)

$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/installed-runner.ps1"
. "$PSScriptRoot/desktop-window.ps1"

function Confirm-OfflineProfile($Window) {
  foreach ($label in 'Mistport restart fixture@restart.example.invalid:22', '从未连接') {
    $null = Wait-MistportControl $Window $label
  }
}

function Confirm-MistportInventory([string]$Database) {
  $file = Get-Item -LiteralPath $Database -Force
  if ($file.PSIsContainer -or $file.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
    throw 'Expected a regular inventory file'
  }
  # The application must have released its handle before inspection.
  [IO.File]::Open($Database, 'Open', 'Read', 'None').Dispose()
  @'
from contextlib import closing
from pathlib import Path
import sqlite3
import sys

uri = Path(sys.argv[1]).as_uri() + "?mode=ro"
with closing(sqlite3.connect(uri, uri=True)) as db:
    db.execute("PRAGMA trusted_schema=OFF")
    if (db.execute("PRAGMA application_id").fetchone() != (0x4D505353,)
        or db.execute("PRAGMA user_version").fetchone() != (4,)
        or db.execute("PRAGMA integrity_check").fetchall() != [("ok",)]
        or db.execute("PRAGMA foreign_key_check").fetchall()):
        raise SystemExit("Unexpected inventory format or integrity error")
    rows = db.execute("SELECT name, host, port, username, auth, jump_id FROM profiles").fetchall()
    if (rows != [("Mistport restart", "restart.example.invalid", 22, "fixture", "password", None)]
        or db.execute("SELECT 1 FROM host_keys LIMIT 1").fetchone()
        or db.execute("SELECT 1 FROM profile_logins LIMIT 1").fetchone()):
        raise SystemExit("Unexpected profile, trust record or login history")
'@ | python -I -B - $Database
  if ($LASTEXITCODE) { throw 'Inventory check failed' }
  return (Get-FileHash -LiteralPath $Database -Algorithm SHA256).Hash
}

# The terminal can render before pty_stream commits the successful login.
function Wait-MistportHistory([string]$Database, [int]$Port, [long]$After) {
  @'
from contextlib import closing
from pathlib import Path
import sqlite3
import sys
import time

query = """SELECT 1 FROM profiles p JOIN profile_logins l ON l.profile_id = p.id
           WHERE p.host = '127.0.0.1' AND p.port = ? AND p.username = 'tester' AND l.login_ms > ?"""
uri = Path(sys.argv[1]).as_uri() + "?mode=ro"
with closing(sqlite3.connect(uri, uri=True, timeout=2)) as db:
    db.execute("PRAGMA trusted_schema=OFF")
    deadline = time.monotonic() + 10
    while not db.execute(query, (int(sys.argv[2]), int(sys.argv[3]))).fetchone():
        if time.monotonic() >= deadline:
            raise SystemExit("Missing committed terminal login")
        time.sleep(0.1)
'@ | python -I -B - $Database $Port $After
  if ($LASTEXITCODE) { throw 'Login history check failed' }
}

function Test-MistportRestart([string]$Executable, [string]$DataRoot) {
  if (Test-Path -LiteralPath $DataRoot) { throw 'Expected a clean application profile' }
  $database = Join-Path $DataRoot 'profiles.sqlite3'
  Start-MistportDesktop $Executable {
    param($Window)
    $null = Wait-MistportControl $Window '没有匹配的主机'
    Set-MistportConnection $Window 'Mistport restart' 'restart.example.invalid' 'fixture'
    Invoke-MistportButton $Window '保存' 'saveConnection'
    Confirm-OfflineProfile $Window
  }
  $hash = Confirm-MistportInventory $database
  Write-Host 'Installed WebView2: clean launch, offline profile save and normal exit passed'
  Start-MistportDesktop $Executable { param($Window) Confirm-OfflineProfile $Window }
  if ((Confirm-MistportInventory $database) -cne $hash) { throw 'Restart changed inventory' }
  Write-Host 'Installed WebView2: profile visible after restart, zero logins, unchanged inventory and normal exit passed'
  return $hash
}

$installed = Join-Path $env:RUNNER_TEMP 'mistport-installed/mistport-ssh.exe'
$profileRoot = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'io.github.lonesomegoblin.mistport-ssh'
if ($Stage -eq 'Offline') {
  $hash = Test-MistportRestart $installed $profileRoot
  return [pscustomobject]@{ Database = Join-Path $profileRoot 'profiles.sqlite3'; Hash = $hash }
}
if ($After -lt 0 -or $Port -lt 1 -or $Port -gt 65535 -or
    $Fingerprint -cnotmatch '^SHA256:[A-Za-z0-9+/]{43}$') {
  throw 'Invalid loopback fixture'
}
# Only the first pinned login receives the fixed clipboard dialogue.
$clipboard = $Stage -eq 'Login' -and $After -eq 0
Start-MistportDesktop $installed {
  param($Window, [int]$debugPort)
  Confirm-OfflineProfile $Window
  if ($Stage -eq 'Trust') {
    Add-MistportLoopback $Window $Port $Fingerprint
    return
  }
  if ($Stage -eq 'Agent') {
    if ($env:MISTPORT_AGENT_RUNNER -cne 'github-hosted') { throw 'Expected a disposable Agent' }
    Confirm-MistportAgentTarget $Window $Port $Fingerprint
  } else {
    Open-MistportLoopback $Window $Port
    if ($Stage -eq 'Changed') {
      Confirm-MistportRotation $Window $Port $Previous $Fingerprint
      return
    }
    Confirm-MistportLoginTarget $Window $Port
  }
  $loginClock = [Diagnostics.Stopwatch]::StartNew()
  Invoke-MistportButton $Window '登录并打开终端'
  if ($Stage -in 'Rejected', 'TimedOut') {
    if ($Stage -eq 'TimedOut') {
      # Allow time for the full 20-second application deadline plus UI dispatch.
      $null = Wait-MistportControl $Window '登录未完成' 'login-title' -TimeoutSeconds 35
      if ($loginClock.Elapsed.TotalSeconds -lt 20) { throw 'Login timed out prematurely' }
      $null = Wait-MistportControl $Window '登录超时，未建立会话'
    } else {
      $null = Wait-MistportControl $Window '登录未完成' 'login-title'
      $null = Wait-MistportControl $Window '认证未通过。请核对用户名、登录方式和服务器授权。'
    }
    Invoke-MistportButton $Window '返回连接中心'
    foreach ($label in "Mistport loopback tester@127.0.0.1:$Port", '未连接', '0 个终端') {
      $null = Wait-MistportControl $Window $label
    }
    Write-Host "Installed WebView2: $Stage returned to the directory with no terminal"
    return
  }
  foreach ($label in '已连接', '1 个终端', '开发版 · SSH 直连') {
    $null = Wait-MistportControl $Window $label
  }
  Wait-MistportHistory (Join-Path $profileRoot 'profiles.sqlite3') $Port $After
  if ($clipboard) {
    Confirm-MistportWebView $Window $debugPort
    # No clipboard readback or global keystrokes. A fixed peer checks the received bytes.
    try {
      Set-Clipboard -Value '雾港'
      node "$PSScriptRoot/installed-clipboard.mjs" $debugPort
      if ($LASTEXITCODE) { throw 'Installed terminal clipboard check failed' }
    } finally {
      Set-Clipboard -Value ''
    }
  }
} -InspectTerminal:$clipboard
