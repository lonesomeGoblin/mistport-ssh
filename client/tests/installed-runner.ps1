if ($env:GITHUB_ACTIONS -cne 'true' -or $env:MISTPORT_PACKAGE_RUNNER -cne 'github-hosted' -or
    $env:MISTPORT_VAULT_RUNNER -cne 'github-hosted' -or $env:GITHUB_REPOSITORY -cne 'lonesomeGoblin/mistport-ssh' -or
    $env:GITHUB_EVENT_NAME -cne 'push' -or $env:GITHUB_REF -cne 'refs/heads/develop') {
  throw 'Installed acceptance is restricted to disposable develop runners'
}
if ($env:WEBVIEW2_USER_DATA_FOLDER -or $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS -or
    (Get-Process -Name mistport-ssh -ErrorAction SilentlyContinue)) {
  throw 'Expected an isolated WebView2 environment'
}
