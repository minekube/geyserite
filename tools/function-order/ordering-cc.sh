#!/bin/sh
# Links the release so that the functions that run lie next to each other. Without it they are scattered over the whole
# program, and the system loads far more around each of them than it needs. Under a memory limit that counts.
#
# rustc calls this instead of `cc`, if the environment says so (`AARCH64` in the same way). It takes the name for the
# one of a compiler that links, because it ends with `-cc`:
#
#   RUSTFLAGS="-C symbol-mangling-version=v0" \
#   CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=$PWD/tools/function-order/ordering-cc.sh cargo build --release ...
#
# `v0` puts the types into the names. Otherwise one name stands for all copies of a generic function.
#
# The names are in functions.txt, without the hashes that change with every build. A name that isn't in the program
# anymore does nothing. If something here doesn't work, the program is linked in the usual order.
here=$(dirname "$0")

output= last=
for argument; do
    [ "$last" = -o ] && output=$argument
    last=$argument
done
# Build scripts, macros and tests are not worth it
case ${output##*/} in
geyserite | geyserite-*) ;;
*) exec cc "$@" ;;
esac

order=$output.order
symbols() { # the names in the objects, each with its readable form but without hashes
    for argument; do
        case $argument in *.o) nm --defined-only --format=posix "$argument" ;; esac
    done | cut -d' ' -f1 | sort -u >"$order.symbols"
    c++filt <"$order.symbols" | sed -E 's/::h[0-9a-f]{16}$//; s/\[[0-9a-f]{1,16}\]//g' | paste "$order.symbols" -
}
# In the order of the list. C and assembler have no hashes, so their names are taken as they are.
# How many names were found is written next to the program.
make_order() {
    symbols "$@" | awk -F'\t' -v report="$output.function-order" '
        NR == FNR { names[$2] = names[$2] $1 "\n"; next }
        /^#/ || !NF { next }
        { all++ }
        $0 in names { printf "%s", names[$0]; found++; next }
        !/:/ { print; other++ }
        END { printf "function order: %d of %d names are in the program, %d more are not from Rust\n", found, all, other > report }
    ' - "$here/functions.txt"
}

if [ -s "$here/functions.txt" ] && make_order "$@" >"$order" && [ -s "$order" ]; then
    # Only lld can do it. Where it isn't the default, rustc brings its own.
    lld=
    case " $* " in *fuse-ld=lld*) ;; *)
        lld=$("${RUSTC:-rustc}" --print sysroot)/lib/rustlib/$("${RUSTC:-rustc}" -vV | sed -n 's/^host: //p')/bin/gcc-ld
        lld="-fuse-ld=lld -B$lld"
        ;;
    esac
    # shellcheck disable=SC2086 # two arguments or none
    if cc "$@" $lld "-Wl,--symbol-ordering-file=$order" -Wl,--no-warn-symbol-ordering; then
        rm -f "$order" "$order.symbols"
        exit 0
    fi
    echo "function order: linking with it failed, the usual order is used" >&2
fi
rm -f "$order" "$order.symbols"
exec cc "$@"
