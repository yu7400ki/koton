# Releasing

A release has one version for the crate `koton` on crates.io and the libraries for Android on Maven Central. Neither place lets a published version change or go away. The commands run in the root of the repository.

## Before the first release

- crates.io: log in with GitHub, verify the email address, create an API token, and give it to `cargo login`.
- Maven Central: create an account on the [Central Portal](https://central.sonatype.com), and [verify the namespace](https://central.sonatype.org/register/namespace/) `me.yu7400ki` with a TXT record of the domain `yu7400ki.me`.
- Create a [PGP key](https://central.sonatype.org/publish/requirements/gpg/) whose primary key signs, and send its public key to a key server that Maven Central reads, such as `keyserver.ubuntu.com`.

## Prepare

1. Set the version in `Cargo.toml`, in the dependency on `koton` in `crates/koton-ffi/Cargo.toml`, in `android/gradle.properties`, and in the coordinates of the libraries in `README.md`. `cargo check` then updates `Cargo.lock`, and `cargo update --manifest-path fuzz/Cargo.toml koton` updates `fuzz/Cargo.lock`.
2. Describe the changes in `CHANGELOG.md`.
3. Run the checks of [`CONTRIBUTING.md`](CONTRIBUTING.md), with the tests on a device for the release build.
4. Commit, and bring the commit into the branch `main` on GitHub. The README links to files of `main` and shows images from there, also on crates.io, so they have to be there before a version is published.
5. Wait for the checks of `main`, and open the images and the links of the README on GitHub.

The bundle and the package of the next sections come from this commit of `main`.

## Build the bundle for Maven Central

The build signs the libraries when it has the properties `signingKey`, which is the secret key in the ASCII format, and `signingPassword`. Other builds need no key. These commands give them to this one build, and no later command in the shell receives them:

```sh
cd android
read -rs password
ORG_GRADLE_PROJECT_signingKey="$(gpg --armor --export-secret-keys <id of the key>)" \
    ORG_GRADLE_PROJECT_signingPassword="$password" \
    ./gradlew --no-daemon centralBundle
unset password
```

The bundle is `android/build/central/koton-central-<version>.zip`. The task fails when a file has no signature.

## Publish

1. Check the package of the crate with `cargo package -p koton`, and publish it with `cargo publish -p koton`.
2. Upload the bundle under "Publish Component" on the Central Portal. When the validation has passed, look at the files, and publish the deployment there.
3. Tag the commit with `v<version>`, and push the tag.
