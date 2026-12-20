#!/usr/bin/env python3
"""
Daemonless Docker amd64 Image Packager
Creates standard OCI / Docker Image Specification v1.2 tarballs loadable by `docker load -i`.
Runs natively on macOS, Linux, and Windows without requiring Docker daemon or root privileges.
"""

from __future__ import annotations

import argparse
import hashlib
import io
import json
import os
import posixpath
import tarfile
import time


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def _to_posix(path: str) -> str:
    return path.replace("\\", "/").lstrip("/")


def _add_dir(tar: tarfile.TarFile, name: str, now: int) -> None:
    info = tarfile.TarInfo(name=_to_posix(name))
    info.type = tarfile.DIRTYPE
    info.mode = 0o755
    info.mtime = now
    tar.addfile(info)


def _add_bytes(tar: tarfile.TarFile, name: str, data: bytes, mode: int, now: int) -> None:
    info = tarfile.TarInfo(name=_to_posix(name))
    info.size = len(data)
    info.mode = mode
    info.mtime = now
    tar.addfile(info, io.BytesIO(data))


def create_docker_image(
    image_name: str,
    output_path: str,
    binary_path: str,
    binary_dest: str,
    cmd: list[str],
    workdir: str,
    envs: list[str],
    ports: list[str],
    volumes: list[str],
    extra_files: list[tuple[str, str]],
    extra_dirs: list[tuple[str, str]],
    empty_dirs: list[str],
) -> None:
    print(f"📦 Packaging Docker image '{image_name}' (linux/amd64)...")
    now = int(time.time())

    layer_buffer = io.BytesIO()
    with tarfile.open(fileobj=layer_buffer, mode="w") as layer_tar:
        for d in ["app", "etc", "etc/ssl", "etc/ssl/certs", "tmp"] + empty_dirs:
            _add_dir(layer_tar, d, now)

        ca_cert_sources = [
            "/etc/ssl/cert.pem",
            "/etc/ssl/certs/ca-certificates.crt",
            "/etc/pki/tls/certs/ca-bundle.crt",
        ]
        ca_cert_data = None
        for src in ca_cert_sources:
            if os.path.exists(src):
                try:
                    with open(src, "rb") as f:
                        ca_cert_data = f.read()
                    break
                except OSError:
                    continue

        if ca_cert_data:
            _add_bytes(layer_tar, "etc/ssl/certs/ca-certificates.crt", ca_cert_data, 0o644, now)

        if not os.path.exists(binary_path):
            raise FileNotFoundError(f"Binary not found: {binary_path}")

        with open(binary_path, "rb") as bf:
            b_data = bf.read()
        _add_bytes(layer_tar, binary_dest, b_data, 0o755, now)

        for src, dest in extra_files:
            if os.path.exists(src):
                with open(src, "rb") as f:
                    f_data = f.read()
                _add_bytes(layer_tar, dest, f_data, 0o644, now)

        for src_dir, dest_prefix in extra_dirs:
            if os.path.isdir(src_dir):
                dest_base = _to_posix(dest_prefix)
                for root, _dirs, files in os.walk(src_dir):
                    rel_dir = os.path.relpath(root, src_dir)
                    if rel_dir == ".":
                        curr_dest_dir = dest_base
                    else:
                        curr_dest_dir = posixpath.join(dest_base, rel_dir.replace(os.sep, "/"))
                    _add_dir(layer_tar, curr_dest_dir, now)

                    for file in files:
                        fpath = os.path.join(root, file)
                        dest_file = posixpath.join(curr_dest_dir, file)
                        with open(fpath, "rb") as f:
                            data = f.read()
                        _add_bytes(layer_tar, dest_file, data, 0o644, now)

    uncompressed_layer = layer_buffer.getvalue()
    layer_sha = sha256_bytes(uncompressed_layer)

    exposed_ports = {p: {} for p in ports}
    volume_map = {v: {} for v in volumes}
    created_ts = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(now))

    config_dict = {
        "architecture": "amd64",
        "os": "linux",
        "created": created_ts,
        "config": {
            "Env": envs,
            "Cmd": cmd,
            "WorkingDir": workdir,
            "ExposedPorts": exposed_ports,
            "Volumes": volume_map,
        },
        "rootfs": {
            "type": "layers",
            "diff_ids": [f"sha256:{layer_sha}"],
        },
        "history": [
            {
                "created": created_ts,
                "created_by": f"YMTV amd64 Packager ({image_name})",
            }
        ],
    }

    config_bytes = json.dumps(config_dict, indent=2).encode("utf-8")
    config_sha = sha256_bytes(config_bytes)

    manifest = [
        {
            "Config": f"{config_sha}.json",
            "RepoTags": [image_name],
            "Layers": [f"{layer_sha}/layer.tar"],
        }
    ]
    manifest_bytes = json.dumps(manifest, indent=2).encode("utf-8")

    v1_version_bytes = b"1.0"
    v1_json_dict = {
        "id": layer_sha,
        "created": created_ts,
        "container_config": {
            "Cmd": cmd,
        },
        "os": "linux",
    }
    v1_json_bytes = json.dumps(v1_json_dict).encode("utf-8")

    os.makedirs(os.path.dirname(os.path.abspath(output_path)), exist_ok=True)
    with tarfile.open(output_path, mode="w:gz") as out_tar:
        _add_bytes(out_tar, "manifest.json", manifest_bytes, 0o644, now)
        _add_bytes(out_tar, f"{config_sha}.json", config_bytes, 0o644, now)
        _add_bytes(out_tar, f"{layer_sha}/VERSION", v1_version_bytes, 0o644, now)
        _add_bytes(out_tar, f"{layer_sha}/json", v1_json_bytes, 0o644, now)
        _add_bytes(out_tar, f"{layer_sha}/layer.tar", uncompressed_layer, 0o644, now)

    size_mb = os.path.getsize(output_path) / (1024 * 1024)
    print(f"✓ Successfully generated Docker archive: {output_path} ({size_mb:.2f} MB)")


