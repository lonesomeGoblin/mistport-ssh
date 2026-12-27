# Checks shared by the packaging and installed-client steps.
function Get-MistportUpgradeVersion([string]$Version) {
  if ($Version -cnotmatch '^([0-9]+)\.([0-9]+)\.([0-9]+)(?:-(?:dev|alpha|beta|rc)\.[0-9]+)?$') {
    throw 'Unexpected baseline version'
  }
  # Change a numeric component so NSIS also sees an upgrade of a stable build.
  $patch = [int]$Matches[3] + 1
  if ($patch -gt 65535) { throw 'No room for a test patch version' }
  return "$($Matches[1]).$($Matches[2]).$patch-dev.0"
}

function Get-MistportFileHash([string]$Path) {
  $file = Get-Item -LiteralPath $Path -Force -ErrorAction Stop
  if ($file.PSIsContainer -or $file.Length -le 0 -or
      $file.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) {
    throw 'Expected a regular nonempty file'
  }
  return (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256 -ErrorAction Stop).Hash
}

function Get-MistportPackage($Folder, $Product, $Binary, $Version) {
  $setup = Join-Path $Folder "${Product}_${Version}_x64-setup.exe"
  $source = Join-Path $Folder $Binary
  $setupHash = Get-MistportFileHash $setup
  $sourceHash = Get-MistportFileHash $source
  foreach ($path in $setup, $source) {
    $info = (Get-Item -LiteralPath $path).VersionInfo
    if ($info.ProductName -cne $Product -or $info.ProductVersion -cne $Version -or
        $info.FileVersion -cne $Version) {
      throw 'Unexpected setup or executable metadata'
    }
  }
  return [pscustomobject]@{
    Setup = $setup
    Source = $source
    Product = $Product
    Version = $Version
    SetupHash = $setupHash
    SourceHash = $sourceHash
  }
}

function Confirm-MistportPackage($Package, $Destination, $RegistryKey, [switch]$RecordUninstaller) {
  $entry = Get-ItemProperty -LiteralPath $RegistryKey -ErrorAction Stop
  $remove = Join-Path $Destination 'uninstall.exe'
  if ($entry.DisplayName -cne $Package.Product -or $entry.DisplayVersion -cne $Package.Version -or
      $entry.UninstallString.Trim('"') -ne $remove) {
    throw 'Unexpected NSIS registration'
  }
  $installed = Join-Path $Destination (Split-Path -Leaf $Package.Source)
  $mode = if ($RecordUninstaller) { '--record-uninstaller' } else { '--verify-uninstaller' }
  node "$PSScriptRoot/installed-bundle.mjs" $Package.Source $installed $mode
  if ($LASTEXITCODE) { throw 'Installed bundle mismatch' }
}
