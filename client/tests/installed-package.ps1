# Only the installed-client workflow may change this disposable installation.
param([Parameter(Mandatory)][ValidateSet('Install', 'Upgrade', 'Rollback', 'Remove')][string]$Action)

$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/installed-runner.ps1"
. "$PSScriptRoot/nsis-package.ps1"

$target = Join-Path $env:RUNNER_TEMP 'mistport-package'
$destination = Join-Path $env:RUNNER_TEMP 'mistport-installed'
$binary = 'mistport-ssh.exe'
$product = 'Mistport SSH'
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Mistport SSH'
$remove = Join-Path $destination 'uninstall.exe'
$version = (Get-Content -LiteralPath "$PSScriptRoot/../package.json" -Raw | ConvertFrom-Json).version
$baseline = Get-MistportPackage (Join-Path $target 'baseline') $product $binary $version
$upgrade = Get-MistportPackage (Join-Path $target 'upgrade') $product $binary (Get-MistportUpgradeVersion $version)
if ($baseline.SetupHash -cne $env:MISTPORT_BASE_SETUP -or $baseline.SourceHash -cne $env:MISTPORT_BASE_SOURCE -or
    $upgrade.SetupHash -cne $env:MISTPORT_NEXT_SETUP -or $upgrade.SourceHash -cne $env:MISTPORT_NEXT_SOURCE) {
  throw 'Package changed after build'
}

function Install-MistportPackage($Package, [switch]$RecordUninstaller) {
  $process = Start-Process -FilePath $Package.Setup -ArgumentList "/S /D=$destination" -WindowStyle Hidden -PassThru -Wait
  if ($process.ExitCode -ne 0) { throw 'NSIS installation failed' }
  Confirm-MistportPackage $Package $destination $key -RecordUninstaller:$RecordUninstaller
}

function Uninstall-MistportPackage {
  $null = Get-MistportFileHash $remove
  $process = Start-Process -FilePath $remove -ArgumentList "/S _?=$destination" -WindowStyle Hidden -PassThru -Wait
  if ($process.ExitCode -ne 0 -or (Test-Path -LiteralPath $key) -or
      (Test-Path -LiteralPath (Join-Path $destination $binary)) -or
      (Get-ChildItem -LiteralPath $destination -Force | Where-Object Name -ne 'uninstall.exe')) {
    throw 'NSIS uninstallation failed'
  }
}

if ($Action -eq 'Install') {
  if ((Test-Path -LiteralPath $key) -or (Test-Path -LiteralPath $destination)) {
    throw 'Expected a clean runner'
  }
  Install-MistportPackage $baseline -RecordUninstaller
  return
}

$database = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'io.github.lonesomegoblin.mistport-ssh/profiles.sqlite3'
$hash = if ($Action -ne 'Remove' -or (Test-Path -LiteralPath $database)) { Get-MistportFileHash $database }
function Confirm-MistportData {
  if ($hash -and (Get-MistportFileHash $database) -cne $hash) { throw 'Package transition changed the inventory' }
}

switch ($Action) {
  'Upgrade' {
    Confirm-MistportPackage $baseline $destination $key
    Install-MistportPackage $upgrade -RecordUninstaller
    Confirm-MistportData
    $before = Get-MistportFileHash $remove
    $blocked = Start-Process -FilePath $baseline.Setup -ArgumentList "/S /D=$destination" -WindowStyle Hidden -PassThru -Wait
    if ($blocked.ExitCode -ne 2 -or (Get-MistportFileHash $remove) -cne $before) {
      throw 'Expected an unchanged installation after blocked downgrade'
    }
    Confirm-MistportPackage $upgrade $destination $key
  }
  'Rollback' {
    Confirm-MistportPackage $upgrade $destination $key
    Uninstall-MistportPackage
    Confirm-MistportData
    Install-MistportPackage $baseline
  }
  'Remove' {
    $current = (Get-ItemProperty -LiteralPath $key).DisplayVersion
    if ($current -ceq $upgrade.Version) {
      Confirm-MistportPackage $upgrade $destination $key
    } else {
      Confirm-MistportPackage $baseline $destination $key
    }
    Uninstall-MistportPackage
  }
}
Confirm-MistportData
