#!/usr/bin/env bash
# Attaches the Android archive, the two Windows SDK archives and the NuGet package in DIRECTORY to the
# GitHub release of TAG, each one unless the release already has an uploaded asset of that name. The
# repository is the one that GITHUB_REPOSITORY names, as vocaro/math-motif, and gh must be signed in.
#
#   scripts/attach-release-assets.sh TAG DIRECTORY
set -euo pipefail

usage='usage: scripts/attach-release-assets.sh TAG DIRECTORY'
tag=${1:?$usage}
directory=${2:?$usage}
repository=${GITHUB_REPOSITORY:?name the repository in GITHUB_REPOSITORY}

existing=$(gh release view "$tag" --repo "$repository" --json assets --jq '.assets[] | select(.state == "uploaded") | .name')
for asset in "$directory"/math-motif-android.zip "$directory"/math-motif-win-x64.zip "$directory"/math-motif-win-arm64.zip "$directory"/MathMotif.*.nupkg; do
    name=${asset##*/}
    # A draft release can already contain validated packages.
    if grep -Fxq "$name" <<< "$existing"; then
        echo "$name is already attached."
    else
        gh release upload "$tag" "$asset" --repo "$repository"
    fi
done
