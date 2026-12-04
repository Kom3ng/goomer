#!/usr/bin/env bash
set -euo pipefail

UUID="goomer@goomer"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
EXT_SRC="${REPO_ROOT}/gnome-extension/${UUID}"
EXT_DEST_BASE="${XDG_DATA_HOME:-${HOME}/.local/share}/gnome-shell/extensions"
EXT_DEST="${EXT_DEST_BASE}/${UUID}"

if [[ "${1:-}" == "--uninstall" ]]; then
    if command -v gnome-extensions >/dev/null 2>&1; then
        gnome-extensions disable "${UUID}" >/dev/null 2>&1 || true
    fi
    rm -rf "${EXT_DEST}"
    echo "已卸载 GNOME Shell 扩展 ${UUID} (${EXT_DEST})"
    exit 0
fi

if [[ ! -f "${EXT_SRC}/metadata.json" || ! -f "${EXT_SRC}/extension.js" ]]; then
    echo "错误：未找到扩展源文件目录 ${EXT_SRC}" >&2
    exit 1
fi

installed=0
if command -v gnome-extensions >/dev/null 2>&1; then
    tmpdir="$(mktemp -d)"
    trap 'rm -rf "${tmpdir}"' EXIT
    if gnome-extensions pack --force -o "${tmpdir}" "${EXT_SRC}" >/dev/null 2>&1; then
        pkg="${tmpdir}/${UUID}.shell-extension.zip"
        if [[ -f "${pkg}" ]] && gnome-extensions install --force "${pkg}" >/dev/null 2>&1; then
            installed=1
        fi
    fi
fi

if [[ "${installed}" -eq 0 ]]; then
    mkdir -p "${EXT_DEST_BASE}"
    rm -rf "${EXT_DEST}"
    cp -r "${EXT_SRC}" "${EXT_DEST}"
fi

echo "已安装扩展到 ${EXT_DEST}"

if command -v gnome-extensions >/dev/null 2>&1; then
    if gnome-extensions enable "${UUID}" >/dev/null 2>&1; then
        echo "已启用扩展 ${UUID}！现在运行 goomer 将自动实现零闪屏截图与无动画弹出。"
    else
        echo "注意：当前 GNOME Shell 会话尚未扫描到新安装的扩展 ${UUID}。"
        echo "请注销当前桌面会话并重新登录一次（Wayland 下 GNOME Shell 需要重新登录以加载新扩展），"
        echo "重新登录后再运行："
        echo "  gnome-extensions enable ${UUID}"
    fi
else
    echo "未找到 gnome-extensions 命令；请重新登录 GNOME 会话后在“扩展”应用中启用 ${UUID}。"
fi
