# How to install Laocoon

You need a Linux computer or virtual machine. Ubuntu 22.04 or newer is a good choice.

## 1. Install it

Open a terminal and paste this:

```sh
wget -qO- https://raw.githubusercontent.com/bora-builds/laocoon/main/install.sh | sh
```

The first time takes a few minutes, because it installs Rust.

## 2. Set it up

```sh
sudo laocoon setup
```

It asks you for:

1. A password
2. How long the countdown is
3. What to do when time runs out
4. A Discord webhook (optional)
5. How to choose the fake files:
   - **random**, in their usual places
   - **hidden**: random files, random folders, random names
   - **advanced**: you choose which ones and where they go

## 3. Start the trap

```sh
sudo laocoon watch
```

Leave this window open.

## 4. Try to steal something

Open a **second** terminal. See where your baits are:

```sh
sudo laocoon list
```

Then open one of them with `cat`, for example:

```sh
cat ~/passwords.txt
```

The second terminal freezes, and the first one starts counting down.

- Type your password in the **first** window: the file opens.
- Wait, or type it wrong: **ALARM**.

## Start it automatically

```sh
sudo laocoon autostart on
```

Then log out and back in once. From now on Laocoon starts with the computer and
you don't see anything, until a bait is touched: then a window pops up asking
for your password.

To stop it starting by itself: `sudo laocoon autostart off`.

## How severe should it be?

Setup asks this, and you can change it later:

```sh
sudo laocoon severity
```

| Level | If time runs out |
|---|---|
| 1, low | The program is frozen |
| 2, medium | The program is killed |
| 3, high | The program and the script that ran it are killed |
| 4, maximum | All that, and if they got in over SSH, their whole connection is killed |

Level 4 never logs you out of the computer you're sitting at.

## Changing the fake files

```sh
sudo laocoon baits
```

Ask for fewer and it removes random ones. Ask for more and it adds random ones.
Restart `sudo laocoon watch` afterwards.

## If something is stuck

This unfreezes everything:

```sh
sudo laocoon release
```

## Removing it

```sh
sudo laocoon uninstall
sudo rm /usr/local/bin/laocoon
```
