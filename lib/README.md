# btmeister

This is the library to detect the build tools/task runners in the projects.

## Build Tool Definitions

The the build tools are defined in the JSON file which contains the binaries.
The schema of the definition JSON file is as follows.

```json
{
    "type": "array",
    "minItems": 0,
    "items": {
        "type": "object",
        "required": ["name", "build-files", "url"],
        "additionalProperties": false,
        "properties": {
            "name": {
                "type": "string"
            },
            "build-files": {
                "type": "array",
                "minItems": 1,
                "items": {
                    "type": "string"
                }
            },
            "lock-files": {
                "description": "The files that record the versions of dependencies. They are detected only if --lock-files is given.",
                "type": "array",
                "items": {
                    "type": "string"
                }
            },
            "markers": {
                "description": "The files that show the use of the tool in the directory and its subdirectories. They are used only if several tools share the name of a build file.",
                "type": "array",
                "items": {
                    "type": "string"
                }
            },
            "contents": {
                "description": "The regular expressions for the contents of the build files. The keys are the file names. Such a file belongs to the tool only if one of them matches, or if a marker of the tool is found.",
                "type": "object",
                "additionalProperties": {
                    "type": "array",
                    "minItems": 1,
                    "items": {
                        "type": "string"
                    }
                }
            },
            "url": {
                "type": "string"
            }
        }
    }
}
```

Several tools can share the name of a build file. For example, Bazel, Blade, Pants, and please.build use `BUILD`.
In this case, `markers` tells which tool the file belongs to.
The tool of the nearest marker is chosen, from the directory of the build file up to the project directory, or up to the top of the Git repository.
If no marker is found, the names of the candidates are joined, such as `Bazel|Blade|Pants|please.build`.

Some files, such as `pyproject.toml`, tell the tool by their contents. `contents` has regular expressions for them, for example, `{"pyproject.toml": ["^\\[tool\\.pdm[\\].]"]}`.
The file is reported for each tool with a match. If no tool matches and no marker is found, the file is not reported.
`^` and `$` match at the beginning and the end of each line.
See [regex](https://docs.rs/regex/latest/regex/#syntax) for the syntax.

`lock-files` has the files that record the versions of dependencies, such as `Cargo.lock`.
They are not reported by default, because they do not describe a build. The option `--lock-files` reports them, too.

The default definition list is shown in `--list-defs` option of BtMeister.
BtMeister also accepts the following options for the definitions.

- `--definition` replaces all of the default definitions.
- `--append-defs` adds definitions. If a definition with the same name exists, the added one replaces it entirely.
