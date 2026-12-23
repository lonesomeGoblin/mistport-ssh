# Development

Use Node.js 24, pnpm 12.28.0 and Microsoft Edge. The client and website have separate lockfiles. Run commands from the project root. No host credentials are required.

## Client

Client source is pending publication. These commands require a development tree containing `client/`. To build the documentation alone, go to the next section.

```powershell
pnpm --dir client install --frozen-lockfile --ignore-scripts
pnpm --dir client check
pnpm --dir client test
pnpm --dir client build:fixture
pnpm --dir client build
```

`build:fixture` builds an offline web sample. The regular `build` produces web assets without a Windows installer. Browser automation requires Edge. For UI changes, check keyboard behavior, focus, responsive breakpoints and isolation between the two builds.

## Documentation site

```powershell
pnpm --dir website install --frozen-lockfile --ignore-scripts
pnpm --dir website check
pnpm --dir website build
pnpm --dir website test
pnpm --dir website test:browser
```

Run `pnpm --dir website preview` to inspect the static output. Open `/mistport-ssh/` at the local address shown. Chinese is at the root. English pages under `en/` use the same filenames. Check locale switching, search results, anchors, phone widths and both themes.

## Contributions

Keep changes independent. Record the environment, reproduction steps and test results. Exclude private settings, credentials, internal hosts and screenshots containing real data. Dependencies, scripts and release changes need dedicated review.
