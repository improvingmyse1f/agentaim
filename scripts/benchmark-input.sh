#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
build=$(mktemp -d)
trap 'rm -rf "$build"' EXIT
export CLANG_MODULE_CACHE_PATH="$PWD/.swift-module-cache"
for version in baseline current; do
    flags=(-D CURRENT)
    path=Sources/AgentAimCore/FPSSensitivity.swift
    if [[ $version == baseline ]]; then
        git show "785ef9b:$path" > "$build/FPSSensitivity.swift"
        path="$build/FPSSensitivity.swift"
        flags=(-D BASELINE)
    fi
    swiftc -O -parse-as-library -emit-module -emit-object -module-name AgentAimCore "$path" -o "$build/core.o" -emit-module-path "$build/AgentAimCore.swiftmodule"
    swiftc -O "${flags[@]}" -I "$build" scripts/benchmark-input.swift "$build/core.o" -o "$build/bench"
    echo "$version"
    "$build/bench"
done
