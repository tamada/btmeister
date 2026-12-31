---
title: ":runner: Usage"
date: 2024-06-10
---

## CLI

```sh
Detecting build tools/task runners in use of the projects

Usage: btmeister [OPTIONS] [PROJECTs]...

Arguments:
  [PROJECTs]...  The target project paths. If "-" was given, reads from stdin.
                 Also, the first character was "@", read from the file eliminating "@".
                 This parameters accept directories and archive files.
                 Supported archive files: tar, tar.bz2, tar.gz, tar.xz, tar.zstd, and zip.

Options:
  -D, --definition <DEFS_JSON>
          Specify the definitions of the build tools, instead of all of the default ones.
      --append-defs <DEFS_JSON>
          Specify the additional definitions of the build tools. They override the definitions with the same names.
      --no-user-defs
          Use neither the user definition file nor the downloaded definitions.
      --update-defs
          Download the latest definitions of the build tools, and use them from the next time. It needs curl.
      --lock-files
          Detect the lock files, such as Cargo.lock, in addition to the build files.
  -I, --includes <TOOL_NAME>
          comma separated tool names to include. If start with '@', reads from file.
  -E, --excludes <TOOL_NAME>
          comma separated tool names to exclude. If start with '@', reads from file.
      --include-files <BUILD_FILE_NAME>
          comma separated build file names to include. If start with '@', reads from file.
      --exclude-files <BUILD_FILE_NAME>
          comma separated build file names to exclude. If start with '@', reads from file.
  -i, --ignore-type <IGNORE_TYPE>
          Specify the ignore type. [default: default] [possible values: default, hidden, ignore, git-ignore, git-global, git-exclude]
  -s, --skip-traverse <SKIP_DIRs>
          Specify the names or the relative paths of the directories to skip. Comma separated values are acceptable.
  -L, --list-defs
          Print the build tools' definition list
  -f, --format <FORMAT>
          Specify the output format [default: default] [possible values: csv, default, json, markdown, xml, yaml]
  -l, --level <LEVEL>
          Specify the log level. [default: warn] [possible values: error, warn, info, debug, trace]
  -h, --help
          Print help (see more with '--help')
  -V, --version
          Print version
```

