# Laocoon

**A trap for password stealers on Linux.**

Laocoon was the Trojan priest who warned everyone not to trust the wooden horse.
Nobody listened. This program is meant to be a bit harder to ignore.

## The idea

A lot of malware just goes looking through your files for passwords and keys.
So I leave some fake ones lying around. You never open them, so if something
does, it's probably up to no good.

When that happens:

1. The program is **frozen** before it can read anything.
2. A **10 second countdown** starts.
3. If it was you, type your password and it carries on.
4. If not, the **alarm** goes off (and can message you on Discord).

You choose how severe it is: freeze the program, kill it, kill it and the
script that ran it, or do all that and cut off anyone who got in over SSH.

```
Something touched your bait!
  file:       /home/me/passwords.txt
  program:    cat /home/me/passwords.txt (process 4242)
  started by: bash
  It's frozen. Was this you?

    7 seconds left. Type your password:
```

## Install

```sh
wget -qO- https://raw.githubusercontent.com/bora-builds/laocoon/main/install.sh | sh
```

```sh
sudo laocoon setup
```

More detail in [INSTALL.md](INSTALL.md).

## The baits

There are 10 kinds: passwords, SSH key, cloud keys, bank details, crypto wallet,
login backup codes and more. You choose how many you want, and whether they go
in their usual places, get hidden in random places with random names, or go
exactly where you say.

## How it works

| Part | What it does | File |
|---|---|---|
| Baits | Makes the fake files, without ever overwriting a real one | `src/baits.rs` |
| Watching | Uses **fanotify**, so the kernel pauses a program while it's opening a bait | `src/watch.rs` |
| Freezing | Uses **cgroups**, so only root can unfreeze it | `src/freeze.rs` |
| Countdown | Waits for your password with a time limit | `src/terminal.rs` |
| Password | Only an **Argon2 hash** is saved, never the password | `src/password.rs` |
| Alarm | Terminal message and Discord | `src/alert.rs` |

## What it can't do

I'd rather be honest about this:

- It only catches programs that open the fake files. One that goes straight for
  your real files gets past it.
- It only freezes the program that opened the file. It can kill the script that
  ran it, but not other kinds of program further up.
- Malware that already has root can just turn it off.
- It only guards while `laocoon watch` is running.
- Things like backup tools or file search might set it off.

It's a learning project, not a replacement for real security software.

## Ideas for later

- Run in the background and show a pop-up instead of needing a terminal
- Block the program's internet too
- Let you mark programs you trust

## Credits

The idea comes from [A Better Antivirus](https://github.com/vulnix0x4/a-better-antivirus)
by vulnix0x4, which does this properly and does far more. I wanted to build a
small version in Rust to understand how it works. I used AI (Claude) to help me
write it.
