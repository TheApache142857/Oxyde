### Faster start and faster opening of imported parts (unreleased, December 2026)

- **Imported STEP parts open from a cache after the first time.** Oxyde keeps what it
  read from each STEP file in the user's cache folder, so an assembly of imported parts
  opens several times faster the second time: the RC car's 245 parts open in 3.0 s
  instead of 21.5 s. The cache removes its oldest entries past 4 GB.
- **A large assembly is drawn sooner after it opens**: its triangles are packed for the
  graphics card several times faster (the RC car's first frame took 3.2 s in a debug
  build, it takes 0.3 s).
- **The start window no longer waits**: it closes as soon as the start-up steps are done,
  where it stayed at least 0.9 s before.
