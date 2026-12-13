---
name: public-repo-hygiene
description: >
  Rules for keeping this repo safe to publish. The repo is developed on a private
  GitLab and mirrored to public GitHub on every `v*` tag, so every tracked file,
  comment, commit message and commit author becomes public. Use before writing
  comments, docs, config, commit messages or MR text, before committing, before
  tagging a release, and whenever asked to check for leaks.
---

# Public repo hygiene

Pushing a `v*` tag on `main` runs the `publish:github` CI job, which pushes that
commit (with full history) and the tag to GitHub. Assume anything reachable from
`main` is public forever: a later rewrite cannot unpublish it.

This file is itself public. Do not write private values here; keep them in the
local denylist (below).

## Never put in tracked files, comments, commit messages or author metadata

- **Private hostnames / domains** of the maintainer's infra: GitLab host, registry,
  personal sites, internal IPs, VPN names. Use `example.com`,
  `registry.example.com`, `localhost` instead.
- **Personal info**: real name, work/company email, employer, customers, home
  setup. Public identity is the git user configured for this repo, nothing else.
- **Secrets**: `.env` contents, tokens, real `TOKEN_SECRET`, DB passwords other
  than the documented dev default, API keys, webhook URLs with tokens.
- **Private-deployment details**: real prod compose, image refs to a private
  registry, server paths, backup locations. `compose.prod.yml` is a build-from-
  source sample (`build:` only, no `image:` from a registry).
- **Links to the private GitLab**: issue/MR/pipeline URLs, `!123` MR refs. They
  are dead or meaningless on GitHub.
- **Mentions of the maintainer's own consumers** (e.g. "keep in sync with my
  blog"). Describe the requirement itself instead: "match the public-blog
  example styles".

## Style for public text

- Code comments, docs, commit messages, MR titles: **English**. Test data may
  use any language.
- Explain *why* in terms of the project, not private context.
- Sample config uses obvious placeholders (`change-me`, `example.com`).

## Commit metadata

Author **and committer** of every commit on `main` must be a public identity.
Sources of leaks seen so far:

- Merge commits made in the GitLab web UI use the GitLab account's commit email.
- Bot MRs (dependabot) on the private GitLab use a `noreply.<private-host>`
  email.
- Local `git config user.email` set to a work address.

Diff-only checks (`git log -G`) miss these; always check `%ae %ce` too, and
the tagger of release tags.

## Releases

Tags are annotated; the message is the changelog and goes public with the tag.

```sh
PREV=$(git describe --tags --abbrev=0 main)
git log --no-merges --format='- %s' "$PREV"..main | grep -vi '^- chore(deps' > .git/TAG_NOTES
# edit .git/TAG_NOTES (untracked), run checks below on it, then:
git tag -a vX.Y.Z -F .git/TAG_NOTES main
git push origin vX.Y.Z
```

- Tag message + tagger name/email are public. Create tags locally with the
  public git identity, not in the GitLab UI (uses the GitLab account email).
- Tag only after the checks below pass on `main`.

## Local denylist

Private patterns live in `.git/info/publish-denylist` (one extended regex per
line, never committed). If it is missing, ask the maintainer to create it.

## Checks

Run before committing and before tagging.

```sh
DENY=.git/info/publish-denylist
BASE=$(git describe --tags --abbrev=0 main 2>/dev/null)   # last published tag
RANGE=${BASE:+$BASE..}HEAD

# 1. tracked files
git grep -n -I -i -E -f "$DENY"

# 2. commit messages + author/committer of unpublished commits
git log "$RANGE" --format='%h %an <%ae> | %cn <%ce> | %s%n%b' | grep -n -i -E -f "$DENY"

# 3. added lines in unpublished commits
git log "$RANGE" -p --format='%h' | grep '^+' | grep -n -i -E -f "$DENY"

# 4. obvious secrets
git grep -n -I -E '(BEGIN [A-Z ]*PRIVATE KEY|ghp_[A-Za-z0-9]{20,}|glpat-[A-Za-z0-9_-]{20,}|xox[bp]-)'
```

Any hit blocks the commit/tag. Fix:

- Uncommitted: edit the file.
- Committed but not on `main`: amend / rebase the branch.
- Already on `main` but not yet tagged: needs a history rewrite of `main` on
  GitLab before the next tag. Stop and tell the maintainer; do not rewrite
  `main` yourself.
- Already published to GitHub: tell the maintainer immediately; rotate any
  secret, since rewriting cannot recall it.
