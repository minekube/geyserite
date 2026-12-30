# Releases

Merging the pull request "chore(main): release x.y.z" is the release. Nobody writes a version, a tag or `CHANGELOG.md` by hand.

1. Every push to `main` updates that pull request with the next version and the changelog, made from the commits:

   | Commit | Version | In the changelog |
   | --- | --- | --- |
   | `fix: ...`, `port: ...`, `perf: ...`, `fix(deps): ...` | 0.1.0 to 0.1.1 | yes |
   | `feat: ...`, and breaking changes such as `feat!: ...` | 0.1.0 to 0.2.0 | yes |
   | `docs`, `test`, `ci`, `chore`, `refactor`, `merge` | no release on their own | no |

2. Merge it when CI on `main` is green. That makes the tag and a draft of the release.
3. The workflow [Release](../.github/workflows/release.yml) builds the programs, runs the [memory test](../.github/workflows/memory.yml), and only then
   publishes: `geyserite-linux-amd64`, `geyserite-linux-arm64`, both also as `-musl` for Alpine, `geyserite-darwin-arm64`, `geyserite-windows-amd64.exe`,
   `versions.json` with the versions of Geyserite, Geyser and Bedrock that programs can compare, as `geyser version` in the console does, and `SHA256SUMS` in the GitHub release,
   with the [plugins](plugins.md) `geyserite-paper.jar`, `geyserite-velocity.jar` and `geyserite-fabric.jar`, which have the checksums of these programs in them,
   `geyserite-licenses.txt`, a `.debug` file for Linux that gives profiles and backtraces the names of the functions if it is next to the program,
   and the image `ghcr.io/minekube/geyserite` with the tags `vx.y.z` and `latest`.

`geyserite-licenses.txt` is written by [`tools/licenses.sh`](../tools/licenses.sh). It has [NOTICE](../NOTICE), our license, the LGPL and the GPL
for [`geyserite-minecraft-auth`](../crates/geyserite-minecraft-auth), and the licenses of all packages in the program. In the image it is
`/usr/share/doc/geyserite/licenses.txt`. **Who passes the program on, for example in an image of their own, passes this file on with it.**

If a part fails, use "Re-run failed jobs". The release stays a draft until everything is there, and once it is published its files
never change. If the code has to be fixed, delete the draft and release the next version.

After that, [Hangar](../.github/workflows/hangar.yml) uploads the plugins for Paper and Velocity to
[Hangar](https://hangar.papermc.io/minekube/Geyserite), if the secret `HANGAR_API_KEY` is there. The key needs the permission
`create_version`. For a release that is missing there: `gh workflow run hangar.yml -f tag=<vx.y.z>`.

Nothing uploads the plugins to Modrinth. CurseForge doesn't allow them, as no file there may
[bring or download a program](https://support.curseforge.com/support/solutions/articles/9000305672).

To rehearse it without publishing anything: `gh workflow run release.yml --ref <branch>`.
