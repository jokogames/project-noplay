# Deployment

- A `v*` tag runs `.github/workflows/ci.yml`: build the web version, upload it over SSH, check it
  answers, then publish the GitHub release (marked latest) with the web build attached.
- The tag must match `version` in `Cargo.toml`.
- Repository settings: `DEPLOY_HOST` (variable or secret), `DEPLOY_SSH_KEY` (secret, a dedicated
  passphrase-less CI key), `DEPLOY_USER` (optional, `root` by default).
- The CI key's public half must be in the machine's root `authorized_keys`. If the hosting provider
  rewrites that file at boot from its own key list, add the key there too.
- If only the Deploy job fails, fix the settings and rerun the failed jobs: no new tag is needed.
- The game is served at `https://<host>/project-noplay/` (no separate `/play` page yet).
