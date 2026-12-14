#!/usr/bin/env bash
# Перевіряємо файли саме після публікації, поки завдання ще може повідомити про помилку.
set -euo pipefail
tag="${1:?Потрібен тег тестового випуску}"
dir=$(mktemp -d)
trap 'rm -rf -- "$dir"' EXIT
gh release download "$tag" --dir "$dir"
cd "$dir"
sha256sum --check --strict SHA256SUMS.txt
shopt -s nullglob
for check in *-tools-1cd.zip.sha256; do
  sha256sum --check --strict "$check"
done
for archive in *.zip; do
  unzip -tq "$archive"
done
if [[ -e "Oblik-${tag#v}_windows-x64-portable.zip" ]]; then
  test -s "Oblik-${tag#v}_windows-x64-tools-1cd.zip"
  test -s "Oblik-${tag#v}_windows-x64-tools-1cd.zip.sha256"
fi
echo "$tag OK"
