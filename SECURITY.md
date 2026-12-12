# Security

## Reporting a problem

Please report security problems privately, through the repository's
**Security** tab › **Report a vulnerability**. Don't open a public issue for
them. Say what an attacker could do, which version you tried it on, and how to
reproduce it.

You should hear back within a week. Once a fix is released, the report is
published with credit to you unless you'd rather not be named.

## What's supported

Fixes go into the latest release only.

## What counts

Sagaloom runs on your own machine or your own server and reads books, models
and pages you point it at, so these matter most:

- The self-hosted server: getting past `SAGALOOM_PASSWORD`, reading or
  changing books or settings without it, or reaching files outside the data
  folder.
- API keys: a saved cloud key leaking to a host or provider it wasn't entered
  for, or showing up in a response, a log or an export.
- Imports: a crafted book zip, backup, manuscript or wiki page that writes
  outside its book folder, runs code, or takes the server down.
- Exports: an EPUB or Word file that carries more of the book or the settings
  than the author chose to export.

What a model writes isn't a security problem in itself. Running the server
without a password on a network you don't trust is covered in the README, not
here.

## Checking a release

Release images are signed with cosign and every installer has a build
provenance attestation. See [Verifying a release](README.md#verifying-a-release).
