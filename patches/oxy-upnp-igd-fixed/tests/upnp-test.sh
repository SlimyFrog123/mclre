#!/bin/bash
# UPnP IGD Integration Test
# Tests both miniupnpc and oxyupnpc implementations

set -e

# Constants
MINIUPNPC_PORT=19999
OXYUPNPC_PORT=19998

TEST_MODE="${1:-full}" # Either quick of full

function errcho() { >&2 echo $@; }

# Colors for output
INFO="[INFO]"
PASS="[PASS]"
FAIL="[FAIL]"
ERROR="[ERROR]"

log_info() { errcho "$INFO $*"; }
log_pass() { errcho "$PASS $*"; }
log_fail() { errcho "$FAIL $*"; }
log_error() { errcho "$ERROR $*" >&2; }

# Check dependencies
NETCAT=""
OXYUPNPC=""
TEST_PORT=""
check_dependencies()
{
    log_info "Checking dependencies..."

    local missing=()

    for cmd in curl jq pkill upnpc; do
        if command -v "$cmd" &>/dev/null; then
            log_info "  $cmd found"
        else
            log_error "  $cmd NOT found"
            missing+=("$cmd")
        fi
    done

    # Check for nc or ncat (at least one is required)
    if command -v nc &>/dev/null || command -v ncat &>/dev/null; then
        if command -v nc &>/dev/null; then
            log_info "  nc found"
            NETCAT=nc
        else
            log_info "  ncat found"
            NETCAT=ncat
        fi
    else
        log_error "  nc/ncat NOT found"
        missing+=("nc or ncat")
    fi

    if [ ${#missing[@]} -gt 0 ]; then
        log_error "Missing dependencies: ${missing[*]}"
        log_error "Install them to run tests"
        exit 1
    fi

    OXY_ARTIFACT="$(realpath "$(dirname "${BASH_SOURCE}")/../../target/release/oxyupnpc")"
    [[ -x "$OXY_ARTIFACT" ]] ||
    {
        log_error "oxyupnpc executable NOT found in $OXY_ARTIFACT"
        log_error "Build with: cargo build --release -p oxyupnpc"
        exit 1
    }
    OXYUPNPC="$OXY_ARTIFACT"


    TEST_PORT="$(realpath "$(dirname "${BASH_SOURCE}")/check-port.sh")"
    [[ -x "$TEST_PORT" ]] ||
    {
        log_error "check-port.sh executable NOT found"
        exit 1
    }

    log_info "All dependencies found"
}

# Cleanup function
cleanup()
{
    log_info "Cleaning up..."

    # Kill any nc listeners
    pkill -9 -f "$NETCAT -l $MINIUPNPC_PORT" 2>/dev/null || true
    pkill -9 -f "$NETCAT -l $OXYUPNPC_PORT" 2>/dev/null || true

    # Clean up port mappings
    upnpc -d "$MINIUPNPC_PORT" TCP &>/dev/null || true
    upnpc -d "$OXYUPNPC_PORT" TCP &>/dev/null || true
}

# Test miniupnpc
test_miniupnpc()
{
    log_info "Testing miniupnpc on port $MINIUPNPC_PORT"

    # List gateway info
    log_info "  Running: upnpc -l"
    if ! upnpc -l > /tmp/upnpc_l.txt 2>&1; then
        log_fail "upnpc -l failed"
        cat /tmp/upnpc_l.txt
        return 1
    fi

    # Parse external IP
    local external_ip
    external_ip=$(grep -i "external.*ip\|ExternalIPAddress" /tmp/upnpc_l.txt | \
                   grep -oP '(?<==\s)[0-9.]+' | head -1)

    if [ -z "$external_ip" ]; then
        log_fail "Could not parse external IP"
        return 1
    fi

    log_pass "External IP: $external_ip"

    # Add port mapping
    log_info "  Running: upnpc -r $MINIUPNPC_PORT $MINIUPNPC_PORT TCP"
    if ! upnpc -r $MINIUPNPC_PORT $MINIUPNPC_PORT TCP > /tmp/upnpc_a.txt 2>&1; then
        log_fail "upnpc port mapping failed"
        cat /tmp/upnpc_a.txt
        return 1
    fi

    log_info " Checking mapping is present on the router"
    upnpc -L | grep "$MINIUPNPC_PORT" || 
    {
        log_fail "upnpc port mapping failed"
        return 1
    }

    log_pass "Port mapping added"

    local ret=0
    [ "$TEST_MODE" == "full" ] &&
    {
        # Start listener
        log_info "  Starting $NETCAT listener on port $MINIUPNPC_PORT"
        $NETCAT -l "$MINIUPNPC_PORT" &
        local nc_pid=$!
        sleep 2

        # Check external port
        log_info "  Checking external reachability..."
        if $TEST_PORT "$external_ip" "$MINIUPNPC_PORT"; then
            log_pass "Port $MINIUPNPC_PORT is reachable from internet"
            ret=0
        else
            log_fail "Port $MINIUPNPC_PORT is NOT reachable"
            ret=1
        fi

        # Kill listener
        kill $nc_pid 2>/dev/null || true
    }

    # Clean up mapping
    upnpc -d "$MINIUPNPC_PORT" TCP &>/dev/null || true

    return $ret
}

# Test oxyupnpc
test_oxyupnpc()
{
    log_info "Testing oxyupnpc on port $OXYUPNPC_PORT"

    # List gateway info
    log_info "Running: oxyupnpc -l (IGDv1)"
    if ! output=$($OXYUPNPC -l 2>&1); then
        log_fail "oxyupnpc -l failed"
        echo "$output"
        return 1
    fi

    echo "$output" | head -20

    local external_ip
    external_ip=$(echo "$output" | grep "^external_ip=" | cut -d= -f2)

    if [ -z "$external_ip" ]; then
        log_fail "Could not parse external IP from oxyupnpc"
        return 1
    fi

    log_pass "External IP: $external_ip"

    # Test -L command (IGDv2)
    log_info "  Running: oxyupnpc -L (IGDv2)"
    if ! output=$($OXYUPNPC -L 2>&1); then
        log_fail "oxyupnpc -L failed"
        echo "$output"
        return 1
    fi

    log_pass "Port listing with -L successful"

    # Add port mapping
    log_info "  Running: oxyupnpc -r $OXYUPNPC_PORT $OXYUPNPC_PORT TCP"
    if ! output=$($OXYUPNPC -r $OXYUPNPC_PORT $OXYUPNPC_PORT TCP 2>&1); then
        log_fail "oxyupnpc port mapping failed"
        echo "$output"
        return 1
    fi

    if ! echo "$output" | grep -q "^status=success"; then
        log_fail "Port mapping did not return success status"
        return 1
    fi

    log_pass "Port mapping added"

    # Verify mapping appears in list
    log_info "  Verifying mapping appears in port list"
    if ! output=$($OXYUPNPC -l 2>&1); then
        log_fail "oxyupnpc -l failed after adding mapping"
        return 1
    fi

    if ! echo "$output" | grep -q "port_mapping=TCP:$OXYUPNPC_PORT"; then
        log_fail "Port mapping not found in list"
        echo "$output"
        return 1
    fi

    log_pass "Port mapping verified in list"

    local ret=0
    [ "$TEST_MODE" == "full" ] &&
    {
        # Start listener
        log_info "Starting $NETCAT listener on port $OXYUPNPC_PORT"
        $NETCAT -l "$OXYUPNPC_PORT" &
        local nc_pid=$!
        sleep 2

        # Check external port
        log_info "Checking external reachability..."
        if $TEST_PORT "$external_ip" "$OXYUPNPC_PORT"; then
            log_pass "Port $OXYUPNPC_PORT is reachable from internet"
            ret=0
        else
            log_fail "Port $OXYUPNPC_PORT is NOT reachable"
            ret=1
        fi

        # Kill listener
        kill $nc_pid 2>/dev/null || true
    }

    # Clean up mapping
    log_info "  Cleaning up port mapping"
    $OXYUPNPC -d "$OXYUPNPC_PORT" TCP &>/dev/null || true

    return $ret
}

# Test error handling (when no gateway)
test_error_handling() {
    log_info "Testing error handling (invalid input test)"

    # Test invalid port
    log_info "  Testing invalid port..."
    if output=$($OXYUPNPC -r "invalid" "invalid" TCP 2>&1); then
        log_fail "Should have gracefully reported with invalid port"
        return 1
    fi

    if ! echo "$output" | grep -q "^status=error"; then
        log_fail "Error status not set correctly"
        return 1
    fi

    if ! echo "$output" | grep -i Invalid | grep -q -i port; then
        log_fail "Error message not set correctly"
        return 1
    fi

    log_info "  Testing missing gateway..."
    if output=$($OXYUPNPC -E 2>&1); then
        log_fail "Should have gracefully reported Gateway not found"
        return 1
    fi

    if ! echo "$output" | grep -q "^status=error"; then
        log_fail "Error status not set correctly"
        return 1
    fi

    if ! echo "$output" | grep -i UPnP | grep -q -i found; then
        log_fail "Error message not set correctly"
        return 1
    fi

    log_pass "Error handling works correctly"
    return 0
}

check_dependencies
trap cleanup EXIT

if test_miniupnpc ; then
    log_info UPnP gateway is available on the network, testing happy path
    test_oxyupnpc
else
    log_info UPnP gateway is NOT available on the network, testing graceful error handling
    test_error_handling
fi

