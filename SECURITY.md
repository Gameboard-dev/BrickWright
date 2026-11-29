# Security

## Reporting a problem

Report a security problem privately, from this repository's Security tab, with **Report a vulnerability**. Please don't open a public issue for it. Say what an attacker could do, how, and on which version and system, and attach a file that shows it if there is one.

## What is looked after

Only the newest release gets fixes. A fix comes as a new release, with the problem described in its notes once the release is out.

If this repository is archived, Brickwright is no longer looked after: no fixes will come, for its own code or for the code it is built with, and an archived copy should not be used to open files from people you don't trust.

## What counts

Brickwright opens files that may come from other people: worlds (`.brdb`), prefabs (`.brz`), its own saves, and files dropped on its window or copied to the clipboard. A file that makes it read or write outside what it should, run code, or stop in a way that loses work is a security problem.

Its MCP server, which lets an AI model drive the editor, starts only with `--claude`, listens on this computer only, and refuses every request that does not carry the secret set in `BRICKWRIGHT_MCP_TOKEN` (see [docs/mcp.md](docs/mcp.md)). A way past any of that is a security problem too.
