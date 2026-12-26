# Never start an Agent outside the owner's disposable Windows job.
param([Parameter(Mandatory)][ValidateSet('Transport','Installed')][string]$Stage)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -cne 'true' -or $env:RUNNER_OS -cne 'Windows' -or
    $env:MISTPORT_AGENT_RUNNER -cne 'github-hosted' -or
    $env:GITHUB_REPOSITORY -cne 'lonesomeGoblin/mistport-ssh' -or
    $env:GITHUB_EVENT_NAME -cne 'push' -or $env:GITHUB_REF -cne 'refs/heads/develop' -or
    $env:GITHUB_ACTOR -cne 'lonesomeGoblin' -or $env:GITHUB_TRIGGERING_ACTOR -cne 'lonesomeGoblin') {
  throw 'Agent checks require an owner push to a disposable Windows runner'
}
$manifest = 'src-tauri/Cargo.toml'
$case = 'ssh::transport::agent_tests::hosted_agent_loopback'
if ($Stage -eq 'Installed') {
  . "$PSScriptRoot/installed-runner.ps1"
  $case = 'ssh::transport::agent_tests::installed::hosted_agent_desktop'
}

$service = Get-CimInstance Win32_Service -Filter "Name='ssh-agent'"
$binary = [Environment]::ExpandEnvironmentVariables($service.PathName.Trim('"'))
$allowed = @("$env:SystemRoot\System32\OpenSSH\ssh-agent.exe", "$env:ProgramFiles\OpenSSH\ssh-agent.exe")
if ($binary -notin $allowed -or $service.State -ne 'Stopped' -or $service.StartMode -notin 'Disabled', 'Manual') {
  throw 'Expected a stopped inbox OpenSSH Agent'
}
$signature = Get-AuthenticodeSignature -LiteralPath $binary
if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch 'O=Microsoft Corporation,') {
  throw 'Unexpected Agent signature'
}
(Get-Item -LiteralPath $binary).VersionInfo.FileVersion
try {
  if ($service.StartMode -eq 'Disabled') { Set-Service -Name ssh-agent -StartupType Manual }
  Start-Service -Name ssh-agent
  $result = cargo test --manifest-path $manifest --target-dir src-tauri/target --frozen --features hosted-agent-test $case -- --exact
  if ($LASTEXITCODE) {
    # Print only exact, static failure labels. Never dump captured test output.
    $labels = @(
      'refusing Agent access', 'expected a fresh Agent', 'Agent binding probe failed',
      'test identity was not confirmed', 'Agent cleanup failed',
      'Agent removal was not confirmed', 'bound Agent login failed',
      'agent login did not finish'
    )
    foreach ($label in $labels) {
      if ($result -ccontains $label) { throw $label }
    }
    throw 'Windows Agent test failed'
  }
  if ($result -cnotcontains "test $case ... ok") { throw 'Missing Agent test result' }
  $result | Where-Object { $_ -ceq "test $case ... ok" }
} finally {
  try {
    Stop-Service -Name ssh-agent -ErrorAction Stop
  } finally {
    if ($service.StartMode -eq 'Disabled') { Set-Service -Name ssh-agent -StartupType Disabled }
  }
}
