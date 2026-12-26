#!/usr/bin/env bash
# Starts the Maven Central, NuGet.org and crates.io publication workflows on main for the release of TAG,
# once: a publisher that has a run for this version is not started again. It starts none for a tag that
# is not a stable version or for a prerelease, and fails unless the release is published with all of its
# packages, TAG is at commit SHA, and that commit is on main. RUN_ID is the release artifact workflow run
# that built the packages. The repository is the one that GITHUB_REPOSITORY names, as vocaro/math-motif,
# and gh must be signed in.
#
#   scripts/dispatch-registry-publishers.sh TAG SHA RUN_ID
set -euo pipefail

usage='usage: scripts/dispatch-registry-publishers.sh TAG SHA RUN_ID'
tag=${1?$usage}
sha=${2?$usage}
run_id=${3?$usage}
repository=${GITHUB_REPOSITORY:?name the repository in GITHUB_REPOSITORY}

if [[ ! $tag =~ ^v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$ || $tag == v0.0.0 ]]; then
    echo "Skipping a tag without a stable release version."
    exit 0
fi
version=${tag#v}
release=$(gh api "repos/$repository/releases/tags/$tag")
if jq -e '.prerelease == true' <<< "$release" >/dev/null; then
    echo "Skipping a prerelease."
    exit 0
fi
jq -e --arg tag "$tag" --arg package "MathMotif.$version.nupkg" '
    .tag_name == $tag and .draft == false and .prerelease == false and .published_at != null and
    ([.assets[] | select(.state == "uploaded") | .name] |
     contains(["CMathMotif.xcframework.zip", "math-motif-android.zip",
               "math-motif-win-x64.zip", "math-motif-win-arm64.zip", $package]))' <<< "$release"
[[ $(gh api "repos/$repository/commits/$tag" --jq .sha) == "$sha" ]] || exit 1
gh api "repos/$repository/compare/$sha...main" | jq -e '.status == "ahead" or .status == "identical"'

dispatch() {
    local workflow=$1 title=$2 runs
    shift 2
    # An artifact workflow rerun must not create a second publication of the same version.
    # A failed publication can be retried independently using its original workflow run.
    runs=$(gh run list --repo "$repository" --workflow "$workflow" --branch main \
        --event workflow_dispatch --limit 100 --json displayTitle)
    if jq -e --arg title "$title" 'any(.[]; .displayTitle == $title)' <<< "$runs" >/dev/null; then
        echo "$title has already been dispatched."
    else
        gh workflow run "$workflow" --repo "$repository" --ref main "$@"
    fi
}
dispatch maven-central.yml "Maven Central $tag" -f tag="$tag" -f run_id="$run_id"
dispatch nuget-publish.yml "NuGet $version" -f version="$version"
dispatch crates-publish.yml "crates.io $version" -f version="$version"
