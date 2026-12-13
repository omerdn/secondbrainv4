#!/usr/bin/env sh
# Runs the client against the real server (T8.2.8): its own empty database in the development
# Postgres, its own port. Needs Docker. Leaves nothing behind.
set -eu
cd "$(dirname "$0")/../.."

database=client_end_to_end
port=18089
user="${POSTGRES_USER:-secondbrain}"
password="${POSTGRES_PASSWORD:-secondbrain}"

docker compose up -d --wait postgres
sql() { docker compose exec -T postgres psql -q -v ON_ERROR_STOP=1 -U "$user" -d postgres -c "$1"; }
sql "DROP DATABASE IF EXISTS $database WITH (FORCE)"
sql "CREATE DATABASE $database"

(cd server && cargo build --locked -p app)
log="$(mktemp)"
# From another folder, so that no `.env` changes the settings: e-mails only go to the log.
(
  cd "$(dirname "$log")"
  exec env -i PATH="$PATH" HOME="$HOME" \
    DATABASE_URL="postgres://$user:$password@127.0.0.1:${POSTGRES_PORT:-5432}/$database" \
    APP_HOST=127.0.0.1 APP_PORT=$port APP_ENV=local EMAIL_DRIVER=log \
    "$OLDPWD/server/target/debug/app"
) >"$log" 2>&1 &
server=$!
finish() {
  status=$?
  kill "$server" 2>/dev/null || true
  wait "$server" 2>/dev/null || true
  sql "DROP DATABASE IF EXISTS $database WITH (FORCE)" || true
  [ "$status" = 0 ] || tail -40 "$log"
  rm -f "$log"
}
trap finish EXIT

tries=0
until curl -fs "http://127.0.0.1:$port/health" >/dev/null; do
  tries=$((tries + 1))
  if [ "$tries" -gt 60 ] || ! kill -0 "$server" 2>/dev/null; then
    echo "the server did not start" >&2
    exit 1
  fi
  sleep 0.5
done

cd client
ROUTUNE_TEST_SERVER="http://127.0.0.1:$port" \
  cargo test --locked -p client-core --features end-to-end --test end_to_end
