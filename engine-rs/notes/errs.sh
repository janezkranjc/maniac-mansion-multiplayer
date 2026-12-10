#!/bin/sh
# Summarise compile errors: one line each.
cargo check 2>&1 | awk '/^error/{e=$0; getline; loc=$0; print e " @" loc}' | sed 's/ *--> / /' | cut -c1-${1:-230}
