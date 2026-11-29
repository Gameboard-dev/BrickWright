# Letting Claude drive the editor

Brickwright can be driven by an AI model through the Model Context Protocol (MCP). The model adds and changes forms, looks at pictures of the result, and closes the editor when it is done. The same tools also serve as a way to test the editor with no window.

## The secret

The server is off unless `--claude` asks for it, and every request to it must carry a secret, sent as the header `Authorization: Bearer <secret>`. The editor makes the secret itself, keeps it in the system's own store for secrets, and gives it to the model's client when the client asks. There is nothing to type or remember. This section says what the secret protects against, where it is kept, and how to set a client up on each system.

### What it protects against

The server listens on 127.0.0.1, the address of this computer only, so nothing on the network can reach it. But everything running on this computer can, not only the model's client:

- **other people signed in to the same computer**, on a shared or family PC, or a server with several users;
- **programs in WSL, containers and virtual machines**, which can often reach the computer's own 127.0.0.1;
- **programs and plugins you run but did not mean to give the editor to**, such as another app's local server or a browser extension that makes requests.

Any of them could drive the editor while it runs: add and remove forms, take pictures of what you are building, save worlds into Brickadia's folder, and close it. The secret shuts all of them out, because none of them can read it.

It does not protect against harmful software already running as you. Such software can read anything you can, the secret included, and could do worse than drive the editor without it.

Web pages are kept out separately: a request is refused unless it names this computer as its host, comes from no web page, and is JSON, which a page cannot send to another site without asking first ([app/src/mcp.rs](../app/src/mcp.rs)).

### Why it is on by default

The secret costs one line of setup, once, in the client's settings (below), because the editor makes and keeps the secret itself. Against that small cost, it closes the server to everything above. A server that let anyone on the computer in would be safe only as long as no one else, and nothing else, ever shared the computer, which a user cannot see from the editor and which changes when WSL or a container is installed.

On a computer only you use, with nothing else running that reaches 127.0.0.1, an open server is a reasonable choice. `--no-secret` starts it that way, on purpose, and the log warns about it every time. The editor never falls back to an open server by itself: if the secret cannot be had, the server does not start, so a mistake in setting up cannot leave it open without anyone knowing.

### Where it is kept, and how it is unlocked

The first time the secret is wanted, the editor makes 32 random bytes from the system's own random source and writes them as 64 hex characters. It files them in the system's store for secrets, under the name `brickwright` for the user `mcp`. Each system keeps its store encrypted, and unlocks it for you when you sign in:

| System | Store | How it is encrypted and unlocked |
|---|---|---|
| Windows | Credential Manager, as the generic credential `mcp.brickwright` | Encrypted with the Data Protection API (DPAPI), whose keys are made from your Windows sign-in. While you are signed in, programs running as you can read it with no prompt; other users, and anyone holding a copy of the disk, cannot. |
| macOS | your login Keychain, service `brickwright`, account `mcp` | Encrypted with a key unlocked by your macOS sign-in. macOS also asks before a different program than the one that stored it reads it. |
| Linux | the Secret Service (GNOME Keyring or KWallet), with the attributes `service=brickwright` and `username=mcp` | Encrypted with a key unlocked by your desktop sign-in. The editor talks to it over the desktop's message bus (D-Bus), and the secret travels on it encrypted too. |

There is no key file that a copy of the secret could be taken from: the key that unlocks the store comes from your sign-in. With Windows Hello, your face, fingerprint or PIN unlocks that sign-in with keys the computer's security chip (TPM) keeps, so the store is as well protected as your sign-in is.

Windows Hello could also be asked to confirm each use of the secret. That was not chosen. The client asks for the secret each time it connects, so you would be asked to touch the sensor every time Claude starts or reconnects, and it would not stop what the store already stops. The secret has to be handed to the client and sent with each request anyway, so once a program is running as you, a prompt only slows it down.

