# Changes in this fork

Purpose: make `plumesign` sign in to Apple with a free account again, to install our own apps on our own iPhone.
The upstream project (`claration/impactor`) was archived on 2026-12-04.

## What the tool tells Apple that is not genuine

| Value | Sent in | Origin |
|---|---|---|
| Serial number `C02000000000` | requests that register the "device" | **Invented placeholder.** It belongs to no computer. |
| A Mac model and system, written `Mac OS X` | registration and sign-in | **Not this computer**, which runs Windows. The text comes from the helper server; the tool already presented itself as a Mac before this fork. |
| Program name `akd/...` and `com.apple.AuthKit` | sign-in | Apple's own sign-in service. Already in the original tool. |
| Serial number `0` | sign-in | Original default, unchanged. |

The app name and identifier added by this fork (`Greenroom`, `local.greenroom.plumesign`) are our own.

## Changes

| Error | Change |
|---|---|
| HTTP 503 | the helper server's `macOS;` is sent as `Mac OS X;` |
| -20970 | sign-in and token requests name the calling app |
| -29004 | the placeholder serial number is sent while registering |
| none (security) | the helper connection checks certificates and host names |

Apple publishes none of these rules. The first two changes took away their error in our own sign-ins.
The serial number change rests on other people's measurements and is not yet proven here.

## Open security defect

`3rdparty/omnisette/src/adi_proxy.rs` still switches certificate checking off (`danger_accept_invalid_certs(true)`).
That code belongs to the local registration path, which the Windows use of `plumesign` is not expected to reach
(from reading the code, not tested). Fix before using that path.

## Helper server

`https://mac-ani.jkcoxson.com` receives a random device number, Apple's registration data for it and one-time
registration values. By our reading of the code it receives no email address, password or sign-in token.
What the server does with the data, and how long it keeps it, is unknown.

## Registration file

`%APPDATA%\PlumeImpactor\state.plist`. The registration made before the serial number change is kept beside it as
`state.plist.no-serial`. To go back, delete `state.plist` and rename that file to `state.plist`.

## Known-working revision

Tag `greenroom-working-2026-12-30` (commit f44f06b). On 2026-12-30 a build of it on Windows signed in with a free
Apple account (second try, with an SMS code), registered an iPhone, and signed a test app that then ran on that phone.

Build, checked from a fresh download of the tag (Rust 1.99.1, about 33 minutes on our PC):

```
cargo build --release -p plumesign
```

On Windows `dlltool.exe` must be on the PATH (here: `C:\ProgramData\mingw64\mingw64\bin`), otherwise the build stops
with "error calling dlltool". The program is then `target\release\plumesign.exe`.

Commands that worked:

```
plumesign account login -u <Apple account>
plumesign account register-device --udid <phone number> --name "<name>"
plumesign sign --package <app.ipa> --apple-id --output <signed.ipa>
```

Tests: `cargo test -p plume_core --features tweaks --lib auth` passes (2 tests).
`cargo test -p omnisette --lib` does not compile (2 errors in test code); not looked into.

## Known limits of the working revision

- `plumesign sign --register-and-install --udid <phone number>` ends with "Device ID ... not found" on our PC although
  other tools see the phone. Cause unknown. We install the signed file with another tool.
- The signature of a free account ends after 7 days. Sign again before then.
- The signed app's identifier gets the account's team number appended.
- The sign-in and the signing key are kept in the registration file named above, not in a protected store.

