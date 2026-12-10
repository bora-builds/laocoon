# How to install Laocoon

You need a Linux computer or virtual machine. Ubuntu 22.04 or newer is a good choice.

## 1. Get the code

```sh
sudo apt update
sudo apt install -y git gh
gh auth login
gh repo clone bora-builds/laocoon
cd laocoon
```

(`gh auth login` is only needed while the project is private.)

## 2. Install it

```sh
sh install.sh
```

The first time takes a few minutes, because it installs Rust.

## 3. Set it up

```sh
sudo laocoon setup
```

It asks you four things: a password, how long the countdown is, what to do when
time runs out, and (if you want) a Discord webhook.

## 4. Start the trap

```sh
sudo laocoon watch
```

Leave this window open.

## 5. Try to steal something

Open a **second** terminal and run:

```sh
cat ~/passwords.txt
```

The second terminal freezes, and the first one starts counting down.

- Type your password in the **first** window: the file opens.
- Wait, or type it wrong: **ALARM**.

You can also run the pretend stealer, which goes after all the fake files:

```sh
sh demo/fake_stealer.sh
```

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
