# Security policy

Ka stores some of the most private files people have. Security reports are taken seriously and get a reply within 72 hours.

## Reporting a vulnerability

Please **do not open a public issue.** Use GitHub's private reporting instead: **Security → Report a vulnerability** on [ka-app/ka](https://github.com/ka-app/ka/security/advisories/new).

Include what an attacker can do, the steps to reproduce, and the Ka version and OS. A proof of concept with made-up data is ideal.

## What's in scope

- Reading vault contents without the password or recovery phrase (database, blobs, keychain entry, exports, temporary files).
- Any network connection Ka makes that is not shown in Settings → Network, or any user content leaving the machine.
- Code execution through an imported file (PDF, office document, email, image, audio).
- Tampering with model downloads or updates that passes Ka's SHA-256 or signature checks.
- Answers that cite a source which does not contain the cited text.

Out of scope: attacks that need an already compromised machine with the vault unlocked, and denial of service from huge files.

## Supported versions

Only the latest release gets fixes during the beta.

## Disclosure

Once a fix is released, the advisory is published with credit to the reporter, unless you prefer to stay anonymous.
