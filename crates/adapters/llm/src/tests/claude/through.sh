#!/bin/sh
# The real `claude`, but it asks our small server and not the service. Started through a link, like `fake.sh`.
here=$(dirname "$0")
ANTHROPIC_BASE_URL=$(cat "$here/address")
export ANTHROPIC_BASE_URL
exec "$(cat "$here/real")" "$@"
