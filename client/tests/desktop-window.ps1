# Scope every lookup to the WebView of the process started by this test.
using namespace System.Windows.Automation

Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes

function Wait-MistportControl($Window, [string]$Name, [string]$Id, [int]$TimeoutSeconds = 20) {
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
  } while ($clock.Elapsed.TotalSeconds -lt $TimeoutSeconds)
  throw "Missing enabled control: $Name"
}

function Confirm-MistportWebView($Window, [int]$Port) {
  if ($Port -lt 1 -or $Port -gt 65535) { throw 'Invalid WebView port' }
  $listeners = @(Get-NetTCPConnection -LocalPort $Port -State Listen -ErrorAction SilentlyContinue)
  if (!$listeners.Count) {
    # Report only presence flags, never the process arguments or profile path.
    $filter = "Name='msedgewebview2.exe' AND ParentProcessId=$($Window.Current.ProcessId)"
    $children = @(Get-CimInstance Win32_Process -Filter $filter)
    $requested = @($children | Where-Object { $_.CommandLine -match "--remote-debugging-port=$Port(\s|$)" })
    throw "No WebView listener. Direct WebViews: $($children.Count). With requested port: $($requested.Count)."
  }
  if ($listeners.Count -ne 1 -or $listeners[0].LocalAddress -ne '127.0.0.1') {
    throw 'Expected a loopback-only WebView'
  }
  $owner = Get-CimInstance Win32_Process -Filter "ProcessId=$($listeners[0].OwningProcess)"
  if ($owner.Name -ne 'msedgewebview2.exe' -or $owner.ParentProcessId -ne $Window.Current.ProcessId) {
    throw 'Unexpected WebView owner'
  }
}

# Only the executable-specific value is ours. Preserve existing settings,
# including wildcard policy, and fail closed on concurrent changes.
function Use-MistportWebViewSetting($Key, [string]$Value, [scriptblock]$Action) {
  $binary = 'mistport-ssh.exe'
  try {
    if ($Key.GetValueNames() -contains $binary -or $Key.GetValueNames() -contains '*') {
      throw 'Expected a clean WebView2 test setting'
    }
    $Key.SetValue($binary, $Value, [Microsoft.Win32.RegistryValueKind]::String)
    try {
      & $Action
    } finally {
      if ($Key.GetValue($binary) -cne $Value) { throw 'WebView2 test setting changed' }
      $Key.DeleteValue($binary)
      if ($Key.GetValueNames() -contains $binary) { throw 'WebView2 test setting remained' }
    }
  } finally {
    $Key.Dispose()
  }
}

function Wait-MistportWindow($app) {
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
  return $window
}

function Start-MistportDesktop([string]$Executable, [scriptblock]$Exercise, [switch]$InspectTerminal) {
  $start = [Diagnostics.ProcessStartInfo]::new($Executable)
  $start.WorkingDirectory = Split-Path -Parent $Executable
  $start.UseShellExecute = $false
  $start.WindowStyle = 'Hidden'
  $start.Environment['WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS'] = '--force-renderer-accessibility'
  $debugPort = 0
  if ($InspectTerminal) {
    . "$PSScriptRoot/installed-runner.ps1"
    if ($env:RUNNER_OS -cne 'Windows' -or $env:GITHUB_ACTOR -cne 'lonesomeGoblin' -or
        $env:GITHUB_TRIGGERING_ACTOR -cne 'lonesomeGoblin') {
      throw 'Terminal inspection requires a disposable owner push'
    }
    $expected = Join-Path $env:RUNNER_TEMP 'mistport-installed/mistport-ssh.exe'
    if ($Executable -cne $expected -or (Get-Item -LiteralPath $expected).Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
      throw 'Expected the installed test executable'
    }
    $probe = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, 0)
    try {
      $probe.Start()
      $debugPort = $probe.LocalEndpoint.Port
    } finally {
      $probe.Stop()
    }
    # A prior launch may still own the default browser process. Isolate only
    # this WebView. The app inventory and credential binding stay unchanged.
    $folder = Join-Path $env:RUNNER_TEMP ("mistport-webview-" + [guid]::NewGuid().ToString('N'))
    $profilePath = (New-Item -ItemType Directory -Path $folder).FullName
    $flags = "--force-renderer-accessibility --remote-debugging-port=$debugPort --remote-debugging-address=127.0.0.1"
  }
  $app = [Diagnostics.Process]::new()
  $app.StartInfo = $start
  $started = [ref]::new($false)
  $launch = {
    $started.Value = $app.Start()
    if (!$started.Value) { throw 'Desktop did not start' }
    Wait-MistportWindow $app
  }
  try {
    if ($InspectTerminal) {
      # Elevated GitHub Windows runners ignore WEBVIEW2_* environment overrides.
      # Scope both options to the installed test binary, only until WebView startup.
      $root = 'Software\Policies\Microsoft\Edge\WebView2'
      $machine = [Microsoft.Win32.Registry]::LocalMachine
      $window = Use-MistportWebViewSetting ($machine.CreateSubKey("$root\UserDataFolder")) $profilePath {
        Use-MistportWebViewSetting ($machine.CreateSubKey("$root\AdditionalBrowserArguments")) $flags {
          $view = & $launch
          Confirm-MistportWebView $view $debugPort
          return $view
        }
      }
    } else {
      $window = & $launch
    }
    & $Exercise $window $debugPort
    if (!$app.CloseMainWindow() -or !$app.WaitForExit(15000) -or $app.ExitCode -ne 0) {
      throw 'Desktop did not exit cleanly'
    }
  } finally {
    try {
      if ($started.Value -and !$app.HasExited) {
        $app.Kill()
        if (!$app.WaitForExit(5000)) { throw 'Desktop cleanup timed out' }
      }
    } finally {
      $app.Dispose()
    }
  }
}