The default build tool definitions are available on [this site](https://tamada.github.io/btmeister/api/v1/buildtools/) ([JSON schema](https://tamada.github.io/btmeister/api/v1/schema/)).

### Lock files

Lock files, such as `Cargo.lock`, `package-lock.json`, and `uv.lock`, record the versions of dependencies.
They are not reported by default, because they do not describe a build. `--lock-files` reports them in addition to the build files.
It is useful for surveys, since a lock file is sometimes the only sign of the tool in a project.

```sh
$ btmeister --lock-files ~/github.com/tamada/gibo-wrapper
/home/tamada/github.com/tamada/gibo-wrapper
    Cargo
        Cargo.toml
        Cargo.lock
        build.rs
    Docker
        Dockerfile
    GitHub Actions
        .github/workflows/publish.yaml
        .github/workflows/build.yaml
```

With this option, `--include-files` and `--exclude-files` accept the names of lock files, and `--list-defs` lists them in all formats.

### Custom definitions

Two options accept a file of definitions in the same format.

- `--definition` replaces all of the default definitions. Only the tools in the file are detected.
- `--append-defs` adds the definitions in the file to the default ones, or to the ones of `--definition`.
  If a definition with the same name exists, the one in the file replaces it entirely. The names are compared case-insensitively.

For example, the following file changes the build files of Make, and adds a new tool.
`Makefile` is not detected with this file, because the file names are not merged. List all of the names you need.

```json
[
  {
    "name": "Make",
    "build-files": ["my.mk"],
    "url": "https://www.gnu.org/software/make/"
  },
  {
    "name": "MyTool",
    "build-files": ["mytool.json"],
    "url": "https://example.com/"
  }
]
```

`--append-defs my.json --list-defs` shows the definitions in use, and `--level info` shows which ones are loaded and overridden.

When `--definition` is not specified, btmeister also loads the user definition file automatically if it exists, before `--append-defs` (so `--append-defs` overrides the user file, and the user file overrides the built-in definitions).

- Linux / macOS: `$XDG_CONFIG_HOME/btmeister/buildtools.json` (defaults to `~/.config/btmeister/buildtools.json` if `XDG_CONFIG_HOME` is unset or not an absolute path)
- Windows: `%APPDATA%\btmeister\buildtools.json`

Pass `--no-user-defs` to disable loading the user definition file and the downloaded definitions described below.

#### Versions of the definitions

The definitions have their own version, which is the date of the last change. `btmeister --version` shows the version in use, and whether it is built-in or downloaded.
Record it with the results of a survey, because the results depend on the definitions.

`btmeister --update-defs` downloads the latest definitions, without updating btmeister itself. They are never updated automatically.

- It needs the `curl` command, so it is not available in the container image.
- The definitions are saved as `downloaded.json` in the same directory as the user definition file. They are used instead of the built-in ones only if they are newer. To go back to the built-in ones, delete the file.
- `--append-defs` and the user definition file override the downloaded definitions, too. They are not used with `--definition` and `--no-user-defs`.

The definitions are also available from this site. The files of the past versions are kept, so the same definitions can be used again with `--definition`.

The base URL is `https://tamada.github.io/btmeister/api/v1`.

| Endpoint | Contents |
|---|---|
| `/versions/` | The list of the versions, from the newest one |
| `/buildtools/` | The latest definitions |
| `/buildtools/<version>/` | The definitions of the version, such as `/buildtools/2026-12-31/` |
| `/schema/` | The JSON schema of the definitions |

For example, the following commands use the definitions of 2026-12-31.

```sh
curl -fsSL -o defs.json https://tamada.github.io/btmeister/api/v1/buildtools/2026-12-31/
btmeister --definition defs.json ~/projects
```

`v1` is the version of the format. It changes if btmeister of an older version would read the definitions wrongly. `v1` needs btmeister 0.9.0 or later.

### Sample Output

```sh
$ btmeister ~/github.com/tamada/gibo-wrapper
/home/tamada/github.com/tamada/gibo-wrapper
    Cargo
        Cargo.toml
        build.rs
    Docker
        Dockerfile
    GitHub Actions
        .github/workflows/publish.yaml
        .github/workflows/build.yaml
$ btmeister --format json ~/github.com/tamada/gibo-wrapper | jq .
[
  {
    "base": "/home/tamada/github.com/tamada/gibo-wrapper",
    "build-tools": [
      {
        "path": "Cargo.toml",
        "tool-name": "Cargo"
      },
      {
        "path": "Dockerfile",
        "tool-name": "Docker"
      },
      {
        "path": "build.rs",
        "tool-name": "Cargo"
      },
      {
        "path": ".github/workflows/publish.yaml",
        "tool-name": "GitHub Actions"
      },
      {
        "path": ".github/workflows/build.yaml",
        "tool-name": "GitHub Actions"
      }
    ]
  }
]
```

## :whale: Docker

[![Docker](https://img.shields.io/badge/Docker-quay.io/tama5/btmeister:0.8.2-blue?logo=docker)](https://quay.io/repository/tama5/btmeister)

```sh
docker run --rm -it -v $PWD:/app quay.io/tama5/btmeister:latest .
```

- Container OS
  - Working directory: `/app`
  - entry point: `/opt/btmeister/btmeister`
  - user: `nonroot`

## Supported build tools

The btmeister supports the following build tools.

[//]: # (begin of the generated list: edit lib/assets/buildtools.pkl and run "just generate_defs")

- [Apache Ant](https://ant.apache.org/)
- [Apache Ivy](https://ant.apache.org/ivy/)
- [Apache Maven](https://maven.apache.org/)
- [Appveyor](https://www.appveyor.com/)
- [autoconf](https://www.gnu.org/software/autoconf/)
- [automake](https://www.gnu.org/software/automake/)
- [Babel](https://babeljs.io/)
- [Bazel](https://bazel.build/)
- [Blade](https://github.com/chen3feng/blade-build)
- [Buck](https://buck.build/)
- [Cake](https://cakebuild.net/)
- [Cmake](https://cmake.org)
- [Cargo](https://www.rust-lang.org)
- [Cargo make](https://sagiegurari.github.io/cargo-make/)
- [Circle CI](https://circleci.com)
- [deno](https://deno.land/)
- [dep](https://github.com/golang/dep)
- [DevContainer](https://code.visualstudio.com/docs/remote/containers)
- [Docker](https://www.docker.com)
- [Docker Compose](https://docs.docker.com/compose/)
- [Doxygen](https://www.doxygen.nl)
- [Earthly](https://earthly.dev/)
- [Flit](https://flit.pypa.io/)
- [Forgejo Actions](https://forgejo.org/docs/latest/user/actions/)
- [GitHub Actions](https://github.com/)
- [Go](https://golang.org/)
- [Gitea Actions](https://docs.gitea.com/usage/actions/overview)
- [GitLab CI/CD](https://docs.gitlab.com/ee/ci/)
- [Glide](https://github.com/Masterminds/glide)
- [Gradle](https://gradle.org/)
- [Grunt](https://gruntjs.com/)
- [Gulp](https://gulpjs.com/)
- [Hatch](https://hatch.pypa.io/)
- [Jenkins](https://www.jenkins.io)
- [jib](https://github.com/GoogleContainerTools/jib)
- [just](https://github.com/casey/just)
- [latexmk](https://personal.psu.edu/jcc8/software/latexmk/)
- [llmk](https://github.com/wtsnjp/llmk)
- [Make](https://www.gnu.org/software/make/)
- [Mage](https://magefile.org/)
- [Meson](https://mesonbuild.com)
- [mise](https://mise.jdx.dev)
- [ninja](https://ninja-build.org)
- [Nix](https://nixos.org/)
- [npm](https://www.npmjs.com/)
- [NuGet](https://www.nuget.org)
- [Pants](https://www.pantsbuild.org/)
- [PDM](https://pdm-project.org/)
- [please.build](https://please.build/)
- [pnpm](https://pnpm.io/)
- [PyBuilder](https://pybuilder.io/)
- [Poetry](https://python-poetry.org/)
- [Rake](https://github.com/ruby/rake)
- [rollup.js](https://rollupjs.org)
- [Ruby Gems](https://rubygems.org)
- [SCons](https://scons.org)
- [sbt](https://www.scala-sbt.org/index.html)
- [Task](https://taskfile.dev/)
- [Travis](https://www.travis-ci.com)
- [Terraform](https://www.terraform.io)
- [distutils/setuptools/distribution](https://setuptools.pypa.io/en/latest/)
- [uv](https://docs.astral.sh/uv/)
- [vagrant](https://www.vagrantup.com)
- [Visual Studio Code](https://code.visualstudio.com/docs/editor/tasks)
- [Webpack](https://webpack.js.org/)
- [Yarn](https://yarnpkg.com/)

[//]: # (end of the generated list)
