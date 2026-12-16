#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
image_file="$script_dir/verapdf-image"

if [[ ! -f "$image_file" ]]; then
    echo "missing veraPDF image reference: $image_file" >&2
    exit 2
fi

image="$(tr -d '[:space:]' < "$image_file")"
if [[ -z "$image" ]]; then
    echo "empty veraPDF image reference: $image_file" >&2
    exit 2
fi

if [[ "$#" -eq 0 ]]; then
    echo "usage: $0 [--version | <verapdf arguments> <pdf>]" >&2
    exit 2
fi

if [[ "$#" -eq 1 && "$1" == "--version" ]]; then
    exec docker run --rm --user "$(id -u):$(id -g)" "$image" --version
fi

last_argument=""
for argument in "$@"; do
    last_argument="$argument"
done

if [[ ! -f "$last_argument" ]]; then
    echo "veraPDF wrapper expected a PDF file as the final argument: $last_argument" >&2
    exit 2
fi

host_directory="$(cd "$(dirname "$last_argument")" && pwd)"
file_name="$(basename "$last_argument")"
container_path="/data/$file_name"

docker_arguments=()
position=0
for argument in "$@"; do
    position=$((position + 1))
    if [[ "$position" -eq "$#" ]]; then
        docker_arguments+=("$container_path")
    else
        docker_arguments+=("$argument")
    fi
done

exec docker run --rm \
    --user "$(id -u):$(id -g)" \
    --volume "$host_directory:/data:ro" \
    "$image" \
    "${docker_arguments[@]}"
