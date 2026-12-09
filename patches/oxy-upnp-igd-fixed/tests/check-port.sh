#!/bin/bash

<< COPYRIGHT

Rust UPnP IGD
Copyright (C) 2026  Gioacchino Mazzurco <gio@polymathes.cc>

SPDX-FileCopyrightText: Gioacchino Mazzurco <gio@polymathes.cc>
SPDX-License-Identifier: AGPL-3.0-only

COPYRIGHT

# Ugly script to check if a port is open to the Internet via check-host.net
# use carefully

HOST="$1"
PORT="$2"

set -e

function errcho() { >&2 echo $@; }

REQ_ID=$(curl -s -H "Accept: application/json" \
  "https://check-host.net/check-tcp?host=${HOST}:${PORT}" \
  | jq -r '.request_id')

sleep 8

curl -s -H "Accept: application/json" \
    "https://check-host.net/check-result/${REQ_ID}" | \
    jq | \
    grep -q '"time":' &&
    {
        errcho ${HOST}:${PORT} OPEN
        exit 0
    } ||
    {
        errcho ${HOST}:${PORT} CLOSED
        exit -4
    }
