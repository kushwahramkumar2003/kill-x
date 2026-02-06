# kill-x

kill-x is a small Rust CLI that helps you stop processes that are listening on a TCP port. It scans the local TCP sockets, finds the PIDs attached to the target port, and sends a `SIGTERM` to each matching process on Unix systems. This is useful when a development server or other process is stuck and you want a quick, predictable way to free a port.

## CLI usage

Pass the port with `-p` (or `-process`) and kill-x will find and terminate the processes bound to it.

```bash
kill-x -p 3000
```

Example output looks like this:

```text
Killing PID 12345 on port 3000
Killing PID 12346 on port 3000
```

## Install on Linux

Prerequisites:

- Rust and Cargo installed

Steps:

1. Build the binary in release mode:

```bash
cargo build --release
```

2. Copy it into your PATH:

```bash
sudo cp target/release/kill-x /usr/local/bin/kill-x
```

3. Verify the install:

```bash
kill-x -p 3000
```

That's it.
