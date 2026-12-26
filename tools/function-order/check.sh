#!/bin/sh
# check.sh <program>
# Fails unless the functions of functions.txt lie next to each other in a finished program. It only looks at the
# program, not at what the build says. A stripped one has no names, its .debug file has them with the same addresses.
set -eu
export LC_ALL=C
here=$(dirname "$0")
temporary=$(mktemp -d)
trap 'rm -r "$temporary"' EXIT

nm -S -t d --defined-only "$1" | awk '$3 ~ /^[tTwW]$/ && $2 > 0 { print $1 "\t" $2 "\t" $4 }' | sort -n >"$temporary/symbols"
# As in ordering-cc.sh
cut -f3 "$temporary/symbols" | sed -E 's/\.llvm\.[0-9]+$//' | c++filt |
    sed -E 's/::h[0-9a-f]{16}$//; s/\[[0-9a-f]{1,16}\]//g' >"$temporary/names"

# C and assembler are left out, as many functions of assembler are one piece for the linker
paste "$temporary/symbols" "$temporary/names" | awk -F'\t' -v list="$here/functions.txt" '
    BEGIN { while ((getline name < list) > 0) if (name !~ /^#/ && name ~ /:/) { listed[name]; all++ } }
    $3 ~ /^_R/ { v0++ }
    $3 ~ /^_ZN.*17h[0-9a-f]+E/ { old++ }
    $4 in listed {
        if (!($4 in seen)) { seen[$4]; found++ }
        # The next one begins at a multiple of 16, or of 64 in some objects
        if (count++ && $1 <= end + 64) together++
        if ($1 + $2 > end) end = $1 + $2
    }
    END {
        printf "%d of %d functions of the list are in the program, %d%% lie next to another one\n",
            found, all, (count > 1) ? 100 * together / (count - 1) : 0
        if (!all) problem = "there is no list"
        else if (!NR) problem = "it has no names, take its .debug file"
        else if (old > v0) problem = "it was built without v0 names, so not by build.sh"
        else if (found * 2 < all) problem = "most of the list is not in it, record it again"
        else if (together < 0.9 * (count - 1)) problem = "the linker did not use the list"
        if (problem) { print "The functions are not in order: " problem; exit 1 }
    }
'
