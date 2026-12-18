# Apple code signing

The release workflow (`.github/workflows/release.yml`, run by `v*` tags) signs and notarizes the
macOS downloads, and uploads the iOS app to TestFlight. It needs an Apple Developer Program
membership and the secrets below. Keep the certificates, keys and passwords out of the repository.

## 1. GitHub environments

The secrets live in two environments that only `v*` tags can use. Create them before the secrets:

```bash
for env in macos-release ios-release; do
  echo '{"deployment_branch_policy":{"protected_branches":false,"custom_branch_policies":true}}' |
    gh api -X PUT "repos/nikkomiu/numerals/environments/$env" --input -
  gh api -X POST "repos/nikkomiu/numerals/environments/$env/deployment-branch-policies" \
    -f name='v*' -f type=tag
done
```

## 2. Certificates

In Keychain Access, choose *Certificate Assistant > Request a Certificate From a Certificate
Authority*, and save the request to disk. Upload it at
[developer.apple.com](https://developer.apple.com/account/resources/certificates) once for each of:

- **Developer ID Application** (macOS app and plugin)
- **Developer ID Installer** (macOS `.pkg`)
- **Apple Distribution** (iOS)

Only the Account Holder can create the Developer ID ones. Download each certificate and open it.
Then, under *My Certificates* in Keychain Access, export two files with a strong password each:

- `macos.p12`: both Developer ID certificates, selected together
- `ios.p12`: the Apple Distribution certificate

## 3. macOS secrets

`gh secret set NAME` with no input asks for the value and hides what you type.

```bash
base64 -i macos.p12 | gh secret set MACOS_CERTIFICATE_P12 --env macos-release
```

```bash
for name in MACOS_CERTIFICATE_PASSWORD MACOS_APP_IDENTITY MACOS_INSTALLER_IDENTITY \
  APPLE_ID APPLE_TEAM_ID APPLE_APP_PASSWORD; do
  echo "$name"; gh secret set "$name" --env macos-release
done
```

- The identities are the certificate names, such as `Developer ID Application: Name (TEAMID)`.
  `security find-identity -v` lists them.
- `APPLE_TEAM_ID` is on the developer portal's Membership page.
- `APPLE_APP_PASSWORD` is an app-specific password from
  [account.apple.com](https://account.apple.com), used for notarization.

## 4. iOS setup at Apple

1. Register the App ID `io.github.nikkomiu.numerals` (*Identifiers*).
2. Create an **App Store Connect** provisioning profile for it, using the Apple Distribution
   certificate (*Profiles*), and download it.
3. In [App Store Connect](https://appstoreconnect.apple.com), add a new iOS app with that bundle ID.
4. Under *Users and Access > Integrations*, create an API key with the **App Manager** role. Note
   its key ID and the issuer ID, and download the `.p8` file (offered only once).

## 5. iOS secrets

```bash
base64 -i ios.p12 | gh secret set IOS_CERTIFICATE_P12 --env ios-release
```

```bash
base64 -i Numerals.mobileprovision | gh secret set IOS_PROVISIONING_PROFILE --env ios-release
```

```bash
gh secret set APPSTORE_API_KEY --env ios-release < AuthKey_XXXXXXXXXX.p8
```

```bash
for name in IOS_CERTIFICATE_PASSWORD APPSTORE_API_KEY_ID APPSTORE_API_ISSUER_ID; do
  echo "$name"; gh secret set "$name" --env ios-release
done
```

## Mac App Store (TestFlight for macOS)

The release workflow also uploads a sandboxed build of the standalone app, under the same bundle
ID as iOS. The CLAP plugin is not in it: the store does not allow an app to install one.

1. In App Store Connect, open the app and add the **macOS** platform to it.
2. Create a **Mac Installer Distribution** certificate as in section 2, and export it as
   `mac-installer.p12`. The Apple Distribution certificate from iOS is used for the app itself.
3. Create a **Mac App Store Connect** provisioning profile for `io.github.nikkomiu.numerals` with
   the Apple Distribution certificate, and download it.
4. Add the secrets, to the same environment as iOS (the API key is shared):

```bash
base64 -i mac-installer.p12 | gh secret set MAC_INSTALLER_P12 --env ios-release
```

```bash
gh secret set MAC_INSTALLER_PASSWORD --env ios-release
```

```bash
base64 -i Numerals_Mac.provisionprofile | gh secret set MAC_PROVISIONING_PROFILE --env ios-release
```

`packaging/macos/build-appstore.sh` with no identities makes an ad-hoc signed, sandboxed app to
try locally.

## Release

Push a tag as usual. A pre-release tag such as `v0.2.0-beta.1` is a good first test. After the
upload, App Store Connect processes the build for a while, then shows it under *TestFlight*. It
asks about **export compliance** (the app uses HTTPS through its own TLS library); answer that
yourself before the build can be tested.

The certificates and the profile expire. Replace the secrets when they do.
