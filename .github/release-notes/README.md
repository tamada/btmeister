# Release notes

This directory has one file per version, named `v<version>.md` (for example, `v0.9.0.md`).
The file is published as it is, as the description of the GitHub release.

- Write the notes in the file of the next version, in the pull request that makes the change.
- Write what changes for users: new features, different results or options, and fixed problems.
  Changes of tests, CI, and internal code are not needed.
- Put changes that need action by users under "Breaking changes", with what they should do.
- Do not write the version as a title. The release already has one.

A pull request from a `releases/v*` branch fails if its file is missing or empty.
