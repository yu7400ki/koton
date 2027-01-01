# Releasing

A release has one version for the crate `koton` on crates.io and the libraries for Android on Maven Central. Neither place lets a published version change or go away. A tag `v<version>` on GitHub starts the workflow [`release.yml`](.github/workflows/release.yml), which publishes both.

## Set up the workflow

- crates.io: under "Settings", "Trusted Publishing" of the crate, add GitHub with the owner `yu7400ki`, the repository `koton`, the workflow `release.yml`, and the environment `release`. The workflow then needs no token of crates.io.
- GitHub: the environment `release` of the repository allows only tags `v*`, and has these secrets:

| Secret                                 | Value                                                                                                                                                                     |
| -------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `SIGNING_KEY`                          | The secret [PGP key](https://central.sonatype.org/publish/requirements/gpg/) in the ASCII format. Its primary key signs, and its public key is on `keyserver.ubuntu.com`. |
| `SIGNING_PASSWORD`                     | The passphrase of the key                                                                                                                                                 |
| `CENTRAL_USERNAME`, `CENTRAL_PASSWORD` | The two parts of a [user token](https://central.sonatype.com/usertoken) of the Central Portal                                                                             |

The user token and the PGP key expire. A new user token replaces the two secrets. The PGP key can get a later date, and then its public key goes to the key server again and the secret key into `SIGNING_KEY`.

## Prepare

1. Set the version in `Cargo.toml`, in the dependency on `koton` in `crates/koton-ffi/Cargo.toml`, in `android/gradle.properties`, and in the coordinates of the libraries in `README.md`. `cargo check` then updates `Cargo.lock`, and `cargo update --manifest-path fuzz/Cargo.toml koton` updates `fuzz/Cargo.lock`.
2. Describe the changes in `CHANGELOG.md`.
3. Run the checks of [`CONTRIBUTING.md`](CONTRIBUTING.md), with the tests on a device for the release build.
4. Commit, and bring the commit into the branch `main` on GitHub. The README links to files of `main` and shows images from there, also on crates.io, so they have to be there before a version is published.
5. Wait for the checks of `main`, and open the images and the links of the README on GitHub.

## Publish

Tag the commit of `main` whose checks have passed, and push the tag:

```sh
git tag v<version> <commit>
git push origin v<version>
```

The workflow goes through these jobs:

1. `check` fails when a file has another version than the tag, or when the commit has not passed the checks of `main`.
2. `upload` signs the libraries, uploads them to the Central Portal, and waits for the validation there.
3. `crate` publishes the crate on crates.io.
4. `libraries` publishes the uploaded libraries on Maven Central.

When a job fails for a reason outside the repository, run the failed jobs again on GitHub. When the commit has to change before `crate` has run, drop the deployment on the [Central Portal](https://central.sonatype.com/publishing/deployments), delete the tag, and tag the new commit. After `crate` has run, the change needs a new version.
