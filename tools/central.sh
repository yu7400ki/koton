#!/usr/bin/env bash
# Uploads and publishes a bundle with the API of the Central Portal.
#
#   central.sh upload <bundle> <name>  Prints the id of the deployment when its validation has passed.
#   central.sh publish <id>            Ends when the deployment is on Maven Central.
#
# CENTRAL_USERNAME and CENTRAL_PASSWORD are the two parts of a user token.
set -euo pipefail

api=https://central.sonatype.com/api/v1/publisher

# Prints the body of the answer. The body of an error goes to the log.
request() {
    local token body
    token=$(printf '%s:%s' "$CENTRAL_USERNAME" "$CENTRAL_PASSWORD" | base64 --wrap=0)
    body=$(curl --silent --show-error --fail-with-body --request POST \
        --header @<(printf 'Authorization: Bearer %s' "$token") "$@") || {
        echo "$body" >&2
        return 1
    }
    printf '%s' "$body"
}

# Waits until the deployment $1 has the state $2.
wait_for() {
    local status state
    while true; do
        status=$(request --retry 5 --retry-all-errors "$api/status?id=$1")
        state=$(jq --raw-output .deploymentState <<<"$status")
        echo "$state" >&2
        case $state in
            "$2") return ;;
            FAILED)
                jq .errors <<<"$status" >&2
                return 1
                ;;
        esac
        sleep "${CENTRAL_INTERVAL:-20}"
    done
}

case ${1-} in
    upload)
        id=$(request --form "bundle=@$2" "$api/upload?name=$3&publishingType=USER_MANAGED")
        echo "Deployment $id" >&2
        wait_for "$id" VALIDATED
        echo "$id"
        ;;
    publish)
        request "$api/deployment/$2"
        wait_for "$2" PUBLISHED
        ;;
    *)
        echo "usage: central.sh upload <bundle> <name> | publish <id>" >&2
        exit 2
        ;;
esac
