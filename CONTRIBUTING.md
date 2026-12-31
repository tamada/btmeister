# Contributing to btmeister

Bug reports, requests, and pull requests are welcome.
Please report vulnerabilities privately, as described in the [security policy](SECURITY.md).

## Requesting a build tool

Use [this form](https://github.com/tamada/btmeister/issues/new?template=build-tool.yml). You do not need to write any code.
If you can edit the definitions yourself, open a pull request as described below. No issue is needed before it.

Every month, a workflow also opens an issue with the file names newly added to [SchemaStore](https://www.schemastore.org/), as candidates.
A person decides which ones to define. Tools with files in other formats than JSON, YAML, and TOML are rarely in it, so requests are still needed.

### What is accepted

btmeister is for surveying which build tools are in use. A tool is accepted if all of the following are true.

- It builds, tests, packages, or deploys projects, runs tasks, manages dependencies, or sets up the environment for them. CI services are included.
- It has a file with a fixed name or extension that people write for the tool, and the official documentation describes the name.
- It is publicly available, and at least one public repository uses it.

| Case | Accepted? |
|---|---|
| Discontinued tools | Yes. Old projects still have their files. Existing definitions are not removed for this reason, either. |
| Lock files, such as `Cargo.lock` | Yes, but as `lock-files`, not as `build-files`. They are reported only with `--lock-files`. |
| Files with the same name as those of another tool | Yes, if there is a way to tell the tools apart. See [below](#files-shared-by-several-tools). |
| Tools that only check or format the code, such as linters | No. |
| File names that each project chooses freely | No. Only the default names are defined. |
| Tools used only in one organization | No. Use a [user definition file](https://tamada.github.io/btmeister/usage/). |

Some of the current definitions were added before these criteria, so they may not match exactly.

## Adding a build tool

You need [Rust](https://www.rust-lang.org/tools/install), [just](https://just.systems/), [Pkl](https://pkl-lang.org/), and [jq](https://jqlang.org/).

1. Add the definition to `lib/assets/buildtools.pkl`. Do not edit `buildtools.json`, since it is generated.

   ```pkl
   new {
     name = "Meson"
     `build-files` = new {
       "meson.build"
     }
     url = "https://mesonbuild.com"
   }
   ```

2. Change the version in `lib/assets/buildtools.version` to the date of today, such as `2027-01-15`. If it already has that date, add a number, such as `2027-01-15.1`.
3. Run `just generate`. It updates `buildtools.json` and the list of the supported build tools in the document.
4. Try it with a project that uses the tool.

   ```sh
   cargo run -- --no-user-defs path/to/project
   ```

5. Run `cargo test --workspace`. The tests find mistakes such as duplicated names. You do not need to add a test for each tool.
6. Add a line to the release notes of the next version in `.github/release-notes`.
7. Commit all of the changed files, including the generated ones, and open a pull request with links to the official documentation of the file names and to an example repository.

When the pull request is merged, the new definitions are published on the site. Users get them with `btmeister --update-defs`, without waiting for the next release.

### File names

| Pattern | Matches |
|---|---|
| `meson.build` | The files with the name, in any directory |
| `*.bzl` | The files with the extension, in any directory |
| `.github/workflows/*.yml` | Only from the top directory of the project |
| `**/.vscode/tasks.json` | The files with the path, in any directory |

### Files shared by several tools

If another tool uses the same file name, add one or both of the following items. Without them, the tools are reported together, such as `Bazel|Pants`.

- `markers` has the files that only this tool uses. The tool with the nearest marker is chosen, from the directory of the build file up to the top directory.
- `contents` has regular expressions for the contents of the file. The file belongs to the tool only if one of them matches, or if a marker is found.

See the definitions of Pants and PDM in `buildtools.pkl` for examples, and add a test for them in `lib/src/lib.rs`.

## Changing the code

Run the following before opening a pull request. CI runs the same checks.

```sh
just formats clippy generate
cargo test --workspace
```