def main() -> None:
    parser = argparse.ArgumentParser(description="Daemonless Docker amd64 Image Packager")
    parser.add_argument("--image-name", required=True, help="Image name, e.g. ymtv-web:latest")
    parser.add_argument("--output", required=True, help="Output .tar.gz path")
    parser.add_argument("--binary", required=True, help="Path to amd64 binary")
    parser.add_argument("--binary-dest", default="/app/binary", help="Target path in container")
    parser.add_argument("--cmd", nargs="+", default=["/app/binary"])
    parser.add_argument("--workdir", default="/app")
    parser.add_argument("--env", action="append", default=[])
    parser.add_argument("--port", action="append", default=[])
    parser.add_argument("--volume", action="append", default=[])
    parser.add_argument("--extra-file", action="append", default=[], help="src:dest")
    parser.add_argument("--extra-dir", action="append", default=[], help="src_dir:dest_dir")
    parser.add_argument("--empty-dir", action="append", default=[])

    args = parser.parse_args()

    extra_files = []
    for item in args.extra_file:
        if ":" in item:
            s, d = item.rsplit(":", 1) if os.name == "nt" and item[1:2] == ":" else item.split(":", 1)
            extra_files.append((s, d))

    extra_dirs = []
    for item in args.extra_dir:
        if ":" in item:
            s, d = item.rsplit(":", 1) if os.name == "nt" and item[1:2] == ":" else item.split(":", 1)
            extra_dirs.append((s, d))

    envs = [
        "PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin",
        "TZ=Asia/Shanghai",
    ] + args.env

    create_docker_image(
        image_name=args.image_name,
        output_path=args.output,
        binary_path=args.binary,
        binary_dest=args.binary_dest,
        cmd=args.cmd,
        workdir=args.workdir,
        envs=envs,
        ports=args.port,
        volumes=args.volume,
        extra_files=extra_files,
        extra_dirs=extra_dirs,
        empty_dirs=args.empty_dir,
    )


if __name__ == "__main__":
    main()
