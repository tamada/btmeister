[private]
@default: help

VERSION := `grep '^version = ' Cargo.toml | sed 's/version = "\(.*\)"/\1/g'`

# show help message
@help:
    echo "Task runner for btmeister {{ VERSION }} with Just"
    echo "Usage: just <recipe>"
    echo ""
    just --list

formats:
    cargo fmt -- --emit=files

clippy:
    cargo clippy --all-targets --all-features -- -D warnings

build target = "": formats clippy
    cargo build {{ target }}

test: (build "")
    cargo llvm-cov --lcov --output-path target/coverage.lcov

# Generate completion files
completions:
    cargo run -- --generate-completion-files --completion-out-dir assets/completions

# Regenerate all generated files in the repository. CI checks that they are up to date.
generate: generate_defs completions

# Regenerate all files derived from lib/assets/buildtools.pkl
generate_defs: pkl2json defs2md

# Convert the build tool definition file (pkl) into the JSON file. If it changes, the version becomes the date of today.
pkl2json:
    pkl eval -f json -o lib/assets/buildtools.json lib/assets/buildtools.pkl
    git diff --quiet HEAD -- lib/assets/buildtools.json || date +%Y-%m-%d > lib/assets/buildtools.version

# Update the list of the supported build tools in the document
defs2md: pkl2json
    #!/usr/bin/env bash
    set -euo pipefail
    doc=docs/content/usage.md
    for marker in begin end; do
        if [ "$(grep -c "^\[//\]: # ($marker of the generated list" "$doc")" -ne 1 ]; then
            echo "$doc: the $marker marker of the generated list must appear exactly once" >&2
            exit 1
        fi
    done
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    jq -r '.[] | "- [\(.name)](\(.url))"' lib/assets/buildtools.json > "$tmp/list"
    awk -v list="$tmp/list" '
        /^\[\/\/\]: # \(end of the generated list/ { skip = 0; print "" }
        !skip { print }
        /^\[\/\/\]: # \(begin of the generated list/ {
            skip = 1
            print ""
            while ((getline line < list) > 0) print line
        }
    ' "$doc" > "$tmp/doc"
    cat "$tmp/doc" > "$doc"

# Put the definitions, including the past versions on main, into the site as a static REST API
defs_api:
    #!/usr/bin/env bash
    set -euo pipefail
    api=docs/static/api/v1
    rm -rf "$api"
    current=$(cat lib/assets/buildtools.version)
    mkdir -p "$api/buildtools/$current" "$api/versions" "$api/schema"
    cp lib/assets/buildtools.json "$api/buildtools/$current/index.json"
    cp lib/assets/buildtools.json.schema "$api/schema/index.json"
    # From the newest one. If a version has several commits, the last one is used.
    commits=$(git log --first-parent --format=%h origin/main -- lib/assets/buildtools.version lib/assets/buildtools.json)
    for commit in $commits; do
        version=$(git show "$commit:lib/assets/buildtools.version")
        mkdir -p "$api/buildtools/$version"
        file="$api/buildtools/$version/index.json"
        test -f "$file" || git show "$commit:lib/assets/buildtools.json" > "$file"
    done
    (cd "$api/buildtools" && printf '%s\n' *) | sort -rV | jq -Rn '[inputs]' > "$api/versions/index.json"
    latest=$(jq -r '.[0]' "$api/versions/index.json")
    cp "$api/buildtools/$latest/index.json" "$api/buildtools/index.json"

# List the file names added to the SchemaStore catalog between two dates, as candidates for new definitions
candidates from to:
    #!/usr/bin/env bash
    set -euo pipefail
    repo=repos/SchemaStore/schemastore
    path=src/api/json/catalog.json
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    for date in {{ from }} {{ to }}; do
        commit=$(gh api "$repo/commits?path=$path&until=${date}T00:00:00Z&per_page=1" --jq '.[0].sha')
        gh api -H "Accept: application/vnd.github.raw+json" "$repo/contents/$path?ref=$commit" > "$tmp/$date.json"
    done
    # The texts are written by others, so put them in code spans. Otherwise, "@name" would notify the person.
    jq -rn --slurpfile old "$tmp/{{ from }}.json" --slurpfile new "$tmp/{{ to }}.json" \
           --slurpfile defs lib/assets/buildtools.json '
        def files: [.fileMatch[]? | ltrimstr("**/")] | unique;
        def code: "`" + (gsub("[`\\s]+"; " ") | .[:200]) + "`";
        def section(title): if length > 0 then "## \(title)\n", .[], "" else empty end;
        ($defs[0] | map({name, files: [."build-files"[], ."lock-files"[]? | ltrimstr("**/")]})) as $tools
        | ([$old[0].schemas[] | files[]] + [$tools[].files[]]) as $known
        | [ $new[0].schemas[]
            | files as $all
            | ($all - $known) as $added
            # Names such as "*.example.json" are data formats in most cases.
            | select($added | any(startswith("*") | not))
            | { tools: [$tools[] | select(.files - $all != .files) | .name],
                text: "- [ ] \(.name | code): \($added[:10] | map(code) | join(", "))\n  \(.description // "" | code)" }
          ]
        | (map(select(.tools != []) | "\(.text)\n  Defined as \(.tools | join(", "))") | section("New file names of the defined tools")),
          (map(select(.tools == []) | .text) | section("Others"))
    '

# Generate the document site with Hugo
site: defs_api
    hugo -s docs

# Build the docker image for btmeister
docker:
    docker build -t quay.io/tama5/btmeister:latest -t quay.io/tama5/btmeister:{{VERSION}} .

# Build the docker image for multiple platforms and push them into quay.io
docker_buildx:
    docker buildx build --platform linux/arm64/v8,linux/amd64 --output=type=image,push=true -t quay.io/tama5/btmeister:latest -t quay.io/tama5/btmeister:{{VERSION}} .
