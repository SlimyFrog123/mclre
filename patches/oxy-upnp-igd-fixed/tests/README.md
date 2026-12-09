# UPnP IGD Testing

This directory contains integration tests for the UPnP IGD implementation.

## Prerequisites

The tests require the following tools to be installed:
- `upnpc` (miniupnpc) - for comparison testing
- `curl` - for external port checking
- `jq` - for JSON parsing
- `nc` or `ncat` (netcat) - for listening on ports

Install on Debian/Ubuntu:
```bash
sudo apt-get install miniupnpc curl jq netcat
```

## Running Tests

### Quick Test (Recommended for CI/CD)

Tests all oxyupnpc commands without external reachability checks:

```bash
# Via bash script
bash tests/upnp-test.sh quick

# Via wrapper script
bash tests/run-upnp-tests.sh quick

# Via cargo test
cargo test --package oxy-upnp-igd --test integration_test test_upnp_quick -- --ignored
```

### Full Test (Requires UPnP Gateway)

Tests both miniupnpc and oxyupnpc with external reachability verification:

```bash
# Via bash script
bash tests/upnp-test.sh full

# Via wrapper script (default)
bash tests/run-upnp-tests.sh

# Via cargo test
cargo test --package oxy-upnp-igd --test integration_test test_upnp_full -- --ignored
```

## Test Coverage

### Quick Test
- oxyupnpc -E (get external IP)
- oxyupnpc -l (list port mappings, IGDv1)
- oxyupnpc -L (list port mappings, IGDv2)
- oxyupnpc -r (add port mapping)
- oxyupnpc -d (delete port mapping)
- Error handling (invalid inputs)

### Full Test
- All quick test coverage
- miniupnpc comparison (upnpc -l, -r, -d)
- External port reachability verification
- Port mapping verification on router

## Test Scripts

- `upnp-test.sh` - Main test script
- `run-upnp-tests.sh` - Convenience wrapper
- `check-port.sh` - External port reachability checker
- `integration_test.rs` - Rust integration test wrapper

## Test Results

Tests produce a summary showing:
- Total tests run
- Passed tests
- Failed tests

Exit codes:
- 0 = All tests passed
- 1 = One or more tests failed

## Continuous Integration

For CI/CD environments, use the quick test mode:

```yaml
- name: Run UPnP tests
  run: bash tests/upnp-test.sh quick
```

The quick test verifies all functionality without requiring external connectivity.
