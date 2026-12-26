#!/bin/sh
# check.sh <program>
# Fails unless the functions of functions.txt lie next to each other in a finished program. It only looks at the
# program, not at what the build says. A stripped one has no names, its .debug file has them with the same addresses.
# Names that are missing only give a warning, as a release should not have to wait for a new list.
set -eu
export LC_ALL=C
here=$(dirname "$0")
say() { if [ "${GITHUB_ACTIONS:-}" = true ]; then echo "::$1::$2"; else echo "$1: $2" >&2; fi; }
fail() { say error "$1"; exit 1; }

for tool in nm c++filt; do
    command -v "$tool" >/dev/null || fail "$tool is missing, it is in binutils"
done
[ -r "$1" ] || fail "there is no $1"
[ -s "$here/functions.txt" ] || fail "tools/function-order/functions.txt is empty or missing"

temporary=$(mktemp -d)
trap 'rm -r "$temporary"' EXIT
nm -S -t d --defined-only "$1" >"$temporary/all"
awk '$3 ~ /^[tTwW]$/ && $2 > 0 { print $1 "\t" $2 "\t" $4 }' "$temporary/all" | sort -n >"$temporary/symbols"
[ -s "$temporary/symbols" ] || fail "$1 has no names of functions, take its .debug file"
# As in ordering-cc.sh
cut -f3 "$temporary/symbols" | sed -E 's/\.llvm\.[0-9]+$//' | c++filt |
    sed -E 's/::h[0-9a-f]{16}$//; s/\[[0-9a-f]{1,16}\]//g' >"$temporary/names"

# C and assembler are left out, as many functions of assembler are one piece for the linker
paste "$temporary/symbols" "$temporary/names" | awk -F'\t' -v list="$here/functions.txt" '
    BEGIN { while ((getline name < list) > 0) if (name !~ /^#/ && name ~ /:/ && !(name in listed)) { listed[name]; all++ } }
    $3 ~ /^_R/ { typed++ }
    $3 ~ /^_ZN.*17h[0-9a-f]+E/ { untyped++ }
    $4 in listed {
        if (!($4 in seen)) { seen[$4]; found++ }
        # The next one begins at a multiple of 16, or of 64 in some objects
        if (count++ && $1 <= end + 64) together++
        if ($1 + $2 > end) end = $1 + $2
    }
    END { print found + 0, all + 0, (count > 1) ? int(100 * together / (count - 1)) : 0, (untyped > typed) ? "untyped" : "typed" }
' >"$temporary/result"
read -r found all together names <"$temporary/result"
echo "$found of $all functions of the list are in the program, $together% lie next to another one"

[ "$names" = typed ] || fail "The functions are not in order: the program was not built by tools/function-order/build.sh, as its names have no types"
[ "$found" -gt 1 ] || fail "The functions are not in order: none of the list is in the program, make a new one as in tools/function-order/README.md"
[ "$together" -ge 90 ] || fail "The functions are not in order: the linker did not use the list, the line \"Order of the functions\" of the build tells why"
[ $((found * 3)) -ge $((all * 2)) ] ||
    say warning "Less than two thirds of tools/function-order/functions.txt are in the program, make a new list as in the README there"
