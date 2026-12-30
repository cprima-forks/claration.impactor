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
