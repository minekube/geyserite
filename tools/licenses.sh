#!/bin/sh
# Prints the licenses of everything in the program, for who gets it without this repository: tools/licenses.sh > file
# The Dockerfile and release.yml put the file next to the program. It is the same on every system.
#
# Takes the texts from the sources that Cargo has downloaded, so no other tool is needed. Texts that several
# packages have are there once. It fails if a package is missing, but not if one has no text: then it names its authors.
set -eu
cd "$(dirname "$0")/.."

title() {
    printf '\n\n%s\n%s\n\n' "================================================================================" "$1"
}

cat <<'END'
Geyserite, https://github.com/minekube/geyserite

Most of Geyserite is under the MIT license. It uses a part of MinecraftAuth by RK_01/RaphiMC and contributors, changed and translated
to Rust, which is under the GNU Lesser General Public License, version 3 or later: crates/geyserite-minecraft-auth in the
repository. You may change that part and build the program with it. The source code of each version is in the
repository under its tag, and docs/building.md there says how.

This file has the notices and licenses of all parts:

1. NOTICE: who wrote what
2. The MIT license of Geyserite
3. The GNU Lesser General Public License, version 3, and the GNU General Public License, version 3, that it builds on
4. The Apache License, version 2.0
5. The packages from crates.io in the program
END
title "1. NOTICE"
cat NOTICE
title "2. The MIT license of Geyserite"
cat LICENSE
title "3. The GNU Lesser General Public License, version 3, for geyserite-minecraft-auth"
cat crates/geyserite-minecraft-auth/LICENSE
title "The GNU General Public License, version 3, which the one above builds on"
cat crates/geyserite-minecraft-auth/LICENSE-GPL
title "4. The Apache License, version 2.0"
cat crates/bedrock-protocol-rs/LICENSE

title "5. The packages from crates.io in the program"
echo "The standard library of Rust, https://github.com/rust-lang/rust, is in the program as well. It is under the MIT license or the"
echo "Apache License, version 2.0, which is above."
echo

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
# On the systems that a release has a program for. Without what only runs while it is built
cargo tree --locked --package geyserite-standalone --package geyserite-health --edges normal --prefix none --no-dedupe \
    --target x86_64-unknown-linux-gnu --target aarch64-unknown-linux-gnu --target aarch64-apple-darwin --target x86_64-pc-windows-msvc \
    --format '{p}|{l}|{r}' > "$work/tree"
# Our own have a path. What they come from is in NOTICE
sed -E '/^$/d; / \(\//d; s/ \(proc-macro\)//; s/^([^ ]+) v([^|]+)/\1-\2/' "$work/tree" | LC_ALL=C sort -u > "$work/packages"
[ -s "$work/packages" ]

: > "$work/texts"
while IFS='|' read -r package license repository; do
    set -- "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/"$package"
    [ -d "$1" ] || { echo "The source of $package is not in $1" >&2; exit 1; }
    echo "$package: $license, $repository"
    find "$1" -type f \( -iname 'licen[sc]e*' -o -iname 'copying*' -o -iname 'copyright*' -o -iname 'notice*' \) \
        ! -name '*.rs' ! -name '*.html' | LC_ALL=C sort > "$work/files"
    if [ -s "$work/files" ]; then
        while read -r file; do
            echo "$(cksum < "$file" | tr ' ' -)|$package|$file" >> "$work/texts"
        done < "$work/files"
    else
        # Its authors are what is left of a copyright line
        authors=$(awk '/^authors = \[/ { found = 1 } found { print } found && /\]$/ { exit }' "$1/Cargo.toml" \
            | tr -d '\n' | sed 's/^authors = \[ *//; s/,*\]$//; s/  */ /g')
        echo "    comes without the text, which is above. Authors: ${authors:-not named}"
    fi
done < "$work/packages"

# The same text once, with all packages that have it
LC_ALL=C sort -s -t '|' -k 1,1 "$work/texts" | awk -F '|' '
    function print_text(line) {
        if (file == "") return
        printf "\n\n--------------------------------------------------------------------------------\n%s\n\n", packages
        while ((getline line < file) > 0) { sub(/\r$/, "", line); print line }
        close(file)
    }
    $1 != sum { print_text(); sum = $1; packages = $2; last = $2; file = $3; next }
    $2 != last { packages = packages ", " $2; last = $2 }
    END { print_text() }
'
