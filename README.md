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
2. A **countdown** starts (10 seconds unless you change it).
3. If it was you, type your password and it carries on.
4. If not, the **alarm** goes off.

```
Something touched your bait!
  file:       /home/me/passwords.txt
  program:    cat /home/me/passwords.txt (process 4242)
  started by: bash
  It's frozen. Was this you?

    7 seconds left. Type your password:
```

## What it does

- **Catches a program the moment it opens a fake file**, before it reads anything
- **Shows you who did it:** which file, which program, and what started it
- **Password countdown**, from 3 to 120 seconds
- **10 kinds of fake file** (below), as many or as few as you like
- **You choose where they go:** their usual places, hidden in random places with
  random names, or exactly where you say
- **Four severity levels** for when time runs out (below)
- **Kills the script** behind the theft, not just the one command
- **Cuts off SSH intruders**, including anything they left running
- **Discord alerts** to your phone or computer
- **Starts at boot** and stays out of the way: a window only pops up when a bait
  is touched

## The fake files

| Pretends to be | Usual place (in your home folder) |
|---|---|
| A password list | `passwords.txt` |
| An SSH key | `.ssh/id_rsa_backup` |
| Amazon cloud keys | `.aws/credentials.bak` |
| Bank details | `Documents/bank_details.txt` |
| A crypto wallet recovery phrase | `Documents/wallet_recovery_phrase.txt` |
| Two-step login backup codes | `Documents/2fa_backup_codes.txt` |
| A developer's secrets file | `.env.backup` |
| A saved Git password | `.git-credentials.bak` |
| A server cluster login | `.kube/config.bak` |
| A VPN login | `Documents/vpn_login.txt` |

Everything in them is made up, and Laocoon never overwrites a file of yours.

## Severity levels

| Level | If time runs out |
|---|---|
| 1, low | The program is frozen |
| 2, medium | The program is killed |
| 3, high | The program and the script that ran it are killed |
| 4, maximum | All that, and if they got in over SSH, their whole connection is killed |

## Install

```sh
wget -qO- https://raw.githubusercontent.com/bora-builds/laocoon/main/install.sh | sh
```

```sh
sudo laocoon setup
```

```sh
sudo laocoon autostart on
```

More detail in [INSTALL.md](INSTALL.md).

## Discord alerts

In Discord, open a channel's settings, go to **Integrations → Webhooks**, make a
webhook and copy its link. Paste it when `sudo laocoon setup` asks. Keep the link
private: anyone who has it can post in your channel.

## Commands

| Command | What it does |
|---|---|
| `sudo laocoon setup` | Choose your password and settings |
| `sudo laocoon watch` | Guard in this terminal window |
| `sudo laocoon autostart on` / `off` | Guard in the background from boot |
| `sudo laocoon baits` | Change how many fake files there are, and where |
| `sudo laocoon list` | Show where the fake files are |
| `sudo laocoon severity` | Change what happens when time runs out |
| `sudo laocoon release` | Unfreeze everything that got caught |
| `sudo laocoon uninstall` | Remove the fake files and settings |

## How it works

| Part | What it does | File |
|---|---|---|
| Baits | Makes the fake files, without ever overwriting a real one | `src/baits.rs` |
| Watching | Uses **fanotify**, so the kernel pauses a program while it's opening a bait | `src/watch.rs` |
| Freezing | Uses **cgroups**, so only root can unfreeze it | `src/freeze.rs` |
| Countdown | Waits for your password with a time limit | `src/terminal.rs` |
| Pop-up | The background trap asks a desktop helper to open a window, and checks what's typed in it | `src/popup.rs` |
| Startup | A **systemd** service | `src/autostart.rs` |
| Password | Only an **Argon2 hash** is saved, never the password | `src/password.rs` |
| Alarm | Terminal message and Discord | `src/alert.rs` |

Every change is tested on a real Linux machine by GitHub Actions, including a
pretend intruder logging in over SSH and getting thrown off
(`tests/end_to_end.sh`).

## What it can't do

I'd rather be honest about this:

- It only catches programs that open the fake files. One that goes straight for
  your real files gets past it.
- It only freezes the program that opened the file. It can kill the script that
  ran it and cut an SSH connection, but it doesn't stop someone logging in again.
- Malware that already has root can just turn it off.
- Malware on your own desktop could try to imitate the pop-up to steal your
  Laocoon password.
- Things like backup tools or file search might set it off.

It's a learning project, not a replacement for real security software.

## Ideas for later

- Block the program's internet too
- Let you mark programs you trust

## Credits

The idea comes from [A Better Antivirus](https://github.com/vulnix0x4/a-better-antivirus)
by vulnix0x4, which does this properly and does far more. I wanted to build a
small version in Rust to understand how it works. I used AI (Claude) to help me
write it.
