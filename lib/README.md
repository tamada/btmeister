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
            "markers": {
                "description": "The files that show the use of the tool in the directory and its subdirectories. They are used only if several tools share the name of a build file.",
                "type": "array",
                "items": {
                    "type": "string"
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

The default definition list is shown in `--list-defs` option of BtMeister.
BtMeister also can accept `--append-defs` option to specify the additional definitions.
