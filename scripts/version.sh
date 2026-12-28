#!/usr/bin/env bash
# La versión del programa, de Cargo.toml.
sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' "$(dirname "$0")/../Cargo.toml"
