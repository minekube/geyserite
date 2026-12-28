#!/bin/bash
# What the scenarios of tests/live start as the proxy, in the container of the Paper server and with its config:
#   PROXY="/program and its arguments" [VIA="<port of Paper>:<port of ViaProxy>"] proxy.sh --config <config.yml>
# They wait for lines of its log, so these must not have colors.
[ -z "$VIA" ] || sed -i "s/^  port: ${VIA%:*}\$/  port: ${VIA#*:}/" "$2"
# Whether there is a newer version is a question to somebody outside, whose answer has nothing to do with the scenarios
echo "notify-on-new-bedrock-update: false" >> "$2"
# It keeps this process, as the scenarios stop it with a signal
exec $PROXY "$@" > >(exec sed -u 's/\x1b\[[0-9;]*m//g') 2>&1
