# Security

This page says how to report a security problem in Brickwright, which versions get fixes, and what counts as a security problem.

## Reporting a problem

Report a security problem privately, from this repository's Security tab, with **Report a vulnerability**. Please don't open a public issue for it, since that tells everyone about the problem before a fix is out. Say what an attacker could do, how, and on which version and system. Attach a file that shows the problem, if there is one.

## Which versions get fixes

Only the newest release gets fixes. A fix comes as a new release, and its notes describe the problem once the release is out.

If this repository is archived, Brickwright is no longer looked after. No fixes will come, either for its own code or for the code it is built with, so an archived copy should not be used to open files from people you don't trust.

## What counts

Brickwright opens files that may come from other people: worlds (`.brdb`), prefabs (`.brz`), and files dropped on its window or copied to the clipboard. A file that makes Brickwright read or write where it shouldn't, run code, or stop in a way that loses your work is a security problem.

Brickwright's MCP server lets an AI model drive the editor (see [docs/mcp.md](docs/mcp.md)). It starts only with `--claude`, it listens on this computer only, and it refuses every request that doesn't carry its secret. The secret is kept in the system's own store for secrets, or, where there is none, in the environment variable `BRICKWRIGHT_MCP_TOKEN`. A way past any of that is a security problem too.
