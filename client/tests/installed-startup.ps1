# Exercise only the WebView owned by this process. Never send global keystrokes
# or open a credential prompt. The caller verifies the unsigned installation.
using namespace System.Windows.Automation

$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -cne 'true' -or $env:MISTPORT_PACKAGE_RUNNER -cne 'github-hosted' -or
    $env:GITHUB_REPOSITORY -cne 'lonesomeGoblin/mistport-ssh' -or $env:GITHUB_EVENT_NAME -cne 'push' -or
    $env:GITHUB_REF -cne 'refs/heads/develop') {
  throw 'Installed startup is restricted to disposable develop runners'
}
if ($env:WEBVIEW2_USER_DATA_FOLDER -or $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS -or
    (Get-Process -Name mistport-ssh -ErrorAction SilentlyContinue)) {
  throw 'Expected an isolated WebView2 environment'
}
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes

function Wait-MistportControl($Window, [string]$Name, [string]$Id) {
  $condition = [PropertyCondition]::new([AutomationElement]::NameProperty, $Name)
  if ($Id) {
    $byId = [PropertyCondition]::new([AutomationElement]::AutomationIdProperty, $Id)
    $condition = [AndCondition]::new($condition, $byId)
  }
  $clock = [Diagnostics.Stopwatch]::StartNew()
  do {
    $control = $Window.FindFirst([TreeScope]::Descendants, $condition)
    if ($control -and $control.Current.IsEnabled) { return $control }
    Start-Sleep -Milliseconds 150
  } while ($clock.Elapsed.TotalSeconds -lt 20)
  throw "Missing enabled control: $Name"
}

function Start-MistportDesktop([string]$Executable, [bool]$First) {
  $environment = @{ WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--force-renderer-accessibility' }
  $app = Start-Process -FilePath $Executable -WorkingDirectory (Split-Path -Parent $Executable) `
    -WindowStyle Hidden -Environment $environment -PassThru
  try {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    do {
      if ($app.HasExited) { throw 'Desktop exited before loading' }
      $app.Refresh()
      $handle = $app.MainWindowHandle
      if ($handle -ne [IntPtr]::Zero) { break }
      Start-Sleep -Milliseconds 150
    } while ($clock.Elapsed.TotalSeconds -lt 30)
    if ($handle -eq [IntPtr]::Zero) { throw 'Missing desktop window' }
    $window = [AutomationElement]::FromHandle($handle)
    if ($window.Current.ProcessId -ne $app.Id) { throw 'Unexpected desktop process' }
    foreach ($label in '未连接', '0 个终端', '开发版 · SSH') {
      $null = Wait-MistportControl $window $label
    }
    if ($First) {
      $null = Wait-MistportControl $window '没有匹配的主机'
      $create = Wait-MistportControl $window '＋ 新建连接' 'createHost'
      $create.GetCurrentPattern([InvokePattern]::Pattern).Invoke()
      foreach ($field in @(
        @('连接名称', 'connName', 'Mistport restart'),
        @('主机地址', 'connHost', 'restart.example.invalid'),
        @('用户名', 'connUser', 'fixture')
      )) {
        $inputControl = Wait-MistportControl $window $field[0] $field[1]
        if ($inputControl.Current.IsPassword -or $inputControl.Current.ControlType -ne [ControlType]::Edit) {
          throw 'Expected an ordinary text field'
        }
        $inputControl.GetCurrentPattern([ValuePattern]::Pattern).SetValue($field[2])
      }
      $save = Wait-MistportControl $window '保存' 'saveConnection'
      $save.GetCurrentPattern([InvokePattern]::Pattern).Invoke()
    }
    foreach ($label in 'Mistport restart fixture@restart.example.invalid:22', '从未连接') {
      $null = Wait-MistportControl $window $label
    }
    if (!$app.CloseMainWindow() -or !$app.WaitForExit(15000) -or $app.ExitCode -ne 0) {
      throw 'Desktop did not exit cleanly'
    }
  } finally {
    try {
      if (!$app.HasExited) {
        $app.Kill()
        if (!$app.WaitForExit(5000)) { throw 'Desktop cleanup timed out' }
      }
    } finally {
      $app.Dispose()
    }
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

function Test-MistportRestart([string]$Executable, [string]$DataRoot) {
  if (Test-Path -LiteralPath $DataRoot) { throw 'Expected a clean application profile' }
  $database = Join-Path $DataRoot 'profiles.sqlite3'
  Start-MistportDesktop $Executable $true
  $hash = Confirm-MistportInventory $database
  Write-Host 'Installed WebView2: clean launch, offline profile save and normal exit passed'
  Start-MistportDesktop $Executable $false
  if ((Confirm-MistportInventory $database) -cne $hash) { throw 'Restart changed inventory' }
  Write-Host 'Installed WebView2: profile visible after restart, zero logins, unchanged inventory and normal exit passed'
  return $hash
}

$installed = Join-Path $env:RUNNER_TEMP 'mistport-installed/mistport-ssh.exe'
$profileRoot = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'io.github.lonesomegoblin.mistport-ssh'
$hash = Test-MistportRestart $installed $profileRoot
[pscustomobject]@{ Database = Join-Path $profileRoot 'profiles.sqlite3'; Hash = $hash }
