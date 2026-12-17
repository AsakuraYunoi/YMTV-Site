#!/usr/bin/env python3
"""
Daemonless Docker amd64 Image Packager
Creates standard OCI / Docker Image Specification v1.2 tarballs loadable by `docker load -i`.
Runs natively on macOS without requiring Docker Desktop, Docker daemon, or root privileges.
"""

import argparse
import hashlib
import io
import json
import os
import tarfile
import time


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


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
):
    print(f"Packaging Docker image '{image_name}' (linux/amd64)...")

    layer_buffer = io.BytesIO()
    with tarfile.open(fileobj=layer_buffer, mode="w") as layer_tar:
        for d in ["app", "etc", "etc/ssl", "etc/ssl/certs", "tmp"] + empty_dirs:
            norm_d = d.lstrip("/")
            tar_info = tarfile.TarInfo(name=norm_d)
            tar_info.type = tarfile.DIRTYPE
            tar_info.mode = 0o755
            tar_info.mtime = int(time.time())
            layer_tar.addfile(tar_info)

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
                except Exception:
                    continue

        if ca_cert_data:
            ca_info = tarfile.TarInfo(name="etc/ssl/certs/ca-certificates.crt")
            ca_info.size = len(ca_cert_data)
            ca_info.mode = 0o644
            ca_info.mtime = int(time.time())
            layer_tar.addfile(ca_info, io.BytesIO(ca_cert_data))

        if not os.path.exists(binary_path):
            raise FileNotFoundError(f"Binary not found: {binary_path}")

        with open(binary_path, "rb") as bf:
            b_data = bf.read()
        bin_info = tarfile.TarInfo(name=binary_dest.lstrip("/"))
        bin_info.size = len(b_data)
        bin_info.mode = 0o755
        bin_info.mtime = int(time.time())
        layer_tar.addfile(bin_info, io.BytesIO(b_data))

        for src, dest in extra_files:
            if os.path.exists(src):
                with open(src, "rb") as f:
                    f_data = f.read()
                f_info = tarfile.TarInfo(name=dest.lstrip("/"))
                f_info.size = len(f_data)
                f_info.mode = 0o644
                f_info.mtime = int(time.time())
                layer_tar.addfile(f_info, io.BytesIO(f_data))

        for src_dir, dest_prefix in extra_dirs:
            if os.path.isdir(src_dir):
                dest_base = dest_prefix.lstrip("/")
                for root, _dirs, files in os.walk(src_dir):
                    rel_dir = os.path.relpath(root, src_dir)
                    curr_dest_dir = dest_base if rel_dir == "." else os.path.join(dest_base, rel_dir)
                    dir_info = tarfile.TarInfo(name=curr_dest_dir)
                    dir_info.type = tarfile.DIRTYPE
                    dir_info.mode = 0o755
                    dir_info.mtime = int(time.time())
                    layer_tar.addfile(dir_info)

                    for file in files:
                        fpath = os.path.join(root, file)
                        dest_file = os.path.join(curr_dest_dir, file)
                        with open(fpath, "rb") as f:
                            data = f.read()
                        finfo = tarfile.TarInfo(name=dest_file)
                        finfo.size = len(data)
                        finfo.mode = 0o644
                        finfo.mtime = int(time.time())
                        layer_tar.addfile(finfo, io.BytesIO(data))

    uncompressed_layer = layer_buffer.getvalue()
    layer_sha = sha256_bytes(uncompressed_layer)

    exposed_ports = {p: {} for p in ports}
    volume_map = {v: {} for v in volumes}
    created_ts = "2026-01-01T00:00:00Z"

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
                "created_by": f"Daemonless macOS amd64 Packager ({image_name})",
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
        m_info = tarfile.TarInfo(name="manifest.json")
        m_info.size = len(manifest_bytes)
        m_info.mode = 0o644
        m_info.mtime = int(time.time())
        out_tar.addfile(m_info, io.BytesIO(manifest_bytes))

        c_info = tarfile.TarInfo(name=f"{config_sha}.json")
        c_info.size = len(config_bytes)
        c_info.mode = 0o644
        c_info.mtime = int(time.time())
        out_tar.addfile(c_info, io.BytesIO(config_bytes))

        ver_info = tarfile.TarInfo(name=f"{layer_sha}/VERSION")
        ver_info.size = len(v1_version_bytes)
        ver_info.mode = 0o644
        ver_info.mtime = int(time.time())
        out_tar.addfile(ver_info, io.BytesIO(v1_version_bytes))

        v1_info = tarfile.TarInfo(name=f"{layer_sha}/json")
        v1_info.size = len(v1_json_bytes)
        v1_info.mode = 0o644
        v1_info.mtime = int(time.time())
        out_tar.addfile(v1_info, io.BytesIO(v1_json_bytes))

        l_info = tarfile.TarInfo(name=f"{layer_sha}/layer.tar")
        l_info.size = len(uncompressed_layer)
        l_info.mode = 0o644
        l_info.mtime = int(time.time())
        out_tar.addfile(l_info, io.BytesIO(uncompressed_layer))

    size_mb = os.path.getsize(output_path) / (1024 * 1024)
    print(f"Successfully generated Docker archive: {output_path} ({size_mb:.2f} MB)")


def main():
    parser = argparse.ArgumentParser(description="Daemonless Docker amd64 Image Packager")
    parser.add_argument("--image-name", required=True, help="Image name, e.g. sample-service:latest")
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
            s, d = item.split(":", 1)
            extra_files.append((s, d))

    extra_dirs = []
    for item in args.extra_dir:
        if ":" in item:
            s, d = item.split(":", 1)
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
