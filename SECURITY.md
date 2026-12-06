# Security policy

Forma processes files on your own computer and does not upload them. Even so, a malformed file or a flaw in a bundled library could cause harm, so we take security reports seriously.

## Supported versions

Security fixes go into the latest release.

| Version | Supported |
|---|---|
| Latest 0.x release | Yes |
| Older releases | No |

## Report a vulnerability

**Please do not open a public issue.** Use GitHub's private reporting instead:

1. Go to the [Security tab](https://github.com/SumanKhdka/forma/security/advisories/new) of this repository.
2. Choose **Report a vulnerability** and describe the problem.

Please include:

- What the problem is and which part of Forma it affects.
- Steps to reproduce, and a sample file if the issue is triggered by one.
- Your operating system and Forma version.

## What to expect

- We aim to acknowledge a report within **5 days**.
- We will keep you updated while we investigate and work on a fix.
- When a fix is released, we will credit you in the release notes unless you prefer to stay anonymous.

## Scope

In scope: Forma's own code, and the way it uses bundled libraries such as PDFium. For a flaw in a third-party library itself, please also report it to that project.

Not in scope: the macOS and Windows first-launch warnings about unsigned builds. Those are known and documented in the [install guide](https://forma.sumankhadka.net/install).

## Verifying downloads

Official downloads are on [forma.sumankhadka.net/download](https://forma.sumankhadka.net/download) with a SHA-256 checksum you can compare against.
