#!/bin/sh
# check.sh [--names] <program>
# Fails unless the functions of functions.txt lie next to each other in a finished program. It only looks at the
# program, not at what the build says. A stripped one has no names, its .debug file has them with the same addresses.
# An old list only gives a warning, as a release should not have to wait for a new one. With --names it only looks for
# that, which also works with a debug build, if its names have types.
set -eu
export LC_ALL=C
here=$(dirname "$0")
order=true
if [ "$1" = --names ]; then order=false; shift; fi
say() {
    if [ "${GITHUB_ACTIONS:-}" = true ]; then
        # Only takes one line, with a sign of its own for the next
        printf '%s\n' "$2" | awk -v kind="$1" 'BEGIN { printf "::%s::", kind } { gsub(/%/, "%25"); printf "%s%s", (NR > 1) ? "%0A" : "", $0 } END { print "" }'
    else
        echo "$1: $2" >&2
    fi
}
fail() { say error "$1"; exit 1; }

for tool in nm c++filt; do
    command -v "$tool" >/dev/null || fail "$tool is missing, it is in binutils"
done
[ -r "$1" ] || fail "there is no $1"
[ -s "$here/functions.txt" ] || fail "tools/function-order/functions.txt is empty or missing"

temporary=$(mktemp -d)
trap 'rm -r "$temporary"' EXIT
nm -S -t d --defined-only "$1" >"$temporary/all" || fail "nm can't read $1"
awk '$3 ~ /^[tTwW]$/ && $2 > 0 { print $1 "\t" $2 "\t" $4 }' "$temporary/all" | sort -n >"$temporary/symbols"
[ -s "$temporary/symbols" ] || fail "$1 has no names of functions, take its .debug file"
# As in ordering-cc.sh
cut -f3 "$temporary/symbols" | sed -E 's/\.llvm\.[0-9]+$//' >"$temporary/mangled"
c++filt <"$temporary/mangled" >"$temporary/readable" || fail "c++filt failed"
sed -E 's/::h[0-9a-f]{16}$//; s/\[[0-9a-f]{1,16}\]//g' "$temporary/readable" >"$temporary/names"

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
echo "$found of $all functions of the list are in the program"
! $order || echo "$together% of them lie next to another one"

[ "$names" = typed ] || fail "The names in the program have no types, so it was not built as in tools/function-order/build.sh"
# It is nearly 100 in order, and about 30 without. A few functions can lie together by chance, or apart because of C
# between them, so then there is only the warning
if $order && [ "$found" -ge 100 ] && [ "$together" -lt 60 ]; then
    fail "The functions are not in order: the linker did not use the list, the line \"Order of the functions\" of the build tells why"
fi
# A third may be missing. A debug build only has three quarters of them when the list is new
if $order; then enough=67; else enough=50; fi
if [ $((found * 100)) -lt $((all * enough)) ]; then
    say warning "Only $found of the $all functions in tools/function-order/functions.txt are in the program. It works, but needs more memory. Record the list again on Linux, tools/function-order/README.md explains it:
$(awk '/^```$/ { code = 0 } code; /^```sh$/ { code = 1 }' "$here/README.md")"
fi