[Windows' credentials management](https://learn.microsoft.com/en-us/windows/win32/secauthn/credentials-management), [Apple's Keychain services](https://developer.apple.com/documentation/security/keychain-services) and [the Secret Service specification](https://specifications.freedesktop.org/secret-service-spec/latest/) describe the three stores. The code is [app/src/secret.rs](../app/src/secret.rs).

### Setting up Claude Code

The client asks the editor for the secret by running `brickwright --mcp-headers`, which prints the header as JSON and stops. Claude Code runs such a command when it connects, if a project's `.mcp.json` names it as the server's `headersHelper` ([Claude Code's MCP documentation](https://code.claude.com/docs/en/mcp)). Give the program's full path, so that the command run is the one intended, in quotes if it has spaces, since Claude Code runs it in a shell:

```json
{
  "mcpServers": {
    "brickwright": {
      "type": "http",
      "url": "http://127.0.0.1:7878/mcp",
      "headersHelper": "\"C:/Program Files/Brickwright/brickwright.exe\" --mcp-headers"
    }
  }
}
```

On macOS the path is like `/Applications/Brickwright.app/Contents/MacOS/brickwright`, and on Linux `/usr/bin/brickwright`. Claude Code runs a project's `headersHelper` only after you accept the trust dialog for the project's folder. The file holds no secret, so it can be shared and checked in. Another client can run the same command, or read the secret from the store itself.

### Where there is no store

A Linux computer with no desktop, such as WSL or a server, often has no Secret Service running. There the editor takes the secret from the environment variable `BRICKWRIGHT_MCP_TOKEN` instead, which must hold at least 32 characters with no spaces. Set the same variable where the client runs, and put the server in Claude Code's user or local settings rather than the project's `.mcp.json`: Claude Code takes variables that look like credentials out of a project helper's surroundings. `openssl rand -hex 32` makes a secret. With neither the store nor the variable, `--claude` starts the editor but not the server, and the log says why.

### Changing or removing it

Remove the secret from the store, and the editor makes a new one the next time it is wanted. Restart the client afterwards, so that it asks again.

- **Windows:** `cmdkey /delete:mcp.brickwright`, or Control Panel, Credential Manager, Windows Credentials.
- **macOS:** `security delete-generic-password -s brickwright -a mcp`, or Keychain Access.
- **Linux:** `secret-tool clear service brickwright username mcp`, or Seahorse (Passwords and Keys).

## Starting it

With a window, on the usual port:

```sh
brickwright --claude
```

With no window, on any free port:

```sh
brickwright --claude --hidden --port 0
```

Either way the program prints where it listens:

```
mcp: http://127.0.0.1:63504/mcp
```

Give that address to the model's MCP client as an HTTP server. Automated runs use the hidden form only, and end it with the `quit` tool.

## The tools

| Tool | What it does |
|---|---|
| `get_workspace` | The grids and forms as a save holds them, which form is selected, and how many bricks they make. |
| `add_form` | Adds a form with settings, a place, quarter turns, flips, a colour and a material, and returns its id. With `grid` it joins that grid, beside the forms already there unless `at` is given; without, it gets a level grid of its own. A form put where others stand on its grid is set down on top of them. |
| `update_form` | Changes a form's settings, its place on its grid, its quarter turns, its colour or its material. `own_grid` moves it onto a grid of its own. `flip` takes true or false for each of the form's own x, y and z. |
| `update_grid` | Moves a grid to any place or turns it to any angle, with every form on it. |
| `remove_form` | Removes a form. |
| `undo`, `redo` | Step back and forward through the changes. |
| `screenshot` | A PNG of the editor, with the panel or without. |
| `quit` | Closes the editor. |

A material is given as its place in the game's list of materials, as the panel's Material list orders it: 0 is plastic, the usual one. A number past the end of the list is answered with the list. The colour's alpha holds the material's intensity, from `ff` for 0 to `00` for 10.

The tools are declared in [app/mcp/tools.json](../app/mcp/tools.json). The list the server gives a client also describes every form and setting, written in from the forms' settings tables, so a new form or setting needs no change here.

A call does everything it was asked or nothing. If one setting of several is wrong, none is changed, and the answer says which was wrong and what it should be. One call is one step of undo.

Where a setting cannot be built as asked, the nearest that can be is built and the setting is set to that. A person sees this in the view. Whoever drives the editor through the tools does not, so the answer says it: what was asked and what was built, from one template, and then why that setting of that form is held and how it is corrected. The reason is written once for each setting that can be held, beside its label and help in [app/languages/en.json](../app/languages/en.json), as its `limit`. A setting that was not named in the call counts as asked to stay as it was, so it is said too if it moved: changing only the span of a pointed arch can raise it. For example, adding a pointed arch 40 wide and 12 high answers:

```
Added form 2. The setting rise was asked or left as 12 and was built as 20, and now says 20.
A pointed arch is two arcs that meet at a point, and they cannot meet lower than half
the span. A rise lower than that is raised to half the span, rounded up. To have the
rise asked for, make the span at most twice the rise, or choose another kind.
```

The tools take no file paths and run no commands. Every argument is checked against a list of allowed keys before anything is changed.
