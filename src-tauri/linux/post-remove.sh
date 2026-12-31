#!/bin/sh
# Runs after the Debian package is removed or purged.
# Deletes AltHive data for every user so a new install starts at vault setup.
case "$1" in
  remove|purge)
    for home in /home/* /root; do
      [ -d "$home" ] || continue
      rm -rf "$home/.config/althive" \
        "$home/.local/share/althive" \
        "$home/.cache/althive"
    done
    ;;
esac
exit 0
