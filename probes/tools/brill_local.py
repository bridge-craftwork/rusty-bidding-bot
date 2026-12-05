"""Brill, public service or local container: where to ask and where to cache.

Thorvald Aagaard's public service (`https://brillservice.aalborgdata.dk`)
is the default everywhere: one request a second, a named User-Agent, its
answers cached under the main checkout's `.rbb-cache/brill-service/`.

A local container of his private image (`scripts/brill-local.sh start`,
test use only, never redistributed: docs/TOOLS.md §1) answers at full
speed. Its answers are cached apart, under
`.rbb-cache/brill-local/<image digest, 12 hex>/` (`bid/`, `explain/`), so
answers of one image never mix with the public service's or another
image's. The digest comes from `docker inspect` of the running container
(`brill` unless `BRILL_CONTAINER`); `BRILL_DIGEST` overrides it (no
docker CLI at hand).
"""

import json
import os
import subprocess
import urllib.request

PUBLIC = "https://brillservice.aalborgdata.dk"
LOCAL_DEFAULT = "http://localhost:5200"
CONTAINER = os.environ.get("BRILL_CONTAINER", "brill")


def is_public(url):
    return not url or url.rstrip("/") == PUBLIC


def image_digest(container=CONTAINER):
    """The running container's image digest (`sha256:...`), from `docker inspect`."""
    if os.environ.get("BRILL_DIGEST"):
        return os.environ["BRILL_DIGEST"]
    try:
        img = subprocess.run(["docker", "inspect", "-f", "{{.Image}}", container],
                             capture_output=True, text=True, check=True).stdout.strip()
        rd = subprocess.run(["docker", "image", "inspect", "-f", "{{json .RepoDigests}}", img],
                            capture_output=True, text=True, check=True).stdout.strip()
        repo = json.loads(rd or "[]")
        # The registry's manifest digest when the image was pulled (what
        # `docker pull IMAGE@sha256:...` pins); else the local image id.
        return repo[0].split("@", 1)[1] if repo else img
    except (subprocess.CalledProcessError, OSError, ValueError) as e:
        raise SystemExit(f"local Brill: cannot read the image digest of container {container!r} "
                         f"({e}); start it with scripts/brill-local.sh start, or set BRILL_DIGEST")


def cache_root(main_cache, url):
    """The cache directory for answers from `url` (public or local)."""
    if is_public(url):
        return os.path.join(main_cache, "brill-service")
    d = image_digest()
    return os.path.join(main_cache, "brill-local", d.split(":")[-1][:12])


def healthy(url, timeout=5):
    try:
        with urllib.request.urlopen(url.rstrip("/") + "/", timeout=timeout) as r:
            return r.status == 200
    except OSError:
        return False


def require_up(url):
    if not is_public(url) and not healthy(url):
        raise SystemExit(f"local Brill at {url} does not answer GET /: scripts/brill-local.sh start")


def default_workers():
    """Parallel requests to a local container: the cpu-gate grant."""
    return int(os.environ.get("RBB_CPUS") or 4)
