# Letting Claude drive the editor

Brickwright can be driven by Claude, Anthropic's AI model, through [Claude Code](https://code.claude.com/docs/en/overview). You ask in words, such as "add an arch 40 microbricks wide and stand a sphere on it", and Claude adds and changes the forms, takes pictures of the view to check its work, and undoes what it got wrong. You watch it happen in the editor's window, and you can carry on by hand at any point.

This page sets that up on Windows, macOS and Linux, step by step. It then explains the secret that keeps the connection private, lists the tools Claude is given, and ends with what to do when Claude cannot connect.

## What you need

- **Brickwright**, from a release or built yourself (see the [README](../README.md)).

- **Claude Code**, installed and signed in. Its [setup page](https://code.claude.com/docs/en/setup) has the install command for each system. Claude Code needs a paid Claude plan or a Console account; the setup page lists which.

- **A terminal**: PowerShell on Windows, Terminal on macOS, or any terminal on Linux. Every command below is typed there.

## How the parts fit together

The Model Context Protocol (MCP) is a standard way for an AI model's program to use the tools of another program. Here the AI model's program is Claude Code, and the other program is Brickwright. Three things happen:

1. You start Brickwright with `--claude`. It opens its window as usual and also starts a small server at `http://127.0.0.1:7878/mcp`. The address 127.0.0.1 always means "this computer", so nothing on the network can reach the server.

2. Claude Code connects to that address. It knows the address because a settings file, which you write once in step 2 below, names it.

3. Every request to the server must carry a secret, a long random password. Brickwright makes the secret the first time it is needed and keeps it in your system's own password store. Claude Code asks for it each time it connects, by running `brickwright --mcp-headers`, which prints it. So you never type, copy or remember the secret.

Why the secret is needed, and where each system keeps it, is explained under [The secret](#the-secret).

## Set it up

### Step 1: find the program's full path, and check that it works

Claude Code runs Brickwright by its full path, so that the program it runs is certainly the one you installed and not another file of the same name. Find that path, then run it with `--mcp-headers` once. That makes the secret and shows that the password store works.

The command prints one line like this, where the 64 letters and digits after `Bearer` are your secret:

```
{"Authorization":"Bearer 9f2c4e...(64 letters and digits in all)"}
```

Don't share that line: anyone who has it can drive the editor while it runs.

#### Windows

The Windows release is a `.zip` file. The program is `brickwright.exe`, in the folder you unzipped it to. To copy its full path, right-click `brickwright.exe` in File Explorer and choose **Copy as path**. If you built Brickwright yourself, the program is `target\release\brickwright.exe` in the source folder.

The commands on this page name the program by a PowerShell variable, `$brickwright`. In PowerShell, set it by pasting the path you copied over `"<the path you copied>"`, quotes and all:

```powershell
$brickwright = "<the path you copied>"
```

The variable lasts until that PowerShell window is closed, so do steps 1 to 3 in one window, or set it again in a new one. Then:

```powershell
& $brickwright --mcp-headers | Out-String
```

The `&` runs the program the variable names. The `| Out-String` makes PowerShell wait for the program and show what it printed. Brickwright is a windowed program, and PowerShell doesn't wait for one unless its output is used.

#### macOS

Open the `.dmg` file and drag Brickwright into Applications. The program inside the app is then at `/Applications/Brickwright.app/Contents/MacOS/brickwright`.

In Terminal:

```sh
/Applications/Brickwright.app/Contents/MacOS/brickwright --mcp-headers
```

If macOS says that Brickwright can't be opened because it is from an unidentified developer, allow it as Apple's page [Open a Mac app from an unknown developer](https://support.apple.com/guide/mac-help/open-a-mac-app-from-an-unknown-developer-mh40616/mac) describes, then run the command again.

#### Linux

The `.deb` package puts the program at `/usr/bin/brickwright`. From the `.tar.gz`, the program is `brickwright` in the folder you unpacked; `realpath brickwright`, typed in that folder, prints its full path.

```sh
/usr/bin/brickwright --mcp-headers
```

If this prints an error that the system's store for secrets could not be used, your computer has no password store running. That is usual in WSL and on servers. Follow [Linux with no password store](#linux-with-no-password-store) in place of steps 2 to 4.

### Step 2: tell Claude Code about the server

Claude Code reads the servers it may connect to from a file named `.mcp.json` in the folder you start it in ([Claude Code's MCP page](https://code.claude.com/docs/en/mcp#mcp-installation-scopes) calls this the project scope). Make a folder for working with Claude, such as `Brickwright-Claude` in your home folder, and write this file in it. The file has three entries for the server:

- `type` says that the server is reached over HTTP, the protocol web pages use.

- `url` is the server's address.

- `headersHelper` is the command Claude Code runs to get the secret ([how Claude Code runs it](https://code.claude.com/docs/en/mcp#use-dynamic-headers-for-custom-authentication)). Claude Code runs it in a shell, so a path with spaces must be in quotes, written `\"` inside this file.

The file holds no secret, only the command that fetches it, so it is safe to share.

#### Windows

In PowerShell, with `$brickwright` set as in step 1:

```powershell
New-Item -ItemType Directory -Force "$HOME\Brickwright-Claude" | Out-Null
$server = [ordered]@{
  type = "http"
  url = "http://127.0.0.1:7878/mcp"
  headersHelper = '"' + ($brickwright -replace '\\', '/') + '" --mcp-headers'
}
$settings = @{ mcpServers = @{ brickwright = $server } } | ConvertTo-Json -Depth 3
[System.IO.File]::WriteAllText("$HOME\Brickwright-Claude\.mcp.json", $settings)
```

The `headersHelper` line puts the program's path in quotes, for a path with spaces, and writes it with forward slashes, which Windows reads the same as backslashes and which no shell takes as a special character. `ConvertTo-Json` writes the file's JSON, quotes and all, and `WriteAllText` writes it as plain UTF-8, which Claude Code reads.

#### macOS

In Terminal:

```sh
mkdir -p ~/Brickwright-Claude
cat > ~/Brickwright-Claude/.mcp.json <<'EOF'
{
  "mcpServers": {
    "brickwright": {
      "type": "http",
      "url": "http://127.0.0.1:7878/mcp",
      "headersHelper": "/Applications/Brickwright.app/Contents/MacOS/brickwright --mcp-headers"
    }
  }
}
EOF
```

Everything between `<<'EOF'` and `EOF` is written to the file as it stands.

#### Linux

In a terminal, with the path from step 1 on the `headersHelper` line:

```sh
mkdir -p ~/Brickwright-Claude
cat > ~/Brickwright-Claude/.mcp.json <<'EOF'
{
  "mcpServers": {
    "brickwright": {
      "type": "http",
      "url": "http://127.0.0.1:7878/mcp",
      "headersHelper": "/usr/bin/brickwright --mcp-headers"
    }
  }
}
EOF
```

#### To use it from every folder

The file above works in its own folder only. To have Claude Code connect to Brickwright wherever you start it, add the server to your user settings instead, with `claude mcp add-json` ([Claude Code's page on it](https://code.claude.com/docs/en/mcp#add-mcp-servers-from-json-configuration)). On macOS and Linux, with your own path:

```sh
claude mcp add-json --scope user brickwright '{"type":"http","url":"http://127.0.0.1:7878/mcp","headersHelper":"/usr/bin/brickwright --mcp-headers"}'
```

On Windows, the quotes inside the path are hard to pass through PowerShell, so write the entry to a file and hand the file to Claude Code. This needs Claude Code 2.1.327 or later (`claude --version` says which you have). In the PowerShell window of step 2, where `$server` is set:

```powershell
[System.IO.File]::WriteAllText("$HOME\brickwright-server.json", ($server | ConvertTo-Json))
Get-Content -Raw "$HOME\brickwright-server.json" | claude mcp add-json --scope user brickwright -
```

`claude mcp remove brickwright` takes it out again.

### Step 3: start Brickwright with the server

The server runs only while Brickwright runs, and only when it was started with `--claude`.

#### Windows

In PowerShell:

```powershell
& $brickwright --claude
```

To start it this way with a double-click, make a shortcut: right-click `brickwright.exe`, choose **Show more options**, then **Create shortcut**. Right-click the new shortcut, choose **Properties**, and add ` --claude` to the end of **Target**, after the closing quote if there is one.

#### macOS

In Terminal:

```sh
/Applications/Brickwright.app/Contents/MacOS/brickwright --claude
```

`open -a Brickwright --args --claude` does the same without keeping Terminal busy, if Brickwright isn't open already.

#### Linux

```sh
brickwright --claude
```

The window opens as usual. When Brickwright is started from a terminal, the terminal shows where the server listens:

```
mcp: http://127.0.0.1:7878/mcp
```

If the server could not start, the terminal shows a line that begins `error: the MCP server was not started` and says why. The window still opens, without the server. [When Claude can't connect](#when-claude-cant-connect) says what to do.

### Step 4: start Claude Code and check the connection

Start Claude Code in the folder of step 2. On Windows, in PowerShell:

```powershell
Set-Location "$HOME\Brickwright-Claude"
claude
```

On macOS and Linux:

```sh
cd ~/Brickwright-Claude
claude
```

The first time, Claude Code asks two questions. Answer yes to both:

1. **Whether you trust the folder.** Claude Code runs the `headersHelper` command of a folder's `.mcp.json` only after you trust that folder ([why](https://code.claude.com/docs/en/mcp#trust-a-folder-before-its-headershelper-runs)), since a downloaded folder could name any command there. Without that trust it connects without the secret, and Brickwright refuses it.

2. **Whether to use the server `brickwright`** that the folder's `.mcp.json` names. Claude Code asks this once for each project server.

Then type `/mcp` at Claude Code's prompt. The list should show `brickwright` as connected. Now ask for something, such as:

```
Add a sphere 32 microbricks across beside the cube, then take a screenshot and tell me what you see.
```

The sphere appears in Brickwright's window. If Claude Code was started before Brickwright, it finds no server; start Brickwright, then type `/mcp`, choose `brickwright` and choose **Reconnect**.

## What Claude can do

These are the tools Brickwright gives Claude. They are declared in [app/mcp/tools.json](../app/mcp/tools.json).

| Tool | What it does |
|---|---|
| `get_workspace` | Gives the grids and forms as a save holds them, which form is selected, and how many bricks they make. |
| `add_form` | Adds a form with its settings, place, quarter turns, flips, colour and material, and gives back its id. With `grid` the form joins that grid, beside the forms already there unless `at` places it. Without `grid` it gets a level grid of its own. A form placed where others stand on its grid is set down on top of them. |
| `update_form` | Changes a form's settings, its place on its grid, its quarter turns, its flips, its colour or its material. `own_grid` moves it onto a grid of its own. `flip` takes true or false for each of the form's own x, y and z. |
| `update_grid` | Moves a grid to any place or turns it to any angle, with every form on it. |
| `remove_form` | Removes a form. |
| `undo`, `redo` | Step back and forward through the changes, as Ctrl+Z and Ctrl+Y do. |
| `screenshot` | Gives a picture of the editor, with the panel or without it. |
| `quit` | Closes the editor. |

Places are in positional units, the game's own unit of place, which is half a microbrick: two positional units make one microbrick. The editor's code calls them cells ([editor.md](editor.md#places-in-half-microbricks)). A form's `at` is three whole numbers, so a form at x 7 stands 3.5 microbricks along its grid. Whole numbers keep a place exact, and an agent never has to round one. A number with a fraction, such as 3.5, is refused, and the form stays where it was. Sizes, the settings such as `width`, are in microbricks, since a brick's sides are whole microbricks. `get_workspace` gives places the same way, as a save holds them. A grid's `at` is in positional units too, but any number: a grid's origin can be moved and turned freely, and the places of the forms on it stay whole numbers relative to it. A grid that is not turned and whose origin is on whole numbers is level, and its bricks go to the game as the world's own; a grid off them goes to the game as a grid of its own, as it does in the panel.

The tools can't save a world, open or write files, or run commands. Every argument is checked against a list of allowed keys before anything changes.

A material is given by its place in the panel's Material list, where 0 is plastic, the usual one. A number past the end of the list is answered with the list. The colour's last two hex digits hold the material's intensity, from `ff` for 0 to `00` for 10.

Each call is one step of undo, and it does everything it was asked or nothing. If one of several settings is wrong, none is changed, and the answer says which was wrong and what it should be.

Some settings can't be built as asked. The editor then builds the nearest that can be and sets the setting to that, as the panel does. A person sees the change in the view, but Claude doesn't, so the answer says what was asked, what was built, and how to get what was asked. For example, a pointed arch is two arcs that meet at a point, and they can't meet lower than half the arch's width. Adding a pointed arch 40 wide and 12 high answers:

```
Added form 2. The setting rise was asked or left as 12 and was built as 20, and now says 20.
A pointed arch is two arcs that meet at a point, and they cannot meet lower than half
the span. A rise lower than that is raised to half the span, rounded up. To have the
rise asked for, make the span at most twice the rise, or choose another kind.
```

The reason for each such setting is written once, as its `limit`, beside its label in [app/languages/en.json](../app/languages/en.json).

## The secret

### Why there is one

The server can be reached only from this computer. But every program on this computer can reach it, not only Claude Code. That includes:

- Programs of other people signed in to the same computer, such as on a shared family PC;

- Programs in WSL, containers and virtual machines, which can often reach the computer's own 127.0.0.1;

- Other programs and browser add-ons you run, such as another app's local server.

Without the secret, any of them could drive the editor while it runs: change and remove your forms, take pictures of your build, and close the editor. With it, none of them can, because none of them can read your password store.

Web pages are kept out by three further checks in [app/src/mcp/mod.rs](../app/src/mcp/mod.rs). A request is refused unless it names this computer as its host, comes from no web page, and is JSON, which a page can't send to another site without asking first.

The secret can't protect against harmful software that already runs as you. Such software can read anything you can, the secret included.

The secret also can't protect against a program that takes the port first. Claude Code sends the secret to whatever answers at the `url` in `.mcp.json`, and it can't tell Brickwright from another program there. If another person signed in to the same computer starts a program on port 7878 while Brickwright is closed, Claude Code sends that program the secret when it connects. The program can then drive Brickwright the next time it runs, until you change the secret. Brickwright can't take a port another program holds, so when this happens its terminal says that the MCP server could not listen on the port because another program holds it. If that program is not a second Brickwright, find and stop it, then change the secret as the next section says.

While Brickwright holds the port, no other program can take it from it. A second program that asks for the same port is refused, even when it asks with the option meant for sharing one: `SO_REUSEADDR` on Windows, `SO_REUSEPORT` on Linux and macOS. Neither system lets a port be shared unless the program holding it agreed to, which Brickwright doesn't. On Windows this was checked by binding the editor's port a second time while it listened, plainly and with `SO_REUSEADDR`: Windows refused both ([Microsoft's page on SO_EXCLUSIVEADDRUSE](https://learn.microsoft.com/en-us/windows/win32/winsock/using-so-reuseaddr-and-so-exclusiveaddruse)).

The server's own limits keep any program that reaches it from stopping it or filling its memory, with the secret or without it ([app/src/mcp/http.rs](../app/src/mcp/http.rs)). A request's first line and headers must fit in 16 KiB, its body must say its length and be at most 1 MiB, and a body the server refuses is never read. The server takes one connection at a time, and a connection has 3 seconds to send its request and 3 seconds to take its answer. A program that keeps opening connections and sending nothing can only make Claude Code's requests wait their turn.

### Where each system keeps it

The secret is 32 random bytes from the system's own random source, written as 64 letters and digits. Brickwright keeps it in the system's own store for secrets, which encrypts it and unlocks it when you sign in ([app/src/mcp/secret.rs](../app/src/mcp/secret.rs)). On every system, `brickwright --mcp-headers` prints it.

To change the secret, remove it from the store. Brickwright makes a new one the next time it is needed. Then close and start Brickwright again, since a running editor keeps the secret it started with, and reconnect Claude Code with `/mcp`. Removing it is also how to clean up after uninstalling Brickwright.

#### Windows

The secret is a generic credential named `mcp.brickwright` in Credential Manager ([Microsoft's page on Credential Manager](https://support.microsoft.com/en-us/windows/credential-manager-in-windows-1b5c916a-6a16-889f-8581-fc16e8165ac0)). To see it there, search for Credential Manager from the taskbar, open it and choose **Windows Credentials**; it is listed under Generic Credentials. Windows encrypts it with your sign-in, so other people signed in to the computer can't read it.

The `cmdkey` command ([its reference](https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/cmdkey)) shows that it is kept, and removes it:

```powershell
cmdkey /list:mcp.brickwright
cmdkey /delete:mcp.brickwright
```

#### macOS

The secret is a password in your login keychain, with the service name `brickwright` and the account `mcp`. Keychain Access lists it as `brickwright` ([Apple's guide to viewing a keychain item](https://support.apple.com/guide/keychain-access/view-the-information-stored-in-a-keychain-kyca1085/mac)). macOS encrypts it with your sign-in, and asks you before a program other than Brickwright reads it.

The `security` command shows it and removes it; `man security` describes it:

```sh
security find-generic-password -s brickwright -a mcp -w
security delete-generic-password -s brickwright -a mcp
```

#### Linux

The secret is kept by the Secret Service, the password store of the Linux desktop ([its specification](https://specifications.freedesktop.org/secret-service-spec/latest/)), which GNOME Keyring and KDE Wallet provide. It is in your login keyring, labelled `keyring:mcp@brickwright`, with the attributes `service` = `brickwright` and `username` = `mcp`. GNOME's Passwords and Keys (Seahorse) and KDE's KWalletManager show it.

The `secret-tool` command shows it and removes it ([its manual](https://manpages.ubuntu.com/manpages/noble/man1/secret-tool.1.html)). On Debian and Ubuntu it is in the package [`libsecret-tools`](https://packages.debian.org/stable/libsecret-tools), and on Fedora and Arch in `libsecret`:

```sh
secret-tool lookup service brickwright username mcp
secret-tool clear service brickwright username mcp
```

### Linux with no password store

A Linux computer with no desktop, such as WSL or a server, usually has no Secret Service. There Brickwright takes the secret from the environment variable `BRICKWRIGHT_MCP_TOKEN` instead. It must be at least 32 characters, with no spaces. Where a password store works, the store is used and this variable is ignored.

This setup has its own steps 2 to 4, because Claude Code removes variables whose names look like passwords (`TOKEN` is one) from the commands a project's `.mcp.json` runs. The server therefore goes in your user settings, whose commands keep them ([Claude Code's rule](https://code.claude.com/docs/en/mcp#use-dynamic-headers-for-custom-authentication)).

1. Make a secret, keep it in a file only you can read, and have your shell set the variable from it each time it starts:

   ```sh
   (umask 077; openssl rand -hex 32 > ~/.brickwright-mcp-token)
   echo 'export BRICKWRIGHT_MCP_TOKEN="$(cat ~/.brickwright-mcp-token)"' >> ~/.bashrc
   source ~/.bashrc
   ```

   `openssl rand -hex 32` makes 64 random letters and digits, and `umask 077` makes the file readable by you alone. The line added to `~/.bashrc` sets the variable in every new terminal.

2. Add the server to your user settings, with the program's full path from [Step 1](#step-1-find-the-programs-full-path-and-check-that-it-works) of the setup:

   ```sh
   claude mcp add-json --scope user brickwright '{"type":"http","url":"http://127.0.0.1:7878/mcp","headersHelper":"/usr/bin/brickwright --mcp-headers"}'
   ```

3. Start Brickwright with `brickwright --claude`, then start `claude` in any folder, and type `/mcp` to check that `brickwright` is connected.

Brickwright and Claude Code must both be started from terminals that have the variable, which every new terminal does after step 1. Without the store or the variable, `--claude` starts the editor but not the server, and the terminal says why.

### Running with no secret

On a computer only you use, with nothing else running that can reach 127.0.0.1, you can start the server without a secret:

```sh
brickwright --claude --no-secret
```

Brickwright then warns about it in the terminal each time it starts. It never starts an open server by itself: if the secret can't be had, the server doesn't start, so a mistake in setting up can't leave the server open without your knowing.

## Hidden mode, for scripts and tests

Brickwright can also run with no window, so that a script or a test can drive it:

```sh
brickwright --claude --hidden --port 0
```

`--port 0` takes any free port, so that several copies can run at once, and the line printed says which port was taken:

```
mcp: http://127.0.0.1:63504/mcp
```

Give that address to the client in place of the one in `.mcp.json`. A hidden editor runs until a client calls the `quit` tool. Automated runs use only this form, so that they never open a window or take the usual port.

### Using another client

Any program that sends the MCP's JSON-RPC requests over HTTP can drive the editor ([the MCP's transport](https://modelcontextprotocol.io/specification/2025-06-18/basic/transports)). Each request is a `POST` to `/mcp` with the header `Content-Type: application/json`, the header that `--mcp-headers` prints, and a body of at most 1 MiB whose length a `Content-Length` header gives. A body sent in chunks, with no length, is refused. The server answers `initialize`, `ping`, `tools/list` and `tools/call`, one request on each connection, which it closes after the answer.

For example, this asks a running editor for its forms. In PowerShell on Windows, with `$brickwright` set as in [step 1](#windows):

```powershell
$headers = & $brickwright --mcp-headers | Out-String | ConvertFrom-Json
$body = '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"get_workspace","arguments":{}}}'
Invoke-RestMethod -Method Post -Uri "http://127.0.0.1:7878/mcp" -ContentType "application/json" -Headers @{ Authorization = $headers.Authorization } -Body $body
```

On macOS and Linux, with `curl`:

```sh
secret=$(brickwright --mcp-headers | sed 's/.*Bearer \([^"]*\)".*/\1/')
curl -s http://127.0.0.1:7878/mcp \
  -H "Authorization: Bearer $secret" \
  -H "Content-Type: application/json" \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"get_workspace","arguments":{}}}'
```

The `sed` command takes the secret out of the printed line. The answer is JSON whose `result.content[0].text` holds the workspace.

## When Claude can't connect

Start by typing `/mcp` in Claude Code: it shows whether `brickwright` is connected, and its menu has **Reconnect**. Then find the case below that matches.

### `/mcp` shows that brickwright failed to connect

Either Claude Code found no server at the address, or the server refused it. Check the first, then the second.

Is the server there?

1. Check that Brickwright is running, and that it was started with `--claude`. Its terminal shows the `mcp:` line when the server is up.

2. Check that the port in that line is the one in `.mcp.json`'s `url`. They differ if Brickwright was started with `--port`.

3. In `/mcp`, choose `brickwright`, then **Reconnect**.

Did Claude Code send the secret? If the server is up, Claude Code may have reached it without the secret, or with an old one, which the server refuses.

1. If you use the folder's `.mcp.json`, check that you started `claude` in that folder and answered yes to trusting it. Without that trust Claude Code doesn't run the `headersHelper` command.

2. Run the `headersHelper` command yourself, exactly as `.mcp.json` writes it (step 1 shows how on each system). It should print the `Authorization` line. If it prints an error, the program path is wrong, or one of the cases below applies.

3. If you removed or changed the secret while Brickwright was running, close Brickwright, start it again, and reconnect in `/mcp`.

### Brickwright says the MCP server was not started

The line says why. The usual reasons:

- **The system's store for secrets could not be used.** On Linux this means no Secret Service is running: start your desktop's keyring (GNOME Keyring or KDE Wallet), or follow [Linux with no password store](#linux-with-no-password-store). On macOS, check that your login keychain is unlocked in Keychain Access.

- **It could not listen on port 7878.** Another program has the port, most often a second Brickwright started with `--claude`. Close that one, or start this one with another port, such as `--claude --port 7879`, and change the `url` in `.mcp.json` to match. If the program on the port is not Brickwright, it may have been collecting the secret (see [Why there is one](#why-there-is-one)): stop it and change the secret.

- **The secret kept in the store is too short.** A secret there must be at least 32 characters with no spaces, as Brickwright makes it. A shorter one means another program has changed it. Remove it from the store, as [Where each system keeps it](#where-each-system-keeps-it) says, and Brickwright makes a new one.

### macOS asks whether brickwright may use your keychain

macOS asks this when a program other than the one that stored the secret reads it. A new version of Brickwright can count as another program. Enter your password and choose **Always Allow**, then reconnect in `/mcp`. Claude Code gives up on a `headersHelper` command after 10 seconds, so a question left unanswered for longer makes the connection fail.

### Nothing is printed on Windows

Brickwright is a windowed program, and PowerShell shows its prompt again without waiting for one. Add `| Out-String` to the end of the command, as in step 1, so that PowerShell waits and shows what Brickwright printed.
