#!/bin/sh
# Saves a copy of a school's database, checks that it can be read, and deletes copies older than KEEP_DAYS.
#
#   DATABASE_URL='postgres://...' sh infra/backup.sh /path/to/backups
#
# Needs pg_dump of the same major version as the database server, or a newer one.
set -eu
umask 077

dir=${1:?Give the folder for the backups}
: "${DATABASE_URL:?Set DATABASE_URL to the database to back up}"
keep=${KEEP_DAYS:-30}

mkdir -p "$dir"
file="$dir/sis-$(date +%Y%m%d-%H%M%S).dump"
trap 'rm -f "$file.part"' EXIT
pg_dump --format=custom --no-owner --no-privileges --file="$file.part" "$DATABASE_URL"
pg_restore --list "$file.part" >/dev/null
mv "$file.part" "$file"
# Only after a good copy exists.
find "$dir" -maxdepth 1 -name 'sis-*.dump' -mtime +"$keep" -exec rm -f {} +
echo "Saved $file ($(du -h "$file" | cut -f1))"
