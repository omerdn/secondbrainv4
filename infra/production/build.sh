#!/bin/sh
# Builds the images on the host from a commit of main, then rolls it out with deploy.sh
# (ADR-0037). Run by .github/workflows/deploy.yml as the `deploy` user from /opt/routune:
#   ./build.sh <commit>
# The repository is public, so it is fetched without credentials into ./src. Each image carries
# the commit it was built from (label routune.commit). When none of an image's inputs changed
# between that commit and this one, the `current` image is tagged again instead of rebuilt.
set -eu

SHA=${1:?usage: build.sh <commit>}
APP_DIR=$(cd "$(dirname "$0")" && pwd)
REPO=${REPO:-https://github.com/omerdn/secondbrainv4.git}
SRC="$APP_DIR/src"
# The build cache (Cargo registry and target, layers) may use this much disk.
CACHE_LIMIT=${CACHE_LIMIT:-15gb}
# Parallel Rust compiler jobs: the host has no swap and the services keep running beside the build.
BUILD_JOBS=${BUILD_JOBS:-2}

cd "$APP_DIR"
[ -f .env ] || { echo ".env is missing in $APP_DIR (see README.md)" >&2; exit 1; }
API_DOMAIN=$(sed -n 's/^API_DOMAIN=//p' .env | tail -n 1)
[ -n "$API_DOMAIN" ] || { echo "API_DOMAIN missing in .env" >&2; exit 1; }

echo "==> source ($SHA)"
if [ ! -d "$SRC/.git" ]; then
	git clone --quiet --filter=blob:none --no-checkout "$REPO" "$SRC"
fi
git -C "$SRC" fetch --quiet origin "$SHA"
git -C "$SRC" checkout --quiet --force --detach "$SHA"
git -C "$SRC" clean --quiet -fdx

# Whether the `current` image of $1 was built from a commit with the same paths ($2...).
unchanged() {
	built=$(docker image inspect --format '{{ index .Config.Labels "routune.commit" }}' "$1:current" 2> /dev/null || true)
	shift
	[ -n "$built" ] && git -C "$SRC" cat-file -e "$built^{commit}" 2> /dev/null \
		&& git -C "$SRC" diff --quiet "$built" "$SHA" -- "$@"
}

# build <image> "<paths it is built from>" <docker build arguments>...
build() {
	image=$1
	paths=$2
	shift 2
	# shellcheck disable=SC2086 # the paths are separate words on purpose
	if unchanged "$image" $paths; then
		echo "==> $image: inputs unchanged, reusing current"
		docker tag "$image:current" "$image:$SHA"
	else
		echo "==> $image: building"
		docker build --progress=plain --label "routune.commit=$SHA" --tag "$image:$SHA" "$@" "$SRC"
	fi
}

build routune-server "server" --file "$SRC/server/Dockerfile" --build-arg "CARGO_BUILD_JOBS=$BUILD_JOBS"
build routune-web "apps packages design package.json pnpm-lock.yaml pnpm-workspace.yaml turbo.json .nvmrc .dockerignore infra/production/web.Dockerfile infra/production/web.Caddyfile" \
	--file "$SRC/infra/production/web.Dockerfile" --build-arg "EXPO_PUBLIC_API_URL=https://$API_DOMAIN"

echo "==> pruning the build cache (keeping $CACHE_LIMIT)"
docker builder prune --force --max-used-space "$CACHE_LIMIT" > /dev/null

exec sh "$APP_DIR/deploy.sh" "$SHA"