function Invoke-MistportButton($Window, [string]$Name, [string]$Id) {
  $button = Wait-MistportControl $Window $Name $Id
  $button.GetCurrentPattern([InvokePattern]::Pattern).Invoke()
}

function Set-MistportConnection($Window, $Title, $Address, $User, [int]$Port = 22) {
  Invoke-MistportButton $Window '＋ 新建连接' 'createHost'
  foreach ($field in @(
    @('连接名称', 'connName', $Title),
    @('主机地址', 'connHost', $Address),
    @('端口', 'connPort', [string]$Port),
    @('用户名', 'connUser', $User)
  )) {
    $inputControl = Wait-MistportControl $Window $field[0] $field[1]
    if ($inputControl.Current.IsPassword -or $inputControl.Current.ControlType -ne [ControlType]::Edit) {
      throw 'Expected an ordinary text field'
    }
    $inputControl.GetCurrentPattern([ValuePattern]::Pattern).SetValue($field[2])
  }
}

function Confirm-MistportLoginTarget($Window, [int]$Port) {
  $null = Wait-MistportControl $Window '主机指纹已核验' 'login-title'
  $null = Wait-MistportControl $Window "tester@127.0.0.1:$Port"
}

function Add-MistportLoopback($Window, [int]$Port, [string]$Fingerprint) {
  Set-MistportConnection $Window 'Mistport loopback' '127.0.0.1' 'tester' $Port
  Confirm-MistportTrust $Window $Port $Fingerprint
  Invoke-MistportButton $Window '返回连接中心'
  $null = Wait-MistportControl $Window "Mistport loopback tester@127.0.0.1:$Port"
  $null = Wait-MistportControl $Window '0 个终端'
}

function Confirm-MistportTrust($Window, [int]$Port, [string]$Fingerprint) {
  Invoke-MistportButton $Window '保存并核验指纹' 'saveAndConnect'
  $null = Wait-MistportControl $Window '核对目标主机指纹' 'trust-title'
  foreach ($label in "127.0.0.1:$Port", 'ssh-ed25519', $Fingerprint) {
    $null = Wait-MistportControl $Window $label
  }
  $check = Wait-MistportControl $Window '我已通过可信渠道核对完整指纹'
  $toggle = $check.GetCurrentPattern([TogglePattern]::Pattern)
  if ($toggle.Current.ToggleState -ne [ToggleState]::Off) { throw 'Trust must be opt-in' }
  $toggle.Toggle()
  Invoke-MistportButton $Window '信任并继续'
  Confirm-MistportLoginTarget $Window $Port
}

function Confirm-MistportAgentTarget($Window, [int]$Port, [string]$Fingerprint) {
  Set-MistportConnection $Window 'Mistport Agent' '127.0.0.1' 'tester' $Port
  $tab = Wait-MistportControl $Window 'SSH Agent'
  $tab.GetCurrentPattern([SelectionItemPattern]::Pattern).Select()
  Confirm-MistportTrust $Window $Port $Fingerprint
  $null = Wait-MistportControl $Window '使用系统 SSH Agent 中唯一的 Ed25519 身份登录。不会转发 Agent。'
}

function Open-MistportLoopback($Window, [int]$Port) {
  $hostRow = Wait-MistportControl $Window "Mistport loopback tester@127.0.0.1:$Port"
  $details = $hostRow.GetCurrentPattern([ExpandCollapsePattern]::Pattern)
  if ($details.Current.ExpandCollapseState -ne [ExpandCollapseState]::Collapsed) {
    throw 'Expected collapsed host details'
  }
  $details.Expand()
  Invoke-MistportButton $Window '核对主机指纹' 'dirStart'
}

function Confirm-MistportRotation($Window, [int]$Port, [string]$Previous, [string]$Fingerprint) {
  if (!$Previous -or $Previous -ceq $Fingerprint) { throw 'Expected a changed fingerprint' }
  $null = Wait-MistportControl $Window '目标主机指纹已变更，连接已阻止' 'trust-title'
  foreach ($label in "127.0.0.1:$Port", 'ssh-ed25519', $Previous, $Fingerprint) {
    $null = Wait-MistportControl $Window $label
  }
  Invoke-MistportButton $Window '返回连接中心'
  $null = Wait-MistportControl $Window "Mistport loopback tester@127.0.0.1:$Port"
  $null = Wait-MistportControl $Window '0 个终端'
}
