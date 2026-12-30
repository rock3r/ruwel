# Security

**Report a security problem in private.** Open the repository's
[Security tab](https://github.com/rock3r/ruwel/security) and choose "Report a vulnerability". Only the maintainers can read the
report. Please don't open a public issue or pull request for it.

Say which commit and system you use, how to see the problem, and what an attacker could do with it.

## What to report

These parts of Ruwel read data that others can control, or do something that an attacker could use:

- the updater (`ruwel-update`): downloads, signatures, and the change from the old version to the new one;
- uploads of usage data, logs and reports (`ruwel-app-core`);
- the automation server, with which a program drives an app (`ruwel-drive`);
- the image loader, for files, URLs and SVGs from others;
- Markdown from others, with its links and images.

A problem in [Rune](https://github.com/anomalyco/rune) itself belongs to that project. If you aren't sure, report it here.

## Which versions get fixes

Ruwel has no release yet. Fixes go to `main` only. There is no fixed time for an answer, and no reward.
