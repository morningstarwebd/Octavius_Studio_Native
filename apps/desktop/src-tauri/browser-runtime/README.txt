Octavius Studio — pinned Chromium browser runtime
==================================================

This directory is the pinned Chromium browser runtime that ships inside
Octavius Studio. It is populated from the Chromium for Testing (CfT)
distribution pinned in manifest.json:

  distribution: chromium-for-testing
  product:      Chromium
  version:      157.0.8090.0
  executable:   chrome.exe
  sha256:       5C6D8B95A1D37EAAA206213FED158D31C08A17AC19EE29CF5F9E9F518571C9F1
  source:       https://storage.googleapis.com/chrome-for-testing-public/157.0.8090.0/win64/chrome-win64.zip

To repopulate (e.g. after a clean checkout):

  1. Download the sourceUrl above.
  2. Expand chrome-win64.zip.
  3. Copy the CONTENTS of chrome-win64/ here (chrome.exe must sit directly
     beside manifest.json, not inside a subfolder).
  4. Verify: (Get-FileHash .\chrome.exe -Algorithm SHA256).Hash matches
     manifest.browser.sha256.

Nothing here is committed to git: the release build
(packaging/scripts/build-release.ps1) verifies every entry in
manifest.requiredFiles before the installer is built, and apps/desktop/
src-tauri/build.rs fails `cargo build` when this directory is empty or
unpinned, so a developer cannot silently produce a binary whose browser
is dead.

This is an internal runtime of Octavius Studio, not a second application:
no Start Menu entry, no second taskbar icon, no shortcut. It is never the
user's installed Chrome or Edge, and never their profile.
