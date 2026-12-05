# Application release notes

Use changenote CLI v0.15.0 at commit `1e54e8af4f142c1f169565c6c49c0bfe92fbd7f3`.
Keep the CLI commit in `config.json`'s `$schema` aligned with the CLI version in
`.github/workflows/release.yml`. CI builds the CLI from the schema commit of the
checkout under test, including when it validates an older release.

Install the CLI:

```sh
cargo install --git https://github.com/changenote/changenote \
  --rev 1e54e8af4f142c1f169565c6c49c0bfe92fbd7f3 --locked changenote
```

For a change that affects users or release packages, add a note:

```sh
changenote add fix-description --package mangameeya-rust --bump patch \
  --message "Describe the effect on users."
changenote status
```

Use `minor` for new features and `major` for breaking changes. Stable SemVer bump rules
also apply before 1.0.0. Documentation and test changes without release impact need
no note. Do not use empty notes as exemptions. Commit the note with the change.
Only top-level note files are consumed; this README is ignored.

`crates/app/Cargo.toml` is the application version source. The Release workflow
manages the version PR, root `Cargo.lock`, root `CHANGELOG.md`, and note removal.
It does not release the internal `mangameeya-media` crate. Multiple notes for one
package produce one version bump at the highest requested level.

The next generated version PR removes the legacy `.changenote/releases.json` if it
is present. Do not edit or remove it as part of a tool upgrade. New releases use the
Action's verified `release-commit` and `releases` outputs instead of that file.

See [the release workflow guide](../packaging/README.md#release-workflow) for setup,
publication, retries, package signing limits, and release authentication.
