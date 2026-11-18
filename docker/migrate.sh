#!/bin/sh
# migrate [psqldef args, e.g. --dry-run]: needs POSTGRES_PASSWORD; DB_HOST/DB_PORT/DB_USER/DB_NAME optional
set -eu
cmd=${1:-migrate}
[ $# -gt 0 ] && shift
case "$cmd" in
  migrate)
    PGPASSWORD="$POSTGRES_PASSWORD" exec psqldef \
      -U "${DB_USER:-postgres}" -h "${DB_HOST:-database}" -p "${DB_PORT:-5432}" \
      "$@" "${DB_NAME:-soliloquio}" < schema.sql
    ;;
  *) echo "usage: migrate.sh migrate [psqldef args]" >&2; exit 2 ;;
esac
