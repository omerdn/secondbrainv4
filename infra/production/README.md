# Production (routune.dev, ADR-0021)

There is a single environment: every change that lands on `main` is deployed to production. The server is a VDS in Turkey (Debian 13). The layout is modular: one shared edge proxy and a separate Compose folder for each application.

```
/opt/edge/          infra/edge          Caddy: the only container listening on 80/443, TLS for all sites.
                                        Reads sites/*.caddy files. Shared "edge" Docker network.
/opt/routune/       infra/production    Application: server + web + postgres.
                                        Writes the routune.caddy site file to the edge.
/opt/<other-app>/                       For example n8n: its own compose and /opt/edge/sites/n8n.caddy.
```

| Service    | Image                                      | Role                                                                                                   |
| ---------- | ------------------------------------------ | ------------------------------------------------------------------------------------------------------ |
| `postgres` | `postgres:17`                              | Only on the `internal` network. Opens no port, unreachable from the edge.                              |
| `server`   | `server/Dockerfile` → `routune-server`     | Rust server. Migrations are embedded in the binary and applied at start. Its name on the edge is `routune-server`. |
| `web`      | `web.Dockerfile` → `routune-web`           | Old web client (frozen, removed in T8.9.6; Caddy without TLS, :80). Its name on the edge is `routune-web`. |

Domains: `app.routune.dev` (web) and `api.routune.dev` (API and `/ws`). They are the same site, so the session cookie (`SameSite=Lax`) is sent. CORS allows the `PUBLIC_WEB_URL` origin.

## Deploy (automatic)

`.github/workflows/deploy.yml` does this on every push to `main` that changes the server, `infra/`, the frozen web (`apps/`, `packages/`, `design/`, pnpm files) or the workflow itself; a push touching only the new client, documents or spikes deploys nothing (T8.2.19). `workflow_dispatch` deploys `main` by hand:

1. Copies the `infra/edge`, `infra/production` files and the old mobile app's OTA bundles over SSH to the `deploy` user. No image is uploaded and no registry is used (ADR-0037).
2. Runs `/opt/routune/build.sh <commit>`. The script fetches that commit of the public repository into `/opt/routune/src` and builds `routune-server:<commit>` and `routune-web:<commit>` with Docker there. An image whose inputs did not change since the commit its `current` image was built from (label `routune.commit`) is tagged again instead of rebuilt. The build cache is capped at 15 GB (`CACHE_LIMIT`) and the Rust build runs 2 compiler jobs (`BUILD_JOBS`), since the host has no swap and the services keep running.
3. `build.sh` then runs `deploy.sh <commit>`. The script tags the images `current`, starts the edge and the application, writes the site file and reloads Caddy, checks `/health` and deletes images other than the last 3 versions.
4. Checks `https://api.routune.dev/health` from outside.

GitHub secrets the workflow needs: `DEPLOY_HOST`, `DEPLOY_SSH_KEY` (the `deploy` user's private key), `DEPLOY_KNOWN_HOSTS`. To run it by hand: Actions → Deploy → Run workflow.

**Rollback:** on the server find the old commit tag with `docker image ls routune-server`, then:

```bash
cd /opt/routune
docker tag routune-server:<old> routune-server:current
docker tag routune-web:<old> routune-web:current
docker compose up -d --wait
```

Migrations are not rolled back. That is why migrations are written **backward compatible**: a column is added first and dropped only after the old code is gone.

## Server setup (once)

1. `ssh root@<ip> 'sh -s' < infra/server/bootstrap.sh`. The script installs and configures:
   - package updates and automatic security updates,
   - Docker (official repository),
   - firewall (ufw: 22, 80, 443) and fail2ban,
   - the `deploy` user (in the docker group),
   - the `/opt/edge` and `/opt/routune` folders.

   It also **turns off SSH login with a password**, so run it only after you have checked that you can connect with a key.
2. Add the public part of the deploy key to `/home/deploy/.ssh/authorized_keys`.
3. Create `/opt/routune/.env` from `.env.example`: enter the domains and generate a password with `POSTGRES_PASSWORD=$(openssl rand -hex 32)`. The file must belong to the `deploy` user with mode `600`.
4. In Cloudflare DNS point the A records of `app` and `api` at the server IP, **DNS only** (grey cloud). Caddy gets the certificate from Let's Encrypt itself.

## Adding another application to the server (e.g. n8n)

1. Create `/opt/n8n/compose.yaml`. Attach the container to the external `edge` network with a unique name (`networks: { edge: { aliases: [n8n] } }`, `networks: { edge: { external: true } }`). Keep its own database on its own internal network.
2. Write `/opt/edge/sites/n8n.caddy` (example: `infra/edge/sites/example.caddy.txt`). Then reload Caddy with `docker compose -f /opt/edge/compose.yaml exec caddy caddy reload --config /etc/caddy/Caddyfile`.
3. Add an `n8n` A record to DNS.

Under `/opt/edge/sites/` routune's deploy touches only `routune.caddy`.

## Notes

- `EXPO_PUBLIC_API_URL` is baked into the web bundle at build time (`API_URL` in the workflow).
- `POSTGRES_PASSWORD` goes into `DATABASE_URL`, so use only letters and digits.
- `EMAIL_DRIVER=log` is refused in `production`; production sends e-mail with `EMAIL_DRIVER=resend`.
- Logs are limited to 10 MB × 5 files per container. Caddy's certificates are in the `caddy_data` volume; do not delete this volume.
- Mobile OTA updates of the old client are in `/opt/routune/updates` (on the server `UPDATES_DIR=/srv/updates`, read-only). Each deploy uploads new bundles there and keeps the last 3 updates per runtime (T4.2.6).
- Backups: T0.7.3 (#45).

## Trying it locally

```bash
docker network create edge
docker build -f server/Dockerfile -t routune-server:current .
docker build -f infra/production/web.Dockerfile --build-arg EXPO_PUBLIC_API_URL=https://api.localhost -t routune-web:current .
cp infra/production/.env.example infra/production/.env   # WEB_DOMAIN=app.localhost, API_DOMAIN=api.localhost
POSTGRES_INIT_DIR=../postgres/init docker compose -f infra/production/compose.yaml up -d --wait
```

For the edge, generate `infra/edge/sites/routune.caddy` from the template and run `docker compose -f infra/edge/compose.yaml up -d`. `*.localhost` certificates come from Caddy's local CA, so check with `curl -k --resolve api.localhost:443:127.0.0.1 https://api.localhost/health`.
