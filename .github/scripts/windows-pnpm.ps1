$ErrorActionPreference = 'Stop'
$package = Get-Content -LiteralPath package.json -Raw | ConvertFrom-Json
if ($package.packageManager -ne 'pnpm@12.28.0') { throw 'Unexpected pnpm version' }
if ((node --version) -ne 'v24.22.3') { throw 'Unexpected Node.js version' }

# SHA-512 of @pnpm/exe.win32-x64 in the reviewed client and website lockfiles.
$expected = 'JT4sRqf2wGGDoV7Fsnl3a7Oj4h76GIYTKFaRr0x/seikXAkc8S+wUI1OoXQLs+pps0kGiaU9/FUMRO3QrWFP3w=='
$tools = New-Item -ItemType Directory -Path (Join-Path $env:RUNNER_TEMP 'mistport-pnpm')
$archive = Join-Path $tools.FullName 'pnpm.tgz'
$uri = 'https://registry.npmjs.org/@pnpm/exe.win32-x64/-/exe.win32-x64-12.28.0.tgz'
Invoke-WebRequest -Uri $uri -OutFile $archive -MaximumRedirection 0
$digest = (Get-FileHash -LiteralPath $archive -Algorithm SHA512).Hash
if ($digest -ne [Convert]::ToHexString([Convert]::FromBase64String($expected))) {
  throw 'pnpm archive integrity mismatch'
}
tar.exe -xzf $archive -C $tools.FullName package/pnpm.exe
if ($LASTEXITCODE -ne 0) { throw 'Cannot extract pnpm' }
$bin = Join-Path $tools.FullName 'package'
if ((& (Join-Path $bin 'pnpm.exe') --version) -ne '12.28.0') { throw 'Unexpected pnpm binary' }
Add-Content -LiteralPath $env:GITHUB_PATH -Value $bin -Encoding utf8
