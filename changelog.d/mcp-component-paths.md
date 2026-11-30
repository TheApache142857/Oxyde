### Assemblies made through the MCP server keep relative paths (unreleased, November 2026)

- **A part added from beside or above the assembly's folder** (`"file": "../heatsink.oxyprt"`) is stored as
  that relative path, as the application stores it. It was written as an absolute path with Windows'
  `\\?\` prefix, so the assembly lost its parts once the folder was moved or cloned elsewhere. Only a part
  on another drive keeps an absolute path, as given.
