#!/usr/bin/env bash
set -euo pipefail

gateway=https://aureka-github-auth.feri-prasetio.workers.dev
frontend=https://feriprasetio.github.io

check_route() {
  local path="$1" method="$2" requested_headers="$3" response status
  if ! response="$(curl --silent --show-error --max-time 15 --output /dev/null \
    --dump-header - --write-out '%{http_code}' --request OPTIONS \
    --header "Origin: $frontend" --header "Access-Control-Request-Method: $method" \
    --header "Access-Control-Request-Headers: $requested_headers" "$gateway$path")"; then
    echo "GitHub Pages gateway request failed for $path" >&2
    return 1
  fi
  status="${response##*$'\n'}"
  if [[ "$status" != 204 ]] ||
    ! tr -d '\r' <<< "$response" | grep -Fxiq "Access-Control-Allow-Origin: $frontend" ||
    ! tr -d '\r' <<< "$response" | grep -Fxiq "Access-Control-Allow-Methods: $method"; then
    echo "GitHub Pages gateway preflight failed for $path (HTTP $status)" >&2
    return 1
  fi
}

check_route /api/v1/managed/supabase-login POST content-type
check_route /api/v1/managed/active GET authorization
check_route /api/v1/managed/logout POST authorization
check_route /api/v1/quality/read-bundle POST authorization,content-type
