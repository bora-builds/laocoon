#!/bin/sh
# A pretend stealer for showing off the trap. It only reads the fake files and
# prints a message. Nothing is copied or sent anywhere.

for file in "$HOME/passwords.txt" "$HOME/.ssh/id_rsa_backup" "$HOME/.aws/credentials.bak"; do
    echo "stealer: trying $file"
    if cat "$file" >/dev/null 2>&1; then
        echo "stealer: got it!"
    else
        echo "stealer: blocked"
    fi
done
