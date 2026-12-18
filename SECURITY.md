# Security

## Report a problem

Please report a security problem in private, not in a public issue. Use GitHub's
[private vulnerability reporting](https://github.com/hubertsangil/hushy/security/advisories/new)
for this repository: choose **Report a vulnerability** on the Security tab.

Say which version you use, what you did, and what happened. You can expect an answer within a week. Hushy is
made by one person in spare time, so a fix may take longer, but you will be told where it stands.

## Which versions get fixes

Only the newest release. Hushy is version 0.x, and there is no updater yet: to get a fix, install the newest release.

## What Hushy does and does not do

- It runs as your user. It needs no administrator rights while it runs. The Windows installer asks for them only
  to install VB-CABLE, and only if you agree.
- It makes no network connections of its own. It opens a web page in your browser only when you click a link in it.
- The page in its window runs with a strict content security policy: scripts from the app only, no remote content.
  Commands from the page to the app cannot make the app read or write a file the user did not pick in a file dialog.
- Presets you import are checked and kept inside the ranges the controls allow.

## Checking a download

Release files are listed in `SHA256SUMS.txt`, and builds by GitHub Actions carry a build attestation:
`gh attestation verify <file> --repo hubertsangil/hushy`. Releases are not signed with a paid code-signing
certificate yet, so Windows SmartScreen and macOS Gatekeeper warn on first run.
