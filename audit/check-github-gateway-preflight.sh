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
check_route /api/v1/quality/catalog POST authorization
if [[ ${1:-connected} == staff ]]; then
  check_route /api/v1/managed/supabase-signup POST content-type
  for action in supabase-login supabase-signup; do
    status="$(curl -sS --max-time 20 -o /dev/null -w '%{http_code}' -H "Origin: $frontend" -H 'Content-Type: application/json' --data '{}' "$gateway/api/v1/managed/$action")"
    [[ "$status" == 400 ]] || { echo "$action validation returned $status" >&2; exit 1; }
  done
else
  check_route /api/v1/quality/read-bundle POST authorization,content-type
fi

# A randomly generated token is not issued by the application. Exercise the
# backend denial path without signing in or mutating data.
token="$(python3 -c 'import secrets; print(secrets.token_hex(32))')"
check_read_denial() {
  local path="$1" expected_status="$2" expected_error="$3" response status body
  shift 3
  if ! response="$(curl --silent --show-error --max-time 20 \
    --write-out '\n%{http_code}' --header "Origin: $frontend" \
    --header "Authorization: Bearer $token" "$@" "$gateway$path")"; then
    echo "GitHub Pages gateway read probe failed for $path" >&2
    return 1
  fi
  status="${response##*$'\n'}"
  body="${response%$'\n'*}"
  if [[ "$status" != "$expected_status" ]] ||
    ! python3 -c 'import json, sys; sys.exit(json.load(sys.stdin).get("error") != sys.argv[1])' \
      "$expected_error" <<< "$body" 2>/dev/null; then
    echo "GitHub Pages gateway returned an unexpected read denial for $path (HTTP $status)" >&2
    return 1
  fi
}

check_read_denial /api/v1/managed/active 401 unauthorized
check_read_denial /api/v1/quality/catalog 401 unauthorized --request POST
if [[ ${1:-connected} == staff ]]; then
  check_read_denial /api/v1/quality/read-bundle 403 origin_or_request_not_allowed --header 'Content-Type: application/json' --data '{}'
  exit 0
fi
check_read_denial /api/v1/quality/read-bundle 403 forbidden \
  --header 'Content-Type: application/json' \
  --data '{"room_id":1,"year":2027,"limit":1,"after":null}'
