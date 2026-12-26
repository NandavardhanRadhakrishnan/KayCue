# Releasing KayCue

`.github/workflows/release.yml` builds the packages, installs each one in an empty directory, and publishes one of them at a time. It has no stored passwords: PyPI, RubyGems, NuGet, and npm trust this workflow directly.

The Java and PHP packages are not part of this workflow yet. Maven Central needs a signing key, and Packagist needs a separate repository.

## Set up once

1. **GitHub:** In the repository, open **Settings → Environments** and create the environment `release`. Do this first, because GitHub otherwise creates it without protection.
   - Under **Required reviewers**, add yourself, and leave **Prevent self-review** off.
   - Under **Deployment branches and tags**, allow only the branch `main`.
2. **PyPI, RubyGems, and NuGet:** Add a trusted publisher. For PyPI and RubyGems, use the page for *pending* publishers, because the package does not exist yet.

   | Field | Value |
   |---|---|
   | Package or project name (not on NuGet) | `kaycue` |
   | Repository owner | `ndavrs` |
   | Repository | `KayCue` |
   | Workflow file | `release.yml` |
   | Environment | `release` |

   - PyPI: **Your account → Publishing**.
   - RubyGems: the **Pending Trusted Publishers** page of your profile. It also shows an owner ID. In the GitHub repository, open **Settings → Secrets and variables → Actions → Variables**, and save the ID as `RUBYGEMS_OWNER_ID`.
   - NuGet: **your username → Trusted Publishing**.
3. **npm:** npm needs a first version before it trusts a workflow. Publish it by hand, as described below. Then open the settings of the package on npmjs.com, and add a trusted publisher with the same values. Allow `npm publish` there. npm removes this setting if nothing is published with it within two days, so add it shortly before the second release.

## Release

1. For a new version, change the version in `Cargo.toml` and in every package, and merge the change.
2. Wait until CI has passed on `main`. The workflow refuses to publish otherwise. It makes one exception: GitHub sometimes cancels a macOS job because no machine is free. The workflow then shows a warning and continues, so run the cancelled job again later.
3. Open **Actions → Release → Run workflow**, choose what to publish, and approve the job when GitHub asks.

A published version cannot be replaced, and its number cannot be used again. Therefore, publish to one registry first and check the result.

### The first npm version

1. Run the workflow with `nothing`, and download `packages` from the page of that run.
2. Unpack it, and run these commands in its `npm` directory:

   ```bash
   npm login
   ```

   ```bash
   npm publish ./kaycue-0.1.0.tgz
   ```
