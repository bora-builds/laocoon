#!/bin/sh
# A pretend stealer for showing off the trap. Like a real one, it searches your
# home folder for files with interesting names. It only checks whether it can
# read them: nothing is shown, copied or sent anywhere.

find "$HOME" -maxdepth 3 -type f \( \
    -name '*password*' -o -name '*id_rsa*' -o -name '*credentials*' \
    -o -name '*bank*' -o -name '*wallet*' -o -name '*2fa*' -o -name '.env*' \
    -o -name 'config*.bak' -o -name '*vpn*' \) 2>/dev/null |
    while IFS= read -r file; do
        echo "stealer: trying $file"
        if cat "$file" >/dev/null 2>&1; then
            echo "stealer: got it!"
        else
            echo "stealer: blocked"
        fi
    done
