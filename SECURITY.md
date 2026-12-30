# Security

Tidybara deletes files and can ask for an administrator password to remove
system-wide leftovers, so security reports are taken seriously.

## Reporting a problem

Please don't open a public issue. Use GitHub's private reporting instead: on
the repository page, open **Security**, then **Report a vulnerability**.

Include what you did, what Tidybara removed or tried to remove, and your macOS
version. You'll get an answer within a week.

## What counts

- Tidybara removing, or offering to remove, something outside what you reviewed
- Anything that lets another program use Tidybara's administrator step
- Any network request by Tidybara itself other than getting an update from its
  GitHub releases after someone presses Check for Updates
- An update that installs something other than Tidybara's own release
- The AI helper sending anything the [README](README.md) doesn't name, running
  without being turned on, or removing or adding to Cleanup by itself. It hands
  names, paths, sizes and dates to your own Claude Code, which does use the network

## Supported versions

Only the latest release gets fixes.
