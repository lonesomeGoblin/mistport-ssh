$ErrorActionPreference = 'Stop'

function Confirm-RustSecReport([string]$json, [int]$packages) {
  try {
    $report = ConvertFrom-Json -AsHashtable -InputObject $json
  } catch {
    throw 'Invalid RustSec report'
  }
  if ($packages -lt 1 -or $report.lockfile.'dependency-count' -isnot [long] -or
      $report.lockfile.'dependency-count' -ne $packages -or
      $report.database.'advisory-count' -isnot [long] -or $report.database.'advisory-count' -lt 1 -or
      $report.database.'last-commit' -isnot [string] -or $report.database.'last-commit' -cnotmatch '^[a-f0-9]{40}$') {
    throw 'Incomplete RustSec coverage'
  }
  if ($report.vulnerabilities.found -isnot [bool] -or $report.vulnerabilities.found -or
      $report.vulnerabilities['count'] -isnot [long] -or $report.vulnerabilities['count'] -ne 0 -or
      $report.vulnerabilities.list -isnot [array] -or $report.vulnerabilities.list.Length -ne 0 -or
      $report.warnings -isnot [System.Collections.IDictionary] -or $report.warnings.psbase.Count -ne 0) {
    throw 'Unexpected RustSec findings. Review privately.'
  }
  Write-Output "Checked $packages packages using RustSec $($report.database.'last-commit')"
}

$lock = Join-Path $PSScriptRoot '../../client/src-tauri/Cargo.lock'
$packages = @(Select-String -LiteralPath $lock -Pattern '^\[\[package\]\]$').Count
$root = New-Item -ItemType Directory -Path (Join-Path $env:RUNNER_TEMP 'mistport-rustsec')
$archive = Join-Path $root.FullName 'audit.zip'
$tool = Join-Path $root.FullName 'cargo-audit.exe'
$uri = 'https://github.com/rustsec/rustsec/releases/download/cargo-audit/v0.23.0/cargo-audit-x86_64-pc-windows-msvc-v0.23.0.zip'
curl.exe --disable --fail --silent --show-error --location --proto '=https' --proto-redir '=https' --max-redirs 4 --max-filesize 8388608 --connect-timeout 10 --max-time 90 --retry 1 --output $archive $uri
if ($LASTEXITCODE -or (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash -ne
    'aafeb61206730029601a72e669a12231f8674427e6248d02f6cb382cb36d56b4') {
  throw 'RustSec archive download or digest check failed'
}
$zip = [IO.Compression.ZipFile]::OpenRead($archive)
try {
  $entry = $zip.GetEntry('cargo-audit-x86_64-pc-windows-msvc-v0.23.0/cargo-audit.exe')
  if (!$entry -or $entry.Length -ne 15371776) { throw 'Unexpected RustSec binary' }
  [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $tool, $false)
} finally {
  $zip.Dispose()
}
if ((Get-FileHash -LiteralPath $tool -Algorithm SHA256).Hash -ne
    'da6176c4ff085a66c3c56053d373b9599f72dabad90fc8e318f0f054929cbb5a') {
  throw 'RustSec binary digest mismatch'
}

$env:CARGO_HOME = Join-Path $root.FullName 'cargo'
$db = Join-Path $root.FullName 'db'
# A registry lookup timeout can produce a successful exit and partial results.
# Retry only a zero-exit run with diagnostics. Never print raw reports to CI.
foreach ($attempt in 1, 2) {
  $diagnostics = Join-Path $root.FullName "stderr-$attempt.txt"
  $result = & $tool audit --db $db --url 'https://github.com/RustSec/advisory-db.git' --file $lock --deny warnings --json 2> $diagnostics
  if ($LASTEXITCODE) { throw 'RustSec check failed. Review privately.' }
  $summary = Confirm-RustSecReport ($result -join "`n") $packages
  if ((Get-Item -LiteralPath $diagnostics).Length -eq 0) {
    Write-Output $summary
    return
  }
}
throw 'RustSec returned diagnostic output. Coverage could not be confirmed.'
