#!/bin/sh
# Links the release so that the functions that run lie next to each other. Without it they are scattered over the whole
# program, and the system loads far more around each of them than it needs. Under a memory limit that counts.
#
# rustc calls this instead of `cc`, build.sh tells it to. It takes it for a compiler that links, because the name ends
# with `-cc`. The names in functions.txt have no hashes, which change with every build. One that isn't in the program
# anymore does nothing, and if something here doesn't work, the program is linked in the usual order. What happened is
# written next to the program.
here=$(dirname "$0")
cc=${ORDERING_CC:-cc}
export LC_ALL=C

output='' last=''
for argument; do
    [ "$last" = -o ] && output=$argument
    last=$argument
done
# Build scripts, macros and tests are not worth it
case ${output##*/} in
geyserite | geyserite-*) ;;
*) exec "$cc" "$@" ;;
esac
order=$output.order report=$output.function-order

# The names in the objects, each with its readable form. As in functions.ts. Without LTO most of them are in the
# libraries of the other crates.
symbols() {
    for argument; do
        case $argument in *.o | *.rlib) nm --defined-only --format=posix "$argument" ;; esac
    done | cut -d' ' -f1 | sort -u >"$order.symbols"
    sed -E 's/\.llvm\.[0-9]+$//' "$order.symbols" | c++filt | sed -E 's/::h[0-9a-f]{16}$//; s/\[[0-9a-f]{1,16}\]//g' |
        paste "$order.symbols" -
}

# In the order of the list. C and assembler have no hashes, so their names are taken as they are. Fails if no other
# name was found.
make_order() {
    symbols "$@" | awk -F'\t' -v counts="$order.counts" '
        NR == FNR { names[$2] = names[$2] $1 "\n"; next }
        /^#/ || !NF { next }
        { all++ }
        $0 in names { printf "%s", names[$0]; found++; next }
        !/:/ { print; other++ }
        END { printf "%d of %d names were found, %d more may be C or assembler\n", found, all, other > counts; exit !found }
    ' - "$here/functions.txt" >"$order"
}

link_in_order() {
    [ -s "$here/functions.txt" ] || { reason="there is no list"; return 1; }
    make_order "$@" || { reason="none of the names was found"; return 1; }
    # Only lld can do it. Where it isn't the default, rustc brings its own.
    case " $* " in *fuse-ld=lld*) ;; *)
        rustc=${RUSTC:-rustc}
        host=$("$rustc" -vV | sed -n 's/^host: //p')
        set -- "$@" -fuse-ld=lld "-B$("$rustc" --print sysroot)/lib/rustlib/$host/bin/gcc-ld"
        ;;
    esac
    "$cc" "$@" -Xlinker "--symbol-ordering-file=$order" -Xlinker --no-warn-symbol-ordering ||
        { reason="the linker failed with it"; return 1; }
}

if link_in_order "$@"; then
    echo "used: $(cat "$order.counts")" >"$report"
    status=0
else
    "$cc" "$@"
    status=$?
    echo "not used: $reason" >"$report"
fi
rm -f "$order" "$order.symbols" "$order.counts"
exit $status
