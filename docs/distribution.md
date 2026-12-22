# macOS release guide

Sezi targets Apple silicon and macOS 14 or later. Build on an Apple silicon Mac with Xcode, Rust, uv, and a full checkout of the repository. Use a stable signing identity and keep the app’s bundle identifier and installation location consistent.

## Prepare a build

Run the following from the repository root. The optional model flags include Whistle and Mirage in the DMG. Omit them in a fresh checkout or set `SEZI_BUNDLE_OPTIONAL=0` to offer those downloads after installation.

```sh
./setup-needle.sh --voice --vision
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked -- --include-ignored
./tests/macos.sh --models
./macos/build.sh
```

The build downloads the pinned Sparkle release on first use and verifies the archive against the SHA-256 digest in [sparkle.sh](../macos/sparkle.sh). Sparkle and Cactus license notices ship in the app's Resources directory. Before distributing, review terms for the engine and each included model. Run the [bundle tests](../README.md#test-the-app-bundle) before packaging.

## Update signing

Sparkle checks the release feed at the latest GitHub release’s `appcast.xml` asset. Only publish a stable release when all three assets are present. Until the first stable release is published, the feed URL will not resolve. Automatic checks and installation are disabled by default.

The public update key lives in [Info.plist](../macos/Info.plist). The release Mac must hold the matching private key in Keychain under the Sparkle account `com.emrekayik.sezi.updates`. The scripts compare the public key before signing. Keep the private key off GitHub and follow [Sparkle's key management guidance](https://sparkle-project.org/documentation/#3-segue-for-security-concerns) to maintain a secure backup. Do not replace the update key for an existing installation without planning a key rotation.

## Local packaging

```sh
./macos/package.sh --local
```

The script creates an isolated build directory under `target/packages/`, adds an Applications shortcut, creates a read-only compressed DMG, mounts it to verify the signed app, and generates a signed appcast and checksums. It prints the assets directory on success. Local images carry the `-local.dmg` suffix and are excluded from the GitHub draft command. The local appcast is a verification fixture.

## Community distribution

Run `./setup-needle.sh` and commit the release notes, including the warning that the app is not notarized. From a clean, full checkout on the Mac with the Sparkle key, run:

```sh
./macos/package.sh --community
./macos/draft-release.sh --community "PATH_TO_ASSETS_DIRECTORY"
```

The community build overrides the developer identity for this process only. It uses ad hoc signing for the app and image and signs the feed and update with the existing Sparkle key. It bundles only the [Cactus runtime](https://github.com/cactus-compute/cactus) and [Needle 3](https://huggingface.co/Cactus-Compute/needle3) from the Cactus suite, both Apache 2.0. Review upstream licenses and update `macos/community.sha256` when changing these inputs. Optional models remain downloadable. Test permissions again after replacement.

Push and manual CI runs use `--community-image` to test packaging without a private key. The resulting temporary artifact lacks a signed feed and cannot be used by the draft script. Publish only the locally verified three-file set. Check the draft and follow the post-publication steps below.

## Notarized distribution build

Use a Developer ID Application certificate and an existing notarytool Keychain profile. See [Apple’s notarization guide](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution). The following command submits the signed DMG to Apple. It requires the complete Git history for a monotonically increasing build number. Commit version changes and release notes before packaging.

```sh
export SEZI_SIGN_IDENTITY="YOUR_DEVELOPER_ID_APPLICATION_FINGERPRINT"
export SEZI_NOTARY_PROFILE="YOUR_NOTARYTOOL_PROFILE"
./macos/package.sh --notarize
```

The script uses hardened runtime and secure timestamps for Developer ID builds. It staples the ticket, checks Gatekeeper, then signs the final image and XML feed with Sparkle. Keep the generated files unchanged. The release directory contains the versioned arm64 DMG, `appcast.xml`, and `SHA256SUMS`.

## Draft and publish

Once the exact tested commit is on GitHub main, run the draft command with the assets directory printed by the packaging script. The command checks the image, ticket, signatures, build number and source revision before uploading anything.

```sh
./macos/draft-release.sh "PATH_TO_ASSETS_DIRECTORY"
```

Review the draft and its notes, then publish it as the latest stable release. Verify the [feed](https://github.com/emrekayik/sezi/releases/latest/download/appcast.xml) and perform an update from a previously signed installation. The first installation that includes Sparkle requires a manual upgrade from older builds.
